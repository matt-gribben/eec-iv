//! Two images' code compared function by function (`docs/plans/strategy-compare.md` CMP2):
//! which functions match, how, and an aligned disassembly of a matched pair.
//!
//! **Matching** runs in rounds, most certain first, as binary diff tools do. Each round only
//! looks at functions no earlier round matched:
//!
//! 1. **Roots:** the reset path and each interrupt vector's function, by the vectors that reach
//!    them.
//! 2. **Bytes:** equal instruction bytes, unique on each side (or at the same address).
//! 3. **Shape:** equal code once constants, addresses and branch targets are set aside, unique
//!    on each side (or at the same address).
//! 4. **Call graph:** the callees and callers of a matched pair, in call order, whose code is
//!    close.
//! 5. **Calls:** the same sequence of calls to matched functions, unique on each side.
//! 6. **Score:** what is left, each function's best partner by the instructions they share,
//!    when the best is mutual and above a threshold.
//!
//! Rounds 1-3 are FACT (equal roots, bytes or shapes); 4-6 are INFERENCE.
//!
//! **Comparing two instructions** ignores where things are: a call to a matched function, a
//! jump to the aligned instruction, and an address the byte alignment (`crate::compare`) pairs
//! all compare equal, so code that moved does not read as changed. A matched pair is aligned on
//! instruction shape (longest common subsequence), and each aligned line is then same or
//! changed (with what changed: a constant, an address, a call or a jump target).

use std::collections::{HashMap, HashSet};

use crate::compare::Alignment;
use crate::decode::{AOp, Instr, Kind};
use crate::program::{Origin, Program};

/// Below this share of shared instructions two functions are not paired by the call graph.
const GRAPH_MIN: f64 = 0.5;
/// Below this share two functions are not paired by score.
const SCORE_MIN: f64 = 0.7;
/// Functions shorter than this are not paired by score (too many look alike).
const SCORE_MIN_LEN: usize = 4;
/// Largest aligned table (instructions x instructions) for the exact alignment; larger pairs are
/// trimmed to their common start and end and the middle compared line for line.
const MAX_CELLS: usize = 4_000_000;

/// One image's code: its program database and its bytes.
pub struct Side<'a> {
    pub prog: &'a Program,
    pub byte: &'a dyn Fn(u16) -> u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Round {
    Root = 1,
    Bytes,
    Shape,
    CallGraph,
    Calls,
    Score,
}

impl Round {
    pub fn name(self) -> &'static str {
        match self {
            Round::Root => "root",
            Round::Bytes => "bytes",
            Round::Shape => "shape",
            Round::CallGraph => "call graph",
            Round::Calls => "calls",
            Round::Score => "score",
        }
    }
    pub fn number(self) -> u8 {
        self as u8
    }
    /// Equal roots, bytes or shapes: a fact, not a guess.
    pub fn fact(self) -> bool {
        self <= Round::Shape
    }
}

/// The operand that may move between images.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Val {
    Imm(u16),
    Addr(u16),
    /// A jump target.
    Jump(u16),
    /// A call target.
    Call(u16),
}

/// One instruction reduced for comparison: its shape (the instruction without `val`) and the
/// operand that may move.
#[derive(Clone, Copy, Debug)]
struct Tok {
    addr: u16,
    shape: u64,
    val: Option<Val>,
}

fn fnv(h: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(h, |h, &b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3))
}
const FNV0: u64 = 0xcbf2_9ce4_8422_2325;

