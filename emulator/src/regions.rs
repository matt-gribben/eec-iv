//! The region map (`docs/plans/analysis-workbench.md` Part 5, HX1; `strategy-compare.md` §3):
//! what every byte of the 64 KB map is, for the hex view's colours, the overview strip, the
//! selection footer, the table-shaped row width and the compare's region pairing.
//!
//! A byte's owner, highest priority first:
//! 1. **A ledger entry** of the strategy's verified ledger: a table (rows × columns of byte
//!    cells), a curve (its (X, Y) pairs down to the sentinel X), a scalar, a flag, a RAM variable.
//!    The ledger says what the bytes mean (FACT or INFERENCE as each entry's label says).
//! 2. **A lookup the run recorded** (`tables::TableCursor`) with no ledger entry: a table with the
//!    column count and the rows read so far, or a curve. FACT for the run.
//! 3. **What the program database says** (`program.rs`, the identity walk): an instruction, an
//!    inline argument, a jump-table cell, an interrupt vector, the image header (0x2000-0x200F
//!    bytes that are not code: on A9L the checksum fix at 0x2004-0x200B, SAD's "FIXSUM").
//! 4. **The address alone**: the zero register, SFRs, the register file, RAM; in the ROM, fill
//!    (a run of 16 or more equal 00 or FF bytes; above the image's checksummed range, also any
//!    32-byte block that repeats with a period of 1, 2 or 4 bytes, the junk some 56 KB copies
//!    carry, as the identity walk treats it) or data nothing above claims.
//!
//! Regions are runs of bytes with one owner; one entry is always one region.

use crate::bus::Bus;
use crate::identity::CodeMap;
use crate::ledger::{RamLoc, StrategyLedger};
use crate::tables::{self, TableCursor, Width};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RegionKind {
    Table,
    Curve,
    Scalar,
    Flag,
    Ram,
    Code,
    /// Inline argument bytes after a call.
    Args,
    /// A jump-table cell holding a code address.
    JumpCell,
    Vector,
    /// 0x2000-0x200F bytes that are not code (the checksum fix and header words).
    Header,
    Fill,
    /// ROM bytes nothing else claims.
    Data,
    ZeroRegister,
    Sfr,
    Register,
    /// RAM (0x0100 up to the ROM) no entry claims.
    Memory,
}

impl RegionKind {
    pub fn name(self) -> &'static str {
        match self {
            RegionKind::Table => "table",
            RegionKind::Curve => "curve",
            RegionKind::Scalar => "scalar",
            RegionKind::Flag => "flag",
            RegionKind::Ram => "ram",
            RegionKind::Code => "code",
            RegionKind::Args => "args",
            RegionKind::JumpCell => "jump cell",
            RegionKind::Vector => "vector",
            RegionKind::Header => "header",
            RegionKind::Fill => "fill",
            RegionKind::Data => "data",
            RegionKind::ZeroRegister => "zero register",
            RegionKind::Sfr => "sfr",
            RegionKind::Register => "register",
            RegionKind::Memory => "memory",
        }
    }

    /// Calibration-like kinds: what a tuner edits and a calibration compare reports.
    pub fn is_calibration(self) -> bool {
        matches!(self, RegionKind::Table | RegionKind::Curve | RegionKind::Scalar | RegionKind::Flag)
    }
}

/// How a region's bytes are laid out, for the footer and the row width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Plain,
    /// Row-major byte cells, `cols` per row.
    Grid { cols: u16 },
    /// (X, Y) pairs of `width`.
    Pairs { width: Width },
    /// `count` elements of `size` bytes.
    Array { size: u16 },
}

/// A run of bytes with one owner.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub lo: u16,
    pub hi: u16,
    pub kind: RegionKind,
    /// The ledger entry (`table.spark_base`), or `None`.
    pub entry: Option<String>,
    /// A name for people: the entry's name, or `lookup 0x9574` for a recorded lookup.
    pub name: Option<String>,
    pub layout: Layout,
    /// From a ledger entry (not a recorded lookup or the program database).
    pub from_ledger: bool,
    /// Engineering value = raw × scale, where the ledger gives it (tables, scalars, RAM).
    pub scale: Option<f64>,
    pub signed: bool,
}

