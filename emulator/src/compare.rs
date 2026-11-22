//! Two images compared byte for byte and region by region (`docs/plans/strategy-compare.md`
//! CMP1): the alignment of their ROMs on the CPU address map, what differs, and which regions
//! (tables, curves, scalars, code) the differences fall in.
//!
//! **Alignment.** 16-byte windows that occur exactly once in each image (and are not all one
//! byte) are anchors; the longest chain of anchors in the same order on both sides is kept, each
//! anchor is extended both ways to a maximal block of equal bytes, and the gaps between blocks are
//! compared: byte for byte when both gaps have the same length (a changed calibration), with a
//! bounded Myers diff otherwise (inserted or removed code), and as changed plus the longer side's
//! extra bytes when that diff gives up. So two catch codes of one strategy align address for
//! address, and code that moved (A9L2 against GUFB) still lines up.
//!
//! **Masks** hide differences that do not matter: by default the image header (on A9L the
//! checksum fix at 0x2004-0x200B, which differs between any two calibrations).

use std::collections::HashMap;

use crate::regions::{Region, RegionKind, RegionMap};

/// Window length for anchors, in bytes.
const WINDOW: usize = 16;
/// Most edits the Myers diff of one gap may need before it gives up.
const MAX_EDITS: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffKind {
    Same,
    Changed,
    OnlyA,
    OnlyB,
}

impl DiffKind {
    pub fn name(self) -> &'static str {
        match self {
            DiffKind::Same => "same",
            DiffKind::Changed => "changed",
            DiffKind::OnlyA => "only_a",
            DiffKind::OnlyB => "only_b",
        }
    }
}

/// A run of aligned bytes: `a_len` bytes from `a` in image A against `b_len` from `b` in B
/// (equal for same and changed runs; 0 on the other side for only-A and only-B runs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffRange {
    pub kind: DiffKind,
    pub a: u32,
    pub a_len: u32,
    pub b: u32,
    pub b_len: u32,
}

/// The aligned ROMs of two images.
#[derive(Clone, Debug)]
pub struct Alignment {
    pub ranges: Vec<DiffRange>,
}

/// Aligns `a` (mapped from address `a_base`) with `b` (from `b_base`). When both have the same
/// base and length, the address-for-address diff is kept unless the anchored one leaves at most
/// half as many bytes unexplained: in a calibration that changed a lot, a coincidental 16-byte
/// match would otherwise read as a shift (GUFB D3D against X3Z: 24 bytes "moved" among 1,313
/// changed).
pub fn align(a: &[u8], a_base: u32, b: &[u8], b_base: u32) -> Alignment {
    let anchored = align_anchored(a, a_base, b, b_base);
    if a_base == b_base && a.len() == b.len() {
        let mut out = Vec::new();
        gap(a, 0, b, 0, &mut out);
        let positional = finish(out, a_base, b_base);
        // Kept unless the anchors at least halve the bytes left unexplained: a real move of
        // code explains thousands, a coincidental match in a changed calibration a few dozen.
        if anchored.cost() * 2 > positional.cost() {
            return positional;
        }
    }
    anchored
}

fn align_anchored(a: &[u8], a_base: u32, b: &[u8], b_base: u32) -> Alignment {
    let mut out: Vec<DiffRange> = Vec::new();
    let blocks = matching_blocks(a, b);
    let (mut ai, mut bi) = (0usize, 0usize);
    for (am, bm, len) in blocks.into_iter().chain(std::iter::once((a.len(), b.len(), 0))) {
        gap(&a[ai..am], ai, &b[bi..bm], bi, &mut out);
        if len > 0 {
            out.push(DiffRange { kind: DiffKind::Same, a: am as u32, a_len: len as u32, b: bm as u32, b_len: len as u32 });
        }
        ai = am + len;
        bi = bm + len;
    }
    finish(out, a_base, b_base)
}

/// Merges neighbouring ranges of one kind and moves offsets to addresses.
fn finish(out: Vec<DiffRange>, a_base: u32, b_base: u32) -> Alignment {
    let mut merged: Vec<DiffRange> = Vec::new();
    for r in out {
        if let Some(last) = merged.last_mut() {
            if last.kind == r.kind && last.a + last.a_len == r.a && last.b + last.b_len == r.b {
                last.a_len += r.a_len;
                last.b_len += r.b_len;
                continue;
            }
        }
        merged.push(r);
    }
    for r in merged.iter_mut() {
        r.a += a_base;
        r.b += b_base;
    }
    Alignment { ranges: merged }
}

