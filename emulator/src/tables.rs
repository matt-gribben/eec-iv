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
//!    units. [`a9l`] is built from `research/05-hardware-io/a9l-tables-and-idle.md` (FACT from
//!    the listing and ROM bytes unless the research says otherwise). A definition applies to the
//!    strategies (`identity::StrategyKey`: the hash of the program and the identity scheme) it
//!    has been verified on ([`Definition::applies_to`]): for A9L, the GUFB strategy.
//!    [`match_definition`] also reports an image close to a verified strategy (a patched copy)
//!    as related, without applying the definition to it. A defined table is *confirmed* once
//!    the cursor sees the strategy look it up with the same column count, which catches a
//!    definition applied to the wrong image.
//!
//! [`TableCursor::observe`] must run before every instruction; it costs a few compares.

use crate::bus::Bus;
use crate::cpu::Cpu;
use crate::identity::{self, CodeDiff, CodeMap, CodeSignature, Identity, StrategyId, StrategyKey};

// ------------------------------------------------------------------------- lookup hooks

/// UTabLookUp: `ml3b Rt,Rn,Rr; ad2b Rt,Rc; jnc +2; incb Rt+1; ad2w Rb,Rt` with the table base in
/// Rb, the column count in Rn, and 8.8 positions in Rc:Rc-1 (column) and Rr:Rr-1 (row).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableHook {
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

/// The ROM as mapped (rom_start to 0xFFFF).
fn rom_bytes(bus: &Bus) -> (u16, Vec<u8>) {
    let start = bus.rom_start;
    (start, (start as u32..=0xFFFF).map(|a| bus.peek8(a as u16)).collect())
}

/// Finds the lookup routines in the loaded image. Each is reported only if its pattern occurs
/// exactly once.
pub fn find_hooks(bus: &Bus) -> Hooks {
    let (start, rom) = rom_bytes(bus);
    let at = |i: usize| start.wrapping_add(i as u16);
    let mut table = Vec::new();
    for i in 0..rom.len().saturating_sub(14) {
        let b = &rom[i..i + 14];
        // ml3b Rt,Rn,Rr is 5c r n t (A9L: 5c 33 34 36) | 74 c t | d3 02 | 17 t+1 | 64 t base
        if b[0] == 0x5C && b[4] == 0x74 && b[6] == b[3] && b[7] == 0xD3 && b[8] == 0x02 && b[9] == 0x17 && b[10] == b[3].wrapping_add(1) && b[11] == 0x64 && b[12] == b[3] {
            table.push(TableHook { pc: at(i), row: b[1], ncols: b[2], col: b[5], base: b[13] });
        }
    }
    let funcs = |op: u8, step: u8| {
        let mut v = Vec::new();
        for i in 0..rom.len().saturating_sub(19) {
            let b = &rom[i..i + 19];
            // cmp Rin,[Rp+step] | jb Bx,flags,+4 | jc +10 | sjmp +2 | jge +6 | ad2w Rp,step | sjmp entry
            if b[0] == op && b[2] == step && b[4] == 0x3D && b[6] == 0x04 && b[7..13] == [0xDB, 0x0A, 0x20, 0x02, 0xD6, 0x06] && b[13] == 0x65 && b[14] == step && b[15] == 0x00 && b[16] == b[1] && b[17..19] == [0x27, 0xED] {
                let (flags, x_bit) = (b[5], b[4] & 7);
                // The output sign is tested after the search: the next `jb Bk,flags` with k != x_bit.
                let tail = &rom[i + 19..(i + 64).min(rom.len())];
                let y_bit = tail.windows(2).find(|w| w[0] & 0xF8 == 0x38 && w[1] == flags && w[0] & 7 != x_bit).map(|w| w[0] & 7);
                v.push(FuncHook { entry: at(i), loop_back: at(i + 17), end: at(i + 19), ptr: b[1], input: b[3], word: op == 0x8B, flags, x_signed_bit: x_bit, y_signed_bit: y_bit });
            }
        }
        v
    };
    let byte_fn = funcs(0x9B, 2);
    let word_fn = funcs(0x8B, 4);
    fn one<T>(v: Vec<T>) -> Option<T> {
        if v.len() == 1 { v.into_iter().next() } else { None }
    }
    Hooks { table: one(table), byte_fn: one(byte_fn), word_fn: one(word_fn) }
}

