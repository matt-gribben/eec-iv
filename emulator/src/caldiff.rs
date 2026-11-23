//! Two images' calibration compared entry by entry (`docs/plans/strategy-compare.md` CMP3):
//! every table, curve, scalar and flag a ledger names on either side, where it is on the other,
//! its values on both sides in units, and B's bytes to copy into A.
//!
//! **Where an entry is on the other side**, most certain first:
//!
//! 1. **Ledger:** the other side's ledger has the same entry (two images of one strategy).
//! 2. **Alignment:** the byte alignment (`crate::compare`) carries the whole entry across, start
//!    and end, with the same length.
//! 3. **Code:** the instructions that form or read the entry's address (`Program` xrefs of kind
//!    `addr` or `read`) sit in functions the code compare (`crate::codediff`) matched; the aligned
//!    instructions on the other side form or read one address, and that is the entry's.
//!
//! Each side's extent is its own: a curve ends where its sentinel is, so two curves can differ
//! in length; copying then takes the longer, when that runs into no other entry.

use std::collections::BTreeSet;

use crate::codediff::CodeCompare;
use crate::compare::{Alignment, DiffKind};
use crate::ledger::StrategyLedger;
use crate::program::{Program, XrefKind};
use crate::regions::{Layout, Region, RegionKind, RegionMap};
use crate::tables::{read_function_with, Width};

/// One image of a calibration compare.
pub struct CalSide<'a> {
    pub map: &'a RegionMap,
    pub prog: Option<&'a Program>,
    pub ledger: Option<&'a StrategyLedger>,
    pub byte: &'a dyn Fn(u16) -> u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Ledger,
    Alignment,
    Code,
}

impl How {
    pub fn name(self) -> &'static str {
        match self {
            How::Ledger => "ledger",
            How::Alignment => "alignment",
            How::Code => "code",
        }
    }
}

/// One entry on both sides.
#[derive(Clone, Debug, PartialEq)]
pub struct EntryDiff {
    /// `table.spark_base`.
    pub entry: String,
    pub name: Option<String>,
    pub kind: RegionKind,
    /// The entry's extent on each side (`None`: not found there).
    pub a: Option<Region>,
    pub b: Option<Region>,
    /// How the side without the ledger entry (or B, when both have it) was found.
    pub how: Option<How>,
    /// Elements that differ (cells, curve points, scalar elements, the flag's bit).
    pub changed: usize,
    pub elements: usize,
    /// The largest B − A in the entry's units (tables and scalars with a scale).
    pub max_delta: Option<f64>,
}

impl EntryDiff {
    /// Both sides found and something differs (or the extents differ in length).
    pub fn differs(&self) -> bool {
        match (&self.a, &self.b) {
            (Some(a), Some(b)) => self.changed > 0 || a.len() != b.len(),
            _ => false,
        }
    }
}

fn is_entry(r: &Region) -> bool {
    r.from_ledger && matches!(r.kind, RegionKind::Table | RegionKind::Curve | RegionKind::Scalar | RegionKind::Flag) && r.entry.is_some()
}

/// The regions of `map` that are ledger entries, by entry, first extent of each.
fn entry_regions(map: &RegionMap) -> Vec<Region> {
    let mut seen = BTreeSet::new();
    map.regions().iter().filter(|r| is_entry(r) && seen.insert(r.entry.clone())).cloned().collect()
}

/// The A address the alignment pairs with B address `b`.
fn a_of(al: &Alignment, b: u16) -> Option<u16> {
    let b = b as u32;
    al.ranges.iter().find(|r| matches!(r.kind, DiffKind::Same | DiffKind::Changed) && b >= r.b && b < r.b + r.b_len).map(|r| (r.a + (b - r.b)) as u16)
}