fn fnv(w: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &x in w {
        h ^= x as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// Maximal blocks of equal bytes `(a offset, b offset, length)`, in order on both sides.
fn matching_blocks(a: &[u8], b: &[u8]) -> Vec<(usize, usize, usize)> {
    if a.len() < WINDOW || b.len() < WINDOW {
        return Vec::new();
    }
    let uniq = |s: &[u8]| -> HashMap<u64, Option<usize>> {
        let mut m: HashMap<u64, Option<usize>> = HashMap::new();
        for i in 0..=s.len() - WINDOW {
            let w = &s[i..i + WINDOW];
            if w.iter().all(|&x| x == w[0]) {
                continue;
            }
            m.entry(fnv(w)).and_modify(|e| *e = None).or_insert(Some(i));
        }
        m
    };
    let (ua, ub) = (uniq(a), uniq(b));
    // Anchor pairs in A order (the map iteration order is not used for the result).
    let mut pairs: Vec<(usize, usize)> = ua
        .iter()
        .filter_map(|(h, &i)| Some((i?, (*ub.get(h)?)?)))
        .filter(|&(i, j)| a[i..i + WINDOW] == b[j..j + WINDOW])
        .collect();
    pairs.sort_unstable();
    // Longest chain increasing in B (patience sorting).
    let mut tails: Vec<usize> = Vec::new(); // indices into pairs
    let mut prev: Vec<Option<usize>> = vec![None; pairs.len()];
    for (k, &(_, j)) in pairs.iter().enumerate() {
        let pos = tails.partition_point(|&t| pairs[t].1 < j);
        prev[k] = pos.checked_sub(1).map(|p| tails[p]);
        if pos == tails.len() {
            tails.push(k);
        } else {
            tails[pos] = k;
        }
    }
    let mut chain = Vec::new();
    let mut k = tails.last().copied();
    while let Some(x) = k {
        chain.push(pairs[x]);
        k = prev[x];
    }
    chain.reverse();
    // Extend each anchor to a maximal block, skipping anchors inside the previous block.
    let mut blocks: Vec<(usize, usize, usize)> = Vec::new();
    let (mut a_end, mut b_end) = (0usize, 0usize);
    for (i, j) in chain {
        if i < a_end || j < b_end {
            continue;
        }
        let (mut s, mut t) = (i, j);
        while s > a_end && t > b_end && a[s - 1] == b[t - 1] {
            s -= 1;
            t -= 1;
        }
        let (mut e, mut f) = (i + WINDOW, j + WINDOW);
        while e < a.len() && f < b.len() && a[e] == b[f] {
            e += 1;
            f += 1;
        }
        blocks.push((s, t, e - s));
        a_end = e;
        b_end = f;
    }
    blocks
}

/// The ranges for one gap between matching blocks (offsets relative to the images' starts).
fn gap(a: &[u8], a0: usize, b: &[u8], b0: usize, out: &mut Vec<DiffRange>) {
    let r = |kind, a: usize, al: usize, b: usize, bl: usize| DiffRange { kind, a: a as u32, a_len: al as u32, b: b as u32, b_len: bl as u32 };
    if a.is_empty() && b.is_empty() {
        return;
    }
    if a.len() == b.len() {
        // Byte for byte: runs of equal and differing bytes.
        let mut i = 0;
        while i < a.len() {
            let same = a[i] == b[i];
            let mut j = i;
            while j < a.len() && (a[j] == b[j]) == same {
                j += 1;
            }
            out.push(r(if same { DiffKind::Same } else { DiffKind::Changed }, a0 + i, j - i, b0 + i, j - i));
            i = j;
        }
        return;
    }
    if a.is_empty() {
        out.push(r(DiffKind::OnlyB, a0, 0, b0, b.len()));
        return;
    }
    if b.is_empty() {
        out.push(r(DiffKind::OnlyA, a0, a.len(), b0, 0));
        return;
    }
    match myers(a, b) {
        Some(ops) => {
            // ops: (kind, len) with Same, OnlyA (delete), OnlyB (insert); a delete next to an
            // insert of the same length reads as changed.
            let (mut i, mut j) = (0, 0);
            let mut k = 0;
            while k < ops.len() {
                let (kind, n) = ops[k];
                match kind {
                    DiffKind::Same => {
                        out.push(r(DiffKind::Same, a0 + i, n, b0 + j, n));
                        i += n;
                        j += n;
                    }
                    DiffKind::OnlyA => {
                        let ins = ops.get(k + 1).filter(|o| o.0 == DiffKind::OnlyB).map(|o| o.1);
                        match ins {
                            Some(m) => {
                                let c = n.min(m);
                                out.push(r(DiffKind::Changed, a0 + i, c, b0 + j, c));
                                if n > c {
                                    out.push(r(DiffKind::OnlyA, a0 + i + c, n - c, b0 + j + c, 0));
                                }
                                if m > c {
                                    out.push(r(DiffKind::OnlyB, a0 + i + n, 0, b0 + j + c, m - c));
                                }
                                i += n;
                                j += m;
                                k += 1;
                            }
                            None => {
                                out.push(r(DiffKind::OnlyA, a0 + i, n, b0 + j, 0));
                                i += n;
                            }
                        }
                    }
                    DiffKind::OnlyB => {
                        out.push(r(DiffKind::OnlyB, a0 + i, 0, b0 + j, n));
                        j += n;
                    }
                    DiffKind::Changed => unreachable!("myers gives no changed runs"),
                }
                k += 1;
            }
        }
        None => {
            let c = a.len().min(b.len());
            out.push(r(DiffKind::Changed, a0, c, b0, c));
            if a.len() > c {
                out.push(r(DiffKind::OnlyA, a0 + c, a.len() - c, b0 + c, 0));
            } else {
                out.push(r(DiffKind::OnlyB, a0 + c, 0, b0 + c, b.len() - c));
            }
        }
    }
}

/// Myers' O(ND) diff: runs of (Same | OnlyA | OnlyB, length), or `None` past `MAX_EDITS`.
fn myers(a: &[u8], b: &[u8]) -> Option<Vec<(DiffKind, usize)>> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    let max = (n + m).min(MAX_EDITS as isize);
    let off = max + 1;
    let mut v = vec![0isize; (2 * max + 3) as usize];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    let mut found = None;
    'outer: for d in 0..=max {
        trace.push(v.clone());
        let mut k = -d;
        while k <= d {
            let mut x = if k == -d || (k != d && v[(off + k - 1) as usize] < v[(off + k + 1) as usize]) { v[(off + k + 1) as usize] } else { v[(off + k - 1) as usize] + 1 };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[(off + k) as usize] = x;
            if x >= n && y >= m {
                found = Some(d);
                break 'outer;
            }
            k += 2;
        }
    }
    let d_end = found?;
    // Backtrack to a list of single steps, then run-length encode.
    let mut steps: Vec<DiffKind> = Vec::new();
    let (mut x, mut y) = (n, m);
    for d in (0..=d_end).rev() {
        let v = &trace[d as usize];
        let k = x - y;
        let prev_k = if k == -d || (k != d && v[(off + k - 1) as usize] < v[(off + k + 1) as usize]) { k + 1 } else { k - 1 };
        let prev_x = if d == 0 { 0 } else { v[(off + prev_k) as usize] };
        let prev_y = prev_x - prev_k;
        while x > prev_x.max(0) && y > prev_y.max(0) && x > 0 && y > 0 && a[(x - 1) as usize] == b[(y - 1) as usize] {
            steps.push(DiffKind::Same);
            x -= 1;
            y -= 1;
        }
        if d == 0 {
            break;
        }
        if x == prev_x {
            steps.push(DiffKind::OnlyB);
        } else {
            steps.push(DiffKind::OnlyA);
        }
        x = prev_x;
        y = prev_y;
    }
    while x > 0 && y > 0 {
        steps.push(DiffKind::Same);
        x -= 1;
        y -= 1;
    }
    steps.reverse();
    let mut runs: Vec<(DiffKind, usize)> = Vec::new();
    for s in steps {
        match runs.last_mut() {
            Some((k, n)) if *k == s => *n += 1,
            _ => runs.push((s, 1)),
        }
    }
    Some(runs)
}

