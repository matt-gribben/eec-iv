//! Intel/Ford 8065 (EEC-V) execution: the instruction semantics of `cpu.rs` with the 8065's
//! register banks, memory banks, prefixes, stack pointers and flag rules.
//!
//! Sources: Ford *EEC-IV Custom IC Architecture & Hardware Reference* chapter 6 ("HWREF") and the
//! Ford *Software Manual* ("SWMAN"), as cited per item; `docs/plans/eec-v.md` §3.1-§3.2.
//!
//! - **C1 stacks.** SP is the word at 0x20 and ASP the word at 0x22, always read in RAM bank 0
//!   (FACT: HWREF Table 6-5, Table 6-6 note 3, §6-5.3.6). The stack body is a 16-bit address:
//!   below 0x400 on chip (bank from A9-A8), otherwise external memory in the stack bank.
//! - **C2 instructions.** ROMBANK (`10 nn`, +2 bytes, +4 states), BANK0-3, RETEI, and ALT before
//!   a stack instruction (FACT: SWMAN 3-3/3-4, HWREF §6-5.13.3); decoded by
//!   [`crate::decode::decode_8065`].
//! - **C3 PSW.** I (15), 1 (14), MB3-0 (13-10), RB1-0 (9-8), then the 8061 flags; reset value
//!   0x6000 (FACT: HWREF Fig 6-5, Table 6-7, §6-5.13.6). PUSHP/POPP carry MB and RB.
//! - **C4 register file.** Table 6-6 (FACT): byte-direct references, address pointers and shift
//!   counts use bank PSW.RB; word and double-word direct references use the pair chosen by PSW
//!   bit 9, with A0 choosing the odd bank of the pair ([`WordDirectA0`] selects the P3M variant).
//! - **C5 flags.** Multiply clears V and copies C into ST (FACT: SWMAN Table 3-4 "Multiply: The
//!   V-flag is ... cleared (8065)", ML2W page "ST: Set to state of C-flag from previous
//!   instruction"). Divide sets V by the 8065 rule and N from the quotient (see [`Cpu::div65`]).
//!   NORM: Z from the most significant word, V cleared, C unchanged (FACT: SWMAN NORM page), N
//!   from bit 31 (Ford: "indeterminate"; INFERENCE).
//! - **M1 banking.** A ROMBANK-prefixed taken conditional branch loads PSW.MB at its end; an
//!   unconditional branch, call or return switches the fetch bank at once and PSW.MB one
//!   instruction later; after POPP the restored MB drives fetch only after the next taken branch
//!   (FACT: HWREF §6-5.13.1.4, §6-5.13.3; "taken" for the POPP case is INFERENCE). A POPP right
//!   after a ROMBANK-prefixed unconditional branch keeps its own MB, overriding the pending one
//!   (INFERENCE; silicon UNKNOWN).
//! - **C6 interrupts.** After each instruction a source both pending and unmasked
//!   ([`crate::periph65::Irq65`]) is taken while PSW.I is set and no hold-off applies
//!   ([`holdoff65`]): the vector `0x2010 + 2p` in the current program bank, PC pushed on SP,
//!   PSW.I cleared, the pending bit cleared; 21 states with the stack on chip, 23 off it (FACT:
//!   HWREF 6-5.15.1, Table 6-26; io-timing.md §2.7). No in-service level.

use crate::bus65::{Space, WordDirectA0};
use crate::cpu::{base_states, Cpu, Event};
use crate::decode::{decode_8065, AOp, AluOp, Instr, Kind, LdKind, ShiftCount, Size, UnOp};

/// Stack pointer and alternate stack pointer (RAM bank 0).
pub const SP65: u16 = 0x0020;
pub const ASP65: u16 = 0x0022;

/// 8065 CPU state that the 8061 does not have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Regs65 {
    /// PSW bits 9-8: on-chip RAM bank for byte-direct references.
    pub rb: u8,
    /// PSW bits 13-10: program bank.
    pub mb: u8,
    /// A ROMBANK-prefixed unconditional branch: PSW.MB takes this value at the end of the next
    /// instruction.
    pub pending_mb: Option<u8>,
    /// POPP restored PSW.MB while the fetch latch still held another bank: the latch follows
    /// at the next taken branch.
    pub popp_mb: Option<u8>,
    /// The instruction being executed reached an operand at 0x0400 or above (external), or its
    /// stack body was there: the 8065's external cost terms ([`external_states`]).
    pub ext_operand: bool,
    pub ext_stack: bool,
}

