//! The program database (`docs/plans/analysis-workbench.md` Part 1, phase AN0): the structure of
//! one 8061 image, built from the identity walk's code map ([`identity::code_map`]) and the
//! image's bytes, with no definition and no run.
//!
//! What it holds:
//! - **Functions.** An entry is the reset address, an interrupt vector, a call target, an
//!   address pushed as a constant (a return address the code jumps through with `ret`), or an
//!   entry of a jump table the walk scanned. A function is every block reachable from its entry
//!   without following calls. A block reached from two entries (lookup stubs that fall into one
//!   body, a tail jump into another routine) belongs to both and is marked shared.
//! - **Blocks and the control-flow graph.** Instructions in straight-line order until a branch,
//!   a jump, a return, a `skip`, a call that does not come straight back (inline arguments, or a
//!   callee that returns to its caller's caller), or the start of another block.
//! - **Call sites** with their inline argument count, and which of them call the table and
//!   function lookup routines ([`tables::find_hooks`]).
//! - **Context:** which roots reach each function (the reset path, or an interrupt vector),
//!   through calls, pushed return addresses, jump tables and shared code.
//! - **Base registers:** index registers whose value is fixed after start-up. A9L sets `Rf0`-`Rfe`
//!   from data lists at 0x862a rather than with `ldw`, so the value comes from a run of the
//!   reset path in a sandbox, and the register is a base only when no reached instruction writes
//!   it directly with anything else.
//! - **Cross-references:** calls, jumps, pushed addresses, memory reads and writes (direct
//!   registers other than the zero register R0, `[R0+a]` absolute operands, and indexed operands
//!   on a base register), and
//!   addresses formed from a base register plus a constant (`ad3w R38,Rf8,194`, a table address).
//! - **RAM inventory:** every RAM address the code reads or writes, with widths, signed reads and
//!   the functions involved.
//! - **Calibration reads:** ROM data the code reads through a resolved address (scalars), and
//!   calibration bytes whose bits the code tests (flags).
//!
//! Labels: the instructions, blocks, call sites and direct references are FACT (the image's
//! bytes and the walk). A function's extent and context are FACT given the walk, which is
//! INFERENCE (`identity.rs`). Base register values are INFERENCE (a sandbox run and a static
//! check that nothing else writes them; an indirect write cannot be ruled out statically), so
//! every reference resolved through a base register is INFERENCE too. A run confirms them
//! (`tests/program_a9l.rs`). Accesses through a register that is not a base (a moving pointer)
//! are not resolved; they are counted.
//!
//! 8061 only. Every output is in address order, so the same image gives the same database.

use std::collections::{BTreeMap, BTreeSet};

use crate::bus::Bus;
use crate::cpu::{Cpu, Event};
use crate::decode::{decode, AOp, AluOp, Instr, Kind, LdKind, ShiftCount, Size, UnOp};
use crate::identity::CodeMap;
use crate::tables;

/// Interrupt vector cells (0x2010-0x201F, eight words).
const VECTOR_BASE: u16 = 0x2010;
const VECTORS: usize = 8;
/// The reset address.
pub const RESET: u16 = 0x2000;
/// Instructions the base-register sandbox runs from reset, and the earlier point it compares.
const INIT_STEPS: usize = 200_000;
const INIT_CHECK: usize = 50_000;

/// How control reaches a function entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Origin {
    Reset,
    /// Interrupt vector 0-7 (cell 0x2010 + 2n).
    Vector(u8),
    Call,
    /// An address pushed as a constant (the code later returns through it).
    Pushed,
    /// An entry of a jump table the walk scanned.
    Table,
}

impl Origin {
    pub fn name(self) -> String {
        match self {
            Origin::Reset => "reset".into(),
            Origin::Vector(n) => format!("vector {:#06X}", VECTOR_BASE + 2 * n as u16),
            Origin::Call => "call".into(),
            Origin::Pushed => "pushed".into(),
            Origin::Table => "table".into(),
        }
    }
}

/// Roots that reach a function: bit 0 the reset path, bit 1 + n interrupt vector n.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context(pub u16);

impl Context {
    pub const RESET: Context = Context(1);
    pub fn vector(n: u8) -> Context {
        Context(2 << n)
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn has_reset(self) -> bool {
        self.0 & 1 != 0
    }
    /// The vectors (0-7) in it.
    pub fn vectors(self) -> impl Iterator<Item = u8> {
        (0..VECTORS as u8).filter(move |&n| self.0 & (2 << n) != 0)
    }
    /// `["reset", "vector 0x2012"]`.
    pub fn names(self) -> Vec<String> {
        let mut v = Vec::new();
        if self.has_reset() {
            v.push(Origin::Reset.name());
        }
        v.extend(self.vectors().map(|n| Origin::Vector(n).name()));
        v
    }
}

/// The lookup routine a function is part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LookupRole {
    /// The 2-D table lookup.
    Table,
    /// The 1-D function search on byte pairs.
    ByteFunction,
    /// The 1-D function search on word pairs.
    WordFunction,
}

impl LookupRole {
    pub fn name(self) -> &'static str {
        match self {
            LookupRole::Table => "table",
            LookupRole::ByteFunction => "byte function",
            LookupRole::WordFunction => "word function",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub start: u16,
    /// The address after its last instruction.
    pub end: u32,
    pub instructions: usize,
    /// Starts of the blocks control can go to next (calls not followed).
    pub succs: Vec<u16>,
    /// Functions whose extent includes it (indices into [`Program::functions`]).
    pub functions: Vec<u32>,
}

impl Block {
    pub fn shared(&self) -> bool {
        self.functions.len() > 1
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    pub entry: u16,
    pub origins: Vec<Origin>,
    /// Its blocks (indices into [`Program::blocks`]), by address.
    pub blocks: Vec<u32>,
    pub instructions: usize,
    pub bytes: usize,
    /// Of `blocks`, those other functions reach too.
    pub shared_blocks: usize,
    /// Call sites in its blocks (indices into [`Program::calls`]).
    pub calls: Vec<u32>,
    /// Call sites that call its entry.
    pub callers: Vec<u32>,
    /// Entries it pushes as return addresses, and entries of the jump tables it jumps through.
    pub pushes: Vec<u16>,
    pub dispatches: Vec<u16>,
    pub context: Context,
    pub lookup: Option<LookupRole>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallSite {
    pub site: u16,
    pub target: u16,
    /// The instruction's length (3 for `call`, 2 for `scall`).
    pub len: u8,
    /// Inline argument bytes after the call.
    pub args: u8,
    /// The callee returns to its caller's caller, not here.
    pub abandons: bool,
    /// The target is reached code (a call into fill is not).
    pub reached: bool,
    /// The lookup routine it calls, if any.
    pub lookup: Option<LookupRole>,
}

impl CallSite {
    /// The address a normal return comes back to (after any inline arguments).
    pub fn return_to(&self) -> u16 {
        self.site.wrapping_add(self.len as u16 + self.args as u16)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum XrefKind {
    Call,
    Jump,
    /// An address pushed as a constant.
    Push,
    Read,
    Write,
    /// An address computed from a base register and a constant (a table or curve address).
    Addr,
}

impl XrefKind {
    pub fn name(self) -> &'static str {
        match self {
            XrefKind::Call => "call",
            XrefKind::Jump => "jump",
            XrefKind::Push => "push",
            XrefKind::Read => "read",
            XrefKind::Write => "write",
            XrefKind::Addr => "addr",
        }
    }
}

/// One reference from an instruction to an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Xref {
    pub to: u16,
    pub from: u16,
    pub kind: XrefKind,
    /// Bytes accessed (reads and writes), else 0.
    pub size: u8,
    /// Signed read (`ldsbw`, or a signed multiply or divide operand).
    pub signed: bool,
    /// Resolved through a base register (INFERENCE), not from the instruction alone.
    pub via_base: Option<u8>,
}

/// An index register whose value is fixed after start-up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BaseReg {
    pub reg: u8,
    pub value: u16,
    /// Reached instructions that use it as an index or indirect base.
    pub uses: usize,
    /// Reached instructions that write it (each an `ldw` of `value`).
    pub writers: usize,
}

/// A register used as an index base that is not a base (its value moves, or is not known).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pointer {
    pub reg: u8,
    pub uses: usize,
    pub writers: usize,
}

/// One RAM (or register, or SFR) address the code accesses, by the address an access starts at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RamVar {
    pub addr: u16,
    /// Access widths seen: bit 0 byte, bit 1 word, bit 2 double word.
    pub widths: u8,
    pub reads: usize,
    pub writes: usize,
    pub signed_reads: usize,
    /// Functions that read it and that write it (entries).
    pub readers: Vec<u16>,
    pub writers: Vec<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CalKind {
    Scalar,
    Flag,
}

/// A calibration (ROM data) address the code reads through a resolved address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalRead {
    pub addr: u16,
    pub kind: CalKind,
    /// Access widths seen (as [`RamVar::widths`]).
    pub widths: u8,
    pub signed: bool,
    /// For a flag: the bits tested (bit n set when some `jb`/`jnb` tests bit n).
    pub bits: u8,
    /// Reading instructions.
    pub sites: Vec<u16>,
}

