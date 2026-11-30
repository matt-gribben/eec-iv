//! The region map (`docs/plans/analysis-workbench.md` Part 5, HX1): what every byte of the image's
//! address space is, for the hex view's colours, the overview strip, the selection footer and the
//! table-shaped row width.
//!
//! **Locations.** The map uses the program database's locations ([`crate::program::Loc`]): on an
//! 8061 the one 64 KB space; on an 8065 the unbanked space below 0x2000 (registers, SFRs, RAM and
//! device windows) and, for each bank the image holds, 0x2000-0xFFFF of that bank. Each of these
//! is a [`Segment`]; regions never cross one.
//!
//! A byte's owner, highest priority first:
//! 1. **A ledger entry** of the strategy's verified ledger: a table (rows x columns of byte cells),
//!    a curve (its (X, Y) pairs down to the sentinel X), a scalar, a flag, a RAM variable, at its
//!    bank (an unbanked ledger address at 0x2000 or above is in the boot bank, as the ledger
//!    writes it). The ledger says what the bytes mean (FACT or INFERENCE as each entry's label says).
//! 2. **A lookup the run recorded** (`tables::TableCursor`) with no ledger entry: a table with the
//!    column count and the rows read so far, or a curve, in the bank it was read in. FACT for the
//!    run.
//! 3. **What the program database says** ([`Program`]): an instruction, an inline argument, a
//!    jump-table cell, an interrupt vector (0x2010-0x201F on an 8061; 0x2010-0x205F in every bank
//!    of an 8065), the image header (0x2000-0x200F bytes that are not code: on A9L the checksum fix
//!    at 0x2004-0x200B).
//! 4. **The address alone**: the zero register, SFRs, the register file, RAM; in the ROM, fill (a
//!    run of 16 or more equal 00 or FF bytes; on an 8061, above the image's checksummed range, also
//!    any 32-byte block that repeats with a period of 1, 2 or 4 bytes, the junk some 56 KB copies
//!    carry, as the identity walk treats it) or data nothing above claims.
//!
//! Regions are runs of bytes with one owner; one entry is always one region.

use crate::addr::Addr;
use crate::bus::Bus;
use crate::ledger::{RamLoc, StrategyLedger};
use crate::program::{addr_of, bank_of, loc_of, Loc, Program};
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
    /// RAM (and device windows) no entry claims.
    Memory,
}

impl RegionKind {
    pub const ALL: [RegionKind; 16] = [
        RegionKind::Table,
        RegionKind::Curve,
        RegionKind::Scalar,
        RegionKind::Flag,
        RegionKind::Ram,
        RegionKind::Code,
        RegionKind::Args,
        RegionKind::JumpCell,
        RegionKind::Vector,
        RegionKind::Header,
        RegionKind::Fill,
        RegionKind::Data,
        RegionKind::ZeroRegister,
        RegionKind::Sfr,
        RegionKind::Register,
        RegionKind::Memory,
    ];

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

    /// Calibration-like kinds: what a tuner edits.
    pub fn is_calibration(self) -> bool {
        matches!(self, RegionKind::Table | RegionKind::Curve | RegionKind::Scalar | RegionKind::Flag)
    }

    /// Program kinds: what the code is made of.
    pub fn is_program(self) -> bool {
        matches!(self, RegionKind::Code | RegionKind::Args | RegionKind::JumpCell | RegionKind::Vector | RegionKind::Header)
    }

    fn index(self) -> u32 {
        RegionKind::ALL.iter().position(|&k| k == self).expect("listed") as u32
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
    /// Elements of `size` bytes.
    Array { size: u16 },
}

/// A run of bytes with one owner, `lo..=hi` in one [`Segment`].
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub lo: Loc,
    pub hi: Loc,
    pub kind: RegionKind,
    /// The ledger entry (`table.spark_base`), or `None`.
    pub entry: Option<String>,
    /// A name for people: the entry's name, or `lookup 0x9574` for a recorded lookup.
    pub name: Option<String>,
    pub layout: Layout,
    /// From a ledger entry (not a recorded lookup or the program database).
    pub from_ledger: bool,
    /// Engineering value = raw x scale, where the ledger gives it (tables, scalars, RAM).
    pub scale: Option<f64>,
    pub signed: bool,
}