#[derive(Clone, Copy)]
enum Loc {
    /// A register-direct operand, at the address [`Cpu::rmap`] gave.
    Reg(u16),
    Mem(u16),
    Imm(u32),
}

impl Cpu {
    /// 8065 PSW image (FACT: HWREF Fig 6-5).
    pub fn psw65(&self) -> u16 {
        (self.f.psw() & 0x80FF) | 0x4000 | ((self.r65.mb as u16 & 0xF) << 10) | ((self.r65.rb as u16 & 3) << 8)
    }

    fn set_psw65(&mut self, w: u16) {
        self.f.set_psw(w);
        self.r65.rb = ((w >> 8) & 3) as u8;
        self.r65.mb = ((w >> 10) & 0xF) as u8;
    }

    /// Reset of the 8065-only state: PSW 0x6000 (bank 8, RAM bank 0), expansion off, bank
    /// select 0 (FACT: HWREF §6-5.3.7, §6-5.13.6).
    pub(crate) fn reset_8065(&mut self) {
        self.r65 = Regs65 { mb: 8, ..Regs65::default() };
        if let Some(x) = self.bus.x65.as_deref_mut() {
            x.reset();
        }
    }

    /// The bank instructions are fetched from now (bank 8 while expansion is off).
    pub fn fetch_bank(&self) -> u8 {
        self.bus.x65.as_deref().map_or(8, |x| x.bank_for(Space::Fetch))
    }

    /// Decode the 8065 instruction at `addr` in `bank`, without side effects.
    pub fn decode_in_bank(&self, bank: u8, addr: u16) -> Instr {
        decode_8065(addr, |a| self.bus.peek65(bank, a))
    }

    // ------------------------------------------------------------- register file (Table 6-6)

    /// Physical on-chip address of an 8-bit register-direct reference of `size`.
    ///
    /// A word or double-word result is even, except in one case: with
    /// [`WordDirectA0::IgnoredEvenBank`] (the P3M module), an odd register below 0x24 in RAM
    /// bank pair 0/1 is returned odd, and [`Cpu::rd_reg`]/[`Cpu::wr_reg`] treat it as a byte
    /// reference to that SFR (see there).
    fn rmap(&mut self, r: u8, size: Size) -> u16 {
        let rb = self.r65.rb;
        match size {
            Size::Byte => (rb as u16) << 8 | r as u16,
            Size::Word | Size::Dword => {
                let odd = r & 1;
                let x = self.bus.x65.as_deref_mut().expect("8065");
                if odd != 0 {
                    x.stats.odd_word_direct += 1;
                }
                let bank = match x.word_direct_a0 {
                    WordDirectA0::SelectsOddBank => (rb & 2) | odd,
                    WordDirectA0::IgnoredEvenBank if odd != 0 && rb & 2 == 0 && r < 0x24 => return r as u16,
                    WordDirectA0::IgnoredEvenBank => rb & 2,
                };
                (bank as u16) << 8 | (r & 0xFE) as u16
            }
        }
    }

    /// Physical address of an address-pointer register (byte-direct bank rule).
    fn ptr_addr(&self, r: u8) -> u16 {
        (self.r65.rb as u16) << 8 | (r & 0xFE) as u16
    }

    fn ptr(&mut self, r: u8) -> u16 {
        let a = self.ptr_addr(r);
        self.bus.read65w(a, Space::Data)
    }

    fn rd65(&mut self, addr: u16, size: Size) -> u32 {
        match size {
            Size::Byte => self.bus.read65(addr, Space::Data) as u32,
            Size::Word => self.bus.read65w(addr, Space::Data) as u32,
            Size::Dword => self.bus.read65w(addr, Space::Data) as u32 | (self.bus.read65w(addr.wrapping_add(2), Space::Data) as u32) << 16,
        }
    }

