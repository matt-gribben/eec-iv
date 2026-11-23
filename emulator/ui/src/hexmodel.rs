//! The hex workspace's model (`docs/plans/analysis-workbench.md` Part 5, HX1;
//! `docs/plans/strategy-compare.md` CMP1): rows, colours, the overview strip, the selection
//! footer, the decoded column and the ledger tree. No GPUI here, so all of it is unit-tested; the
//! windows (`hex_window.rs`, `compare_window.rs`) only draw what this computes.
//!
//! Colours (`theme::RegionPalette`): a byte's text takes its region's colour (a ledger entry's kind, else what the program
//! database says), the way ImHex colours bytes by the pattern that covers them. In a compare,
//! a byte that differs takes the diff colour instead: `live` for changed (the palette's role for
//! changed bytes), and the region palette's only-A and only-B colours.

use crate::theme::{RegionPalette, Tokens};
use gpui_kit::Rgba;

/// A text colour (an alias, so a signature does not read as a colour literal to the theme lint).
type Colour = Rgba;
use eec_emu::compare::{DiffKind, DiffRange};
use eec_emu::ledger::{self, RamLoc, StrategyLedger};
use eec_emu::regions::{Layout, Region, RegionKind, RegionMap};
use eec_emu::tables::Width;
use eec_emu::caldiff::{CalSide, EntryDiff};
use eec_emu::codediff::{CodeCompare, Line, LineKind, Round, Side as CodeSide};
use eec_emu::Cpu;

// ------------------------------------------------------------------------- colours

/// The hex workspace's use of the region palette (`theme::RegionPalette`).
pub trait RegionColours {
    fn of(&self, kind: RegionKind) -> Colour;
    fn of_diff(&self, t: &Tokens, diff: Option<DiffKind>, kind: RegionKind) -> Colour;
}

impl RegionColours for RegionPalette {
    /// The text colour of a byte in a region of `kind`.
    fn of(&self, kind: RegionKind) -> Colour {
        match kind {
            RegionKind::Table => self.table,
            RegionKind::Curve => self.curve,
            RegionKind::Scalar => self.scalar,
            RegionKind::Flag => self.flag,
            RegionKind::Ram => self.ram,
            RegionKind::Code => self.code,
            RegionKind::Args => self.args,
            RegionKind::JumpCell => self.jump,
            RegionKind::Vector | RegionKind::Header => self.header,
            RegionKind::Data | RegionKind::Register | RegionKind::Memory => self.data,
            RegionKind::Fill | RegionKind::ZeroRegister | RegionKind::Sfr => self.fill,
        }
    }

    /// The text colour of a compared byte: its diff's, else its region's.
    fn of_diff(&self, t: &Tokens, diff: Option<DiffKind>, kind: RegionKind) -> Colour {
        match diff {
            Some(DiffKind::Changed) => t.c.live,
            Some(DiffKind::OnlyA) => self.only_a,
            Some(DiffKind::OnlyB) => self.only_b,
            _ => self.of(kind),
        }
    }
}

// ------------------------------------------------------------------------- rows

/// Bytes per row when nothing sets it.
pub const DEFAULT_WIDTH: u16 = 16;

/// The rows of a hex view over `lo..=hi`, `width` bytes each, aligned so that a row starts at
/// `align` (a table's first cell, so each table row is one hex row).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HexRows {
    pub lo: u16,
    pub hi: u16,
    pub width: u16,
    /// The first row's start (at or before `lo`; below 0 when `lo` is near 0).
    pub origin: i64,
}

impl HexRows {
    pub fn new(lo: u16, hi: u16, width: u16, align: u16) -> HexRows {
        let width = width.clamp(1, 64);
        let w = width as i64;
        let origin = lo as i64 - (lo as i64 - align as i64).rem_euclid(w);
        HexRows { lo, hi, width, origin }
    }

    pub fn count(&self) -> usize {
        ((self.hi as i64 - self.origin) / self.width as i64 + 1) as usize
    }

    /// The addresses of row `r` that are in range.
    pub fn row(&self, r: usize) -> std::ops::RangeInclusive<u32> {
        let start = self.row_start(r);
        (start.max(self.lo as i64) as u32)..=((start + self.width as i64 - 1).min(self.hi as i64) as u32)
    }

    /// The row's first address (before `lo` on the first row when it does not line up).
    pub fn row_start(&self, r: usize) -> i64 {
        self.origin + r as i64 * self.width as i64
    }

    /// The row holding `addr`.
    pub fn row_of(&self, addr: u16) -> usize {
        ((addr as i64 - self.origin).max(0) / self.width as i64) as usize
    }
}

/// The row width and alignment the view uses when it follows the entry at `addr`: a table's
/// column count from its first cell, else 16 from 0.
pub fn follow(map: &RegionMap, addr: u16) -> (u16, u16) {
    match map.row_width(addr) {
        Some(w) => (w, map.at(addr).lo),
        None => (DEFAULT_WIDTH, 0),
    }
}

// ------------------------------------------------------------------------- selection

