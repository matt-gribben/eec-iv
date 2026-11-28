//! The encoder: the inverse of `decode::decode_body` and `decode::decode_8065`. Every opcode
//! and operand rule here mirrors the decoder line for line; the round-trip tests
//! (`tests/asm_roundtrip.rs`) check every form against it.

use crate::cpu::CpuKind;

/// An operand with its values evaluated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ROp {
    Reg(u8),
    Imm(i64),
    Ind(u8),
    IndInc(u8),
    /// Indexed: register, displacement, long form.
    Idx(u8, i64, bool),
    Val(i64),
    Bit(u8),
    Str,
}

/// A fault in an instruction's form: wrong operands, an unknown mnemonic. The instruction
/// emits no bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormError {
    UnknownMnemonic(String),
    BadOperands { mnemonic: String, expected: &'static str },
    NotOnCpu { mnemonic: String, cpu: CpuKind },
    /// A shift count register must be 0x10 or above (lower bytes are immediate counts).
    CountRegister(u8),
}

/// A fault in a value: the instruction keeps its size, so layout does not depend on values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValueError {
    OutOfRange { what: &'static str, value: i64, min: i64, max: i64 },
    BranchOutOfRange { target: i64, disp: i64, min: i64, max: i64 },
}

/// Whether an indexed displacement fits the short form (EA arithmetic is 16-bit, so 0xFFA6
/// and -0x5A are the same displacement).
pub fn fits_short(disp: i64) -> bool {
    (-128..=127).contains(&((disp as u16) as i16))
}

struct Enc<'a> {
    out: Vec<u8>,
    errs: &'a mut Vec<ValueError>,
    mnemonic: &'a str,
}

impl Enc<'_> {
    fn range(&mut self, what: &'static str, v: i64, min: i64, max: i64) -> i64 {
        if v < min || v > max {
            self.errs.push(ValueError::OutOfRange { what, value: v, min, max });
        }
        v
    }
    fn bad(&self, expected: &'static str) -> FormError {
        FormError::BadOperands { mnemonic: self.mnemonic.to_string(), expected }
    }
    fn reg(&self, o: &ROp, expected: &'static str) -> Result<u8, FormError> {
        match o {
            ROp::Reg(r) => Ok(*r),
            _ => Err(self.bad(expected)),
        }
    }
    fn word(&mut self, v: i64) {
        self.out.extend_from_slice(&(v as u16).to_le_bytes());
    }

    /// Opcode `base` (mode bits 00) with its A operand. `word_imm`: an immediate is a word.
    fn a_operand(&mut self, base: u8, a: &ROp, word_imm: bool, imm_ok: bool, expected: &'static str) -> Result<(), FormError> {
        match *a {
            ROp::Reg(r) => self.out.extend_from_slice(&[base, r]),
            ROp::Imm(v) if imm_ok => {
                self.out.push(base | 1);
                if word_imm {
                    let v = self.range("immediate word", v, -0x8000, 0xFFFF);
                    self.word(v);
                } else {
                    let v = self.range("immediate byte", v, -0x80, 0xFF);
                    self.out.push(v as u8);
                }
            }
            ROp::Ind(r) => self.out.extend_from_slice(&[base | 2, r]),
            ROp::IndInc(r) => self.out.extend_from_slice(&[base | 2, r | 1]),
            ROp::Idx(r, d, long) => {
                let d = self.range("index displacement", d, -0x8000, 0xFFFF);
                if long {
                    self.out.extend_from_slice(&[base | 3, r | 1]);
                    self.word(d);
                } else {
                    if !fits_short(d) {
                        self.errs.push(ValueError::OutOfRange { what: "short index displacement", value: d, min: -128, max: 127 });
                    }
                    self.out.extend_from_slice(&[base | 3, r, d as u8]);
                }
            }
            _ => return Err(self.bad(expected)),
        }
        Ok(())
    }

    /// A branch displacement from the end of the instruction (`next`), checked against `bits`.
    fn disp(&mut self, target: &ROp, next: u16, bits: u32) -> Result<i64, FormError> {
        let ROp::Val(t) = *target else { return Err(self.bad("a target address")) };
        let t = self.range("branch target", t, 0, 0xFFFF);
        let d = ((t as u16).wrapping_sub(next)) as i16 as i64;
        let (min, max) = (-(1i64 << (bits - 1)), (1i64 << (bits - 1)) - 1);
        if d < min || d > max {
            self.errs.push(ValueError::BranchOutOfRange { target: t, disp: d, min, max });
        }
        Ok(d)
    }
}