/// Where the code says `addr` (on the side of `from`) is on the other side: each instruction
/// that forms or reads exactly `addr` is carried across the matched functions, and the aligned
/// instruction's address of the same kind is the answer when every one agrees.
fn by_code(from: &Program, to: &Program, code: &CodeCompare, addr: u16, a_to_b: bool) -> Option<u16> {
    let mut found: BTreeSet<u16> = BTreeSet::new();
    for x in from.xrefs_to(addr, 1).iter().filter(|x| x.to == addr && matches!(x.kind, XrefKind::Addr | XrefKind::Read)) {
        for f in from.functions_at(x.from) {
            let other = if a_to_b { code.b_line(f.entry, x.from) } else { code.a_line(f.entry, x.from) };
            if let Some(site) = other {
                found.extend(to.xrefs_from(site).iter().filter(|y| y.kind == x.kind).map(|y| y.to));
                break;
            }
        }
    }
    (found.len() == 1).then(|| *found.iter().next().expect("one"))
}

/// The other side's extent for an entry found at `lo` there, `like` this side's.
fn extent_at(map: &RegionMap, lo: u16, like: &Region) -> Region {
    let r = map.at(lo);
    if r.lo == lo && is_entry(r) {
        return r.clone();
    }
    // Not an entry there: the same shape at `lo` (a curve's own length comes from its bytes).
    let mut e = like.clone();
    e.hi = lo.wrapping_add(like.hi - like.lo);
    e.lo = lo;
    e
}

/// The element size of an entry's extent, in bytes.
fn element(r: &Region) -> u16 {
    match r.layout {
        Layout::Pairs { width: Width::Byte } => 2,
        Layout::Pairs { width: Width::Word } => 4,
        Layout::Array { size } => size.max(1),
        Layout::Grid { .. } => 1,
        Layout::Plain => (r.len() as u16).min(2).max(1),
    }
}

fn raw(byte: &dyn Fn(u16) -> u8, at: u16, size: u16, signed: bool) -> f64 {
    match (size, signed) {
        (1, false) => byte(at) as f64,
        (1, true) => byte(at) as i8 as f64,
        (_, false) => u16::from_le_bytes([byte(at), byte(at.wrapping_add(1))]) as f64,
        (_, true) => i16::from_le_bytes([byte(at), byte(at.wrapping_add(1))]) as f64,
    }
}

fn counts(a: &CalSide, b: &CalSide, ra: &Region, rb: &Region) -> (usize, usize, Option<f64>) {
    let size = element(ra);
    let n = (ra.len().min(rb.len()) / size as u32) as usize;
    let mut changed = 0;
    let mut max: Option<f64> = None;
    for i in 0..n as u16 {
        let (pa, pb) = (ra.lo.wrapping_add(i * size), rb.lo.wrapping_add(i * size));
        if (0..size).any(|k| (a.byte)(pa.wrapping_add(k)) != (b.byte)(pb.wrapping_add(k))) {
            changed += 1;
            if let (Some(k), RegionKind::Table | RegionKind::Scalar) = (ra.scale, ra.kind) {
                let d = (raw(b.byte, pb, size, ra.signed) - raw(a.byte, pa, size, ra.signed)) * k;
                if max.is_none_or(|m| d.abs() > m.abs()) {
                    max = Some(d);
                }
            }
        }
    }
    if ra.kind == RegionKind::Flag {
        return (usize::from(changed > 0), 1, None);
    }
    // Elements only one side has (a curve with more points) count as changed.
    let longer = (ra.len().max(rb.len()) / size as u32) as usize;
    (changed + (longer - n), longer, max)
}

