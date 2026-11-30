//! Data information, find and checksums for an image (analysis-workbench HX2, §5.1, §5.2): what
//! ImHex's data information, find and hashes views give a file, for an EEC-IV or EEC-V image.
//!
//! Every range is in program-database locations ([`crate::program::Loc`]) and stays inside one
//! segment of the region map (the unbanked space, or one bank of an 8065).
//!
//! - [`windows`]: entropy, byte classes (the region map's kinds) and read heat per window, so the
//!   calibration area of an image with no notes stands out.
//! - [`histogram`] of a range.
//! - [`heat_ranges`]: the bytes the strategy read as data, in runs, each with the region that owns
//!   it; the runs no ledger entry covers are what to define next.
//! - [`find`]: byte patterns with wildcards, numbers by width, sign and scale, text, and
//!   instruction patterns over the code the program database reached.
//! - [`word_sum`] and [`byte_sum`] of a range.

use crate::bus::Bus;
use crate::program::{Loc, Program};
use crate::regions::{self, RegionKind, RegionMap};

/// Shannon entropy of `bytes`, bits per byte (0 to 8).
pub fn entropy(bytes: &[u8]) -> f64 {
    if bytes.is_empty() {
        return 0.0;
    }
    let h = histogram_of(bytes);
    let n = bytes.len() as f64;
    h.iter().filter(|&&c| c > 0).map(|&c| c as f64 / n).map(|p| -p * p.log2()).sum()
}

fn histogram_of(bytes: &[u8]) -> [u32; 256] {
    let mut h = [0u32; 256];
    for &b in bytes {
        h[b as usize] += 1;
    }
    h
}

/// The bytes `lo..=hi` as the machine holds them now (edits included).
pub fn bytes(bus: &Bus, banked: bool, lo: Loc, hi: Loc) -> Vec<u8> {
    (lo..=hi).map(|a| regions::byte(bus, banked, a)).collect()
}

/// Byte counts of `lo..=hi`.
pub fn histogram(bus: &Bus, banked: bool, lo: Loc, hi: Loc) -> [u32; 256] {
    histogram_of(&bytes(bus, banked, lo, hi))
}

/// One window of a segment.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub lo: Loc,
    pub hi: Loc,
    /// Bits per byte.
    pub entropy: f64,
    /// Bytes of each kind in [`RegionKind::ALL`] order.
    pub classes: [u32; RegionKind::ALL.len()],
    /// Data reads of the window's bytes (0 with no heat).
    pub reads: u64,
    /// Bytes read at least once.
    pub read_bytes: u32,
}

impl Window {
    /// The kind most of its bytes are.
    pub fn main_class(&self) -> RegionKind {
        let i = (0..self.classes.len()).max_by_key(|&i| self.classes[i]).unwrap_or(0);
        RegionKind::ALL[i]
    }
}

/// `lo..=hi` in windows of `size` bytes.
pub fn windows(bus: &Bus, map: &RegionMap, heat: &[u32], lo: Loc, hi: Loc, size: u32) -> Vec<Window> {
    let size = size.max(1);
    let mut out = Vec::new();
    let mut a = lo;
    while a <= hi {
        let b = (a + size - 1).min(hi);
        let data = bytes(bus, map.banked(), a, b);
        let mut classes = [0u32; RegionKind::ALL.len()];
        for r in map.overlapping(a, b) {
            let n = r.hi.min(b) - r.lo.max(a) + 1;
            classes[RegionKind::ALL.iter().position(|k| *k == r.kind).expect("listed")] += n;
        }
        let (mut reads, mut read_bytes) = (0u64, 0u32);
        for x in a..=b {
            let h = heat.get(x as usize).copied().unwrap_or(0);
            reads += h as u64;
            read_bytes += u32::from(h > 0);
        }
        out.push(Window { lo: a, hi: b, entropy: entropy(&data), classes, reads, read_bytes });
        a = b + 1;
    }
    out
}

/// A run of bytes the strategy read as data.
#[derive(Clone, Debug, PartialEq)]
pub struct HeatRange {
    pub lo: Loc,
    pub hi: Loc,
    pub reads: u64,
    pub kind: RegionKind,
    /// The ledger entry that covers it.
    pub entry: Option<String>,
}

/// The read bytes of `lo..=hi`, in runs of adjacent read bytes with one owning region (a run does
/// not cross a segment).
pub fn heat_ranges(map: &RegionMap, heat: &[u32], lo: Loc, hi: Loc) -> Vec<HeatRange> {
    let mut out: Vec<HeatRange> = Vec::new();
    for a in lo as usize..=hi as usize {
        let Some(&h) = heat.get(a) else { break };
        if h == 0 {
            continue;
        }
        let Some(r) = map.at(a as Loc) else { continue };
        let entry = r.entry.clone().filter(|_| r.from_ledger);
        match out.last_mut() {
            Some(last) if last.hi as usize + 1 == a && last.kind == r.kind && last.entry == entry && map.segment(last.lo) == map.segment(a as Loc) => {
                last.hi = a as Loc;
                last.reads += h as u64;
            }
            _ => out.push(HeatRange { lo: a as Loc, hi: a as Loc, reads: h as u64, kind: r.kind, entry }),
        }
    }
    out
}

