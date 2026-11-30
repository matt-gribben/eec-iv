//! Calibration tables and functions as tuning software shows them (2-D maps with labelled axes and
//! engineering units, 1-D curves), with a live cursor showing where the strategy is reading.
//!
//! Two layers, so every EEC-IV ROM gets something:
//!
//! 1. **Lookup hooks, any ROM.** The table and function lookup routines are shared EEC-IV library
//!    code. [`find_hooks`] locates them by their instruction pattern (the 2-D routine is found in
//!    all 113 public EEC-IV images in the corpus, the 1-D ones in 96) and takes the registers
//!    from the matched operands. [`TableCursor`] then records every lookup the strategy makes:
//!    table address, column count, the highest row read, and the fractional position. That is a
//!    "discovered tables" view with no definition at all.
//! 2. **Definitions, where known.** A [`Definition`] names tables and curves and gives axes and
//!    units. Each comes from a strategy ledger (`crate::ledger`, read from a library folder at run
//!    time; GUFB's holds the A9L definition). A definition applies to
//!    the strategy (`identity::StrategyKey`: the hash of the program and the identity scheme) its
//!    ledger is keyed by ([`Definition::applies_to`]).
//!    [`match_definition`] also reports an image close to a verified strategy (a patched copy)
//!    as related, without applying the definition to it. A defined table is *confirmed* once
//!    the cursor sees the strategy look it up with the same column count, which catches a
//!    definition applied to the wrong image.
//!
//! [`TableCursor::observe`] must run before every instruction; it costs a few compares.

use crate::addr::Addr;
use crate::bus::Bus;
use crate::cpu::Cpu;
use crate::decode::Kind;
use crate::identity::{self, CodeDiff, CodeMap, CodeSignature, Identity, StrategyKey};
use crate::ledger::{LedgerMatch, Registry};

// ------------------------------------------------------------------------- lookup hooks

/// UTabLookUp: `ml3b Rt,Rn,Rr; ad2b Rt,Rc; jnc +2; incb Rt+1; ad2w Rb,Rt` with the table base in
/// Rb, the column count in Rn, and 8.8 positions in Rc:Rc-1 (column) and Rr:Rr-1 (row). The
/// 8065 families fold the carry into `adcb Rt+1,R0` in place of `jnc +2; incb Rt+1`
/// (key-census.md §3.1); both shapes are the same routine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableHook {
    /// The code bank of `pc` (8 on an 8061, whose one space is bank 8).
    pub bank: u8,
    pub pc: u16,
    pub col: u8,
    pub row: u8,
    pub ncols: u8,
    pub base: u8,
}

/// A 1-D function search (UUbyteLu / UUWordLu): `cmp Rin,[Rp+step]; ...; ad2w Rp,step; sjmp`.
/// Rp points at the function on entry and at the bracketing pair when the search ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FuncHook {
    /// The code bank of the routine (8 on an 8061).
    pub bank: u8,
    /// The compare that starts each search step (the routine's entry).
    pub entry: u16,
    /// The `sjmp` back to `entry` (a pass through `entry` from here is not a new lookup).
    pub loop_back: u16,
    /// First instruction after the search.
    pub end: u16,
    pub ptr: u8,
    pub input: u8,
    pub word: bool,
    /// Flags register and bits the caller sets for a signed input (tested by the search, still
    /// set at `end`) and a signed output (A9L: Ree bits 5 and 4, Signdslp and Signdy).
    pub flags: u8,
    pub x_signed_bit: u8,
    pub y_signed_bit: Option<u8>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hooks {
    pub table: Option<TableHook>,
    pub byte_fn: Option<FuncHook>,
    pub word_fn: Option<FuncHook>,
}

/// Each code bank's ROM from `rom_start` to 0xFFFF: the one plain space on an 8061 (bank 8),
/// every bank the image holds on an 8065.
fn rom_banks(bus: &Bus) -> Vec<(u8, u16, Vec<u8>)> {
    let start = bus.rom_start;
    match bus.x65.as_deref() {
        None => vec![(crate::image::BOOT_BANK, start, (start as u32..=0xFFFF).map(|a| bus.peek8(a as u16)).collect())],
        Some(x) => (0..16u8).filter(|&b| x.has_bank(b)).map(|b| (b, start, (start as u32..=0xFFFF).map(|a| bus.rom65(b, a as u16)).collect())).collect(),
    }
}