/// Counts for the `program` summary.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub instructions: usize,
    pub blocks: usize,
    pub shared_blocks: usize,
    pub functions: usize,
    pub call_sites: usize,
    pub lookup_call_sites: usize,
    pub xrefs: usize,
    /// Memory operands through a register that is not a base (not resolved).
    pub unresolved: usize,
    pub ram_vars: usize,
    pub scalars: usize,
    pub flags: usize,
    /// Functions no root reaches (a jump-table entry whose site the walk did not tie to code).
    pub no_context: usize,
    /// Blocks no function reaches (code the walk reached some way the database does not follow).
    pub orphan_blocks: usize,
}

/// What one instruction reads and writes ([`Program::operands`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Operands {
    /// (address, bytes) of the registers and the memory operands the base registers resolve.
    pub reads: Vec<(u16, u8)>,
    pub writes: Vec<(u16, u8)>,
    /// It touches memory the base registers do not resolve (an index register whose value
    /// changes at run time).
    pub unresolved: bool,
}

/// The program database of one image.
#[derive(Clone, Debug)]
pub struct Program {
    /// Every reached instruction, by address.
    pub instrs: Vec<Instr>,
    pub blocks: Vec<Block>,
    pub functions: Vec<Function>,
    pub calls: Vec<CallSite>,
    /// By (to, from, kind).
    pub xrefs: Vec<Xref>,
    /// Indices into `xrefs`, by (from, to, kind).
    by_from: Vec<u32>,
    pub bases: Vec<BaseReg>,
    pub pointers: Vec<Pointer>,
    pub ram: Vec<RamVar>,
    pub cal: Vec<CalRead>,
    pub rom_start: u16,
    pub stats: Stats,
}

// ------------------------------------------------------------------------- accesses

/// Where an operand lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Loc {
    /// A register-file address (0x00-0xFF).
    Reg(u8),
    /// Memory through the A operand's addressing mode.
    Mem(AOp),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Access {
    loc: Loc,
    size: u8,
    write: bool,
    signed: bool,
}

fn bytes(s: Size) -> u8 {
    s.bytes() as u8
}

fn double(s: Size) -> u8 {
    2 * bytes(s)
}

/// Every operand access of `ins`: the registers and memory it reads and writes, with widths.
/// The index register of an indexed or indirect operand is read (a word), and `[Rx++]` writes it.
fn accesses(ins: &Instr) -> Vec<Access> {
    let mut v = Vec::new();
    let r = |reg: u8, size: u8| Access { loc: Loc::Reg(reg), size, write: false, signed: false };
    let w = |reg: u8, size: u8| Access { loc: Loc::Reg(reg), size, write: true, signed: false };
    // The A operand read (or written, for st/pop) with `size` bytes.
    let a_op = |v: &mut Vec<Access>, a: AOp, size: u8, write: bool, signed: bool| match a {
        AOp::Imm(_) => {}
        AOp::Direct(reg) => v.push(Access { loc: Loc::Reg(reg), size, write, signed }),
        AOp::Indirect(x) | AOp::ShortIdx(x, _) | AOp::LongIdx(x, _) => {
            v.push(r(x, 2));
            v.push(Access { loc: Loc::Mem(a), size, write, signed });
        }
        AOp::IndirectInc(x) => {
            v.push(r(x, 2));
            v.push(w(x, 2));
            v.push(Access { loc: Loc::Mem(a), size, write, signed });
        }
    };
    let signed = ins.signed;
    match ins.kind {
        Kind::Unary { op, size, reg } => match op {
            UnOp::Clr => v.push(w(reg, bytes(size))),
            UnOp::Sex => {
                v.push(r(reg, bytes(size)));
                v.push(w(reg, double(size)));
            }
            _ => {
                v.push(r(reg, bytes(size)));
                v.push(w(reg, bytes(size)));
            }
        },
        Kind::Shift { size, count, reg, .. } => {
            if let ShiftCount::Reg(c) = count {
                v.push(r(c, 1));
            }
            v.push(r(reg, bytes(size)));
            v.push(w(reg, bytes(size)));
        }
        Kind::Norm { count_reg, reg } => {
            v.push(r(reg, 4));
            v.push(w(reg, 4));
            v.push(w(count_reg, 1));
        }
        Kind::JBit { reg, .. } => v.push(r(reg, 1)),
        Kind::Djnz { reg, .. } => {
            v.push(r(reg, 1));
            v.push(w(reg, 1));
        }
        Kind::Alu3 { op, size, a, b, d } => {
            let sg = signed && op == AluOp::Mul;
            a_op(&mut v, a, bytes(size), false, sg);
            v.push(Access { signed: sg, ..r(b, bytes(size)) });
            v.push(w(d, if op == AluOp::Mul { double(size) } else { bytes(size) }));
        }
        Kind::Alu2 { op, size, a, b } => {
            let sg = signed && matches!(op, AluOp::Mul | AluOp::Div);
            a_op(&mut v, a, bytes(size), false, sg);
            match op {
                AluOp::Cmp => v.push(r(b, bytes(size))),
                AluOp::Mul => {
                    v.push(Access { signed: sg, ..r(b, bytes(size)) });
                    v.push(w(b, double(size)));
                }
                AluOp::Div => {
                    v.push(Access { signed: sg, ..r(b, double(size)) });
                    v.push(w(b, double(size)));
                }
                _ => {
                    v.push(r(b, bytes(size)));
                    v.push(w(b, bytes(size)));
                }
            }
        }
        Kind::Ld { kind, a, b } => {
            let (src, dst, sg) = match kind {
                LdKind::Ldw => (2, 2, false),
                LdKind::Ldb => (1, 1, false),
                LdKind::Ldzbw => (1, 2, false),
                LdKind::Ldsbw => (1, 2, true),
            };
            a_op(&mut v, a, src, false, sg);
            v.push(w(b, dst));
        }
        Kind::St { size, a, b } => {
            v.push(r(b, bytes(size)));
            a_op(&mut v, a, bytes(size), true, false);
        }
        Kind::Push { a } => a_op(&mut v, a, 2, false, false),
        Kind::Pop { a } => a_op(&mut v, a, 2, true, false),
        _ => {}
    }
    v
}

