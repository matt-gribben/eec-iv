//! The static walk of 8065 (EEC-V) code for strategy identity (EEC-V build plan V3b, T2).
//!
//! The 8061 walk ([`crate::identity::code_map`]) reads one 64 KB space; 8065 code lives in up to
//! four banks and moves between them with the ROMBANK prefix. This walk keeps each reached
//! instruction as (bank, address):
//! - **Seeds:** the reset address 8:2000, and the 40 interrupt vectors (0x2010 + 2p) of every bank
//!   the image holds (an interrupt vectors through the bank it is taken in).
//! - **Flow:** a taken branch, jump or call with a ROMBANK prefix goes to that bank; one without
//!   stays in its own. A call's fall-through stays in the caller's bank, after the callee's
//!   inline argument bytes.
//! - **Inline arguments:** each callee runs once in a sandbox (a copy of the machine on the
//!   8065 core, interrupts and the watchdog off), entered through the call site: it returns past
//!   n argument bytes, or drops its return address (the caller then does not continue). The
//!   result is kept per callee: in the corpus no 8065 helper's argument count depends on its
//!   caller (key-census.md §1, NGIC9-r5).
//! - **Pushed code addresses:** `push #imm` with an address in a bank's code range is a
//!   candidate in that bank, walked on trial and kept only when it meets no undefined opcode,
//!   does not start inside or overlap reached code, and reaches at least [`MIN_PUSHED`]
//!   instructions.
//!
//! What it does not follow (key-census.md §1.4): routine pointers read from ROM record lists
//! (`push <ret>; push Rx; ret` with Rx loaded byte by byte), so its reach is smaller than a
//! hand-seeded listing's. The key is a hash of the reached program and stays deterministic; an
//! equal key says the walked program is equal, not every byte of code.
//!
//! The strategy id hashes, in bank order, every reached instruction (bank, address, bytes),
//! then the 80 vector bytes of each bank, then the inline-argument sites with their bytes; the
//! file order of the banks does not enter it, so a remapped image keeps its key. The
//! calibration id hashes every other byte of each bank from 0x2000.

use crate::addr::Addr;
use crate::bus::Bus;
use crate::cpu::{Cpu, Event};
use crate::cpu65::SP65;
use crate::bus65::Space;
use crate::decode::{decode_8065, AOp, AluOp, Instr, Kind, LdKind, Size};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Most instructions a pushed candidate may add before it is refused (a whole bank holds about
/// 20,000).
const MAX_CANDIDATE: usize = 40_000;
/// Fewest instructions a pushed candidate must reach to be kept.
pub const MIN_PUSHED: usize = 4;
/// Sandbox budget per callee, in instructions.
const SANDBOX_STEPS: usize = 20_000;
/// Most inline-argument bytes accepted after a call.
const MAX_ARGS: u16 = 16;
/// Stack top for the sandbox: external RAM, below every device window.
const SANDBOX_SP: u16 = 0x0B00;
/// The wide walk ([`walk_wide`]): most cells a jump table scan reads (RUTH's task table holds 102
/// entries), and failed entries in a row before the scan stops (as the 8061 walk's).
const MAX_TABLE: usize = 256;
const MAX_TABLE_MISSES: usize = 8;

/// How a callee came back in the sandbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CallEnd {
    /// Returned past n inline argument bytes.
    Returns(u8),
    /// Dropped its return address and returned to its caller's caller.
    Abandons,
    /// Not settled (budget, undefined opcode): assumed to return with no arguments.
    Unknown,
}

