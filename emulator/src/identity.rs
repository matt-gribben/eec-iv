//! Strategy identity: which program (strategy) an image runs, and which calibration it carries,
//! taken from the code itself rather than from a file name.
//!
//! - [`StrategyId`]: a hash of every instruction the static walk reaches, with its address.
//!   Two images get the same id only if they run the same instructions at the same addresses.
//! - [`CalibrationId`]: a hash of the ROM bytes the walk does not reach as code (the data), so
//!   catch codes of one strategy get one strategy id and different calibration ids.
//!
//! # The walk
//!
//! The walk is static: no emulated run of the strategy decides what is code, so the result
//! depends only on the image's bytes. It starts at the reset address (0x2000) and follows every
//! way control can leave an instruction: fall-through, jumps, conditional jumps, `djnz`, bit
//! jumps, calls and `skip` (which continues at its address + 2). FACT: the 8061 has no indirect
//! jump or call instruction; EEC-IV code jumps indirectly by pushing an address and executing
//! `ret`. The walk handles the patterns the A9L listing (`testdata/A9L_lst.txt`) and the other
//! public images show:
//!
//! 1. **Return addresses pushed as constants** (`push 2151` before `push [R30]; ret` in A9L's
//!    background loop). The pushed address is code.
//! 2. **Jump tables** (`push [R30]` or `push [R3a+717e]` followed by a `ret` within 12
//!    instructions): a list of code addresses. The table's base comes from the instruction
//!    (long index) or from the `ldw`, `ad2w` or `ad3w` that set the register just before. A9L's
//!    background task lists (0x218a) and self-test procedure lists (0x7168-0x71d6) are found
//!    this way. Up to `MAX_TABLE_MISSES` (8) entries in a row may fail, because tables mix
//!    procedures with parameter addresses (A9L 0x7196 holds 905a, a calibration address) and an
//!    index may start past the first entries (HOG0's task table at 0x2284).
//! 3. **Inline arguments after a call.** Some routines read the bytes that follow their
//!    caller's `call` and return past them (A9L `Get_par` at 0x3695 serves the filters at
//!    0x3654 and 0x365e: `call 365e` is followed by two argument bytes). Some never return to
//!    the call (A9L `Test_IO` at 0x7a76 reads four bytes and returns to its caller's caller;
//!    ANY1 0x3979 replaces its return address with 0x366b). The walk finds out by running the
//!    callee in a sandbox: a copy of the machine fresh from reset, with the call's real return
//!    address on the stack, watchdog off, until a `ret` comes back through that stack slot or
//!    the slot above it ([`call_arguments`]). The sandbox always starts from the same state, so
//!    the answer depends only on the image.
//!
//! Interrupt vectors (0x2010-0x201F, research `08-emulator-notes/tables.md` §4), pushed
//! addresses and table entries are **candidates**. Each is walked on its own first and accepted
//! only if everything it reaches decodes to legal 8061 instructions inside the ROM, never runs
//! off the end of memory, never starts an instruction inside another one (except one byte into
//! a signed multiply or divide, which is its unsigned form: HOG0 0x9248/0x9249), returns or
//! joins reached code somewhere, reaches at least 3 new instructions unless it joins reached
//! code, has at most 1 unusual instruction in `ODD_PER` (50) (one naming a word register at an
//! odd address, a `skip`, or a `reti` outside an interrupt vector), and does not start in fill
//! or a repeating table (`Walker::looks_like_fill`). Table entries that do not follow a `ret`, `reti`, `sjmp`,
//! `jump` or FF padding are tried last, so that real code claims its bytes first.
//!
//! A jump or call into fill is not followed. A9L calls a console at 0xD006 and pushes 0xD009,
//! and the LA strategies' HSO 2 vector is 0xD004: FF in a 32 KB image, but junk such as D0D6D0D6
//! in some 56 KB copies. So a 32 KB image and its 56 KB copy reach the same code.
//!
//! INFERENCE: these checks keep calibration bytes out of the code. The checks of that are
//! empirical (`research/09-calibrations/strategy-identity.md`, `tests/identity.rs`): every catch
//! code of a strategy in the public corpus gets the same id; randomising the bytes in which they
//! differ leaves it unchanged; and on A9L the walk reaches no byte the listing calls data.
//!
//! The ids depend on this walk and on the emulator that runs the sandbox (its timer timing
//! decides how long A9L's `Test_IO` waits), so ids pinned elsewhere (the verified A9L set in
//! `tables.rs`) are checked by `tests/identity.rs` and must be regenerated if either changes
//! (`cargo run --release --example identity_groups`).
//!
//! # The calibration region
//!
//! [`CalibrationId`] hashes the bytes that are not code inside the image's checksummed range,
//! when the image carries an A9L-style checksum table (a word pair `2000, end` whose 16-bit
//! word sum over 0x2000..=end is zero, the same search as `roms/validate_bin.py`). Otherwise it
//! hashes up to the last byte that is not 0xFF. So the 32 KB and 56 KB copies of one image
//! agree whenever the checksum is found, or the 56 KB copy is padded with FF; a junk-filled
//! copy without a valid checksum gets a different calibration id (its junk is hashed).

