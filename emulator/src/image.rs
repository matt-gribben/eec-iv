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
//! - **8065, 4 short slots, with a bank map only** (plan §3.2 M4, build plan V3a): 224 KB = 4 ×
//!   56 KB (each a bank's 0x2000-0xFFFF), and 216 KB = three 56 KB slots and one 48 KB slot
//!   (0x2000-0xDFFF) that the [`BankLayout`] names; the missing bytes read 0xFF. Detection needs
//!   whole banks, so without a map both sizes are refused.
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
    /// Where each bank's bytes are in the file, in file order: what an editor writes back and
    /// an export reads ([`ImageInfo::slots`] of an 8061 image is its one mapped range).
    pub slots: Vec<Slot>,
}

/// One file slot: the file bytes `offset..offset + len` hold `bank`'s 0x2000 upwards (`bank` is
/// `None` on an 8061 image, whose one range is the plain space).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub bank: Option<u8>,
    pub offset: usize,
    pub len: usize,
}

impl Slot {
    /// The last address the slot holds.
    pub fn last(&self) -> u16 {
        (0x2000 + self.len - 1) as u16
    }

    /// Whether the slot holds `len` bytes from `addr`.
    pub fn holds(&self, addr: u16, len: usize) -> bool {
        len > 0 && addr >= 0x2000 && addr as usize + len - 1 <= self.last() as usize
    }
}

/// An explicit layout for a multi-bank image: the CPU bank of each file slot, in file order,
/// and, for a 216 KB dump, the bank whose slot is 0x2000 short (it holds 0x2000-0xDFFF).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BankLayout {
    pub map: Vec<u8>,
    pub short: Option<u8>,
}

impl BankLayout {
    pub fn new(map: Vec<u8>) -> BankLayout {
        BankLayout { map, short: None }
    }
}

/// Why an image does not load (or remap). Its `Display` is the message front ends show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// No layout has this many bytes.
    UnsupportedSize(usize),
    /// A 216 or 224 KB dump, whose banks cannot be detected: `what` the slots are.
    NeedsBankMap { size: usize, what: &'static str },
    /// A 216 KB layout without its short bank.
    NoShortBank { size: usize },
    /// The short bank named is not in the map.
    ShortBankNotMapped { short: u8, map: Vec<u8> },
    /// A short bank given for an image that is not 216 KB.
    ShortBankWrongSize { short: u8, size: usize },
    /// A single-bank image given a map other than `[8]`.
    MapDoesNotFitOneBank { size: usize, map: Vec<u8> },
    /// A map with the wrong number of entries.
    MapLength { map: Vec<u8>, banks: usize },
    /// A map naming a bank twice or above 15.
    MapBanks { map: Vec<u8> },
    /// Detection found `boot` boot-bank slots and `one` bank-1 slots, not one of each.
    CannotTellBanks { boot: usize, one: usize },
    /// Detection found `vid` slots with a VID among banks 0 and 9, not one.
    CannotTellBanks0And9 { vid: usize },
    /// A map given for an 8061 image.
    MapOn8061,
    /// A remap order that is not a permutation of the image's banks.
    RemapOrder { banks: Vec<u8>, order: Vec<u8> },
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::UnsupportedSize(n) => write!(f, "Unsupported ROM size: {n} bytes"),
            LoadError::NeedsBankMap { size, what } => write!(f, "a {size}-byte image is {what}; give its bank map (detection needs whole banks)"),
            LoadError::NoShortBank { size } => write!(f, "a {size}-byte image has one 48 KB slot (0x2000-0xDFFF); the bank layout must name its bank"),
            LoadError::ShortBankNotMapped { short, map } => write!(f, "the short bank {short} is not in the bank map {map:?}"),
            LoadError::ShortBankWrongSize { short, size } => write!(f, "a short bank ({short}) is only for a 221184-byte (216 KB) image, not {size} bytes"),
            LoadError::MapDoesNotFitOneBank { size, map } => write!(f, "a {size}-byte image holds one bank; bank map {map:?} does not fit"),
            LoadError::MapLength { map, banks } => write!(f, "bank map {map:?} has {} entries; the image has {banks} banks", map.len()),
            LoadError::MapBanks { map } => write!(f, "bank map {map:?} names a bank twice or a bank above 15"),
            LoadError::CannotTellBanks { boot, one } => {
                let slots = |n: usize| if n == 1 { "1 slot looks".to_string() } else { format!("{n} slots look") };
                write!(f, "cannot tell the banks apart: {} like the boot bank and {one} like bank 1; give a bank map", slots(*boot))
            }
            LoadError::CannotTellBanks0And9 { vid } => write!(f, "cannot tell banks 0 and 9 apart: {vid} of the other slots carry a VID at FF06; give a bank map"),
            LoadError::MapOn8061 => write!(f, "a bank map is for 8065 (EEC-V) images"),
            LoadError::RemapOrder { banks, order } => write!(f, "remap: the order must name each bank of the image once ({banks:?}), not {order:?}"),
        }
    }
}

