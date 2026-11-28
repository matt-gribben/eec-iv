//! 8061 instruction decoder.
//!
//! Sources (see `../research`):
//! - Ford *EEC-IV Software Manual* ch.3 (addressing modes, sign-extended short index, branch displacements)
//! - Ford pocket guide opcode map (`research/03-instruction-set/tables.md`)
//! - SAD 4.13 `opctbl` (operand counts/sizes, mnemonics) — `research/10-sources/SAD_Core.cpp`
//!
//! Encoding facts used here:
//! - Opcode low 2 bits select the "A" operand mode for the multi-mode groups:
//!   00 direct, 01 immediate, 10 indirect (`[Rx]`, or `[Rx++]` when the mode byte is odd),
//!   11 indexed (short `[Rx+d8]` when the mode byte is even, long `[Rx+d16]` when odd).
//! - Operand byte order is A-mode bytes, then B, then D.  Result goes to B (2-op) or D (3-op).
//! - Short-index displacement is signed 8-bit; long index and immediates are little-endian.
//! - Branch displacements are signed, relative to the address of the next instruction.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Byte,
    Word,
    Dword,
}

impl Size {
    pub fn bytes(self) -> u16 {
        match self {
            Size::Byte => 1,
            Size::Word => 2,
            Size::Dword => 4,
        }
    }
    pub fn mask(self) -> u32 {
        match self {
            Size::Byte => 0xFF,
            Size::Word => 0xFFFF,
            Size::Dword => 0xFFFF_FFFF,
        }
    }
    pub fn sign_bit(self) -> u32 {
        match self {
            Size::Byte => 0x80,
            Size::Word => 0x8000,
            Size::Dword => 0x8000_0000,
        }
    }
}

