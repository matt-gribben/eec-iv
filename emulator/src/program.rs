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
//! **8061 and 8065.** On an 8065 image the code is in up to four banks, and the database takes it
//! from the banked walk ([`crate::identity65`]). A code location is then (bank, address)
//! ([`Loc`]): branches, jumps and calls with a ROMBANK prefix go to that bank, and the rest stay
//! in their own. The roots are the reset address 8:2000 and the 40 interrupt vectors of every
//! bank. A memory operand below 0x2000 (registers, SFRs, RAM, device windows) is not banked.
//! Above it, the access goes to the prefix bank if the instruction has one, and else to the data
//! bank. The data bank is the low nibble of SFR 0x11 after a sandbox run of the reset path, the
//! same run that gives the base registers, so it is INFERENCE in the same way (key-census.md
//! §3.3). The 8065's jump tables (routine pointers in record lists) are not followed by its walk,
//! so it has no table entries.
//!
//! Every output is in address order, so the same image gives the same database.

use std::collections::{BTreeMap, BTreeSet};

use crate::addr::Addr;
use crate::bus::Bus;
use crate::cpu::{Cpu, Event};
use crate::decode::{decode, AOp, AluOp, Instr, Kind, LdKind, ShiftCount, Size, UnOp};
use crate::identity::CodeMap;
use crate::tables;

/// Interrupt vector cells: 0x2010-0x201F (eight words) on an 8061, 0x2010-0x205F (forty words,
/// in every bank) on an 8065.
const VECTOR_BASE: u16 = 0x2010;
const VECTORS: usize = 8;
const VECTORS_8065: usize = 40;
/// Where an 8065's code and banked data begin; below it nothing is banked.
const BANKED_FROM: u16 = 0x2000;

/// A code or data location: the address in the low 16 bits and, on an 8065 image, the bank in
/// bits 16-19 (bank 0 for the unbanked space below 0x2000). On an 8061 image it is the address.
/// [`Program::addr`] gives it as an [`Addr`].
pub type Loc = u32;

/// The location of `addr` in `bank` (`None`: the plain space).
pub fn loc_of(bank: Option<u8>, addr: u16) -> Loc {
    ((bank.unwrap_or(0) as u32) << 16) | addr as u32
}

/// The 16-bit address of a location.
pub fn addr_of(l: Loc) -> u16 {
    l as u16
}

/// The bank bits of a location (0 on an 8061).
pub fn bank_of(l: Loc) -> u8 {
    (l >> 16) as u8
}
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

/// Roots that reach a function: indices into [`Program::roots`] (the reset path first, then
/// each interrupt vector whose entry is reached code).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Context(pub BTreeSet<u16>);

impl Context {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn contains(&self, root: u16) -> bool {
        self.0.contains(&root)
    }
}

/// A root of the program: the reset address or an interrupt vector's entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Root {
    pub entry: Loc,
    pub origin: Origin,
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
    pub start: Loc,
    /// The location after its last instruction.
    pub end: Loc,
    pub instructions: usize,
    /// Starts of the blocks control can go to next (calls not followed).
    pub succs: Vec<Loc>,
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
    pub entry: Loc,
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
    pub pushes: Vec<Loc>,
    pub dispatches: Vec<Loc>,
    pub context: Context,
    pub lookup: Option<LookupRole>,
}