impl std::error::Error for LoadError {}

impl From<LoadError> for String {
    fn from(e: LoadError) -> String {
        e.to_string()
    }
}

/// A 216 KB dump's short slot length: one bank's 0x2000-0xDFFF.
pub const SHORT_SLOT: usize = 0xC000;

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

/// Each slot's bank view (64 KB, 0x2000 upwards from the file, the rest 0xFF): `lens` are the
/// slot lengths in file order.
fn chunks(image: &[u8], lens: &[usize]) -> Vec<Vec<u8>> {
    let mut at = 0;
    lens.iter()
        .map(|&n| {
            let c = &image[at..at + n];
            at += n;
            let mut m = vec![0xFFu8; 0x10000];
            if n == CHUNK_64K {
                m[0x2000..].copy_from_slice(&c[0x2000..]);
            } else {
                m[0x2000..0x2000 + n].copy_from_slice(c);
            }
            m
        })
        .collect()
}

/// The slots of a flat (one-range) image as `Bus::load_rom` maps it.
fn flat_slot(n: usize, bank: Option<u8>) -> Slot {
    let (offset, len) = match n {
        0x10000 => (0x2000, CHUNK_56K),
        n if n <= CHUNK_56K => (0, n),
        _ => (0, CHUNK_56K),
    };
    Slot { bank, offset, len }
}