impl Alignment {
    /// Bytes not matched: changed bytes plus the bytes only one side has.
    pub fn cost(&self) -> u32 {
        self.ranges.iter().map(|r| match r.kind {
            DiffKind::Same => 0,
            DiffKind::Changed | DiffKind::OnlyA => r.a_len,
            DiffKind::OnlyB => r.b_len,
        }).sum()
    }

    /// The ranges that are not `Same`, with every byte `masked(kind, a, b)` says to hide left
    /// out (`a` and `b` are the byte's addresses; for an only-A byte `b` is where B's side of the
    /// range starts, and the other way round).
    pub fn differences(&self, masked: impl Fn(DiffKind, u32, u32) -> bool) -> Vec<DiffRange> {
        let mut out = Vec::new();
        for r in self.ranges.iter().filter(|r| r.kind != DiffKind::Same) {
            let len = if r.kind == DiffKind::OnlyB { r.b_len } else { r.a_len };
            let at = |i: u32| match r.kind {
                DiffKind::OnlyB => (r.a, r.b + i),
                DiffKind::OnlyA => (r.a + i, r.b),
                _ => (r.a + i, r.b + i),
            };
            let masked = |i: u32| {
                let (a, b) = at(i);
                masked(r.kind, a, b)
            };
            // Split the range around the masked bytes.
            let mut i = 0u32;
            while i < len {
                if masked(i) {
                    i += 1;
                    continue;
                }
                let mut j = i;
                while j < len && !masked(j) {
                    j += 1;
                }
                let n = j - i;
                out.push(match r.kind {
                    DiffKind::OnlyB => DiffRange { kind: r.kind, a: r.a, a_len: 0, b: r.b + i, b_len: n },
                    DiffKind::OnlyA => DiffRange { kind: r.kind, a: r.a + i, a_len: n, b: r.b, b_len: 0 },
                    _ => DiffRange { kind: r.kind, a: r.a + i, a_len: n, b: r.b + i, b_len: n },
                });
                i = j;
            }
        }
        out
    }