fn tok(ins: &Instr) -> Tok {
    let mut val = None;
    let mut a = |x: AOp| match x {
        AOp::Imm(v) => {
            val = Some(Val::Imm(v));
            AOp::Imm(0)
        }
        AOp::LongIdx(r, d) => {
            val = Some(Val::Addr(d));
            AOp::LongIdx(r, 0)
        }
        x => x,
    };
    let kind = match ins.kind {
        Kind::Alu3 { op, size, a: x, b, d } => Kind::Alu3 { op, size, a: a(x), b, d },
        Kind::Alu2 { op, size, a: x, b } => Kind::Alu2 { op, size, a: a(x), b },
        Kind::Ld { kind, a: x, b } => Kind::Ld { kind, a: a(x), b },
        Kind::St { size, a: x, b } => Kind::St { size, a: a(x), b },
        Kind::Push { a: x } => Kind::Push { a: a(x) },
        Kind::Pop { a: x } => Kind::Pop { a: a(x) },
        Kind::Sjmp { target } => {
            val = Some(Val::Jump(target));
            Kind::Sjmp { target: 0 }
        }
        Kind::Jump { target } => {
            val = Some(Val::Jump(target));
            Kind::Jump { target: 0 }
        }
        Kind::Jcc { cond, target } => {
            val = Some(Val::Jump(target));
            Kind::Jcc { cond, target: 0 }
        }
        Kind::JBit { set, bit, reg, target } => {
            val = Some(Val::Jump(target));
            Kind::JBit { set, bit, reg, target: 0 }
        }
        Kind::Djnz { reg, target } => {
            val = Some(Val::Jump(target));
            Kind::Djnz { reg, target: 0 }
        }
        Kind::Call { target } => {
            val = Some(Val::Call(target));
            Kind::Call { target: 0 }
        }
        Kind::Scall { target } => {
            val = Some(Val::Call(target));
            Kind::Scall { target: 0 }
        }
        k => k,
    };
    Tok { addr: ins.addr, shape: fnv(FNV0, format!("{} {kind:?}", ins.signed).as_bytes()), val }
}

/// What the matcher keeps of one function.
#[derive(Clone, Debug)]
struct FnInfo {
    entry: u16,
    toks: Vec<Tok>,
    bytes: u64,
    shape: u64,
    /// The shapes, sorted (a histogram of the instructions).
    sorted: Vec<u64>,
    /// Callees in call order, each once.
    callees: Vec<u16>,
    /// Functions that call it, each once.
    callers: Vec<u16>,
    /// The roots that reach it directly (reset, vectors), as a key.
    roots: Vec<Origin>,
}

fn infos(s: &Side) -> Vec<FnInfo> {
    let p = s.prog;
    p.functions
        .iter()
        .map(|f| {
            let mut toks = Vec::with_capacity(f.instructions);
            let mut bytes = FNV0;
            for &bi in &f.blocks {
                let b = &p.blocks[bi as usize];
                let lo = p.instrs.partition_point(|i| i.addr < b.start);
                for ins in p.instrs[lo..].iter().take_while(|i| (i.addr as u32) < b.end) {
                    toks.push(tok(ins));
                    for k in 0..ins.len as u16 {
                        bytes = fnv(bytes, &[(s.byte)(ins.addr.wrapping_add(k))]);
                    }
                }
            }
            let shape = toks.iter().fold(FNV0, |h, t| fnv(h, &t.shape.to_le_bytes()));
            let mut sorted: Vec<u64> = toks.iter().map(|t| t.shape).collect();
            sorted.sort_unstable();
            let mut sites: Vec<(u16, u16)> = f.calls.iter().map(|&c| &p.calls[c as usize]).filter(|c| c.reached).map(|c| (c.site, c.target)).collect();
            sites.sort_unstable();
            let mut seen = HashSet::new();
            let callees = sites.into_iter().map(|(_, t)| t).filter(|t| seen.insert(*t)).collect();
            let mut callers: Vec<u16> = f.callers.iter().flat_map(|&c| p.functions_at(p.calls[c as usize].site)).map(|g| g.entry).collect();
            callers.sort_unstable();
            callers.dedup();
            let mut roots: Vec<Origin> = f.origins.iter().copied().filter(|o| matches!(o, Origin::Reset | Origin::Vector(_))).collect();
            roots.sort_unstable();
            FnInfo { entry: f.entry, toks, bytes, shape, sorted, callees, callers, roots }
        })
        .collect()
}

/// The share of instructions two functions have in common, by shape (2 x common / total).
fn overlap(a: &FnInfo, b: &FnInfo) -> f64 {
    let (x, y) = (&a.sorted, &b.sorted);
    if x.is_empty() && y.is_empty() {
        return 1.0;
    }
    let (mut i, mut j, mut n) = (0, 0, 0);
    while i < x.len() && j < y.len() {
        match x[i].cmp(&y[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                n += 1;
                i += 1;
                j += 1;
            }
        }
    }
    2.0 * n as f64 / (x.len() + y.len()) as f64
}