    fn wr65(&mut self, addr: u16, size: Size, v: u32) {
        match size {
            Size::Byte => self.bus.write65(addr, v as u8, Space::Data),
            Size::Word => self.bus.write65w(addr, v as u16, Space::Data),
            Size::Dword => {
                self.bus.write65w(addr, v as u16, Space::Data);
                self.bus.write65w(addr.wrapping_add(2), (v >> 16) as u16, Space::Data);
            }
        }
    }

    /// Read a register-direct operand at `addr` (from [`Cpu::rmap`]).
    ///
    /// An odd word address here is the P3M case: the reference reaches the odd SFR byte alone,
    /// and reads back as that byte with 0xFF above it (a double word: two such words, at `addr`
    /// and `addr + 2`). INFERENCE from the P3M log of `0x100_v002` ("... 15-32-30 P3M.xls"):
    /// 9 of its 10 results fit this rule. Five fit with no input levels: R102 0xFFFC (BIDI
    /// 111111XX), R10C 0xFF00, R110 0x1FE00 (bank select 0, times 2), R11A 0xC448 (0xFF1E -
    /// 0x3AD6: used slot count 0x1E) and R11E 0xFF64. Four more fit with the input levels the log
    /// implies: R118, R11C/R108, R10A and R114. No logged result uses a double word: the
    /// double-word form extends the word rule without evidence (INFERENCE, unbacked), and
    /// `tests/eec_v_core.rs` pins what it does.
    fn rd_reg(&mut self, addr: u16, size: Size) -> u32 {
        if size == Size::Byte || addr & 1 == 0 {
            return self.rd65(addr, size);
        }
        let lo = 0xFF00 | self.bus.read65(addr, Space::Data) as u32;
        match size {
            Size::Dword => lo | (0xFF00 | self.bus.read65(addr + 2, Space::Data) as u32) << 16,
            _ => lo,
        }
    }

    /// Write a register-direct operand at `addr` (from [`Cpu::rmap`]). In the P3M case (odd word
    /// address) only the low byte is written, to the odd SFR (INFERENCE, as [`Cpu::rd_reg`]; a
    /// double word also writes its third byte to `addr + 2`).
    fn wr_reg(&mut self, addr: u16, size: Size, v: u32) {
        if size == Size::Byte || addr & 1 == 0 {
            return self.wr65(addr, size, v);
        }
        self.bus.write65(addr, v as u8, Space::Data);
        if size == Size::Dword {
            self.bus.write65(addr + 2, (v >> 16) as u8, Space::Data);
        }
    }

    /// Read register-direct operand `r` of `size`.
    fn reg(&mut self, r: u8, size: Size) -> u32 {
        let a = self.rmap(r, size);
        self.rd_reg(a, size)
    }

    fn set_reg(&mut self, r: u8, size: Size, v: u32) {
        let a = self.rmap(r, size);
        self.wr_reg(a, size, v);
    }

    fn resolve65(&mut self, a: AOp, size: Size) -> (Loc, Option<u8>) {
        match a {
            AOp::Direct(r) => (Loc::Reg(self.rmap(r, size)), None),
            AOp::Imm(v) => (Loc::Imm(v as u32), None),
            AOp::Indirect(r) => {
                let a = self.ptr(r);
                self.mem_loc(a, None)
            }
            AOp::IndirectInc(r) => {
                let a = self.ptr(r);
                self.mem_loc(a, Some(r))
            }
            AOp::ShortIdx(r, d) => {
                let a = self.ptr(r).wrapping_add(d as i16 as u16);
                self.mem_loc(a, None)
            }
            AOp::LongIdx(r, d) => {
                let a = self.ptr(r).wrapping_add(d);
                self.mem_loc(a, None)
            }
        }
    }

    /// A memory operand at `addr`, marked external at 0x0400 and above (A10-A15 set).
    fn mem_loc(&mut self, addr: u16, inc: Option<u8>) -> (Loc, Option<u8>) {
        if addr >= 0x400 {
            self.r65.ext_operand = true;
        }
        (Loc::Mem(addr), inc)
    }

    fn post_inc65(&mut self, inc: Option<u8>, size: Size) {
        if let Some(r) = inc {
            let v = self.ptr(r).wrapping_add(size.bytes());
            let a = self.ptr_addr(r);
            self.bus.write65w(a, v, Space::Data);
        }
    }

