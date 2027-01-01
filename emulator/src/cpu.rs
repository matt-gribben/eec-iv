//! Intel 8061 CPU core (instruction-accurate, coarse state timing = "T1" in the corpus).
//!
//! Flag semantics follow Ford *EEC-IV Software Manual* Table 3-3 (flags affected per
//! instruction) and Table 3-4 (flag definitions):
//! - N is the algebraically correct sign, even when V is set (N = MSB(result) XOR V for add/sub).
//! - C for subtract/compare is the carry out of B + ~A + 1 (C = 1 means "no borrow").
//! - ADC/SBB: Z = (result == 0), from the result alone.  INFERENCE (strong): Ford contradicts
//!   itself.  Table 3-4 (Software Manual 3-14, PDF 56) says "result ANDed with the previous
//!   Z-Flag", but the ADCB/ADCW/SBBB/SBBW instruction pages (3-18, 3-20, 3-128, 3-130) say "One
//!   if result is zero".  A9L's three `sbbb hi; jne` sites (23db, 2660, 3481) only work with
//!   the result-only rule; under the ANDed rule its STO code output stalls.
//! - VT is set whenever V is set; cleared by CLRVT, JVT, JNVT.
//! - Right shifts maintain ST (sticky): set if any 1 was shifted through C before the last shift.
//! - Logical ops / CPL / SEX clear V and C.  8061 multiply affects no flags.
//!
//! Interrupts (8061): vectoring pushes PC only, does NOT change PSW.I, and marks the
//! interrupt in service (I/O status b4/b5).  RETI pops PC and ends the service level.
//! Evidence: every A9L ISR is `pushp … di; popp; reti` with no `ei`, which only works if the
//! I bit is still set inside the ISR.  (The corpus note claiming I is cleared on vectoring is
//! correct for the 8065 only.)

use crate::bus::Bus;
use crate::decode::{decode, AOp, AluOp, Cond, Instr, Kind, LdKind, ShiftCount, ShiftOp, Size, UnOp};

pub const RESET_PC: u16 = 0x2000;
pub const SP_ADDR: u16 = 0x0010;

/// Which processor the loaded image is for. The loader decides it from the image
/// ([`crate::image::classify`]); the 8061 path is unchanged by the 8065 support.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CpuKind {
    /// Intel/Ford 8061, EEC-IV.
    #[default]
    I8061,
    /// Intel/Ford 8065, EEC-V (`cpu65.rs`, `bus65.rs`).
    I8065,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub z: bool,
    pub n: bool,
    pub v: bool,
    pub vt: bool,
    pub c: bool,
    pub st: bool,
    pub i: bool,
}

impl Flags {
    /// 8061 PSW image: I | 1111111 | Z N V VT C (N+Z) (C·!Z) ST.
    pub fn psw(&self) -> u16 {
        let b = |x: bool, n: u32| (x as u16) << n;
        b(self.i, 15)
            | 0x7F00
            | b(self.z, 7)
            | b(self.n, 6)
            | b(self.v, 5)
            | b(self.vt, 4)
            | b(self.c, 3)
            | b(self.n || self.z, 2)
            | b(self.c && !self.z, 1)
            | b(self.st, 0)
    }
    pub fn set_psw(&mut self, w: u16) {
        self.i = w & 0x8000 != 0;
        self.z = w & 0x80 != 0;
        self.n = w & 0x40 != 0;
        self.v = w & 0x20 != 0;
        self.vt = w & 0x10 != 0;
        self.c = w & 0x08 != 0;
        self.st = w & 0x01 != 0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    None,
    Illegal { addr: u16, op: u8 },
    Interrupt { bit: u8, vector: u16 },
    WatchdogReset,
}

#[derive(Default, Debug, Clone)]
pub struct CpuStats {
    pub instructions: u64,
    pub interrupts: [u64; 8],
    pub illegal: u64,
    pub watchdog_resets: u64,
    pub signed_prefix_misuse: u64,
}

/// `Clone` gives a full snapshot of the machine (CPU, memory, peripherals): run two copies from
/// the same point and they stay identical until their inputs differ.
#[derive(Clone)]
pub struct Cpu {
    pub pc: u16,
    pub f: Flags,
    pub states: u64,
    pub bus: Bus,
    pub stats: CpuStats,
    /// Instructions to run before interrupts are sampled again (EI latency, DI-POPP).
    pub(crate) irq_holdoff: u8,
    /// 8065 PSW bank bits and bank-switch state (unused on the 8061).
    pub r65: crate::cpu65::Regs65,
}

/// Where an operand lives once its addressing mode has been resolved.
#[derive(Clone, Copy)]
enum Loc {
    Mem(u16),
    Imm(u32),
}

impl Cpu {
    pub fn new(bus: Bus) -> Cpu {
        let mut c = Cpu { pc: RESET_PC, f: Flags::default(), states: 0, bus, stats: CpuStats::default(), irq_holdoff: 0, r65: Default::default() };
        c.reset();
        c
    }