/// The address an A operand reaches, given the base registers (`None`: not resolved). The second
/// value is the base register used, if any.
fn resolve(a: AOp, bases: &BTreeMap<u8, u16>) -> Option<(u16, Option<u8>)> {
    let base = |x: u8| if x == 0 { Some((0, None)) } else { bases.get(&x).map(|&b| (b, Some(x))) };
    match a {
        AOp::Indirect(x) | AOp::IndirectInc(x) => base(x),
        AOp::ShortIdx(x, d) => base(x).map(|(b, via)| (b.wrapping_add(d as i16 as u16), via)),
        AOp::LongIdx(x, d) => base(x).map(|(b, via)| (b.wrapping_add(d), via)),
        AOp::Direct(_) | AOp::Imm(_) => None,
    }
}

/// The index register of a memory operand.
fn index_reg(a: AOp) -> Option<u8> {
    match a {
        AOp::Indirect(x) | AOp::IndirectInc(x) | AOp::ShortIdx(x, _) | AOp::LongIdx(x, _) if x != 0 => Some(x),
        _ => None,
    }
}

fn width_bit(size: u8) -> u8 {
    match size {
        1 => 1,
        2 => 2,
        _ => 4,
    }
}

// ------------------------------------------------------------------------- build

/// Where control goes after an instruction, within its function (calls not followed).
struct Flow {
    succs: Vec<u16>,
    /// The instruction ends its block (a branch, jump, return, skip or a call that does not come
    /// straight back).
    ends: bool,
}