impl Region {
    pub fn len(&self) -> u32 {
        self.hi as u32 - self.lo as u32 + 1
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    /// Where `addr` falls inside the region, in words: `row 2 col 3`, `point 4 y`, `element 1`.
    pub fn position(&self, addr: u16) -> Option<String> {
        let off = (addr - self.lo) as u32;
        match self.layout {
            Layout::Grid { cols } if cols > 0 => Some(format!("row {} col {}", off / cols as u32, off % cols as u32)),
            Layout::Pairs { width } => {
                let w = if width == Width::Word { 2 } else { 1 };
                let (point, part) = (off / (2 * w), if off % (2 * w) < w { "x" } else { "y" });
                Some(format!("point {point} {part}"))
            }
            Layout::Array { size } if size > 0 && self.len() > size as u32 => Some(format!("element {}", off / size as u32)),
            _ => None,
        }
    }
}

/// Who owns a byte while the map is built.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Owner {
    Base(RegionKind),
    /// An index into `entries`.
    Entry(u32),
}

/// Fill: at least this many equal 00 or FF bytes in a row.
const FILL_RUN: usize = 16;

/// The region map of one image (see the module docs).
#[derive(Clone, Debug)]
pub struct RegionMap {
    regions: Vec<Region>,
    /// Per address, the index of its region.
    index: Vec<u32>,
}