    pub fn reset(&mut self) {
        self.pc = RESET_PC;
        self.f = Flags::default(); // PSW 7F00: I = 0, flags clear
        self.irq_holdoff = 0;
        self.bus.periph.reset();
        if self.bus.x65.is_some() {
            self.reset_8065();
        }
    }

    /// The processor this machine emulates (set by the image loaded into its bus).
    pub fn kind(&self) -> CpuKind {
        self.bus.kind()
    }

    /// Machine states per emulated second ([`crate::periph::Periph::states_per_second`]).
    #[inline]
    pub fn states_per_second(&self) -> u64 {
        self.bus.periph.states_per_second
    }

    pub fn sp(&self) -> u16 {
        if self.bus.x65.is_some() {
            return self.bus.mem[0x20] as u16 | (self.bus.mem[0x21] as u16) << 8;
        }
        self.bus.peek16(SP_ADDR)
    }

    /// The PSW in the processor's own layout (8065: with program and RAM bank bits).
    pub fn psw(&self) -> u16 {
        if self.bus.x65.is_some() {
            return self.psw65();
        }
        self.f.psw()
    }

    /// Decode the instruction at `addr` (8065: in the current fetch bank, with prefixes).
    pub fn decode_at(&self, addr: u16) -> Instr {
        if self.bus.x65.is_some() {
            return self.decode_in_bank(self.fetch_bank(), addr);
        }
        decode(addr, |a| self.bus.peek8(a))
    }

    // ---------------------------------------------------------------- memory helpers

    fn rd(&mut self, addr: u16, size: Size) -> u32 {
        match size {
            Size::Byte => self.bus.read8(addr) as u32,
            Size::Word => self.bus.read16(addr) as u32,
            Size::Dword => self.bus.read16(addr) as u32 | ((self.bus.read16(addr.wrapping_add(2)) as u32) << 16),
        }
    }

    fn wr(&mut self, addr: u16, size: Size, v: u32) {
        match size {
            Size::Byte => self.bus.write8(addr, v as u8),
            Size::Word => self.bus.write16(addr, v as u16),
            Size::Dword => {
                self.bus.write16(addr, v as u16);
                self.bus.write16(addr.wrapping_add(2), (v >> 16) as u16);
            }
        }
    }

    fn push16(&mut self, v: u16) {
        let sp = self.bus.read16(SP_ADDR).wrapping_sub(2);
        self.bus.write16(SP_ADDR, sp);
        self.bus.write16(sp, v);
    }

    fn pop16(&mut self) -> u16 {
        let sp = self.bus.read16(SP_ADDR);
        let v = self.bus.read16(sp);
        self.bus.write16(SP_ADDR, sp.wrapping_add(2));
        v
    }

    /// Resolve the A operand.  Returns the location and, for `[Rx++]`, the register to bump
    /// by `size` after the access.
    fn resolve(&mut self, a: AOp) -> (Loc, Option<u8>) {
        match a {
            AOp::Direct(r) => (Loc::Mem(r as u16), None),
            AOp::Imm(v) => (Loc::Imm(v as u32), None),
            AOp::Indirect(r) => (Loc::Mem(self.bus.read16(r as u16)), None),
            AOp::IndirectInc(r) => (Loc::Mem(self.bus.read16(r as u16)), Some(r)),
            AOp::ShortIdx(r, d) => (Loc::Mem(self.bus.read16(r as u16).wrapping_add(d as i16 as u16)), None),
            AOp::LongIdx(r, d) => (Loc::Mem(self.bus.read16(r as u16).wrapping_add(d)), None),
        }
    }

    fn post_inc(&mut self, inc: Option<u8>, size: Size) {
        if let Some(r) = inc {
            let v = self.bus.read16(r as u16).wrapping_add(size.bytes());
            self.bus.write16(r as u16, v);
        }
    }