use std::collections::{BTreeSet, HashMap};
use std::fmt;

use crate::bus::Bus;
use crate::cpu::{Cpu, Event, SP_ADDR};
use crate::decode::{decode, AOp, AluOp, Instr, Kind, LdKind, Size};

/// FNV-1a, 64 bit.
#[derive(Clone, Copy)]
struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn byte(&mut self, b: u8) {
        self.0 ^= b as u64;
        self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
    }
    fn addr(&mut self, a: u16) {
        self.byte(a as u8);
        self.byte((a >> 8) as u8);
    }
}

/// Hash of the code a strategy runs (see the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StrategyId(pub u64);

/// Hash of an image's calibration data (see the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CalibrationId(pub u64);

impl StrategyId {
    /// Eight hex digits, for display.
    pub fn short(&self) -> String {
        format!("{:08x}", self.0 >> 32)
    }
}

impl CalibrationId {
    /// Eight hex digits, for display.
    pub fn short(&self) -> String {
        format!("{:08x}", self.0 >> 32)
    }
}

impl fmt::Display for StrategyId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

impl fmt::Display for CalibrationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

/// What the walk found and how.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WalkStats {
    /// Interrupt vectors (of 8) that point at reached code after the walk.
    pub vectors: usize,
    /// Addresses pushed as immediates and accepted as code.
    pub pushed: usize,
    /// `push [..]; ret` sites whose table base was found.
    pub table_sites: usize,
    /// Table entries accepted as code.
    pub table_entries: usize,
    /// Candidates (vectors, pushed addresses, table entries) rejected.
    pub rejected: usize,
    /// Call sites followed by inline argument bytes, and the bytes they skip.
    pub arg_sites: usize,
    pub arg_bytes: usize,
    /// Jump and call targets not followed because they point into fill (outside the program).
    pub outside: usize,
    /// Call sites analysed in the sandbox.
    pub sandbox_runs: usize,
    /// Paths from the reset address that ended at an illegal opcode (8065 code, data).
    pub illegal_stops: usize,
    /// Instructions from the reset address that overlap another at a different boundary.
    pub conflicts: usize,
}

const CODE: u8 = 1;
const START: u8 = 2;

/// The bytes the walk reached as code.
#[derive(Clone)]
pub struct CodeMap {
    flags: Vec<u8>,
    pub stats: WalkStats,
    /// Inline-argument length found at each call site that has some (call address, bytes).
    pub arg_sites: Vec<(u16, u8)>,
}

impl CodeMap {
    /// Whether `addr` is part of a reached instruction.
    pub fn is_code(&self, addr: u16) -> bool {
        self.flags[addr as usize] & CODE != 0
    }

    /// Whether a reached instruction starts at `addr`.
    pub fn is_start(&self, addr: u16) -> bool {
        self.flags[addr as usize] & START != 0
    }

    /// Reached instruction start addresses, ascending.
    pub fn starts(&self) -> impl Iterator<Item = u16> + '_ {
        (0..=0xFFFFu32).map(|a| a as u16).filter(|&a| self.is_start(a))
    }

    /// Number of bytes reached as code.
    pub fn code_bytes(&self) -> usize {
        self.flags.iter().filter(|&&f| f & CODE != 0).count()
    }

    pub fn instructions(&self) -> usize {
        self.flags.iter().filter(|&&f| f & START != 0).count()
    }
}

/// An image's strategy and calibration identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub strategy: StrategyId,
    pub calibration: CalibrationId,
    /// Bytes and instructions reached as code.
    pub code_bytes: usize,
    pub instructions: usize,
    /// The range hashed for the calibration (inclusive) and the non-code bytes in it.
    pub data_range: (u16, u16),
    pub data_bytes: usize,
    /// End address of the image's own checksum range, if an A9L-style table was found.
    pub checksum_end: Option<u16>,
    pub stats: WalkStats,
}

/// Walks the image on `bus` and hashes its code and data.
pub fn identify(bus: &Bus) -> Identity {
    let map = code_map(bus);
    identify_with(bus, &map)
}