impl RegionMap {
    /// Builds the map of the image on `bus` (its ROM as it is now) from its code map, the
    /// verified ledger (if any) and the lookups a run recorded (if any).
    pub fn build(bus: &Bus, map: &CodeMap, ledger: Option<&StrategyLedger>, cursor: Option<&TableCursor>) -> RegionMap {
        let rom = bus.rom_start as usize;
        let mut owner = vec![Owner::Base(RegionKind::Data); 0x10000];
        for (a, o) in owner.iter_mut().enumerate() {
            *o = Owner::Base(match a {
                0..=1 => RegionKind::ZeroRegister,
                2..=0x0F => RegionKind::Sfr,
                0x10..=0xFF => RegionKind::Register,
                _ if a < rom => RegionKind::Memory,
                0x2010..=0x201F => RegionKind::Vector,
                _ if map.is_code(a as u16) => RegionKind::Code,
                _ if map.is_program(a as u16) => RegionKind::Args,
                _ if map.is_pointer(a as u16) => RegionKind::JumpCell,
                0x2000..=0x200F => RegionKind::Header,
                _ => RegionKind::Data,
            });
        }
        // Fill: long runs of 00 or FF among the data bytes; above the checksummed range, also
        // repeating 32-byte blocks.
        if let Some(end) = crate::identity::checksum_end(bus) {
            let mut blk = (end as usize + 1).next_multiple_of(32);
            while blk + 32 <= 0x10000 {
                let w: Vec<u8> = (blk..blk + 32).map(|a| bus.peek8(a as u16)).collect();
                let periodic = [1usize, 2, 4].iter().any(|&p| (p..32).filter(|&i| w[i] == w[i - p]).count() * 100 >= 60 * (32 - p));
                if periodic {
                    for o in owner[blk..blk + 32].iter_mut() {
                        if *o == Owner::Base(RegionKind::Data) {
                            *o = Owner::Base(RegionKind::Fill);
                        }
                    }
                }
                blk += 32;
            }
        }
        let mut a = rom;
        while a < 0x10000 {
            let v = bus.peek8(a as u16);
            let mut b = a;
            while b < 0x10000 && bus.peek8(b as u16) == v && owner[b] == Owner::Base(RegionKind::Data) {
                b += 1;
            }
            if (v == 0xFF || v == 0x00) && b - a >= FILL_RUN {
                owner[a..b].fill(Owner::Base(RegionKind::Fill));
            }
            a = b.max(a + 1);
        }

        // Entries, lowest priority first so that a higher one overwrites.
        let mut entries: Vec<Region> = Vec::new();
        let mut claim = |owner: &mut Vec<Owner>, r: Region, only_base: bool| {
            let i = entries.len() as u32;
            for a in r.lo as usize..=r.hi as usize {
                if !only_base || matches!(owner[a], Owner::Base(_)) {
                    owner[a] = Owner::Entry(i);
                }
            }
            entries.push(r);
        };
        let region = |lo: u16, len: u32, kind, entry: Option<String>, name: Option<String>, layout, from_ledger, scale, signed| Region {
            lo,
            hi: (lo as u32 + len.max(1) - 1).min(0xFFFF) as u16,
            kind,
            entry,
            name,
            layout,
            from_ledger,
            scale,
            signed,
        };
        // Recorded lookups (only where nothing in the ledger is).
        if let Some(c) = cursor {
            for (addr, h) in c.tables() {
                let len = h.ncols as u32 * (h.max_row as u32 + 1);
                claim(&mut owner, region(addr, len, RegionKind::Table, None, Some(format!("lookup 0x{addr:04X}")), Layout::Grid { cols: h.ncols as u16 }, false, None, false), true);
            }
            for (addr, h) in c.functions() {
                let width = if h.word { Width::Word } else { Width::Byte };
                let n = tables::read_function(bus, addr, width, h.x_signed, h.y_signed.unwrap_or(false)).len() as u32;
                let len = n * if h.word { 4 } else { 2 };
                claim(&mut owner, region(addr, len, RegionKind::Curve, None, Some(format!("lookup 0x{addr:04X}")), Layout::Pairs { width }, false, None, false), true);
            }
        }
        if let Some(l) = ledger {
            for e in &l.ram {
                let (scale, unit_signed) = (e.scale, matches!(e.loc, RamLoc::Value { signed: true, .. }));
                let spans: Vec<(u16, u32)> = match &e.loc {
                    RamLoc::Bit { addr, .. } => vec![(*addr, 1)],
                    RamLoc::Value { addr, width, .. } => vec![(*addr, if *width == Width::Word { 2 } else { 1 })],
                    RamLoc::Sum(terms) => terms.iter().map(|t| (t.addr, if t.width == Width::Word { 2 } else { 1 })).collect(),
                };
                for (addr, len) in spans {
                    claim(&mut owner, region(addr, len, RegionKind::Ram, Some(format!("ram.{}", e.id)), Some(e.name.clone()), Layout::Plain, true, scale, unit_signed), false);
                }
            }
            for f in &l.flags {
                claim(&mut owner, region(f.addr, 1, RegionKind::Flag, Some(format!("flag.{}", f.id)), Some(f.name.clone()), Layout::Plain, true, None, false), false);
            }
            for s in &l.scalars {
                let Some(addr) = s.addr else { continue };
                let size = if s.width == Some(Width::Word) { 2 } else { 1 };
                let layout = if s.count > 1 { Layout::Array { size } } else { Layout::Plain };
                claim(&mut owner, region(addr, size as u32 * s.count.max(1) as u32, RegionKind::Scalar, Some(format!("scalar.{}", s.id)), Some(s.name.clone()), layout, true, s.scale, s.signed), false);
            }
            for f in &l.functions {
                let d = &f.def;
                let n = tables::read_function(bus, d.addr, d.width, d.x_signed, d.y_signed).len() as u32;
                let len = n * if d.width == Width::Word { 4 } else { 2 };
                claim(&mut owner, region(d.addr, len, RegionKind::Curve, Some(format!("function.{}", f.id)), Some(d.name.clone()), Layout::Pairs { width: d.width }, true, Some(d.y_scale), d.y_signed), false);
            }
            for t in &l.tables {
                let d = &t.def;
                let len = (d.nrows() * d.ncols()) as u32;
                claim(&mut owner, region(d.addr, len, RegionKind::Table, Some(format!("table.{}", t.id)), Some(d.name.clone()), Layout::Grid { cols: d.ncols() as u16 }, true, Some(d.scale), d.signed), false);
            }
        }

        // Runs of one owner.
        let mut regions = Vec::new();
        let mut index = vec![0u32; 0x10000];
        let mut a = 0usize;
        while a < 0x10000 {
            let o = owner[a];
            let mut b = a + 1;
            while b < 0x10000 && owner[b] == o {
                b += 1;
            }
            let r = match o {
                Owner::Base(kind) => Region { lo: a as u16, hi: (b - 1) as u16, kind, entry: None, name: None, layout: Layout::Plain, from_ledger: false, scale: None, signed: false },
                Owner::Entry(i) => Region { lo: a as u16, hi: (b - 1) as u16, ..entries[i as usize].clone() },
            };
            index[a..b].fill(regions.len() as u32);
            regions.push(r);
            a = b;
        }
        RegionMap { regions, index }
    }

    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// The region holding `addr`.
    pub fn at(&self, addr: u16) -> &Region {
        &self.regions[self.index[addr as usize] as usize]
    }