impl Program {
    /// Builds the database of the 8061 image on `bus` from its code map.
    pub fn build(bus: &Bus, map: &CodeMap) -> Program {
        let peek = |a: u16| bus.peek8(a);
        let instrs: Vec<Instr> = map.starts().map(|a| decode(a, peek)).collect();
        let is_start = |a: u32| a <= 0xFFFF && map.is_start(a as u16);
        let args: BTreeMap<u16, u8> = map.arg_sites.iter().copied().collect();
        let abandons: BTreeSet<u16> = map.abandoning.iter().copied().collect();

        // Flow of each instruction.
        let flow = |ins: &Instr| -> Flow {
            let next = ins.addr as u32 + ins.len as u32;
            let keep = |v: Vec<u32>| v.into_iter().filter(|&a| is_start(a)).map(|a| a as u16).collect::<Vec<u16>>();
            match ins.kind {
                Kind::Sjmp { target } | Kind::Jump { target } => Flow { succs: keep(vec![target as u32]), ends: true },
                Kind::Jcc { target, .. } | Kind::JBit { target, .. } | Kind::Djnz { target, .. } => Flow { succs: keep(vec![target as u32, next]), ends: true },
                Kind::Skip => Flow { succs: keep(vec![ins.addr as u32 + 2]), ends: true },
                Kind::Ret | Kind::Reti | Kind::Illegal(_) => Flow { succs: vec![], ends: true },
                Kind::Call { .. } | Kind::Scall { .. } => {
                    if abandons.contains(&ins.addr) {
                        Flow { succs: vec![], ends: true }
                    } else {
                        let n = args.get(&ins.addr).copied().unwrap_or(0);
                        Flow { succs: keep(vec![next + n as u32]), ends: n > 0 }
                    }
                }
                _ => Flow { succs: keep(vec![next]), ends: false },
            }
        };
        let flows: Vec<Flow> = instrs.iter().map(flow).collect();
        let idx = |a: u16| instrs.binary_search_by_key(&a, |i| i.addr).ok();

        // Entries and their origins.
        let mut entries: BTreeMap<u16, BTreeSet<Origin>> = BTreeMap::new();
        if is_start(RESET as u32) {
            entries.entry(RESET).or_default().insert(Origin::Reset);
        }
        for n in 0..VECTORS as u8 {
            let v = bus.peek16(VECTOR_BASE + 2 * n as u16);
            if is_start(v as u32) {
                entries.entry(v).or_default().insert(Origin::Vector(n));
            }
        }
        let mut calls = Vec::new();
        for ins in &instrs {
            match ins.kind {
                Kind::Call { target } | Kind::Scall { target } => {
                    let reached = is_start(target as u32);
                    if reached {
                        entries.entry(target).or_default().insert(Origin::Call);
                    }
                    calls.push(CallSite {
                        site: ins.addr,
                        target,
                        len: ins.len,
                        args: args.get(&ins.addr).copied().unwrap_or(0),
                        abandons: abandons.contains(&ins.addr),
                        reached,
                        lookup: None,
                    });
                }
                Kind::Push { a: AOp::Imm(t) } if is_start(t as u32) => {
                    entries.entry(t).or_default().insert(Origin::Pushed);
                }
                _ => {}
            }
        }
        for &e in &map.pushed_entries {
            entries.entry(e).or_default().insert(Origin::Pushed);
        }
        for &e in map.table_entries.iter().chain(map.table_cells.iter().map(|(_, e)| e)) {
            entries.entry(e).or_default().insert(Origin::Table);
        }

        // Leaders: entries, every successor of an instruction that ends a block, and every
        // instruction not reached by falling through from exactly one instruction before it (a
        // signed multiply and its unsigned form one byte in both fall into the next one).
        let mut leader = vec![false; 0x10000];
        for &e in entries.keys() {
            leader[e as usize] = true;
        }
        let mut continues = vec![0u8; 0x10000];
        for (ins, f) in instrs.iter().zip(&flows) {
            if f.ends {
                for &s in &f.succs {
                    leader[s as usize] = true;
                }
            } else if let Some(&s) = f.succs.first() {
                continues[s as usize] = continues[s as usize].saturating_add(1);
            }
            if let Kind::Jcc { target, .. } | Kind::JBit { target, .. } | Kind::Djnz { target, .. } | Kind::Sjmp { target } | Kind::Jump { target } = ins.kind {
                if is_start(target as u32) {
                    leader[target as usize] = true;
                }
            }
        }
        for ins in &instrs {
            if continues[ins.addr as usize] != 1 {
                leader[ins.addr as usize] = true;
            }
        }

        // Blocks: from each leader along the fall-through chain.
        let mut blocks: Vec<Block> = Vec::new();
        for (i, ins) in instrs.iter().enumerate() {
            if !leader[ins.addr as usize] {
                continue;
            }
            let (mut j, mut n) = (i, 1);
            loop {
                let f = &flows[j];
                match f.succs.first() {
                    Some(&s) if !f.ends && !leader[s as usize] => {
                        j = idx(s).expect("successor is a start");
                        n += 1;
                    }
                    _ => break,
                }
            }
            let last = &instrs[j];
            blocks.push(Block { start: ins.addr, end: last.addr as u32 + last.len as u32, instructions: n, succs: flows[j].succs.clone(), functions: Vec::new() });
        }

        // Functions: the blocks reachable from each entry.
        let mut functions: Vec<Function> = Vec::with_capacity(entries.len());
        for (&entry, origins) in &entries {
            let mut seen = BTreeSet::new();
            let mut stack = vec![entry];
            while let Some(a) = stack.pop() {
                let Some(b) = block_index(&blocks, a) else { continue };
                if seen.insert(b as u32) {
                    stack.extend(blocks[b].succs.iter().copied());
                }
            }
            let fi = functions.len() as u32;
            for &b in &seen {
                blocks[b as usize].functions.push(fi);
            }
            functions.push(Function {
                entry,
                origins: origins.iter().copied().collect(),
                blocks: seen.into_iter().collect(),
                instructions: 0,
                bytes: 0,
                shared_blocks: 0,
                calls: Vec::new(),
                callers: Vec::new(),
                pushes: Vec::new(),
                dispatches: Vec::new(),
                context: Context::default(),
                lookup: None,
            });
        }

        // Per function: sizes, shared blocks, calls made, pushes and dispatches.
        let site_fn_blocks: BTreeMap<u16, usize> = map.table_sites.iter().filter_map(|t| block_holding(&blocks, t.site).map(|b| (t.site, b))).collect();
        for f in functions.iter_mut() {
            for &b in &f.blocks {
                let blk = &blocks[b as usize];
                f.instructions += blk.instructions;
                f.bytes += (blk.end - blk.start as u32) as usize;
                f.shared_blocks += blk.shared() as usize;
            }
        }
        for (ci, c) in calls.iter().enumerate() {
            if let Some(b) = block_holding(&blocks, c.site) {
                for &fi in &blocks[b].functions {
                    functions[fi as usize].calls.push(ci as u32);
                }
            }
        }
        for (ci, c) in calls.iter().enumerate() {
            if let Some(fi) = function_index(&functions, c.target) {
                functions[fi].callers.push(ci as u32);
            }
        }
        for ins in &instrs {
            if let Kind::Push { a: AOp::Imm(t) } = ins.kind {
                if let (Some(b), true) = (block_holding(&blocks, ins.addr), function_index(&functions, t).is_some()) {
                    for &fi in &blocks[b].functions.clone() {
                        functions[fi as usize].pushes.push(t);
                    }
                }
            }
        }
        for t in &map.table_sites {
            let Some(&b) = site_fn_blocks.get(&t.site) else { continue };
            let targets = &t.entries;
            for &fi in &blocks[b].functions.clone() {
                functions[fi as usize].dispatches.extend(targets.iter().copied());
            }
        }
        for f in functions.iter_mut() {
            f.pushes.sort_unstable();
            f.pushes.dedup();
            f.dispatches.sort_unstable();
            f.dispatches.dedup();
        }

        // Context: roots propagate along calls, pushes, dispatches and shared code (a function
        // whose blocks include another entry runs that entry's code).
        let mut edges: Vec<Vec<u32>> = vec![Vec::new(); functions.len()];
        for (fi, f) in functions.iter().enumerate() {
            let mut to: BTreeSet<u32> = BTreeSet::new();
            for &ci in &f.calls {
                if let Some(g) = function_index(&functions, calls[ci as usize].target) {
                    to.insert(g as u32);
                }
            }
            for &e in f.pushes.iter().chain(&f.dispatches) {
                if let Some(g) = function_index(&functions, e) {
                    to.insert(g as u32);
                }
            }
            for &b in &f.blocks {
                if let Some(g) = function_index(&functions, blocks[b as usize].start) {
                    to.insert(g as u32);
                }
            }
            to.remove(&(fi as u32));
            edges[fi] = to.into_iter().collect();
        }
        let mut seeds: Vec<(usize, Context)> = Vec::new();
        for (fi, f) in functions.iter().enumerate() {
            for o in &f.origins {
                match *o {
                    Origin::Reset => seeds.push((fi, Context::RESET)),
                    Origin::Vector(n) => seeds.push((fi, Context::vector(n))),
                    _ => {}
                }
            }
        }
        for (root, c) in seeds {
            let mut stack = vec![root];
            while let Some(fi) = stack.pop() {
                if functions[fi].context.0 & c.0 != 0 {
                    continue;
                }
                functions[fi].context.0 |= c.0;
                stack.extend(edges[fi].iter().map(|&g| g as usize));
            }
        }

        // Lookup routines: functions whose extent holds a lookup hook.
        let hooks = tables::find_hooks(bus);
        let roles = [
            (hooks.table.map(|h| h.pc), LookupRole::Table),
            (hooks.byte_fn.map(|h| h.entry), LookupRole::ByteFunction),
            (hooks.word_fn.map(|h| h.entry), LookupRole::WordFunction),
        ];
        for (pc, role) in roles {
            let Some(b) = pc.and_then(|a| block_holding(&blocks, a)) else { continue };
            for &fi in &blocks[b].functions.clone() {
                functions[fi as usize].lookup.get_or_insert(role);
            }
        }
        for c in calls.iter_mut() {
            c.lookup = function_index(&functions, c.target).and_then(|fi| functions[fi].lookup);
        }

        // Base registers.
        let mut uses: BTreeMap<u8, usize> = BTreeMap::new();
        let all_accesses: Vec<Vec<Access>> = instrs.iter().map(accesses).collect();
        for acc in &all_accesses {
            let regs: BTreeSet<u8> = acc.iter().filter_map(|x| if let Loc::Mem(a) = x.loc { index_reg(a) } else { None }).collect();
            for r in regs {
                *uses.entry(r).or_default() += 1;
            }
        }
        let init = init_registers(bus);
        // Direct writers of each register byte, except `ldw r,#k`, which is listed by value.
        let mut writes_byte = vec![0usize; 0x100];
        let mut ldw_imm: BTreeMap<u8, Vec<u16>> = BTreeMap::new();
        for (ins, acc) in instrs.iter().zip(&all_accesses) {
            if let Kind::Ld { kind: LdKind::Ldw, a: AOp::Imm(k), b } = ins.kind {
                ldw_imm.entry(b).or_default().push(k);
                continue;
            }
            for x in acc.iter().filter(|x| x.write) {
                let lo = match x.loc {
                    Loc::Reg(r) => r as u16,
                    // An absolute operand on the register file ([R0+f8]).
                    Loc::Mem(a) => match resolve(a, &BTreeMap::new()) {
                        Some((addr, _)) if addr < 0x100 => addr,
                        _ => continue,
                    },
                };
                for k in 0..x.size as u16 {
                    if let Some(c) = writes_byte.get_mut((lo + k) as usize) {
                        *c += 1;
                    }
                }
            }
        }
        let mut bases = Vec::new();
        let mut pointers = Vec::new();
        for (&reg, &n) in &uses {
            let direct = writes_byte[reg as usize] + writes_byte.get(reg as usize + 1).copied().unwrap_or(0);
            let imms = ldw_imm.get(&reg).map_or(&[][..], |v| v.as_slice());
            let value = init.and_then(|(a, b)| {
                let (va, vb) = (a[reg as usize], b[reg as usize]);
                (va == vb && vb != 0).then_some(vb)
            });
            match value {
                Some(v) if reg % 2 == 0 && direct == 0 && imms.iter().all(|&k| k == v) => bases.push(BaseReg { reg, value: v, uses: n, writers: imms.len() }),
                _ => pointers.push(Pointer { reg, uses: n, writers: direct + imms.len() }),
            }
        }
        let base_map: BTreeMap<u8, u16> = bases.iter().map(|b| (b.reg, b.value)).collect();

        // Cross-references.
        let mut xrefs = Vec::new();
        let mut unresolved = 0;
        for (ins, acc) in instrs.iter().zip(&all_accesses) {
            let from = ins.addr;
            let x = |to: u16, kind: XrefKind| Xref { to, from, kind, size: 0, signed: false, via_base: None };
            match ins.kind {
                Kind::Call { target } | Kind::Scall { target } => xrefs.push(x(target, XrefKind::Call)),
                Kind::Sjmp { target } | Kind::Jump { target } | Kind::Jcc { target, .. } | Kind::JBit { target, .. } | Kind::Djnz { target, .. } => xrefs.push(x(target, XrefKind::Jump)),
                Kind::Push { a: AOp::Imm(t) } if is_start(t as u32) => xrefs.push(x(t, XrefKind::Push)),
                Kind::Alu3 { op: AluOp::Add, size: Size::Word, a: AOp::Imm(k), b, .. } => {
                    if let Some(&v) = base_map.get(&b) {
                        xrefs.push(Xref { via_base: Some(b), ..x(v.wrapping_add(k), XrefKind::Addr) });
                    }
                }
                _ => {}
            }
            for a in acc {
                let kind = if a.write { XrefKind::Write } else { XrefKind::Read };
                let (to, via) = match a.loc {
                    // R0 is the zero register: reading it is a constant 0, writing it does nothing.
                    Loc::Reg(r) if r < 2 => continue,
                    Loc::Reg(r) => (r as u16, None),
                    Loc::Mem(m) => match resolve(m, &base_map) {
                        Some(t) => t,
                        None => {
                            unresolved += 1;
                            continue;
                        }
                    },
                };
                xrefs.push(Xref { to, from, kind, size: a.size, signed: a.signed, via_base: via });
            }
        }
        xrefs.sort();
        xrefs.dedup();
        let mut by_from: Vec<u32> = (0..xrefs.len() as u32).collect();
        by_from.sort_by_key(|&i| {
            let x = &xrefs[i as usize];
            (x.from, x.to, x.kind)
        });

        // The functions an instruction belongs to.
        let fns_of = |a: u16| -> Vec<u16> { block_holding(&blocks, a).map(|b| blocks[b].functions.iter().map(|&fi| functions[fi as usize].entry).collect()).unwrap_or_default() };

        // RAM inventory (everything below the ROM).
        let rom_start = bus.rom_start;
        let mut ram: BTreeMap<u16, RamVar> = BTreeMap::new();
        for x in xrefs.iter().filter(|x| x.to < rom_start && matches!(x.kind, XrefKind::Read | XrefKind::Write)) {
            let v = ram.entry(x.to).or_insert_with(|| RamVar { addr: x.to, widths: 0, reads: 0, writes: 0, signed_reads: 0, readers: Vec::new(), writers: Vec::new() });
            v.widths |= width_bit(x.size);
            let fns = fns_of(x.from);
            if x.kind == XrefKind::Write {
                v.writes += 1;
                v.writers.extend(fns);
            } else {
                v.reads += 1;
                v.signed_reads += x.signed as usize;
                v.readers.extend(fns);
            }
        }
        let ram: Vec<RamVar> = ram
            .into_values()
            .map(|mut v| {
                v.readers.sort_unstable();
                v.readers.dedup();
                v.writers.sort_unstable();
                v.writers.dedup();
                v
            })
            .collect();

        // Calibration reads: ROM data (not program) read through a resolved address. A byte
        // loaded into a register whose bits are then tested (in the same block, before another
        // write to it) is a flag.
        let mut cal: BTreeMap<u16, CalRead> = BTreeMap::new();
        for x in xrefs.iter().filter(|x| x.kind == XrefKind::Read && x.to >= rom_start && !map.is_program(x.to)) {
            let c = cal.entry(x.to).or_insert_with(|| CalRead { addr: x.to, kind: CalKind::Scalar, widths: 0, signed: false, bits: 0, sites: Vec::new() });
            c.widths |= width_bit(x.size);
            c.signed |= x.signed;
            c.sites.push(x.from);
        }
        for blk in &blocks {
            let (Some(i0), Some(i1)) = (idx(blk.start), instrs.partition_point(|i| (i.addr as u32) < blk.end).checked_sub(1)) else { continue };
            // register -> calibration byte it holds now
            let mut holds: BTreeMap<u8, u16> = BTreeMap::new();
            for i in i0..=i1 {
                let ins = &instrs[i];
                if let Kind::JBit { bit, reg, .. } = ins.kind {
                    if let Some(c) = holds.get(&reg).and_then(|a| cal.get_mut(a)) {
                        c.kind = CalKind::Flag;
                        c.bits |= 1 << bit;
                    }
                }
                let loaded = match ins.kind {
                    Kind::Ld { kind: LdKind::Ldb | LdKind::Ldzbw, a, b } => resolve(a, &base_map).map(|(t, _)| (b, t)),
                    _ => None,
                };
                for a in all_accesses[i].iter().filter(|a| a.write) {
                    if let Loc::Reg(r) = a.loc {
                        holds.retain(|&h, _| h < r || h >= r.saturating_add(a.size));
                    }
                }
                if let Some((reg, t)) = loaded {
                    if cal.contains_key(&t) {
                        holds.insert(reg, t);
                    }
                }
            }
        }
        let cal: Vec<CalRead> = cal
            .into_values()
            .map(|mut c| {
                c.sites.sort_unstable();
                c.sites.dedup();
                c
            })
            .collect();

        let stats = Stats {
            instructions: instrs.len(),
            blocks: blocks.len(),
            shared_blocks: blocks.iter().filter(|b| b.shared()).count(),
            functions: functions.len(),
            call_sites: calls.len(),
            lookup_call_sites: calls.iter().filter(|c| c.lookup.is_some()).count(),
            xrefs: xrefs.len(),
            unresolved,
            ram_vars: ram.len(),
            scalars: cal.iter().filter(|c| c.kind == CalKind::Scalar).count(),
            flags: cal.iter().filter(|c| c.kind == CalKind::Flag).count(),
            no_context: functions.iter().filter(|f| f.context.is_empty()).count(),
            orphan_blocks: blocks.iter().filter(|b| b.functions.is_empty()).count(),
        };
        Program { instrs, blocks, functions, calls, xrefs, by_from, bases, pointers, ram, cal, rom_start, stats }
    }