/// Finds the lookup routines in the loaded image, over every code bank (EEC-V V3d: the 8065
/// families keep them in bank 8 or 9). Each is reported only if its pattern occurs exactly once
/// in the image. Pattern-driven, for any strategy: the 2-D routine in either carry shape, the
/// 1-D searches with any `jb` testing the input sign (PYAF2 tests `B3,RA5`, the others `B5`).
pub fn find_hooks(bus: &Bus) -> Hooks {
    let banks = rom_banks(bus);
    let mut table = Vec::new();
    let mut byte_fn = Vec::new();
    let mut word_fn = Vec::new();
    for (bank, start, rom) in &banks {
        let (bank, start) = (*bank, *start);
        let at = |i: usize| start.wrapping_add(i as u16);
        for i in 0..rom.len().saturating_sub(14) {
            let b = &rom[i..i + 14];
            // ml3b Rt,Rn,Rr is 5c r n t (A9L: 5c 33 34 36) | 74 c t | d3 02 | 17 t+1 | 64 t base
            let jnc_shape = b[7] == 0xD3 && b[8] == 0x02 && b[9] == 0x17 && b[10] == b[3].wrapping_add(1) && b[11] == 0x64 && b[12] == b[3];
            // ... | 74 c t | b4 00 t+1 | 64 t base (adcb Rt+1,R0)
            let adcb_shape = b[7] == 0xB4 && b[8] == 0x00 && b[9] == b[3].wrapping_add(1) && b[10] == 0x64 && b[11] == b[3];
            if b[0] == 0x5C && b[4] == 0x74 && b[6] == b[3] {
                if jnc_shape {
                    table.push(TableHook { bank, pc: at(i), row: b[1], ncols: b[2], col: b[5], base: b[13] });
                } else if adcb_shape {
                    table.push(TableHook { bank, pc: at(i), row: b[1], ncols: b[2], col: b[5], base: b[12] });
                }
            }
        }
        let funcs = |op: u8, step: u8, out: &mut Vec<FuncHook>| {
            for i in 0..rom.len().saturating_sub(19) {
                let b = &rom[i..i + 19];
                // cmp Rin,[Rp+step] | jb Bx,flags,+4 | jc +10 | sjmp +2 | jge +6 | ad2w Rp,step | sjmp entry
                if b[0] == op && b[2] == step && b[4] & 0xF8 == 0x38 && b[6] == 0x04 && b[7..13] == [0xDB, 0x0A, 0x20, 0x02, 0xD6, 0x06] && b[13] == 0x65 && b[14] == step && b[15] == 0x00 && b[16] == b[1] && b[17..19] == [0x27, 0xED] {
                    let (flags, x_bit) = (b[5], b[4] & 7);
                    // The output sign is tested after the search: the next `jb Bk,flags` with k != x_bit.
                    let tail = &rom[i + 19..(i + 64).min(rom.len())];
                    let y_bit = tail.windows(2).find(|w| w[0] & 0xF8 == 0x38 && w[1] == flags && w[0] & 7 != x_bit).map(|w| w[0] & 7);
                    out.push(FuncHook { bank, entry: at(i), loop_back: at(i + 17), end: at(i + 19), ptr: b[1], input: b[3], word: op == 0x8B, flags, x_signed_bit: x_bit, y_signed_bit: y_bit });
                }
            }
        };
        funcs(0x9B, 2, &mut byte_fn);
        funcs(0x8B, 4, &mut word_fn);
    }
    fn one<T>(v: Vec<T>) -> Option<T> {
        if v.len() == 1 { v.into_iter().next() } else { None }
    }
    Hooks { table: one(table), byte_fn: one(byte_fn), word_fn: one(word_fn) }
}

/// The bank a lookup routine's unprefixed table reads go to: the data bank (the low nibble of
/// SFR 0x11 while expansion is on, else bank 8; key-census.md §3.3); `None` on an 8061.
fn data_bank(cpu: &Cpu) -> Option<u8> {
    cpu.bus.x65.as_deref().map(|x| x.bank_for(crate::bus65::Space::Data))
}

/// The latest lookup of one 2-D table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// The bank the table was read in (the data bank of the lookup; `None` on an 8061).
    pub bank: Option<u8>,
    /// Fractional row and column positions (row 0 = the first breakpoint).
    pub row: f64,
    pub col: f64,
    /// Column count the strategy passed.
    pub ncols: u8,
    /// Highest row index read with any weight.
    pub max_row: u8,
    /// Machine state of the latest lookup.
    pub state: u64,
    pub count: u64,
}