    fn read_a65(&mut self, a: AOp, size: Size) -> u32 {
        let (loc, inc) = self.resolve65(a, size);
        let v = match loc {
            Loc::Reg(addr) => self.rd_reg(addr, size),
            Loc::Mem(addr) => self.rd65(addr, size),
            Loc::Imm(v) => v & size.mask(),
        };
        self.post_inc65(inc, size);
        v
    }

    fn write_a65(&mut self, a: AOp, size: Size, v: u32) {
        let (loc, inc) = self.resolve65(a, size);
        match loc {
            Loc::Reg(addr) => self.wr_reg(addr, size, v),
            Loc::Mem(addr) => self.wr65(addr, size, v),
            Loc::Imm(_) => {}
        }
        self.post_inc65(inc, size);
    }

    // ------------------------------------------------------------- stacks (C1)

    fn push65(&mut self, v: u16, alt: bool) {
        let spa = if alt { ASP65 } else { SP65 };
        let sp = self.bus.read65w(spa, Space::Data).wrapping_sub(2);
        self.r65.ext_stack |= sp >= 0x400;
        self.bus.write65w(spa, sp, Space::Data);
        self.bus.write65w(sp, v, Space::Stack);
    }

    fn pop65(&mut self, alt: bool) -> u16 {
        let spa = if alt { ASP65 } else { SP65 };
        let sp = self.bus.read65w(spa, Space::Data);
        self.r65.ext_stack |= sp >= 0x400;
        let v = self.bus.read65w(sp, Space::Stack);
        self.bus.write65w(spa, sp.wrapping_add(2), Space::Data);
        v
    }

    // ------------------------------------------------------------- 8065 flag rules (C5)

    /// Multiply: the 8061 product; V cleared, ST takes the old C (FACT: SWMAN Table 3-4, ML2W).
    fn mul65(&mut self, b: u32, a: u32, size: Size, signed: bool) -> u32 {
        let r = self.mul(b, a, size, signed);
        self.f.v = false;
        self.f.st = self.f.c;
        r
    }

    /// Divide. Quotient and remainder as on the 8061. Flags (FACT: SWMAN Table 3-4, DIVB/DIVW):
    /// - unsigned V: the high half of the dividend >= divisor;
    /// - signed V: |high half of the dividend| >= int(|divisor| / 2), Ford's stated condition
    ///   (its gloss "the true quotient would exceed 127 / 32,767" is not exactly the same set; the
    ///   stated condition is used);
    /// - N "set correctly" (HWREF 8-8): the sign of the true quotient for a signed divide, 0 for
    ///   an unsigned one (INFERENCE: the sign of the truncated quotient; 0 for unsigned).
    /// - Divide by zero: V = 1, quotient all ones (UNKNOWN silicon behaviour, as on the 8061 path).
    /// - A consequence of the stated signed rule: a signed divide by 1 or -1 always sets V
    ///   (int(1 / 2) = 0). Whether the silicon does so is UNKNOWN.
    pub(crate) fn div65(&mut self, dividend: u32, divisor: u32, size: Size, signed: bool) -> (u32, u32) {
        let m = size.mask();
        let bits = if size == Size::Byte { 8 } else { 16 };
        let divisor = divisor & m;
        let dividend = dividend & if bits == 8 { 0xFFFF } else { 0xFFFF_FFFF };
        let set_v = |c: &mut Cpu, v: bool| {
            c.f.v = v;
            if v {
                c.f.vt = true;
            }
        };
        if divisor == 0 {
            set_v(self, true);
            return (m, dividend & m);
        }
        if signed {
            let n = if bits == 8 { dividend as u16 as i16 as i64 } else { dividend as i32 as i64 };
            let d = Cpu::sext(divisor, size);
            let hi = Cpu::sext(dividend >> bits, size).abs();
            set_v(self, hi >= d.abs() / 2);
            let q = n / d;
            self.f.n = q < 0;
            (q as u32 & m, (n % d) as u32 & m)
        } else {
            let n = dividend as u64;
            let d = divisor as u64;
            set_v(self, (n >> bits) >= d);
            self.f.n = false;
            (((n / d) as u32) & m, ((n % d) as u32) & m)
        }
    }