/// [`identify`] with a code map already walked.
pub fn identify_with(bus: &Bus, map: &CodeMap) -> Identity {
    let mut s = Fnv::new();
    for a in map.starts() {
        let ins = decode(a, |x| bus.peek8(x));
        s.addr(a);
        for i in 0..ins.len as u16 {
            s.byte(bus.peek8(a.wrapping_add(i)));
        }
    }
    let checksum_end = checksum_end(bus);
    let lo = bus.rom_start;
    let hi = checksum_end.unwrap_or_else(|| last_programmed(bus));
    let mut c = Fnv::new();
    let mut data_bytes = 0;
    for a in lo as u32..=hi as u32 {
        let a = a as u16;
        if !map.is_code(a) {
            c.addr(a);
            c.byte(bus.peek8(a));
            data_bytes += 1;
        }
    }
    Identity {
        strategy: StrategyId(s.0),
        calibration: CalibrationId(c.0),
        code_bytes: map.code_bytes(),
        instructions: map.instructions(),
        data_range: (lo, hi),
        data_bytes,
        checksum_end,
        stats: map.stats.clone(),
    }
}

/// How the reached code of two images compares, instruction by instruction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CodeDiff {
    /// Instructions both walks reached at the same address with the same bytes.
    pub same: usize,
    /// Instructions both walks reached at the same address whose bytes differ (patched code).
    pub changed: usize,
    /// Of `changed`, those that differ only in an immediate operand (the same instruction with
    /// another constant).
    pub changed_constant: usize,
    /// Instructions only one walk reached.
    pub only_a: usize,
    pub only_b: usize,
}

impl CodeDiff {
    /// `same` divided by (`same` + `changed` + the larger of `only_a` and `only_b`): the share
    /// of instructions with identical bytes, counting the larger side's extra instructions as
    /// different.
    pub fn similarity(&self) -> f64 {
        let n = self.same + self.changed + self.only_a.max(self.only_b);
        if n == 0 { 0.0 } else { self.same as f64 / n as f64 }
    }
}

/// Compares the code two images reach (see [`CodeDiff`]).
pub fn compare(a: &Bus, a_map: &CodeMap, b: &Bus, b_map: &CodeMap) -> CodeDiff {
    let mut d = CodeDiff::default();
    for x in 0..=0xFFFFu32 {
        let x = x as u16;
        match (a_map.is_start(x), b_map.is_start(x)) {
            (true, true) => {
                let (ia, ib) = (decode(x, |p| a.peek8(p)), decode(x, |p| b.peek8(p)));
                if (0..ia.len as u16).all(|i| a.peek8(x.wrapping_add(i)) == b.peek8(x.wrapping_add(i))) {
                    d.same += 1;
                } else {
                    d.changed += 1;
                    if ia.len == ib.len && ia.signed == ib.signed && without_constant(ia.kind) == without_constant(ib.kind) {
                        d.changed_constant += 1;
                    }
                }
            }
            (true, false) => d.only_a += 1,
            (false, true) => d.only_b += 1,
            _ => {}
        }
    }
    d
}

/// `kind` with its immediate operand zeroed.
fn without_constant(kind: Kind) -> Kind {
    let z = |a: AOp| if let AOp::Imm(_) = a { AOp::Imm(0) } else { a };
    match kind {
        Kind::Alu3 { op, size, a, b, d } => Kind::Alu3 { op, size, a: z(a), b, d },
        Kind::Alu2 { op, size, a, b } => Kind::Alu2 { op, size, a: z(a), b },
        Kind::Ld { kind, a, b } => Kind::Ld { kind, a: z(a), b },
        Kind::St { size, a, b } => Kind::St { size, a: z(a), b },
        Kind::Push { a } => Kind::Push { a: z(a) },
        k => k,
    }
}

/// Last byte of the A9L-style checksum range (a `2000, end` word pair whose 16-bit word sum over
/// 0x2000..=end is zero; `end` is the last word, so the range ends at `end + 1`).
pub fn checksum_end(bus: &Bus) -> Option<u16> {
    let w = |a: u32| bus.peek16(a as u16);
    let sum = |end: u32| (0x2000..=end).step_by(2).fold(0u16, |s, a| s.wrapping_add(w(a)));
    (bus.rom_start as u32..0xFFFC)
        .step_by(2)
        .filter(|&a| w(a) == 0x2000)
        .map(|a| w(a + 2) as u32)
        .find(|&e| e > 0x2100 && e & 1 == 0 && sum(e) == 0)
        .map(|e| e as u16 + 1)
}

/// The last ROM address whose byte is not 0xFF.
fn last_programmed(bus: &Bus) -> u16 {
    (bus.rom_start as u32..=0xFFFF).rev().find(|&a| bus.peek8(a as u16) != 0xFF).unwrap_or(bus.rom_start as u32) as u16
}