    /// The index of the region holding `addr` (regions are in address order).
    pub fn index_of(&self, addr: u16) -> usize {
        self.index[addr as usize] as usize
    }

    /// The regions that overlap `lo..=hi`.
    pub fn overlapping(&self, lo: u16, hi: u16) -> &[Region] {
        &self.regions[self.index_of(lo)..=self.index_of(hi)]
    }

    /// The bytes per hex row that make the region at `addr` line up: a table's column count,
    /// a curve's pair size; otherwise `None` (the view's own width).
    pub fn row_width(&self, addr: u16) -> Option<u16> {
        match self.at(addr).layout {
            Layout::Grid { cols } if cols > 0 => Some(cols),
            Layout::Pairs { width: Width::Word } => Some(4),
            Layout::Pairs { width: Width::Byte } => Some(2),
            _ => None,
        }
    }

    /// `table.spark_base row 2 col 3`, `code`, `fill`: what `addr` is, in words.
    pub fn describe(&self, addr: u16) -> String {
        let r = self.at(addr);
        let what = r.entry.clone().or_else(|| r.name.clone()).unwrap_or_else(|| r.kind.name().to_string());
        match r.position(addr) {
            Some(p) => format!("{what} {p}"),
            None => what,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity;

    #[test]
    fn a_plain_image_has_base_regions_only() {
        // 2000: sjmp 2000; the rest FF.
        let mut rom = vec![0xFF; 0x8000];
        rom[0] = 0x27;
        rom[1] = 0xFE;
        let mut bus = Bus::new();
        bus.load_rom(&rom).unwrap();
        let map = identity::code_map(&bus);
        let m = RegionMap::build(&bus, &map, None, None);
        assert_eq!(m.at(0x2000).kind, RegionKind::Code);
        assert_eq!(m.at(0x2004).kind, RegionKind::Header);
        assert_eq!(m.at(0x2012).kind, RegionKind::Vector);
        assert_eq!(m.at(0x3000).kind, RegionKind::Fill);
        assert_eq!(m.at(0x0000).kind, RegionKind::ZeroRegister);
        assert_eq!(m.at(0x0008).kind, RegionKind::Sfr);
        assert_eq!(m.at(0x0030).kind, RegionKind::Register);
        assert_eq!(m.at(0x0300).kind, RegionKind::Memory);
        // Regions tile the map.
        let r = m.regions();
        assert_eq!((r[0].lo, r.last().unwrap().hi), (0, 0xFFFF));
        assert!(r.windows(2).all(|w| w[0].hi as u32 + 1 == w[1].lo as u32));
        assert_eq!(m.describe(0x3000), "fill");
    }
}
