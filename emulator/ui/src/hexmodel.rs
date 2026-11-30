//! The Hex window's model (`docs/plans/analysis-workbench.md` Part 5, HX1 and HX2): rows, colours,
//! the overview strip and its heat channel, the selection footer, the decoded column, the ledger
//! tree, the find fields and the watchpoint a selection makes. No GPUI here, so all of it is
//! unit-tested; `hex_window.rs` only draws what this computes.
//!
//! Everything is in program-database locations ([`Loc`]): the window shows one segment of the
//! region map at a time (an 8061's 64 KB, or on an 8065 the unbanked space or one bank).
//!
//! Colours (`theme::RegionPalette`): a byte's text takes its region's colour (a ledger entry's
//! kind, else what the program database says), the way ImHex colours bytes by the pattern that
//! covers them.

use crate::theme::RegionPalette;
use eec_emu::addr::Addr;
use eec_emu::debug::WatchOn;
use eec_emu::ledger::{self, RamLoc, StrategyLedger};
use eec_emu::program::Loc;
use eec_emu::regions::{self, Region, RegionKind, RegionMap, Segment};
use eec_emu::session::{Command, FindWhat};
use eec_emu::tables::Width;
use eec_emu::Cpu;
use gpui_kit::Rgba;

/// A text colour (an alias, so a signature does not read as a colour literal to the theme lint).
type Colour = Rgba;

// ------------------------------------------------------------------------- colours

/// The text colour of a byte in a region of `kind`.
pub fn colour(p: &RegionPalette, kind: RegionKind) -> Colour {
    match kind {
        RegionKind::Table => p.table,
        RegionKind::Curve => p.curve,
        RegionKind::Scalar => p.scalar,
        RegionKind::Flag => p.flag,
        RegionKind::Ram => p.ram,
        RegionKind::Code => p.code,
        RegionKind::Args => p.args,
        RegionKind::JumpCell => p.jump,
        RegionKind::Vector | RegionKind::Header => p.header,
        RegionKind::Data | RegionKind::Register | RegionKind::Memory => p.data,
        RegionKind::Fill | RegionKind::ZeroRegister | RegionKind::Sfr => p.fill,
    }
}

// ------------------------------------------------------------------------- segments

/// The segment selector's label: `0000-1FFF` on its own, `Bank 1` for a bank.
pub fn segment_label(s: &Segment) -> String {
    match s.bank {
        Some(b) => format!("Bank {b}"),
        None => format!("{:04X}-{:04X}", s.lo, s.hi),
    }
}

/// The segment that holds `at`, else the first.
pub fn segment_of(map: &RegionMap, at: Loc) -> usize {
    map.segments().iter().position(|s| s.lo_loc() <= at && at <= s.hi_loc()).unwrap_or(0)
}

/// Where the window starts on an image: its reset vector's segment (0x2000 in the boot bank).
pub fn start_loc(map: &RegionMap) -> Loc {
    map.loc(Addr { bank: None, addr: 0x2000 }).unwrap_or(0)
}

/// An address as the window writes it: `9574`, or `1:2362` in a bank.
pub fn short(map: &RegionMap, at: Loc) -> String {
    let a = map.addr(at);
    match a.bank {
        Some(b) => format!("{b}:{:04X}", a.addr),
        None => format!("{:04X}", a.addr),
    }
}

/// A range as the window writes it: `9574-95C3`, `1:2362-2363`, or one address.
pub fn span(map: &RegionMap, lo: Loc, hi: Loc) -> String {
    if lo == hi { short(map, lo) } else { format!("{}-{:04X}", short(map, lo), map.addr(hi).addr) }
}

// ------------------------------------------------------------------------- rows

/// Bytes per row when nothing sets it.
pub const DEFAULT_WIDTH: u16 = 16;

/// The rows of a hex view over `lo..=hi` (one segment), `width` bytes each, aligned so that a row
/// starts at `align` (a table's first cell, so each table row is one hex row).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HexRows {
    pub lo: Loc,
    pub hi: Loc,
    pub width: u16,
    /// The first row's start (at or before `lo`; below `lo` when it does not line up).
    pub origin: i64,
}

impl HexRows {
    pub fn new(lo: Loc, hi: Loc, width: u16, align: Loc) -> HexRows {
        let width = width.clamp(1, 64);
        let w = width as i64;
        let origin = lo as i64 - (lo as i64 - align as i64).rem_euclid(w);
        HexRows { lo, hi, width, origin }
    }

    pub fn count(&self) -> usize {
        ((self.hi as i64 - self.origin) / self.width as i64 + 1) as usize
    }