/// How a matched pair's code compares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub same: usize,
    pub changed: usize,
    pub only_a: usize,
    pub only_b: usize,
}

impl Counts {
    /// `same` over `same + changed + max(only_a, only_b)`, as `identity::CodeDiff::similarity`.
    pub fn similarity(&self) -> f64 {
        let n = self.same + self.changed + self.only_a.max(self.only_b);
        if n == 0 { 1.0 } else { self.same as f64 / n as f64 }
    }
    pub fn identical(&self) -> bool {
        self.changed == 0 && self.only_a == 0 && self.only_b == 0
    }
}

/// A matched pair of functions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    pub a: u16,
    pub b: u16,
    pub round: Round,
    pub counts: Counts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Same,
    Changed,
    OnlyA,
    OnlyB,
}

impl LineKind {
    pub fn name(self) -> &'static str {
        match self {
            LineKind::Same => "same",
            LineKind::Changed => "changed",
            LineKind::OnlyA => "only a",
            LineKind::OnlyB => "only b",
        }
    }
}

/// One line of an aligned disassembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub kind: LineKind,
    pub a: Option<u16>,
    pub b: Option<u16>,
    /// For a changed line: "constant", "address", "call" or "target".
    pub why: Option<&'static str>,
}

/// Two images' functions matched.
#[derive(Clone, Debug)]
pub struct CodeCompare {
    a: Vec<FnInfo>,
    b: Vec<FnInfo>,
    /// By A entry.
    pub pairs: Vec<Pair>,
    pub only_a: Vec<u16>,
    pub only_b: Vec<u16>,
    a2b: HashMap<u16, u16>,
    b2a: HashMap<u16, u16>,
    /// B address of each aligned A byte (the byte alignment), for addresses that moved.
    align: Alignment,
}

struct Matcher<'x> {
    a: &'x [FnInfo],
    b: &'x [FnInfo],
    ai: HashMap<u16, usize>,
    bi: HashMap<u16, usize>,
    a2b: HashMap<u16, u16>,
    b2a: HashMap<u16, u16>,
    rounds: Vec<(u16, u16, Round)>,
}