    /// What `ins` reads and writes ([`Operands`]).
    pub fn operands(&self, ins: &Instr) -> Operands {
        let bases: BTreeMap<u8, u16> = self.bases.iter().map(|b| (b.reg, b.value)).collect();
        let (mut reads, mut writes, mut unresolved) = (Vec::new(), Vec::new(), false);
        for a in accesses(ins) {
            let at = match a.loc {
                Loc::Reg(r) => Some(r as u16),
                Loc::Mem(op) => resolve(op, &bases).map(|(addr, _)| addr),
            };
            match at {
                Some(addr) => if a.write { writes.push((addr, a.size)) } else { reads.push((addr, a.size)) },
                None => unresolved = true,
            }
        }
        Operands { reads, writes, unresolved }
    }

    /// The instruction starting at `addr`.
    pub fn instr(&self, addr: u16) -> Option<&Instr> {
        self.instrs.binary_search_by_key(&addr, |i| i.addr).ok().map(|i| &self.instrs[i])
    }

    /// The block holding `addr` (an instruction start or any byte of one).
    pub fn block_at(&self, addr: u16) -> Option<&Block> {
        let b = self.blocks.partition_point(|b| b.start <= addr).checked_sub(1)?;
        let blk = &self.blocks[b];
        ((addr as u32) < blk.end).then_some(blk)
    }