    /// The locations of row `r` that are in range.
    pub fn row(&self, r: usize) -> std::ops::RangeInclusive<Loc> {
        let start = self.row_start(r);
        (start.max(self.lo as i64) as Loc)..=((start + self.width as i64 - 1).min(self.hi as i64) as Loc)
    }

    /// The row's first location (before `lo` on the first row when it does not line up).
    pub fn row_start(&self, r: usize) -> i64 {
        self.origin + r as i64 * self.width as i64
    }

    /// The row holding `at`.
    pub fn row_of(&self, at: Loc) -> usize {
        ((at as i64 - self.origin).max(0) / self.width as i64) as usize
    }
}

/// The row width and alignment the view uses when it follows the entry at `at`: a table's column
/// count from its first cell, else 16 from the segment's start.
pub fn follow(map: &RegionMap, at: Loc) -> (u16, Loc) {
    match (map.row_width(at), map.at(at)) {
        (Some(w), Some(r)) => (w, r.lo),
        _ => (DEFAULT_WIDTH, map.segment(at).map_or(0, |s| s.lo_loc())),
    }
}

// ------------------------------------------------------------------------- selection

/// A selection: where it was started and where it is now (inclusive either way), in one segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub anchor: Loc,
    pub cursor: Loc,
}

impl Selection {
    pub fn at(at: Loc) -> Selection {
        Selection { anchor: at, cursor: at }
    }

    pub fn lo(&self) -> Loc {
        self.anchor.min(self.cursor)
    }

    pub fn hi(&self) -> Loc {
        self.anchor.max(self.cursor)
    }

    pub fn contains(&self, a: Loc) -> bool {
        a >= self.lo() && a <= self.hi()
    }

    pub fn len(&self) -> u32 {
        self.hi() - self.lo() + 1
    }

    /// `9574 - 95C3 (0x50 | 80 bytes)` and what the cursor byte is (`table.spark_base row 0 col 0`).
    pub fn footer(&self, map: &RegionMap) -> String {
        let n = self.len();
        let span = if n == 1 { format!("{} (1 byte)", short(map, self.lo())) } else { format!("{} - {} (0x{n:X} | {n} bytes)", short(map, self.lo()), short(map, self.hi())) };
        format!("{span}  {}", map.describe(self.cursor))
    }

    /// The watchpoint on the selected bytes (at most 64 KB, within one segment).
    pub fn watch(&self, map: &RegionMap, on: WatchOn) -> Command {
        Command::Watch { addr: map.addr(self.lo()), len: self.len().min(0xFFFF) as u16, on, condition: None }
    }
}

/// The watchpoint kinds, in the order the window offers them, with their labels.
pub const WATCH_KINDS: [(WatchOn, &str); 4] = [(WatchOn::Write, "Write"), (WatchOn::Change, "Change"), (WatchOn::Read, "Read"), (WatchOn::Access, "Access")];

/// A watchpoint's line in the list: `15C0 write`, `1:2362-2363 read`.
pub fn watch_text(w: &eec_emu::debug::Watchpoint) -> String {
    let at = |a: u16| match w.bank {
        Some(b) => format!("{b}:{a:04X}"),
        None => format!("{a:04X}"),
    };
    let span = if w.lo == w.hi { at(w.lo) } else { format!("{}-{:04X}", at(w.lo), w.hi) };
    format!("{span} {}", w.on.name())
}

// ------------------------------------------------------------------------- decoded column

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decode {
    Ascii,
    /// Each byte as a signed number.
    Signed,
    /// Table cells in the entry's units; other bytes as dots.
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
    pub fn cell(self, b: u8, region: Option<&Region>) -> String {
        match self {
            Decode::Ascii => (if (0x20..0x7F).contains(&b) { b as char } else { '.' }).to_string(),
            Decode::Signed => format!("{:>5}", b as i8),
            Decode::Units => match region.map(|r| (r.kind, r.scale, r.signed)) {
                Some((RegionKind::Table, Some(k), signed)) => {
                    let v = if signed { b as i8 as f64 } else { b as f64 } * k;
                    format!("{:>7}", compact(v))
                }
                _ => format!("{:>7}", "."),
            },
        }
    }
}

/// A number in at most 6 characters where it fits: `34`, `-2.5`, `0.023`.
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