impl Matcher<'_> {
    fn pair(&mut self, a: u16, b: u16, r: Round) -> bool {
        if self.a2b.contains_key(&a) || self.b2a.contains_key(&b) {
            return false;
        }
        self.a2b.insert(a, b);
        self.b2a.insert(b, a);
        self.rounds.push((a, b, r));
        true
    }

    /// Pairs the unmatched functions whose `key` is equal and unique on each side, or equal at
    /// the same address.
    fn by_key<K: std::hash::Hash + Eq + Clone>(&mut self, r: Round, key: impl Fn(&FnInfo) -> Option<K>) {
        let group = |fs: &[FnInfo], done: &HashMap<u16, u16>| {
            let mut m: HashMap<K, Vec<u16>> = HashMap::new();
            for f in fs.iter().filter(|f| !done.contains_key(&f.entry)) {
                if let Some(k) = key(f) {
                    m.entry(k).or_default().push(f.entry);
                }
            }
            m
        };
        let (ga, gb) = (group(self.a, &self.a2b), group(self.b, &self.b2a));
        let mut todo: Vec<(u16, u16)> = Vec::new();
        for (k, ea) in &ga {
            let Some(eb) = gb.get(k) else { continue };
            if ea.len() == 1 && eb.len() == 1 {
                todo.push((ea[0], eb[0]));
            } else {
                todo.extend(ea.iter().filter(|x| eb.contains(x)).map(|&x| (x, x)));
            }
        }
        todo.sort_unstable();
        for (x, y) in todo {
            self.pair(x, y, r);
        }
    }

    /// Pairs the unmatched entries of two lists: index for index when the lists are the same
    /// length, else each with its mutual best; always above `GRAPH_MIN`.
    fn lists(&mut self, la: &[u16], lb: &[u16]) -> bool {
        let ua: Vec<u16> = la.iter().copied().filter(|x| !self.a2b.contains_key(x) && self.ai.contains_key(x)).collect();
        let ub: Vec<u16> = lb.iter().copied().filter(|x| !self.b2a.contains_key(x) && self.bi.contains_key(x)).collect();
        if ua.is_empty() || ub.is_empty() {
            return false;
        }
        let sim = |m: &Self, x: u16, y: u16| overlap(&m.a[m.ai[&x]], &m.b[m.bi[&y]]);
        let mut any = false;
        if ua.len() == ub.len() {
            for (&x, &y) in ua.iter().zip(&ub) {
                if sim(self, x, y) >= GRAPH_MIN {
                    any |= self.pair(x, y, Round::CallGraph);
                }
            }
            return any;
        }
        let best = |m: &Self, x: u16, ys: &[u16], fwd: bool| -> Option<(u16, f64)> {
            ys.iter().map(|&y| (y, if fwd { sim(m, x, y) } else { sim(m, y, x) })).max_by(|p, q| p.1.total_cmp(&q.1))
        };
        for &x in &ua {
            let Some((y, s)) = best(self, x, &ub, true) else { continue };
            if s >= GRAPH_MIN && best(self, y, &ua, false).map(|p| p.0) == Some(x) {
                any |= self.pair(x, y, Round::CallGraph);
            }
        }
        any
    }

    fn call_graph(&mut self) {
        let mut i = 0;
        loop {
            let mut any = false;
            while i < self.rounds.len() {
                let (x, y, _) = self.rounds[i];
                i += 1;
                let (fa, fb) = (&self.a[self.ai[&x]], &self.b[self.bi[&y]]);
                let (ca, cb, pa, pb) = (fa.callees.clone(), fb.callees.clone(), fa.callers.clone(), fb.callers.clone());
                any |= self.lists(&ca, &cb);
                any |= self.lists(&pa, &pb);
            }
            if !any {
                break;
            }
        }
    }

    fn score(&mut self) {
        let ua: Vec<usize> = (0..self.a.len()).filter(|&i| !self.a2b.contains_key(&self.a[i].entry) && self.a[i].toks.len() >= SCORE_MIN_LEN).collect();
        let ub: Vec<usize> = (0..self.b.len()).filter(|&i| !self.b2a.contains_key(&self.b[i].entry) && self.b[i].toks.len() >= SCORE_MIN_LEN).collect();
        let near = |x: &FnInfo, y: &FnInfo| {
            let (n, m) = (x.toks.len() as f64, y.toks.len() as f64);
            // Two functions whose sizes differ by more than the threshold allows cannot pass.
            n.min(m) * 2.0 / (n + m) >= SCORE_MIN
        };
        let best_b: Vec<Option<(usize, f64)>> = ua.iter().map(|&i| ub.iter().filter(|&&j| near(&self.a[i], &self.b[j])).map(|&j| (j, overlap(&self.a[i], &self.b[j]))).max_by(|p, q| p.1.total_cmp(&q.1))).collect();
        for (k, &i) in ua.iter().enumerate() {
            let Some((j, s)) = best_b[k] else { continue };
            if s < SCORE_MIN {
                continue;
            }
            let back = ua.iter().filter(|&&i2| near(&self.a[i2], &self.b[j])).map(|&i2| (i2, overlap(&self.a[i2], &self.b[j]))).max_by(|p, q| p.1.total_cmp(&q.1));
            if back.map(|p| p.0) == Some(i) {
                let (x, y) = (self.a[i].entry, self.b[j].entry);
                self.pair(x, y, Round::Score);
            }
        }
    }
}

