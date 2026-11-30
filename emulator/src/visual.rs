//! "View selection as" (analysis-workbench HX3, §5.1): bytes seen as a table, a curve or words
//! before they are defined, with a guess at a table's column count.
//!
//! The column count comes, in order of strength, from:
//! 1. **the run:** the lookup record of a table the strategy read (the count it passed);
//! 2. **the code:** the constant the code loads into the lookup routine's column register at a
//!    table lookup call whose table address is this one (`details::call_arguments`), or, for a
//!    table read by direct indexing (`row × k + column`), the constant row stride `k`
//!    ([`indexed_columns`]);
//! 3. **the bytes:** the width whose rows line up best, by the mean difference between each cell
//!    and the cells below and beside it, over the widths that divide the selection into at
//!    least two rows. A table whose cells are all equal fits every width, and says so.
use crate::details::{self, LookupKind, Scope, Source};
use crate::decode::{AOp, AluOp, Kind, Size};
use crate::program::{addr_of, bank_of, Loc, LookupRole, Program, XrefKind};

/// Where a column count came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    Run,
    Code,
    Bytes,
    /// Every width fits the bytes equally (all cells equal): no guess.
    Flat,
}

impl From {
    pub fn name(self) -> &'static str {
        match self {
            From::Run => "run",
            From::Code => "code",
            From::Bytes => "bytes",
            From::Flat => "flat",
        }
    }
}

/// The width the bytes alone suggest, with every candidate's score (lower lines up better).
#[derive(Clone, Debug, PartialEq)]
pub struct ByteGuess {
    pub cols: Option<u16>,
    pub scores: Vec<(u16, f64)>,
}

/// Candidate widths 2-32 that give at least two rows; those that divide `len` when any does.
fn widths(len: usize) -> Vec<u16> {
    let all: Vec<u16> = (2..=32u16).filter(|&c| len / c as usize >= 2).collect();
    let exact: Vec<u16> = all.iter().copied().filter(|&c| len.is_multiple_of(c as usize)).collect();
    if exact.is_empty() { all } else { exact }
}

/// The byte guess for a table of `bytes`.
pub fn guess_from_bytes(bytes: &[u8], signed: bool) -> ByteGuess {
    let v: Vec<f64> = bytes.iter().map(|&b| if signed { b as i8 as f64 } else { b as f64 }).collect();
    let mut scores = Vec::new();
    for c in widths(v.len()) {
        let c = c as usize;
        let n = v.len() / c * c;
        let vert: Vec<f64> = (0..n - c).map(|i| (v[i] - v[i + c]).abs()).collect();
        let horiz: Vec<f64> = (0..n - 1).filter(|i| (i + 1) % c != 0).map(|i| (v[i] - v[i + 1]).abs()).collect();
        let mean = |x: &[f64]| if x.is_empty() { 0.0 } else { x.iter().sum::<f64>() / x.len() as f64 };
        scores.push((c as u16, mean(&vert) + mean(&horiz)));
    }
    let best = scores.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    let flat = scores.iter().all(|s| s.1 == 0.0);
    ByteGuess { cols: if flat { None } else { best.map(|b| b.0) }, scores }
}

/// A column count the code gives: a table lookup call that loads constants for both the table
/// address and the column count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeColumns {
    /// The table's location (in the data bank on an 8065).
    pub table: Loc,
    pub cols: u16,
    /// The call site (in its code bank on an 8065).
    pub site: Loc,
}

/// Every table lookup call whose table address and column count the code gives as constants,
/// by table, one per (table, count). On an 8065 each call is decoded in its own bank and the
/// table address is a location in the data bank, as the base registers address it.
pub fn code_columns(s: &Scope, prog: &Program) -> Vec<CodeColumns> {
    let mut out = Vec::new();
    for c in prog.calls.iter().filter(|c| c.reached && c.lookup == Some(LookupRole::Table)) {
        let scope = Scope { bank: prog.banked.then(|| bank_of(c.site)), prog: Some(prog), ..*s };
        let args = details::call_arguments(&scope, LookupKind::Table, false, addr_of(c.site));
        let get = |what: &str| args.iter().find(|a| a.what == what);
        // A base register's value from the program database (its reset-path value), not the
        // machine's now: a fresh load has not set them yet.
        let formed = |src: &Source| match src {
            Source::Address { base, offset, addr, .. } => Some(prog.base(*base).map_or(*addr, |b| b.value.wrapping_add(*offset))),
            Source::Constant(a) => Some(*a),
            _ => None,
        };
        let addr = get("table address").and_then(|a| formed(&a.source).or_else(|| a.via.as_ref().and_then(formed)));
        let cols = get("columns").and_then(|a| match (&a.source, &a.via) {
            (Source::Constant(n), _) | (_, Some(Source::Constant(n))) => Some(*n),
            _ => None,
        });
        if let (Some(a), Some(n)) = (addr, cols) {
            if (1..=255).contains(&n) {
                out.push(CodeColumns { table: prog.data_at(a), cols: n, site: c.site });
            }
        }
    }
    out.sort_unstable_by_key(|c| (c.table, c.cols, c.site));
    out.dedup_by_key(|c| (c.table, c.cols));
    out
}

