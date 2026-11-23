//! Data information, find and checksums for an image (analysis-workbench HX2, §5.1, §5.2): what
//! ImHex's data information, find and hashes views give a file, for an EEC-IV image.
//!
//! - [`windows`]: entropy, byte classes (the region map's kinds) and read heat per window of the
//!   address space, so the calibration area of an image with no notes stands out.
//! - [`histogram`] of a range.
//! - [`heat_ranges`]: the ROM bytes the strategy read as data, in runs, each with the region that
//!   owns it; the runs no ledger entry covers are what to define next.
//! - [`find`]: byte patterns with wildcards, numbers by width, sign and scale, text, and
//!   instruction patterns over the code the identity walk reached.
//! - [`word_sum`]: the Ford 16-bit word sum the image's own checksum uses.
use crate::bus::Bus;
use crate::cpu::Cpu;
use crate::identity::CodeMap;
use crate::regions::{RegionKind, RegionMap};

/// Every region kind, in the order class counts are given.
pub const CLASSES: [RegionKind; 16] = [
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

fn class_index(k: RegionKind) -> usize {
    CLASSES.iter().position(|c| *c == k).unwrap_or(CLASSES.len() - 1)
}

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

/// The bytes `lo..=hi` as the bus has them now (edits included).
pub fn bytes(bus: &Bus, lo: u16, hi: u16) -> Vec<u8> {
    (lo as u32..=hi as u32).map(|a| bus.peek8(a as u16)).collect()
}

/// Byte counts of `lo..=hi`.
pub fn histogram(bus: &Bus, lo: u16, hi: u16) -> [u32; 256] {
    histogram_of(&bytes(bus, lo, hi))
}

/// One window of the address space.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub lo: u16,
    pub hi: u16,
    /// Bits per byte.
    pub entropy: f64,
    /// Bytes of each kind in [`CLASSES`] order.
    pub classes: [u32; CLASSES.len()],
    /// Data reads of the window's bytes (0 with no heat).
    pub reads: u64,
    /// Bytes read at least once.
    pub read_bytes: u32,
}

/// `lo..=hi` in windows of `size` bytes.
pub fn windows(bus: &Bus, map: &RegionMap, heat: &[u32], lo: u16, hi: u16, size: u32) -> Vec<Window> {
    let size = size.max(1);
    let mut out = Vec::new();
    let mut a = lo as u32;
    while a <= hi as u32 {
        let b = (a + size - 1).min(hi as u32);
        let data = bytes(bus, a as u16, b as u16);
        let mut classes = [0u32; CLASSES.len()];
        for r in map.overlapping(a as u16, b as u16) {
            let n = (r.hi as u32).min(b) - (r.lo as u32).max(a) + 1;
            classes[class_index(r.kind)] += n;
        }
        let (mut reads, mut read_bytes) = (0u64, 0u32);
        for x in a..=b {
            let h = heat.get(x as usize).copied().unwrap_or(0);
            reads += h as u64;
            read_bytes += u32::from(h > 0);
        }
        out.push(Window { lo: a as u16, hi: b as u16, entropy: entropy(&data), classes, reads, read_bytes });
        a = b + 1;
    }
    out
}

/// A run of bytes the strategy read as data.
#[derive(Clone, Debug, PartialEq)]
pub struct HeatRange {
    pub lo: u16,
    pub hi: u16,
    pub reads: u64,
    pub kind: RegionKind,
    /// The ledger entry that covers it.
    pub entry: Option<String>,
}