/// The latest search of one 1-D function.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FuncHit {
    /// The bank the function was read in (`None` on an 8061).
    pub bank: Option<u8>,
    /// Raw input (byte or word, as the function stores X).
    pub input: u16,
    pub word: bool,
    /// Signed X and Y, as the caller asked for them (`None`: the output sign bit was not found).
    pub x_signed: bool,
    pub y_signed: Option<bool>,
    pub state: u64,
    pub count: u64,
}

/// Every lookup the strategy makes, by table or function address.
#[derive(Clone, Debug, Default)]
pub struct TableCursor {
    hooks: Hooks,
    rom_start: u16,
    hits: Vec<(u16, Hit)>,
    fn_hits: Vec<(u16, FuncHit)>,
    /// 1-D searches in progress: (stack pointer during the search, function start). An interrupt
    /// can stop a search and return into its loop; the stack pointer is the same when it
    /// returns, so the search keeps its start instead of taking the advanced pointer as a new
    /// one. An interrupt handler's own search runs at a lower stack pointer and has its own entry.
    /// The third field is the top of the stack when the search started ([`stack_top`]).
    active: Vec<(u16, u16, [u16; 3])>,
    /// Where each lookup was called from: (table or function address, return address on the
    /// stack at the lookup), at most [`MAX_CALLERS`] per address, in the order first seen. On an
    /// 8065 the return carries the program bank the lookup ran in (a `ret` keeps the bank, so a
    /// caller that returns there is in it).
    callers: Vec<(u16, Addr)>,
    /// The two stack words under the top at each lookup, kept as [`callers`](Self::callers) is: a
    /// lookup entry that pushes before it reaches the hook (an 8065's `pushp` entries) leaves the
    /// return address there ([`TableCursor::deeper_returns`]), with the caller's bank in the PSW
    /// image above it.
    deeper: Vec<(u16, Addr)>,
    last_pc: u16,
}

/// Call sites kept per table or function (A9L's most called function, the RPM normaliser
/// 0x8CDE, has 8).
pub const MAX_CALLERS: usize = 32;

/// Bytes per point of a byte (X, Y) or word (X, Y) function.
fn fn_step(word: bool) -> u16 {
    if word { 4 } else { 2 }
}

/// Points a search can step over before it is not the same search (functions here are at most
/// 64 points, see [`read_function`]).
const MAX_FN_POINTS: u16 = 64;

impl TableCursor {
    /// A cursor for the image on `bus` (finds its lookup routines).
    pub fn for_image(bus: &Bus) -> TableCursor {
        TableCursor { hooks: find_hooks(bus), rom_start: bus.rom_start, ..TableCursor::default() }
    }

    pub fn hooks(&self) -> Hooks {
        self.hooks
    }

    /// Records the lookup about to run, if PC is at one of the hooks.
    #[inline]
    pub fn observe(&mut self, cpu: &Cpu) {
        let pc = cpu.pc;
        if let Some(h) = self.hooks.table {
            if pc == h.pc && cpu.fetch_bank() == h.bank {
                self.record_table(cpu, h);
            }
        }
        for h in [self.hooks.byte_fn, self.hooks.word_fn].into_iter().flatten() {
            if pc == h.entry && self.last_pc != h.loop_back && cpu.fetch_bank() == h.bank {
                self.enter_fn(cpu, h);
            } else if pc == h.end && cpu.fetch_bank() == h.bank {
                self.record_fn(cpu, h);
            }
        }
        self.last_pc = pc;
    }

    /// The search entry reached other than by its own loop: a new search, or an interrupt
    /// returning into one (the previous instruction was the handler's `reti`).
    #[cold]
    fn enter_fn(&mut self, cpu: &Cpu, h: FuncHook) {
        let sp = cpu.sp();
        // Searches at a lower stack pointer belong to handlers that have returned (or to a
        // machine that was reset); they cannot finish any more.
        self.active.retain(|&(s, _, _)| s >= sp);
        let ptr = cpu.bus.peek16(h.ptr as u16);
        let step = fn_step(h.word);
        if let Some(i) = self.active.iter().position(|&(s, _, _)| s == sp) {
            let start = self.active[i].1;
            let k = ptr.wrapping_sub(start);
            if ptr >= start && k.is_multiple_of(step) && k / step < MAX_FN_POINTS {
                return; // resumed: the pointer has only moved along the same function
            }
            self.active.swap_remove(i);
        }
        // The search routines are entered by a call (through a short entry that sets the sign
        // flags), so the top of the stack is the caller's return address.
        self.active.push((sp, ptr, stack_top(cpu)));
    }