/// What to find.
#[derive(Clone, Debug, PartialEq)]
pub enum Pattern {
    /// Bytes, `None` for a wildcard.
    Bytes(Vec<Option<u8>>),
    /// A raw value, little-endian, of `width` bytes (1 or 2).
    Value { raw: i64, width: u8, signed: bool },
    /// ASCII text.
    Text(String),
    /// Instructions whose text matches (case-insensitive; `*` any run of characters).
    Code(String),
}

/// Why a find pattern is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatternError {
    NotAByte(String),
    Empty,
    BadScale,
    OutOfRange(String),
}

impl std::fmt::Display for PatternError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PatternError::NotAByte(p) => write!(f, "not a byte: {p:?} (hex digit pairs, ?? for any byte)"),
            PatternError::Empty => f.write_str("give at least one byte to find"),
            PatternError::BadScale => f.write_str("scale must be a non-zero number"),
            PatternError::OutOfRange(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for PatternError {}

impl From<PatternError> for String {
    fn from(e: PatternError) -> String {
        e.to_string()
    }
}

/// The longest pattern accepted (bytes, text or code), so a find stays bounded.
pub const MAX_PATTERN: usize = 256;

/// Parses `12 ?? 3f`, `12??3F` or `12 * 3f` (wildcards `??`, `?` or `*`).
pub fn parse_bytes(s: &str) -> Result<Vec<Option<u8>>, PatternError> {
    let mut out = Vec::new();
    let t: Vec<char> = s.chars().filter(|c| !c.is_whitespace() && *c != ',').collect();
    let mut i = 0;
    while i < t.len() {
        if out.len() > MAX_PATTERN {
            return Err(PatternError::OutOfRange(format!("a pattern is at most {MAX_PATTERN} bytes")));
        }
        if t[i] == '*' {
            out.push(None);
            i += 1;
        } else if t[i] == '?' {
            out.push(None);
            i += if t.get(i + 1) == Some(&'?') { 2 } else { 1 };
        } else {
            let pair: String = t[i..(i + 2).min(t.len())].iter().collect();
            let b = u8::from_str_radix(&pair, 16).map_err(|_| PatternError::NotAByte(pair.clone()))?;
            out.push(Some(b));
            i += 2;
        }
    }
    if out.is_empty() || out.iter().all(Option::is_none) {
        return Err(PatternError::Empty);
    }
    Ok(out)
}

/// The raw value of `value` at `scale` (engineering = raw x scale), checked against the width.
pub fn raw_of(value: f64, scale: f64, width: u8, signed: bool) -> Result<i64, PatternError> {
    if scale == 0.0 || !scale.is_finite() || !value.is_finite() {
        return Err(PatternError::BadScale);
    }
    let raw = (value / scale).round() as i64;
    let (lo, hi) = match (width, signed) {
        (1, false) => (0, 255),
        (1, true) => (-128, 127),
        (2, false) => (0, 65535),
        _ => (-32768, 32767),
    };
    if raw < lo || raw > hi {
        return Err(PatternError::OutOfRange(format!(
            "{value} at {scale} per count is raw {raw}, outside {lo}..{hi} for a {} {}",
            if signed { "signed" } else { "unsigned" },
            if width == 1 { "byte" } else { "word" }
        )));
    }
    Ok(raw)
}

/// Whether `text` matches `pat`: case-insensitive, runs of spaces as one, `*` any run of
/// characters; the pieces between `*` found in order anywhere in the text.
pub fn glob(pat: &str, text: &str) -> bool {
    let norm = |s: &str| s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    let (p, t) = (norm(pat), norm(text));
    let mut at = 0;
    for part in p.split('*').map(str::trim).filter(|x| !x.is_empty()) {
        match t[at..].find(part) {
            Some(k) => at += k + part.len(),
            None => return false,
        }
    }
    true
}

/// One match.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub at: Loc,
    pub len: u16,
    /// The instruction for a code match, else the matched bytes in hex.
    pub text: String,
}