impl CodeCompare {
    /// Matches the functions of `a` and `b`; `align` is the byte alignment of their ROMs.
    pub fn build(a: &Side, b: &Side, align: Alignment) -> CodeCompare {
        let (fa, fb) = (infos(a), infos(b));
        let mut m = Matcher {
            a: &fa,
            b: &fb,
            ai: fa.iter().enumerate().map(|(i, f)| (f.entry, i)).collect(),
            bi: fb.iter().enumerate().map(|(i, f)| (f.entry, i)).collect(),
            a2b: HashMap::new(),
            b2a: HashMap::new(),
            rounds: Vec::new(),
        };
        m.by_key(Round::Root, |f| (!f.roots.is_empty()).then(|| f.roots.clone()));
        m.by_key(Round::Bytes, |f| Some((f.bytes, f.toks.len())));
        m.by_key(Round::Shape, |f| Some((f.shape, f.toks.len())));
        m.call_graph();
        // Calls: the sequence of matched callees (named by their B entry).
        let a2b = m.a2b.clone();
        let calls_a: HashMap<u16, Vec<u16>> = fa.iter().map(|f| (f.entry, f.callees.iter().filter_map(|c| a2b.get(c).copied()).collect())).collect();
        let b2a = m.b2a.clone();
        let calls_b: HashMap<u16, Vec<u16>> = fb.iter().map(|f| (f.entry, f.callees.iter().copied().filter(|c| b2a.contains_key(c)).collect())).collect();
        let key_a = |f: &FnInfo| calls_a.get(&f.entry).filter(|v| v.len() >= 2).cloned();
        let key_b = |f: &FnInfo| calls_b.get(&f.entry).filter(|v| v.len() >= 2).cloned();
        {
            // `by_key` takes one key for both sides; this round's keys differ by side.
            let group = |fs: &[FnInfo], done: &HashMap<u16, u16>, key: &dyn Fn(&FnInfo) -> Option<Vec<u16>>| {
                let mut g: HashMap<Vec<u16>, Vec<u16>> = HashMap::new();
                for f in fs.iter().filter(|f| !done.contains_key(&f.entry)) {
                    if let Some(k) = key(f) {
                        g.entry(k).or_default().push(f.entry);
                    }
                }
                g
            };
            let (ga, gb) = (group(&fa, &m.a2b, &key_a), group(&fb, &m.b2a, &key_b));
            let mut todo: Vec<(u16, u16)> = ga.iter().filter(|(_, v)| v.len() == 1).filter_map(|(k, v)| gb.get(k).filter(|w| w.len() == 1).map(|w| (v[0], w[0]))).collect();
            todo.sort_unstable();
            for (x, y) in todo {
                m.pair(x, y, Round::Calls);
            }
        }
        m.call_graph();
        m.score();
        m.call_graph();
        let (a2b, b2a, rounds) = (m.a2b, m.b2a, m.rounds);
        let mut cc = CodeCompare {
            only_a: fa.iter().map(|f| f.entry).filter(|e| !a2b.contains_key(e)).collect(),
            only_b: fb.iter().map(|f| f.entry).filter(|e| !b2a.contains_key(e)).collect(),
            a: fa,
            b: fb,
            pairs: Vec::new(),
            a2b,
            b2a,
            align,
        };
        let mut pairs: Vec<Pair> = rounds.iter().map(|&(x, y, round)| Pair { a: x, b: y, round, counts: Counts::default() }).collect();
        for p in &mut pairs {
            p.counts = cc.lines(p.a).map(|(_, l)| count(&l)).unwrap_or_default();
        }
        pairs.sort_by_key(|p| p.a);
        cc.pairs = pairs;
        cc
    }

    /// The pair of an A entry.
    pub fn pair_of_a(&self, a: u16) -> Option<&Pair> {
        self.pairs.binary_search_by_key(&a, |p| p.a).ok().map(|i| &self.pairs[i])
    }

    /// The A entry matched to a B entry.
    pub fn a_of(&self, b: u16) -> Option<u16> {
        self.b2a.get(&b).copied()
    }

    /// The aligned disassembly of the function at A entry `a` and its match, with the B entry.
    pub fn lines(&self, a: u16) -> Option<(u16, Vec<Line>)> {
        let b = *self.a2b.get(&a)?;
        let fa = self.a.iter().find(|f| f.entry == a)?;
        let fb = self.b.iter().find(|f| f.entry == b)?;
        Some((b, self.align_fns(fa, fb)))
    }