    fn read_a(&mut self, a: AOp, size: Size) -> u32 {
        let (loc, inc) = self.resolve(a);
        let v = match loc {
            Loc::Mem(addr) => self.rd(addr, size),
            Loc::Imm(v) => v & size.mask(),
        };
        self.post_inc(inc, size);
        v
    }

    fn write_a(&mut self, a: AOp, size: Size, v: u32) {
        let (loc, inc) = self.resolve(a);
        if let Loc::Mem(addr) = loc {
            self.wr(addr, size, v);
        }
        self.post_inc(inc, size);
    }

    // ---------------------------------------------------------------- ALU

    pub(crate) fn set_zn_logic(&mut self, r: u32, size: Size) {
        self.f.z = r & size.mask() == 0;
        self.f.n = r & size.sign_bit() != 0;
        self.f.v = false;
        self.f.c = false;
    }

    pub(crate) fn set_v(&mut self, v: bool) {
        self.f.v = v;
        if v {
            self.f.vt = true;
        }
    }

    /// b + a + cin, full flags.
    pub(crate) fn add(&mut self, b: u32, a: u32, cin: u32, size: Size) -> u32 {
        let m = size.mask() as u64;
        let sum = (b as u64 & m) + (a as u64 & m) + cin as u64;
        let r = (sum & m) as u32;
        let s = size.sign_bit();
        let v = ((b ^ r) & (a ^ r) & s) != 0;
        self.f.c = sum > m;
        self.set_v(v);
        self.f.n = ((r & s) != 0) ^ v;
        self.f.z = r == 0;
        r
    }

    /// b - a computed as b + ~a + cin (cin = 1 for SUB/CMP, C for SBB).
    pub(crate) fn sub(&mut self, b: u32, a: u32, cin: u32, size: Size) -> u32 {
        let m = size.mask() as u64;
        let sum = (b as u64 & m) + (!a as u64 & m) + cin as u64;
        let r = (sum & m) as u32;
        let s = size.sign_bit();
        let v = ((b ^ a) & (b ^ r) & s) != 0;
        self.f.c = sum > m;
        self.set_v(v);
        self.f.n = ((r & s) != 0) ^ v;
        self.f.z = r == 0;
        r
    }

    pub(crate) fn sext(v: u32, size: Size) -> i64 {
        match size {
            Size::Byte => v as u8 as i8 as i64,
            Size::Word => v as u16 as i16 as i64,
            Size::Dword => v as i32 as i64,
        }
    }

    pub(crate) fn mul(&mut self, b: u32, a: u32, size: Size, signed: bool) -> u32 {
        // 8061: multiply affects no flags (Ford Table 3-3/3-4).
        if signed {
            (Self::sext(b, size) * Self::sext(a, size)) as u32
        } else {
            (b & size.mask()).wrapping_mul(a & size.mask())
        }
    }

    /// Divide: `dividend` is double `size`; returns (quotient, remainder) truncated to `size`.
    fn div(&mut self, dividend: u32, divisor: u32, size: Size, signed: bool) -> (u32, u32) {
        let m = size.mask();
        let bits = match size {
            Size::Byte => 8,
            _ => 16,
        };
        let divisor = divisor & m;
        if divisor == 0 {
            // UNKNOWN silicon behaviour: flag overflow, return all-ones quotient, dividend low as remainder.
            self.set_v(true);
            return (m, dividend & m);
        }
        if signed {
            let n = if bits == 8 { dividend as u16 as i16 as i64 } else { dividend as i32 as i64 };
            let d = Self::sext(divisor, size);
            let q = n / d;
            let r = n % d;
            let (lo, hi) = if bits == 8 { (-128i64, 127i64) } else { (-32768i64, 32767i64) };
            // 8061: V also set when the quotient is 0x80 / 0x8000 (Ford Table 3-4).
            self.set_v(q < lo || q > hi || q == lo);
            (q as u32 & m, r as u32 & m)
        } else {
            let n = dividend as u64 & if bits == 8 { 0xFFFF } else { 0xFFFF_FFFF };
            let d = divisor as u64;
            // Ford: V set if the most significant half of the dividend >= divisor.
            self.set_v((n >> bits) >= d);
            (((n / d) as u32) & m, ((n % d) as u32) & m)
        }
    }