    /// The B address aligned with A address `a`, where `a` is in a same or changed run.
    pub fn b_of(&self, a: u16) -> Option<u16> {
        let a = a as u32;
        let i = self.ranges.partition_point(|r| r.a + r.a_len <= a);
        let r = self.ranges.get(i)?;
        (matches!(r.kind, DiffKind::Same | DiffKind::Changed) && a >= r.a && a < r.a + r.a_len).then(|| (r.b + (a - r.a)) as u16)
    }
}

/// The differences left after the masks a compare offers: the header (`header`: the checksum
/// fix and header words), fill (`fill`: bytes one side has only that are fill there, and changed
/// bytes that are fill on both sides), and `ranges` (inclusive; A addresses, B addresses for
/// bytes only B has). Each side is judged by its own region map.
pub fn masked_differences(al: &Alignment, ma: &RegionMap, mb: &RegionMap, header: bool, fill: bool, ranges: &[(u16, u16)]) -> Vec<DiffRange> {
    let in_ranges = |x: u32| ranges.iter().any(|&(lo, hi)| x >= lo as u32 && x <= hi as u32);
    let is = |m: &RegionMap, x: u32, k: RegionKind| m.at(x as u16).kind == k;
    al.differences(|kind, a, b| match kind {
        DiffKind::OnlyB => in_ranges(b) || (header && is(mb, b, RegionKind::Header)) || (fill && is(mb, b, RegionKind::Fill)),
        DiffKind::OnlyA => in_ranges(a) || (header && is(ma, a, RegionKind::Header)) || (fill && is(ma, a, RegionKind::Fill)),
        _ => in_ranges(a) || (header && is(ma, a, RegionKind::Header)) || (fill && is(ma, a, RegionKind::Fill) && is(mb, b, RegionKind::Fill)),
    })
}

/// One region of A with differences in it.
#[derive(Clone, Debug, PartialEq)]
pub struct RegionDiff {
    pub region: Region,
    /// Bytes of it that differ (changed or only in A), after masks.
    pub changed: u32,
    /// Where it starts in B, when its first byte is aligned.
    pub b_lo: Option<u16>,
    /// For a table or a scalar with a scale: the cells that differ, and the largest difference
    /// B − A in the ledger's units (cell × scale).
    pub cells: Option<u32>,
    pub max_delta: Option<f64>,
}