    fn align_fns(&self, fa: &FnInfo, fb: &FnInfo) -> Vec<Line> {
        let (x, y) = (&fa.toks, &fb.toks);
        let pairs = lcs(x, y);
        // Where each A instruction landed in B, for jumps inside the function.
        let mut a_to_b: HashMap<u16, u16> = HashMap::new();
        for &(i, j) in &pairs {
            a_to_b.insert(x[i].addr, y[j].addr);
        }
        let mut out = Vec::with_capacity(x.len().max(y.len()));
        let (mut i, mut j) = (0, 0);
        let push_gap = |out: &mut Vec<Line>, i0: usize, i1: usize, j0: usize, j1: usize| {
            out.extend((i0..i1).map(|k| Line { kind: LineKind::OnlyA, a: Some(x[k].addr), b: None, why: None }));
            out.extend((j0..j1).map(|k| Line { kind: LineKind::OnlyB, a: None, b: Some(y[k].addr), why: None }));
        };
        for &(pi, pj) in &pairs {
            push_gap(&mut out, i, pi, j, pj);
            let why = self.differs(&x[pi], &y[pj], &a_to_b);
            out.push(Line { kind: if why.is_some() { LineKind::Changed } else { LineKind::Same }, a: Some(x[pi].addr), b: Some(y[pj].addr), why });
            i = pi + 1;
            j = pj + 1;
        }
        push_gap(&mut out, i, x.len(), j, y.len());
        out
    }

    /// Why two aligned instructions (equal in shape) differ, or `None` when they do not.
    fn differs(&self, x: &Tok, y: &Tok, a_to_b: &HashMap<u16, u16>) -> Option<&'static str> {
        let moved = |p: u16, q: u16| p == q || self.align.b_of(p) == Some(q);
        match (x.val, y.val) {
            (None, None) => None,
            (Some(Val::Imm(p)), Some(Val::Imm(q))) => (p != q).then_some("constant"),
            (Some(Val::Addr(p)), Some(Val::Addr(q))) => (!moved(p, q)).then_some("address"),
            (Some(Val::Call(p)), Some(Val::Call(q))) => {
                let same = match (self.a2b.get(&p), self.b2a.get(&q)) {
                    (Some(&qq), _) => qq == q,
                    (None, None) => moved(p, q),
                    (None, Some(_)) => false,
                };
                (!same).then_some("call")
            }
            (Some(Val::Jump(p)), Some(Val::Jump(q))) => {
                let same = match a_to_b.get(&p) {
                    Some(&qq) => qq == q,
                    None => self.a2b.get(&p) == Some(&q) || moved(p, q),
                };
                (!same).then_some("target")
            }
            _ => Some("operand"),
        }
    }

    /// The B instruction aligned with the instruction at `site` in A's function `a_fn`.
    pub fn b_line(&self, a_fn: u16, site: u16) -> Option<u16> {
        self.lines(a_fn)?.1.iter().find(|l| l.a == Some(site)).and_then(|l| l.b)
    }

    /// The A instruction aligned with the instruction at `site` in B's function `b_fn`.
    pub fn a_line(&self, b_fn: u16, site: u16) -> Option<u16> {
        self.lines(self.a_of(b_fn)?)?.1.iter().find(|l| l.b == Some(site)).and_then(|l| l.a)
    }

    /// Instructions in A's matched functions, and the same in B, over the whole image.
    pub fn totals(&self) -> Counts {
        self.pairs.iter().fold(Counts::default(), |t, p| Counts { same: t.same + p.counts.same, changed: t.changed + p.counts.changed, only_a: t.only_a + p.counts.only_a, only_b: t.only_b + p.counts.only_b })
    }

    /// Instruction count of an A (`a_side`) or B function.
    pub fn len(&self, a_side: bool, entry: u16) -> usize {
        let fs = if a_side { &self.a } else { &self.b };
        fs.iter().find(|f| f.entry == entry).map_or(0, |f| f.toks.len())
    }
}

fn count(lines: &[Line]) -> Counts {
    let mut c = Counts::default();
    for l in lines {
        match l.kind {
            LineKind::Same => c.same += 1,
            LineKind::Changed => c.changed += 1,
            LineKind::OnlyA => c.only_a += 1,
            LineKind::OnlyB => c.only_b += 1,
        }
    }
    c
}