    pub(crate) fn shift(&mut self, op: ShiftOp, size: Size, count: u32, v: u32) -> u32 {
        let bits = match size {
            Size::Byte => 8,
            Size::Word => 16,
            Size::Dword => 32,
        };
        let m = size.mask();
        let s = size.sign_bit();
        let mut x = v & m;
        if count == 0 {
            self.f.z = x == 0;
            self.f.n = x & s != 0;
            self.f.c = false;
            self.f.v = false;
            return x;
        }
        match op {
            ShiftOp::Shl => {
                let mut v_flag = false;
                let mut c = false;
                for _ in 0..count.min(bits + 1) {
                    c = x & s != 0;
                    let nx = (x << 1) & m;
                    if (nx & s != 0) != (x & s != 0) {
                        v_flag = true;
                    }
                    x = nx;
                }
                if count > bits {
                    c = false;
                }
                self.f.c = c;
                self.set_v(v_flag);
            }
            ShiftOp::Shr | ShiftOp::Asr => {
                let sign = x & s;
                let mut st = false;
                let mut c = false;
                for i in 0..count {
                    if i > 0 && c {
                        st = true;
                    }
                    c = x & 1 != 0;
                    x >>= 1;
                    if op == ShiftOp::Asr {
                        x |= sign;
                    }
                    if i >= bits && op == ShiftOp::Shr {
                        break;
                    }
                }
                self.f.c = c;
                self.f.st = st;
                self.f.v = false;
            }
        }
        self.f.z = x == 0;
        self.f.n = x & s != 0;
        x
    }

    pub(crate) fn cond(&mut self, c: Cond) -> bool {
        let f = self.f;
        match c {
            Cond::Nst => !f.st,
            Cond::St => f.st,
            Cond::Nc => !f.c,
            Cond::C => f.c,
            Cond::Nv => !f.v,
            Cond::V => f.v,
            Cond::Nvt => {
                self.f.vt = false;
                !f.vt
            }
            Cond::Vt => {
                self.f.vt = false;
                f.vt
            }
            Cond::Gtu => f.c && !f.z,
            Cond::Leu => !f.c || f.z,
            Cond::Gt => !(f.n || f.z),
            Cond::Le => f.n || f.z,
            Cond::Ge => !f.n,
            Cond::Lt => f.n,
            Cond::Ne => !f.z,
            Cond::E => f.z,
        }
    }

    // ---------------------------------------------------------------- execution

    /// Let `n` machine states pass with the module unpowered: nothing executes, and only the
    /// signals outside the chip move ([`crate::periph::Periph::tick_unpowered`]). Both clocks
    /// (`states`, `bus.periph.states`) advance together, as `step` keeps them. The same on
    /// either processor.
    pub fn idle(&mut self, n: u32) {
        self.states += n as u64;
        self.bus.periph.tick_unpowered(n);
        // The bus chip's clock dates its frames: it keeps time with the machine while the module
        // is off, though nothing on the bus moves.
        if let Some(c) = self.bus.x65.as_deref_mut().and_then(|x| x.scp.as_deref_mut()) {
            c.idle(n as u64);
        }
    }

