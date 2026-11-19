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

use crate::bus65::{Bus, Ctx};
use eec_emu::decode::{decode, AOp, AluOp, Cond, Instr, Kind, LdKind, ShiftCount, ShiftOp, Size, UnOp};

pub const RESET_PC: u16 = 0x2000;
pub const SP_ADDR: u16 = 0x0020;
pub const ASP_ADDR: u16 = 0x0022;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub z: bool,
    pub n: bool,
    pub v: bool,
    pub vt: bool,
    pub c: bool,
    pub st: bool,
    pub i: bool,
    pub rb: u8,
    pub mb: u8,
}

impl Flags {
    /// 8061 PSW image: I | 1111111 | Z N V VT C (N+Z) (C·!Z) ST.
    pub fn psw(&self) -> u16 {
        let b = |x: bool, n: u32| (x as u16) << n;
        b(self.i, 15)
            | 0x4000 | ((self.mb as u16 & 0xF) << 10) | ((self.rb as u16 & 3) << 8)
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
        self.rb = ((w >> 8) & 3) as u8;
        self.mb = ((w >> 10) & 0xF) as u8;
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
pub struct Cpu {
    pub pc: u16,
    pub f: Flags,
    pub states: u64,
    pub bus: Bus,
    pub stats: CpuStats,
    /// Instructions to run before interrupts are sampled again (EI latency, DI-POPP).
    irq_holdoff: u8,
    pub alt: bool,
    /// ROMBANK-prefixed unconditional branch: PSW.MB takes the latch one instruction later.
    pending_mb: Option<u8>,
    /// POPP restored MB: the fetch latch follows at the next branch.
    popp_mb: Option<u8>,
    pub log: Stats65,
}

/// Where an operand lives once its addressing mode has been resolved.
#[derive(Clone, Copy)]
enum Loc {
    Mem(u16),
    Imm(u32),
}

impl Cpu {
    pub fn new(bus: Bus) -> Cpu {
        let mut c = Cpu { pc: RESET_PC, f: Flags::default(), states: 0, bus, stats: CpuStats::default(), irq_holdoff: 0, alt: false, pending_mb: None, popp_mb: None, log: Stats65::default() };
        c.reset();
        c
    }

    pub fn reset(&mut self) {
        self.pc = RESET_PC;
        self.f = Flags::default();
        self.f.mb = 8; // PSW 6000 at reset (HWREF 6-69)
        self.bus.fetch_bank = 8;
        self.bus.expand = false;
        self.bus.bank_sel = 0;
        self.irq_holdoff = 0;
        self.bus.periph.reset();
    }

    pub fn sp(&self) -> u16 {
        self.bus.peek16(SP_ADDR)
    }

    pub fn decode_at(&self, addr: u16) -> Instr {
        decode(addr, |a| self.bus.fetch8(a))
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
        let spa = self.spa();
        let sp = self.bus.read16(spa).wrapping_sub(2);
        self.bus.write16(spa, sp);
        self.bus.ctx = Ctx::Stack;
        self.bus.write16(sp, v);
        self.bus.ctx = Ctx::Fetch;
    }

    fn pop16(&mut self) -> u16 {
        let spa = self.spa();
        let sp = self.bus.read16(spa);
        self.bus.ctx = Ctx::Stack;
        let v = self.bus.read16(sp);
        self.bus.ctx = Ctx::Fetch;
        self.bus.write16(spa, sp.wrapping_add(2));
        v
    }

    /// Resolve the A operand.  Returns the location and, for `[Rx++]`, the register to bump
    /// by `size` after the access.
    fn resolve(&mut self, a: AOp, size: Size) -> (Loc, Option<u8>) {
        match a {
            AOp::Direct(r) => (Loc::Mem(self.rmap(r, size != Size::Byte)), None),
            AOp::Imm(v) => (Loc::Imm(v as u32), None),
            AOp::Indirect(r) => (Loc::Mem(self.ptr(r)), None),
            AOp::IndirectInc(r) => (Loc::Mem(self.ptr(r)), Some(r)),
            AOp::ShortIdx(r, d) => (Loc::Mem(self.ptr(r).wrapping_add(d as i16 as u16)), None),
            AOp::LongIdx(r, d) => (Loc::Mem(self.ptr(r).wrapping_add(d)), None),
        }
    }


    /// 8065 Table 6-6: 8-bit direct register address -> on-chip address.
    pub fn rmap(&self, r: u8, word: bool) -> u16 {
        let bank = if word { (self.f.rb >> 1) * 2 + (r & 1) } else { self.f.rb } as u16;
        let off = if word { (r & 0xFE) as u16 } else { r as u16 };
        bank * 0x100 + off
    }
    fn rmapw(&self, r: u8, size: Size) -> u16 {
        self.rmap(r, size != Size::Byte)
    }
    /// Address pointer register (byte-direct bank rules), read as a word.
    fn ptr(&mut self, r: u8) -> u16 {
        let a = (self.f.rb as u16) * 0x100 + (r & 0xFE) as u16;
        self.bus.read16(a)
    }
    fn spa(&self) -> u16 {
        if self.alt { ASP_ADDR } else { SP_ADDR }
    }

    fn post_inc(&mut self, inc: Option<u8>, size: Size) {
        if let Some(r) = inc {
            let v = self.ptr(r).wrapping_add(size.bytes());
            let pa = self.rmap(r, false);
            self.bus.write16(pa, v);
        }
    }

    fn read_a(&mut self, a: AOp, size: Size) -> u32 {
        let (loc, inc) = self.resolve(a, size);
        let v = match loc {
            Loc::Mem(addr) => {
                let indirect = !matches!(a, AOp::Direct(_));
                if indirect { self.bus.ctx = Ctx::Data; }
                let v = self.rd(addr, size);
                self.bus.ctx = Ctx::Fetch;
                v
            }
            Loc::Imm(v) => v & size.mask(),
        };
        self.post_inc(inc, size);
        v
    }

    fn write_a(&mut self, a: AOp, size: Size, v: u32) {
        let (loc, inc) = self.resolve(a, size);
        if let Loc::Mem(addr) = loc {
            if !matches!(a, AOp::Direct(_)) { self.bus.ctx = Ctx::Data; }
            self.wr(addr, size, v);
            self.bus.ctx = Ctx::Fetch;
        }
        self.post_inc(inc, size);
    }

    // ---------------------------------------------------------------- ALU

    fn set_zn_logic(&mut self, r: u32, size: Size) {
        self.f.z = r & size.mask() == 0;
        self.f.n = r & size.sign_bit() != 0;
        self.f.v = false;
        self.f.c = false;
    }

    fn set_v(&mut self, v: bool) {
        self.f.v = v;
        if v {
            self.f.vt = true;
        }
    }

    /// b + a + cin, full flags.
    fn add(&mut self, b: u32, a: u32, cin: u32, size: Size) -> u32 {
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
    fn sub(&mut self, b: u32, a: u32, cin: u32, size: Size) -> u32 {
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

    fn sext(v: u32, size: Size) -> i64 {
        match size {
            Size::Byte => v as u8 as i8 as i64,
            Size::Word => v as u16 as i16 as i64,
            Size::Dword => v as i32 as i64,
        }
    }

    fn mul(&mut self, b: u32, a: u32, size: Size, signed: bool) -> u32 {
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

    fn shift(&mut self, op: ShiftOp, size: Size, count: u32, v: u32) -> u32 {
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

    fn cond(&mut self, c: Cond) -> bool {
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

    /// Execute one instruction (plus any interrupt entry it allows).  Returns the event, if any.
    pub fn step(&mut self) -> Event {
        // Delayed PSW.MB update after a ROMBANK-prefixed unconditional branch (HWREF 6-66/6-68).
        let apply_mb = self.pending_mb.take();
        let start = self.pc;
        let mut pc = self.pc;
        let mut rombank: Option<u8> = None;
        self.alt = false;
        let op0 = self.bus.fetch8(pc);
        if op0 == 0x10 {
            let n = self.bus.fetch8(pc.wrapping_add(1)) & 0x0F;
            rombank = Some(n);
            *self.log.rombank.entry(n).or_default() += 1;
            pc = pc.wrapping_add(2);
        }
        let op = self.bus.fetch8(pc);
        if matches!(op, 0xF4 | 0xF5 | 0xF6 | 0xFD) {
            self.f.rb = match op { 0xF4 => 0, 0xF5 => 1, 0xF6 => 2, _ => 3 };
            *self.log.bankn.entry(self.f.rb).or_default() += 1;
            self.pc = pc.wrapping_add(1);
            self.stats.instructions += 1;
            self.states += 4;
            self.bus.periph.tick(4);
            if let Some(m) = apply_mb { self.f.mb = m; }
            return Event::None;
        }
        if op == 0xFE && matches!(self.bus.fetch8(pc.wrapping_add(1)), 0xC8..=0xCF | 0xEF | 0x28..=0x2F | 0xF0..=0xF3) {
            self.alt = true;
            self.log.alt += 1;
            pc = pc.wrapping_add(1);
        }
        let mut ins = self.decode_at(pc);
        if self.alt { ins.signed = false; }
        if op == 0xF1 { self.log.retei += 1; }
        let next = pc.wrapping_add(ins.len as u16);
        ins.addr = start;
        self.pc = next;
        let mut cost = base_states(&ins) + if rombank.is_some() { 4 } else { 0 };
        let mut event = Event::None;
        self.stats.instructions += 1;
        self.bus.rombank_override = rombank;
        let pc_before_exec = next;

        match ins.kind {
            Kind::Skip => self.pc = ins.addr.wrapping_add(2),
            Kind::Nop | Kind::IntNop => {}
            Kind::Illegal(op) => {
                self.stats.illegal += 1;
                event = Event::Illegal { addr: ins.addr, op };
            }
            Kind::Unary { op, size, reg } => {
                let a = self.rmapw(reg, size);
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
                    ShiftCount::Reg(r) => (self.bus.read8(self.rmap(r, false)) & 0x1F) as u32,
                };
                cost += n;
                let v = self.rd(self.rmapw(reg, size), size);
                let r = self.shift(op, size, n, v);
                self.wr(self.rmapw(reg, size), size, r);
            }
            Kind::Norm { count_reg, reg } => {
                let mut v = self.rd(self.rmap(reg, true), Size::Dword);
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
                self.wr(self.rmap(reg, true), Size::Dword, v);
                self.bus.write8(self.rmap(count_reg, false), n as u8);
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
                let b = self.bus.read8(self.rmap(reg, false)) >> bit & 1 != 0;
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
                let v = self.bus.read8(self.rmap(reg, false)).wrapping_sub(1);
                self.bus.write8(self.rmap(reg, false), v);
                if v != 0 {
                    self.pc = target;
                    cost += 4;
                }
            }
            Kind::Alu3 { op, size, a, b, d } => {
                let av = self.read_a(a, size);
                let bv = self.rd(self.rmapw(b, size), size);
                match op {
                    AluOp::Mul => {
                        let dsize = if size == Size::Byte { Size::Word } else { Size::Dword };
                        let r = self.mul(bv, av, size, ins.signed);
                        self.wr(self.rmapw(d, dsize), dsize, r & dsize.mask());
                    }
                    _ => {
                        let r = self.alu(op, bv, av, size);
                        self.wr(self.rmapw(d, size), size, r);
                    }
                }
            }
            Kind::Alu2 { op, size, a, b } => {
                let av = self.read_a(a, size);
                match op {
                    AluOp::Mul => {
                        let bv = self.rd(self.rmapw(b, size), size);
                        let dsize = if size == Size::Byte { Size::Word } else { Size::Dword };
                        let r = self.mul(bv, av, size, ins.signed);
                        self.wr(self.rmapw(b, dsize), dsize, r & dsize.mask());
                    }
                    AluOp::Div => {
                        let dsize = if size == Size::Byte { Size::Word } else { Size::Dword };
                        let dividend = self.rd(self.rmapw(b, dsize), dsize);
                        let (q, r) = self.div(dividend, av, size, ins.signed);
                        self.wr(self.rmapw(b, size), size, q);
                        self.wr(self.rmapw(b.wrapping_add(size.bytes() as u8), size), size, r);
                    }
                    AluOp::Cmp => {
                        let bv = self.rd(self.rmapw(b, size), size);
                        self.sub(bv, av, 1, size);
                    }
                    _ => {
                        let bv = self.rd(self.rmapw(b, size), size);
                        let r = self.alu(op, bv, av, size);
                        self.wr(self.rmapw(b, size), size, r);
                    }
                }
            }
            Kind::Ld { kind, a, b } => match kind {
                LdKind::Ldw => {
                    let v = self.read_a(a, Size::Word);
                    self.wr(self.rmap(b, true), Size::Word, v);
                }
                LdKind::Ldb => {
                    let v = self.read_a(a, Size::Byte);
                    self.wr(self.rmap(b, false), Size::Byte, v);
                }
                LdKind::Ldzbw => {
                    let v = self.read_a(a, Size::Byte);
                    self.wr(self.rmap(b, true), Size::Word, v);
                }
                LdKind::Ldsbw => {
                    let v = self.read_a(a, Size::Byte);
                    self.wr(self.rmap(b, true), Size::Word, v as u8 as i8 as i16 as u16 as u32);
                }
            },
            Kind::St { size, a, b } => {
                let v = self.rd(self.rmapw(b, size), size);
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
                self.f.i = true; // 8065 RETEI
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
        }
        self.bus.rombank_override = None;
        let is_branch = matches!(ins.kind, Kind::Sjmp{..}|Kind::Jump{..}|Kind::Call{..}|Kind::Scall{..}|Kind::Ret|Kind::Reti|Kind::Jcc{..}|Kind::JBit{..}|Kind::Djnz{..});
        let taken = self.pc != pc_before_exec || matches!(ins.kind, Kind::Sjmp{..}|Kind::Jump{..}|Kind::Call{..}|Kind::Scall{..}|Kind::Ret|Kind::Reti);
        if let Some(n) = rombank {
            if is_branch && taken {
                if matches!(ins.kind, Kind::Jcc{..}|Kind::JBit{..}|Kind::Djnz{..}) {
                    self.f.mb = n;
                } else {
                    self.pending_mb = Some(n);
                }
                self.bus.fetch_bank = n;
                *self.log.xbank.entry((self.bus.fetch_bank, ins.addr)).or_default() += 1;
                self.popp_mb = None;
            }
        } else if is_branch && taken {
            if let Some(m) = self.popp_mb.take() {
                self.bus.fetch_bank = m;
            }
        }
        if matches!(ins.kind, Kind::Popp) && self.bus.fetch_bank != self.f.mb {
            self.popp_mb = Some(self.f.mb);
        }
        if let Some(m) = apply_mb { self.f.mb = m; }
        if self.bus.banks[self.bus.fetch_bank as usize].is_none() && self.log.first_missing.is_none() {
            self.log.first_missing = Some((self.bus.fetch_bank, self.pc, ins.addr));
        }
        if matches!(ins.kind, Kind::Ei) { self.log.ei += 1; }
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
        if self.irq_holdoff == 0 && self.f.i && self.log.irq_enabled {
            if let Some(bit) = self.bus.periph.irq_poll() {
                let vector_addr = 0x2010 + 2 * bit as u16; self.f.i = false;
                let vector = self.bus.read16(vector_addr);
                self.push16(self.pc);
                self.bus.periph.irq_enter(bit);
                self.pc = vector;
                self.stats.interrupts[bit as usize] += 1;
                self.states += 21;
                self.bus.periph.tick(21);
                if matches!(event, Event::None) {
                    event = Event::Interrupt { bit, vector };
                }
            }
        }
        event
    }

    fn alu(&mut self, op: AluOp, b: u32, a: u32, size: Size) -> u32 {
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
fn base_states(ins: &Instr) -> u32 {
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
        }
}

#[derive(Default, Debug, Clone)]
pub struct Stats65 {
    pub rombank: std::collections::BTreeMap<u8, u64>,
    pub bankn: std::collections::BTreeMap<u8, u64>,
    pub retei: u64,
    pub alt: u64,
    pub ei: u64,
    pub xbank: std::collections::BTreeMap<(u8, u16), u64>,
    pub first_missing: Option<(u8, u16, u16)>,
    pub irq_enabled: bool,
}