    #[cold]
    fn add_caller(&mut self, cpu: &Cpu, addr: u16, words: [u16; 3]) {
        let keep = |v: &mut Vec<(u16, Addr)>, ret: Addr| {
            if !v.contains(&(addr, ret)) && v.iter().filter(|c| c.0 == addr).count() < MAX_CALLERS {
                v.push((addr, ret));
            }
        };
        let bank = cpu.bus.x65.is_some().then(|| cpu.fetch_bank());
        keep(&mut self.callers, Addr { bank, addr: words[0] });
        // A word under a PSW image an entry pushed returns into the bank the image's MB field
        // names: the caller's (a `rombank n; call` changes MB only after the next instruction,
        // the entry's `pushp`). Under any other word the bank is not known.
        let under = |w: u16| bank.and(psw_bank(w));
        keep(&mut self.deeper, Addr { bank: under(words[0]), addr: words[1] });
        keep(&mut self.deeper, Addr { bank: under(words[1]), addr: words[2] });
    }

    #[cold]
    fn record_table(&mut self, cpu: &Cpu, h: TableHook) {
        let b = &cpu.bus;
        let table = b.peek16(h.base as u16);
        if table < self.rom_start {
            return; // e.g. A9L's adaptive fuel points the routine at register pairs
        }
        let pos = |int: u8| b.peek8(int as u16) as f64 + b.peek8(int.wrapping_sub(1) as u16) as f64 / 256.0;
        let (row, col) = (pos(h.row), pos(h.col));
        let ncols = b.peek8(h.ncols as u16);
        let state = b.periph.states;
        // The lookup reads row + 1 too, but with no weight when the position is exact.
        let max_row = (row as u8).saturating_add((row.fract() > 0.0) as u8);
        // The table routine is entered by a call (through a short entry such as UTabLu16), so
        // the top of the stack is the caller's return address.
        let ret = stack_top(cpu);
        let bank = data_bank(cpu);
        match self.hits.iter_mut().find(|(a, _)| *a == table) {
            Some((_, hit)) => *hit = Hit { bank, row, col, ncols, max_row: hit.max_row.max(max_row), state, count: hit.count + 1 },
            None => self.hits.push((table, Hit { bank, row, col, ncols, max_row, state, count: 1 })),
        }
        self.add_caller(cpu, table, ret);
    }

    #[cold]
    fn record_fn(&mut self, cpu: &Cpu, h: FuncHook) {
        let sp = cpu.sp();
        let Some(i) = self.active.iter().position(|&(s, _, _)| s == sp) else {
            return; // the search started before the cursor was watching
        };
        let (_, start, ret) = self.active.swap_remove(i);
        if start < self.rom_start {
            return;
        }
        let b = &cpu.bus;
        let input = if h.word { b.peek16(h.input as u16) } else { b.peek8(h.input as u16) as u16 };
        let state = b.periph.states;
        let f = b.peek8(h.flags as u16);
        let x_signed = f >> h.x_signed_bit & 1 == 1;
        let y_signed = h.y_signed_bit.map(|k| f >> k & 1 == 1);
        let bank = data_bank(cpu);
        let hit = |count| FuncHit { bank, input, word: h.word, x_signed, y_signed, state, count };
        match self.fn_hits.iter_mut().find(|(a, _)| *a == start) {
            Some((_, old)) => *old = hit(old.count + 1),
            None => self.fn_hits.push((start, hit(1))),
        }
        self.add_caller(cpu, start, ret);
    }

    pub fn get(&self, table: u16) -> Option<Hit> {
        self.hits.iter().find(|(a, _)| *a == table).map(|&(_, h)| h)
    }

    pub fn get_fn(&self, func: u16) -> Option<FuncHit> {
        self.fn_hits.iter().find(|(a, _)| *a == func).map(|&(_, h)| h)
    }

    /// Every table looked up so far, by address.
    pub fn tables(&self) -> Vec<(u16, Hit)> {
        let mut v = self.hits.clone();
        v.sort_by_key(|&(a, _)| a);
        v
    }

    /// Every function searched so far, by address.
    pub fn functions(&self) -> Vec<(u16, FuncHit)> {
        let mut v = self.fn_hits.clone();
        v.sort_by_key(|&(a, _)| a);
        v
    }