/// `(base, alt)`: the stack mnemonics that take the 8065 ALT modifier (FE), with SAD's names.
fn strip_alt(m: &str) -> (&str, bool) {
    match m {
        "calla" => ("call", true),
        "scalla" => ("scall", true),
        "reta" => ("ret", true),
        "reteia" => ("retei", true),
        "pusha" | "pushwa" => ("push", true),
        "popa" | "popwa" => ("pop", true),
        "pushpa" => ("pushp", true),
        "poppa" => ("popp", true),
        _ => match m.strip_suffix("alt") {
            Some(b @ ("call" | "scall" | "ret" | "retei" | "push" | "pop" | "pushp" | "popp" | "pushw" | "popw")) => (b, true),
            _ => (m, false),
        },
    }
}

/// `(base, signed)`: the SIGND multiply and divide forms.
fn strip_signed(m: &str) -> (&str, bool) {
    match m {
        "sml2w" | "sml2b" | "sml3w" | "sml3b" | "sdivw" | "sdivb" => (&m[1..], true),
        _ => (m, false),
    }
}

/// Encode one instruction (without a ROMBANK prefix) at `pc`. Form faults are errors; value
/// faults are pushed onto `errs` and the bytes keep their size.
pub fn encode(mnemonic: &str, ops: &[ROp], cpu: CpuKind, pc: u16, errs: &mut Vec<ValueError>) -> Result<Vec<u8>, FormError> {
    let (m, alt) = strip_alt(mnemonic);
    let (m, signed) = strip_signed(m);
    let is65 = cpu == CpuKind::I8065;
    let not_on = || FormError::NotOnCpu { mnemonic: mnemonic.to_string(), cpu };
    if alt && !is65 {
        return Err(not_on());
    }
    let mut e = Enc { out: Vec::new(), errs, mnemonic };
    if alt || signed {
        e.out.push(0xFE);
    }
    let unary = |m: &str| -> Option<u8> {
        Some(match m {
            "clrw" => 0x01,
            "cplw" => 0x02,
            "negw" => 0x03,
            "decw" => 0x05,
            "sexw" => 0x06,
            "incw" => 0x07,
            "clrb" => 0x11,
            "cplb" => 0x12,
            "negb" => 0x13,
            "decb" => 0x15,
            "sexb" => 0x16,
            "incb" => 0x17,
            _ => return None,
        })
    };
    let shift = |m: &str| -> Option<u8> {
        Some(match m {
            "shrw" => 0x08,
            "shlw" => 0x09,
            "asrw" => 0x0A,
            "shrdw" => 0x0C,
            "shldw" => 0x0D,
            "asrdw" => 0x0E,
            "shrb" => 0x18,
            "shlb" => 0x19,
            "asrb" => 0x1A,
            _ => return None,
        })
    };
    // Three-operand group (D,B,A) and two-operand groups (B,A): base opcode, word operand.
    let alu3 = |m: &str| -> Option<(u8, bool)> {
        Some(match m {
            "an3w" => (0x40, true),
            "ad3w" => (0x44, true),
            "sb3w" => (0x48, true),
            "ml3w" => (0x4C, true),
            "an3b" => (0x50, false),
            "ad3b" => (0x54, false),
            "sb3b" => (0x58, false),
            "ml3b" => (0x5C, false),
            _ => return None,
        })
    };
    let alu2 = |m: &str| -> Option<(u8, bool)> {
        Some(match m {
            "an2w" => (0x60, true),
            "ad2w" => (0x64, true),
            "sb2w" => (0x68, true),
            "ml2w" => (0x6C, true),
            "an2b" => (0x70, false),
            "ad2b" => (0x74, false),
            "sb2b" => (0x78, false),
            "ml2b" => (0x7C, false),
            "orw" => (0x80, true),
            "xrw" | "xorw" => (0x84, true),
            "cmpw" => (0x88, true),
            "divw" => (0x8C, true),
            "orb" => (0x90, false),
            "xorb" | "xrb" => (0x94, false),
            "cmpb" => (0x98, false),
            "divb" => (0x9C, false),
            "ldw" => (0xA0, true),
            "adcw" => (0xA4, true),
            "sbbw" => (0xA8, true),
            "ldb" => (0xB0, false),
            "adcb" => (0xB4, false),
            "sbbb" => (0xB8, false),
            _ => return None,
        })
    };
    let cond = |m: &str| -> Option<u8> {
        let names = ["jnst", "jleu", "jgt", "jnc", "jnvt", "jnv", "jge", "jne", "jst", "jgtu", "jle", "jc", "jvt", "jv", "jlt", "je"];
        names.iter().position(|&n| n == m).map(|i| 0xD0 | i as u8)
    };
    let muldiv = matches!(m, "ml3w" | "ml3b" | "ml2w" | "ml2b" | "divw" | "divb");
    if signed && !muldiv {
        return Err(FormError::UnknownMnemonic(mnemonic.to_string()));
    }
    let n = ops.len();
    if let Some(op) = unary(m) {
        let [r] = ops else { return Err(e.bad("R")) };
        let r = e.reg(r, "R")?;
        e.out.extend_from_slice(&[op, r]);
    } else if let Some(op) = shift(m) {
        let [r, c] = ops else { return Err(e.bad("R,#count or R,Rcount")) };
        let r = e.reg(r, "R,#count or R,Rcount")?;
        let count = match *c {
            ROp::Imm(v) | ROp::Val(v) => e.range("shift count", v, 0, 15) as u8 & 0x0F,
            ROp::Reg(c) if c >= 0x10 => c,
            ROp::Reg(c) => return Err(FormError::CountRegister(c)),
            _ => return Err(e.bad("R,#count or R,Rcount")),
        };
        e.out.extend_from_slice(&[op, count, r]);
    } else if m == "norm" {
        let [c, r] = ops else { return Err(e.bad("Rcount,R")) };
        let (c, r) = (e.reg(c, "Rcount,R")?, e.reg(r, "Rcount,R")?);
        e.out.extend_from_slice(&[0x0F, c, r]);
    } else if let Some((base, word)) = alu3(m) {
        let [d, b, a] = ops else { return Err(e.bad("Rd,Rb,A")) };
        let (d, b) = (e.reg(d, "Rd,Rb,A")?, e.reg(b, "Rd,Rb,A")?);
        e.a_operand(base, a, word, true, "Rd,Rb,A")?;
        e.out.extend_from_slice(&[b, d]);
    } else if let Some((base, word)) = alu2(m) {
        let [b, a] = ops else { return Err(e.bad("Rb,A")) };
        let b = e.reg(b, "Rb,A")?;
        e.a_operand(base, a, word, true, "Rb,A")?;
        e.out.push(b);
    } else if m == "ldzbw" || m == "ldsbw" {
        let [b, a] = ops else { return Err(e.bad("Rb,A")) };
        let b = e.reg(b, "Rb,A")?;
        e.a_operand(if m == "ldzbw" { 0xAC } else { 0xBC }, a, false, true, "Rb,A")?;
        e.out.push(b);
    } else if m == "stw" || m == "stb" {
        let [b, a] = ops else { return Err(e.bad("Rb,A (A not immediate)")) };
        let b = e.reg(b, "Rb,A (A not immediate)")?;
        e.a_operand(if m == "stw" { 0xC0 } else { 0xC4 }, a, false, false, "Rb,A (A not immediate)")?;
        e.out.push(b);
    } else if m == "push" || m == "pushw" {
        let [a] = ops else { return Err(e.bad("A")) };
        e.a_operand(0xC8, a, true, true, "A")?;
    } else if m == "pop" || m == "popw" {
        let [a] = ops else { return Err(e.bad("A (not immediate)")) };
        e.a_operand(0xCC, a, true, false, "A (not immediate)")?;
    } else if m == "sjmp" || m == "scall" {
        let [t] = ops else { return Err(e.bad("target")) };
        let next = pc.wrapping_add(e.out.len() as u16 + 2);
        let d = e.disp(t, next, 11)?;
        let base = if m == "sjmp" { 0x20 } else { 0x28 };
        e.out.extend_from_slice(&[base | ((d >> 8) as u8 & 7), d as u8]);
    } else if m == "jb" || m == "jnb" {
        let (bit, r, t) = match ops {
            [ROp::Bit(b), r, t] => (*b as i64, r, t),
            [r @ ROp::Reg(_), ROp::Val(b) | ROp::Imm(b), t] => (*b, r, t),
            _ => return Err(e.bad("Bn,R,target or R,n,target")),
        };
        let r = e.reg(r, "Bn,R,target")?;
        let bit = e.range("bit number", bit, 0, 7) as u8 & 7;
        let next = pc.wrapping_add(e.out.len() as u16 + 3);
        let d = e.disp(t, next, 8)?;
        e.out.extend_from_slice(&[if m == "jb" { 0x38 } else { 0x30 } | bit, r, d as u8]);
    } else if let Some(op) = cond(m) {
        let [t] = ops else { return Err(e.bad("target")) };
        let next = pc.wrapping_add(e.out.len() as u16 + 2);
        let d = e.disp(t, next, 8)?;
        e.out.extend_from_slice(&[op, d as u8]);
    } else if m == "djnz" {
        let [r, t] = ops else { return Err(e.bad("R,target")) };
        let r = e.reg(r, "R,target")?;
        let next = pc.wrapping_add(e.out.len() as u16 + 3);
        let d = e.disp(t, next, 8)?;
        e.out.extend_from_slice(&[0xE0, r, d as u8]);
    } else if m == "jump" || m == "call" {
        let [t] = ops else { return Err(e.bad("target")) };
        let next = pc.wrapping_add(e.out.len() as u16 + 3);
        let d = e.disp(t, next, 16)?;
        e.out.push(if m == "jump" { 0xE7 } else { 0xEF });
        e.word(d);
    } else {
        let op = match m {
            "skip" => 0x00,
            "ret" => 0xF0,
            "reti" => 0xF1,
            "retei" if is65 => 0xF1,
            "pushp" => 0xF2,
            "popp" => 0xF3,
            "clc" => 0xF8,
            "stc" => 0xF9,
            "di" => 0xFA,
            "ei" => 0xFB,
            "clrvt" => 0xFC,
            "nop" => 0xFF,
            "bank0" if is65 => 0xF4,
            "bank1" if is65 => 0xF5,
            "bank2" if is65 => 0xF6,
            "bank3" if is65 => 0xFD,
            "retei" | "bank0" | "bank1" | "bank2" | "bank3" => return Err(not_on()),
            _ => return Err(FormError::UnknownMnemonic(mnemonic.to_string())),
        };
        if n != 0 {
            return Err(e.bad("no operands"));
        }
        e.out.push(op);
    }
    if alt && !matches!(e.out[1], 0x28..=0x2F | 0xC8..=0xCF | 0xEF | 0xF0..=0xF3) {
        return Err(FormError::UnknownMnemonic(mnemonic.to_string()));
    }
    Ok(e.out)
}