    // ------------------------------------------------------------- execution

    /// Execute one 8065 instruction (a ROMBANK prefix and an ALT modifier count with the
    /// instruction they modify). Interrupts are never taken (plan phase V1).
    pub(crate) fn step_8065(&mut self) -> Event {
        let fb = self.fetch_bank();
        {
            let x = self.bus.x65.as_deref_mut().expect("8065");
            let absent = !x.has_bank(fb);
            if self.pc < 0x2000 {
                x.stats.fetch_outside_rom += 1;
            }
            if (self.pc < 0x2000 || absent) && x.stats.first_bad_fetch.is_none() {
                x.stats.first_bad_fetch = Some((fb, self.pc));
            }
        }
        let ins = self.decode_in_bank(fb, self.pc);
        if self.bus.tap.is_some() {
            self.bus.set_tap_pc(fb, ins.addr);
        }
        let mut apply_mb = self.r65.pending_mb.take();
        if ins.alt {
            // ALT is its own instruction to the hardware, so a pending PSW.MB update lands before
            // the modified instruction (FACT: HWREF 6-69, "An ALT-modified PUSHP instruction
            // cannot be the 1st instruction executed following a ROMBANK-prefixed unconditional
            // branch").
            if let Some(m) = apply_mb.take() {
                self.r65.mb = m;
            }
        }
        let next = self.pc.wrapping_add(ins.len as u16);
        self.pc = next;
        let mut cost = base_states(&ins);
        if ins.rombank.is_some() {
            cost += 4;
        }
        if ins.alt {
            // INFERENCE: a one-byte modifier costs what the one-byte SIGND prefix costs.
            cost += 4;
        }
        let mut event = Event::None;
        let mut taken = false;
        self.stats.instructions += 1;
        {
            let x = self.bus.x65.as_deref_mut().expect("8065");
            if let Some(b) = ins.rombank {
                x.stats.rombank[b as usize] += 1;
            }
            if ins.alt {
                x.stats.alt += 1;
            }
            x.rombank = ins.rombank;
        }

        match ins.kind {
            Kind::Skip => self.pc = next.wrapping_add(1),
            Kind::Nop | Kind::IntNop => {}
            Kind::Illegal(op) => {
                self.stats.illegal += 1;
                event = Event::Illegal { addr: ins.addr, op };
            }
            Kind::Bank(n) => {
                self.r65.rb = n & 3;
                self.bus.x65.as_deref_mut().expect("8065").stats.bankn[n as usize & 3] += 1;
            }
            Kind::Unary { op, size, reg } => match op {
                UnOp::Clr => {
                    let a = self.rmap(reg, size);
                    let _ = self.rd_reg(a, size);
                    self.wr_reg(a, size, 0);
                    self.f.z = true;
                    self.f.n = false;
                    self.f.v = false;
                    self.f.c = false;
                }
                UnOp::Cpl => {
                    let a = self.rmap(reg, size);
                    let r = !self.rd_reg(a, size) & size.mask();
                    self.wr_reg(a, size, r);
                    self.set_zn_logic(r, size);
                }
                UnOp::Neg | UnOp::Inc | UnOp::Dec => {
                    let a = self.rmap(reg, size);
                    let x = self.rd_reg(a, size);
                    let r = match op {
                        UnOp::Neg => self.sub(0, x, 1, size),
                        UnOp::Inc => self.add(x, 1, 0, size),
                        _ => self.sub(x, 1, 1, size),
                    };
                    self.wr_reg(a, size, r);
                }
                UnOp::Sex => {
                    let (src, dst) = if size == Size::Byte { (Size::Byte, Size::Word) } else { (Size::Word, Size::Dword) };
                    let v = self.reg(reg, src);
                    let r = Cpu::sext(v, src) as u32 & dst.mask();
                    self.set_reg(reg, dst, r);
                    self.set_zn_logic(r, dst);
                }
            },
            Kind::Shift { op, size, count, reg } => {
                let n = match count {
                    ShiftCount::Imm(n) => n as u32,
                    ShiftCount::Reg(r) => self.reg(r, Size::Byte) & 0x1F,
                };
                cost += n;
                let v = self.reg(reg, size);
                let r = self.shift(op, size, n, v);
                self.set_reg(reg, size, r);
            }
            Kind::Norm { count_reg, reg } => {
                let mut v = self.reg(reg, Size::Dword);
                let orig = v;
                let mut n = 0u32;
                while n < 31 && v & 0x8000_0000 == 0 {
                    v <<= 1;
                    n += 1;
                }
                if orig == 0 {
                    v = 0;
                }
                cost += n;
                self.set_reg(reg, Size::Dword, v);
                self.set_reg(count_reg, Size::Byte, n);
                self.f.z = v >> 16 == 0;
                self.f.n = v & 0x8000_0000 != 0;
                self.f.v = false;
            }
            Kind::Sjmp { target } | Kind::Jump { target } => {
                self.pc = target;
                taken = true;
            }
            Kind::Scall { target } | Kind::Call { target } => {
                self.push65(next, ins.alt);
                self.pc = target;
                taken = true;
            }
            Kind::JBit { set, bit, reg, target } => {
                let b = self.reg(reg, Size::Byte) >> bit & 1 != 0;
                if b == set {
                    self.pc = target;
                    cost += 4;
                    taken = true;
                }
            }
            Kind::Jcc { cond, target } => {
                if self.cond(cond) {
                    self.pc = target;
                    cost += 4;
                    taken = true;
                }
            }
            Kind::Djnz { reg, target } => {
                let v = (self.reg(reg, Size::Byte) as u8).wrapping_sub(1);
                self.set_reg(reg, Size::Byte, v as u32);
                if v != 0 {
                    self.pc = target;
                    cost += 4;
                    taken = true;
                }
            }
            Kind::Alu3 { op, size, a, b, d } => {
                let av = self.read_a65(a, size);
                let bv = self.reg(b, size);
                if op == AluOp::Mul {
                    let dsize = if size == Size::Byte { Size::Word } else { Size::Dword };
                    let r = self.mul65(bv, av, size, ins.signed);
                    self.set_reg(d, dsize, r & dsize.mask());
                } else {
                    let r = self.alu(op, bv, av, size);
                    self.set_reg(d, size, r);
                }
            }
            Kind::Alu2 { op, size, a, b } => {
                let av = self.read_a65(a, size);
                let dsize = if size == Size::Byte { Size::Word } else { Size::Dword };
                match op {
                    AluOp::Mul => {
                        let bv = self.reg(b, size);
                        let r = self.mul65(bv, av, size, ins.signed);
                        self.set_reg(b, dsize, r & dsize.mask());
                    }
                    AluOp::Div => {
                        let dividend = self.reg(b, dsize);
                        let (q, r) = self.div65(dividend, av, size, ins.signed);
                        self.set_reg(b, size, q);
                        self.set_reg(b.wrapping_add(size.bytes() as u8), size, r);
                    }
                    AluOp::Cmp => {
                        let bv = self.reg(b, size);
                        self.sub(bv, av, 1, size);
                    }
                    _ => {
                        let bv = self.reg(b, size);
                        let r = self.alu(op, bv, av, size);
                        self.set_reg(b, size, r);
                    }
                }
            }
            Kind::Ld { kind, a, b } => match kind {
                LdKind::Ldw => {
                    let v = self.read_a65(a, Size::Word);
                    self.set_reg(b, Size::Word, v);
                }
                LdKind::Ldb => {
                    let v = self.read_a65(a, Size::Byte);
                    self.set_reg(b, Size::Byte, v);
                }
                LdKind::Ldzbw => {
                    let v = self.read_a65(a, Size::Byte);
                    self.set_reg(b, Size::Word, v);
                }
                LdKind::Ldsbw => {
                    let v = self.read_a65(a, Size::Byte);
                    self.set_reg(b, Size::Word, v as u8 as i8 as i16 as u16 as u32);
                }
            },
            Kind::St { size, a, b } => {
                let v = self.reg(b, size);
                self.write_a65(a, size, v);
            }
            Kind::Push { a } => {
                let v = self.read_a65(a, Size::Word);
                self.push65(v as u16, ins.alt);
            }
            Kind::Pop { a } => {
                let v = self.pop65(ins.alt);
                self.write_a65(a, Size::Word, v as u32);
            }
            Kind::Ret => {
                self.pc = self.pop65(ins.alt);
                taken = true;
            }
            Kind::Reti | Kind::Retei => {
                self.pc = self.pop65(ins.alt);
                self.f.i = true;
                taken = true;
                self.bus.x65.as_deref_mut().expect("8065").stats.retei += 1;
            }
            Kind::Pushp => {
                let p = self.psw65();
                self.push65(p, ins.alt);
            }
            Kind::Popp => {
                let w = self.pop65(ins.alt);
                self.set_psw65(w);
            }
            Kind::Clc => self.f.c = false,
            Kind::Stc => self.f.c = true,
            Kind::Di => self.f.i = false,
            Kind::Ei => self.f.i = true,
            Kind::Clrvt => self.f.vt = false,
        }
        if ins.signed && !matches!(ins.kind, Kind::Alu2 { op: AluOp::Mul | AluOp::Div, .. } | Kind::Alu3 { op: AluOp::Mul, .. }) {
            self.stats.signed_prefix_misuse += 1;
        }

        // Program bank selection (M1).
        let conditional = matches!(ins.kind, Kind::Jcc { .. } | Kind::JBit { .. } | Kind::Djnz { .. });
        {
            let x = self.bus.x65.as_deref_mut().expect("8065");
            x.rombank = None;
            match (ins.rombank, taken) {
                (Some(n), true) => {
                    x.fetch_bank = n;
                    x.stats.bank_switches += 1;
                    if conditional {
                        self.r65.mb = n;
                    } else {
                        self.r65.pending_mb = Some(n);
                    }
                    self.r65.popp_mb = None;
                }
                (None, true) => {
                    if let Some(m) = self.r65.popp_mb.take() {
                        x.fetch_bank = m;
                    }
                }
                _ => {}
            }
            if matches!(ins.kind, Kind::Popp) {
                self.r65.popp_mb = (x.fetch_bank != self.r65.mb).then_some(self.r65.mb);
            }
        }
        // POPP as the first instruction after a ROMBANK-prefixed unconditional branch: POPP's MB
        // wins and drives fetch from the next taken branch, as it does when ALT has already
        // applied the pending value (INFERENCE; HWREF 6-69 forbids only ROMBANK and ALT PUSHP
        // there, and the silicon behaviour is UNKNOWN). Either way PSW.MB and the fetch latch
        // then agree.
        if let Some(m) = apply_mb {
            if !matches!(ins.kind, Kind::Popp) {
                self.r65.mb = m;
            }
        }

        cost += external_states(&ins, std::mem::take(&mut self.r65.ext_operand), std::mem::take(&mut self.r65.ext_stack));
        if self.clock65(cost) {
            return Event::WatchdogReset;
        }
        let timer_read = std::mem::take(&mut self.bus.x65.as_deref_mut().expect("8065").timer_low_read);
        self.irq_holdoff = self.irq_holdoff.saturating_sub(1).max(holdoff65(&ins, timer_read));
        if self.irq_holdoff == 0 && self.f.i {
            if let Some(p) = self.bus.x65.as_deref().expect("8065").irq.poll() {
                let vector = self.take65(p);
                let on_chip = self.bus.read65w(SP65, Space::Data) < 0x400;
                if self.clock65(if on_chip { 21 } else { 23 }) {
                    return Event::WatchdogReset;
                }
                if matches!(event, Event::None) {
                    event = Event::Interrupt { bit: p, vector };
                }
            }
        }
        event
    }