/// Every match of `pat` in `lo..=hi` (one segment), up to `limit` (and whether there were more).
/// Code is searched over the instructions the program database reached.
pub fn find(bus: &Bus, prog: &Program, pat: &Pattern, lo: Loc, hi: Loc, limit: usize) -> (Vec<Found>, bool) {
    let banked = prog.banked;
    let mut out = Vec::new();
    let hex = |a: Loc, n: u16| (0..n as Loc).map(|i| format!("{:02X}", regions::byte(bus, banked, a + i))).collect::<Vec<_>>().join(" ");
    let mut push = |f: Found| -> bool {
        if out.len() == limit {
            return false;
        }
        out.push(f);
        true
    };
    match pat {
        Pattern::Code(p) => {
            let i0 = prog.locs.partition_point(|&l| l < lo);
            for (i, &at) in prog.locs.iter().enumerate().skip(i0).take_while(|(_, l)| **l <= hi) {
                let ins = &prog.instrs[i];
                let text = ins.to_string();
                if glob(p, &text) && !push(Found { at, len: (ins.len as u16).max(1), text }) {
                    return (out, true);
                }
            }
        }
        _ => {
            let needle: Vec<Option<u8>> = match pat {
                Pattern::Bytes(b) => b.clone(),
                Pattern::Text(s) => s.bytes().map(Some).collect(),
                Pattern::Value { raw, width, .. } => {
                    let v = *raw as u16;
                    if *width == 1 { vec![Some(v as u8)] } else { vec![Some(v as u8), Some((v >> 8) as u8)] }
                }
                Pattern::Code(_) => unreachable!(),
            };
            let n = needle.len() as Loc;
            if n == 0 {
                return (out, false);
            }
            let hay = bytes(bus, banked, lo, hi);
            let mut a = 0usize;
            while a + n as usize <= hay.len() {
                if needle.iter().enumerate().all(|(i, b)| b.is_none_or(|b| hay[a + i] == b)) && !push(Found { at: lo + a as Loc, len: n as u16, text: hex(lo + a as Loc, n as u16) }) {
                    return (out, true);
                }
                a += 1;
            }
        }
    }
    (out, false)
}

/// The 16-bit sum of the little-endian words from `lo` (even) through `hi`, as an image's own
/// checksum adds them.
pub fn word_sum(bus: &Bus, banked: bool, lo: Loc, hi: Loc) -> u16 {
    (lo..=hi).step_by(2).fold(0u16, |s, a| s.wrapping_add(u16::from_le_bytes([regions::byte(bus, banked, a), regions::byte(bus, banked, a + 1)])))
}

/// The 8-bit sum of the bytes `lo..=hi`.
pub fn byte_sum(bus: &Bus, banked: bool, lo: Loc, hi: Loc) -> u8 {
    (lo..=hi).fold(0u8, |s, a| s.wrapping_add(regions::byte(bus, banked, a)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entropy_of_simple_sets() {
        assert_eq!(entropy(&[7; 64]), 0.0);
        assert!((entropy(&[0, 1, 2, 3]) - 2.0).abs() < 1e-12);
        let all: Vec<u8> = (0..=255).collect();
        assert!((entropy(&all) - 8.0).abs() < 1e-12);
    }

    #[test]
    fn byte_patterns_parse() {
        assert_eq!(parse_bytes("12 ?? 3f").unwrap(), vec![Some(0x12), None, Some(0x3F)]);
        assert_eq!(parse_bytes("12??3F").unwrap(), vec![Some(0x12), None, Some(0x3F)]);
        assert_eq!(parse_bytes("12 * 3f").unwrap(), vec![Some(0x12), None, Some(0x3F)]);
        assert!(parse_bytes("1g").is_err());
        assert_eq!(parse_bytes("??"), Err(PatternError::Empty));
        assert!(parse_bytes(&"12 ".repeat(300)).is_err());
    }

    #[test]
    fn raw_values() {
        assert_eq!(raw_of(650.0, 0.25, 2, false), Ok(2600));
        assert_eq!(raw_of(-1.0, 0.5, 1, true), Ok(-2));
        assert!(raw_of(300.0, 1.0, 1, false).is_err());
        assert_eq!(raw_of(1.0, 0.0, 1, false), Err(PatternError::BadScale));
    }

    #[test]
    fn heat_ranges_of_no_heat_are_empty() {
        let mut rom = vec![0xFF; 0x8000];
        rom[0] = 0x27;
        rom[1] = 0xFE;
        let cpu = crate::machine_with_rom(&rom).unwrap();
        let prog = Program::build(&cpu.bus, &crate::identity::code_map(&cpu.bus));
        let map = RegionMap::build(&cpu.bus, &prog, None, None, None);
        assert!(heat_ranges(&map, &[], 0, 0xFFFF).is_empty());
        let mut heat = vec![0u32; 0x10000];
        heat[0x2000] = 3;
        heat[0x2001] = 1;
        let r = heat_ranges(&map, &heat, 0, 0xFFFF);
        assert_eq!((r.len(), r[0].lo, r[0].hi, r[0].reads), (1, 0x2000, 0x2001, 4));
    }

    #[test]
    fn globs() {
        assert!(glob("ad3w *,rf6,4e", "ad3w  R30,Rf6,4e"));
        assert!(!glob("ad3w *,rf6,4e", "ad3w  R30,Rf4,4e"));
        assert!(glob("call 36ea", "call  36ea"));
        assert!(glob("36ea", "call  36ea"));
    }
}