/// How the call instruction at `site` comes back when its callee runs in the sandbox (see the
/// module docs): `Some((n, true))` returns past `n` inline argument bytes, `Some((n, false))`
/// reads `n` bytes and then returns to its caller's caller, `None` was not settled.
pub fn call_arguments(bus: &Bus, site: u16) -> Option<(u8, bool)> {
    let ins = decode(site, |x| bus.peek8(x));
    let (Kind::Call { target } | Kind::Scall { target }) = ins.kind else { return None };
    match Walker::new(bus).sandbox(target, site.wrapping_add(ins.len as u16)) {
        CallEnd::Returns(n) => Some((n, true)),
        CallEnd::Abandons(n) => Some((n, false)),
        CallEnd::Unknown => None,
    }
}

/// Runs the static walk on the image on `bus`.
pub fn code_map(bus: &Bus) -> CodeMap {
    let mut w = Walker::new(bus);
    w.run();
    let mut arg_sites: Vec<(u16, u8)> = w
        .args
        .iter()
        .filter_map(|(&a, &e)| match e {
            CallEnd::Returns(n) | CallEnd::Abandons(n) if n > 0 => Some((a, n)),
            _ => None,
        })
        .collect();
    arg_sites.sort();
    let mut stats = w.stats;
    // Only sites inside the code count (sandboxes also ran for rejected candidates).
    arg_sites.retain(|&(a, _)| w.flags[a as usize] & START != 0);
    stats.arg_sites = arg_sites.len();
    stats.arg_bytes = arg_sites.iter().map(|&(_, n)| n as usize).sum();
    CodeMap { flags: w.flags, stats, arg_sites }
}

// ------------------------------------------------------------------------- the walker

/// Most instructions a candidate may add (a whole strategy is about 10,000).
const MAX_CANDIDATE: usize = 40_000;
/// A candidate may have one unusual instruction per this many: a word register at an odd
/// address (`odd_word_register`), a `skip`, or (outside an interrupt routine) a `reti`. Code
/// seldom has them; calibration bytes walked as code often do.
const ODD_PER: usize = 50;
/// Table entries that may fail in a row before a scan stops.
const MAX_TABLE_MISSES: usize = 8;
/// Longest jump table scanned, in entries.
const MAX_TABLE: usize = 96;
/// Sandbox budget per call site, in instructions.
const SANDBOX_STEPS: usize = 200_000;
/// Fill test window (bytes) and repeat share (percent); see `Walker::looks_like_fill`.
const FILL_WINDOW: u16 = 32;
const FILL_PERCENT: usize = 60;
/// Most inline-argument bytes accepted after a call.
const MAX_ARGS: u16 = 16;
/// Stack top for the sandbox: RAM, below the ROM and above every strategy's own stack.
const SANDBOX_SP: u16 = 0x1F00;

struct Walker<'a> {
    bus: &'a Bus,
    lo: u16,
    flags: Vec<u8>,
    /// How each call site comes back.
    args: HashMap<u16, CallEnd>,
    template: Cpu,
    stats: WalkStats,
    /// Table sites already scanned.
    tables_done: BTreeSet<u16>,
    /// Walking an interrupt vector (where `reti` is expected).
    isr: bool,
    /// Table entries that do not look like routine starts, tried last.
    weak: BTreeSet<u16>,
    /// Candidates already tried.
    tried: BTreeSet<u16>,
}

/// How a call came back in the sandbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CallEnd {
    /// Returned to the call's address + length + n (n inline argument bytes).
    Returns(u8),
    /// Dropped its return address after reading n argument bytes, and returned to its
    /// caller's caller. The bytes after the arguments are not walked from this call.
    Abandons(u8),
    /// Ran out of budget or hit an illegal opcode: assumed to return normally.
    Unknown,
}

/// Where control can go after an instruction.
enum Next {
    To(u16),
    OffEnd,
}