/// The kind most of each cell's bytes are, over `lo..=hi` (one segment) in `cells` cells.
/// Calibration kinds win over code and data when present, so tables show in a strip of thousands
/// of bytes per cell.
pub fn strip(map: &RegionMap, lo: Loc, hi: Loc, cells: usize) -> Vec<RegionKind> {
    let span = hi - lo + 1;
    let cells = cells.clamp(1, span as usize);
    (0..cells)
        .map(|i| {
            let a = lo + (i as u64 * span as u64 / cells as u64) as Loc;
            let b = lo + ((i as u64 + 1) * span as u64 / cells as u64) as Loc - 1;
            let mut counts: Vec<(RegionKind, u32)> = Vec::new();
            for r in map.overlapping(a, b) {
                let n = r.hi.min(b) - r.lo.max(a) + 1;
                match counts.iter_mut().find(|c| c.0 == r.kind) {
                    Some(c) => c.1 += n,
                    None => counts.push((r.kind, n)),
                }
            }
            counts.iter().filter(|c| c.0.is_calibration()).max_by_key(|c| c.1).or_else(|| counts.iter().max_by_key(|c| c.1)).map_or(RegionKind::Data, |c| c.0)
        })
        .collect()
}

/// The read heat of `lo..=hi` in `cells` cells, each 0 to 1: log of the cell's reads over log of
/// the busiest cell's, so a byte read once still shows.
pub fn heat_cells(heat: &[u32], lo: Loc, hi: Loc, cells: usize) -> Vec<f32> {
    let span = hi - lo + 1;
    let cells = cells.clamp(1, span as usize);
    let sums: Vec<u64> = (0..cells)
        .map(|i| {
            let a = lo + (i as u64 * span as u64 / cells as u64) as Loc;
            let b = lo + ((i as u64 + 1) * span as u64 / cells as u64) as Loc - 1;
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

// ------------------------------------------------------------------------- ledger tree

/// One row of the ledger tree.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeRow {
    /// `tables`, `curves`, `scalars`, `flags`, `ram`.
    pub section: &'static str,
    pub entry: String,
    pub name: String,
    pub at: Loc,
    pub len: u32,
    /// `table 10x8 u8`, `curve 9 byte pairs`, `word s`, `bit 3`, `word s ×0.25`.
    pub layout: String,
    /// The value now: a RAM variable or scalar in its units, a flag 0 or 1; `None` for tables
    /// and curves.
    pub value: Option<f64>,
    pub unit: String,
}

/// The ledger's entries as tree rows, RAM values read live from `cpu`. Entries the map has no
/// location for (outside the image) are left out.
pub fn ledger_rows(l: &StrategyLedger, map: &RegionMap, cpu: &Cpu) -> Vec<TreeRow> {
    let mut v = Vec::new();
    let banked = map.banked();
    let len_of = |id: &str| map.regions().iter().find(|r| r.entry.as_deref() == Some(id)).map_or(1, |r| r.len());
    let loc = |bank: Option<u8>, addr: u16| map.loc(Addr { bank, addr });
    for t in &l.tables {
        let d = &t.def;
        let Some(at) = loc(d.bank, d.addr) else { continue };
        let id = format!("table.{}", t.id);
        v.push(TreeRow { section: "tables", len: len_of(&id), entry: id, name: d.name.clone(), at, layout: format!("table {}x{} {}", d.ncols(), d.nrows(), if d.signed { "s8" } else { "u8" }), value: None, unit: d.unit.clone() });
    }
    for f in &l.functions {
        let d = &f.def;
        let Some(at) = loc(d.bank, d.addr) else { continue };
        let id = format!("function.{}", f.id);
        let len = len_of(&id);
        let pair = if d.width == Width::Word { 4 } else { 2 };
        v.push(TreeRow { section: "curves", entry: id, name: d.name.clone(), at, len, layout: format!("curve {} {} pairs", len / pair, if d.width == Width::Word { "word" } else { "byte" }), value: None, unit: d.y_unit.clone() });
    }
    for s in &l.scalars {
        let Some(at) = s.addr.and_then(|a| loc(s.bank, a)) else { continue };
        let w = s.width.unwrap_or(Width::Byte);
        let (b0, b1) = (regions::byte(&cpu.bus, banked, at), regions::byte(&cpu.bus, banked, at + 1));
        let raw = match (w, s.signed) {
            (Width::Byte, false) => b0 as f64,
            (Width::Byte, true) => b0 as i8 as f64,
            (Width::Word, false) => u16::from_le_bytes([b0, b1]) as f64,
            (Width::Word, true) => u16::from_le_bytes([b0, b1]) as i16 as f64,
        };
        v.push(TreeRow {
            section: "scalars",
            entry: format!("scalar.{}", s.id),
            name: s.name.clone(),
            at,
            len: (if w == Width::Word { 2 } else { 1 }) * s.count.max(1) as u32,
            layout: format!("{}{}{}", if w == Width::Word { "word" } else { "byte" }, if s.signed { " s" } else { "" }, if s.count > 1 { format!(" x{}", s.count) } else { String::new() }),
            value: Some(raw * s.scale.unwrap_or(1.0)),
            unit: s.unit.clone().unwrap_or_default(),
        });
    }
    for f in &l.flags {
        let Some(at) = loc(f.bank, f.addr) else { continue };
        let b = regions::byte(&cpu.bus, banked, at);
        v.push(TreeRow { section: "flags", entry: format!("flag.{}", f.id), name: f.name.clone(), at, len: 1, layout: format!("bit {}", f.bit), value: Some((b >> f.bit & 1) as f64), unit: String::new() });
    }
    for e in &l.ram {
        let (addr, len, layout) = match &e.loc {
            RamLoc::Bit { addr, bit } => (*addr, 1, format!("bit {bit}")),
            RamLoc::Value { addr, width, signed, .. } => (*addr, if *width == Width::Word { 2 } else { 1 }, format!("{}{}", if *width == Width::Word { "word" } else { "byte" }, if *signed { " s" } else { "" })),
            RamLoc::Sum(terms) => (terms.first().map_or(0, |t| t.addr), terms.len() as u32, format!("sum of {}", terms.len())),
        };
        let Some(at) = loc(None, addr) else { continue };
        let scale = e.scale.filter(|k| *k != 1.0).map(|k| format!(" ×{k}")).unwrap_or_default();
        v.push(TreeRow { section: "ram", entry: format!("ram.{}", e.id), name: e.name.clone(), at, len, layout: format!("{layout}{scale}"), value: Some(ledger::read_ram(e, cpu)), unit: e.unit.clone().unwrap_or_default() });
    }
    v
}

// ------------------------------------------------------------------------- find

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

/// What the find panel's fields ask for. A value is in units at `scale` (empty: 1).
pub fn find_what(mode: FindMode, text: &str, scale: &str, word: bool, signed: bool) -> Result<FindWhat, String> {
    let t = text.trim();
    if t.is_empty() {
        return Err("Nothing to find".into());
    }
    Ok(match mode {
        FindMode::Bytes => {
            eec_emu::datainfo::parse_bytes(t)?;
            FindWhat::Bytes(t.to_string())
        }
        FindMode::Text => FindWhat::Text(t.to_string()),
        FindMode::Code => FindWhat::Code(t.to_string()),
        FindMode::Value => {
            let value: f64 = t.parse().map_err(|_| format!("Not a number: {t}"))?;
            let scale: f64 = if scale.trim().is_empty() { 1.0 } else { scale.trim().parse().map_err(|_| format!("Not a scale: {}", scale.trim()))? };
            let width = if word { 2 } else { 1 };
            eec_emu::datainfo::raw_of(value, scale, width, signed)?;
            FindWhat::Value { value, scale, width, signed }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeKind;
    use eec_emu::session::{PlantKind, RoutineSource, RunLength, Session, Value};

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
            for kind in RegionKind::ALL {
                let r = contrast(colour(p, kind), list);
                assert!(r >= 4.5, "{k:?} {} on list: {r:.2}", kind.name());
            }
        }
    }

    #[test]
    fn rows_align_to_a_table() {
        // A 10-column table at 0x9574 in a view from 0x9500.
        let rows = HexRows::new(0x9500, 0x96FF, 10, 0x9574);
        assert_eq!(rows.row_start(rows.row_of(0x9574)), 0x9574);
        assert_eq!(rows.row_start(rows.row_of(0x957E)), 0x957E);
        assert!(rows.origin <= 0x9500 && 0x9500 - rows.origin < 10);
        // Near the segment's start the first row starts below it.
        let low = HexRows::new(0, 0x40, 10, 0x15);
        assert_eq!((low.origin, low.row_start(low.row_of(0x15))), (-9, 0x15));
        assert_eq!(low.row(0), 0..=0);
        assert!(rows.row(rows.count() - 1).contains(&0x96FF));
        // A bank: sixteen from its 0x2000.
        let b1 = HexRows::new(0x1_2000, 0x1_FFFF, 16, 0x1_2000);
        assert_eq!((b1.count(), b1.row_start(1), *b1.row(b1.count() - 1).end()), (0xE00, 0x1_2010, 0x1_FFFF));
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
    fn find_fields_make_requests() {
        assert_eq!(find_what(FindMode::Value, "650", "0.25", true, false), Ok(FindWhat::Value { value: 650.0, scale: 0.25, width: 2, signed: false }));
        assert!(find_what(FindMode::Value, "300", "", false, false).is_err());
        assert!(find_what(FindMode::Value, "x", "", false, false).is_err());
        assert_eq!(find_what(FindMode::Bytes, "45 ?? 00", "", true, false), Ok(FindWhat::Bytes("45 ?? 00".into())));
        assert!(find_what(FindMode::Bytes, "4g", "", true, false).is_err());
        assert_eq!(find_what(FindMode::Code, "ad3w *,Rf6,4e", "", true, false), Ok(FindWhat::Code("ad3w *,Rf6,4e".into())));
        assert!(find_what(FindMode::Text, "  ", "", true, false).is_err());
    }

    fn load(rel: &str) -> Option<Session> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations").join(rel);
        let rom = std::fs::read(path).ok()?;
        let mut s = Session::with_registry(crate::test_library::library().clone());
        s.execute(Command::Load { path: rel.into(), image: rom, layout: None }).unwrap();
        Some(s)
    }

    /// A9L: the footer, the strip and the tree from the session's region map.
    #[test]
    fn a9l_footer_strip_and_tree() {
        let Some(s) = load("GUFB/roms/A9L.bin") else { return };
        let map = s.region_map().unwrap();
        assert_eq!(map.segments().len(), 1);
        assert_eq!(start_loc(&map), 0x2000);
        let sel = Selection { anchor: 0x95C3, cursor: 0x9574 };
        assert_eq!(sel.footer(&map), "9574 - 95C3 (0x50 | 80 bytes)  table.spark_base row 0 col 0");
        assert_eq!(Selection::at(0x2010).footer(&map), "2010 (1 byte)  vector");
        assert_eq!(follow(&map, 0x9580), (10, 0x9574));
        let cells = strip(&map, 0x2000, 0x9FFF, 32);
        assert!(cells.contains(&RegionKind::Table) && cells.contains(&RegionKind::Code));
        let ledger = crate::test_library::library().ledgers.iter().find(|l| l.strategy == "GUFB").unwrap();
        let rows = ledger_rows(ledger, &map, s.cpu().unwrap());
        for r in rows.iter().filter(|r| r.section == "tables") {
            assert_eq!(map.at(r.at).and_then(|x| x.entry.as_deref()), Some(r.entry.as_str()));
        }
        assert!(rows.iter().any(|r| r.section == "ram"));
    }

    /// RUTH: the segments are the unbanked space and each bank; a bank-1 table is a row of its
    /// segment; the watchpoint the inspector's selection makes on 0x15C0 stops after 8:ECDF on
    /// the dyno, as `tests/debug_ruth.rs` finds through the session.
    #[test]
    fn ruth_segments_and_a_watch_from_the_selection() {
        let Some(mut s) = load("ATAFF/roms/RUTH.bin") else { return };
        let map = s.region_map().unwrap();
        let labels: Vec<String> = map.segments().iter().map(segment_label).collect();
        assert_eq!(labels[0], "0000-1FFF");
        assert!(labels.contains(&"Bank 1".to_string()) && labels.contains(&"Bank 8".to_string()), "{labels:?}");
        let t = map.loc(Addr::banked(1, 0x2102)).unwrap();
        assert_eq!(map.segments()[segment_of(&map, t)].bank, Some(1));
        assert_eq!(short(&map, t), "1:2102");
        assert_eq!((span(&map, t, t), span(&map, t, t + 3)), ("1:2102".to_string(), "1:2102-2105".to_string()));
        let ram = map.loc(Addr::plain(0x15C0)).unwrap();
        let watch = Selection::at(ram).watch(&map, WatchOn::Write);
        assert_eq!(watch, Command::Watch { addr: Addr::plain(0x15C0), len: 1, on: WatchOn::Write, condition: None });
        s.execute(Command::Plant(PlantKind::Engine)).unwrap();
        let dyno = "ambient 20\nwarmup 1\nengine-temp 88\nhold 3500\nrollers 60\nstart\nwait 3\nthrottle 100\nwait 5\n";
        let r = s.execute(Command::Routine { source: RoutineSource::Text(dyno.into()), max_seconds: Some(60.0) }).unwrap();
        assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
        s.execute(watch).unwrap();
        assert_eq!(watch_text(&s.debugger().watchpoints()[0]), "15C0 write");
        let r = s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
        let stop = r.get("stop").unwrap_or_else(|| panic!("{r:?}"));
        assert_eq!(stop.get("kind").and_then(Value::as_str), Some("watchpoint"));
        assert_eq!(stop.get("by").and_then(Value::as_str), Some("8:0xECDF"), "{stop:?}");
    }
}