/// A selection: where it was started and where it is now (inclusive either way).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub anchor: u16,
    pub cursor: u16,
}

impl Selection {
    pub fn at(addr: u16) -> Selection {
        Selection { anchor: addr, cursor: addr }
    }

    pub fn lo(&self) -> u16 {
        self.anchor.min(self.cursor)
    }

    pub fn hi(&self) -> u16 {
        self.anchor.max(self.cursor)
    }

    pub fn contains(&self, a: u16) -> bool {
        a >= self.lo() && a <= self.hi()
    }

    pub fn len(&self) -> u32 {
        self.hi() as u32 - self.lo() as u32 + 1
    }

    /// `0x9574 - 0x95C3 (0x50 | 80 bytes)` and what the cursor is (`table.spark_base row 0 col 0`).
    pub fn footer(&self, map: &RegionMap) -> String {
        let n = self.len();
        let span = if n == 1 { format!("0x{:04X} (1 byte)", self.lo()) } else { format!("0x{:04X} - 0x{:04X} (0x{n:X} | {n} bytes)", self.lo(), self.hi()) };
        format!("{span}  {}", map.describe(self.cursor))
    }
}

// ------------------------------------------------------------------------- decoded column

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decode {
    Ascii,
    /// Each byte as a signed number.
    Signed,
    /// Table and scalar cells in the entry's units; other bytes as dots.
    Units,
}

impl Decode {
    pub const ALL: [Decode; 3] = [Decode::Ascii, Decode::Signed, Decode::Units];

    pub fn label(self) -> &'static str {
        match self {
            Decode::Ascii => "ASCII",
            Decode::Signed => "Signed",
            Decode::Units => "Units",
        }
    }

    /// One byte's text: 1 character for ASCII, 5 for signed, 7 for units.
    pub fn cell(self, b: u8, region: &Region) -> String {
        match self {
            Decode::Ascii => (if (0x20..0x7F).contains(&b) { b as char } else { '.' }).to_string(),
            Decode::Signed => format!("{:>5}", b as i8),
            Decode::Units => match (region.kind, region.scale) {
                (RegionKind::Table, Some(k)) => {
                    let v = if region.signed { b as i8 as f64 } else { b as f64 } * k;
                    format!("{:>7}", compact(v))
                }
                _ => format!("{:>7}", "."),
            },
        }
    }
}

/// A number in at most 6 characters: `34`, `-2.5`, `0.023`.
pub fn compact(v: f64) -> String {
    for d in 0..4 {
        let s = format!("{v:.d$}");
        let back: f64 = s.parse().unwrap_or(v);
        if (back - v).abs() < 1e-9 || d == 3 {
            return if s.len() > 6 { format!("{v:.0}") } else { s };
        }
    }
    unreachable!()
}

// ------------------------------------------------------------------------- overview strip

/// One cell of the overview strip: the kind most of its bytes are (calibration kinds win over
/// code and data when present, so tables show in a strip of thousands of bytes per cell), and
/// in a compare whether any of its bytes differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StripCell {
    pub kind: RegionKind,
    pub diff: Option<DiffKind>,
}

/// The overview strip of `lo..=hi` in `cells` cells.
pub fn strip(map: &RegionMap, lo: u16, hi: u16, cells: usize, diffs: &[DiffRange], side_b: bool) -> Vec<StripCell> {
    let span = hi as u32 - lo as u32 + 1;
    let cells = cells.clamp(1, span as usize);
    (0..cells)
        .map(|i| {
            let a = lo as u32 + (i as u64 * span as u64 / cells as u64) as u32;
            let b = lo as u32 + ((i as u64 + 1) * span as u64 / cells as u64) as u32 - 1;
            let mut counts: Vec<(RegionKind, u32)> = Vec::new();
            for r in map.overlapping(a as u16, b as u16) {
                let n = (r.hi as u32).min(b) - (r.lo as u32).max(a) + 1;
                match counts.iter_mut().find(|c| c.0 == r.kind) {
                    Some(c) => c.1 += n,
                    None => counts.push((r.kind, n)),
                }
            }
            let kind = counts
                .iter()
                .filter(|c| c.0.is_calibration())
                .max_by_key(|c| c.1)
                .or_else(|| counts.iter().max_by_key(|c| c.1))
                .map_or(RegionKind::Data, |c| c.0);
            let diff = diffs
                .iter()
                .filter(|d| (d.kind == DiffKind::OnlyB) == side_b || d.kind == DiffKind::Changed)
                .find(|d| {
                    let (s, n) = if side_b { (d.b, d.b_len) } else { (d.a, d.a_len) };
                    n > 0 && s <= b && s + n - 1 >= a
                })
                .map(|d| d.kind);
            StripCell { kind, diff }
        })
        .collect()
}

/// The diff a byte is in, on one side of a compare.
pub fn diff_at(diffs: &[DiffRange], addr: u16, side_b: bool) -> Option<DiffKind> {
    let a = addr as u32;
    diffs
        .iter()
        .find(|d| {
            let (s, n) = if side_b { (d.b, d.b_len) } else { (d.a, d.a_len) };
            n > 0 && a >= s && a < s + n && (d.kind == DiffKind::Changed || (d.kind == DiffKind::OnlyB) == side_b)
        })
        .map(|d| d.kind)
}