impl Region {
    pub fn len(&self) -> u32 {
        self.hi - self.lo + 1
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    /// Where `at` falls inside the region, in words: `row 2 col 3`, `point 4 y`, `element 1`.
    pub fn position(&self, at: Loc) -> Option<String> {
        let off = at.checked_sub(self.lo)?;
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

/// A contiguous run of locations: the unbanked space, or one bank's 0x2000-0xFFFF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub bank: Option<u8>,
    pub lo: u16,
    pub hi: u16,
}

impl Segment {
    pub fn lo_loc(&self) -> Loc {
        loc_of(self.bank, self.lo)
    }

    pub fn hi_loc(&self) -> Loc {
        loc_of(self.bank, self.hi)
    }

    pub fn contains(&self, at: Loc) -> bool {
        at >= self.lo_loc() && at <= self.hi_loc()
    }
}

/// Who owns a byte while the map is built: a base kind, or (high bit set) an entry index.
const ENTRY: u32 = 0x8000_0000;
/// Not in any segment.
const NOWHERE: u32 = u32::MAX;

/// Fill: at least this many equal 00 or FF bytes in a row.
const FILL_RUN: usize = 16;

/// The region map of one image (see the module docs).
#[derive(Clone, Debug)]
pub struct RegionMap {
    banked: bool,
    segments: Vec<Segment>,
    regions: Vec<Region>,
    /// Per location, the index of its region ([`NOWHERE`] outside every segment).
    index: Vec<u32>,
}

/// What the program database makes of the byte at `at`, whatever a ledger says of it: an
/// instruction's byte, a call's inline argument, a jump-table cell, an interrupt vector or the
/// image header (0x2000-0x200F of each ROM space), the program kinds of [`RegionMap::build`];
/// `None` for anything else. The calibration editor refuses these bytes (constants-editor.md
/// D9), so a ledger entry over code cannot make it editable.
pub fn program_kind(prog: &Program, at: Loc) -> Option<RegionKind> {
    let a = addr_of(at);
    let rom = if prog.banked { a >= 0x2000 } else { a >= prog.rom_start };
    if !rom {
        return None;
    }
    // The instruction starting at or before `at`, if it reaches it.
    let i = prog.locs.partition_point(|&l| l <= at);
    if i > 0 && at < prog.locs[i - 1] + prog.instrs[i - 1].len as Loc {
        return Some(RegionKind::Code);
    }
    if prog.calls.iter().any(|c| c.args > 0 && at >= c.site + c.len as Loc && at < c.return_to()) {
        return Some(RegionKind::Args);
    }
    let j = prog.jump_cells.partition_point(|&c| c <= at);
    if j > 0 && at <= prog.jump_cells[j - 1] + 1 {
        return Some(RegionKind::JumpCell);
    }
    let vector_end: u16 = if prog.banked { 0x205F } else { 0x201F };
    match a {
        0x2010.. if a <= vector_end => Some(RegionKind::Vector),
        0x2000..=0x200F => Some(RegionKind::Header),
        _ => None,
    }
}

/// The location of a data address `addr` named with `bank`: unbanked below 0x2000 and on an 8061;
/// on an 8065 at 0x2000 or above in `bank` (the boot bank when it names none).
pub fn data_loc(banked: bool, bank: Option<u8>, addr: u16) -> Loc {
    if banked && addr >= 0x2000 {
        loc_of(Some(bank.unwrap_or(crate::image::BOOT_BANK)), addr)
    } else {
        addr as Loc
    }
}

/// The image's byte at `at`, as the ROM holds it now (the bank's own ROM on an 8065).
pub fn byte(bus: &Bus, banked: bool, at: Loc) -> u8 {
    if banked && addr_of(at) >= 0x2000 {
        bus.rom65(bank_of(at), addr_of(at))
    } else {
        bus.peek8(addr_of(at))
    }
}

impl RegionMap {
    /// Builds the map of the image on `bus` (its ROM as it is now) from its program database, the
    /// verified ledger (if any), the lookups a run recorded (if any) and, on an 8061, the last
    /// byte of the image's own checksum range as found at load (fill is looked for above it).
    pub fn build(bus: &Bus, prog: &Program, ledger: Option<&StrategyLedger>, cursor: Option<&TableCursor>, checksum_end: Option<u16>) -> RegionMap {
        let banked = prog.banked;
        let space = prog.space();
        let mut segments = Vec::new();
        if banked {
            segments.push(Segment { bank: None, lo: 0, hi: 0x1FFF });
            for b in (0..16u8).filter(|&b| bus.has_image_bank(b)) {
                segments.push(Segment { bank: Some(b), lo: 0x2000, hi: 0xFFFF });
            }
        } else {
            segments.push(Segment { bank: None, lo: 0, hi: 0xFFFF });
        }
        let base = |k: RegionKind| k.index();
        let mut owner = vec![NOWHERE; space];
        let rom = prog.rom_start as u32;
        for s in &segments {
            for at in s.lo_loc()..=s.hi_loc() {
                let a = addr_of(at) as u32;
                let k = match a {
                    0..=1 => RegionKind::ZeroRegister,
                    _ if banked && a <= 0x23 => RegionKind::Sfr,
                    _ if banked && a <= 0x3FF => RegionKind::Register,
                    2..=0x0F => RegionKind::Sfr,
                    0x10..=0xFF => RegionKind::Register,
                    _ if a < rom => RegionKind::Memory,
                    0x2000..=0x200F => RegionKind::Header,
                    _ => RegionKind::Data,
                };
                owner[at as usize] = base(k);
            }
        }
        let set = |owner: &mut Vec<u32>, at: Loc, k: RegionKind| {
            if let Some(o) = owner.get_mut(at as usize) {
                if *o != NOWHERE {
                    *o = base(k);
                }
            }
        };
        // The program, lowest priority first.
        for &c in &prog.jump_cells {
            set(&mut owner, c, RegionKind::JumpCell);
            set(&mut owner, c + 1, RegionKind::JumpCell);
        }
        for c in prog.calls.iter().filter(|c| c.args > 0) {
            for at in c.site + c.len as Loc..c.return_to() {
                set(&mut owner, at, RegionKind::Args);
            }
        }
        for (i, &at) in prog.locs.iter().enumerate() {
            for k in 0..prog.instrs[i].len as Loc {
                set(&mut owner, at + k, RegionKind::Code);
            }
        }
        let vector_end: u16 = if banked { 0x205F } else { 0x201F };
        for s in segments.iter().filter(|s| s.hi >= 0x2010) {
            for a in 0x2010..=vector_end {
                set(&mut owner, loc_of(s.bank, a), RegionKind::Vector);
            }
        }
        // Fill: long runs of 00 or FF among the data bytes; on an 8061, above the checksummed
        // range, also repeating 32-byte blocks.
        let data = base(RegionKind::Data);
        if !banked {
            if let Some(end) = checksum_end {
                let mut blk = (end as usize + 1).next_multiple_of(32);
                while blk + 32 <= 0x10000 {
                    let w: Vec<u8> = (blk..blk + 32).map(|a| bus.peek8(a as u16)).collect();
                    let periodic = [1usize, 2, 4].iter().any(|&p| (p..32).filter(|&i| w[i] == w[i - p]).count() * 100 >= 60 * (32 - p));
                    if periodic {
                        for o in owner[blk..blk + 32].iter_mut().filter(|o| **o == data) {
                            *o = base(RegionKind::Fill);
                        }
                    }
                    blk += 32;
                }
            }
        }
        for s in segments.iter().filter(|s| !banked || s.bank.is_some()) {
            let (lo, hi) = (if banked { s.lo_loc() } else { rom } as usize, s.hi_loc() as usize + 1);
            let mut a = lo;
            while a < hi {
                let v = byte(bus, banked, a as Loc);
                let mut b = a;
                while b < hi && byte(bus, banked, b as Loc) == v && owner[b] == data {
                    b += 1;
                }
                if (v == 0xFF || v == 0x00) && b - a >= FILL_RUN {
                    owner[a..b].fill(base(RegionKind::Fill));
                }
                a = b.max(a + 1);
            }
        }

        // Entries, lowest priority first so that a higher one overwrites.
        let mut entries: Vec<Region> = Vec::new();
        let seg_end = |at: Loc| segments.iter().find(|s| s.contains(at)).map(|s| s.hi_loc());
        let mut claim = |owner: &mut Vec<u32>, r: Region, only_base: bool| {
            let Some(end) = seg_end(r.lo) else { return };
            let i = entries.len() as u32;
            for at in r.lo..=r.hi.min(end) {
                let o = &mut owner[at as usize];
                if !only_base || *o & ENTRY == 0 {
                    *o = ENTRY | i;
                }
            }
            entries.push(Region { hi: r.hi.min(end), ..r });
        };
        let region = |lo: Loc, len: u32, kind, entry: Option<String>, name: Option<String>, layout, from_ledger, scale, signed| Region {
            lo,
            hi: lo + len.max(1) - 1,
            kind,
            entry,
            name,
            layout,
            from_ledger,
            scale,
            signed,
        };
        let show = |at: Loc| if banked && addr_of(at) >= 0x2000 { Addr::banked(bank_of(at), addr_of(at)) } else { Addr::plain(addr_of(at)) };
        // Recorded lookups (only where nothing in the ledger is).
        if let Some(c) = cursor {
            for (addr, h) in c.tables() {
                let at = data_loc(banked, h.bank, addr);
                let len = h.ncols as u32 * (h.max_row as u32 + 1);
                claim(&mut owner, region(at, len, RegionKind::Table, None, Some(format!("lookup {}", show(at))), Layout::Grid { cols: h.ncols as u16 }, false, None, false), true);
            }
            for (addr, h) in c.functions() {
                let at = data_loc(banked, h.bank, addr);
                let width = if h.word { Width::Word } else { Width::Byte };
                let n = tables::read_function(bus, show(at), width, h.x_signed, h.y_signed.unwrap_or(false)).len() as u32;
                let len = n * if h.word { 4 } else { 2 };
                claim(&mut owner, region(at, len, RegionKind::Curve, None, Some(format!("lookup {}", show(at))), Layout::Pairs { width }, false, None, false), true);
            }
        }
        if let Some(l) = ledger {
            for e in &l.ram {
                let (scale, unit_signed) = (e.scale, matches!(e.loc, RamLoc::Value { signed: true, .. }));
                let spans: Vec<(u16, u32)> = match &e.loc {
                    RamLoc::Bit { addr, .. } => vec![(*addr, 1)],
                    RamLoc::Value { addr, width, .. } => vec![(*addr, if *width == Width::Word { 2 } else { 1 } * e.count.max(1) as u32)],
                    RamLoc::Sum(terms) => terms.iter().map(|t| (t.addr, if t.width == Width::Word { 2 } else { 1 })).collect(),
                };
                for (addr, len) in spans {
                    claim(&mut owner, region(addr as Loc, len, RegionKind::Ram, Some(format!("ram.{}", e.id)), Some(e.name.clone()), Layout::Plain, true, scale, unit_signed), false);
                }
            }
            for f in &l.flags {
                claim(&mut owner, region(data_loc(banked, f.bank, f.addr), 1, RegionKind::Flag, Some(format!("flag.{}", f.id)), Some(f.name.clone()), Layout::Plain, true, None, false), false);
            }
            for s in &l.scalars {
                let Some(addr) = s.addr else { continue };
                let size = if s.width == Some(Width::Word) { 2 } else { 1 };
                let layout = if s.count > 1 { Layout::Array { size } } else { Layout::Plain };
                claim(&mut owner, region(data_loc(banked, s.bank, addr), size as u32 * s.count.max(1) as u32, RegionKind::Scalar, Some(format!("scalar.{}", s.id)), Some(s.name.clone()), layout, true, s.scale, s.signed), false);
            }
            for f in &l.functions {
                let d = &f.def;
                let at = data_loc(banked, d.bank, d.addr);
                let n = tables::read_function(bus, show(at), d.width, d.x_signed, d.y_signed).len() as u32;
                let len = n * if d.width == Width::Word { 4 } else { 2 };
                claim(&mut owner, region(at, len, RegionKind::Curve, Some(format!("function.{}", f.id)), Some(d.name.clone()), Layout::Pairs { width: d.width }, true, Some(d.y_scale), d.y_signed), false);
            }
            for t in &l.tables {
                let d = &t.def;
                let len = (d.nrows() * d.ncols()) as u32;
                claim(&mut owner, region(data_loc(banked, d.bank, d.addr), len, RegionKind::Table, Some(format!("table.{}", t.id)), Some(d.name.clone()), Layout::Grid { cols: d.ncols() as u16 }, true, Some(d.scale), d.signed), false);
            }
        }

        // Runs of one owner, per segment.
        let mut regions = Vec::new();
        let mut index = vec![NOWHERE; space];
        for s in &segments {
            let (lo, hi) = (s.lo_loc() as usize, s.hi_loc() as usize + 1);
            let mut a = lo;
            while a < hi {
                let o = owner[a];
                let mut b = a + 1;
                while b < hi && owner[b] == o {
                    b += 1;
                }
                let (rl, rh) = (a as Loc, (b - 1) as Loc);
                let r = if o & ENTRY != 0 {
                    Region { lo: rl, hi: rh, ..entries[(o & !ENTRY) as usize].clone() }
                } else {
                    Region { lo: rl, hi: rh, kind: RegionKind::ALL[o as usize], entry: None, name: None, layout: Layout::Plain, from_ledger: false, scale: None, signed: false }
                };
                index[a..b].fill(regions.len() as u32);
                regions.push(r);
                a = b;
            }
        }
        RegionMap { banked, segments, regions, index }
    }

    /// An 8065 image: locations carry a bank above 0x2000.
    pub fn banked(&self) -> bool {
        self.banked
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// `at` as an [`Addr`] (banked on an 8065 above 0x2000).
    pub fn addr(&self, at: Loc) -> Addr {
        if self.banked && addr_of(at) >= 0x2000 {
            Addr::banked(bank_of(at), addr_of(at))
        } else {
            Addr::plain(addr_of(at))
        }
    }

    /// The location of `a`: unbanked below 0x2000 and on an 8061; on an 8065 above it, in its bank
    /// (the boot bank when it names none). `None` outside every segment.
    pub fn loc(&self, a: Addr) -> Option<Loc> {
        let at = match (self.banked, a.bank) {
            (false, None) | (false, Some(crate::image::BOOT_BANK)) => a.addr as Loc,
            (false, Some(_)) => return None,
            (true, b) => data_loc(true, b, a.addr),
        };
        self.index_of(at).map(|_| at)
    }

    /// The index of the region holding `at` (regions are in location order).
    pub fn index_of(&self, at: Loc) -> Option<usize> {
        self.index.get(at as usize).copied().filter(|&i| i != NOWHERE).map(|i| i as usize)
    }

    /// The region holding `at`.
    pub fn at(&self, at: Loc) -> Option<&Region> {
        self.index_of(at).map(|i| &self.regions[i])
    }

    /// The segment holding `at`.
    pub fn segment(&self, at: Loc) -> Option<&Segment> {
        self.segments.iter().find(|s| s.contains(at))
    }

    /// The regions that overlap `lo..=hi` (clipped to `lo`'s segment).
    pub fn overlapping(&self, lo: Loc, hi: Loc) -> &[Region] {
        let (Some(s), Some(i)) = (self.segment(lo), self.index_of(lo)) else { return &[] };
        let j = self.index_of(hi.min(s.hi_loc()).max(lo)).unwrap_or(i);
        &self.regions[i..=j]
    }

    /// The bytes per hex row that make the region at `at` line up: a table's column count, a
    /// curve's pair size; otherwise `None` (the view's own width).
    pub fn row_width(&self, at: Loc) -> Option<u16> {
        match self.at(at)?.layout {
            Layout::Grid { cols } if cols > 0 => Some(cols),
            Layout::Pairs { width: Width::Word } => Some(4),
            Layout::Pairs { width: Width::Byte } => Some(2),
            _ => None,
        }
    }

    /// `table.spark_base row 2 col 3`, `code`, `fill`: what `at` is, in words.
    pub fn describe(&self, at: Loc) -> String {
        let Some(r) = self.at(at) else { return "outside the image".into() };
        let what = r.entry.clone().or_else(|| r.name.clone()).unwrap_or_else(|| r.kind.name().to_string());
        match r.position(at) {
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
        let prog = Program::build(&bus, &map);
        let m = RegionMap::build(&bus, &prog, None, None, crate::identity::checksum_end(&bus));
        let kind = |a: u32| m.at(a).unwrap().kind;
        assert_eq!(kind(0x2000), RegionKind::Code);
        assert_eq!(kind(0x2004), RegionKind::Header);
        assert_eq!(kind(0x2012), RegionKind::Vector);
        assert_eq!(kind(0x3000), RegionKind::Fill);
        assert_eq!(kind(0x0000), RegionKind::ZeroRegister);
        assert_eq!(kind(0x0008), RegionKind::Sfr);
        assert_eq!(kind(0x0030), RegionKind::Register);
        assert_eq!(kind(0x0300), RegionKind::Memory);
        // Regions tile the map.
        let r = m.regions();
        assert_eq!((r[0].lo, r.last().unwrap().hi), (0, 0xFFFF));
        assert!(r.windows(2).all(|w| w[0].hi + 1 == w[1].lo));
        assert_eq!(m.describe(0x3000), "fill");
        assert_eq!(m.loc(Addr::banked(1, 0x3000)), None);
    }
}