/// The slot lengths of a multi-bank file of `n` bytes, given its layout where one is needed.
fn slot_lens(n: usize, layout: Option<&BankLayout>) -> Result<Vec<usize>, LoadError> {
    let need_map = |what: &'static str| LoadError::NeedsBankMap { size: n, what };
    match (n, layout) {
        (0x1C000, _) => Ok(vec![CHUNK_56K; 2]),
        (0x40000, _) => Ok(vec![CHUNK_64K; 4]),
        (0x38000, None) => Err(need_map("four 56 KB bank slots")),
        (0x38000, Some(_)) => Ok(vec![CHUNK_56K; 4]),
        (0x36000, None) => Err(need_map("three 56 KB bank slots and one 48 KB slot")),
        (0x36000, Some(l)) => {
            let short = l.short.ok_or(LoadError::NoShortBank { size: n })?;
            let i = l.map.iter().position(|&b| b == short).ok_or_else(|| LoadError::ShortBankNotMapped { short, map: l.map.clone() })?;
            let mut lens = vec![CHUNK_56K; 4];
            lens[i] = SHORT_SLOT;
            Ok(lens)
        }
        _ => Err(LoadError::UnsupportedSize(n)),
    }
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
pub fn classify(image: &[u8]) -> Result<(ImageInfo, Banks), LoadError> {
    classify_with_layout(image, None)
}

/// As [`classify_with_layout`] with a plain bank map (no short slot).
pub fn classify_with_map(image: &[u8], bank_map: Option<&[u8]>) -> Result<(ImageInfo, Banks), LoadError> {
    classify_with_layout(image, bank_map.map(|m| BankLayout::new(m.to_vec())).as_ref())
}

/// As [`classify`], but `bank_map` (one CPU bank per file slot, in file order) overrides
/// detection for multi-bank images (plan §3.2 M4: "an explicit bank map overrides detection").
pub fn classify_with_layout(image: &[u8], layout: Option<&BankLayout>) -> Result<(ImageInfo, Banks), LoadError> {
    let n = image.len();
    let bank_map = layout.map(|l| l.map.as_slice());
    if let Some(s) = layout.and_then(|l| l.short) {
        if n != 0x36000 {
            return Err(LoadError::ShortBankWrongSize { short: s, size: n });
        }
    }
    let lens = match n {
        _ if is_8061_size(n) => Vec::new(),
        _ => slot_lens(n, layout)?,
    };
    let (slot, chunk_list) = match n {
        _ if !lens.is_empty() => (*lens.iter().max().expect("slots"), chunks(image, &lens)),
        _ => {
            let m = flat_view(image);
            if bank_map.is_none() && is_single_bank_8065(&m) {
                let info = ImageInfo {
                    kind: CpuKind::I8065,
                    size: n,
                    bank_map: vec![BOOT_BANK],
                    slot_size: n,
                    detected_by: "40 vectors to 0x205F and the reset code loads SP at R20".into(),
                    checksum: None,
                    slots: vec![flat_slot(n, Some(BOOT_BANK))],
                };
                let mut info = info;
                let banks = vec![(BOOT_BANK, m)];
                info.checksum = code_checksum(&banks).map(|(s, _)| s);
                return Ok((info, banks));
            }
            if let Some(map) = bank_map {
                if map != [BOOT_BANK] {
                    return Err(LoadError::MapDoesNotFitOneBank { size: n, map: map.to_vec() });
                }
                let banks = vec![(BOOT_BANK, m)];
                let checksum = code_checksum(&banks).map(|(s, _)| s);
                let info = ImageInfo { kind: CpuKind::I8065, size: n, bank_map: vec![BOOT_BANK], slot_size: n, detected_by: "bank map given".into(), checksum, slots: vec![flat_slot(n, Some(BOOT_BANK))] };
                return Ok((info, banks));
            }
            let info = ImageInfo { kind: CpuKind::I8061, size: n, bank_map: vec![], slot_size: 0, detected_by: "size and 8-vector layout".into(), checksum: None, slots: vec![flat_slot(n, None)] };
            return Ok((info, vec![]));
        }
    };

    let (map, detected_by) = match bank_map {
        Some(m) => {
            if m.len() != chunk_list.len() {
                return Err(LoadError::MapLength { map: m.to_vec(), banks: chunk_list.len() });
            }
            let mut seen = [false; 16];
            for &b in m {
                if b > 15 || std::mem::replace(&mut seen[b as usize], true) {
                    return Err(LoadError::MapBanks { map: m.to_vec() });
                }
            }
            (m.to_vec(), "bank map given".to_string())
        }
        None => detect(&chunk_list)?,
    };
    let mut at = 0;
    let slots = map
        .iter()
        .zip(&lens)
        .map(|(&b, &len)| {
            let s = if len == CHUNK_64K { Slot { bank: Some(b), offset: at + 0x2000, len: CHUNK_56K } } else { Slot { bank: Some(b), offset: at, len } };
            at += len;
            s
        })
        .collect();
    let banks: Banks = map.iter().copied().zip(chunk_list).collect();
    let checksum = code_checksum(&banks).map(|(s, _)| s);
    let info = ImageInfo { kind: CpuKind::I8065, size: n, bank_map: map, slot_size: slot, detected_by, checksum, slots };
    Ok((info, banks))
}

/// The file bytes of `info`'s image with each bank's mapped range read through `byte` (bank,
/// address), in file order; bytes outside the mapped ranges (a 64 KB slot's first 8 KB, a
/// trailer) keep `original`'s values.
pub fn export(info: &ImageInfo, original: &[u8], byte: impl Fn(Option<u8>, u16) -> u8) -> Vec<u8> {
    let mut out = original.to_vec();
    for s in &info.slots {
        for i in 0..s.len {
            out[s.offset + i] = byte(s.bank, 0x2000 + i as u16);
        }
    }
    out
}

/// The same banks in a new file order (`order`, a permutation of `info.bank_map`): each slot's
/// file bytes moved whole, a 64 KB slot with its first 8 KB, a short slot at its own length.
pub fn remap(info: &ImageInfo, image: &[u8], order: &[u8]) -> Result<(Vec<u8>, BankLayout), LoadError> {
    let mut sorted_old = info.bank_map.clone();
    let mut sorted_new = order.to_vec();
    sorted_old.sort_unstable();
    sorted_new.sort_unstable();
    if info.bank_map.len() < 2 || sorted_old != sorted_new {
        return Err(LoadError::RemapOrder { banks: info.bank_map.clone(), order: order.to_vec() });
    }
    let whole = |s: &Slot| if s.len == CHUNK_56K && info.slot_size == CHUNK_64K { (s.offset - 0x2000, CHUNK_64K) } else { (s.offset, s.len) };
    let mut out = Vec::with_capacity(image.len());
    for b in order {
        let s = info.slots.iter().find(|s| s.bank == Some(*b)).expect("each bank has a slot");
        let (from, n) = whole(s);
        out.extend_from_slice(&image[from..from + n]);
    }
    let short = info.slots.iter().find(|s| s.len == SHORT_SLOT).and_then(|s| s.bank);
    Ok((out, BankLayout { map: order.to_vec(), short }))
}

/// Rules 1-3. Returns the bank of each slot.
fn detect(chunks: &[Vec<u8>]) -> Result<(Vec<u8>, String), LoadError> {
    let boot: Vec<usize> = (0..chunks.len()).filter(|&i| is_boot_stub(&chunks[i])).collect();
    let one: Vec<usize> = (0..chunks.len()).filter(|&i| is_bank1_header(&chunks[i])).collect();
    if boot.len() != 1 || one.len() != 1 {
        return Err(LoadError::CannotTellBanks { boot: boot.len(), one: one.len() });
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
        return Err(LoadError::CannotTellBanks0And9 { vid: vid.len() });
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
        assert_eq!(e, LoadError::UnsupportedSize(90_112));
        assert_eq!(e.to_string(), "Unsupported ROM size: 90112 bytes");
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