// ------------------------------------------------------------------------- ledger tree

/// One row of the ledger tree.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeRow {
    /// `tables`, `curves`, `scalars`, `flags`, `ram`.
    pub section: &'static str,
    pub entry: String,
    pub name: String,
    pub addr: u16,
    pub len: u32,
    /// `table 10x8 u8`, `curve 9 byte pairs`, `word s`, `bit 3`, `word s ×0.25`.
    pub layout: String,
    /// The value now: a RAM variable or scalar in its units, a flag 0 or 1; `None` for tables
    /// and curves.
    pub value: Option<f64>,
    pub unit: String,
}

/// The ledger's entries as tree rows, RAM values read live from `cpu`.
pub fn ledger_rows(l: &StrategyLedger, map: &RegionMap, cpu: &Cpu) -> Vec<TreeRow> {
    let mut v = Vec::new();
    let len_of = |id: &str| map.regions().iter().find(|r| r.entry.as_deref() == Some(id)).map_or(1, |r| r.len());
    for t in &l.tables {
        let d = &t.def;
        let id = format!("table.{}", t.id);
        v.push(TreeRow {
            section: "tables",
            len: len_of(&id),
            entry: id,
            name: d.name.clone(),
            addr: d.addr,
            layout: format!("table {}x{} {}", d.ncols(), d.nrows(), if d.signed { "s8" } else { "u8" }),
            value: None,
            unit: d.unit.clone(),
        });
    }
    for f in &l.functions {
        let d = &f.def;
        let id = format!("function.{}", f.id);
        let len = len_of(&id);
        let pair = if d.width == Width::Word { 4 } else { 2 };
        v.push(TreeRow {
            section: "curves",
            entry: id,
            name: d.name.clone(),
            addr: d.addr,
            len,
            layout: format!("curve {} {} pairs", len / pair, if d.width == Width::Word { "word" } else { "byte" }),
            value: None,
            unit: d.y_unit.clone(),
        });
    }
    for s in &l.scalars {
        let Some(addr) = s.addr else { continue };
        let w = s.width.unwrap_or(Width::Byte);
        let raw = match (w, s.signed) {
            (Width::Byte, false) => cpu.bus.peek8(addr) as f64,
            (Width::Byte, true) => cpu.bus.peek8(addr) as i8 as f64,
            (Width::Word, false) => cpu.bus.peek16(addr) as f64,
            (Width::Word, true) => cpu.bus.peek16(addr) as i16 as f64,
        };
        v.push(TreeRow {
            section: "scalars",
            entry: format!("scalar.{}", s.id),
            name: s.name.clone(),
            addr,
            len: (if w == Width::Word { 2 } else { 1 }) * s.count.max(1) as u32,
            layout: format!("{}{}{}", if w == Width::Word { "word" } else { "byte" }, if s.signed { " s" } else { "" }, if s.count > 1 { format!(" x{}", s.count) } else { String::new() }),
            value: Some(raw * s.scale.unwrap_or(1.0)),
            unit: s.unit.clone().unwrap_or_default(),
        });
    }
    for f in &l.flags {
        v.push(TreeRow {
            section: "flags",
            entry: format!("flag.{}", f.id),
            name: f.name.clone(),
            addr: f.addr,
            len: 1,
            layout: format!("bit {}", f.bit),
            value: Some((cpu.bus.peek8(f.addr) >> f.bit & 1) as f64),
            unit: String::new(),
        });
    }
    for e in &l.ram {
        let (addr, len, layout) = match &e.loc {
            RamLoc::Bit { addr, bit } => (*addr, 1, format!("bit {bit}")),
            RamLoc::Value { addr, width, signed, .. } => (*addr, if *width == Width::Word { 2 } else { 1 }, format!("{}{}", if *width == Width::Word { "word" } else { "byte" }, if *signed { " s" } else { "" })),
            RamLoc::Sum(terms) => (terms.first().map_or(0, |t| t.addr), terms.len() as u32, format!("sum of {}", terms.len())),
        };
        let scale = e.scale.filter(|k| *k != 1.0).map(|k| format!(" ×{k}")).unwrap_or_default();
        v.push(TreeRow {
            section: "ram",
            entry: format!("ram.{}", e.id),
            name: e.name.clone(),
            addr,
            len,
            layout: format!("{layout}{scale}"),
            value: Some(ledger::read_ram(e, cpu)),
            unit: e.unit.clone().unwrap_or_default(),
        });
    }
    v
}

/// The `kind` of a layout for people.
pub fn layout_text(r: &Region) -> String {
    match r.layout {
        Layout::Grid { cols } => format!("{cols} columns"),
        Layout::Pairs { width: Width::Word } => "word pairs".into(),
        Layout::Pairs { width: Width::Byte } => "byte pairs".into(),
        Layout::Array { size } => format!("{size}-byte elements"),
        Layout::Plain => String::new(),
    }
}