    /// Enters interrupt priority `p`: its pending bit clears, PC goes on SP, PSW.I clears and PC
    /// takes the vector at `0x2010 + 2p` in the current program bank. Returns the vector.
    fn take65(&mut self, p: u8) -> u16 {
        let fb = self.fetch_bank();
        let va = 0x2010 + 2 * p as u16;
        let vector = self.bus.rom65(fb, va) as u16 | (self.bus.rom65(fb, va + 1) as u16) << 8;
        // The debugger names the writer of the pushed PC by the vector's cell.
        if self.bus.tap.is_some() {
            self.bus.set_tap_pc(fb, va);
        }
        self.push65(self.pc, false);
        // The entry's own push is costed by the entry (21 or 23 states, `step_8065`): it must not
        // also charge the ISR's first instruction for an external stack.
        self.r65.ext_stack = false;
        let x = self.bus.x65.as_deref_mut().expect("8065");
        x.irq.enter(p);
        x.stats.interrupts[p as usize] += 1;
        self.f.i = false;
        self.pc = vector;
        vector
    }

    /// The 8065's clock for `states` machine states: the peripherals through
    /// [`Ext65::tick`](crate::bus65::Ext65::tick), then the 8065 watchdog. Returns true when the
    /// watchdog reset the CPU.
    pub(crate) fn clock65(&mut self, states: u32) -> bool {
        self.states += states as u64;
        let bus = &mut self.bus;
        let expired = bus.x65.as_deref_mut().expect("8065").tick(&mut bus.periph, states);
        // The 8061 watchdog in `Periph` does not apply to the 8065 (`bus65.rs` models its own);
        // its enable stays the host's "watchdog off" switch for both kinds.
        bus.periph.watchdog_expired = false;
        let enabled = bus.periph.watchdog_enabled;
        if expired && enabled {
            self.stats.watchdog_resets += 1;
            self.reset();
            if let Some(x) = self.bus.x65.as_deref_mut() {
                x.watchdog_reset_flag = true;
            }
            return true;
        }
        false
    }
}