    /// Execute one instruction (plus any interrupt entry it allows).  Returns the event, if any.
    pub fn step(&mut self) -> Event {
        if self.bus.x65.is_some() {
            return self.step_8065(None);
        }
        let ins = self.decode_at(self.pc);
        if self.bus.tap.is_some() {
            self.bus.set_tap_pc(crate::image::BOOT_BANK, ins.addr);
        }
        let next = self.pc.wrapping_add(ins.len as u16);
        self.pc = next;
        let mut cost = base_states(&ins);
        let mut event = Event::None;
        self.stats.instructions += 1;

        match ins.kind {
            // SKIP fetches the next byte and does not execute it. Behind a sign prefix (`FE 00`,
            // an undefined pairing) the prefix "performs no operation" (FACT: HWREF 5-5.3,
            // p.5-56, PDF 112), so the skip still covers the byte after the 00, as on the 8065.
            Kind::Skip => self.pc = next.wrapping_add(1),
            Kind::Nop | Kind::IntNop => {}
            Kind::Illegal(op) => {
                self.stats.illegal += 1;
                event = Event::Illegal { addr: ins.addr, op };
            }
            Kind::Unary { op, size, reg } => {
                let a = reg as u16;
                match op {
                    UnOp::Clr => {
                        // FACT (Software Manual CLRB page, 3-49): the hardware reads the operand
                        // first, then writes zero - so CLRB of 0x0D pops the HSI holding register.
                        let _ = self.rd(a, size);
                        self.wr(a, size, 0);
                        self.f.z = true;
                        self.f.n = false;
                        self.f.v = false;
                        self.f.c = false;
                    }
                    UnOp::Cpl => {
                        let r = !self.rd(a, size) & size.mask();
                        self.wr(a, size, r);
                        self.set_zn_logic(r, size);
                    }
                    UnOp::Neg => {
                        let x = self.rd(a, size);
                        let r = self.sub(0, x, 1, size);
                        self.wr(a, size, r);
                    }
                    UnOp::Inc => {
                        let x = self.rd(a, size);
                        let r = self.add(x, 1, 0, size);
                        self.wr(a, size, r);
                    }
                    UnOp::Dec => {
                        let x = self.rd(a, size);
                        let r = self.sub(x, 1, 1, size);
                        self.wr(a, size, r);
                    }
                    UnOp::Sex => {
                        // SEXB: byte -> word in place; SEXW: word -> dword in place.
                        let (src, dst) = if size == Size::Byte { (Size::Byte, Size::Word) } else { (Size::Word, Size::Dword) };
                        let r = Self::sext(self.rd(a, src), src) as u32 & dst.mask();
                        self.wr(a, dst, r);
                        self.set_zn_logic(r, dst);
                    }
                }
            }
            Kind::Shift { op, size, count, reg } => {
                let n = match count {
                    ShiftCount::Imm(n) => n as u32,
                    ShiftCount::Reg(r) => (self.bus.read8(r as u16) & 0x1F) as u32,
                };
                cost += n;
                let v = self.rd(reg as u16, size);
                let r = self.shift(op, size, n, v);
                self.wr(reg as u16, size, r);
            }
            Kind::Norm { count_reg, reg } => {
                let mut v = self.rd(reg as u16, Size::Dword);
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
                self.wr(reg as u16, Size::Dword, v);
                self.bus.write8(count_reg as u16, n as u8);
                // Ford Table 3-3, NORM (8061): Z affected, N = 1, C affected.  UNKNOWN: exact C rule; cleared here.
                self.f.z = orig == 0;
                self.f.n = true;
                self.f.c = false;
            }
            Kind::Sjmp { target } | Kind::Jump { target } => self.pc = target,
            Kind::Scall { target } | Kind::Call { target } => {
                self.push16(next);
                self.pc = target;
            }
            Kind::JBit { set, bit, reg, target } => {
                let b = self.bus.read8(reg as u16) >> bit & 1 != 0;
                if b == set {
                    self.pc = target;
                    cost += 4;
                }
            }
            Kind::Jcc { cond, target } => {
                if self.cond(cond) {
                    self.pc = target;
                    cost += 4;
                }
            }
            Kind::Djnz { reg, target } => {
                let v = self.bus.read8(reg as u16).wrapping_sub(1);
                self.bus.write8(reg as u16, v);
                if v != 0 {
                    self.pc = target;
                    cost += 4;
                }
            }
            Kind::Alu3 { op, size, a, b, d } => {
                let av = self.read_a(a, size);
                let bv = self.rd(b as u16, size);
                match op {
                    AluOp::Mul => {
                        let dsize = if size == Size::Byte { Size::Word } else { Size::Dword };
                        let r = self.mul(bv, av, size, ins.signed);
                        self.wr(d as u16, dsize, r & dsize.mask());
                    }
                    _ => {
                        let r = self.alu(op, bv, av, size);
                        self.wr(d as u16, size, r);
                    }
                }
            }
            Kind::Alu2 { op, size, a, b } => {
                let av = self.read_a(a, size);
                match op {
                    AluOp::Mul => {
                        let bv = self.rd(b as u16, size);
                        let dsize = if size == Size::Byte { Size::Word } else { Size::Dword };
                        let r = self.mul(bv, av, size, ins.signed);
                        self.wr(b as u16, dsize, r & dsize.mask());
                    }
                    AluOp::Div => {
                        let dsize = if size == Size::Byte { Size::Word } else { Size::Dword };
                        let dividend = self.rd(b as u16, dsize);
                        let (q, r) = self.div(dividend, av, size, ins.signed);
                        self.wr(b as u16, size, q);
                        // The remainder register follows the quotient's within the 8-bit register
                        // address, as on the 8065 core. Only a misaligned destination (DIVB to
                        // 0xFF, DIVW to 0xFE) reaches the wrap, which SWMAN 4-4 forbids and no
                        // corpus image does (research/08-emulator-notes/
                        // audit-2026-11-30-traces.md §2). INFERENCE: a register-direct operand
                        // addresses on-chip registers only (SWMAN 4-3), so it cannot spill to
                        // external RAM at 0x100.
                        self.wr(b.wrapping_add(size.bytes() as u8) as u16, size, r);
                    }
                    AluOp::Cmp => {
                        let bv = self.rd(b as u16, size);
                        self.sub(bv, av, 1, size);
                    }
                    _ => {
                        let bv = self.rd(b as u16, size);
                        let r = self.alu(op, bv, av, size);
                        self.wr(b as u16, size, r);
                    }
                }
            }
            Kind::Ld { kind, a, b } => match kind {
                LdKind::Ldw => {
                    let v = self.read_a(a, Size::Word);
                    self.wr(b as u16, Size::Word, v);
                }
                LdKind::Ldb => {
                    let v = self.read_a(a, Size::Byte);
                    self.wr(b as u16, Size::Byte, v);
                }
                LdKind::Ldzbw => {
                    let v = self.read_a(a, Size::Byte);
                    self.wr(b as u16, Size::Word, v);
                }
                LdKind::Ldsbw => {
                    let v = self.read_a(a, Size::Byte);
                    self.wr(b as u16, Size::Word, v as u8 as i8 as i16 as u16 as u32);
                }
            },
            Kind::St { size, a, b } => {
                let v = self.rd(b as u16, size);
                self.write_a(a, size, v);
            }
            Kind::Push { a } => {
                let v = self.read_a(a, Size::Word);
                self.push16(v as u16);
            }
            Kind::Pop { a } => {
                let v = self.pop16();
                self.write_a(a, Size::Word, v as u32);
            }
            Kind::Ret => self.pc = self.pop16(),
            Kind::Reti => {
                self.pc = self.pop16();
                self.bus.periph.irq_return();
                // FACT (SM 5-31, HWREF 5-41): "The RETI instruction does not test for pending
                // interrupts so that the next instruction addressed by the PC is executed before
                // another interrupt is serviced."
                self.irq_holdoff = self.irq_holdoff.max(2);
            }
            Kind::Pushp => {
                let p = self.f.psw();
                self.push16(p);
            }
            Kind::Popp => {
                let was_i = self.f.i;
                let w = self.pop16();
                self.f.set_psw(w);
                if !was_i && self.f.i {
                    // DI ... POPP: interrupts held off for the following instruction (Ford pocket C9/C10).
                    self.irq_holdoff = self.irq_holdoff.max(2);
                }
            }
            Kind::Clc => self.f.c = false,
            Kind::Stc => self.f.c = true,
            Kind::Di => self.f.i = false,
            Kind::Ei => {
                if !self.f.i {
                    // 8061: an interrupt is not serviced until after the 2nd instruction following EI.
                    self.irq_holdoff = 3;
                }
                self.f.i = true;
            }
            Kind::Clrvt => self.f.vt = false,
            // 8065 only; `decode` never produces them.
            Kind::Bank(_) | Kind::Retei => unreachable!("8065 instruction on the 8061 path"),
        }
        if ins.signed && !matches!(ins.kind, Kind::Alu2 { op: AluOp::Mul | AluOp::Div, .. } | Kind::Alu3 { op: AluOp::Mul, .. }) {
            self.stats.signed_prefix_misuse += 1;
        }

        self.states += cost as u64;
        self.bus.periph.tick(cost);

        if self.bus.periph.watchdog_expired {
            self.stats.watchdog_resets += 1;
            self.reset();
            return Event::WatchdogReset;
        }

        if self.irq_holdoff > 0 {
            self.irq_holdoff -= 1;
        }
        if self.irq_holdoff == 0 && self.f.i {
            if let Some(bit) = self.bus.periph.irq_poll() {
                let vector_addr = 0x2010 + 2 * bit as u16;
                let vector = self.bus.read16(vector_addr);
                // The debugger names the writer of the pushed PC by the vector's cell.
                if self.bus.tap.is_some() {
                    self.bus.set_tap_pc(crate::image::BOOT_BANK, vector_addr);
                }
                self.push16(self.pc);
                self.bus.periph.irq_enter(bit);
                self.pc = vector;
                self.stats.interrupts[bit as usize] += 1;
                self.states += 21;
                self.bus.periph.tick(21);
                // The watchdog can run out during the entry: the reset comes before the ISR's
                // first instruction, as `step_8065` does it.
                if self.bus.periph.watchdog_expired {
                    self.stats.watchdog_resets += 1;
                    self.reset();
                    return Event::WatchdogReset;
                }
                if matches!(event, Event::None) {
                    event = Event::Interrupt { bit, vector };
                }
            }
        }
        event
    }