// ------------------------------------------------------------------------- compare

/// One image of a compare: its bytes as the CPU maps them and what the core knows of them.
#[derive(Clone)]
pub struct Side {
    pub name: String,
    pub bytes: Vec<u8>,
    /// The addresses its file maps (inclusive).
    pub first: u16,
    pub last: u16,
    pub map: RegionMap,
    pub strategy: String,
    pub calibration: String,
    /// The short name of the ledger verified for it, if any.
    pub ledger: Option<String>,
    /// Its program database (a loaded B side; A's is the machine's).
    pub program: Option<std::sync::Arc<eec_emu::program::Program>>,
    /// Its verified ledger (a loaded B side; A's is the machine's naming ledger).
    pub ledger_ref: Option<&'static StrategyLedger>,
}

/// The addresses a file of `len` bytes maps to (the session's rule): a 64 KB file from 0x2000,
/// anything up to 56 KB from 0x2000 for its length, a longer one 0x2000-0xFFFF.
pub fn mapped_range(len: usize) -> (u16, u16) {
    match len {
        0x10000 => (0x2000, 0xFFFF),
        n if n <= 0xE000 && n > 0 => (0x2000, (0x2000 + n - 1) as u16),
        _ => (0x2000, 0xFFFF),
    }
}

impl Side {
    /// A side from a ROM file's bytes, matched against `registry`.
    pub fn load(name: &str, image: &[u8], registry: &'static eec_emu::ledger::Registry) -> Result<Side, String> {
        let mut bus = eec_emu::Bus::new();
        bus.load_rom(image)?;
        let map = eec_emu::identity::code_map(&bus);
        let id = eec_emu::identity::identify_with(&bus, &map);
        let ledger = registry.match_image(&bus, &map, &id).verified();
        let regions = RegionMap::build(&bus, &map, ledger, None);
        let (first, last) = mapped_range(image.len());
        Ok(Side {
            name: name.to_string(),
            bytes: (0..=0xFFFFu32).map(|a| bus.peek8(a as u16)).collect(),
            first,
            last,
            map: regions,
            strategy: id.key().to_string(),
            calibration: id.calibration.short(),
            ledger: ledger.map(|l| l.short_name.clone()),
            program: Some(std::sync::Arc::new(eec_emu::program::Program::build(&bus, &map))),
            ledger_ref: ledger,
        })
    }

    /// The side of a running machine (its ROM now, its recorded lookups in the map).
    pub fn of_machine(name: &str, image_len: usize, cpu: &Cpu, map: RegionMap, strategy: String, ledger: Option<String>) -> Side {
        let (first, last) = mapped_range(image_len);
        Side { name: name.to_string(), bytes: (0..=0xFFFFu32).map(|a| cpu.bus.peek8(a as u16)).collect(), first, last, map, strategy, calibration: String::new(), ledger, program: None, ledger_ref: None }
    }

    fn span(&self) -> &[u8] {
        &self.bytes[self.first as usize..=self.last as usize]
    }
}

/// A compare of two sides, masked.
pub struct Comparison {
    pub alignment: eec_emu::compare::Alignment,
    pub diffs: Vec<DiffRange>,
    pub regions: Vec<eec_emu::compare::RegionDiff>,
    pub only_b: Vec<(Region, u32)>,
    pub changed: u32,
    pub only_a_bytes: u32,
    pub only_b_bytes: u32,
}

pub fn compare(a: &Side, b: &Side, mask_header: bool, mask_fill: bool) -> Comparison {
    let al = eec_emu::compare::align(a.span(), a.first as u32, b.span(), b.first as u32);
    let diffs = eec_emu::compare::masked_differences(&al, &a.map, &b.map, mask_header, mask_fill, &[]);
    let (regions, only_b) = eec_emu::compare::region_diffs(&diffs, &a.map, &b.map, &al, |x| a.bytes[x as usize], |x| b.bytes[x as usize]);
    let sum = |k: DiffKind| -> u32 { diffs.iter().filter(|d| d.kind == k).map(|d| if k == DiffKind::OnlyB { d.b_len } else { d.a_len }).sum() };
    Comparison { changed: sum(DiffKind::Changed), only_a_bytes: sum(DiffKind::OnlyA), only_b_bytes: sum(DiffKind::OnlyB), alignment: al, diffs, regions, only_b }
}

impl Comparison {
    /// The first difference after `addr` on side A (or B for only-B ranges, by their A position),
    /// wrapping; `back` for the one before.
    pub fn step(&self, addr: u16, back: bool) -> Option<(u16, u16)> {
        let starts: Vec<(u32, u16, u16)> = self.diffs.iter().map(|d| (d.a, d.a as u16, d.b as u16)).collect();
        let a = addr as u32;
        let pick = if back { starts.iter().rev().find(|s| s.0 < a).or(starts.last()) } else { starts.iter().find(|s| s.0 > a).or(starts.first()) };
        pick.map(|s| (s.1, s.2))
    }
}

// ------------------------------------------------------------------------- code compare