/// Every ledger entry on either side, found on the other.
pub fn entries(a: &CalSide, b: &CalSide, al: &Alignment, code: Option<&CodeCompare>) -> Vec<EntryDiff> {
    let (ea, eb) = (entry_regions(a.map), entry_regions(b.map));
    let mut out = Vec::new();
    let mut b_done: BTreeSet<String> = BTreeSet::new();
    let code_ab = |addr: u16, a_to_b: bool| -> Option<u16> {
        let (cc, pa, pb) = (code?, a.prog?, b.prog?);
        if a_to_b { by_code(pa, pb, cc, addr, true) } else { by_code(pb, pa, cc, addr, false) }
    };
    for ra in &ea {
        let id = ra.entry.clone().expect("entry");
        let (rb, how) = if let Some(rb) = eb.iter().find(|r| r.entry == ra.entry) {
            (Some(rb.clone()), Some(How::Ledger))
        } else if let (Some(lo), Some(hi)) = (al.b_of(ra.lo), al.b_of(ra.hi)) {
            if hi.wrapping_sub(lo) == ra.hi - ra.lo { (Some(extent_at(b.map, lo, ra)), Some(How::Alignment)) } else { (None, None) }
        } else {
            (None, None)
        };
        let (rb, how) = match (rb, how) {
            (Some(r), h) => (Some(r), h),
            _ => match code_ab(ra.lo, true) {
                Some(lo) => (Some(extent_at(b.map, lo, ra)), Some(How::Code)),
                None => (None, None),
            },
        };
        if let Some(r) = &rb {
            if let Some(e) = &r.entry {
                b_done.insert(e.clone());
            }
            b_done.insert(format!("@{:04X}", r.lo));
        }
        let (changed, elements, max_delta) = rb.as_ref().map_or((0, 0, None), |rb| counts(a, b, ra, rb));
        out.push(EntryDiff { entry: id, name: ra.name.clone(), kind: ra.kind, a: Some(ra.clone()), b: rb, how, changed, elements, max_delta });
    }
    for rb in &eb {
        let id = rb.entry.clone().expect("entry");
        if b_done.contains(&id) || b_done.contains(&format!("@{:04X}", rb.lo)) {
            continue;
        }
        let ra = match (a_of(al, rb.lo), a_of(al, rb.hi)) {
            (Some(lo), Some(hi)) if hi.wrapping_sub(lo) == rb.hi - rb.lo => Some((extent_at(a.map, lo, rb), How::Alignment)),
            _ => code_ab(rb.lo, false).map(|lo| (extent_at(a.map, lo, rb), How::Code)),
        };
        let (ra, how) = match ra {
            Some((r, h)) => (Some(r), Some(h)),
            None => (None, None),
        };
        // Units and element size come from the side with the ledger entry.
        let (changed, elements, max_delta) = ra.as_ref().map_or((0, 0, None), |ra| {
            let mut like = rb.clone();
            like.lo = ra.lo;
            like.hi = ra.hi;
            counts(a, b, &like, rb)
        });
        out.push(EntryDiff { entry: id, name: rb.name.clone(), kind: rb.kind, a: ra, b: Some(rb.clone()), how, changed, elements, max_delta });
    }
    out
}

/// An entry's values on both sides, in units.
#[derive(Clone, Debug, PartialEq)]
pub enum Values {
    Table { rows: Vec<f64>, cols: Vec<f64>, row_name: String, col_name: String, unit: String, a: Vec<f64>, b: Vec<f64> },
    Curve { x_unit: String, y_unit: String, a: Vec<(f64, f64)>, b: Vec<(f64, f64)> },
    Scalar { unit: String, a: Vec<f64>, b: Vec<f64> },
    Flag { bit: u8, a: bool, b: bool },
}

