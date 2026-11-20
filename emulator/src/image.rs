//! ROM image classification: which CPU an image is for (8061 / EEC-IV or 8065 / EEC-V) and, for
//! multi-bank 8065 images, which CPU memory bank each file slot holds.
//!
//! Rules (`docs/plans/eec-v.md` §1.2 and §3.2, conflict K1):
//! - **8061:** a 32 KB, 56 KB or 64 KB image that is not an 8065 single-bank image.
//! - **8065, single bank** (P3M): a 56 KB or 64 KB image whose 40 vector words at 0x2010-0x205F
//!   all point into the ROM above the table, and whose reset code loads the 8065 stack pointer
//!   (`ldw R20,#imm`) with no `ldw R10,#imm` before it. FACT (corpus sweep, `research/08-emulator-
//!   notes/implementation-findings.md` F8): of the 113 public EEC-IV images only P3M matches.
//! - **8065, 2 banks:** 112 KB = 2 × 56 KB, each mapped at 0x2000-0xFFFF, CPU banks 1 and 8 in
//!   either file order.
//! - **8065, 4 banks:** 256 KB = 4 × 64 KB, CPU banks 0, 1, 8 and 9.
//!
//! Banks are told apart by content, never by file slot:
//! 1. bank 8 (the boot bank) has `FF FA` at 0x2000 followed by a jump that is not to itself;
//! 2. bank 1 starts with the header `27 FE 0C 20`;
//! 3. in 256 KB files banks 0 and 9 both start `FF FA 27 FE`; bank 9 is the one that carries
//!    the ASCII VID (`<name>.HEX`) at FF06;
//! 4. the code-derived checksum ([`code_checksum`]) confirms the result. FACT (survey): all 39
//!    public EEC-V images sum to zero under the detected map, and for 112 KB files no other order
//!    does. For 256 KB files the checksum alone allows several orders, so rules 1-3 decide.
//!
//! The classification is recorded in [`ImageInfo`] and kept on the machine
//! (`Bus::image`), so tools can report how an image was mapped.

use crate::cpu::CpuKind;
use crate::decode::{decode, Kind};

/// Size of one 56 KB bank chunk (mapped at 0x2000-0xFFFF).
pub const CHUNK_56K: usize = 0xE000;
/// Size of one 64 KB bank chunk.
pub const CHUNK_64K: usize = 0x10000;
/// The 8065's reset (boot) bank. FACT: HWREF §6-5.13.6, PSW 0x6000 at reset.
pub const BOOT_BANK: u8 = 8;

/// How an image maps onto the machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageInfo {
    pub kind: CpuKind,
    /// File size in bytes.
    pub size: usize,
    /// CPU bank held by each file slot, in file order (`bank_map[slot] = bank`). A single-bank
    /// 8065 image is `[8]`; an 8061 image is empty.
    pub bank_map: Vec<u8>,
    /// Bytes per file slot (0xE000 or 0x10000; 0 for 8061 images).
    pub slot_size: usize,
    /// Which rule decided the layout, for logs.
    pub detected_by: String,
    /// Code-derived checksum over the mapped banks (`Some(0)` = passes); `None` when the image
    /// has no recognised checksum loop.
    pub checksum: Option<u16>,
}

impl ImageInfo {
    /// One line for logs: `8065, 2 banks (file slots 1,8), boot stub + bank-1 header; checksum 0`.
    pub fn summary(&self) -> String {
        let ck = match self.checksum {
            Some(0) => "code checksum sums to 0".to_string(),
            Some(s) => format!("code checksum sums to {s:04x} (not 0)"),
            None => "no checksum loop found".to_string(),
        };
        match self.kind {
            CpuKind::I8061 => format!("8061 (EEC-IV), {} bytes", self.size),
            CpuKind::I8065 => {
                let slots: Vec<String> = self.bank_map.iter().map(|b| format!("{b:x}")).collect();
                let n = self.bank_map.len();
                format!("8065 (EEC-V), {} bytes, {} bank{} (file slots hold banks {}); {}; {}", self.size, n, if n == 1 { "" } else { "s" }, slots.join(","), self.detected_by, ck)
            }
        }
    }
}