/// Instructions a direct-index search looks at before the address is formed, and after it.
const INDEX_BEFORE: usize = 16;
const INDEX_AFTER: usize = 4;

/// The column counts of a table the code reads by direct indexing (`table + row × k + column`,
/// never through the lookup routine): an instruction forms the table's address (a base register
/// plus a constant, an `addr` reference of the program database), a word add puts an index
/// register onto it a few instructions later in the same block, and earlier in that block the
/// index was multiplied by the constant `k` (`ml2b Rx,a`), with only adds (the column) between
/// the multiply and the add. `site` is the multiply.
pub fn indexed_columns(prog: &Program, table: Loc) -> Vec<CodeColumns> {
    let mut out = Vec::new();
    for x in prog.xrefs_to(table, 1).iter().filter(|x| x.kind == XrefKind::Addr && x.to == table) {
        let Some(b) = prog.block_at(x.from) else { continue };
        let lo = prog.locs.partition_point(|&l| l < b.start);
        let hi = prog.locs.partition_point(|&l| l < b.end);
        let Some(at) = prog.locs[lo..hi].iter().position(|&l| l == x.from).map(|i| lo + i) else { continue };
        // The register the address is formed in.
        let formed = match prog.instrs[at].kind {
            Kind::Alu3 { op: AluOp::Add, d, .. } => d,
            Kind::Ld { b, .. } => b,
            _ => continue,
        };
        // The index register added to it.
        let add = (at + 1..hi.min(at + 1 + INDEX_AFTER)).find_map(|i| match prog.instrs[i].kind {
            Kind::Alu2 { op: AluOp::Add, size: Size::Word, a: AOp::Direct(r), b } if b == formed => Some((i, r)),
            _ => None,
        });
        let Some((added, index)) = add else { continue };
        // Back from the add: adds to the index (the column) may come between; a multiply by a
        // constant ends the search with the row stride; any other writer of it ends it with none.
        for i in (lo.max(added.saturating_sub(INDEX_BEFORE))..added).rev() {
            match prog.instrs[i].kind {
                Kind::Alu2 { op: AluOp::Mul, a: AOp::Imm(k), b, .. } if b == index => {
                    if (2..=255).contains(&k) {
                        out.push(CodeColumns { table, cols: k, site: prog.locs[i] });
                    }
                    break;
                }
                Kind::Alu2 { op: AluOp::Add, b, .. } if b == index => {}
                Kind::Alu3 { d, .. } if d == index => break,
                Kind::Alu2 { b, .. } | Kind::Ld { b, .. } if b == index => break,
                Kind::Shift { reg, .. } | Kind::Unary { reg, .. } if reg == index => break,
                _ => {}
            }
        }
    }
    out.sort_unstable_by_key(|c| (c.cols, c.site));
    out.dedup_by_key(|c| c.cols);
    out
}

/// `bytes` as rows of `cols` cells.
pub fn as_table(bytes: &[u8], cols: u16, signed: bool) -> Vec<Vec<i64>> {
    bytes.chunks(cols.max(1) as usize).map(|r| r.iter().map(|&b| if signed { b as i8 as i64 } else { b as i64 }).collect()).collect()
}

/// `bytes` as (X, Y) pairs of bytes or little-endian words, as stored.
pub fn as_pairs(bytes: &[u8], word: bool, x_signed: bool, y_signed: bool) -> Vec<(i64, i64)> {
    let w = if word { 2 } else { 1 };
    let val = |c: &[u8], signed: bool| -> i64 {
        if word {
            let v = u16::from_le_bytes([c[0], c[1]]);
            if signed { v as i16 as i64 } else { v as i64 }
        } else if signed {
            c[0] as i8 as i64
        } else {
            c[0] as i64
        }
    };
    bytes.chunks_exact(2 * w).map(|p| (val(&p[..w], x_signed), val(&p[w..], y_signed))).collect()
}

/// `bytes` as little-endian words.
pub fn as_words(bytes: &[u8], signed: bool) -> Vec<i64> {
    bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).map(|v| if signed { v as i16 as i64 } else { v as i64 }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smooth_grid_gives_its_width() {
        // 6 rows of 7: each row a ramp, rows offset a little.
        let bytes: Vec<u8> = (0..6).flat_map(|r| (0..7).map(move |c| (c * 20 + r * 3) as u8)).collect();
        let g = guess_from_bytes(&bytes, false);
        assert_eq!(g.cols, Some(7), "{:?}", g.scores);
        assert!(g.scores.iter().all(|s| 42 % s.0 == 0));
        assert_eq!(guess_from_bytes(&[5; 40], false).cols, None, "flat");
    }

    #[test]
    fn views() {
        assert_eq!(as_table(&[1, 2, 3, 0xFF], 2, true), vec![vec![1, 2], vec![3, -1]]);
        assert_eq!(as_pairs(&[0xFF, 1, 0, 2], false, false, false), vec![(255, 1), (0, 2)]);
        assert_eq!(as_pairs(&[0xFF, 0xFF, 1, 0], true, true, false), vec![(-1, 1)]);
        assert_eq!(as_words(&[0x34, 0x12, 0xFF, 0xFF], true), vec![0x1234, -1]);
    }
}