    /// The function whose entry is `entry`.
    pub fn function(&self, entry: u16) -> Option<&Function> {
        self.functions.binary_search_by_key(&entry, |f| f.entry).ok().map(|i| &self.functions[i])
    }

    /// The functions whose extent holds `addr`, by entry.
    pub fn functions_at(&self, addr: u16) -> Vec<&Function> {
        self.block_at(addr).map(|b| b.functions.iter().map(|&fi| &self.functions[fi as usize]).collect()).unwrap_or_default()
    }

    /// The call site at `site`.
    pub fn call_at(&self, site: u16) -> Option<&CallSite> {
        self.calls.binary_search_by_key(&site, |c| c.site).ok().map(|i| &self.calls[i])
    }

    /// The call site a lookup's recorded return address belongs to: the call whose return (after
    /// its inline arguments, or right after the instruction) is `ret`.
    pub fn call_returning_to(&self, ret: u16) -> Option<&CallSite> {
        self.calls.iter().find(|c| c.return_to() == ret || c.site.wrapping_add(c.len as u16) == ret)
    }

    /// References to any address in `addr..addr + len`.
    pub fn xrefs_to(&self, addr: u16, len: u16) -> &[Xref] {
        let end = addr as u32 + len.max(1) as u32;
        let lo = self.xrefs.partition_point(|x| x.to < addr);
        let hi = self.xrefs.partition_point(|x| (x.to as u32) < end);
        &self.xrefs[lo..hi.max(lo)]
    }

    /// References made by the instruction at `from`.
    pub fn xrefs_from(&self, from: u16) -> Vec<&Xref> {
        let lo = self.by_from.partition_point(|&i| self.xrefs[i as usize].from < from);
        self.by_from[lo..].iter().map(|&i| &self.xrefs[i as usize]).take_while(|x| x.from == from).collect()
    }

    /// The base register `reg`, if it is one.
    pub fn base(&self, reg: u8) -> Option<&BaseReg> {
        self.bases.iter().find(|b| b.reg == reg)
    }
}

// ------------------------------------------------------------------------- responses
//
// The session's responses (`program`, `functions`, `function`, `xrefs`, `ram_vars`, `cal_reads`,
// `coverage`). `executed` is the session's count of executions per address since the load (empty
// when nothing ran).