/// The 64 KB contents of each CPU bank in an 8065 image (0x0000-0x1FFF of each is 0xFF and never
/// read: that space is on-chip RAM and external RAM).
pub type Banks = Vec<(u8, Vec<u8>)>;

fn chunks(image: &[u8], slot: usize) -> Vec<Vec<u8>> {
    image
        .chunks(slot)
        .map(|c| {
            let mut m = vec![0xFFu8; 0x10000];
            if slot == CHUNK_56K {
                m[0x2000..].copy_from_slice(c);
            } else {
                m[0x2000..].copy_from_slice(&c[0x2000..]);
            }
            m
        })
        .collect()
}

/// Rule 1: `FF FA` (nop; di) at 0x2000, then a jump that does not jump to itself.
fn is_boot_stub(m: &[u8]) -> bool {
    if m[0x2000] != 0xFF || m[0x2001] != 0xFA {
        return false;
    }
    let ins = decode(0x2002, |a| m[a as usize]);
    matches!(ins.kind, Kind::Jump { target } | Kind::Sjmp { target } if target != 0x2002)
}

/// Rule 2: the bank-1 header `27 FE 0C 20`.
fn is_bank1_header(m: &[u8]) -> bool {
    m[0x2000..0x2004] == [0x27, 0xFE, 0x0C, 0x20]
}

/// Rule 3: an ASCII VID `<name>.HEX` near FF06 (at least four name characters before `.HEX`).
fn has_vid(m: &[u8]) -> bool {
    let w = &m[0xFF06..0xFF30];
    (4..w.len() - 4).any(|i| &w[i..i + 4] == b".HEX" && w[i - 4..i].iter().all(|b| b.is_ascii_alphanumeric()))
}

/// The 8065 single-bank rule (see the module docs). `m` is the 64 KB address-space view.
fn is_single_bank_8065(m: &[u8]) -> bool {
    let vectors_in_rom = (0..40).all(|i| {
        let v = u16::from_le_bytes([m[0x2010 + 2 * i], m[0x2011 + 2 * i]]);
        (0x2060..0xFFFF).contains(&v)
    });
    if !vectors_in_rom {
        return false;
    }
    // `ldw Rnn,#imm` is A1 lo hi nn. Take the first stack-pointer load in the reset area.
    (0x2000..0x2400).find_map(|a| (m[a] == 0xA1 && matches!(m[a + 3], 0x10 | 0x20)).then_some(m[a + 3])) == Some(0x20)
}

/// The 64 KB address-space view of a 32/56/64 KB image as `Bus::load_rom` maps it.
fn flat_view(image: &[u8]) -> Vec<u8> {
    let mut m = vec![0xFFu8; 0x10000];
    let data: &[u8] = match image.len() {
        0x10000 => &image[0x2000..],
        n if n <= CHUNK_56K => image,
        _ => &image[..CHUNK_56K],
    };
    m[0x2000..0x2000 + data.len()].copy_from_slice(data);
    m
}

/// Whether a file of this size is loadable as an 8061 image (`Bus::load_rom`'s historic rule).
fn is_8061_size(n: usize) -> bool {
    n == 0x10000 || n <= CHUNK_56K || n < CHUNK_56K + 0x100
}

/// Classify an image and return its banks (empty for 8061 images).
pub fn classify(image: &[u8]) -> Result<(ImageInfo, Banks), String> {
    classify_with_map(image, None)
}