/// The reached code of an 8065 image.
#[derive(Clone, Debug, Default)]
pub struct Walk65 {
    /// The banks the image holds, ascending.
    pub banks: Vec<u8>,
    /// Reached instruction starts and lengths, by (bank, address).
    pub starts: BTreeMap<(u8, u16), u8>,
    /// Bytes of the program per bank (instructions, vectors, inline arguments).
    program: BTreeMap<u8, Vec<bool>>,
    /// Call sites with inline arguments: (site, bytes).
    pub arg_sites: Vec<(Addr, u8)>,
    /// Paths that met an undefined opcode (flow from the seeds, not refused candidates).
    pub illegal_stops: usize,
    /// Pushed candidates kept and refused.
    pub pushed_kept: usize,
    pub pushed_refused: usize,
    /// Reached call sites whose callee drops its return address (the caller does not continue
    /// after the call), and the pushed code addresses kept, by (bank, address). Not hashed: the
    /// program database (`crate::program`) reads them.
    pub abandoning: Vec<(u8, u16)>,
    pub pushed_entries: Vec<(u8, u16)>,
    /// The jump tables the wide walk scanned ([`walk_wide`]); empty from [`walk`].
    pub table_sites: Vec<TableSite65>,
}

/// A computed jump (`push [..]` followed by `ret`) and the table it reads (see [`walk_wide`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableSite65 {
    /// The `push [..]` instruction, (bank, address).
    pub site: (u8, u16),
    /// The table's first cell, in the bank the push reads (its ROMBANK prefix, else the data
    /// bank).
    pub base: (u8, u16),
    /// The entries accepted, in the site's own code bank (the `ret` returns into it).
    pub entries: Vec<(u8, u16)>,
    /// The cells (in `base`'s bank) that held an accepted entry, ascending; a cell later covered
    /// by reached code is dropped.
    pub cells: Vec<u16>,
}

impl Walk65 {
    /// Whether (bank, addr) belongs to the program.
    pub fn is_program(&self, bank: u8, addr: u16) -> bool {
        self.program.get(&bank).is_some_and(|p| p[addr as usize])
    }

    pub fn instructions(&self) -> usize {
        self.starts.len()
    }

    pub fn code_bytes(&self) -> usize {
        self.starts.values().map(|&n| n as usize).sum()
    }
}

/// The image's bytes as the walk reads them: each bank's ROM, never RAM or a device window.
fn rom(bus: &Bus, bank: u8, a: u16) -> u8 {
    bus.rom65(bank, a)
}

fn decode_at(bus: &Bus, bank: u8, a: u16) -> Instr {
    decode_8065(a, |x| rom(bus, bank, x))
}

/// The walk's state.
struct Walker<'a> {
    bus: &'a Bus,
    template: Cpu,
    banks: Vec<u8>,
    /// Byte owner: the start of the instruction covering (bank, addr).
    owner: HashMap<(u8, u16), u16>,
    starts: BTreeMap<(u8, u16), u8>,
    args: HashMap<(u8, u16), CallEnd>,
    sites: BTreeMap<(u8, u16), u8>,
    illegal: usize,
    pushed: BTreeSet<(u8, u16)>,
    /// Call sites whose callee abandoned (by site), and pushed candidates kept.
    abandon_sites: BTreeSet<(u8, u16)>,
    pushed_kept: Vec<(u8, u16)>,
    /// The wide walk's computed-jump sites already scanned, and what each scan found.
    tables_done: BTreeSet<(u8, u16)>,
    table_sites: Vec<TableSite65>,
    /// The wide walk only ([`walk_wide`]): a branch to the instruction just past a ROMBANK prefix
    /// (the same load or store without the prefix, so in the data bank) is a second entry to code
    /// already reached, not a branch into data. The key's walk keeps refusing it, so keys do not
    /// change.
    prefix_tails: bool,
    /// The wide walk only: the machine after its start-up code, for a second sandbox run of a
    /// callee the fresh machine found abandoning (see [`Walker::start_registers`]).
    started: Option<Cpu>,
}

/// Successors of `ins` in `bank`, and whether it falls through (with how far past its end).
fn targets(ins: &Instr, bank: u8) -> (Vec<(u8, u16)>, bool) {
    let tb = ins.rombank.unwrap_or(bank);
    match ins.kind {
        Kind::Ret | Kind::Reti | Kind::Retei => (vec![], false),
        Kind::Jump { target } | Kind::Sjmp { target } => (vec![(tb, target)], false),
        Kind::Jcc { target, .. } | Kind::JBit { target, .. } | Kind::Djnz { target, .. } => (vec![(tb, target)], true),
        Kind::Call { target } | Kind::Scall { target } => (vec![(tb, target)], true),
        Kind::Illegal(_) => (vec![], false),
        _ => (vec![], true),
    }
}