use crate::session::{hex, Value};

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    Value::Map(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn hexes(v: impl IntoIterator<Item = u16>) -> Value {
    Value::List(v.into_iter().map(hex).collect())
}

/// A register as the listing writes it (`Rf8`).
fn reg_name(r: u8) -> Value {
    Value::Str(format!("R{r:02x}"))
}

fn widths(w: u8) -> Value {
    Value::List([(1, "byte"), (2, "word"), (4, "long")].into_iter().filter(|&(b, _)| w & b != 0).map(|(_, n)| n.into()).collect())
}

fn hits(executed: &[u32], a: u16) -> u32 {
    executed.get(a as usize).copied().unwrap_or(0)
}

impl Program {
    fn function_summary(&self, f: &Function, executed: &[u32]) -> Vec<(&'static str, Value)> {
        vec![
            ("entry", hex(f.entry)),
            ("origins", Value::List(f.origins.iter().map(|o| o.name().into()).collect())),
            ("context", f.context.names().into()),
            ("lookup", f.lookup.map(LookupRole::name).into()),
            ("instructions", f.instructions.into()),
            ("bytes", f.bytes.into()),
            ("blocks", f.blocks.len().into()),
            ("shared_blocks", f.shared_blocks.into()),
            ("calls", f.calls.len().into()),
            ("callers", f.callers.len().into()),
            ("entry_executed", hits(executed, f.entry).into()),
        ]
    }

    /// The `program` response: counts, base registers, lookup routines and roots.
    pub fn summary_value(&self) -> Value {
        let s = &self.stats;
        let role = |r: LookupRole| self.calls.iter().filter(|c| c.lookup == Some(r)).count();
        let lookup_routines: Vec<Value> = self.functions.iter().filter_map(|f| f.lookup.map(|r| obj(vec![("entry", hex(f.entry)), ("role", r.name().into())]))).collect();
        let roots: Vec<Value> = self
            .functions
            .iter()
            .flat_map(|f| f.origins.iter().filter(|o| matches!(o, Origin::Reset | Origin::Vector(_))).map(move |o| obj(vec![("entry", hex(f.entry)), ("origin", o.name().into())])))
            .collect();
        obj(vec![
            ("instructions", s.instructions.into()),
            ("blocks", s.blocks.into()),
            ("shared_blocks", s.shared_blocks.into()),
            ("functions", s.functions.into()),
            ("call_sites", s.call_sites.into()),
            (
                "lookup_call_sites",
                obj(vec![("table", role(LookupRole::Table).into()), ("byte_function", role(LookupRole::ByteFunction).into()), ("word_function", role(LookupRole::WordFunction).into())]),
            ),
            ("xrefs", s.xrefs.into()),
            ("unresolved", s.unresolved.into()),
            ("ram_vars", s.ram_vars.into()),
            ("scalars", s.scalars.into()),
            ("flags", s.flags.into()),
            ("no_context", s.no_context.into()),
            ("orphan_blocks", s.orphan_blocks.into()),
            ("roots", Value::List(roots)),
            ("lookup_routines", Value::List(lookup_routines)),
            (
                "bases",
                Value::List(self.bases.iter().map(|b| obj(vec![("reg", reg_name(b.reg)), ("value", hex(b.value)), ("uses", b.uses.into()), ("writers", b.writers.into())])).collect()),
            ),
            ("pointers", Value::List(self.pointers.iter().map(|p| reg_name(p.reg)).collect())),
        ])
    }

    /// The `functions` response: every function, by entry.
    pub fn functions_value(&self, executed: &[u32]) -> Value {
        let list: Vec<Value> = self.functions.iter().map(|f| obj(self.function_summary(f, executed))).collect();
        obj(vec![("count", list.len().into()), ("functions", Value::List(list))])
    }

    /// The `function` response for the function whose entry is `entry`.
    pub fn function_value(&self, entry: u16, executed: &[u32]) -> Result<Value, String> {
        let Some(f) = self.function(entry) else {
            let inside: Vec<String> = self.functions_at(entry).iter().map(|f| format!("0x{:04X}", f.entry)).collect();
            return Err(if inside.is_empty() {
                format!("0x{entry:04X} is not in any function the walk reached")
            } else {
                format!("0x{entry:04X} is not a function entry; it is inside {}", inside.join(", "))
            });
        };
        let mut v = self.function_summary(f, executed);
        let blocks: Vec<Value> = f
            .blocks
            .iter()
            .map(|&b| {
                let b = &self.blocks[b as usize];
                obj(vec![
                    ("start", hex(b.start)),
                    ("end", hex((b.end - 1) as u16)),
                    ("instructions", b.instructions.into()),
                    ("succs", hexes(b.succs.iter().copied())),
                    ("shared", b.shared().into()),
                    ("executed", hits(executed, b.start).into()),
                ])
            })
            .collect();
        let calls: Vec<Value> = f
            .calls
            .iter()
            .map(|&c| {
                let c = &self.calls[c as usize];
                obj(vec![
                    ("site", hex(c.site)),
                    ("target", hex(c.target)),
                    ("args", c.args.into()),
                    ("abandons", c.abandons.into()),
                    ("reached", c.reached.into()),
                    ("lookup", c.lookup.map(LookupRole::name).into()),
                    ("executed", hits(executed, c.site).into()),
                ])
            })
            .collect();
        let callers: Vec<Value> = f
            .callers
            .iter()
            .map(|&c| {
                let c = &self.calls[c as usize];
                obj(vec![("site", hex(c.site)), ("functions", hexes(self.functions_at(c.site).iter().map(|g| g.entry)))])
            })
            .collect();
        // The memory its own instructions read and write (resolved addresses only).
        let (mut ram_r, mut ram_w, mut cal_r) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for &b in &f.blocks {
            let b = &self.blocks[b as usize];
            let lo = self.instrs.partition_point(|i| i.addr < b.start);
            for i in self.instrs[lo..].iter().take_while(|i| (i.addr as u32) < b.end) {
                for x in self.xrefs_from(i.addr) {
                    let set = match x.kind {
                        XrefKind::Read if x.to < self.rom_start => &mut ram_r,
                        XrefKind::Write if x.to < self.rom_start => &mut ram_w,
                        XrefKind::Read => &mut cal_r,
                        _ => continue,
                    };
                    set.insert(x.to);
                }
            }
        }
        v.extend([
            ("block_list", Value::List(blocks)),
            ("call_list", Value::List(calls)),
            ("caller_list", Value::List(callers)),
            ("pushes", hexes(f.pushes.iter().copied())),
            ("dispatches", hexes(f.dispatches.iter().copied())),
            ("ram_reads", hexes(ram_r)),
            ("ram_writes", hexes(ram_w)),
            ("cal_reads", hexes(cal_r)),
        ]);
        Ok(obj(v))
    }

    fn xref_value(&self, x: &Xref, to_side: bool) -> Value {
        let mut v = vec![if to_side { ("from", hex(x.from)) } else { ("to", hex(x.to)) }, ("kind", x.kind.name().into())];
        if matches!(x.kind, XrefKind::Read | XrefKind::Write) {
            v.push(("size", x.size.into()));
            v.push(("signed", x.signed.into()));
        }
        v.push(("via_base", x.via_base.map(reg_name).into()));
        if to_side {
            v.push(("functions", hexes(self.functions_at(x.from).iter().map(|f| f.entry))));
        }
        obj(v)
    }

    /// The `xrefs` response: references to `addr..addr + len`, and those the instruction at
    /// `addr` makes.
    pub fn xrefs_value(&self, addr: u16, len: u16) -> Value {
        let to: Vec<Value> = self.xrefs_to(addr, len).iter().map(|x| self.xref_value(x, true)).collect();
        let from: Vec<Value> = self.xrefs_from(addr).into_iter().map(|x| self.xref_value(x, false)).collect();
        obj(vec![
            ("addr", hex(addr)),
            ("len", len.max(1).into()),
            ("instruction", self.instr(addr).map(|i| i.to_string()).into()),
            ("functions", hexes(self.functions_at(addr).iter().map(|f| f.entry))),
            ("count", to.len().into()),
            ("to", Value::List(to)),
            ("from", Value::List(from)),
        ])
    }

    /// The `ram_vars` response.
    pub fn ram_value(&self) -> Value {
        let list: Vec<Value> = self
            .ram
            .iter()
            .map(|v| {
                obj(vec![
                    ("addr", hex(v.addr)),
                    ("widths", widths(v.widths)),
                    ("reads", v.reads.into()),
                    ("writes", v.writes.into()),
                    ("signed_reads", v.signed_reads.into()),
                    ("readers", hexes(v.readers.iter().copied())),
                    ("writers", hexes(v.writers.iter().copied())),
                ])
            })
            .collect();
        obj(vec![("count", list.len().into()), ("vars", Value::List(list))])
    }

    /// The `cal_reads` response.
    pub fn cal_value(&self) -> Value {
        let list: Vec<Value> = self
            .cal
            .iter()
            .map(|c| {
                obj(vec![
                    ("addr", hex(c.addr)),
                    ("kind", (if c.kind == CalKind::Flag { "flag" } else { "scalar" }).into()),
                    ("widths", widths(c.widths)),
                    ("signed", c.signed.into()),
                    ("bits", if c.kind == CalKind::Flag { Value::List((0..8u8).filter(|b| c.bits >> b & 1 == 1).map(Value::from).collect()) } else { Value::Null }),
                    ("sites", hexes(c.sites.iter().copied())),
                ])
            })
            .collect();
        obj(vec![("count", list.len().into()), ("reads", Value::List(list))])
    }

    /// The `coverage` response: how much of the program the runs since the load executed.
    pub fn coverage_value(&self, executed: &[u32], details: bool) -> Value {
        let part = |reached: usize, total: usize| obj(vec![("reached", reached.into()), ("total", total.into())]);
        let ran = |a: u16| hits(executed, a) > 0;
        let lookups: Vec<&CallSite> = self.calls.iter().filter(|c| c.lookup.is_some()).collect();
        // Executed addresses the walk did not reach as instruction starts: code the static walk
        // misses (or data run as code).
        let outside: Vec<u16> = (0..executed.len()).filter(|&a| executed[a] > 0 && a >= self.rom_start as usize && self.instr(a as u16).is_none()).map(|a| a as u16).collect();
        let mut v = vec![
            ("instructions", part(self.instrs.iter().filter(|i| ran(i.addr)).count(), self.instrs.len())),
            ("blocks", part(self.blocks.iter().filter(|b| ran(b.start)).count(), self.blocks.len())),
            ("functions", part(self.functions.iter().filter(|f| ran(f.entry)).count(), self.functions.len())),
            ("lookup_call_sites", part(lookups.iter().filter(|c| ran(c.site)).count(), lookups.len())),
            ("executed_outside_walk", outside.len().into()),
        ];
        if details {
            v.push(("unreached_functions", hexes(self.functions.iter().filter(|f| !ran(f.entry)).map(|f| f.entry))));
            v.push(("unreached_lookup_calls", hexes(lookups.iter().filter(|c| !ran(c.site)).map(|c| c.site))));
            v.push(("outside_walk", hexes(outside)));
        }
        obj(v)
    }
}

/// The block starting at `a`.
fn block_index(blocks: &[Block], a: u16) -> Option<usize> {
    blocks.binary_search_by_key(&a, |b| b.start).ok()
}

/// The block holding byte `a`.
fn block_holding(blocks: &[Block], a: u16) -> Option<usize> {
    let b = blocks.partition_point(|b| b.start <= a).checked_sub(1)?;
    ((a as u32) < blocks[b].end).then_some(b)
}

/// The function whose entry is `e`.
fn function_index(functions: &[Function], e: u16) -> Option<usize> {
    functions.binary_search_by_key(&e, |f| f.entry).ok()
}

/// The register file (0x00-0xFF) after `INIT_CHECK` and after `INIT_STEPS` instructions from
/// reset, in a sandbox like the identity walk's: RAM cleared, a fresh peripheral set, the
/// watchdog off and interrupts held off. `None` if the run stops at an illegal opcode first.
fn init_registers(bus: &Bus) -> Option<([u16; 0x100], [u16; 0x100])> {
    let mut b = bus.clone();
    b.periph = crate::periph::Periph::new();
    for x in b.mem[..bus.rom_start as usize].iter_mut() {
        *x = 0;
    }
    b.input_ports.clear();
    b.periph.watchdog_enabled = false;
    b.periph.irq_blocked = true;
    let mut cpu = Cpu::new(b);
    cpu.reset();
    let regs = |c: &Cpu| {
        let mut r = [0u16; 0x100];
        for (a, v) in r.iter_mut().enumerate().step_by(2) {
            *v = c.bus.peek16(a as u16);
        }
        r
    };
    let mut first = None;
    for n in 0..INIT_STEPS {
        if n == INIT_CHECK {
            first = Some(regs(&cpu));
        }
        if let Event::Illegal { .. } = cpu.step() {
            return None;
        }
    }
    Some((first?, regs(&cpu)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity;

    /// A small 8061 program at 0x2000:
    /// 2000: ldw R10,#1f0       ; the stack pointer
    /// 2004: ldw R30,#2100      ; a base register (never written again)
    /// 2008: call 2020
    /// 200b: sjmp 200b          ; the background loop
    /// 2020: ldb R34,[R30+5]    ; a calibration byte at 0x2105
    /// 2024: jb B3,R34,202a     ; a flag
    /// 2027: stb R34,[R0+180]   ; RAM 0x0180
    /// 202a: ret
    fn image() -> Bus {
        // Unused bytes are a non-repeating pattern: the walk does not follow a call into fill.
        let mut x = 1u32;
        let mut rom: Vec<u8> = (0..0x8000)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (x >> 16) as u8
            })
            .collect();
        let code: &[(u16, &[u8])] = &[
            (0x2000, &[0xA1, 0xF0, 0x01, 0x10]),
            (0x2004, &[0xA1, 0x00, 0x21, 0x30]),
            (0x2008, &[0xEF, 0x15, 0x00]),
            (0x200B, &[0x27, 0xFE]),
            (0x2020, &[0xB3, 0x30, 0x05, 0x34]),
            (0x2024, &[0x3B, 0x34, 0x05]),
            (0x2027, &[0xC7, 0x01, 0x80, 0x01, 0x34]),
            (0x202C, &[0xF0]),
        ];
        for (a, b) in code {
            let o = (*a - 0x2000) as usize;
            rom[o..o + b.len()].copy_from_slice(b);
        }
        for n in 0..8 {
            // Every vector at the background loop (reached code).
            rom[0x10 + 2 * n] = 0x0B;
            rom[0x11 + 2 * n] = 0x20;
        }
        rom[0x105] = 0x42;
        let mut bus = Bus::new();
        bus.load_rom(&rom).unwrap();
        bus
    }

    #[test]
    fn a_small_program() {
        let bus = image();
        for a in [0x2000u16, 0x2004, 0x2008, 0x200B, 0x2020, 0x2024, 0x2027, 0x202C] {
            let i = decode(a, |x| bus.peek8(x));
            assert!(!matches!(i.kind, Kind::Illegal(_)), "{a:04x}: {i}");
        }
        let map = identity::code_map(&bus);
        let p = Program::build(&bus, &map);
        let entries: Vec<u16> = p.functions.iter().map(|f| f.entry).collect();
        assert_eq!(entries, vec![0x2000, 0x200B, 0x2020]);
        let main = p.function(0x2000).unwrap();
        assert_eq!(main.origins, vec![Origin::Reset]);
        assert_eq!(main.calls.len(), 1);
        // The reset function runs into the background loop, which the vectors also enter.
        assert!(p.block_at(0x200B).unwrap().shared());
        let sub = p.function(0x2020).unwrap();
        assert_eq!(sub.callers.len(), 1);
        assert!(sub.context.has_reset() && sub.context.vectors().count() == 0);
        assert_eq!(p.function(0x200B).unwrap().context.vectors().count(), 8);
        assert_eq!(p.bases, vec![BaseReg { reg: 0x30, value: 0x2100, uses: 1, writers: 1 }]);
        // The flag at 0x2105, bit 3, and the RAM store.
        assert_eq!(p.cal.len(), 1);
        assert_eq!((p.cal[0].addr, p.cal[0].kind, p.cal[0].bits), (0x2105, CalKind::Flag, 1 << 3));
        let w: Vec<_> = p.xrefs_to(0x180, 1).iter().map(|x| (x.from, x.kind, x.size)).collect();
        assert_eq!(w, vec![(0x2027, XrefKind::Write, 1)]);
        let r: Vec<_> = p.xrefs_to(0x2105, 1).iter().map(|x| (x.from, x.kind, x.via_base)).collect();
        assert_eq!(r, vec![(0x2020, XrefKind::Read, Some(0x30))]);
        assert!(p.xrefs_from(0x2008).iter().any(|x| x.kind == XrefKind::Call && x.to == 0x2020));
        assert_eq!(p.ram.iter().find(|v| v.addr == 0x180).map(|v| v.writers.clone()), Some(vec![0x2020]));
        assert_eq!(p.stats.no_context, 0);
    }

    #[test]
    fn accesses_follow_the_instruction_widths() {
        let bus = image();
        let i = decode(0x2020, |x| bus.peek8(x));
        let acc = accesses(&i);
        assert_eq!(acc[0], Access { loc: Loc::Reg(0x30), size: 2, write: false, signed: false });
        assert_eq!(acc[1], Access { loc: Loc::Mem(AOp::ShortIdx(0x30, 5)), size: 1, write: false, signed: false });
        assert_eq!(acc[2], Access { loc: Loc::Reg(0x34), size: 1, write: true, signed: false });
    }
}