/// As [`classify`], but `bank_map` (one CPU bank per file slot, in file order) overrides
/// detection for multi-bank images (plan §3.2 M4: "an explicit bank map overrides detection").
pub fn classify_with_map(image: &[u8], bank_map: Option<&[u8]>) -> Result<(ImageInfo, Banks), String> {
    let n = image.len();
    let (slot, chunk_list) = match n {
        0x1C000 => (CHUNK_56K, chunks(image, CHUNK_56K)),
        0x40000 => (CHUNK_64K, chunks(image, CHUNK_64K)),
        _ if is_8061_size(n) => {
            let m = flat_view(image);
            if bank_map.is_none() && is_single_bank_8065(&m) {
                let info = ImageInfo {
                    kind: CpuKind::I8065,
                    size: n,
                    bank_map: vec![BOOT_BANK],
                    slot_size: n,
                    detected_by: "40 vectors to 0x205F and the reset code loads SP at R20".into(),
                    checksum: None,
                };
                let mut info = info;
                let banks = vec![(BOOT_BANK, m)];
                info.checksum = code_checksum(&banks).map(|(s, _)| s);
                return Ok((info, banks));
            }
            if let Some(map) = bank_map {
                if map != [BOOT_BANK] {
                    return Err(format!("a {n}-byte image holds one bank; bank map {map:?} does not fit"));
                }
                let banks = vec![(BOOT_BANK, m)];
                let checksum = code_checksum(&banks).map(|(s, _)| s);
                let info = ImageInfo { kind: CpuKind::I8065, size: n, bank_map: vec![BOOT_BANK], slot_size: n, detected_by: "bank map given".into(), checksum };
                return Ok((info, banks));
            }
            let info = ImageInfo { kind: CpuKind::I8061, size: n, bank_map: vec![], slot_size: 0, detected_by: "size and 8-vector layout".into(), checksum: None };
            return Ok((info, vec![]));
        }
        _ => return Err(format!("Unsupported ROM size: {n} bytes")),
    };

    let (map, detected_by) = match bank_map {
        Some(m) => {
            if m.len() != chunk_list.len() {
                return Err(format!("bank map {m:?} has {} entries; the image has {} banks", m.len(), chunk_list.len()));
            }
            let mut seen = [false; 16];
            for &b in m {
                if b > 15 || std::mem::replace(&mut seen[b as usize], true) {
                    return Err(format!("bank map {m:?} names a bank twice or a bank above 15"));
                }
            }
            (m.to_vec(), "bank map given".to_string())
        }
        None => detect(&chunk_list)?,
    };
    let banks: Banks = map.iter().copied().zip(chunk_list).collect();
    let checksum = code_checksum(&banks).map(|(s, _)| s);
    let info = ImageInfo { kind: CpuKind::I8065, size: n, bank_map: map, slot_size: slot, detected_by, checksum };
    Ok((info, banks))
}

/// Rules 1-3. Returns the bank of each slot.
fn detect(chunks: &[Vec<u8>]) -> Result<(Vec<u8>, String), String> {
    let boot: Vec<usize> = (0..chunks.len()).filter(|&i| is_boot_stub(&chunks[i])).collect();
    let one: Vec<usize> = (0..chunks.len()).filter(|&i| is_bank1_header(&chunks[i])).collect();
    if boot.len() != 1 || one.len() != 1 {
        let slots = |n: usize| if n == 1 { "1 slot looks".to_string() } else { format!("{n} slots look") };
        return Err(format!("cannot tell the banks apart: {} like the boot bank and {} like bank 1; give a bank map", slots(boot.len()), one.len()));
    }
    let mut map = vec![0u8; chunks.len()];
    map[boot[0]] = 8;
    map[one[0]] = 1;
    if chunks.len() == 2 {
        return Ok((map, "boot stub and bank-1 header".into()));
    }
    let rest: Vec<usize> = (0..chunks.len()).filter(|i| *i != boot[0] && *i != one[0]).collect();
    let vid: Vec<usize> = rest.iter().copied().filter(|&i| has_vid(&chunks[i])).collect();
    if vid.len() != 1 {
        return Err(format!("cannot tell banks 0 and 9 apart: {} of the other slots carry a VID at FF06; give a bank map", vid.len()));
    }
    for &i in &rest {
        map[i] = if i == vid[0] { 9 } else { 0 };
    }
    Ok((map, "boot stub, bank-1 header and VID in bank 9".into()))
}