/// The "A" operand: the only operand that may use the six addressing modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AOp {
    /// Register-file (or SFR) address.
    Direct(u8),
    /// Immediate value (byte or word, already sized).
    Imm(u16),
    /// `[Rx]` — EA = word at register Rx.
    Indirect(u8),
    /// `[Rx++]` — EA = word at Rx, then Rx += operand size.
    IndirectInc(u8),
    /// `[Rx + d8]` — signed 8-bit displacement.
    ShortIdx(u8, i8),
    /// `[Rx + d16]`.
    LongIdx(u8, u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AluOp {
    And,
    Add,
    Sub,
    Mul,
    Or,
    Xor,
    Cmp,
    Div,
    Adc,
    Sbb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Clr,
    Cpl,
    Neg,
    Dec,
    Sex,
    Inc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShiftOp {
    Shr,
    Shl,
    Asr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShiftCount {
    /// Count 0..15 encoded in the instruction.
    Imm(u8),
    /// Count taken from the low 5 bits of this byte register (encoded byte >= 16).
    Reg(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LdKind {
    Ldw,
    Ldb,
    Ldzbw,
    Ldsbw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cond {
    Nst,
    Leu,
    Gt,
    Nc,
    Nvt,
    Nv,
    Ge,
    Ne,
    St,
    Gtu,
    Le,
    C,
    Vt,
    V,
    Lt,
    E,
}

impl Cond {
    fn from_low_nibble(n: u8) -> Cond {
        use Cond::*;
        [Nst, Leu, Gt, Nc, Nvt, Nv, Ge, Ne, St, Gtu, Le, C, Vt, V, Lt, E][n as usize & 0xF]
    }
    pub fn mnemonic(self) -> &'static str {
        use Cond::*;
        match self {
            Nst => "jnst",
            Leu => "jleu",
            Gt => "jgt",
            Nc => "jnc",
            Nvt => "jnvt",
            Nv => "jnv",
            Ge => "jge",
            Ne => "jne",
            St => "jst",
            Gtu => "jgtu",
            Le => "jle",
            C => "jc",
            Vt => "jvt",
            V => "jv",
            Lt => "jlt",
            E => "je",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 00: one-byte opcode; execution continues at addr+2 (skips the following byte).
    Skip,
    Unary { op: UnOp, size: Size, reg: u8 },
    Shift { op: ShiftOp, size: Size, count: ShiftCount, reg: u8 },
    /// 0F (8061 only): normalize the dword at `reg`, shift count to byte `count_reg`.
    Norm { count_reg: u8, reg: u8 },
    Sjmp { target: u16 },
    Scall { target: u16 },
    JBit { set: bool, bit: u8, reg: u8, target: u16 },
    /// 3-operand: D = B op A.  `size` is the operand size (Mul writes double size).
    Alu3 { op: AluOp, size: Size, a: AOp, b: u8, d: u8 },
    /// 2-operand: B = B op A (Cmp only sets flags; Mul/Div write double size into B).
    Alu2 { op: AluOp, size: Size, a: AOp, b: u8 },
    Ld { kind: LdKind, a: AOp, b: u8 },
    /// Store B into A.
    St { size: Size, a: AOp, b: u8 },
    Push { a: AOp },
    Pop { a: AOp },
    Jcc { cond: Cond, target: u16 },
    Djnz { reg: u8, target: u16 },
    Jump { target: u16 },
    Call { target: u16 },
    Ret,
    Reti,
    Pushp,
    Popp,
    Clc,
    Stc,
    Di,
    Ei,
    Clrvt,
    Nop,
    /// F7: internal interrupt microcode; NOP when fetched from program (Ford C13 note 4).
    IntNop,
    /// Opcode not defined for the 8061 (includes 8065-only opcodes).
    Illegal(u8),
    /// 8065 only (F4/F5/F6/FD): BANK0-BANK3, select on-chip RAM bank n (PSW bits 9-8).
    /// Produced by [`decode_8065`] only.
    Bank(u8),
    /// 8065 only (F1): RETEI, return and set PSW.I. Produced by [`decode_8065`] only; on the
    /// 8061 the same opcode is [`Kind::Reti`].
    Retei,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instr {
    pub addr: u16,
    pub len: u8,
    /// FE prefix present (signed multiply/divide).
    pub signed: bool,
    pub kind: Kind,
    /// 8065: the instruction carries a ROMBANK prefix (`10 nn`); the value is bank nibble `nn & 0xF`.
    /// Always `None` from [`decode`].
    pub rombank: Option<u8>,
    /// 8065: FE before a stack instruction is the ALT modifier (use the alternate stack pointer),
    /// not SIGND. Always `false` from [`decode`].
    pub alt: bool,
}

fn rel(next: u16, disp: i32) -> u16 {
    (next as i32).wrapping_add(disp) as u16
}

struct Cursor<'a, F: FnMut(u16) -> u8> {
    fetch: &'a mut F,
    start: u16,
    pc: u16,
}

impl<'a, F: FnMut(u16) -> u8> Cursor<'a, F> {
    fn u8(&mut self) -> u8 {
        let b = (self.fetch)(self.pc);
        self.pc = self.pc.wrapping_add(1);
        b
    }
    fn u16(&mut self) -> u16 {
        let lo = self.u8() as u16;
        let hi = self.u8() as u16;
        lo | (hi << 8)
    }
    fn len(&self) -> u8 {
        self.pc.wrapping_sub(self.start) as u8
    }
    /// Parse the "A" operand for a multi-mode opcode.  `imm` = immediate size.
    fn a_operand(&mut self, op: u8, imm: Size) -> AOp {
        match op & 3 {
            0 => AOp::Direct(self.u8()),
            1 => match imm {
                Size::Byte => AOp::Imm(self.u8() as u16),
                _ => AOp::Imm(self.u16()),
            },
            2 => {
                let m = self.u8();
                if m & 1 == 0 {
                    AOp::Indirect(m)
                } else {
                    AOp::IndirectInc(m & 0xFE)
                }
            }
            _ => {
                let m = self.u8();
                if m & 1 == 0 {
                    AOp::ShortIdx(m, self.u8() as i8)
                } else {
                    AOp::LongIdx(m & 0xFE, self.u16())
                }
            }
        }
    }
}

/// Decode one instruction at `addr`, reading bytes through `fetch`.
pub fn decode<F: FnMut(u16) -> u8>(addr: u16, mut fetch: F) -> Instr {
    let mut c = Cursor { fetch: &mut fetch, start: addr, pc: addr };
    let mut op = c.u8();
    let mut signed = false;
    if op == 0xFE {
        signed = true;
        op = c.u8();
    }
    let kind = decode_body(op, &mut c);
    Instr { addr, len: c.len(), signed, kind, rombank: None, alt: false }
}

/// Whether `op` is a stack instruction that takes the 8065 ALT modifier: CALL, SCALL, RET,
/// RETEI, PUSHW, POPW, PUSHP, POPP (FACT: SWMAN 3-4 "CALL, POPP, POPW, PUSHP, RET, RETEI, or
/// SCALL", and Table 3-3 lists PUSHW/ALT).
fn takes_alt(op: u8) -> bool {
    matches!(op, 0x28..=0x2F | 0xC8..=0xCF | 0xEF | 0xF0..=0xF3)
}

/// Decode one 8065 instruction at `addr` (FACT: SWMAN 3-3/3-4, HWREF §6-5.13.3):
/// - `10 nn` ROMBANK is a prefix: it is decoded with the instruction it modifies (`rombank`),
///   adding 2 bytes. It must come before FE.
/// - FE before a stack instruction is ALT (`alt`); before anything else it is SIGND (`signed`).
/// - F1 is RETEI; F4/F5/F6/FD are BANK0-3.
/// - Every other opcode decodes as on the 8061, including the opcodes Ford lists as unusable on
///   the 8065 (SWMAN Table A-2), which stay [`Kind::Illegal`].
pub fn decode_8065<F: FnMut(u16) -> u8>(addr: u16, mut fetch: F) -> Instr {
    let mut c = Cursor { fetch: &mut fetch, start: addr, pc: addr };
    let mut op = c.u8();
    let mut rombank = None;
    if op == 0x10 {
        rombank = Some(c.u8() & 0x0F);
        op = c.u8();
    }
    let (mut signed, mut alt) = (false, false);
    if op == 0xFE {
        op = c.u8();
        if takes_alt(op) {
            alt = true;
        } else {
            signed = true;
        }
    }
    let kind = match op {
        0xF1 => Kind::Retei,
        0xF4 => Kind::Bank(0),
        0xF5 => Kind::Bank(1),
        0xF6 => Kind::Bank(2),
        0xFD => Kind::Bank(3),
        // A second ROMBANK (or a ROMBANK after FE) is not a defined form.
        0x10 => Kind::Illegal(op),
        _ => decode_body(op, &mut c),
    };
    Instr { addr, len: c.len(), signed, kind, rombank, alt }
}

fn decode_body<F: FnMut(u16) -> u8>(op: u8, c: &mut Cursor<F>) -> Kind {
    use Size::*;
    let unary = |op: UnOp, size: Size, c: &mut Cursor<F>| Kind::Unary { op, size, reg: c.u8() };
    let shift = |op: ShiftOp, size: Size, c: &mut Cursor<F>| {
        let n = c.u8();
        let count = if n < 16 { ShiftCount::Imm(n) } else { ShiftCount::Reg(n) };
        Kind::Shift { op, size, count, reg: c.u8() }
    };
    match op {
        // SKIP is a 1-byte opcode whose execution continues at addr+2, jumping over the next
        // byte.  That byte is usually also an entry point (A9L: `stc; skip; clc`), so the
        // instruction length is 1 for disassembly (matches SAD).
        0x00 => Kind::Skip,
        0x01 => unary(UnOp::Clr, Word, c),
        0x02 => unary(UnOp::Cpl, Word, c),
        0x03 => unary(UnOp::Neg, Word, c),
        0x05 => unary(UnOp::Dec, Word, c),
        0x06 => unary(UnOp::Sex, Word, c),
        0x07 => unary(UnOp::Inc, Word, c),
        0x08 => shift(ShiftOp::Shr, Word, c),
        0x09 => shift(ShiftOp::Shl, Word, c),
        0x0A => shift(ShiftOp::Asr, Word, c),
        0x0C => shift(ShiftOp::Shr, Dword, c),
        0x0D => shift(ShiftOp::Shl, Dword, c),
        0x0E => shift(ShiftOp::Asr, Dword, c),
        0x0F => {
            let count_reg = c.u8();
            Kind::Norm { count_reg, reg: c.u8() }
        }
        0x11 => unary(UnOp::Clr, Byte, c),
        0x12 => unary(UnOp::Cpl, Byte, c),
        0x13 => unary(UnOp::Neg, Byte, c),
        0x15 => unary(UnOp::Dec, Byte, c),
        0x16 => unary(UnOp::Sex, Byte, c),
        0x17 => unary(UnOp::Inc, Byte, c),
        0x18 => shift(ShiftOp::Shr, Byte, c),
        0x19 => shift(ShiftOp::Shl, Byte, c),
        0x1A => shift(ShiftOp::Asr, Byte, c),
        0x20..=0x2F => {
            let lo = c.u8() as i32;
            let mut disp = (((op & 7) as i32) << 8) | lo;
            if disp & 0x400 != 0 {
                disp -= 0x800;
            }
            let target = rel(c.pc, disp);
            if op & 8 == 0 {
                Kind::Sjmp { target }
            } else {
                Kind::Scall { target }
            }
        }
        0x30..=0x3F => {
            let reg = c.u8();
            let disp = c.u8() as i8 as i32;
            Kind::JBit { set: op & 8 != 0, bit: op & 7, reg, target: rel(c.pc, disp) }
        }
        0x40..=0x5F => {
            let size = if op < 0x50 { Word } else { Byte };
            let alu = [AluOp::And, AluOp::Add, AluOp::Sub, AluOp::Mul][((op >> 2) & 3) as usize];
            let a = c.a_operand(op, size);
            let b = c.u8();
            let d = c.u8();
            Kind::Alu3 { op: alu, size, a, b, d }
        }
        0x60..=0x7F => {
            let size = if op < 0x70 { Word } else { Byte };
            let alu = [AluOp::And, AluOp::Add, AluOp::Sub, AluOp::Mul][((op >> 2) & 3) as usize];
            let a = c.a_operand(op, size);
            Kind::Alu2 { op: alu, size, a, b: c.u8() }
        }
        0x80..=0x9F => {
            let size = if op < 0x90 { Word } else { Byte };
            let alu = [AluOp::Or, AluOp::Xor, AluOp::Cmp, AluOp::Div][((op >> 2) & 3) as usize];
            let a = c.a_operand(op, size);
            Kind::Alu2 { op: alu, size, a, b: c.u8() }
        }
        0xA0..=0xBF => {
            let word_group = op < 0xB0;
            let sel = (op >> 2) & 3;
            match sel {
                0 => {
                    let (kind, size) = if word_group { (LdKind::Ldw, Word) } else { (LdKind::Ldb, Byte) };
                    let a = c.a_operand(op, size);
                    Kind::Ld { kind, a, b: c.u8() }
                }
                3 => {
                    let kind = if word_group { LdKind::Ldzbw } else { LdKind::Ldsbw };
                    let a = c.a_operand(op, Byte);
                    Kind::Ld { kind, a, b: c.u8() }
                }
                _ => {
                    let size = if word_group { Word } else { Byte };
                    let alu = if sel == 1 { AluOp::Adc } else { AluOp::Sbb };
                    let a = c.a_operand(op, size);
                    Kind::Alu2 { op: alu, size, a, b: c.u8() }
                }
            }
        }
        0xC1 | 0xC5 | 0xCD => Kind::Illegal(op),
        0xC0..=0xC7 => {
            let size = if op < 0xC4 { Word } else { Byte };
            let a = c.a_operand(op, size);
            Kind::St { size, a, b: c.u8() }
        }
        0xC8..=0xCB => Kind::Push { a: c.a_operand(op, Word) },
        0xCC..=0xCF => Kind::Pop { a: c.a_operand(op, Word) },
        0xD0..=0xDF => {
            let disp = c.u8() as i8 as i32;
            Kind::Jcc { cond: Cond::from_low_nibble(op), target: rel(c.pc, disp) }
        }
        0xE0 => {
            let reg = c.u8();
            let disp = c.u8() as i8 as i32;
            Kind::Djnz { reg, target: rel(c.pc, disp) }
        }
        0xE7 | 0xEF => {
            let disp = c.u16() as i16 as i32;
            let target = rel(c.pc, disp);
            if op == 0xE7 {
                Kind::Jump { target }
            } else {
                Kind::Call { target }
            }
        }
        0xF0 => Kind::Ret,
        0xF1 => Kind::Reti,
        0xF2 => Kind::Pushp,
        0xF3 => Kind::Popp,
        0xF7 => Kind::IntNop,
        0xF8 => Kind::Clc,
        0xF9 => Kind::Stc,
        0xFA => Kind::Di,
        0xFB => Kind::Ei,
        0xFC => Kind::Clrvt,
        0xFF => Kind::Nop,
        // 04,0B,10 (8065 ROMBANK),14,1B-1F, E1-E6, E8-EE, F4-F6/FD (8065 BANKn), FE handled above
        _ => Kind::Illegal(op),
    }
}

// ---------------------------------------------------------------------------
// Disassembly (SAD-compatible mnemonics; operands in SAD order: destination first)

fn reg(r: u8) -> String {
    format!("R{:x}", r)
}

impl fmt::Display for AOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            AOp::Direct(r) => write!(f, "{}", reg(r)),
            AOp::Imm(v) => write!(f, "{:x}", v),
            AOp::Indirect(r) => write!(f, "[{}]", reg(r)),
            AOp::IndirectInc(r) => write!(f, "[{}++]", reg(r)),
            // Printed raw like SAD (`[R22+a6]`); the displacement is still applied signed (-0x5a).
            AOp::ShortIdx(r, d) => write!(f, "[{}+{:x}]", reg(r), d as u8),
            AOp::LongIdx(r, d) => write!(f, "[{}+{:x}]", reg(r), d),
        }
    }
}

impl Instr {
    /// Mnemonic using SAD's naming (so listings can be compared directly).
    pub fn mnemonic(&self) -> String {
        use Size::*;
        let sz = |s: Size| match s {
            Byte => "b",
            Word => "w",
            Dword => "dw",
        };
        let s = if self.signed { "s" } else { "" };
        match self.kind {
            Kind::Skip => "skip".into(),
            Kind::Unary { op, size, .. } => {
                let n = match op {
                    UnOp::Clr => "clr",
                    UnOp::Cpl => "cpl",
                    UnOp::Neg => "neg",
                    UnOp::Dec => "dec",
                    UnOp::Sex => "sex",
                    UnOp::Inc => "inc",
                };
                format!("{}{}", n, sz(size))
            }
            Kind::Shift { op, size, .. } => {
                let n = match op {
                    ShiftOp::Shr => "shr",
                    ShiftOp::Shl => "shl",
                    ShiftOp::Asr => "asr",
                };
                format!("{}{}", n, if size == Dword { "dw" } else { sz(size) })
            }
            Kind::Norm { .. } => "norm".into(),
            Kind::Sjmp { .. } => "sjmp".into(),
            Kind::Scall { .. } => "scall".into(),
            Kind::JBit { set, .. } => if set { "jb" } else { "jnb" }.into(),
            Kind::Alu3 { op, size, .. } => {
                let n = match op {
                    AluOp::And => "an3",
                    AluOp::Add => "ad3",
                    AluOp::Sub => "sb3",
                    AluOp::Mul => "ml3",
                    _ => "?3",
                };
                format!("{}{}{}", if op == AluOp::Mul { s } else { "" }, n, sz(size))
            }
            Kind::Alu2 { op, size, .. } => {
                let n = match (op, size) {
                    (AluOp::And, _) => "an2",
                    (AluOp::Add, _) => "ad2",
                    (AluOp::Sub, _) => "sb2",
                    (AluOp::Mul, _) => "ml2",
                    (AluOp::Or, _) => "or",
                    (AluOp::Xor, Byte) => "xor",
                    (AluOp::Xor, _) => "xr",
                    (AluOp::Cmp, _) => "cmp",
                    (AluOp::Div, _) => "div",
                    (AluOp::Adc, _) => "adc",
                    (AluOp::Sbb, _) => "sbb",
                };
                let p = if matches!(op, AluOp::Mul | AluOp::Div) { s } else { "" };
                format!("{}{}{}", p, n, sz(size))
            }
            Kind::Ld { kind, .. } => match kind {
                LdKind::Ldw => "ldw",
                LdKind::Ldb => "ldb",
                LdKind::Ldzbw => "ldzbw",
                LdKind::Ldsbw => "ldsbw",
            }
            .into(),
            Kind::St { size, .. } => format!("st{}", sz(size)),
            Kind::Push { .. } => "push".into(),
            Kind::Pop { .. } => "pop".into(),
            Kind::Jcc { cond, .. } => cond.mnemonic().into(),
            Kind::Djnz { .. } => "djnz".into(),
            Kind::Jump { .. } => "jump".into(),
            Kind::Call { .. } => "call".into(),
            Kind::Ret => "ret".into(),
            Kind::Reti => "reti".into(),
            Kind::Pushp => "pushp".into(),
            Kind::Popp => "popp".into(),
            Kind::Clc => "clc".into(),
            Kind::Stc => "stc".into(),
            Kind::Di => "di".into(),
            Kind::Ei => "ei".into(),
            Kind::Clrvt => "clrvt".into(),
            Kind::Nop | Kind::IntNop => "nop".into(),
            Kind::Illegal(_) => "!INV!".into(),
            Kind::Bank(n) => format!("bank{n}"),
            Kind::Retei => "retei".into(),
        }
    }

    /// Mnemonic with the 8065 ALT postfix (Ford's spelling appends it: `callalt`).
    fn full_mnemonic(&self) -> String {
        let m = self.mnemonic();
        if self.alt {
            format!("{m}alt")
        } else {
            m
        }
    }

    pub fn operands(&self) -> String {
        match self.kind {
            Kind::Unary { reg: r, .. } => reg(r),
            Kind::Shift { count, reg: r, .. } => match count {
                ShiftCount::Imm(n) => format!("{},{:x}", reg(r), n),
                ShiftCount::Reg(c) => format!("{},{}", reg(r), reg(c)),
            },
            Kind::Norm { count_reg, reg: r } => format!("{},{}", reg(count_reg), reg(r)),
            Kind::Sjmp { target } | Kind::Scall { target } | Kind::Jump { target } | Kind::Call { target } | Kind::Jcc { target, .. } => {
                format!("{:x}", target)
            }
            Kind::JBit { bit, reg: r, target, .. } => format!("B{},{},{:x}", bit, reg(r), target),
            Kind::Alu3 { a, b, d, .. } => format!("{},{},{}", reg(d), reg(b), a),
            Kind::Alu2 { a, b, .. } | Kind::Ld { a, b, .. } | Kind::St { a, b, .. } => format!("{},{}", reg(b), a),
            Kind::Push { a } | Kind::Pop { a } => format!("{}", a),
            Kind::Djnz { reg: r, target } => format!("{},{:x}", reg(r), target),
            Kind::Illegal(op) => format!("{:02x}", op),
            _ => String::new(),
        }
    }
}

impl fmt::Display for Instr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(b) = self.rombank {
            write!(f, "rombank {b:x}; ")?;
        }
        write!(f, "{:<6}{}", self.full_mnemonic(), self.operands())
    }
}

// ---------------------------------------------------------------------------
// Assembler text (`docs/plans/assembler.md` §3): the exact source `eec-asm` turns back into the
// same bytes. Numbers are `0x` hex, branch targets absolute, operand order as `operands`.

impl AOp {
    /// The operand in assembler syntax. A long index whose displacement would fit the short form
    /// carries `:l`, so it assembles back to the long form.
    pub fn asm(&self) -> String {
        match *self {
            AOp::Direct(r) => reg(r),
            AOp::Imm(v) => format!("#0x{v:x}"),
            AOp::Indirect(r) => format!("[{}]", reg(r)),
            AOp::IndirectInc(r) => format!("[{}++]", reg(r)),
            AOp::ShortIdx(r, d) if d < 0 => format!("[{}-0x{:x}]", reg(r), -(d as i16)),
            AOp::ShortIdx(r, d) => format!("[{}+0x{:x}]", reg(r), d),
            AOp::LongIdx(r, d) => {
                let force = if (-128..=127).contains(&(d as i16)) { ":l" } else { "" };
                format!("[{}+0x{:x}]{force}", reg(r), d)
            }
        }
    }
}

impl Instr {
    /// Whether the FE prefix this instruction carries changes it (SIGND before MUL/DIV).
    fn signed_applies(&self) -> bool {
        matches!(self.kind, Kind::Alu3 { op: AluOp::Mul, .. } | Kind::Alu2 { op: AluOp::Mul | AluOp::Div, .. })
    }

    /// The instruction as assembler source that `eec-asm` encodes back to `bytes` (this
    /// instruction's own bytes, `len` of them), or `None` when no source text gives exactly those
    /// bytes: an illegal opcode, F7 (not in the assembler, eectch98), an FE prefix the
    /// instruction ignores, or a ROMBANK byte with its high nibble set. Callers emit `.byte`.
    pub fn asm(&self, bytes: &[u8]) -> Option<String> {
        if matches!(self.kind, Kind::Illegal(_) | Kind::IntNop) || (self.signed && !self.signed_applies()) {
            return None;
        }
        let prefix = match self.rombank {
            Some(b) if bytes.get(1).is_some_and(|&n| n == b) => format!("rombank 0x{b:x} "),
            Some(_) => return None,
            None => String::new(),
        };
        let hex = |t: u16| format!("0x{t:x}");
        let ops = match self.kind {
            Kind::Shift { count: ShiftCount::Imm(n), reg: r, .. } => format!("{},#0x{:x}", reg(r), n),
            Kind::Sjmp { target } | Kind::Scall { target } | Kind::Jump { target } | Kind::Call { target } | Kind::Jcc { target, .. } => hex(target),
            Kind::JBit { bit, reg: r, target, .. } => format!("B{},{},{}", bit, reg(r), hex(target)),
            Kind::Alu3 { a, b, d, .. } => format!("{},{},{}", reg(d), reg(b), a.asm()),
            Kind::Alu2 { a, b, .. } | Kind::Ld { a, b, .. } | Kind::St { a, b, .. } => format!("{},{}", reg(b), a.asm()),
            Kind::Push { a } | Kind::Pop { a } => a.asm(),
            Kind::Djnz { reg: r, target } => format!("{},{}", reg(r), hex(target)),
            _ => self.operands(),
        };
        let m = self.full_mnemonic();
        Some(if ops.is_empty() { format!("{prefix}{m}") } else { format!("{prefix}{m:<6} {ops}") })
    }
}