/// The values of `e` on both sides, read with the definition of the side whose ledger has it.
pub fn values(a: &CalSide, b: &CalSide, e: &EntryDiff) -> Option<Values> {
    let (ra, rb) = (e.a.as_ref()?, e.b.as_ref()?);
    let id = e.entry.split_once('.').map(|(_, i)| i)?;
    let ledger = |f: &dyn Fn(&StrategyLedger) -> bool| [a.ledger, b.ledger].into_iter().flatten().find(|l| f(l));
    match e.kind {
        RegionKind::Table => {
            let t = ledger(&|l| l.table(id).is_some())?.table(id)?;
            let d = &t.def;
            let n = d.nrows() * d.ncols();
            let read = |s: &CalSide, lo: u16| (0..n as u16).map(|i| raw(s.byte, lo.wrapping_add(i), 1, d.signed) * d.scale).collect();
            Some(Values::Table { rows: d.rows.labels.clone(), cols: d.cols.labels.clone(), row_name: d.rows.name.clone(), col_name: d.cols.name.clone(), unit: d.unit.clone(), a: read(a, ra.lo), b: read(b, rb.lo) })
        }
        RegionKind::Curve => {
            let f = ledger(&|l| l.function(id).is_some())?.function(id)?;
            let d = &f.def;
            let read = |s: &CalSide, lo: u16| read_function_with(|x| (s.byte)(x), lo, d.width, d.x_signed, d.y_signed).into_iter().map(|(x, y)| (x * d.x_scale, y * d.y_scale)).collect();
            Some(Values::Curve { x_unit: d.x_unit.clone(), y_unit: d.y_unit.clone(), a: read(a, ra.lo), b: read(b, rb.lo) })
        }
        RegionKind::Scalar => {
            let size = element(ra);
            let k = ra.scale.or(rb.scale).unwrap_or(1.0);
            let unit = ledger(&|l| l.scalar(id).is_some()).and_then(|l| l.scalar(id)).and_then(|s| s.unit.clone()).unwrap_or_default();
            let read = |s: &CalSide, r: &Region| (0..(r.len() / size as u32) as u16).map(|i| raw(s.byte, r.lo.wrapping_add(i * size), size, ra.signed) * k).collect();
            Some(Values::Scalar { unit, a: read(a, ra), b: read(b, rb) })
        }
        RegionKind::Flag => {
            let f = [a.ledger, b.ledger].into_iter().flatten().find_map(|l| l.flags.iter().find(|f| f.id == id))?;
            Some(Values::Flag { bit: f.bit, a: (a.byte)(ra.lo) >> f.bit & 1 == 1, b: (b.byte)(rb.lo) >> f.bit & 1 == 1 })
        }
        _ => None,
    }
}

/// B's bytes for `e`, to write at A's address: `(a_addr, bytes)`. A flag copies its bit only.
/// When the two extents differ in length (a curve whose sentinel moved), the longer is copied, so
/// A ends exactly as B does, provided the extra bytes are not another entry on either side.
pub fn copy_bytes(a: &CalSide, b: &CalSide, e: &EntryDiff) -> Result<(u16, Vec<u8>), String> {
    let (Some(ra), Some(rb)) = (&e.a, &e.b) else { return Err(format!("{} is not found in both images", e.entry)) };
    if e.kind == RegionKind::Flag {
        let bit = values(a, b, e).and_then(|v| if let Values::Flag { bit, .. } = v { Some(bit) } else { None }).ok_or_else(|| format!("{}: no flag definition", e.entry))?;
        let (av, bv) = ((a.byte)(ra.lo), (b.byte)(rb.lo));
        return Ok((ra.lo, vec![av & !(1 << bit) | bv & (1 << bit)]));
    }
    let n = ra.len().max(rb.len()) as u16;
    let other_entry = |map: &RegionMap, lo: u16, len: u32| (len as u16..n).find_map(|i| {
        let r = map.at(lo.wrapping_add(i));
        (is_entry(r) && r.entry.as_deref() != Some(e.entry.as_str())).then(|| r.entry.clone().unwrap_or_default())
    });
    if let Some(x) = other_entry(a.map, ra.lo, ra.len()).or_else(|| other_entry(b.map, rb.lo, rb.len())) {
        return Err(format!("{}: {} bytes in A, {} in B, and the longer runs into {x}", e.entry, ra.len(), rb.len()));
    }
    Ok((ra.lo, (0..n).map(|i| (b.byte)(rb.lo.wrapping_add(i))).collect()))
}