/// Call-graph edges at a function ([`Program::neighbours`]): (the other function's entry or the
/// target, the call site).
pub type Edges = Vec<(Loc, Loc)>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallSite {
    pub site: Loc,
    pub target: Loc,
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
    /// The location a normal return comes back to (after any inline arguments).
    pub fn return_to(&self) -> Loc {
        self.site + self.len as Loc + self.args as Loc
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
    pub to: Loc,
    pub from: Loc,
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
    pub readers: Vec<Loc>,
    pub writers: Vec<Loc>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CalKind {
    Scalar,
    Flag,
}

/// A calibration (ROM data) address the code reads through a resolved address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalRead {
    pub addr: Loc,
    pub kind: CalKind,
    /// Access widths seen (as [`RamVar::widths`]).
    pub widths: u8,
    pub signed: bool,
    /// For a flag: the bits tested (bit n set when some `jb`/`jnb` tests bit n).
    pub bits: u8,
    /// Reading instructions.
    pub sites: Vec<Loc>,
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
    /// (location, bytes) of the registers and the memory operands the base registers resolve.
    pub reads: Vec<(Loc, u8)>,
    pub writes: Vec<(Loc, u8)>,
    /// It touches memory the base registers do not resolve (an index register whose value
    /// changes at run time).
    pub unresolved: bool,
}

/// The program database of one image.
#[derive(Clone, Debug)]
pub struct Program {
    /// An 8065 image: locations carry a bank ([`Loc`]).
    pub banked: bool,
    /// Static register references assume RB=0, using the loaded machine's A0 rule.
    word_direct: Option<crate::bus65::WordDirectA0>,
    /// Every reached instruction, by location, and the location of each.
    pub instrs: Vec<Instr>,
    pub locs: Vec<Loc>,
    /// The reset address and the interrupt vectors' entries ([`Context`] indexes them).
    pub roots: Vec<Root>,
    /// An 8065's data bank after start-up (INFERENCE: the sandbox run of the reset path).
    pub data_bank: Option<u8>,
    /// Jump-table cells that hold the location of reached code (two bytes each, by first byte),
    /// ascending: the 8061 walk's table cells, or the cells of the 8065 wide walk's tables.
    pub jump_cells: Vec<Loc>,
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
enum Place {
    /// A register-file address (0x00-0xFF).
    Reg(u8),
    /// A direct word in the other half of the 8065 RAM register pair.
    Upper(u16),
    /// Memory through the A operand's addressing mode.
    Mem(AOp),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Access {
    loc: Place,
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
    let r = |reg: u8, size: u8| Access { loc: Place::Reg(reg), size, write: false, signed: false };
    let w = |reg: u8, size: u8| Access { loc: Place::Reg(reg), size, write: true, signed: false };
    // The A operand read (or written, for st/pop) with `size` bytes.
    let a_op = |v: &mut Vec<Access>, a: AOp, size: u8, write: bool, signed: bool| match a {
        AOp::Imm(_) => {}
        AOp::Direct(reg) => v.push(Access { loc: Place::Reg(reg), size, write, signed }),
        AOp::Indirect(x) | AOp::ShortIdx(x, _) | AOp::LongIdx(x, _) => {
            v.push(r(x, 2));
            v.push(Access { loc: Place::Mem(a), size, write, signed });
        }
        AOp::IndirectInc(x) => {
            v.push(r(x, 2));
            v.push(w(x, 2));
            v.push(Access { loc: Place::Mem(a), size, write, signed });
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

/// Apply the machine's direct-register rule once for both the index and slices.
/// The walk assumes RAM bank 0. Pointer operands already carry even registers;
/// byte operands (including odd registers) must not follow the word rule.
fn mapped_accesses(ins: &Instr, mode: Option<crate::bus65::WordDirectA0>) -> Vec<Access> {
    let mut acc = accesses(ins);
    let Some(mode) = mode else { return acc };
    for i in 0..acc.len() {
        let a = acc[i];
        let Place::Reg(r) = a.loc else { continue };
        if a.size < 2 || r & 1 == 0 {
            continue;
        }
        let addr = mode.address(0, r);
        if addr >= 0x100 {
            acc[i].loc = Place::Upper(addr);
        } else if addr & 1 == 0 {
            acc[i].loc = Place::Reg(addr as u8);
        } else {
            // Ignored A0, odd SFR: one byte per word, not two consecutive bytes.
            acc[i].size = 1;
            if a.size == 4 {
                acc.push(Access { loc: Place::Reg(r + 2), size: 1, ..a });
            }
        }
    }
    acc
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
    succs: Vec<Loc>,
    /// The instruction ends its block (a branch, jump, return, skip or a call that does not come
    /// straight back).
    ends: bool,
}

/// A jump-table site the 8061 walk scanned, in locations.
struct Dispatch {
    site: Loc,
    entries: Vec<Loc>,
}

/// What the database is built from: the walk of either processor, in locations.
struct Walked {
    banked: bool,
    /// The size of the location space (0x10000, or 16 banks of it).
    space: usize,
    /// Reached instructions by location.
    instrs: Vec<Instr>,
    locs: Vec<Loc>,
    start: Vec<bool>,
    args: BTreeMap<Loc, u8>,
    abandons: BTreeSet<Loc>,
    /// Pushed and jump-table entries the walk accepted.
    pushed: Vec<Loc>,
    tables: Vec<Loc>,
    dispatches: Vec<Dispatch>,
    roots: Vec<Root>,
    jump_cells: Vec<Loc>,
}

impl Walked {
    fn from_8061(bus: &Bus, map: &CodeMap) -> Walked {
        let peek = |a: u16| bus.peek8(a);
        let instrs: Vec<Instr> = map.starts().map(|a| decode(a, peek)).collect();
        let locs: Vec<Loc> = instrs.iter().map(|i| i.addr as Loc).collect();
        let mut start = vec![false; 0x10000];
        for &l in &locs {
            start[l as usize] = true;
        }
        let mut roots = Vec::new();
        if start[RESET as usize] {
            roots.push(Root { entry: RESET as Loc, origin: Origin::Reset });
        }
        for n in 0..VECTORS as u8 {
            let v = bus.peek16(VECTOR_BASE + 2 * n as u16);
            if start[v as usize] {
                roots.push(Root { entry: v as Loc, origin: Origin::Vector(n) });
            }
        }
        Walked {
            banked: false,
            space: 0x10000,
            instrs,
            locs,
            start,
            args: map.arg_sites.iter().map(|&(a, n)| (a as Loc, n)).collect(),
            abandons: map.abandoning.iter().map(|&a| a as Loc).collect(),
            pushed: map.pushed_entries.iter().map(|&a| a as Loc).collect(),
            tables: map.table_entries.iter().chain(map.table_cells.iter().map(|(_, e)| e)).map(|&a| a as Loc).collect(),
            dispatches: map.table_sites.iter().map(|t| Dispatch { site: t.site as Loc, entries: t.entries.iter().map(|&e| e as Loc).collect() }).collect(),
            roots,
            jump_cells: map.table_cells.iter().map(|&(c, _)| c as Loc).collect(),
        }
    }

    fn from_8065(bus: &Bus, w: &crate::identity65::Walk65) -> Walked {
        let mut instrs = Vec::with_capacity(w.starts.len());
        let mut locs = Vec::with_capacity(w.starts.len());
        let mut start = vec![false; 0x10_0000];
        for &(b, a) in w.starts.keys() {
            let l = loc_of(Some(b), a);
            instrs.push(crate::identity65::instr(bus, b, a));
            locs.push(l);
            start[l as usize] = true;
        }
        let boot = crate::image::BOOT_BANK;
        let mut roots = Vec::new();
        let reset = loc_of(Some(boot), RESET);
        if start[reset as usize] {
            roots.push(Root { entry: reset, origin: Origin::Reset });
        }
        for &b in &w.banks {
            for n in 0..VECTORS_8065 as u8 {
                let cell = VECTOR_BASE + 2 * n as u16;
                let v = u16::from_le_bytes([bus.rom65(b, cell), bus.rom65(b, cell + 1)]);
                let l = loc_of(Some(b), v);
                if start[l as usize] {
                    roots.push(Root { entry: l, origin: Origin::Vector(n) });
                }
            }
        }
        Walked {
            banked: true,
            space: 0x10_0000,
            instrs,
            locs,
            start,
            args: w.arg_sites.iter().map(|&(at, n)| (loc_of(at.bank, at.addr), n)).collect(),
            abandons: w.abandoning.iter().map(|&(b, a)| loc_of(Some(b), a)).collect(),
            pushed: w.pushed_entries.iter().map(|&(b, a)| loc_of(Some(b), a)).collect(),
            tables: w.table_sites.iter().flat_map(|t| t.entries.iter()).map(|&(b, a)| loc_of(Some(b), a)).collect(),
            dispatches: w.table_sites.iter().map(|t| Dispatch { site: loc_of(Some(t.site.0), t.site.1), entries: t.entries.iter().map(|&(b, a)| loc_of(Some(b), a)).collect() }).collect(),
            roots,
            jump_cells: {
                let mut c: Vec<Loc> = w.table_sites.iter().flat_map(|t| t.cells.iter().map(move |&a| loc_of(Some(t.base.0), a))).collect();
                c.sort_unstable();
                c.dedup();
                c
            },
        }
    }

    fn is_start(&self, l: Loc) -> bool {
        self.start.get(l as usize).copied().unwrap_or(false)
    }

    /// Where a branch, jump or call in `ins` at `at` goes: the ROMBANK prefix's bank on an 8065,
    /// else its own.
    fn target(&self, ins: &Instr, at: Loc, target: u16) -> Loc {
        if self.banked {
            loc_of(Some(ins.rombank.unwrap_or(bank_of(at))), target)
        } else {
            target as Loc
        }
    }

    /// The address `addr` in the bank of `at` (an address pushed as a constant: a return to code
    /// in the same bank).
    fn local(&self, at: Loc, addr: u16) -> Loc {
        loc_of(self.banked.then_some(bank_of(at)), addr)
    }

    /// The location of the data address `addr` an operand of `ins` at `at` reaches: unbanked
    /// below 0x2000 (and always on an 8061), else in the prefix bank or the data bank.
    fn data(&self, ins: &Instr, addr: u16, data_bank: Option<u8>) -> Loc {
        if self.banked && addr >= BANKED_FROM {
            loc_of(Some(ins.rombank.or(data_bank).unwrap_or(crate::image::BOOT_BANK)), addr)
        } else {
            addr as Loc
        }
    }
}

impl Program {
    /// Builds the database of the image on `bus` from its code map: the 8061 walk, or an 8065
    /// image's banked walk ([`CodeMap::banked`]).
    pub fn build(bus: &Bus, map: &CodeMap) -> Program {
        let init = init_state(bus);
        let data_bank = init.as_ref().and_then(|i| i.data_bank);
        // An 8065's code: the banked walk widened by jump tables (`identity65::walk_wide`), which
        // reaches the code a task table dispatches; the key keeps the narrower walk.
        let wide = map.banked.as_ref().map(|_| crate::identity65::walk_wide(bus, data_bank));
        let w = match &wide {
            Some(w65) => Walked::from_8065(bus, w65),
            None => Walked::from_8061(bus, map),
        };
        let is_program = |l: Loc| match &wide {
            Some(w65) => w65.is_program(bank_of(l), addr_of(l)),
            None => map.is_program(addr_of(l)),
        };
        let instrs = &w.instrs;
        let locs = &w.locs;

        // Flow of each instruction.
        let flow = |ins: &Instr, at: Loc| -> Flow {
            let next = at + ins.len as Loc;
            let keep = |v: Vec<Loc>| v.into_iter().filter(|&a| w.is_start(a)).collect::<Vec<Loc>>();
            match ins.kind {
                Kind::Sjmp { target } | Kind::Jump { target } => Flow { succs: keep(vec![w.target(ins, at, target)]), ends: true },
                Kind::Jcc { target, .. } | Kind::JBit { target, .. } | Kind::Djnz { target, .. } => Flow { succs: keep(vec![w.target(ins, at, target), next]), ends: true },
                Kind::Skip => Flow { succs: keep(vec![at + 2]), ends: true },
                Kind::Ret | Kind::Reti | Kind::Retei | Kind::Illegal(_) => Flow { succs: vec![], ends: true },
                Kind::Call { .. } | Kind::Scall { .. } => {
                    if w.abandons.contains(&at) {
                        Flow { succs: vec![], ends: true }
                    } else {
                        let n = w.args.get(&at).copied().unwrap_or(0);
                        Flow { succs: keep(vec![next + n as Loc]), ends: n > 0 }
                    }
                }
                _ => Flow { succs: keep(vec![next]), ends: false },
            }
        };
        let flows: Vec<Flow> = instrs.iter().zip(locs).map(|(i, &l)| flow(i, l)).collect();
        let idx = |a: Loc| locs.binary_search(&a).ok();

        // Entries and their origins.
        let mut entries: BTreeMap<Loc, BTreeSet<Origin>> = BTreeMap::new();
        for r in &w.roots {
            entries.entry(r.entry).or_default().insert(r.origin);
        }
        let mut calls = Vec::new();
        for (ins, &at) in instrs.iter().zip(locs) {
            match ins.kind {
                Kind::Call { target } | Kind::Scall { target } => {
                    let t = w.target(ins, at, target);
                    let reached = w.is_start(t);
                    if reached {
                        entries.entry(t).or_default().insert(Origin::Call);
                    }
                    calls.push(CallSite {
                        site: at,
                        target: t,
                        len: ins.len,
                        args: w.args.get(&at).copied().unwrap_or(0),
                        abandons: w.abandons.contains(&at),
                        reached,
                        lookup: None,
                    });
                }
                Kind::Push { a: AOp::Imm(t) } => {
                    let t = w.local(at, t);
                    if w.is_start(t) {
                        entries.entry(t).or_default().insert(Origin::Pushed);
                    }
                }
                _ => {}
            }
        }
        for &e in &w.pushed {
            entries.entry(e).or_default().insert(Origin::Pushed);
        }
        for &e in &w.tables {
            entries.entry(e).or_default().insert(Origin::Table);
        }

        // Leaders: entries, every successor of an instruction that ends a block, and every
        // instruction not reached by falling through from exactly one instruction before it (a
        // signed multiply and its unsigned form one byte in both fall into the next one).
        let mut leader = vec![false; w.space];
        for &e in entries.keys() {
            leader[e as usize] = true;
        }
        let mut continues = vec![0u8; w.space];
        for ((ins, f), &at) in instrs.iter().zip(&flows).zip(locs) {
            if f.ends {
                for &s in &f.succs {
                    leader[s as usize] = true;
                }
            } else if let Some(&s) = f.succs.first() {
                continues[s as usize] = continues[s as usize].saturating_add(1);
            }
            if let Kind::Jcc { target, .. } | Kind::JBit { target, .. } | Kind::Djnz { target, .. } | Kind::Sjmp { target } | Kind::Jump { target } = ins.kind {
                let t = w.target(ins, at, target);
                if w.is_start(t) {
                    leader[t as usize] = true;
                }
            }
        }
        for &at in locs {
            if continues[at as usize] != 1 {
                leader[at as usize] = true;
            }
        }

        // Blocks: from each leader along the fall-through chain.
        let mut blocks: Vec<Block> = Vec::new();
        for (i, &at) in locs.iter().enumerate() {
            if !leader[at as usize] {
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
            blocks.push(Block { start: at, end: locs[j] + instrs[j].len as Loc, instructions: n, succs: flows[j].succs.clone(), functions: Vec::new() });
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
        let site_fn_blocks: BTreeMap<Loc, usize> = w.dispatches.iter().filter_map(|t| block_holding(&blocks, t.site).map(|b| (t.site, b))).collect();
        for f in functions.iter_mut() {
            for &b in &f.blocks {
                let blk = &blocks[b as usize];
                f.instructions += blk.instructions;
                f.bytes += (blk.end - blk.start) as usize;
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
        for (ins, &at) in instrs.iter().zip(locs) {
            if let Kind::Push { a: AOp::Imm(t) } = ins.kind {
                let t = w.local(at, t);
                if let (Some(b), true) = (block_holding(&blocks, at), function_index(&functions, t).is_some()) {
                    for &fi in &blocks[b].functions.clone() {
                        functions[fi as usize].pushes.push(t);
                    }
                }
            }
        }
        for t in &w.dispatches {
            let Some(&b) = site_fn_blocks.get(&t.site) else { continue };
            for &fi in &blocks[b].functions.clone() {
                functions[fi as usize].dispatches.extend(t.entries.iter().copied());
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
        for (ri, r) in w.roots.iter().enumerate() {
            let Some(root) = function_index(&functions, r.entry) else { continue };
            let mut stack = vec![root];
            while let Some(fi) = stack.pop() {
                if !functions[fi].context.0.insert(ri as u16) {
                    continue;
                }
                stack.extend(edges[fi].iter().map(|&g| g as usize));
            }
        }

        // Lookup routines: functions whose extent holds a lookup hook.
        let hooks = tables::find_hooks(bus);
        let hook_loc = |bank: u8, pc: u16| loc_of(w.banked.then_some(bank), pc);
        let roles = [
            (hooks.table.map(|h| hook_loc(h.bank, h.pc)), LookupRole::Table),
            (hooks.byte_fn.map(|h| hook_loc(h.bank, h.entry)), LookupRole::ByteFunction),
            (hooks.word_fn.map(|h| hook_loc(h.bank, h.entry)), LookupRole::WordFunction),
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

        // Base registers, and an 8065's data bank.
        let mut uses: BTreeMap<u8, usize> = BTreeMap::new();
        let word_direct = bus.x65.as_deref().map(|x| x.word_direct_a0);
        let all_accesses: Vec<Vec<Access>> = instrs.iter().map(|ins| mapped_accesses(ins, word_direct)).collect();
        for acc in &all_accesses {
            let regs: BTreeSet<u8> = acc.iter().filter_map(|x| if let Place::Mem(a) = x.loc { index_reg(a) } else { None }).collect();
            for r in regs {
                *uses.entry(r).or_default() += 1;
            }
        }
        // Direct writers of each register byte, except `ldw r,#k`, which is listed by value.
        let mut writes_byte = vec![0usize; 0x100];
        let mut ldw_imm: BTreeMap<u8, Vec<u16>> = BTreeMap::new();
        for (ins, acc) in instrs.iter().zip(&all_accesses) {
            if let Kind::Ld { kind: LdKind::Ldw, a: AOp::Imm(k), b } = ins.kind {
                if !w.banked || b & 1 == 0 {
                    ldw_imm.entry(b).or_default().push(k);
                    continue;
                }
            }
            for x in acc.iter().filter(|x| x.write) {
                let lo = match x.loc {
                    Place::Upper(_) => continue,
                    Place::Reg(r) => r as u16,
                    // An absolute operand on the register file ([R0+f8]).
                    Place::Mem(a) => match resolve(a, &BTreeMap::new()) {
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
            let value = init.as_ref().and_then(|i| {
                let (va, vb) = (i.early[reg as usize], i.late[reg as usize]);
                (va == vb && vb != 0).then_some(vb)
            });
            match value {
                Some(v) if reg % 2 == 0 && direct == 0 && imms.iter().all(|&k| k == v) => bases.push(BaseReg { reg, value: v, uses: n, writers: imms.len() }),
                _ => pointers.push(Pointer { reg, uses: n, writers: direct + imms.len() }),
            }
        }
        // A register set only by adding a constant to a base (`ad3w R7e,Rfe,ff`: a second window
        // past the end of a base's reach) is a base too, when every reached write to it gives the
        // same value. The sandbox may not have reached the write, so its value is not required.
        {
            let first: BTreeMap<u8, u16> = bases.iter().map(|b| (b.reg, b.value)).collect();
            let mut derived: BTreeMap<u8, Vec<Option<u16>>> = BTreeMap::new();
            for (ins, acc) in instrs.iter().zip(&all_accesses) {
                let set = match ins.kind {
                    Kind::Alu3 { op: AluOp::Add, size: Size::Word, a: AOp::Imm(k), b, d } => first.get(&b).map(|&v| (d, v.wrapping_add(k))),
                    _ => None,
                };
                for x in acc.iter().filter(|x| x.write) {
                    if let Place::Reg(r) = x.loc {
                        let w = derived.entry(r & !1).or_default();
                        w.push(set.filter(|&(d, _)| d == r && r % 2 == 0).map(|(_, v)| v));
                    }
                }
            }
            pointers.retain(|p| {
                let Some(w) = derived.get(&p.reg) else { return true };
                let direct = writes_byte[p.reg as usize] + writes_byte.get(p.reg as usize + 1).copied().unwrap_or(0);
                let v = w.first().copied().flatten();
                let all_same = !w.is_empty() && w.iter().all(|&x| x.is_some() && x == v);
                // Each such write counts once per byte in `writes_byte`: no other writer.
                if p.reg % 2 == 0 && all_same && direct == 2 * w.len() && !ldw_imm.contains_key(&p.reg) {
                    bases.push(BaseReg { reg: p.reg, value: v.unwrap(), uses: p.uses, writers: w.len() });
                    false
                } else {
                    true
                }
            });
            bases.sort_by_key(|b| b.reg);
        }
        let base_map: BTreeMap<u8, u16> = bases.iter().map(|b| (b.reg, b.value)).collect();

        // Cross-references.
        let mut xrefs = Vec::new();
        let mut unresolved = 0;
        for ((ins, acc), &from) in instrs.iter().zip(&all_accesses).zip(locs) {
            let x = |to: Loc, kind: XrefKind| Xref { to, from, kind, size: 0, signed: false, via_base: None };
            match ins.kind {
                Kind::Call { target } | Kind::Scall { target } => xrefs.push(x(w.target(ins, from, target), XrefKind::Call)),
                Kind::Sjmp { target } | Kind::Jump { target } | Kind::Jcc { target, .. } | Kind::JBit { target, .. } | Kind::Djnz { target, .. } => xrefs.push(x(w.target(ins, from, target), XrefKind::Jump)),
                Kind::Push { a: AOp::Imm(t) } => {
                    let t = w.local(from, t);
                    if w.is_start(t) {
                        xrefs.push(x(t, XrefKind::Push));
                    }
                }
                Kind::Alu3 { op: AluOp::Add, size: Size::Word, a: AOp::Imm(k), b, .. } => {
                    if let Some(&v) = base_map.get(&b) {
                        xrefs.push(Xref { via_base: Some(b), ..x(w.data(ins, v.wrapping_add(k), data_bank), XrefKind::Addr) });
                    }
                }
                _ => {}
            }
            for a in acc {
                let kind = if a.write { XrefKind::Write } else { XrefKind::Read };
                let (to, via) = match a.loc {
                    // R0 is the zero register: reading it is a constant 0, writing it does nothing.
                    Place::Reg(0 | 1) | Place::Upper(0x100) => continue,
                    Place::Reg(r) => (r as Loc, None),
                    Place::Upper(addr) => (addr as Loc, None),
                    Place::Mem(m) => match resolve(m, &base_map) {
                        Some((t, via)) => (w.data(ins, t, data_bank), via),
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
        let fns_of = |a: Loc| -> Vec<Loc> { block_holding(&blocks, a).map(|b| blocks[b].functions.iter().map(|&fi| functions[fi as usize].entry).collect()).unwrap_or_default() };

        // RAM inventory (everything below the ROM, unbanked).
        let rom_start = if w.banked { BANKED_FROM } else { bus.rom_start };
        let is_ram = |l: Loc| bank_of(l) == 0 && addr_of(l) < rom_start;
        let mut ram: BTreeMap<u16, RamVar> = BTreeMap::new();
        for x in xrefs.iter().filter(|x| is_ram(x.to) && matches!(x.kind, XrefKind::Read | XrefKind::Write)) {
            let a = addr_of(x.to);
            let v = ram.entry(a).or_insert_with(|| RamVar { addr: a, widths: 0, reads: 0, writes: 0, signed_reads: 0, readers: Vec::new(), writers: Vec::new() });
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
        let mut cal: BTreeMap<Loc, CalRead> = BTreeMap::new();
        for x in xrefs.iter().filter(|x| x.kind == XrefKind::Read && !is_ram(x.to) && !is_program(x.to)) {
            let c = cal.entry(x.to).or_insert_with(|| CalRead { addr: x.to, kind: CalKind::Scalar, widths: 0, signed: false, bits: 0, sites: Vec::new() });
            c.widths |= width_bit(x.size);
            c.signed |= x.signed;
            c.sites.push(x.from);
        }
        for blk in &blocks {
            let (Some(i0), Some(i1)) = (idx(blk.start), locs.partition_point(|&l| l < blk.end).checked_sub(1)) else { continue };
            // register -> calibration byte it holds now
            let mut holds: BTreeMap<u8, Loc> = BTreeMap::new();
            for i in i0..=i1 {
                let ins = &instrs[i];
                if let Kind::JBit { bit, reg, .. } = ins.kind {
                    if let Some(c) = holds.get(&reg).and_then(|a| cal.get_mut(a)) {
                        c.kind = CalKind::Flag;
                        c.bits |= 1 << bit;
                    }
                }
                let loaded = match ins.kind {
                    Kind::Ld { kind: LdKind::Ldb | LdKind::Ldzbw, a, .. } => {
                        // A byte test can only see a load into this register bank.
                        let dst = all_accesses[i].iter().rev().find(|x| x.write).map(|x| x.loc);
                        match dst {
                            Some(Place::Reg(r)) => resolve(a, &base_map).map(|(t, _)| (r, w.data(ins, t, data_bank))),
                            _ => None,
                        }
                    }
                    _ => None,
                };
                for a in all_accesses[i].iter().filter(|a| a.write) {
                    if let Place::Reg(r) = a.loc {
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
        let Walked { banked, instrs, locs, roots, jump_cells, .. } = w;
        Program { banked, word_direct, instrs, locs, roots, data_bank, jump_cells, blocks, functions, calls, xrefs, by_from, bases, pointers, ram, cal, rom_start, stats }
    }

    /// What the instruction `ins` at `at` reads and writes ([`Operands`]).
    pub fn operands(&self, ins: &Instr, at: Loc) -> Operands {
        let bases: BTreeMap<u8, u16> = self.bases.iter().map(|b| (b.reg, b.value)).collect();
        let (mut reads, mut writes, mut unresolved) = (Vec::new(), Vec::new(), false);
        for a in mapped_accesses(ins, self.word_direct) {
            let to = match a.loc {
                Place::Reg(r) => Some(r as Loc),
                Place::Upper(addr) => Some(addr as Loc),
                Place::Mem(op) => resolve(op, &bases).map(|(addr, _)| self.data_loc(ins, at, addr)),
            };
            match to {
                Some(l) => if a.write { writes.push((l, a.size)) } else { reads.push((l, a.size)) },
                None => unresolved = true,
            }
        }
        Operands { reads, writes, unresolved }
    }

    /// The location a data address of `ins` (at `at`) reaches, as the build resolves it.
    fn data_loc(&self, ins: &Instr, _at: Loc, addr: u16) -> Loc {
        if self.banked && addr >= BANKED_FROM {
            loc_of(Some(ins.rombank.or(self.data_bank).unwrap_or(crate::image::BOOT_BANK)), addr)
        } else {
            addr as Loc
        }
    }

    /// The data address `addr` as an operand with no ROMBANK prefix reaches it: unbanked below
    /// 0x2000 (and always on an 8061), else in the data bank after start-up.
    pub fn data_at(&self, addr: u16) -> Loc {
        if self.banked && addr >= BANKED_FROM {
            loc_of(Some(self.data_bank.unwrap_or(crate::image::BOOT_BANK)), addr)
        } else {
            addr as Loc
        }
    }

    /// The image's byte at `l` (a bank's ROM on an 8065, the plain space on an 8061).
    pub fn rom_byte(&self, bus: &Bus, l: Loc) -> u8 {
        if self.banked && addr_of(l) >= BANKED_FROM {
            bus.rom65(bank_of(l), addr_of(l))
        } else {
            bus.peek8(addr_of(l))
        }
    }

    /// `l` as an address (`1:0x2132` on an 8065 above 0x2000; plain otherwise).
    pub fn addr(&self, l: Loc) -> Addr {
        if self.banked && addr_of(l) >= BANKED_FROM {
            Addr::banked(bank_of(l), addr_of(l))
        } else {
            Addr::plain(addr_of(l))
        }
    }

    /// The location of `a`. On an 8065 an unbanked address at or above 0x2000 is in the boot bank
    /// (as the ledger writes it); on an 8061 only bank 8, the plain space, is accepted.
    pub fn loc(&self, a: Addr) -> Result<Loc, String> {
        match (self.banked, a.bank) {
            (false, None) | (false, Some(crate::image::BOOT_BANK)) => Ok(a.addr as Loc),
            (false, Some(b)) => Err(format!("{a}: an 8061 image has no bank {b}")),
            (true, _) if a.addr < BANKED_FROM => Ok(a.addr as Loc),
            (true, None) => Ok(loc_of(Some(crate::image::BOOT_BANK), a.addr)),
            (true, Some(b)) => Ok(loc_of(Some(b), a.addr)),
        }
    }

    /// The index of the instruction starting at `at`.
    fn instr_index(&self, at: Loc) -> Option<usize> {
        self.locs.binary_search(&at).ok()
    }

    /// The instruction starting at `at`.
    pub fn instr(&self, at: Loc) -> Option<&Instr> {
        self.instr_index(at).map(|i| &self.instrs[i])
    }

    /// The block holding `at` (an instruction start or any byte of one).
    pub fn block_at(&self, at: Loc) -> Option<&Block> {
        block_holding(&self.blocks, at).map(|b| &self.blocks[b])
    }

    /// The function whose entry is `entry`.
    pub fn function(&self, entry: Loc) -> Option<&Function> {
        function_index(&self.functions, entry).map(|i| &self.functions[i])
    }

    /// The functions whose extent holds `at`, by entry.
    pub fn functions_at(&self, at: Loc) -> Vec<&Function> {
        self.block_at(at).map(|b| b.functions.iter().map(|&fi| &self.functions[fi as usize]).collect()).unwrap_or_default()
    }

    /// The call graph's edges at `f` (AN1): the functions that call it, each as (caller's entry,
    /// call site), a site in several functions' extent once for each; and the reached routines it
    /// calls, as (target, call site). Both by site; across banks on an 8065 (a `rombank n; call`
    /// is a call site in its own bank with its target in bank `n`).
    pub fn neighbours(&self, f: &Function) -> (Edges, Edges) {
        let mut callers: Vec<(Loc, Loc)> = Vec::new();
        for c in f.callers.iter().map(|&i| &self.calls[i as usize]) {
            callers.extend(self.functions_at(c.site).iter().map(|g| (g.entry, c.site)));
        }
        callers.sort_by_key(|&(e, s)| (s, e));
        callers.dedup();
        let mut callees: Vec<(Loc, Loc)> = f.calls.iter().map(|&i| &self.calls[i as usize]).filter(|c| c.reached).map(|c| (c.target, c.site)).collect();
        callees.sort_by_key(|&(t, s)| (s, t));
        (callers, callees)
    }

    /// The call site at `site`.
    pub fn call_at(&self, site: Loc) -> Option<&CallSite> {
        self.calls.binary_search_by_key(&site, |c| c.site).ok().map(|i| &self.calls[i])
    }

    /// The call site a lookup's recorded return address belongs to: the call whose return (after
    /// its inline arguments, or right after the instruction) is `ret`.
    pub fn call_returning_to(&self, ret: Loc) -> Option<&CallSite> {
        self.calls.iter().find(|c| c.return_to() == ret || c.site + c.len as Loc == ret)
    }

    /// References to any location in `at..at + len` (one bank).
    pub fn xrefs_to(&self, at: Loc, len: u16) -> &[Xref] {
        let end = at + len.max(1) as Loc;
        let lo = self.xrefs.partition_point(|x| x.to < at);
        let hi = self.xrefs.partition_point(|x| x.to < end);
        &self.xrefs[lo..hi.max(lo)]
    }

    /// References made by the instruction at `from`.
    pub fn xrefs_from(&self, from: Loc) -> Vec<&Xref> {
        let lo = self.by_from.partition_point(|&i| self.xrefs[i as usize].from < from);
        self.by_from[lo..].iter().map(|&i| &self.xrefs[i as usize]).take_while(|x| x.from == from).collect()
    }

    /// The base register `reg`, if it is one.
    pub fn base(&self, reg: u8) -> Option<&BaseReg> {
        self.bases.iter().find(|b| b.reg == reg)
    }

    /// How `o` reads for the function at `entry`: an 8065's vector names its bank.
    pub fn origin_name(&self, entry: Loc, o: Origin) -> String {
        match o {
            Origin::Vector(n) => format!("vector {}", self.addr(loc_of(self.banked.then_some(bank_of(entry)), VECTOR_BASE + 2 * n as u16))),
            _ => o.name(),
        }
    }

    /// The roots in `c`: `["reset", "vector 0x2012"]`.
    pub fn context_names(&self, c: &Context) -> Vec<String> {
        c.0.iter().filter_map(|&r| self.roots.get(r as usize)).map(|r| self.origin_name(r.entry, r.origin)).collect()
    }

    /// The size of the execution-count space ([`Program::coverage_value`]): one count per
    /// location.
    pub fn space(&self) -> usize {
        if self.banked { 0x10_0000 } else { 0x10000 }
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

/// A register as the listing writes it (`Rf8`).
fn reg_name(r: u8) -> Value {
    Value::Str(format!("R{r:02x}"))
}

fn widths(w: u8) -> Value {
    Value::List([(1, "byte"), (2, "word"), (4, "long")].into_iter().filter(|&(b, _)| w & b != 0).map(|(_, n)| n.into()).collect())
}

fn hits(executed: &[u32], a: Loc) -> u32 {
    executed.get(a as usize).copied().unwrap_or(0)
}

impl Program {
    /// A location as a response writes it (`0x2132`, or `1:0x2132` on an 8065).
    fn at(&self, l: Loc) -> Value {
        Value::Str(self.addr(l).to_string())
    }

    fn ats(&self, v: impl IntoIterator<Item = Loc>) -> Value {
        Value::List(v.into_iter().map(|l| self.at(l)).collect())
    }

    /// RAM, a register or an SFR (unbanked, below the ROM).
    fn is_ram(&self, l: Loc) -> bool {
        bank_of(l) == 0 && addr_of(l) < self.rom_start
    }

    fn function_summary(&self, f: &Function, executed: &[u32]) -> Vec<(&'static str, Value)> {
        vec![
            ("entry", self.at(f.entry)),
            ("origins", Value::List(f.origins.iter().map(|&o| self.origin_name(f.entry, o).into()).collect())),
            ("context", self.context_names(&f.context).into()),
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
        let lookup_routines: Vec<Value> = self.functions.iter().filter_map(|f| f.lookup.map(|r| obj(vec![("entry", self.at(f.entry)), ("role", r.name().into())]))).collect();
        let roots: Vec<Value> = self.roots.iter().map(|r| obj(vec![("entry", self.at(r.entry)), ("origin", self.origin_name(r.entry, r.origin).into())])).collect();
        obj(vec![
            ("processor", (if self.banked { "8065" } else { "8061" }).into()),
            ("data_bank", self.data_bank.map(Value::from).into()),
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
    pub fn function_value(&self, entry: Loc, executed: &[u32]) -> Result<Value, String> {
        let Some(f) = self.function(entry) else {
            let inside: Vec<String> = self.functions_at(entry).iter().map(|f| self.addr(f.entry).to_string()).collect();
            let e = self.addr(entry);
            return Err(if inside.is_empty() {
                format!("{e} is not in any function the walk reached")
            } else {
                format!("{e} is not a function entry; it is inside {}", inside.join(", "))
            });
        };
        let mut v = self.function_summary(f, executed);
        let blocks: Vec<Value> = f
            .blocks
            .iter()
            .map(|&b| {
                let b = &self.blocks[b as usize];
                obj(vec![
                    ("start", self.at(b.start)),
                    ("end", self.at(b.end - 1)),
                    ("instructions", b.instructions.into()),
                    ("succs", self.ats(b.succs.iter().copied())),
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
                    ("site", self.at(c.site)),
                    ("target", self.at(c.target)),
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
                obj(vec![("site", self.at(c.site)), ("functions", self.ats(self.functions_at(c.site).iter().map(|g| g.entry)))])
            })
            .collect();
        // The memory its own instructions read and write (resolved addresses only).
        let (mut ram_r, mut ram_w, mut cal_r) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for &b in &f.blocks {
            let b = &self.blocks[b as usize];
            let lo = self.locs.partition_point(|&l| l < b.start);
            for &l in self.locs[lo..].iter().take_while(|&&l| l < b.end) {
                for x in self.xrefs_from(l) {
                    let set = match x.kind {
                        XrefKind::Read if self.is_ram(x.to) => &mut ram_r,
                        XrefKind::Write if self.is_ram(x.to) => &mut ram_w,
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
            ("pushes", self.ats(f.pushes.iter().copied())),
            ("dispatches", self.ats(f.dispatches.iter().copied())),
            ("ram_reads", self.ats(ram_r)),
            ("ram_writes", self.ats(ram_w)),
            ("cal_reads", self.ats(cal_r)),
        ]);
        Ok(obj(v))
    }

    fn xref_value(&self, x: &Xref, to_side: bool) -> Value {
        let mut v = vec![if to_side { ("from", self.at(x.from)) } else { ("to", self.at(x.to)) }, ("kind", x.kind.name().into())];
        if matches!(x.kind, XrefKind::Read | XrefKind::Write) {
            v.push(("size", x.size.into()));
            v.push(("signed", x.signed.into()));
        }
        v.push(("via_base", x.via_base.map(reg_name).into()));
        if to_side {
            v.push(("functions", self.ats(self.functions_at(x.from).iter().map(|f| f.entry))));
        }
        obj(v)
    }

    /// One explicit decode, not a new root or a speculative addition to the index.
    /// The address may have executed even if the static walk never reached it.
    pub fn operands_value(&self, ins: &Instr, at: Loc, executed: &[u32]) -> Value {
        let ops = self.operands(ins, at);
        let fields = |xs: Vec<(Loc, u8)>| {
            Value::List(xs.into_iter().map(|(a, n)| obj(vec![("addr", self.at(a)), ("size", n.into())])).collect())
        };
        let bank_source = match (self.banked, ins.rombank, self.data_bank) {
            (false, _, _) => "flat",
            (_, Some(_), _) => "prefix",
            (_, _, Some(_)) => "startup",
            _ => "boot_fallback",
        };
        let bank = self.banked.then(|| ins.rombank.or(self.data_bank).unwrap_or(crate::image::BOOT_BANK));
        obj(vec![
            ("addr", self.at(at)),
            ("instruction", ins.to_string().into()),
            ("len", ins.len.into()),
            ("in_walk", self.instr(at).is_some().into()),
            ("executions", hits(executed, at).into()),
            ("data_bank", bank.map(Value::from).into()),
            ("data_bank_source", bank_source.into()),
            ("reads", fields(ops.reads)),
            ("writes", fields(ops.writes)),
            ("unresolved", ops.unresolved.into()),
        ])
    }

    /// The `xrefs` response: references to `addr..addr + len`, and those the instruction at
    /// `addr` makes.
    pub fn xrefs_value(&self, addr: Loc, len: u16) -> Value {
        let to: Vec<Value> = self.xrefs_to(addr, len).iter().map(|x| self.xref_value(x, true)).collect();
        let from: Vec<Value> = self.xrefs_from(addr).into_iter().map(|x| self.xref_value(x, false)).collect();
        obj(vec![
            ("addr", self.at(addr)),
            ("len", len.max(1).into()),
            ("instruction", self.instr(addr).map(|i| i.to_string()).into()),
            ("functions", self.ats(self.functions_at(addr).iter().map(|f| f.entry))),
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
                    ("readers", self.ats(v.readers.iter().copied())),
                    ("writers", self.ats(v.writers.iter().copied())),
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
                    ("addr", self.at(c.addr)),
                    ("kind", (if c.kind == CalKind::Flag { "flag" } else { "scalar" }).into()),
                    ("widths", widths(c.widths)),
                    ("signed", c.signed.into()),
                    ("bits", if c.kind == CalKind::Flag { Value::List((0..8u8).filter(|b| c.bits >> b & 1 == 1).map(Value::from).collect()) } else { Value::Null }),
                    ("sites", self.ats(c.sites.iter().copied())),
                ])
            })
            .collect();
        obj(vec![("count", list.len().into()), ("reads", Value::List(list))])
    }

    /// The `coverage` response: how much of the program the runs since the load executed.
    pub fn coverage_value(&self, executed: &[u32], details: bool) -> Value {
        let part = |reached: usize, total: usize| obj(vec![("reached", reached.into()), ("total", total.into())]);
        let ran = |a: Loc| hits(executed, a) > 0;
        let lookups: Vec<&CallSite> = self.calls.iter().filter(|c| c.lookup.is_some()).collect();
        // Executed addresses the walk did not reach as instruction starts: code the static walk
        // misses (or data run as code).
        let outside: Vec<Loc> = (0..executed.len().min(self.space())).map(|a| a as Loc).filter(|&a| executed[a as usize] > 0 && addr_of(a) >= self.rom_start && self.instr(a).is_none()).collect();
        let mut v = vec![
            ("instructions", part(self.locs.iter().filter(|&&l| ran(l)).count(), self.instrs.len())),
            ("blocks", part(self.blocks.iter().filter(|b| ran(b.start)).count(), self.blocks.len())),
            ("functions", part(self.functions.iter().filter(|f| ran(f.entry)).count(), self.functions.len())),
            ("lookup_call_sites", part(lookups.iter().filter(|c| ran(c.site)).count(), lookups.len())),
            ("executed_outside_walk", outside.len().into()),
        ];
        if details {
            v.push(("unreached_functions", self.ats(self.functions.iter().filter(|f| !ran(f.entry)).map(|f| f.entry))));
            v.push(("unreached_lookup_calls", self.ats(lookups.iter().filter(|c| !ran(c.site)).map(|c| c.site))));
            v.push(("outside_walk", self.ats(outside)));
        }
        obj(v)
    }
}

/// The block starting at `a`.
fn block_index(blocks: &[Block], a: Loc) -> Option<usize> {
    blocks.binary_search_by_key(&a, |b| b.start).ok()
}

/// The block holding byte `a`.
fn block_holding(blocks: &[Block], a: Loc) -> Option<usize> {
    let b = blocks.partition_point(|b| b.start <= a).checked_sub(1)?;
    (a < blocks[b].end).then_some(b)
}

/// The function whose entry is `e`.
fn function_index(functions: &[Function], e: Loc) -> Option<usize> {
    functions.binary_search_by_key(&e, |f| f.entry).ok()
}

/// The machine after start-up, as the base registers and an 8065's data bank are read from it.
struct InitState {
    /// The register file (0x00-0xFF) as words after [`INIT_CHECK`] and after [`INIT_STEPS`]
    /// instructions from reset.
    early: [u16; 0x100],
    late: [u16; 0x100],
    /// An 8065's data bank (SFR 0x11's low nibble with expansion on), when it is the same at both
    /// points; `None` on an 8061.
    data_bank: Option<u8>,
}

/// Runs the reset path in a sandbox like the identity walk's: on an 8061, RAM cleared, a fresh
/// peripheral set, the watchdog off and interrupts held off; on an 8065, the identity walk's
/// sandbox (the watchdog off, interrupts disabled). `None` if the run stops at an illegal opcode
/// first.
fn init_state(bus: &Bus) -> Option<InitState> {
    if bus.x65.is_some() {
        // An 8065: the identity walk's start-up sandbox, and its rule for the data bank
        // (`identity65::data_bank_after_start`), so the database and the key's walk agree.
        let mut cpu = crate::identity65::start_sandbox(bus);
        // The register file as the code addresses it directly (register bank 0).
        let regs = |c: &Cpu| {
            let mut r = [0u16; 0x100];
            for (a, v) in r.iter_mut().enumerate().step_by(2) {
                *v = u16::from_le_bytes([c.bus.mem[a], c.bus.mem[a + 1]]);
            }
            r
        };
        let data = |c: &Cpu| c.bus.x65.as_deref().map(|x| (x.expand, x.bank_select & 0x0F));
        let mut first = None;
        if !crate::identity65::run_start(&mut cpu, |c| first = Some((regs(c), data(c)))) {
            return None;
        }
        let (early, early_bank) = first?;
        let late_bank = data(&cpu);
        let data_bank = match (early_bank, late_bank) {
            (Some(e), Some(l)) if e == l && l.0 => Some(l.1),
            _ => None,
        };
        return Some(InitState { early, late: regs(&cpu), data_bank });
    }
    let mut cpu = {
        let mut b = bus.clone();
        b.periph = crate::periph::Periph::new();
        for x in b.mem[..bus.rom_start as usize].iter_mut() {
            *x = 0;
        }
        b.input_ports.clear();
        b.periph.watchdog_enabled = false;
        b.periph.irq_blocked = true;
        let mut c = Cpu::new(b);
        c.reset();
        c
    };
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
    Some(InitState { early: first?, late: regs(&cpu), data_bank: None })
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
        let entries: Vec<Loc> = p.functions.iter().map(|f| f.entry).collect();
        assert_eq!(entries, vec![0x2000, 0x200B, 0x2020]);
        let main = p.function(0x2000).unwrap();
        assert_eq!(main.origins, vec![Origin::Reset]);
        assert_eq!(main.calls.len(), 1);
        // The reset function runs into the background loop, which the vectors also enter.
        assert!(p.block_at(0x200B).unwrap().shared());
        let sub = p.function(0x2020).unwrap();
        assert_eq!(sub.callers.len(), 1);
        let vectors = |c: &Context| c.0.iter().filter(|&&r| matches!(p.roots[r as usize].origin, Origin::Vector(_))).count();
        assert_eq!(p.roots[0].origin, Origin::Reset);
        assert!(sub.context.contains(0) && vectors(&sub.context) == 0);
        assert_eq!(vectors(&p.function(0x200B).unwrap().context), 8);
        assert_eq!(p.context_names(&sub.context), vec!["reset".to_string()]);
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

    /// A register set only by `ad3w Rx,Rbase,#k` is a base at the base's value plus k, and the
    /// calibration read through it resolves (a second window past a base's reach).
    #[test]
    fn a_base_plus_a_constant_is_a_base() {
        let mut x = 1u32;
        let mut rom: Vec<u8> = (0..0x8000)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (x >> 16) as u8
            })
            .collect();
        // 2000: ldw R10,#1f0; 2004: ldw R30,#2100; 2008: call 2020; 200b: sjmp 200b
        // 2020: ad3w R32,R30,#110; 2025: ldb R34,[R32+5]; 2029: ldb R36,[R30+5]; 202d: ret
        let code: &[(u16, &[u8])] = &[
            (0x2000, &[0xA1, 0xF0, 0x01, 0x10]),
            (0x2004, &[0xA1, 0x00, 0x21, 0x30]),
            (0x2008, &[0xEF, 0x15, 0x00]),
            (0x200B, &[0x27, 0xFE]),
            (0x2020, &[0x45, 0x10, 0x01, 0x30, 0x32]),
            (0x2025, &[0xB3, 0x32, 0x05, 0x34]),
            (0x2029, &[0xB3, 0x30, 0x05, 0x36]),
            (0x202D, &[0xF0]),
        ];
        for (a, b) in code {
            let o = (*a - 0x2000) as usize;
            rom[o..o + b.len()].copy_from_slice(b);
        }
        for n in 0..8 {
            rom[0x10 + 2 * n] = 0x0B;
            rom[0x11 + 2 * n] = 0x20;
        }
        let mut bus = Bus::new();
        bus.load_rom(&rom).unwrap();
        let p = Program::build(&bus, &identity::code_map(&bus));
        assert_eq!(p.bases, vec![BaseReg { reg: 0x30, value: 0x2100, uses: 1, writers: 1 }, BaseReg { reg: 0x32, value: 0x2210, uses: 1, writers: 1 }]);
        let r: Vec<_> = p.xrefs_to(0x2215, 1).iter().map(|x| (x.from, x.kind, x.via_base)).collect();
        assert_eq!(r, vec![(0x2025, XrefKind::Read, Some(0x32))]);
    }

    #[test]
    fn direct_mapping_preserves_bytes_pointers_and_8061_operands() {
        use crate::bus65::WordDirectA0::{IgnoredEvenBank, SelectsOddBank};
        let ins = |code: &[u8]| crate::decode_8065(0, |i| code[i as usize]);
        let byte = ins(&[0xb0, 0x43, 0x45]);
        let ptr = ins(&[0xa2, 0x43, 0x44]); // [R42++], not direct R43
        let word = ins(&[0xa0, 0x43, 0x44]);
        for mode in [Some(SelectsOddBank), Some(IgnoredEvenBank)] {
            assert_eq!(mapped_accesses(&byte, mode), accesses(&byte));
            assert_eq!(mapped_accesses(&ptr, mode), accesses(&ptr));
        }
        assert_eq!(mapped_accesses(&word, None), accesses(&word));
        let norm = ins(&[0x0f, 0x34, 0x21]);
        let regs = |mode| mapped_accesses(&norm, Some(mode)).into_iter().filter(|x| !x.write).map(|x| (x.loc, x.size)).collect::<Vec<_>>();
        assert_eq!(regs(SelectsOddBank), [(Place::Upper(0x120), 4)]);
        assert_eq!(regs(IgnoredEvenBank), [(Place::Reg(0x21), 1), (Place::Reg(0x23), 1)]);
    }

    #[test]
    fn accesses_follow_the_instruction_widths() {
        let bus = image();
        let i = decode(0x2020, |x| bus.peek8(x));
        let acc = accesses(&i);
        assert_eq!(acc[0], Access { loc: Place::Reg(0x30), size: 2, write: false, signed: false });
        assert_eq!(acc[1], Access { loc: Place::Mem(AOp::ShortIdx(0x30, 5)), size: 1, write: false, signed: false });
        assert_eq!(acc[2], Access { loc: Place::Reg(0x34), size: 1, write: true, signed: false });
    }
}