    /// The return addresses the lookups of `addr` (a table or a function) came back to, ascending.
    /// [`call_site`] turns one into the call instruction before it.
    pub fn callers(&self, addr: u16) -> Vec<u16> {
        let mut v: Vec<u16> = self.callers.iter().filter(|c| c.0 == addr).map(|c| c.1.addr).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// The return addresses at the top of the stack at the lookups of `addr`, ascending, each in
    /// the program bank the lookup ran in on an 8065.
    pub fn returns(&self, addr: u16) -> Vec<Addr> {
        let mut v: Vec<Addr> = self.callers.iter().filter(|c| c.0 == addr).map(|c| c.1).collect();
        v.sort_unstable();
        v
    }

    /// The two stack words under the return address at the lookups of `addr`, ascending: where a
    /// lookup entry pushed before the hook (`pushp` on an 8065), its caller's return address is
    /// one of them, with the caller's bank from the PSW image above it (`None` where the word
    /// above is no PSW image, and on an 8061). Not every word is a return address; match them to
    /// call instructions.
    pub fn deeper_returns(&self, addr: u16) -> Vec<Addr> {
        let mut v: Vec<Addr> = self.deeper.iter().filter(|c| c.0 == addr).map(|c| c.1).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Forgets the lookups (after a reset); the hooks stay.
    pub fn clear(&mut self) {
        self.hits.clear();
        self.fn_hits.clear();
        self.active.clear();
        self.callers.clear();
        self.deeper.clear();
        self.last_pc = 0;
    }
}

/// The program bank an 8065 PSW image names (MB, bits 13-10), or `None` when `w` is no PSW
/// image (bit 14 reads 1 in every image, FACT: HWREF Fig 6-5).
fn psw_bank(w: u16) -> Option<u8> {
    (w & 0x4000 != 0).then_some(((w >> 10) & 0xF) as u8)
}

/// The top three words of the stack (the return address first, where the lookup was called).
fn stack_top(cpu: &Cpu) -> [u16; 3] {
    let sp = cpu.sp();
    let b = &cpu.bus;
    [b.peek16(sp), b.peek16(sp.wrapping_add(2)), b.peek16(sp.wrapping_add(4))]
}

/// The call instruction that returns to `ret`: a 3-byte `call` at `ret - 3` or a 2-byte `scall`
/// at `ret - 2`, as decoded now, with its target. When both decode, the one whose target is
/// nearer below `hook` (the lookup routine's hooked instruction) wins. `None` when neither is a
/// call (the return address was pushed some other way).
pub fn call_site(cpu: &Cpu, ret: u16, hook: u16) -> Option<(u16, u16)> {
    call_site_in(cpu, None, ret, hook)
}

/// [`call_site`] with the code decoded in `bank` (an 8065; `None`: the bank fetched from now).
pub fn call_site_in(cpu: &Cpu, bank: Option<u8>, ret: u16, hook: u16) -> Option<(u16, u16)> {
    let found = |back: u16| {
        let at = ret.wrapping_sub(back);
        let ins = match bank {
            Some(b) if cpu.bus.x65.is_some() => cpu.decode_in_bank(b, at),
            _ => cpu.decode_at(at),
        };
        match ins.kind {
            Kind::Call { target } | Kind::Scall { target } if ins.len as u16 == back => Some((at, target)),
            _ => None,
        }
    };
    let dist = |t: u16| if t <= hook { hook - t } else { u16::MAX };
    match (found(3), found(2)) {
        (Some(a), Some(b)) => Some(if dist(b.1) < dist(a.1) { b } else { a }),
        (a, b) => a.or(b),
    }
}

// ------------------------------------------------------------------------- definitions

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Spark,
    Fuel,
    Air,
    Sensor,
    /// An automatic gearbox's schedules, pressures and converter clutch.
    Transmission,
    /// On-board monitors and self-test limits.
    Diagnostics,
}

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Group::Spark => "Spark",
            Group::Fuel => "Fuel",
            Group::Air => "Air and idle",
            Group::Sensor => "Sensors",
            Group::Transmission => "Transmission",
            Group::Diagnostics => "Diagnostics",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    pub name: String,
    pub unit: String,
    /// Breakpoint values in `unit`, one per row or column, index 0 first.
    pub labels: Vec<f64>,
}

impl Axis {
    /// Position (fractional index) of `v` on the axis, as a normaliser would give it.
    pub fn position(&self, v: f64) -> f64 {
        let l = &self.labels;
        if l.len() < 2 || v <= l[0] {
            return 0.0;
        }
        for i in 0..l.len() - 1 {
            if v <= l[i + 1] {
                return i as f64 + (v - l[i]) / (l[i + 1] - l[i]);
            }
        }
        (l.len() - 1) as f64
    }