/// Matches the functions of A (with `a_prog`, the machine's program database) and B
/// (`eec_emu::codediff`), over `al`, the byte alignment.
pub fn code_compare(a_prog: &eec_emu::program::Program, a: &Side, b: &Side, al: &eec_emu::compare::Alignment) -> Option<CodeCompare> {
    let bp = b.program.as_deref()?;
    let (fa, fb) = (|x: u16| a.bytes[x as usize], |x: u16| b.bytes[x as usize]);
    Some(CodeCompare::build(&CodeSide { prog: a_prog, byte: &fa }, &CodeSide { prog: bp, byte: &fb }, al.clone()))
}

/// Which functions the Functions list shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FnFilter {
    /// Pairs whose code differs.
    Changed,
    /// Every function.
    All,
    /// Functions on one side only.
    OneSide,
}

impl FnFilter {
    pub const ALL: [FnFilter; 3] = [FnFilter::Changed, FnFilter::All, FnFilter::OneSide];
    pub fn label(self) -> &'static str {
        match self {
            FnFilter::Changed => "Changed",
            FnFilter::All => "All",
            FnFilter::OneSide => "One side",
        }
    }
}

/// One row of the Functions list.
#[derive(Clone, Debug, PartialEq)]
pub struct FnRow {
    pub a: Option<u16>,
    pub b: Option<u16>,
    /// `Same` (identical), `Changed`, `OnlyA` or `OnlyB`.
    pub state: LineKind,
    pub similarity: f64,
    pub round: Option<Round>,
}

pub fn fn_rows(cc: &CodeCompare, filter: FnFilter) -> Vec<FnRow> {
    let mut out: Vec<FnRow> = Vec::new();
    if filter != FnFilter::OneSide {
        out.extend(cc.pairs.iter().filter(|p| filter == FnFilter::All || !p.counts.identical()).map(|p| FnRow {
            a: Some(p.a),
            b: Some(p.b),
            state: if p.counts.identical() { LineKind::Same } else { LineKind::Changed },
            similarity: p.counts.similarity(),
            round: Some(p.round),
        }));
    }
    if filter != FnFilter::Changed {
        out.extend(cc.only_a.iter().map(|&e| FnRow { a: Some(e), b: None, state: LineKind::OnlyA, similarity: 0.0, round: None }));
        out.extend(cc.only_b.iter().map(|&e| FnRow { a: None, b: Some(e), state: LineKind::OnlyB, similarity: 0.0, round: None }));
    }
    out
}

/// One line of the aligned disassembly, with each side's instruction text.
#[derive(Clone, Debug, PartialEq)]
pub struct CodeLine {
    pub line: Line,
    pub a_text: String,
    pub b_text: String,
}

/// The aligned disassembly of A's function at `entry` and its match.
pub fn code_lines(cc: &CodeCompare, a: &Side, b: &Side, entry: u16) -> Vec<CodeLine> {
    let text = |s: &Side, x: Option<u16>| x.map_or_else(String::new, |x| eec_emu::decode::decode(x, |y| s.bytes[y as usize]).to_string());
    cc.lines(entry).map_or_else(Vec::new, |(_, ls)| ls.into_iter().map(|l| CodeLine { a_text: text(a, l.a), b_text: text(b, l.b), line: l }).collect())
}

// ------------------------------------------------------------------------- calibration compare

/// Which entries the Calibration list shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalFilter {
    Changed,
    All,
    /// Found on one side only.
    Missing,
}

impl CalFilter {
    pub const ALL: [CalFilter; 3] = [CalFilter::Changed, CalFilter::All, CalFilter::Missing];
    pub fn label(self) -> &'static str {
        match self {
            CalFilter::Changed => "Changed",
            CalFilter::All => "All",
            CalFilter::Missing => "One side",
        }
    }
    pub fn keeps(self, e: &EntryDiff) -> bool {
        match self {
            CalFilter::Changed => e.differs(),
            CalFilter::All => true,
            CalFilter::Missing => e.a.is_none() || e.b.is_none(),
        }
    }
}

/// Runs `f` with the calibration sides of A (with the machine's program database and naming
/// ledger) and B.
pub fn with_cal<R>(a_prog: Option<&eec_emu::program::Program>, a_ledger: Option<&StrategyLedger>, a: &Side, b: &Side, f: impl FnOnce(&CalSide, &CalSide) -> R) -> R {
    let (fa, fb) = (|x: u16| a.bytes[x as usize], |x: u16| b.bytes[x as usize]);
    let ca = CalSide { map: &a.map, prog: a_prog, ledger: a_ledger, byte: &fa };
    let cb = CalSide { map: &b.map, prog: b.program.as_deref(), ledger: b.ledger_ref, byte: &fb };
    f(&ca, &cb)
}

/// Every ledger entry of either side, found on the other (`eec_emu::caldiff`).
pub fn cal_entries(a_prog: Option<&eec_emu::program::Program>, a_ledger: Option<&StrategyLedger>, a: &Side, b: &Side, al: &eec_emu::compare::Alignment, code: Option<&CodeCompare>) -> Vec<EntryDiff> {
    with_cal(a_prog, a_ledger, a, b, |ca, cb| eec_emu::caldiff::entries(ca, cb, al, code))
}

