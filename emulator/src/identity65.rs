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
use crate::decode::{decode_8065, AOp, Instr, Kind};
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
    fn new(bus: &'a Bus) -> Walker<'a> {
        let mut banks: Vec<u8> = (0..16u8).filter(|&b| bus.has_image_bank(b)).collect();
        banks.sort_unstable();
        let mut template = Cpu::new(bus.clone());
        template.bus.periph.watchdog_enabled = false;
        template.f.i = false;
        Walker { bus, template, banks, owner: HashMap::new(), starts: BTreeMap::new(), args: HashMap::new(), sites: BTreeMap::new(), illegal: 0, pushed: BTreeSet::new() }
    }

    fn in_code_range(&self, bank: u8, a: u16) -> bool {
        a >= 0x2000 && self.banks.contains(&bank)
    }

    /// How the callee at `callee` comes back when entered through the call at `site` in `bank`.
    fn call_end(&mut self, bank: u8, site: &Instr, callee: (u8, u16)) -> CallEnd {
        if let Some(&e) = self.args.get(&callee) {
            return e;
        }
        let e = self.sandbox(bank, site);
        self.args.insert(callee, e);
        e
    }

    fn sandbox(&self, bank: u8, site: &Instr) -> CallEnd {
        let mut cpu = self.template.clone();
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
            if self.owner.contains_key(&(b, a)) || own.contains_key(&(b, a)) {
                // Inside a reached instruction: a branch into the middle (data, or a shared tail).
                if trial {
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
                if trial {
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
                let v = v as u16;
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
                    CallEnd::Abandons => falls = false,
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
        // Pushed code addresses, tried until none is left.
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
}

/// Walks the 8065 image on `bus`.
pub fn walk(bus: &Bus) -> Walk65 {
    let mut w = Walker::new(bus);
    let (kept, refused) = w.run();
    let mut program: BTreeMap<u8, Vec<bool>> = w.banks.iter().map(|&b| (b, vec![false; 0x10000])).collect();
    for (&(b, a), &n) in &w.starts {
        let p = program.get_mut(&b).expect("a walked bank");
        for i in 0..n as u32 {
            p[(a as u32 + i).min(0xFFFF) as usize] = true;
        }
    }
    for &b in &w.banks {
        let p = program.get_mut(&b).expect("a walked bank");
        for a in 0x2010..0x2060 {
            p[a] = true;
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
    Walk65 { banks: w.banks, starts: w.starts, program, arg_sites, illegal_stops: w.illegal, pushed_kept: kept, pushed_refused: refused }
}

/// Bytes of an instruction or argument run at (bank, addr).
pub fn bytes(bus: &Bus, bank: u8, addr: u16, n: u16) -> impl Iterator<Item = u8> + '_ {
    (0..n).map(move |i| rom(bus, bank, addr.wrapping_add(i)))
}

/// The instruction at a reached start, decoded.
pub fn instr(bus: &Bus, bank: u8, addr: u16) -> Instr {
    decode_at(bus, bank, addr)
}