/// The read bytes from `from` up, in runs of adjacent read bytes with one owning region.
pub fn heat_ranges(map: &RegionMap, heat: &[u32], from: u16) -> Vec<HeatRange> {
    let mut out: Vec<HeatRange> = Vec::new();
    for a in from as usize..heat.len().min(0x10000) {
        let h = heat[a];
        if h == 0 {
            continue;
        }
        let r = map.at(a as u16);
        let entry = r.entry.clone().filter(|_| r.from_ledger);
        match out.last_mut() {
            Some(last) if last.hi as usize + 1 == a && last.kind == r.kind && last.entry == entry => {
                last.hi = a as u16;
                last.reads += h as u64;
            }
            _ => out.push(HeatRange { lo: a as u16, hi: a as u16, reads: h as u64, kind: r.kind, entry }),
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

/// Parses `12 ?? 3f`, `12??3F` or `12 * 3f` (wildcards `??`, `?` or `*`).
pub fn parse_bytes(s: &str) -> Result<Vec<Option<u8>>, String> {
    let mut out = Vec::new();
    let t: Vec<char> = s.chars().filter(|c| !c.is_whitespace() && *c != ',').collect();
    let mut i = 0;
    while i < t.len() {
        if t[i] == '*' {
            out.push(None);
            i += 1;
        } else if t[i] == '?' {
            out.push(None);
            i += if t.get(i + 1) == Some(&'?') { 2 } else { 1 };
        } else {
            let pair: String = t[i..(i + 2).min(t.len())].iter().collect();
            let b = u8::from_str_radix(&pair, 16).map_err(|_| format!("not a byte: {pair:?} (hex digit pairs, ?? for any byte)"))?;
            out.push(Some(b));
            i += 2;
        }
    }
    if out.is_empty() || out.iter().all(Option::is_none) {
        return Err("give at least one byte to find".into());
    }
    Ok(out)
}

/// The raw value of `value` at `scale` (engineering = raw × scale), checked against the width.
pub fn raw_of(value: f64, scale: f64, width: u8, signed: bool) -> Result<i64, String> {
    if scale == 0.0 || !scale.is_finite() {
        return Err("scale must be a non-zero number".into());
    }
    let raw = (value / scale).round() as i64;
    let (lo, hi) = match (width, signed) {
        (1, false) => (0, 255),
        (1, true) => (-128, 127),
        (2, false) => (0, 65535),
        _ => (-32768, 32767),
    };
    if raw < lo || raw > hi {
        return Err(format!("{value} at {scale} per count is raw {raw}, outside {lo}..{hi} for a {} {}", if signed { "signed" } else { "unsigned" }, if width == 1 { "byte" } else { "word" }));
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
    pub addr: u16,
    pub len: u16,
    /// The instruction for a code match, else the matched bytes in hex.
    pub text: String,
}

/// Every match of `pat` in `lo..=hi`, up to `limit` (and whether there were more). Code is
/// searched over the instruction starts the identity walk reached.
pub fn find(cpu: &Cpu, code: &CodeMap, pat: &Pattern, lo: u16, hi: u16, limit: usize) -> (Vec<Found>, bool) {
    let bus = &cpu.bus;
    let mut out = Vec::new();
    let hex = |a: u16, n: u16| (0..n).map(|i| format!("{:02X}", bus.peek8(a.wrapping_add(i)))).collect::<Vec<_>>().join(" ");
    let mut push = |f: Found| -> bool {
        if out.len() == limit {
            return false;
        }
        out.push(f);
        true
    };
    match pat {
        Pattern::Code(p) => {
            for a in code.starts().filter(|a| *a >= lo && *a <= hi) {
                let ins = cpu.decode_at(a);
                let text = ins.to_string();
                if glob(p, &text) && !push(Found { addr: a, len: (ins.len as u16).max(1), text }) {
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
            let n = needle.len() as u32;
            if n == 0 {
                return (out, false);
            }
            let mut a = lo as u32;
            while a + n - 1 <= hi as u32 {
                if needle.iter().enumerate().all(|(i, b)| b.is_none_or(|b| bus.peek8((a + i as u32) as u16) == b)) && !push(Found { addr: a as u16, len: n as u16, text: hex(a as u16, n as u16) }) {
                    return (out, true);
                }
                a += 1;
            }
        }
    }
    (out, false)
}

/// The 16-bit sum of the little-endian words from `lo` (even) through `hi`, as the image's own
/// checksum adds them.
pub fn word_sum(bus: &Bus, lo: u16, hi: u16) -> u16 {
    (lo as u32..=hi as u32).step_by(2).fold(0u16, |s, a| s.wrapping_add(bus.peek16(a as u16)))
}

/// The 8-bit sum of the bytes `lo..=hi`.
pub fn byte_sum(bus: &Bus, lo: u16, hi: u16) -> u8 {
    (lo as u32..=hi as u32).fold(0u8, |s, a| s.wrapping_add(bus.peek8(a as u16)))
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
        assert!(parse_bytes("??").is_err());
    }

    #[test]
    fn raw_values() {
        assert_eq!(raw_of(650.0, 0.25, 2, false), Ok(2600));
        assert_eq!(raw_of(-1.0, 0.5, 1, true), Ok(-2));
        assert!(raw_of(300.0, 1.0, 1, false).is_err());
    }

    #[test]
    fn globs() {
        assert!(glob("ad3w *,rf6,4e", "ad3w  R30,Rf6,4e"));
        assert!(!glob("ad3w *,rf6,4e", "ad3w  R30,Rf4,4e"));
        assert!(glob("call 36ea", "call  36ea"));
        assert!(glob("36ea", "call  36ea"));
    }
}