/// The latest lookup of one 2-D table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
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
    active: Vec<(u16, u16)>,
    last_pc: u16,
}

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
            if pc == h.pc {
                self.record_table(cpu, h);
            }
        }
        for h in [self.hooks.byte_fn, self.hooks.word_fn].into_iter().flatten() {
            if pc == h.entry && self.last_pc != h.loop_back {
                self.enter_fn(cpu, h);
            } else if pc == h.end {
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
        self.active.retain(|&(s, _)| s >= sp);
        let ptr = cpu.bus.peek16(h.ptr as u16);
        let step = fn_step(h.word);
        if let Some(i) = self.active.iter().position(|&(s, _)| s == sp) {
            let start = self.active[i].1;
            let k = ptr.wrapping_sub(start);
            if ptr >= start && k.is_multiple_of(step) && k / step < MAX_FN_POINTS {
                return; // resumed: the pointer has only moved along the same function
            }
            self.active.swap_remove(i);
        }
        self.active.push((sp, ptr));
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
        match self.hits.iter_mut().find(|(a, _)| *a == table) {
            Some((_, hit)) => *hit = Hit { row, col, ncols, max_row: hit.max_row.max(max_row), state, count: hit.count + 1 },
            None => self.hits.push((table, Hit { row, col, ncols, max_row, state, count: 1 })),
        }
    }

    #[cold]
    fn record_fn(&mut self, cpu: &Cpu, h: FuncHook) {
        let sp = cpu.sp();
        let Some(i) = self.active.iter().position(|&(s, _)| s == sp) else {
            return; // the search started before the cursor was watching
        };
        let (_, start) = self.active.swap_remove(i);
        if start < self.rom_start {
            return;
        }
        let b = &cpu.bus;
        let input = if h.word { b.peek16(h.input as u16) } else { b.peek8(h.input as u16) as u16 };
        let state = b.periph.states;
        let f = b.peek8(h.flags as u16);
        let x_signed = f >> h.x_signed_bit & 1 == 1;
        let y_signed = h.y_signed_bit.map(|k| f >> k & 1 == 1);
        let hit = |count| FuncHit { input, word: h.word, x_signed, y_signed, state, count };
        match self.fn_hits.iter_mut().find(|(a, _)| *a == start) {
            Some((_, old)) => *old = hit(old.count + 1),
            None => self.fn_hits.push((start, hit(1))),
        }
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

    /// Forgets the lookups (after a reset); the hooks stay.
    pub fn clear(&mut self) {
        self.hits.clear();
        self.fn_hits.clear();
        self.active.clear();
        self.last_pc = 0;
    }
}

// ------------------------------------------------------------------------- definitions

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Spark,
    Fuel,
    Air,
    Sensor,
}

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Group::Spark => "Spark",
            Group::Fuel => "Fuel",
            Group::Air => "Air and idle",
            Group::Sensor => "Sensors",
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
    fn new(name: &str, unit: &str, labels: &[f64]) -> Axis {
        Axis { name: name.into(), unit: unit.into(), labels: labels.to_vec() }
    }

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
    pub group: Group,
    pub signed: bool,
    /// Engineering value = cell × `scale`.
    pub scale: f64,
    pub unit: String,
    pub decimals: usize,
    pub rows: Axis,
    pub cols: Axis,
    /// When the strategy uses it.
    pub used_when: String,
}

impl TableDef {
    pub fn nrows(&self) -> usize {
        self.rows.labels.len()
    }
    pub fn ncols(&self) -> usize {
        self.cols.labels.len()
    }
    /// Cell values in engineering units, row-major.
    pub fn read(&self, bus: &Bus) -> Vec<f64> {
        read_cells(bus, self.addr, self.nrows() * self.ncols(), self.signed).into_iter().map(|v| v * self.scale).collect()
    }
    /// Bilinear interpolation at a fractional row and column, as UTabLookUp does.
    pub fn interpolate(&self, cells: &[f64], row: f64, col: f64) -> f64 {
        interpolate(cells, self.ncols(), row, col)
    }
}