/// Index pairs of a heaviest common subsequence of `x` and `y`: instructions pair only when
/// their shapes are equal, and a pair whose operand is equal too weighs more, so where an
/// insertion makes the alignment ambiguous the identical instruction wins over a changed one.
/// The common start and end are taken first; a middle too large for the table is paired line
/// for line.
fn lcs(x: &[Tok], y: &[Tok]) -> Vec<(usize, usize)> {
    let eq = |i: usize, j: usize| x[i].shape == y[j].shape;
    let weight = |i: usize, j: usize| if x[i].val == y[j].val { 3u32 } else { 2 };
    let exact = |i: usize, j: usize| eq(i, j) && x[i].val == y[j].val;
    let mut pre = 0;
    while pre < x.len() && pre < y.len() && exact(pre, pre) {
        pre += 1;
    }
    let mut suf = 0;
    while suf < x.len() - pre && suf < y.len() - pre && exact(x.len() - 1 - suf, y.len() - 1 - suf) {
        suf += 1;
    }
    let mut out: Vec<(usize, usize)> = (0..pre).map(|k| (k, k)).collect();
    let (n, m) = (x.len() - suf - pre, y.len() - suf - pre);
    if n > 0 && m > 0 {
        if n * m > MAX_CELLS {
            out.extend((0..n.min(m)).filter(|&k| eq(pre + k, pre + k)).map(|k| (pre + k, pre + k)));
        } else {
            // dp[i][j]: the heaviest common subsequence of x[pre+i..] and y[pre+j..].
            let w = m + 1;
            let mut dp = vec![0u32; (n + 1) * w];
            for i in (0..n).rev() {
                for j in (0..m).rev() {
                    let skip = dp[(i + 1) * w + j].max(dp[i * w + j + 1]);
                    dp[i * w + j] = if eq(pre + i, pre + j) { skip.max(dp[(i + 1) * w + j + 1] + weight(pre + i, pre + j)) } else { skip };
                }
            }
            let (mut i, mut j) = (0, 0);
            while i < n && j < m {
                if eq(pre + i, pre + j) && dp[i * w + j] == dp[(i + 1) * w + j + 1] + weight(pre + i, pre + j) {
                    out.push((pre + i, pre + j));
                    i += 1;
                    j += 1;
                } else if dp[(i + 1) * w + j] >= dp[i * w + j + 1] {
                    i += 1;
                } else {
                    j += 1;
                }
            }
        }
    }
    out.extend((0..suf).map(|k| (x.len() - suf + k, y.len() - suf + k)));
    out
}

#[cfg(test)]
mod tests {
    use super::{lcs, Tok};

    fn toks(s: &str) -> Vec<Tok> {
        s.bytes().enumerate().map(|(i, c)| Tok { addr: i as u16, shape: c as u64, val: None }).collect()
    }

    #[test]
    fn lcs_keeps_the_common_lines_in_order() {
        let p = lcs(&toks("abcxde"), &toks("abde"));
        assert_eq!(p, vec![(0, 0), (1, 1), (4, 2), (5, 3)]);
        assert_eq!(lcs(&toks(""), &toks("ab")), vec![]);
        assert_eq!(lcs(&toks("ab"), &toks("ab")), vec![(0, 0), (1, 1)]);
    }

    #[test]
    fn an_identical_instruction_wins_over_a_changed_one() {
        // A has an inserted `c`; its second `c` is identical to B's, its first only in shape.
        let mut a = toks("acb");
        a.insert(2, Tok { addr: 9, shape: b'c' as u64, val: Some(super::Val::Imm(1)) });
        a[1].val = Some(super::Val::Imm(2));
        let mut b = toks("cb");
        b[0].val = Some(super::Val::Imm(1));
        let a: Vec<Tok> = std::iter::once(Tok { addr: 0, shape: 0, val: None }).chain(a.into_iter().skip(1)).collect();
        let b: Vec<Tok> = std::iter::once(Tok { addr: 0, shape: 0, val: None }).chain(b).collect();
        assert_eq!(lcs(&a, &b), vec![(0, 0), (2, 1), (3, 2)]);
    }
}