/// A number for a cell or a value: no trailing zeros, at most `decimals` places.
pub fn number(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

/// The read heat of `lo..=hi` in `cells` cells, each 0 to 1: log of the cell's reads over log
/// of the busiest cell's, so a byte read once still shows.
pub fn heat_cells(heat: &[u32], lo: u16, hi: u16, cells: usize) -> Vec<f32> {
    let span = hi as u32 - lo as u32 + 1;
    let cells = cells.clamp(1, span as usize);
    let sums: Vec<u64> = (0..cells)
        .map(|i| {
            let a = lo as u32 + (i as u64 * span as u64 / cells as u64) as u32;
            let b = lo as u32 + ((i as u64 + 1) * span as u64 / cells as u64) as u32 - 1;
            (a..=b).map(|x| heat.get(x as usize).copied().unwrap_or(0) as u64).sum()
        })
        .collect();
    let max = sums.iter().copied().max().unwrap_or(0);
    if max == 0 {
        return vec![0.0; cells];
    }
    let top = (max as f64 + 1.0).ln();
    sums.iter().map(|&s| if s == 0 { 0.0 } else { ((s as f64 + 1.0).ln() / top).max(0.15) as f32 }).collect()
}

/// What the find panel looks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindMode {
    Bytes,
    Value,
    Text,
    Code,
}

impl FindMode {
    pub const ALL: [FindMode; 4] = [FindMode::Bytes, FindMode::Value, FindMode::Text, FindMode::Code];

    pub fn label(self) -> &'static str {
        match self {
            FindMode::Bytes => "Bytes",
            FindMode::Value => "Value",
            FindMode::Text => "Text",
            FindMode::Code => "Code",
        }
    }
}