/// The regions of A that hold differences, in address order, and the regions of B that hold
/// bytes only B has.
pub fn region_diffs(diffs: &[DiffRange], map_a: &RegionMap, map_b: &RegionMap, al: &Alignment, a_byte: impl Fn(u16) -> u8, b_byte: impl Fn(u16) -> u8) -> (Vec<RegionDiff>, Vec<(Region, u32)>) {
    let mut per_region: Vec<(usize, u32)> = Vec::new(); // (A region index, bytes)
    let mut only_b: Vec<(usize, u32)> = Vec::new();
    for d in diffs {
        let (map, lo, len, list) = if d.kind == DiffKind::OnlyB { (map_b, d.b, d.b_len, &mut only_b) } else { (map_a, d.a, d.a_len, &mut per_region) };
        for x in lo..lo + len {
            let i = map.index_of(x as u16);
            match list.last_mut() {
                Some((j, n)) if *j == i => *n += 1,
                _ => list.push((i, 1)),
            }
        }
    }
    let collapse = |v: Vec<(usize, u32)>| {
        let mut m: Vec<(usize, u32)> = Vec::new();
        let mut sorted = v;
        sorted.sort_by_key(|x| x.0);
        for (i, n) in sorted {
            match m.last_mut() {
                Some((j, k)) if *j == i => *k += n,
                _ => m.push((i, n)),
            }
        }
        m
    };
    let a_regions = map_a.regions();
    let out_a = collapse(per_region)
        .into_iter()
        .map(|(i, changed)| {
            let region = a_regions[i].clone();
            let b_lo = al.b_of(region.lo);
            let (mut cells, mut max_delta) = (None, None);
            if let (Some(scale), true) = (region.scale, matches!(region.kind, RegionKind::Table | RegionKind::Scalar)) {
                let (mut n, mut best) = (0u32, 0f64);
                for x in region.lo..=region.hi {
                    let Some(bx) = al.b_of(x) else { continue };
                    let (va, vb) = (a_byte(x), b_byte(bx));
                    if va != vb {
                        n += 1;
                        let (fa, fb) = if region.signed { (va as i8 as f64, vb as i8 as f64) } else { (va as f64, vb as f64) };
                        let d = (fb - fa) * scale;
                        if d.abs() > best.abs() {
                            best = d;
                        }
                    }
                }
                if region.kind == RegionKind::Table {
                    cells = Some(n);
                }
                max_delta = Some(best);
            }
            RegionDiff { region, changed, b_lo, cells, max_delta }
        })
        .collect();
    let b_regions = map_b.regions();
    let out_b = collapse(only_b).into_iter().map(|(i, n)| (b_regions[i].clone(), n)).collect();
    (out_a, out_b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(seed: u32, n: usize) -> Vec<u8> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (x >> 16) as u8
            })
            .collect()
    }

    #[test]
    fn an_image_against_itself_is_all_same() {
        let a = bytes(1, 4096);
        let al = align(&a, 0x2000, &a, 0x2000);
        assert_eq!(al.ranges, vec![DiffRange { kind: DiffKind::Same, a: 0x2000, a_len: 4096, b: 0x2000, b_len: 4096 }]);
        assert!(al.differences(|_, _, _| false).is_empty());
    }

    #[test]
    fn a_poked_byte_is_one_changed_byte() {
        let a = bytes(2, 4096);
        let mut b = a.clone();
        b[1000] ^= 0x5A;
        let al = align(&a, 0x2000, &b, 0x2000);
        let d = al.differences(|_, _, _| false);
        assert_eq!(d, vec![DiffRange { kind: DiffKind::Changed, a: 0x2000 + 1000, a_len: 1, b: 0x2000 + 1000, b_len: 1 }]);
        // Masked, nothing is left.
        assert!(al.differences(|_, a, _| a == 0x2000 + 1000).is_empty());
        assert_eq!(al.b_of(0x2000 + 1000), Some(0x2000 + 1000));
    }

    #[test]
    fn inserted_bytes_shift_the_rest() {
        let a = bytes(3, 4096);
        let mut b = a.clone();
        b.splice(2000..2000, [1, 2, 3, 4, 5, 6, 7]);
        let al = align(&a, 0x2000, &b, 0x2000);
        let d = al.differences(|_, _, _| false);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!((d[0].kind, d[0].b_len), (DiffKind::OnlyB, 7));
        // Bytes after the insertion line up 7 further on in B.
        assert_eq!(al.b_of(0x2000 + 3000), Some(0x2000 + 3007));
    }

    #[test]
    fn a_moved_block_is_found_by_its_anchors() {
        // B: A with 300 bytes removed at 1000 and 200 new bytes at 3000.
        let a = bytes(4, 6000);
        let mut b: Vec<u8> = a[..1000].to_vec();
        b.extend_from_slice(&a[1300..3000]);
        b.extend(bytes(99, 200));
        b.extend_from_slice(&a[3000..]);
        let al = align(&a, 0, &b, 0);
        let d = al.differences(|_, _, _| false);
        let only_a: u32 = d.iter().filter(|r| r.kind == DiffKind::OnlyA).map(|r| r.a_len).sum();
        let only_b: u32 = d.iter().filter(|r| r.kind == DiffKind::OnlyB).map(|r| r.b_len).sum();
        assert_eq!((only_a, only_b), (300, 200), "{d:?}");
        assert_eq!(al.b_of(5000), Some(5000 - 300 + 200));
    }

    #[test]
    fn myers_finds_the_shortest_edit() {
        let ops = myers(b"ABCABBA", b"CBABAC").unwrap();
        let edits: usize = ops.iter().filter(|o| o.0 != DiffKind::Same).map(|o| o.1).sum();
        assert_eq!(edits, 5);
        let same: usize = ops.iter().filter(|o| o.0 == DiffKind::Same).map(|o| o.1).sum();
        assert_eq!(same, 4);
    }
}