impl<'a> Walker<'a> {
    /// A walker whose call sandbox starts from a fresh machine (`expanded: None`: memory
    /// expansion off, as at power-on, so every access goes to bank 8), or with expansion on and
    /// the data bank set, as the module is after start-up (`Some(data bank)`; [`walk_wide`]).
    fn new(bus: &'a Bus, expanded: Option<u8>) -> Walker<'a> {
        let mut banks: Vec<u8> = (0..16u8).filter(|&b| bus.has_image_bank(b)).collect();
        banks.sort_unstable();
        let mut template = Cpu::new(bus.clone());
        template.bus.periph.watchdog_enabled = false;
        template.f.i = false;
        if let (Some(db), Some(x)) = (expanded, template.bus.x65.as_deref_mut()) {
            x.expand = true;
            x.bank_select = (x.bank_select & 0xF0) | (db & 0x0F);
        }
        Walker { bus, template, banks, owner: HashMap::new(), starts: BTreeMap::new(), args: HashMap::new(), sites: BTreeMap::new(), illegal: 0, pushed: BTreeSet::new(), abandon_sites: BTreeSet::new(), pushed_kept: Vec::new(), tables_done: BTreeSet::new(), table_sites: Vec::new(), prefix_tails: false, started: None }
    }

    /// A callee the fresh sandbox finds abandoning is run again in the wide
    /// walk from the machine after its own start-up code ([`run_start`]): the base registers and
    /// RAM the reset path sets, so a callee that writes through a RAM base register
    /// (`stb R35,[R82+a]`) writes RAM, not the register file and the SFRs below it (EXIT's spark
    /// task 1:A22D: with R82 at 0 the store hit SFR 0x0A and the sandbox returned in the wrong
    /// bank, so the walk took the task's callers for abandoning ones and lost 1:A293-1:A7B5). A
    /// return found there is taken; any other answer stays the fresh machine's. Only an abandoning
    /// answer is retried: the key's walk does not go on after such a call, so taking the return
    /// adds code and loses none of what the key's walk reaches (an unsettled callee, walked on as
    /// returning with no arguments, keeps that reading).
    fn start_registers(&mut self, data_bank: Option<u8>) {
        let mut c = start_sandbox(self.bus);
        if !run_start(&mut c, |_| {}) {
            return;
        }
        c.bus.periph.watchdog_enabled = false;
        c.f.i = false;
        if let (Some(db), Some(x)) = (data_bank, c.bus.x65.as_deref_mut()) {
            x.expand = true;
            x.bank_select = (x.bank_select & 0xF0) | (db & 0x0F);
        }
        self.started = Some(c);
    }

    fn in_code_range(&self, bank: u8, a: u16) -> bool {
        a >= 0x2000 && self.banks.contains(&bank)
    }

    /// Whether (bank, a) is the instruction just past the ROMBANK prefix of the instruction
    /// starting at `start` (two bytes before it): the same instruction without the prefix.
    fn is_prefix_tail(&self, bank: u8, start: u16, a: u16) -> bool {
        self.prefix_tails && start.wrapping_add(2) == a && decode_at(self.bus, bank, start).rombank.is_some()
    }

    /// How the callee at `callee` comes back when entered through the call at `site` in `bank`.
    fn call_end(&mut self, bank: u8, site: &Instr, callee: (u8, u16)) -> CallEnd {
        if let Some(&e) = self.args.get(&callee) {
            return e;
        }
        let mut e = self.sandbox(&self.template, bank, site);
        if e == CallEnd::Abandons {
            if let Some(started) = &self.started {
                if let r @ CallEnd::Returns(_) = self.sandbox(started, bank, site) {
                    e = r;
                }
            }
        }
        self.args.insert(callee, e);
        e
    }

    fn sandbox(&self, template: &Cpu, bank: u8, site: &Instr) -> CallEnd {
        let mut cpu = template.clone();
        {
            let x = cpu.bus.x65.as_deref_mut().expect("an 8065 image");
            x.fetch_bank = bank;
            x.rombank = None;
        }
        cpu.r65.mb = bank;
        cpu.pc = site.addr;
        cpu.bus.write65w(SP65, SANDBOX_SP, Space::Data);
        let next = site.addr.wrapping_add(site.len as u16);
        for _ in 0..SANDBOX_STEPS {
            let ev = cpu.step();
            if matches!(ev, Event::Illegal { .. } | Event::WatchdogReset) {
                return CallEnd::Unknown;
            }
            let sp = cpu.bus.read65w(SP65, Space::Data);
            if sp == SANDBOX_SP && cpu.fetch_bank() == bank && cpu.pc >= next && cpu.pc - next <= MAX_ARGS {
                return CallEnd::Returns((cpu.pc - next) as u8);
            }
            if sp > SANDBOX_SP {
                return CallEnd::Abandons;
            }
        }
        CallEnd::Unknown
    }

    /// Walks from `seeds` into `self`; with `trial`, the walk only checks and returns what it
    /// would add (None if it meets an undefined opcode, overlaps reached code or grows past
    /// [`MAX_CANDIDATE`]).
    fn walk(&mut self, seeds: Vec<(u8, u16)>, trial: bool) -> Option<BTreeMap<(u8, u16), u8>> {
        let mut new: BTreeMap<(u8, u16), u8> = BTreeMap::new();
        let mut own: HashMap<(u8, u16), u16> = HashMap::new();
        let mut work = seeds;
        while let Some((b, a)) = work.pop() {
            if !self.in_code_range(b, a) || self.starts.contains_key(&(b, a)) || new.contains_key(&(b, a)) {
                continue;
            }
            if let Some(&start) = self.owner.get(&(b, a)).or_else(|| own.get(&(b, a))) {
                // Inside a reached instruction: a branch into the middle (data, or a shared tail).
                // Past a ROMBANK prefix it is the same instruction reading the data bank, whose
                // flow the prefixed one already gives (the wide walk only).
                if trial && !self.is_prefix_tail(b, start, a) {
                    return None;
                }
                continue;
            }
            let ins = decode_at(self.bus, b, a);
            if matches!(ins.kind, Kind::Illegal(_)) || a as u32 + ins.len as u32 > 0x10000 {
                if trial {
                    return None;
                }
                self.illegal += 1;
                continue;
            }
            let overlaps = (1..ins.len as u16).any(|i| {
                let k = (b, a.wrapping_add(i));
                self.starts.contains_key(&k) || new.contains_key(&k) || self.owner.contains_key(&k) || own.contains_key(&k)
            });
            if overlaps {
                // A prefixed instruction whose unprefixed tail was reached first (a branch to
                // it): the tail stands for both (the wide walk only).
                let tail = a.wrapping_add(2);
                let tail_reached = self.starts.contains_key(&(b, tail)) || new.contains_key(&(b, tail));
                if trial && !(tail_reached && self.is_prefix_tail(b, a, tail)) {
                    return None;
                }
                continue;
            }
            new.insert((b, a), ins.len);
            for i in 0..ins.len as u16 {
                own.insert((b, a.wrapping_add(i)), a);
            }
            if trial && new.len() > MAX_CANDIDATE {
                return None;
            }
            if let Kind::Push { a: AOp::Imm(v) } = ins.kind {
                if self.in_code_range(b, v) {
                    self.pushed.insert((b, v));
                }
            }
            let (ts, falls) = targets(&ins, b);
            let mut after = a.wrapping_add(ins.len as u16);
            if matches!(ins.kind, Kind::Skip) {
                after = a.wrapping_add(2);
            }
            let mut falls = falls;
            if let (Kind::Call { .. } | Kind::Scall { .. }, Some(&callee)) = (ins.kind, ts.first()) {
                match self.call_end(b, &ins, callee) {
                    CallEnd::Returns(n) => {
                        if n > 0 {
                            self.sites.insert((b, a), n);
                            for i in 0..n as u16 {
                                own.insert((b, after.wrapping_add(i)), a);
                            }
                        }
                        after = after.wrapping_add(n as u16);
                    }
                    CallEnd::Abandons => {
                        falls = false;
                        self.abandon_sites.insert((b, a));
                    }
                    CallEnd::Unknown => {}
                }
            }
            work.extend(ts);
            if falls {
                work.push((b, after));
            }
        }
        if trial {
            return Some(new);
        }
        self.owner.extend(own);
        self.starts.extend(new);
        Some(BTreeMap::new())
    }

    fn run(&mut self) -> (usize, usize) {
        let mut seeds = vec![(crate::image::BOOT_BANK, 0x2000)];
        for &b in &self.banks.clone() {
            for p in 0..40u16 {
                let va = 0x2010 + 2 * p;
                let v = u16::from_le_bytes([rom(self.bus, b, va), rom(self.bus, b, va + 1)]);
                if v >= 0x2060 {
                    seeds.push((b, v));
                }
            }
        }
        // Seeds in a fixed order (last popped first): highest first, so the reset path is
        // walked before the vectors.
        seeds.sort_unstable();
        seeds.dedup();
        seeds.reverse();
        self.walk(seeds, false);
        self.pushed_loop()
    }

    /// Pushed code addresses, tried until none is left: (kept, refused).
    fn pushed_loop(&mut self) -> (usize, usize) {
        let (mut kept, mut refused) = (0, 0);
        let mut tried = BTreeSet::new();
        loop {
            let next: Vec<(u8, u16)> = self.pushed.iter().copied().filter(|k| !tried.contains(k) && !self.starts.contains_key(k)).collect();
            if next.is_empty() {
                break;
            }
            for k in next {
                tried.insert(k);
                if self.starts.contains_key(&k) {
                    continue;
                }
                let sites_before = self.sites.clone();
                match self.walk(vec![k], true) {
                    Some(n) if n.len() >= MIN_PUSHED => {
                        self.walk(vec![k], false);
                        self.pushed_kept.push(k);
                        kept += 1;
                    }
                    _ => {
                        self.sites = sites_before;
                        refused += 1;
                    }
                }
            }
        }
        (kept, refused)
    }

    /// Whether (bank, addr) is reached code (an instruction start or inside one).
    fn is_code(&self, bank: u8, a: u16) -> bool {
        self.starts.contains_key(&(bank, a)) || self.owner.contains_key(&(bank, a))
    }

    /// A `ret` within 12 instructions from `a` in `bank`, along either side of each conditional
    /// branch, before any unconditional jump, call or stack use other than pushing a constant (as
    /// the 8061 walk's `ret_follows`, which follows the fall-through only). RUTH's task
    /// dispatcher (8:24F8) reaches its `ret` (8:2514) by a bit jump while its fall-through calls a
    /// routine first.
    fn ret_follows(&self, bank: u8, a: u16) -> bool {
        let mut work = vec![(a, 0u8)];
        let mut seen = BTreeSet::new();
        while let Some((a, n)) = work.pop() {
            if n >= 12 || !seen.insert(a) {
                continue;
            }
            let ins = decode_at(self.bus, bank, a);
            let next = a.wrapping_add(ins.len as u16);
            match ins.kind {
                Kind::Ret => return true,
                Kind::Unary { .. } | Kind::Shift { .. } | Kind::Alu2 { .. } | Kind::Alu3 { .. } | Kind::Ld { .. } | Kind::St { .. } | Kind::Nop | Kind::Di | Kind::Ei | Kind::Clc | Kind::Stc | Kind::Push { a: AOp::Imm(_) } => work.push((next, n + 1)),
                Kind::Jcc { target, .. } | Kind::JBit { target, .. } if ins.rombank.is_none() => {
                    work.push((next, n + 1));
                    work.push((target, n + 1));
                }
                _ => {}
            }
        }
        false
    }

    /// The constant a word register was given just before `site` in `bank` (`ldw R,#k`, or a
    /// table base added with `ad2w R,#k` / `ad3w R,Rx,#k`), looking back through straight-line
    /// reached code (as the 8061 walk's `register_constant`).
    fn register_constant(&self, bank: u8, site: u16, reg: u8) -> Option<u16> {
        let mut a = site;
        for _ in 0..8 {
            let prev = (1..=9u16).map(|n| a.wrapping_sub(n)).find(|&p| self.starts.get(&(bank, p)).is_some_and(|&n| p.wrapping_add(n as u16) == a))?;
            let ins = decode_at(self.bus, bank, prev);
            let hits = |r: u8, bytes: u8| (r as u16) < reg as u16 + 2 && r as u16 + bytes as u16 > reg as u16;
            let wide = |s: Size| if s == Size::Byte { 1 } else { 2 };
            let written = match ins.kind {
                Kind::Ld { kind: LdKind::Ldw, a: AOp::Imm(k), b } if b == reg => return Some(k),
                Kind::Alu2 { op: AluOp::Add, size: Size::Word, a: AOp::Imm(k), b } if b == reg => return Some(k),
                Kind::Alu3 { op: AluOp::Add, size: Size::Word, a: AOp::Imm(k), d, .. } if d == reg => return Some(k),
                Kind::Unary { size, reg: r, .. } => hits(r, 2 * wide(size)),
                Kind::Shift { size, reg: r, .. } => hits(r, if size == Size::Dword { 4 } else { wide(size) }),
                Kind::Ld { kind, b, .. } => hits(b, if kind == LdKind::Ldb { 1 } else { 2 }),
                Kind::Alu2 { op: AluOp::Cmp, .. } => false,
                Kind::Alu2 { op, size, b, .. } => hits(b, if matches!(op, AluOp::Mul | AluOp::Div) { 4 } else { wide(size) }),
                Kind::Alu3 { op, size, d, .. } => hits(d, if op == AluOp::Mul { 4 } else { wide(size) }),
                Kind::Pop { a: AOp::Direct(r) } => hits(r, 2),
                Kind::St { .. } | Kind::Push { .. } | Kind::Pop { .. } | Kind::Nop | Kind::Di | Kind::Ei | Kind::Clc | Kind::Stc => false,
                _ => return None,
            };
            if written {
                return None;
            }
            a = prev;
        }
        None
    }

    /// Scans every computed-jump site not yet scanned whose table base is known; returns whether
    /// any entry added code. A table is read in the bank the `push [..]` reads (its prefix, else
    /// `data_bank`); each entry is code in the site's own bank, walked on trial and kept when it
    /// meets no undefined opcode and does not start inside or overlap reached code.
    fn scan_tables(&mut self, data_bank: u8) -> bool {
        let sites: Vec<(u8, u16)> = self
            .starts
            .keys()
            .copied()
            .filter(|k| !self.tables_done.contains(k) && matches!(decode_at(self.bus, k.0, k.1).kind, Kind::Push { a: AOp::Indirect(_) | AOp::IndirectInc(_) | AOp::ShortIdx(..) | AOp::LongIdx(..) }))
            .collect();
        let mut added = false;
        for (b, a) in sites {
            self.tables_done.insert((b, a));
            let ins = decode_at(self.bus, b, a);
            let Kind::Push { a: op } = ins.kind else { continue };
            let (reg, disp) = match op {
                AOp::Indirect(r) | AOp::IndirectInc(r) => (r, 0u16),
                AOp::ShortIdx(r, d) => (r, d as i16 as u16),
                AOp::LongIdx(r, d) => (r, d),
                _ => continue,
            };
            if !self.ret_follows(b, a.wrapping_add(ins.len as u16)) {
                continue;
            }
            let base = match op {
                AOp::LongIdx(0, d) => Some(d),
                _ => self.register_constant(b, a, reg).map(|k| k.wrapping_add(disp)),
            };
            let Some(base) = base.filter(|&x| x >= 0x2000) else { continue };
            let tb = ins.rombank.unwrap_or(data_bank);
            if !self.banks.contains(&tb) {
                continue;
            }
            let mut entries = Vec::new();
            let mut cells = Vec::new();
            let mut misses = 0;
            for i in 0..MAX_TABLE as u32 {
                let cell = base as u32 + 2 * i;
                if cell + 1 > 0xFFFF || self.is_code(tb, cell as u16) || self.is_code(tb, cell as u16 + 1) {
                    break;
                }
                let v = u16::from_le_bytes([rom(self.bus, tb, cell as u16), rom(self.bus, tb, cell as u16 + 1)]);
                let k = (b, v);
                let ok = if self.starts.contains_key(&k) {
                    true
                } else if v >= 0x2060 && self.in_code_range(b, v) {
                    let sites_before = self.sites.clone();
                    let abandon_before = self.abandon_sites.clone();
                    match self.walk(vec![k], true) {
                        Some(n) if !n.is_empty() => {
                            self.walk(vec![k], false);
                            added = true;
                            true
                        }
                        _ => {
                            self.sites = sites_before;
                            self.abandon_sites = abandon_before;
                            false
                        }
                    }
                } else {
                    false
                };
                if ok {
                    entries.push(k);
                    cells.push(cell as u16);
                    misses = 0;
                } else {
                    misses += 1;
                    if misses == MAX_TABLE_MISSES {
                        break;
                    }
                }
            }
            entries.sort_unstable();
            entries.dedup();
            self.table_sites.push(TableSite65 { site: (b, a), base: (tb, base), entries, cells });
        }
        added
    }
}

/// The walk of [`walk`] widened for the program database (`crate::program`), not for the key:
/// it also scans jump tables (`push [..]` with a `ret` after it, the base from the operand or
/// from the `ldw`, `ad2w` or `ad3w` before it, as the 8061 walk does), reading each table in
/// the bank the push reads (its ROMBANK prefix, else `data_bank`, the data bank after start-up,
/// [`data_bank_after_start`]; bank 8 when there is none) and taking its entries as code in the
/// site's bank. RUTH runs its background tasks this way, from the table at 1:84B2 (8:24E0), so
/// without it most of its code is out of reach. Its call sandbox is [`walk`]'s (expansion on and
/// `data_bank` set), so the two differ only by the tables and what they reach. New code can bring
/// new pushed addresses and tables, so the two alternate until neither adds code. An accepted
/// entry is INFERENCE (a word in a table that walks as code), as the 8061 walk's are.
pub fn walk_wide(bus: &Bus, data_bank: Option<u8>) -> Walk65 {
    let mut w = Walker::new(bus, data_bank);
    w.prefix_tails = true;
    w.start_registers(data_bank);
    let (mut kept, mut refused) = w.run();
    loop {
        let before = w.starts.len();
        w.scan_tables(data_bank.unwrap_or(crate::image::BOOT_BANK));
        let (k, r) = w.pushed_loop();
        kept += k;
        refused += r;
        if w.starts.len() == before {
            break;
        }
    }
    finish(w, kept, refused)
}

/// Instructions the start-up sandbox runs from reset ([`run_start`]), and the earlier point at
/// which a value must already hold to count as settled.
pub const START_STEPS: usize = 200_000;
pub const START_CHECK: usize = 50_000;

/// A sandbox machine for running the reset path of the 8065 image on `bus`: reset, with the
/// watchdog off ([`run_start`] keeps interrupts disabled).
pub fn start_sandbox(bus: &Bus) -> Cpu {
    let mut c = Cpu::new(bus.clone());
    c.bus.periph.watchdog_enabled = false;
    c.reset();
    c
}

/// Runs `cpu` from where it is for [`START_STEPS`] instructions with interrupts disabled, calling
/// `at_check` after [`START_CHECK`]. False if it meets an undefined opcode first.
pub fn run_start(cpu: &mut Cpu, mut at_check: impl FnMut(&Cpu)) -> bool {
    for n in 0..START_STEPS {
        if n == START_CHECK {
            at_check(cpu);
        }
        cpu.f.i = false;
        if let Event::Illegal { .. } = cpu.step() {
            return false;
        }
    }
    true
}

/// The data bank the image's own start-up code selects: the bank an unprefixed data access goes
/// to (SFR 0x11's low nibble, with memory expansion on) after [`START_STEPS`] instructions of the
/// reset path in [`start_sandbox`], when it was already the same after [`START_CHECK`] and the
/// start-up turned memory expansion on. `None` when it does not settle, expansion stays off, or
/// the run meets an undefined opcode. Deterministic: it depends on the image and the emulator.
pub fn data_bank_after_start(bus: &Bus) -> Option<u8> {
    bus.x65.as_ref()?;
    let mut cpu = start_sandbox(bus);
    let state = |c: &Cpu| c.bus.x65.as_deref().map(|x| (x.expand, x.bank_select & 0x0F));
    let mut early = None;
    if !run_start(&mut cpu, |c| early = state(c)) {
        return None;
    }
    match (early, state(&cpu)) {
        (Some(e), Some(l)) if e == l && l.0 => Some(l.1),
        _ => None,
    }
}

/// Walks the 8065 image on `bus`. The call sandbox runs as the module does after start-up
/// (memory expansion on, the data bank its start-up selects: [`data_bank_after_start`]), so a
/// `rombank n; call` is measured in bank n's routine; when the start-up does not settle on a data
/// bank, from a fresh machine (expansion off: every access goes to bank 8).
pub fn walk(bus: &Bus) -> Walk65 {
    let mut w = Walker::new(bus, data_bank_after_start(bus));
    let (kept, refused) = w.run();
    finish(w, kept, refused)
}

fn finish(w: Walker, kept: usize, refused: usize) -> Walk65 {
    let mut program: BTreeMap<u8, Vec<bool>> = w.banks.iter().map(|&b| (b, vec![false; 0x10000])).collect();
    for (&(b, a), &n) in &w.starts {
        let p = program.get_mut(&b).expect("a walked bank");
        for i in 0..n as u32 {
            p[(a as u32 + i).min(0xFFFF) as usize] = true;
        }
    }
    for &b in &w.banks {
        let p = program.get_mut(&b).expect("a walked bank");
        for x in &mut p[0x2010..0x2060] {
            *x = true;
        }
    }
    // Only sites inside the program count (trials also measured sites).
    let arg_sites: Vec<(Addr, u8)> = w
        .sites
        .iter()
        .filter(|(k, _)| w.starts.contains_key(k))
        .map(|(&(b, a), &n)| (Addr::banked(b, a), n))
        .collect();
    for &(at, n) in &arg_sites {
        let b = at.bank.expect("banked");
        let len = w.starts[&(b, at.addr)] as u16;
        let p = program.get_mut(&b).expect("a walked bank");
        for i in 0..n as u16 {
            p[at.addr.wrapping_add(len + i) as usize] = true;
        }
    }
    let abandoning: Vec<(u8, u16)> = w.abandon_sites.iter().copied().filter(|k| w.starts.contains_key(k)).collect();
    let mut pushed_entries: Vec<(u8, u16)> = w.pushed_kept.iter().copied().filter(|k| w.starts.contains_key(k)).collect();
    pushed_entries.sort_unstable();
    pushed_entries.dedup();
    let mut table_sites: Vec<TableSite65> = w
        .table_sites
        .into_iter()
        .filter(|t| w.starts.contains_key(&t.site))
        .map(|mut t| {
            let tb = t.base.0;
            t.cells.retain(|&c| !w.owner.contains_key(&(tb, c)) && !w.owner.contains_key(&(tb, c.wrapping_add(1))));
            t
        })
        .collect();
    table_sites.sort_by_key(|t| t.site);
    Walk65 { banks: w.banks, starts: w.starts, program, arg_sites, illegal_stops: w.illegal, pushed_kept: kept, pushed_refused: refused, abandoning, pushed_entries, table_sites }
}

/// Bytes of an instruction or argument run at (bank, addr).
pub fn bytes(bus: &Bus, bank: u8, addr: u16, n: u16) -> impl Iterator<Item = u8> + '_ {
    (0..n).map(move |i| rom(bus, bank, addr.wrapping_add(i)))
}

/// The instruction at a reached start, decoded.
pub fn instr(bus: &Bus, bank: u8, addr: u16) -> Instr {
    decode_at(bus, bank, addr)
}