    /// Value at a fractional index.
    pub fn value_at(&self, pos: f64) -> f64 {
        let l = &self.labels;
        let i = (pos.floor().max(0.0) as usize).min(l.len().saturating_sub(2));
        match (l.get(i), l.get(i + 1)) {
            (Some(&a), Some(&b)) => a + (b - a) * (pos - i as f64).clamp(0.0, 1.0),
            (Some(&a), None) => a,
            _ => pos,
        }
    }
}

/// A 2-D table: rows × cols byte cells, row-major, row 0 at the lowest row breakpoint.
#[derive(Clone, Debug, PartialEq)]
pub struct TableDef {
    pub name: String,
    pub addr: u16,
    /// The 8065 bank the table is in (`None`: the plain space; EEC-V T1).
    pub bank: Option<u8>,
    pub group: Group,
    pub signed: bool,
    /// Engineering value = cell × `scale`.
    pub scale: f64,
    pub unit: String,
    pub decimals: usize,
    pub rows: Axis,
    pub cols: Axis,
    /// When the strategy uses it, in one short line (the UI shows it).
    pub used_when: String,
    /// Longer notes on it (the ledger entry's `note`; session output only).
    pub notes: String,
}

impl TableDef {
    pub fn nrows(&self) -> usize {
        self.rows.labels.len()
    }
    pub fn ncols(&self) -> usize {
        self.cols.labels.len()
    }
    /// Where the table is: its bank and address.
    pub fn at(&self) -> Addr {
        Addr { bank: self.bank, addr: self.addr }
    }
    /// Cell values in engineering units, row-major.
    pub fn read(&self, bus: &Bus) -> Vec<f64> {
        read_cells(bus, self.at(), self.nrows() * self.ncols(), self.signed).into_iter().map(|v| v * self.scale).collect()
    }
    /// Bilinear interpolation at a fractional row and column, as UTabLookUp does.
    pub fn interpolate(&self, cells: &[f64], row: f64, col: f64) -> f64 {
        interpolate(cells, self.ncols(), row, col)
    }
}

/// `n` byte cells from `at` (in its bank, [`Bus::peek_at`]).
pub fn read_cells(bus: &Bus, at: impl Into<Addr>, n: usize, signed: bool) -> Vec<f64> {
    let at = at.into();
    (0..n)
        .map(|i| {
            let b = bus.peek_at(at.offset(i as u16));
            if signed { b as i8 as f64 } else { b as f64 }
        })
        .collect()
}

/// Bilinear interpolation in a row-major grid of `ncols` columns.
pub fn interpolate(cells: &[f64], ncols: usize, row: f64, col: f64) -> f64 {
    if cells.is_empty() || ncols == 0 {
        return 0.0;
    }
    let nr = cells.len() / ncols;
    let r0 = (row.max(0.0).floor() as usize).min(nr - 1);
    let c0 = (col.max(0.0).floor() as usize).min(ncols - 1);
    let (r1, c1) = ((r0 + 1).min(nr - 1), (c0 + 1).min(ncols - 1));
    let (fr, fc) = ((row - r0 as f64).clamp(0.0, 1.0), (col - c0 as f64).clamp(0.0, 1.0));
    let at = |r: usize, c: usize| cells[r * ncols + c];
    let top = at(r0, c0) + (at(r0, c1) - at(r0, c0)) * fc;
    let bottom = at(r1, c0) + (at(r1, c1) - at(r1, c0)) * fc;
    top + (bottom - top) * fr
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    Byte,
    Word,
}

/// A 1-D function: (X, Y) pairs with X descending from its maximum, ending at its minimum.
#[derive(Clone, Debug, PartialEq)]
pub struct FuncDef {
    pub name: String,
    pub addr: u16,
    /// The 8065 bank the curve is in (`None`: the plain space; EEC-V T1).
    pub bank: Option<u8>,
    pub group: Group,
    pub width: Width,
    pub x_signed: bool,
    pub y_signed: bool,
    /// Engineering value = raw × scale.
    pub x_scale: f64,
    pub x_name: String,
    pub x_unit: String,
    pub y_scale: f64,
    pub y_unit: String,
    pub y_decimals: usize,
}

impl FuncDef {
    /// The curve's points in engineering units, X ascending.
    pub fn read(&self, bus: &Bus) -> Vec<(f64, f64)> {
        read_function(bus, Addr { bank: self.bank, addr: self.addr }, self.width, self.x_signed, self.y_signed).into_iter().map(|(x, y)| (x * self.x_scale, y * self.y_scale)).collect()
    }