/// How many instruction boundaries, starting with the one after `ins`, take no interrupt (C6:
/// HWREF 6-5.15.1, io-timing.md §2.7 "Polled"): DI and EI themselves (after EI the next
/// instruction is serviceable, H10), RETEI likewise ("one instruction runs before the next
/// interrupt"); POP, PUSHP, POPP, RET and any ROMBANK-prefixed instruction (a ROMBANK CALL or
/// SCALL among them) and the instruction after; an ALT- or SIGND-prefixed instruction; a read of
/// the master timer's low word and the instruction after. The 8061's "DI before POPP" rule does
/// not apply: POPP holds off unconditionally.
pub fn holdoff65(ins: &Instr, timer_low_read: bool) -> u8 {
    let mut h = match ins.kind {
        Kind::Di | Kind::Ei | Kind::Retei | Kind::Reti => 1,
        Kind::Pop { .. } | Kind::Pushp | Kind::Popp | Kind::Ret => 2,
        _ => 0,
    };
    if ins.rombank.is_some() || timer_low_read {
        h = h.max(2);
    }
    if ins.alt || ins.signed {
        h = h.max(1);
    }
    h
}

/// The 8065's extra states for an external operand or an external stack (SM ch. 3 as transcribed
/// in `research/02-processors/8065/v2-groundwork/sm-ch3-states.tsv`, V2-R item 11; 8065-r11-1 to
/// -r11-4): an operand at 0x0400 or above costs 5 more (PUSH 4, POP 2); with the stack body at
/// 0x0400 or above, CALL and SCALL cost 3 more, RET, RETEI, PUSHP, POPP and PUSH 4, a direct POP
/// 2 and an indirect or indexed POP 3. The n/m reading of SM's notation is INFERENCE (its key is
/// lost in the OCR). The 8061's costs are not touched.
pub fn external_states(ins: &Instr, ext_operand: bool, ext_stack: bool) -> u32 {
    let operand = match (ext_operand, &ins.kind) {
        (false, _) => 0,
        (true, Kind::Push { .. }) => 4,
        (true, Kind::Pop { .. }) => 2,
        (true, _) => 5,
    };
    let stack = match (ext_stack, &ins.kind) {
        (false, _) => 0,
        (true, Kind::Call { .. } | Kind::Scall { .. }) => 3,
        (true, Kind::Ret | Kind::Retei | Kind::Reti | Kind::Pushp | Kind::Popp | Kind::Push { .. }) => 4,
        (true, Kind::Pop { a: AOp::Direct(_) }) => 2,
        (true, Kind::Pop { .. }) => 3,
        (true, _) => 0,
    };
    operand + stack
}