/// One summed range of the code-derived checksum: (ROMBANK bank or `None` for the data bank,
/// last word address).
pub type SumRange = (Option<u8>, u16);

/// The strategy's own ROM checksum, found in its code and evaluated over `banks`.
///
/// The loop shape (FACT, all 39 public EEC-V images and P3M; `evidence/eec-v/scripts/cksum2.py`):
/// `ldw Rx,2000; ldb Rn,ff; [rombank b;] ad2w Rs,[Rx++]; cmpw Rx,end; jnc/jleu`, repeated for
/// each range. A range without ROMBANK reads the data bank, which is bank 1 when the checksum
/// runs in a banked image (FACT for BBS4: `8:20bb ldb R11,11`; INFERENCE for the others, which all
/// sum to zero under it) and the boot bank in a single-bank image.
///
/// Returns the 16-bit sum of all ranges (0 = the image passes) and the ranges used.
pub fn code_checksum(banks: &Banks) -> Option<(u16, Vec<SumRange>)> {
    let get = |b: u8| banks.iter().find(|(n, _)| *n == b).map(|(_, m)| m.as_slice());
    let default_bank = if banks.len() > 1 { 1 } else { banks[0].0 };
    for (_, m) in banks {
        let loops = find_sum_loops(m);
        if loops.len() < 2 && !(banks.len() == 1 && !loops.is_empty()) {
            continue;
        }
        let mut sum = 0u16;
        for &(b, end) in &loops {
            let mem = get(b.unwrap_or(default_bank))?;
            let mut a = 0x2000usize;
            while a <= end as usize {
                sum = sum.wrapping_add(u16::from_le_bytes([mem[a], mem[a + 1]]));
                a += 2;
            }
        }
        return Some((sum, loops));
    }
    None
}

/// The checksum loops in one bank: the first cluster (within 0x80 bytes) of matches.
fn find_sum_loops(m: &[u8]) -> Vec<SumRange> {
    let mut found: Vec<(usize, SumRange)> = Vec::new();
    let mut i = 0x2000;
    while i + 16 < m.len() {
        if let Some(r) = match_loop(m, i) {
            if let Some(&(first, _)) = found.first() {
                if i - first >= 0x80 {
                    break;
                }
            }
            found.push((i, r));
        }
        i += 1;
    }
    found.into_iter().map(|(_, r)| r).collect()
}

/// `a1 00 20 Rx  b1 ff ..  [10 0b]  66 Rx+1 Rs  89 lo hi Rx  d1|d3`
fn match_loop(m: &[u8], i: usize) -> Option<SumRange> {
    if m[i..i + 3] != [0xA1, 0x00, 0x20] || m[i + 4] != 0xB1 || m[i + 5] != 0xFF {
        return None;
    }
    let rx = m[i + 3];
    let mut j = i + 7;
    let mut bank = None;
    if m[j] == 0x10 && m[j + 1] <= 0x0F {
        bank = Some(m[j + 1]);
        j += 2;
    }
    if m[j] != 0x66 || m[j + 1] != rx.wrapping_add(1) {
        return None;
    }
    j += 3;
    if m[j] != 0x89 || !matches!(m[j + 4], 0xD1 | 0xD3) {
        return None;
    }
    let end = u16::from_le_bytes([m[j + 1], m[j + 2]]);
    Some((bank, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_sizes_are_named_plainly() {
        let e = classify(&vec![0xFF; 90_112]).unwrap_err();
        assert_eq!(e, "Unsupported ROM size: 90112 bytes");
    }

    #[test]
    fn a_plain_8061_image_is_8061() {
        let mut img = vec![0xFF; CHUNK_56K];
        img[0..4].copy_from_slice(&[0xFF, 0xFA, 0x27, 0xFE]);
        let (info, banks) = classify(&img).unwrap();
        assert_eq!(info.kind, CpuKind::I8061);
        assert!(banks.is_empty());
    }
}