    /// `states` machine states with the CPU stopped and its clock running (faults M4's
    /// `Crash{Halt}`): the peripherals and the watchdog run, no instruction does, so a watchdog
    /// that is not serviced resets the CPU as it would after an instruction. Unpowered time is
    /// `Periph::tick_unpowered`, not this.
    pub fn tick_halted(&mut self, states: u32) -> Event {
        if self.kind() == CpuKind::I8065 {
            return if self.clock65(states) { Event::WatchdogReset } else { Event::None };
        }
        self.states += states as u64;
        self.bus.periph.tick(states);
        if self.bus.periph.watchdog_expired {
            self.stats.watchdog_resets += 1;
            self.reset();
            return Event::WatchdogReset;
        }
        Event::None
    }

    pub(crate) fn alu(&mut self, op: AluOp, b: u32, a: u32, size: Size) -> u32 {
        match op {
            AluOp::And => {
                let r = b & a & size.mask();
                self.set_zn_logic(r, size);
                r
            }
            AluOp::Or => {
                let r = (b | a) & size.mask();
                self.set_zn_logic(r, size);
                r
            }
            AluOp::Xor => {
                let r = (b ^ a) & size.mask();
                self.set_zn_logic(r, size);
                r
            }
            AluOp::Add => self.add(b, a, 0, size),
            AluOp::Adc => {
                let c = self.f.c as u32;
                self.add(b, a, c, size)
            }
            AluOp::Sub => self.sub(b, a, 1, size),
            AluOp::Sbb => {
                let c = self.f.c as u32;
                self.sub(b, a, c, size)
            }
            AluOp::Cmp | AluOp::Mul | AluOp::Div => unreachable!("handled by caller"),
        }
    }
}

/// Coarse state cost (T1).  Ford pocket guide C4-C10 has the full matrix; these are
/// representative values (`03-instruction-set/tables.md` §7) plus addressing-mode adders.
pub(crate) fn base_states(ins: &Instr) -> u32 {
    fn mode(a: &AOp) -> u32 {
        match a {
            AOp::Direct(_) => 0,
            AOp::Imm(_) => 1,
            AOp::Indirect(_) => 2,
            AOp::IndirectInc(_) => 3,
            AOp::ShortIdx(..) => 3,
            AOp::LongIdx(..) => 4,
        }
    }
    let signed = if ins.signed { 4 } else { 0 };
    signed
        + match &ins.kind {
            Kind::Skip | Kind::Nop | Kind::IntNop | Kind::Illegal(_) => 4,
            Kind::Unary { .. } => 4,
            Kind::Shift { .. } => 6,
            Kind::Norm { .. } => 8,
            Kind::Sjmp { .. } => 8,
            Kind::Scall { .. } => 13,
            Kind::JBit { .. } => 5,
            Kind::Jcc { .. } => 4,
            Kind::Djnz { .. } => 5,
            Kind::Jump { .. } => 8,
            Kind::Call { .. } => 13,
            Kind::Ret => 12,
            Kind::Reti => 12,
            Kind::Pushp => 8,
            Kind::Popp => 9,
            Kind::Clc | Kind::Stc | Kind::Di | Kind::Ei | Kind::Clrvt => 4,
            Kind::Alu3 { op: AluOp::Mul, size, a, .. } | Kind::Alu2 { op: AluOp::Mul | AluOp::Div, size, a, .. } => {
                (if *size == Size::Byte { 17 } else { 25 }) + mode(a)
            }
            Kind::Alu3 { a, .. } => 5 + mode(a),
            Kind::Alu2 { a, .. } | Kind::Ld { a, .. } | Kind::St { a, .. } => 4 + mode(a),
            Kind::Push { a } => 8 + mode(a),
            Kind::Pop { a } => 12 + mode(a),
            // 8065 only. INFERENCE: BANKn as the other one-byte PSW instructions; RETEI as RETI.
            Kind::Bank(_) => 4,
            Kind::Retei => 12,
        }
}