    /// Reads a function the strategy searched, with the signs its caller used.
    pub fn read_found(bus: &Bus, addr: u16, hit: &FuncHit) -> Vec<(f64, f64)> {
        read_function(bus, Addr { bank: hit.bank, addr }, if hit.word { Width::Word } else { Width::Byte }, hit.x_signed, hit.y_signed.unwrap_or(false))
    }

    /// The raw input of a search ([`FuncHit::input`]) in engineering units.
    pub fn input_value(&self, raw: u16) -> f64 {
        let v = match (self.width, self.x_signed) {
            (Width::Byte, true) => raw as u8 as i8 as f64,
            (Width::Word, true) => raw as i16 as f64,
            _ => raw as f64,
        };
        v * self.x_scale
    }

    /// Y at `x` (engineering units), linear between points and flat beyond the ends.
    pub fn eval(points: &[(f64, f64)], x: f64) -> f64 {
        let Some(&(x0, y0)) = points.first() else { return 0.0 };
        if x <= x0 {
            return y0;
        }
        for w in points.windows(2) {
            let ((xa, ya), (xb, yb)) = (w[0], w[1]);
            if x <= xb {
                return if xb > xa { ya + (yb - ya) * (x - xa) / (xb - xa) } else { yb };
            }
        }
        points.last().map_or(0.0, |p| p.1)
    }
}

/// Raw (X, Y) pairs of a function at `addr`, X ascending.
pub fn read_function(bus: &Bus, at: impl Into<Addr>, width: Width, x_signed: bool, y_signed: bool) -> Vec<(f64, f64)> {
    let at = at.into();
    // Unbanked words read as the CPU reads them (`peek16`, the 8061 odd-address rule); a banked
    // curve's words are aligned in its bank.
    let word = |a: Addr| if a.bank.is_none() { bus.peek16(a.addr) } else { u16::from_le_bytes([bus.peek_at(a), bus.peek_at(a.offset(1))]) };
    let (step, min) = match (width, x_signed) {
        (Width::Byte, false) => (2u16, 0i64),
        (Width::Byte, true) => (2, -128),
        (Width::Word, false) => (4, 0),
        (Width::Word, true) => (4, -32768),
    };
    let mut pts = Vec::new();
    for i in 0..64u16 {
        let a = at.offset(i * step);
        let (x, y) = match width {
            Width::Byte => {
                let (x, y) = (bus.peek_at(a), bus.peek_at(a.offset(1)));
                (if x_signed { x as i8 as i64 } else { x as i64 }, if y_signed { y as i8 as f64 } else { y as f64 })
            }
            Width::Word => {
                let (x, y) = (word(a), word(a.offset(2)));
                (if x_signed { x as i16 as i64 } else { x as i64 }, if y_signed { y as i16 as f64 } else { y as f64 })
            }
        };
        pts.push((x as f64, y));
        if x <= min {
            break;
        }
    }
    pts.reverse();
    pts
}

/// Named tables and functions for a strategy.
#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    pub name: String,
    /// Where the definitions come from (shown with them).
    pub source: String,
    pub tables: Vec<TableDef>,
    pub functions: Vec<FuncDef>,
    /// The strategies the definition has been verified on, with the identity scheme they were
    /// computed by: it applies to images with exactly this program and to no others.
    pub strategies: Vec<StrategyKey>,
    /// The reached code of each verified strategy's reference image, so an image that is close
    /// to one (a patched copy) can be reported as related ([`match_definition`]).
    pub references: Vec<CodeSignature>,
}

impl Definition {
    /// Whether the image on `bus` runs one of this definition's strategies. Walks the code once
    /// (about 0.2 s); with an [`identity::Identity`] at hand use [`Definition::applies_to`].
    pub fn matches(&self, bus: &Bus) -> bool {
        self.applies_to(identity::identify(bus).key())
    }

    /// Whether the definition is verified for `strategy` (same scheme and id).
    pub fn applies_to(&self, strategy: StrategyKey) -> bool {
        self.strategies.contains(&strategy)
    }

    pub fn table_at(&self, addr: u16) -> Option<&TableDef> {
        self.tables.iter().find(|t| t.addr == addr)
    }

    pub fn function_at(&self, addr: u16) -> Option<&FuncDef> {
        self.functions.iter().find(|f| f.addr == addr)
    }
}