impl<'a> Walker<'a> {
    fn new(bus: &'a Bus) -> Walker<'a> {
        let mut b = bus.clone();
        b.periph = crate::periph::Periph::new();
        for x in b.mem[..bus.rom_start as usize].iter_mut() {
            *x = 0;
        }
        b.input_ports.clear();
        // Routines run alone may wait longer than a watchdog period (A9L's output tests wait
        // 0x5161 timer ticks for the A/D to settle), and nothing services it in the sandbox.
        b.periph.watchdog_enabled = false;
        let mut template = Cpu::new(b);
        template.reset();
        Walker { bus, lo: bus.rom_start, flags: vec![0; 0x10000], args: HashMap::new(), template, stats: WalkStats::default(), tables_done: BTreeSet::new(), weak: BTreeSet::new(), isr: false, tried: BTreeSet::new() }
    }

    fn ins(&self, a: u16) -> Instr {
        decode(a, |x| self.bus.peek8(x))
    }

    fn run(&mut self) {
        // The reset address is code by definition (FACT: the 8061 starts at 0x2000).
        let reset = self.explore(crate::cpu::RESET_PC, false).unwrap_or_default();
        self.commit(&reset);
        let vectors: Vec<u16> = (0..8u16).map(|k| self.bus.peek16(0x2010 + 2 * k)).collect();
        self.isr = true;
        for &v in &vectors {
            self.try_candidate(v);
        }
        self.isr = false;
        self.stats.vectors = vectors.iter().filter(|&&v| self.flags[v as usize] & START != 0).count();
        loop {
            let mut progress = false;
            // Pushed return addresses first: they are the most certain.
            for v in self.pushed_targets() {
                if self.try_candidate(v) {
                    self.stats.pushed += 1;
                    progress = true;
                }
            }
            if progress {
                continue;
            }
            // Then one jump table at a time, lowest site first, so that the code after a
            // table is usually known (and stops the scan) before the table is read.
            if let Some((site, base)) = self.next_table() {
                self.scan_table(site, base);
                continue;
            }
            // Last, the table entries that do not look like the start of a routine, one at a
            // time; any new code may bring more pushes and tables.
            let Some(v) = self.weak.pop_first() else { break };
            if self.flags[v as usize] & START == 0 && self.try_candidate(v) {
                self.stats.table_entries += 1;
            }
        }
    }

    /// Reads the jump table at `base` (used by the `push [..]; ret` at `site`). An entry that
    /// starts like a routine is tried now; others wait in `weak` (see [`Walker::routine_start`]).
    fn scan_table(&mut self, site: u16, base: u16) {
        self.tables_done.insert(site);
        self.stats.table_sites += 1;
        let mut misses = 0;
        for i in 0..MAX_TABLE as u32 {
            let cell = base as u32 + 2 * i;
            if cell + 1 > 0xFFFF || cell < self.lo as u32 || self.flags[cell as usize] | self.flags[cell as usize + 1] != 0 {
                break;
            }
            let v = self.bus.peek16(cell as u16);
            let ok = if self.flags[v as usize] & START != 0 {
                true
            } else if !self.routine_start(v) {
                if v >= self.lo && !self.tried.contains(&v) {
                    self.weak.insert(v);
                }
                false
            } else {
                self.try_candidate(v)
            };
            if ok {
                self.stats.table_entries += 1;
                misses = 0;
            } else {
                // Some bad entries are allowed: tables mix procedure addresses with parameter
                // addresses (A9L 0x7196: 905a, a calibration address), and an index may start
                // past the first entries (HOG0's task table at 0x2284).
                misses += 1;
                if misses == MAX_TABLE_MISSES {
                    break;
                }
            }
        }
    }

    /// Whether the bytes before `v` end a routine (`ret`, `reti`, FF padding, `sjmp`, `jump`),
    /// as they do before most routines a table points to (95 of A9L's 108 table targets). A
    /// table entry that is not, such as the console entry 0xC006 in AKC0 (inside `call 6649`
    /// at 0xC005), is tried only after everything else, so that real code claims its bytes
    /// first.
    fn routine_start(&self, v: u16) -> bool {
        if v < self.lo.wrapping_add(3) {
            return false;
        }
        let b = |k: u16| self.bus.peek8(v - k);
        matches!(b(1), 0xF0 | 0xF1 | 0xFF) || (0x20..=0x27).contains(&b(2)) || b(3) == 0xE7
    }

    fn commit(&mut self, list: &[(u16, u8)]) {
        for &(a, len) in list {
            self.flags[a as usize] |= START;
            for i in 0..len as u16 {
                self.flags[a.wrapping_add(i) as usize] |= CODE;
            }
        }
    }

    /// Walks a candidate entry on its own and keeps it if it passes (see the module docs).
    fn try_candidate(&mut self, v: u16) -> bool {
        if v < self.lo || self.flags[v as usize] & START != 0 {
            return false;
        }
        if self.flags[v as usize] & CODE != 0 || !self.tried.insert(v) {
            return false;
        }
        // Stricter than for direct targets: the bytes from the candidate alone must not look like
        // fill or a repeating table (BAN1 has a table of console entries; one, 0xC006, points
        // into its calibration at 00 00 .. FF 80 00 80 00, which decodes cleanly).
        if v as u32 + FILL_WINDOW as u32 > 0x10000 || self.periodic(v) {
            self.stats.rejected += 1;
            return false;
        }
        match self.explore(v, true) {
            Some(list) => {
                self.commit(&list);
                true
            }
            None => {
                self.stats.rejected += 1;
                false
            }
        }
    }

    /// A direct jump or call target in fill is outside the program (A9L calls a console at
    /// 0xD006 and pushes 0xD009; in its 32 KB image that is FF). It is not followed or run.
    fn outside(&mut self, t: u16) -> bool {
        let out = t < self.lo || (self.flags[t as usize] & START == 0 && self.looks_like_fill(t));
        self.stats.outside += out as usize;
        out
    }

    /// Whether `v` sits inside fill: the 32 bytes before it and the 32 bytes from it both
    /// repeat with a period of 1, 2 or 4 bytes in at least 60 % of places. EPROM fill does
    /// (FF, F0F0, D0D6 with a few bits flipped, A0BFA0AE). Code does not: the highest share in
    /// a window starting at any instruction in the A9L listing is 46 %. Both sides are tested
    /// because real code ends in FF padding (`ret` then FF) and starts after it.
    /// An address too close to either end of the ROM to test counts as fill only at the top.
    fn looks_like_fill(&self, v: u16) -> bool {
        if v as u32 + FILL_WINDOW as u32 > 0x10000 {
            return true;
        }
        if (v as u32) < self.lo as u32 + FILL_WINDOW as u32 {
            return false;
        }
        self.periodic(v) && self.periodic(v - FILL_WINDOW)
    }

    fn periodic(&self, v: u16) -> bool {
        let w: Vec<u8> = (0..FILL_WINDOW).map(|i| self.bus.peek8(v + i)).collect();
        [1usize, 2, 4].iter().any(|&p| {
            let same = (p..w.len()).filter(|&i| w[i] == w[i - p]).count();
            same * 100 >= FILL_PERCENT * (w.len() - p)
        })
    }

    /// The instructions reachable from `entry` that are not reached yet, as (address, length).
    ///
    /// For the reset walk (`speculative` false) paths that hit an illegal opcode or run off the
    /// end of memory just stop (and are counted). A candidate (`speculative`) is rejected
    /// (`None`) if any path hits an illegal opcode, runs off the end of memory or starts an
    /// instruction inside another one; if no path returns or joins reached code; if it adds
    /// fewer than 3 instructions without joining reached code; or if more than 1 in
    /// [`ODD_PER`] of its instructions is unusual (a word register at an odd address, a `skip`,
    /// a `reti` outside an interrupt routine). The last two reject the short runs that random
    /// calibration bytes decode to (`tests/identity.rs`
    /// `calibration_bytes_do_not_move_the_strategy_id`).
    fn explore(&mut self, entry: u16, speculative: bool) -> Option<Vec<(u16, u8)>> {
        let mut new: Vec<(u16, u8)> = Vec::new();
        let mut local: HashMap<u16, u8> = HashMap::new();
        // Bytes claimed by `new`, to detect clashes inside the candidate itself.
        let mut claimed: HashMap<u16, u16> = HashMap::new();
        let mut work = vec![entry];
        // Whether some path returns (`ret`/`reti`) or joins reached code, and whether one joins.
        let mut ends = false;
        let mut joins = false;
        // Unusual instructions (see `ODD_PER`).
        let mut odd = 0;
        while let Some(a) = work.pop() {
            if self.flags[a as usize] & START != 0 {
                ends = true;
                joins = true;
                continue;
            }
            if local.contains_key(&a) {
                continue;
            }
            if a < self.lo {
                if speculative {
                    return None;
                }
                continue;
            }
            let ins = self.ins(a);
            if a as u32 + ins.len as u32 > 0x10000 {
                if speculative {
                    return None;
                }
                continue;
            }
            if matches!(ins.kind, Kind::Illegal(_)) {
                if speculative {
                    return None;
                }
                self.stats.illegal_stops += 1;
                continue;
            }
            odd += (odd_word_register(&ins) || matches!(ins.kind, Kind::Skip) || (matches!(ins.kind, Kind::Reti) && !self.isr)) as usize;
            // Clash: a byte of this instruction already belongs to another instruction. One
            // overlap is code: an entry one byte into a signed (FE-prefixed) multiply or divide
            // runs the unsigned form on the same bytes (HOG0 0x9248 `sml2w` and 0x9249 `ml2w`).
            let fe_pair = |x: u16, y: u16| (x.wrapping_add(1) == y && self.bus.peek8(x) == 0xFE) || (y.wrapping_add(1) == x && self.bus.peek8(y) == 0xFE);
            let owner = |b: u16| {
                if self.flags[b as usize] & CODE == 0 {
                    return claimed.get(&b).copied();
                }
                (0..7u16).map(|k| b.wrapping_sub(k)).find(|&s| self.flags[s as usize] & START != 0)
            };
            let clash = (0..ins.len as u16).any(|i| owner(a + i).is_some_and(|s| s != a && !fe_pair(s, a)));
            if clash {
                if speculative {
                    return None;
                }
                self.stats.conflicts += 1;
            }
            local.insert(a, ins.len);
            for i in 0..ins.len as u16 {
                claimed.entry(a + i).or_insert(a);
            }
            new.push((a, ins.len));
            ends |= matches!(ins.kind, Kind::Ret | Kind::Reti);
            if speculative && new.len() > MAX_CANDIDATE {
                return None;
            }
            for n in self.successors(&ins) {
                match n {
                    Next::To(t) => work.push(t),
                    Next::OffEnd => {
                        if speculative {
                            return None;
                        }
                    }
                }
            }
        }
        if speculative && (!ends || (new.len() < 3 && !joins) || odd * ODD_PER > new.len()) {
            return None;
        }
        Some(new)
    }

    fn successors(&mut self, ins: &Instr) -> Vec<Next> {
        let next = ins.addr as u32 + ins.len as u32;
        let to = |t: u32| if t > 0xFFFF { Next::OffEnd } else { Next::To(t as u16) };
        match ins.kind {
            Kind::Skip => vec![to(ins.addr as u32 + 2)],
            Kind::Sjmp { target } | Kind::Jump { target } => {
                if self.outside(target) {
                    vec![]
                } else {
                    vec![Next::To(target)]
                }
            }
            Kind::Scall { target } | Kind::Call { target } => {
                if next > 0xFFFF {
                    return vec![Next::OffEnd];
                }
                if self.outside(target) {
                    return vec![to(next)];
                }
                match self.args_at(ins.addr, target, next as u16) {
                    CallEnd::Returns(n) => vec![Next::To(target), to(next + n as u32)],
                    CallEnd::Abandons(_) => vec![Next::To(target)],
                    CallEnd::Unknown => vec![Next::To(target), to(next)],
                }
            }
            Kind::JBit { target, .. } | Kind::Jcc { target, .. } | Kind::Djnz { target, .. } => {
                if self.outside(target) {
                    vec![to(next)]
                } else {
                    vec![Next::To(target), to(next)]
                }
            }
            Kind::Ret | Kind::Reti | Kind::Illegal(_) => vec![],
            _ => vec![to(next)],
        }
    }

    /// How the call at `site` comes back (cached per site: argument counts are per call site,
    /// since a routine may be entered with its arguments already partly read).
    fn args_at(&mut self, site: u16, callee: u16, ret: u16) -> CallEnd {
        if let Some(&e) = self.args.get(&site) {
            return e;
        }
        let e = self.sandbox(callee, ret);
        self.stats.sandbox_runs += 1;
        self.args.insert(site, e);
        e
    }

    /// Runs `callee` from reset state with `ret` as its return address and reports how it
    /// came back (see [`CallEnd`]).
    fn sandbox(&self, callee: u16, ret: u16) -> CallEnd {
        if callee < self.lo {
            return CallEnd::Unknown;
        }
        let mut cpu = self.template.clone();
        let entry_sp = SANDBOX_SP - 4;
        cpu.bus.write16(SANDBOX_SP - 2, 0xFFFE);
        cpu.bus.write16(entry_sp, ret);
        cpu.bus.write16(SP_ADDR, entry_sp);
        cpu.pc = callee;
        for _ in 0..SANDBOX_STEPS {
            let is_ret = matches!(cpu.decode_at(cpu.pc).kind, Kind::Ret);
            let sp = cpu.sp();
            if is_ret && sp == entry_sp + 2 {
                // Returning through the slot above ours: the callee dropped its own return
                // address and goes back to its caller's caller (A9L Test_IO at 0x7a76 does,
                // after reading four argument bytes). The slot still holds what it last held.
                let d = cpu.bus.peek16(entry_sp).wrapping_sub(ret);
                return CallEnd::Abandons(if d <= MAX_ARGS { d as u8 } else { 0 });
            }
            match cpu.step() {
                Event::Illegal { .. } | Event::WatchdogReset => return CallEnd::Unknown,
                _ => {}
            }
            // Back in the caller. Usually through our slot (A9L Get_par at 0x3695 pops it,
            // advances it past the arguments and pushes it back first). A routine may also
            // replace the slot and return to the call's own return address through the slot
            // below (A9L Sub40 at 0x6f4e).
            let d = cpu.pc.wrapping_sub(ret);
            if is_ret && sp == entry_sp {
                // Through our slot but somewhere else: the callee replaced its return address
                // (ANY1 0x3979 pushes 0x366b in its place after reading four argument bytes),
                // so control never comes back after the call.
                return if d <= MAX_ARGS { CallEnd::Returns(d as u8) } else { CallEnd::Abandons(0) };
            }
            if is_ret && d == 0 {
                return CallEnd::Returns(0);
            }
        }
        CallEnd::Unknown
    }

    /// Immediates pushed by reached code that point into the ROM, not yet tried.
    fn pushed_targets(&self) -> Vec<u16> {
        let mut v = Vec::new();
        for a in 0..=0xFFFFu32 {
            let a = a as u16;
            if self.flags[a as usize] & START == 0 {
                continue;
            }
            if let Kind::Push { a: AOp::Imm(t) } = self.ins(a).kind {
                if t >= self.lo && self.flags[t as usize] & START == 0 && !self.tried.contains(&t) {
                    v.push(t);
                }
            }
        }
        v
    }

    /// The lowest computed-jump site (`push [..]` followed by `ret`) not yet scanned whose table
    /// base is known: (site, base).
    fn next_table(&mut self) -> Option<(u16, u16)> {
        for a in 0..=0xFFFFu32 {
            let a = a as u16;
            if self.flags[a as usize] & START == 0 || self.tables_done.contains(&a) {
                continue;
            }
            let ins = self.ins(a);
            let Kind::Push { a: op } = ins.kind else { continue };
            let (reg, disp) = match op {
                AOp::Indirect(r) | AOp::IndirectInc(r) => (r, 0u16),
                AOp::ShortIdx(r, d) => (r, d as i16 as u16),
                AOp::LongIdx(r, d) => (r, d),
                _ => continue,
            };
            if !self.ret_follows(a.wrapping_add(ins.len as u16)) {
                continue;
            }
            let base = match op {
                AOp::LongIdx(_, d) => Some(d),
                _ => self.register_constant(a, reg).map(|b| b.wrapping_add(disp)),
            };
            match base {
                Some(b) if b >= self.lo => return Some((a, b)),
                _ => {
                    self.tables_done.insert(a);
                }
            }
        }
        None
    }

    /// A `ret` within 12 instructions from `a`, along the fall-through path, before any
    /// unconditional jump, call or stack use other than pushing a constant. LHBL sets six base
    /// registers between its `push [R30]` and the `ret`; ANTI tests a flag and may push one more
    /// return address (`jnb B0,Reb,2174; an2b Reb,fe; push 7915; ret`).
    fn ret_follows(&self, mut a: u16) -> bool {
        for _ in 0..12 {
            let ins = self.ins(a);
            match ins.kind {
                Kind::Ret => return true,
                Kind::Unary { .. } | Kind::Shift { .. } | Kind::Alu2 { .. } | Kind::Alu3 { .. } | Kind::Ld { .. } | Kind::St { .. } | Kind::Nop | Kind::Di | Kind::Ei | Kind::Clc | Kind::Stc => {}
                Kind::Jcc { .. } | Kind::JBit { .. } | Kind::Push { a: AOp::Imm(_) } => {}
                _ => return false,
            }
            a = a.wrapping_add(ins.len as u16);
        }
        false
    }

    /// The constant a word register was given just before `site` (`ldw R,#k`, or a table base
    /// added with `ad2w R,#k` / `ad3w R,Rx,#k`), looking back through straight-line code. Any
    /// other write to the register first means the base is not a constant here.
    fn register_constant(&self, site: u16, reg: u8) -> Option<u16> {
        let mut a = site;
        for _ in 0..8 {
            // The reached instruction that ends where `a` starts.
            let prev = (1..=7u16).map(|n| a.wrapping_sub(n)).find(|&p| self.flags[p as usize] & START != 0 && p.wrapping_add(self.ins(p).len as u16) == a)?;
            let ins = self.ins(prev);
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
}

/// Whether `ins` names a word or double-word register at an odd address (as a direct operand,
/// destination or source). The 8061 aligns word registers, so real code rarely does this (FACT:
/// in the 113 public images the walk reaches such instructions in only 7, 1-4 each, and at least
/// AKC0 0xB464 is a real patch); bytes that are not code often do.
pub fn odd_word_register(ins: &Instr) -> bool {
    let odd = |r: u8| r & 1 == 1;
    let wide = |s: Size| s != Size::Byte;
    let a_odd = |a: AOp| matches!(a, AOp::Direct(r) if odd(r));
    match ins.kind {
        Kind::Unary { size, reg, .. } | Kind::Shift { size, reg, .. } => wide(size) && odd(reg),
        Kind::Norm { reg, .. } => odd(reg),
        Kind::Alu3 { op, size, a, b, d } => (wide(size) && (odd(b) || a_odd(a))) || ((wide(size) || op == AluOp::Mul) && odd(d)),
        Kind::Alu2 { op, size, a, b } => (wide(size) && a_odd(a)) || ((wide(size) || matches!(op, AluOp::Mul | AluOp::Div)) && odd(b)),
        Kind::Ld { kind, a, b } => match kind {
            LdKind::Ldw => odd(b) || a_odd(a),
            LdKind::Ldzbw | LdKind::Ldsbw => odd(b),
            LdKind::Ldb => false,
        },
        Kind::St { size, a, b } => wide(size) && (odd(b) || a_odd(a)),
        Kind::Push { a } | Kind::Pop { a } => a_odd(a),
        _ => false,
    }
}