/// The pattern the find panel's fields give. A value is engineering units at `scale` (empty: 1).
pub fn find_pattern(mode: FindMode, text: &str, scale: &str, word: bool, signed: bool) -> Result<eec_emu::datainfo::Pattern, String> {
    use eec_emu::datainfo::{self, Pattern};
    let t = text.trim();
    if t.is_empty() {
        return Err("Nothing to find".into());
    }
    Ok(match mode {
        FindMode::Bytes => Pattern::Bytes(datainfo::parse_bytes(t)?),
        FindMode::Text => Pattern::Text(t.to_string()),
        FindMode::Code => Pattern::Code(t.to_string()),
        FindMode::Value => {
            let v: f64 = t.parse().map_err(|_| format!("Not a number: {t}"))?;
            let k: f64 = if scale.trim().is_empty() { 1.0 } else { scale.trim().parse().map_err(|_| format!("Not a scale: {}", scale.trim()))? };
            let width = if word { 2 } else { 1 };
            Pattern::Value { raw: datainfo::raw_of(v, k, width, signed)?, width, signed }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeKind;
    use eec_emu::identity;
    use eec_emu::Bus;

    fn contrast(a: Rgba, b: Rgba) -> f64 {
        let lum = |c: Rgba| {
            let f = |x: f32| {
                let x = x as f64;
                if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
        };
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn region_colours_meet_the_contrast_floor() {
        for k in ThemeKind::ALL {
            let (p, list) = (RegionPalette::for_theme(k), k.tokens().c.list);
            for (n, c) in [
                ("table", p.table),
                ("curve", p.curve),
                ("scalar", p.scalar),
                ("flag", p.flag),
                ("ram", p.ram),
                ("code", p.code),
                ("args", p.args),
                ("jump", p.jump),
                ("header", p.header),
                ("data", p.data),
                ("fill", p.fill),
                ("only_a", p.only_a),
                ("only_b", p.only_b),
            ] {
                let r = contrast(c, list);
                assert!(r >= 4.5, "{k:?} {n} on list: {r:.2}");
            }
        }
    }

    #[test]
    fn rows_align_to_a_table() {
        // A 10-column table at 0x9574 in a view from 0x9500.
        let rows = HexRows::new(0x9500, 0x96FF, 10, 0x9574);
        assert_eq!(rows.row_start(rows.row_of(0x9574)), 0x9574);
        assert_eq!(rows.row_start(rows.row_of(0x957E)), 0x957E);
        // The first row starts at or before lo, and the last holds hi.
        assert!(rows.origin <= 0x9500 && 0x9500 - rows.origin < 10);
        // Near address 0 the first row starts below it.
        let low = HexRows::new(0, 0x40, 10, 0x15);
        assert_eq!((low.origin, low.row_start(low.row_of(0x15))), (-9, 0x15));
        assert_eq!(low.row(0), 0..=0);
        assert!(rows.row(rows.count() - 1).contains(&0x96FF));
        // Sixteen from 0 over the whole map.
        let all = HexRows::new(0, 0xFFFF, 16, 0);
        assert_eq!((all.count(), all.row_start(1), *all.row(4095).end()), (4096, 16, 0xFFFF));
    }

    #[test]
    fn selection_footer() {
        let mut rom = vec![0xFF; 0x8000];
        rom[0] = 0x27;
        rom[1] = 0xFE;
        let mut bus = Bus::new();
        bus.load_rom(&rom).unwrap();
        let map = RegionMap::build(&bus, &identity::code_map(&bus), None, None);
        let s = Selection { anchor: 0x3050, cursor: 0x3000 };
        assert_eq!(s.footer(&map), "0x3000 - 0x3050 (0x51 | 81 bytes)  fill");
        assert_eq!(Selection::at(0x2000).footer(&map), "0x2000 (1 byte)  code");
        let cells = strip(&map, 0x2000, 0x9FFF, 8, &[], false);
        assert_eq!(cells.len(), 8);
        assert_eq!(cells[7].kind, RegionKind::Fill);
    }

    #[test]
    fn two_catch_codes_compare_in_calibration_only() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations/roms/public/eec-iv");
        let (Ok(a), Ok(b)) = (std::fs::read(root.join("openeec-A9L/A9L.bin")), std::fs::read(root.join("eecanalyzer/GUFB/A9M.BIN"))) else { return };
        let reg = eec_emu::ledger::Registry::builtin();
        let (sa, sb) = (Side::load("A9L.bin", &a, reg).unwrap(), Side::load("A9M.BIN", &b, reg).unwrap());
        assert_eq!((sa.first, sa.last, sb.last), (0x2000, 0x9FFF, 0xFFFF));
        assert_eq!(sa.strategy, sb.strategy);
        let c = compare(&sa, &sb, true, true);
        assert_eq!((c.changed, c.only_a_bytes, c.only_b_bytes), (43, 0, 0));
        assert!(c.regions.iter().any(|r| r.region.entry.as_deref() == Some("table.spark_base") && r.cells == Some(6)));
        // Next and previous difference walk the ranges in order and wrap.
        let first = c.step(0x2000, false).unwrap().0;
        assert_eq!(first, 0x92D0);
        assert_eq!(c.step(first, true).unwrap().0, c.diffs.last().unwrap().a as u16);
        // Unmasked, the header's checksum fix differs too.
        assert_eq!(compare(&sa, &sb, false, true).changed, 45);
    }

    /// CMP2: A9L against A9L2 matches every A9L function but one, and the changed list leads
    /// to an aligned disassembly with changed and one-sided lines.
    #[test]
    fn functions_of_a_patched_copy() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations/roms/public/eec-iv");
        let (Ok(a), Ok(b)) = (std::fs::read(root.join("openeec-A9L/A9L.bin")), std::fs::read(root.join("mercury64/A9L2/A9L2_220405.bin"))) else { return };
        let reg = eec_emu::ledger::Registry::builtin();
        let (sa, sb) = (Side::load("A9L.bin", &a, reg).unwrap(), Side::load("A9L2", &b, reg).unwrap());
        let c = compare(&sa, &sb, true, true);
        let cc = code_compare(sa.program.as_deref().unwrap(), &sa, &sb, &c.alignment).unwrap();
        assert_eq!((cc.pairs.len(), cc.only_a.len(), cc.only_b.len()), (256, 1, 5));
        let changed = fn_rows(&cc, FnFilter::Changed);
        assert_eq!(changed.len(), 22);
        assert!(changed.iter().all(|r| r.state == LineKind::Changed && r.similarity < 1.0));
        assert_eq!(fn_rows(&cc, FnFilter::OneSide).len(), 6);
        assert_eq!(fn_rows(&cc, FnFilter::All).len(), 256 + 6);
        let lines = code_lines(&cc, &sa, &sb, 0x42C6);
        let marked: Vec<(LineKind, &str, &str)> = lines.iter().filter(|l| l.line.kind != LineKind::Same).map(|l| (l.line.kind, l.a_text.as_str(), l.b_text.as_str())).collect();
        assert_eq!(marked.len(), 4, "{marked:?}");
        assert!(marked.iter().any(|m| m.0 == LineKind::Changed && m.1.starts_with("jnb") && m.2.ends_with("433f")), "{marked:?}");
        assert!(marked.iter().any(|m| m.0 == LineKind::OnlyA && m.1.starts_with("scall")), "{marked:?}");
    }

    /// CMP3: A9L against A9M, nine entries differ (spark_base's six cells among them), and
    /// copying B's bytes of each makes them the same.
    #[test]
    fn calibration_of_two_catch_codes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations/roms/public/eec-iv");
        let (Ok(a), Ok(b)) = (std::fs::read(root.join("openeec-A9L/A9L.bin")), std::fs::read(root.join("eecanalyzer/GUFB/A9M.BIN"))) else { return };
        let reg = eec_emu::ledger::Registry::builtin();
        let (sa, sb) = (Side::load("A9L.bin", &a, reg).unwrap(), Side::load("A9M.BIN", &b, reg).unwrap());
        let c = compare(&sa, &sb, true, true);
        let es = cal_entries(sa.program.as_deref(), sa.ledger_ref, &sa, &sb, &c.alignment, None);
        let changed: Vec<&EntryDiff> = es.iter().filter(|e| CalFilter::Changed.keeps(e)).collect();
        assert_eq!(changed.len(), 9);
        let spark = changed.iter().find(|e| e.entry == "table.spark_base").unwrap();
        assert_eq!(spark.changed, 6);
        let v = with_cal(None, sa.ledger_ref, &sa, &sb, |ca, cb| eec_emu::caldiff::values(ca, cb, spark)).unwrap();
        assert!(matches!(v, eec_emu::caldiff::Values::Table { .. }));
        let mut image = a.clone();
        for e in &changed {
            let (addr, bytes) = with_cal(None, sa.ledger_ref, &sa, &sb, |ca, cb| eec_emu::caldiff::copy_bytes(ca, cb, e)).unwrap();
            image[addr as usize - 0x2000..addr as usize - 0x2000 + bytes.len()].copy_from_slice(&bytes);
        }
        // A curve's extent follows its bytes, so the region map is built again (as the window does).
        let sa = Side::load("A9L.bin", &image, reg).unwrap();
        let es = cal_entries(sa.program.as_deref(), sa.ledger_ref, &sa, &sb, &c.alignment, None);
        assert_eq!(es.iter().filter(|e| e.differs()).count(), 0);
        assert_eq!((number(1.50, 2), number(2.0, 1), number(-0.25, 2)), ("1.5".into(), "2".into(), "-0.25".into()));
    }

    /// HX1: the Definition tree's live RPM is the dashboard's.
    #[test]
    fn the_tree_reads_rpm_as_the_dashboard_does() {
        use eec_emu::session::{Command, EngineSettings, PlantKind, RunLength, Session};
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations/roms/public/eec-iv/openeec-A9L/A9L.bin");
        let Ok(rom) = std::fs::read(path) else { return };
        let mut s = Session::new();
        s.execute(Command::Load { path: "A9L.bin".into(), image: rom }).unwrap();
        s.execute(Command::Plant(PlantKind::Engine)).unwrap();
        s.execute(Command::Engine(EngineSettings { mode: Some(eec_emu::engine::EngineMode::Crank), temperature: Some(85.0), ..EngineSettings::default() })).unwrap();
        s.execute(Command::Run(RunLength::Seconds(3.0))).unwrap();
        let cpu = s.cpu().unwrap();
        let map = s.region_map();
        let bus = &cpu.bus;
        let code = identity::code_map(bus);
        let id = identity::identify_with(bus, &code);
        let ledger = eec_emu::ledger::Registry::builtin().match_image(bus, &code, &id).verified().unwrap();
        let rows = ledger_rows(ledger, &map, cpu);
        let rpm = rows.iter().find(|r| r.entry == "ram.rpmx4").and_then(|r| r.value).unwrap();
        let dash = eec_emu::engine::A9lReadings::read(cpu).rpm;
        assert!(rpm > 500.0, "the engine runs: {rpm}");
        assert_eq!(rpm, dash);
        // Every row has a region of its entry's size.
        for r in rows.iter().filter(|r| r.section == "tables") {
            assert_eq!(map.at(r.addr).entry.as_deref(), Some(r.entry.as_str()));
        }
    }

    #[test]
    fn compact_numbers() {
        assert_eq!(compact(34.0), "34");
        assert_eq!(compact(-2.5), "-2.5");
        assert_eq!(compact(0.0234375), "0.023");
        assert_eq!(compact(1234567.0), "1234567");
    }

    #[test]
    fn heat_cells_scale_by_log() {
        let mut heat = vec![0u32; 0x10000];
        heat[0x2000] = 1;
        heat[0x9000] = 10_000;
        let c = heat_cells(&heat, 0x2000, 0x9FFF, 8);
        assert_eq!(c.len(), 8);
        assert_eq!(c[7], 1.0);
        assert!(c[0] > 0.0 && c[0] < 0.5, "{c:?}");
        assert_eq!(c[3], 0.0);
        assert_eq!(heat_cells(&[], 0, 0xFF, 4), vec![0.0; 4]);
    }

    #[test]
    fn find_fields_make_patterns() {
        use eec_emu::datainfo::Pattern;
        assert_eq!(find_pattern(FindMode::Value, "650", "0.25", true, false), Ok(Pattern::Value { raw: 2600, width: 2, signed: false }));
        assert_eq!(find_pattern(FindMode::Value, "-2", "", false, true), Ok(Pattern::Value { raw: -2, width: 1, signed: true }));
        assert!(find_pattern(FindMode::Value, "300", "", false, false).is_err());
        assert_eq!(find_pattern(FindMode::Bytes, "45 ?? 00", "", true, false), Ok(Pattern::Bytes(vec![Some(0x45), None, Some(0)])));
        assert_eq!(find_pattern(FindMode::Code, "ad3w *,Rf6,4e", "", true, false), Ok(Pattern::Code("ad3w *,Rf6,4e".into())));
        assert!(find_pattern(FindMode::Text, "  ", "", true, false).is_err());
    }
}