/// Whether the strategy has been seen looking `t` up with the definition's column count.
pub fn confirmed(t: &TableDef, cursor: &TableCursor) -> Option<bool> {
    cursor.get(t.addr).map(|h| h.ncols as usize == t.ncols())
}

/// The definitions of `reg`'s ledgers, in registry order.
pub fn definitions(reg: &Registry) -> Vec<Definition> {
    reg.ledgers.iter().filter_map(|l| l.definition.clone()).collect()
}

/// The definition for the image on `bus`, if a ledger of `reg` is verified for its strategy
/// (walks the code once). Key-level: with no image file to pick a member by, it does not apply
/// `definition_differs` (F14); the session and the UI do, through
/// [`crate::ledger::StrategyLedger::withholds_definition`].
// Gate: CONSUMERS[definition] "tables::definition_for".
pub fn definition_for(reg: &Registry, bus: &Bus) -> Option<Definition> {
    definition_for_identity(reg, &identity::identify(bus))
}

/// The definition of `reg` verified for the strategy `id` names, if any. Key-level, as
/// [`definition_for`]: member-blind, so `definition_differs` (F14) is not applied here.
pub fn definition_for_identity(reg: &Registry, id: &Identity) -> Option<Definition> {
    reg.by_key(id.key()).and_then(|l| l.definition.clone())
}

/// Least [`identity::CodeDiff::similarity`] for an unverified image to be reported as related to a
/// verified strategy. FACT (public corpus): A9L2, a patched GUFB, is 0.98 from GUFB; the
/// nearest other strategies, GUF1 and GUFA, are 0.52 and 0.61.
pub const RELATED_SIMILARITY: f64 = 0.9;

/// How a ledger's definition relates to an image ([`match_definition`]).
#[derive(Clone, Debug, PartialEq)]
pub enum DefinitionMatch {
    /// The image runs a strategy the definition is verified on.
    Verified(Definition),
    /// Not verified, but the image's code is close to the verified strategy `nearest` (at least
    /// [`RELATED_SIMILARITY`]). The definition must not be applied as it is: the image may keep
    /// its tables elsewhere or use them differently.
    Related { def: Definition, nearest: String, key: StrategyKey, diff: CodeDiff },
    None,
}

impl DefinitionMatch {
    /// The definition, only when verified.
    pub fn verified(self) -> Option<Definition> {
        match self {
            DefinitionMatch::Verified(d) => Some(d),
            _ => None,
        }
    }

    /// One line for people: `verified: ...`, `nearest verified: GUFB (...), N instructions
    /// changed ...`, or `no verified definition`.
    pub fn describe(&self) -> String {
        match self {
            DefinitionMatch::Verified(d) => format!("verified: {}", d.name),
            DefinitionMatch::Related { nearest, key, diff, .. } => format!(
                "nearest verified: {nearest} ({key}), {} instructions changed ({} only in a constant), {} added, {} missing; similarity {:.3}",
                diff.changed,
                diff.changed_constant,
                diff.only_a,
                diff.only_b,
                diff.similarity()
            ),
            DefinitionMatch::None => "no verified definition".into(),
        }
    }
}

impl DefinitionMatch {
    /// The definition side of a ledger match: a verified or related ledger's definition, or
    /// `None` when the ledger has none.
    pub fn from_ledger_match(m: &LedgerMatch) -> DefinitionMatch {
        match m {
            LedgerMatch::Verified(l) => l.definition.clone().map_or(DefinitionMatch::None, DefinitionMatch::Verified),
            LedgerMatch::Related { ledger, nearest, key, diff } => match &ledger.definition {
                Some(def) => DefinitionMatch::Related { def: def.clone(), nearest: nearest.clone(), key: *key, diff: *diff },
                None => DefinitionMatch::None,
            },
            LedgerMatch::None => DefinitionMatch::None,
        }
    }
}

/// How the definitions of `reg` relate to the image on `bus`, whose code map and identity the
/// caller has already computed (one walk): verified for its strategy, related to a verified
/// strategy (a patched copy), or neither. `diff` counts the image as side `a` and the reference
/// as side `b`, so `only_a` are instructions the image adds and `only_b` ones it lacks.
// Gate: CONSUMERS[definition] "tables::match_definition".
pub fn match_definition(reg: &'static Registry, bus: &Bus, map: &CodeMap, id: &Identity) -> DefinitionMatch {
    DefinitionMatch::from_ledger_match(&reg.match_image(bus, map, id))
}