/// `n` byte cells from `addr`.
pub fn read_cells(bus: &Bus, addr: u16, n: usize, signed: bool) -> Vec<f64> {
    (0..n)
        .map(|i| {
            let b = bus.peek8(addr.wrapping_add(i as u16));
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
        read_function(bus, self.addr, self.width, self.x_signed, self.y_signed).into_iter().map(|(x, y)| (x * self.x_scale, y * self.y_scale)).collect()
    }

    /// Reads a function the strategy searched, with the signs its caller used.
    pub fn read_found(bus: &Bus, addr: u16, hit: &FuncHit) -> Vec<(f64, f64)> {
        read_function(bus, addr, if hit.word { Width::Word } else { Width::Byte }, hit.x_signed, hit.y_signed.unwrap_or(false))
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
pub fn read_function(bus: &Bus, addr: u16, width: Width, x_signed: bool, y_signed: bool) -> Vec<(f64, f64)> {
    let (step, min) = match (width, x_signed) {
        (Width::Byte, false) => (2u16, 0i64),
        (Width::Byte, true) => (2, -128),
        (Width::Word, false) => (4, 0),
        (Width::Word, true) => (4, -32768),
    };
    let mut pts = Vec::new();
    for i in 0..64u16 {
        let a = addr.wrapping_add(i * step);
        let (x, y) = match width {
            Width::Byte => {
                let (x, y) = (bus.peek8(a), bus.peek8(a.wrapping_add(1)));
                (if x_signed { x as i8 as i64 } else { x as i64 }, if y_signed { y as i8 as f64 } else { y as f64 })
            }
            Width::Word => {
                let (x, y) = (bus.peek16(a), bus.peek16(a.wrapping_add(2)));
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

/// The built-in definitions; the first verified for the image's strategy applies.
pub fn builtin() -> Vec<Definition> {
    vec![a9l()]
}

/// The definition for the image on `bus`, if a built-in one is verified for its strategy
/// (walks the code once).
pub fn definition_for(bus: &Bus) -> Option<Definition> {
    definition_for_identity(&identity::identify(bus))
}

/// The built-in definition verified for the strategy `id` names, if any.
pub fn definition_for_identity(id: &Identity) -> Option<Definition> {
    builtin().into_iter().find(|d| d.applies_to(id.key()))
}

/// Least [`identity::CodeDiff::similarity`] for an unverified image to be reported as related to a
/// verified strategy. FACT (public corpus): A9L2, a patched GUFB, is 0.98 from GUFB; the
/// nearest other strategies, GUF1 and GUFA, are 0.52 and 0.61.
pub const RELATED_SIMILARITY: f64 = 0.9;

/// How a built-in definition relates to an image ([`match_definition`]).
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

/// How the built-in definitions relate to the image on `bus`, whose code map and identity the
/// caller has already computed (one walk): verified for its strategy, related to a verified
/// strategy (a patched copy), or neither. `diff` counts the image as side `a` and the reference
/// as side `b`, so `only_a` are instructions the image adds and `only_b` ones it lacks.
pub fn match_definition(bus: &Bus, map: &CodeMap, id: &Identity) -> DefinitionMatch {
    let defs = builtin();
    if let Some(d) = defs.iter().find(|d| d.applies_to(id.key())) {
        return DefinitionMatch::Verified(d.clone());
    }
    if !id.verdict.is_ok() {
        return DefinitionMatch::None;
    }
    let mine = CodeSignature::of(bus, map, "image", id.key());
    let mut best: Option<(f64, DefinitionMatch)> = None;
    for d in &defs {
        for r in d.references.iter().filter(|r| r.key.scheme == id.scheme) {
            let diff = identity::compare_signatures(&mine, r);
            let s = diff.similarity();
            if s >= RELATED_SIMILARITY && best.as_ref().is_none_or(|(b, _)| s > *b) {
                best = Some((s, DefinitionMatch::Related { def: d.clone(), nearest: r.name.clone(), key: r.key, diff }));
            }
        }
    }
    best.map_or(DefinitionMatch::None, |(_, m)| m)
}

/// The GUFB strategy, the only one the A9L definition is verified on.
///
/// FACT (`tests/identity.rs`, research `09-calibrations/strategy-identity.md`): every image the
/// GUFB.xdf header lists (A9L, A9M, A3M, A3M1, A3M2, D3D, S0Z, X3Z; the A9L as openeec 32 KB,
/// dantob 56 KB and kvitek) has this id, and A9L and A9M look up the definition's tables at its
/// addresses with its column counts. Not verified, so not covered: GUF1 and GUFA (their tables
/// are at other addresses, e.g. 955c and 9560 for A9L's 9574) and mercury64's A9L2, a patched
/// GUFB that searches curves A9L does not and misses some A9L does (it is reported as related).
///
/// The value depends on [`identity::IDENTITY_SCHEME`], the walk and the emulator that runs its
/// sandbox. If `tests/identity.rs` reports it changed, regenerate it and the signature
/// `signatures/gufb.sig` with `cargo run --release --example identity_groups -- --golden
/// --signatures` (the example prints the new key).
pub const GUFB: StrategyKey = StrategyKey { scheme: 1, id: StrategyId(0x9727_7191_6741_35b7) };

/// The reached code of openeec's 32 KB A9L under [`GUFB`] (see [`identity::CodeSignature`]).
pub fn gufb_signature() -> CodeSignature {
    CodeSignature::from_bytes(include_bytes!("signatures/gufb.sig")).expect("signatures/gufb.sig is a code signature")
}

/// A9L (1989-93 Mustang 5.0 SFI-MA, GUFB family). Research `a9l-tables-and-idle.md`.
pub fn a9l() -> Definition {
    let rpm = Axis::new("RPM", "rpm", &[500.0, 700.0, 900.0, 1100.0, 1300.0, 1500.0, 2000.0, 2500.0, 3000.0, 4000.0]);
    let load = Axis::new("Load", "", &[0.05, 0.10, 0.20, 0.30, 0.40, 0.50, 0.60, 0.75]);
    let perload = Axis::new("Perload", "", &[0.075, 0.15, 0.275, 0.40, 0.55, 0.70, 0.80, 0.90]);
    let ect_fuel = Axis::new("ECT", "°F", &[-30.0, 0.0, 30.0, 60.0, 90.0, 120.0, 150.0, 180.0, 210.0, 240.0]);
    let atmr1 = Axis::new("Time since start", "s", &[0.0, 3.0, 6.0, 10.0, 15.0, 25.0, 35.0, 45.0]);
    let ect_spark = Axis::new("ECT", "°F", &[60.0, 75.0, 91.0, 106.0, 196.0, 210.0, 230.0]);
    let ect_accel = Axis::new("ECT", "°F", &[-50.0, 0.0, 50.0, 100.0, 150.0, 200.0, 250.0]);
    let tar = Axis::new("Throttle rate (Tar)", "", &[34.0, 64.0, 94.0, 124.0, 154.0, 184.0, 214.0, 244.0]);
    let ect_isc = Axis::new("ECT", "°F", &[-50.0, 0.0, 50.0, 100.0, 150.0, 200.0, 250.0]);
    let atmr3 = Axis::new("Time since start", "s", &[0.0, 2.5, 5.0, 10.0, 20.0, 30.0]);
    let mfa_rpm = Axis::new("RPM", "rpm", &[900.0, 1267.0, 1633.0, 2000.0]);
    let mfa_load = Axis::new("Load", "", &[0.185, 0.285, 0.52]);
    #[allow(clippy::too_many_arguments)]
    let t = |name: &str, addr: u16, group: Group, signed: bool, scale: f64, unit: &str, decimals: usize, rows: &Axis, cols: &Axis, used_when: &str| TableDef {
        name: name.into(),
        addr,
        group,
        signed,
        scale,
        unit: unit.into(),
        decimals,
        rows: rows.clone(),
        cols: cols.clone(),
        used_when: used_when.into(),
    };
    let tables = vec![
        t("Base part-throttle spark", 0x9574, Group::Spark, false, 0.25, "° BTDC", 1, &load, &rpm,
            "Part throttle. Blended towards the load-management table by Lugtmr (0x145) / 32, which counts up whenever Load is above about 0.02 at 1600 RPM and over."),
        t("Load-management spark, sea level", 0x95C4, Group::Spark, false, 0.25, "° BTDC", 1, &load, &rpm,
            "Part throttle, weight Lugtmr/32 (0x145): the table in use when cruising above 1600 RPM, 4 s after any light-load moment."),
        t("Load-management spark, altitude", 0x9614, Group::Spark, false, 0.25, "° BTDC", 1, &load, &rpm,
            "As the sea-level table, weighted by barometric pressure (no weight at sea level)."),
        t("EGR spark adder", 0x9664, Group::Spark, false, 0.25, "°", 1, &load, &rpm, "Part throttle, times the EGR activity Egract (0x16E) / 64."),
        t("Part-throttle spark vs ECT", 0x9710, Group::Spark, true, 0.25, "°", 1, &load, &ect_spark, "Part throttle, added to the base spark."),
        t("Open-loop fuel (λ)", 0x9BF0, Group::Fuel, false, 1.0 / 128.0, "λ", 3, &perload, &ect_fuel,
            "Open loop only. λ = cell/128 (A/F = 14.64 × λ), times the ACT and WOT multipliers, less the startup enrichment."),
        t("Startup enrichment (Δλ)", 0x9C40, Group::Fuel, false, 1.0 / 128.0, "Δλ", 3, &atmr1, &ect_fuel,
            "Open loop; subtracted from the open-loop λ, fading out over 45 s from the start (Atmr1, 0xC8)."),
        t("Injector timing (end of injection)", 0x9160, Group::Fuel, false, 4.0, "crank °", 0, &load, &rpm, "Running with sequential injection."),
        t("Accel enrichment", 0x91CB, Group::Fuel, false, 1.0, "", 0, &ect_accel, &tar,
            "Throttle opening faster than Aetar (Tar 20). Relative units (the absolute scale is not traced)."),
        t("MFA (economy) spark adder", 0x96B4, Group::Spark, true, 0.25, "°", 1, &mfa_load, &mfa_rpm,
            "Economy (MFA) mode only; times barometric pressure and Mfamul (0 otherwise)."),
        t("Torque-reduction spark", 0x96C0, Group::Spark, false, 0.25, "°", 1, &load, &rpm,
            "Subtracted when stationary or above 510 RPM per MPH; all zero in A9L."),
        t("Idle-air multiplier vs ECT and time", 0x9366, Group::Air, false, 1.0, "", 0, &atmr3, &ect_isc,
            "Idle logic, running: multiplies the desired idle air (raw; research §6.2)."),
        t("MAF backflow correction", 0x9BA0, Group::Air, false, 1.0 / 128.0, "×", 3, &load, &rpm, "Always: multiplies the air charge measured each PIP."),
    ];
    #[allow(clippy::too_many_arguments)]
    let f = |name: &str, addr: u16, group: Group, width: Width, x_signed: bool, y_signed: bool, x_scale: f64, x_name: &str, x_unit: &str, y_scale: f64, y_unit: &str, y_decimals: usize| FuncDef {
        name: name.into(),
        addr,
        group,
        width,
        x_signed,
        y_signed,
        x_scale,
        x_name: x_name.into(),
        x_unit: x_unit.into(),
        y_scale,
        y_unit: y_unit.into(),
        y_decimals,
    };
    use Width::{Byte, Word};
    let functions = vec![
        f("WOT spark vs RPM", 0x9504, Group::Spark, Word, false, false, 0.25, "RPM", "rpm", 0.25, "° BTDC", 1),
        f("Closed-throttle spark vs RPM", 0x94AC, Group::Spark, Word, true, true, 0.25, "RPM", "rpm", 0.25, "° BTDC", 1),
        f("WOT fuel multiplier vs RPM", 0x9B80, Group::Fuel, Word, false, false, 0.25, "RPM", "rpm", 1.0 / 128.0, "× λ", 3),
        f("Open-loop fuel multiplier vs ACT", 0x9B48, Group::Fuel, Byte, true, false, 2.0, "ACT", "°F", 1.0 / 64.0, "× λ", 3),
        f("Cranking pulse width vs ECT", 0x987A, Group::Fuel, Word, true, false, 2.0, "ECT", "°F", 1000.0 / 262_144.0, "ms", 2),
        f("Decel fuel cut vs RPM", 0x9DE8, Group::Fuel, Word, false, false, 0.25, "RPM", "rpm", 1.0 / 128.0, "× fuel", 2),
        f("Injector offset vs battery", 0x9B30, Group::Fuel, Byte, false, false, 1.0 / 16.0, "Battery", "V", 0.03125, "ms", 3),
        f("Peak load vs RPM", 0x9C90, Group::Air, Word, false, false, 0.25, "RPM", "rpm", 1.0 / 32768.0, "Load", 3),
        f("Idle-air valve flow (ISC transfer)", 0x9256, Group::Air, Word, false, false, 1.0 / 4096.0, "Bypass air", "lb/min", 100.0 / 32768.0, "% duty", 1),
        f("MAF transfer", 0x8DE2, Group::Sensor, Word, false, false, 1.0 / 4096.0, "MAF signal", "V", 0.3168, "kg/h", 1),
        f("ECT / ACT thermistor", 0x8DB0, Group::Sensor, Byte, false, true, 4.0, "Sensor input", "A/D counts", 2.0, "°F", 0),
    ];
    // The 52-byte code fingerprint used before (Update_advance at 0x56EC) also matched GUF1 and
    // GUFA, whose tables are elsewhere; the strategy id replaces it (see `GUFB`).
    Definition {
        name: "A9L (GUFB family)".into(),
        source: "built in: research/05-hardware-io/a9l-tables-and-idle.md".into(),
        tables,
        functions,
        strategies: vec![GUFB],
        references: vec![gufb_signature()],
    }
}
