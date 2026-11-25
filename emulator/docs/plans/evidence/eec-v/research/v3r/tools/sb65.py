"""A small concrete 8065 interpreter used as a sandbox to measure inline arguments.

It does what identity.rs `call_arguments` does for the 8061 (a fresh machine, the call's real
return address on the stack, interrupts blocked, run until a `ret` comes back through that stack
slot or the slot above it), with the 8065 rules that matter for argument readers:
  - ROMBANK prefix on a call/jump switches the fetch bank at once and PSW.MB one instruction
    later, so the callee's first PUSHP saves the caller's MB (cpu65.rs M1);
  - POPP restores MB, and the fetch bank follows at the next taken branch (a RET counts);
  - data reads at or above 0x2000 come from the ROMBANK prefix bank, else from the data bank in
    R11 bits 0-3 (R11 = 0x11 at start, as every banked boot sets it);
  - byte-direct registers use PSW.RB, word-direct registers the Table 6-6 pair (A0 picks the odd
    bank), pointers PSW.RB; registers below 0x24 are always bank 0 (SFRs, SP, ASP).
RAM and SFRs read 0 until written (R0 always 0). Flags follow the 8061 rules closely enough for
argument readers (C on subtract/compare means no borrow). Unknown or unmodelled behaviour ends
the run as 'unresolved' with the reason; it never guesses a count.
"""
from dec65 import decode

MASK = {1: 0xFF, 2: 0xFFFF, 4: 0xFFFFFFFF}
SIGN = {1: 0x80, 2: 0x8000, 4: 0x80000000}


class Stop(Exception):
    pass


class _Continue(Exception):
    pass


class SB:
    def __init__(self, img, banked=True):
        self.img = img
        self.banked = banked
        self.ram = bytearray(0x10000)   # data space below 0x2000 (and on-chip banks 0x000-0x3FF)
        self.ram[0x11] = 0x11
        self.rb = 0
        self.mb = 8
        self.fb = 8
        self.pending_mb = None
        self.popp_mb = None
        self.z = self.n = self.c = self.v = self.vt = self.st = False
        self.i = False
        self.steps = 0
        self.watch = None        # (lo, hi) RAM range of the return slot and the slot above
        self.in_ret = False
        self.slot_read = False   # the callee read its return slot other than by RET
        self.args_read = False   # the callee read code-bank bytes right after the call
        self.arg_window = None   # (bank, lo, hi)
        self.rombank = None
        self.sp_writes = 0

    # ---------- memory ----------
    def dbank(self):
        if self.rombank is not None:
            return self.rombank
        return self.ram[0x11] & 0x0F if self.banked else 8

    def rd8(self, a):
        a &= 0xFFFF
        if a >= 0x2000:
            w = self.arg_window
            if w and self.dbank() == w[0] and w[1] <= a < w[2]:
                self.args_read = True
            return self.img.byte(self.dbank(), a)
        if self.watch and self.watch[0] <= a < self.watch[1] and not self.in_ret:
            self.slot_read = True
        if a < 2:
            return 0
        return self.ram[a]

    def rd16(self, a):
        a &= 0xFFFE
        return self.rd8(a) | (self.rd8(a + 1) << 8)

    def wr8(self, a, v):
        a &= 0xFFFF
        if a >= 0x2000 or a < 2:
            return
        self.ram[a] = v & 0xFF

    def wr16(self, a, v):
        a &= 0xFFFE
        self.wr8(a, v)
        self.wr8(a + 1, v >> 8)

    # register maps (rmap)
    def rbyte(self, r):
        return r if r < 0x24 else (self.rb << 8) | r

    def rword(self, r):
        if r < 0x24:
            return r & 0xFE
        bank = (self.rb & 2) | (r & 1)
        return (bank << 8) | (r & 0xFE)

    def rptr(self, r):
        return (r & 0xFE) if r < 0x24 else (self.rb << 8) | (r & 0xFE)

    def regr(self, r, size):
        if size == 1:
            return self.rd8(self.rbyte(r))
        if size == 2:
            return self.rd16(self.rword(r))
        a = self.rword(r)
        return self.rd16(a) | (self.rd16(a + 2) << 16)

    def regw(self, r, size, v):
        if size == 1:
            self.wr8(self.rbyte(r), v)
        elif size == 2:
            self.wr16(self.rword(r), v)
        else:
            a = self.rword(r)
            self.wr16(a, v)
            self.wr16(a + 2, v >> 16)

    def ea(self, a):
        """Effective memory address of an operand (None for direct/immediate)."""
        k = a[0]
        if k == 'ind':
            return self.rd16(self.rptr(a[1]))
        if k == 'inc':
            return self.rd16(self.rptr(a[1]))
        if k == 'sidx':
            return (self.rd16(self.rptr(a[1])) + a[2]) & 0xFFFF
        if k == 'lidx':
            return (self.rd16(self.rptr(a[1])) + a[2]) & 0xFFFF
        return None

    def opnd(self, a, size, post=True):
        k = a[0]
        if k == 'dir':
            return self.regr(a[1], size)
        if k == 'imm':
            return a[1]
        addr = self.ea(a)
        v = self.rd8(addr) if size == 1 else self.rd16(addr)
        if k == 'inc' and post:
            p = self.rptr(a[1])
            self.wr16(p, self.rd16(p) + size)
        return v

    # ---------- stack ----------
    def sp_addr(self, alt):
        return 0x22 if alt else 0x20

    def push(self, v, alt=False):
        spa = self.sp_addr(alt)
        sp = (self.rd16(spa) - 2) & 0xFFFF
        self.wr16(spa, sp)
        self.wr16(sp, v)

    def pop(self, alt=False):
        spa = self.sp_addr(alt)
        sp = self.rd16(spa)
        v = self.rd16(sp)
        self.wr16(spa, sp + 2)
        return v

    def psw(self):
        f = (self.z << 7) | (self.n << 6) | (self.v << 5) | (self.vt << 4) | (self.c << 3) | (self.st << 0)
        return (self.i << 15) | (1 << 14) | ((self.mb & 0xF) << 10) | ((self.rb & 3) << 8) | f

    def set_psw(self, w):
        self.i = bool(w & 0x8000)
        self.mb = (w >> 10) & 0xF
        self.rb = (w >> 8) & 3
        self.z, self.n, self.v = bool(w & 0x80), bool(w & 0x40), bool(w & 0x20)
        self.vt, self.c, self.st = bool(w & 0x10), bool(w & 8), bool(w & 1)

    # ---------- flags ----------
    def fz(self, r, size):
        r &= MASK[size]
        self.z = r == 0
        self.n = bool(r & SIGN[size])
        return r

    def add(self, x, y, size, carry=0):
        m = MASK[size]
        r = x + y + carry
        self.c = r > m
        sx, sy, sr = x & SIGN[size], y & SIGN[size], r & SIGN[size]
        self.v = (sx == sy) and (sr != sx)
        if self.v:
            self.vt = True
        return self.fz(r, size)

    def sub(self, b, a, size, borrow=0):
        m = MASK[size]
        r = (b - a - borrow)
        self.c = r >= 0          # no borrow
        r &= m
        sb, sa, sr = b & SIGN[size], a & SIGN[size], r & SIGN[size]
        self.v = (sb != sa) and (sr != sb)
        if self.v:
            self.vt = True
        return self.fz(r, size)

    def cond(self, c):
        return {
            'jnst': not self.st, 'jst': self.st, 'jnc': not self.c, 'jc': self.c,
            'jnv': not self.v, 'jv': self.v, 'jnvt': not self.vt, 'jvt': self.vt,
            'jgtu': self.c and not self.z, 'jleu': (not self.c) or self.z,
            'jgt': not (self.n or self.z), 'jle': self.n or self.z, 'jge': not self.n, 'jlt': self.n,
            'jne': not self.z, 'je': self.z}[c]

    # ---------- execution ----------
    def fetch_ins(self, pc):
        b = self.fb
        return decode(lambda x: self.img.byte(b, x), pc)

    def run_call(self, callee_bank, callee, caller_bank, ret_addr, limit=6000):
        """Simulate `call callee` from caller_bank with return address ret_addr.
        Returns ('ret', k) where execution came back to caller_bank:ret_addr + k,
        ('up', None) if a ret went through the slot above (never returns to the call),
        or ('unresolved', reason)."""
        self.wr16(0x20, 0x1F00)
        self.wr16(0x22, 0x1E00)
        self.push(0xBEEF)             # the caller's own return address (slot above)
        slot = self.rd16(0x20) - 2
        self.push(ret_addr)
        self.watch = (slot, slot + 4)
        self.arg_window = (caller_bank, ret_addr, ret_addr + 0x40)
        self.mb = caller_bank
        self.fb = callee_bank
        self.pending_mb = callee_bank if callee_bank != caller_bank else None
        pc = callee
        try:
            for _ in range(limit):
                self.steps += 1
                ins = self.fetch_ins(pc)
                if ins.kind == 'ill':
                    return ('unresolved', 'illegal opcode at %x:%04x' % (self.fb, pc))
                apply = self.pending_mb
                self.pending_mb = None
                sp_before = self.rd16(0x20)
                nxt, taken = self.exec(ins, pc)
                if ins.kind in ('popp', 'retei', 'pop') and not ins.alt and sp_before in (slot, slot + 2) \
                        and not (ins.kind == 'retei' and sp_before == slot and
                                 0 <= ((nxt - ret_addr) & 0xFFFF) <= 0x40):
                    return ('unwind', '%s through the call frame at %x:%04x' % (ins.kind, self.fb, pc)) \
                        if ins.kind != 'pop' or sp_before == slot + 2 else self._pop_slot_ok(ins, pc)
                if ins.kind in ('ret', 'retei') and not ins.alt:
                    if sp_before == slot:
                        k = (nxt - ret_addr) & 0xFFFF
                        if k <= 0x40:
                            if self.fb != caller_bank:
                                return ('unresolved', 'returned to bank %x, not the caller bank %x' % (self.fb, caller_bank))
                            return ('ret', k)
                        # a return through the slot to another routine (P3M 8:341B pushes 3109):
                        # the run goes on; the next return through the slot decides
                    elif sp_before == slot + 2:
                        return ('up', None)
                    elif sp_before > slot + 2:
                        return ('unresolved', 'stack above the call frame')
                if apply is not None and ins.kind != 'popp':
                    self.mb = apply
                pc = nxt
            # step limit: if the return slot already holds the return address plus k, with the
            # stack below it (the argument reader is done and the routine is waiting on a device),
            # report that k as 'slot'
            self.in_ret = True       # the final look at the slot is not the callee's read
            k = (self.rd16(slot) - ret_addr) & 0xFFFF
            self.in_ret = False
            if self.rd16(0x20) <= slot and 0 < k <= 0x40:
                return ('slot', k)
            return ('unresolved', 'step limit')
        except Stop as e:
            return ('unresolved', str(e))

    def _pop_slot_ok(self, ins, pc):
        raise _Continue()

    def branch(self, ins, target, taken):
        """Apply the ROMBANK / POPP fetch-bank rules after a taken branch."""
        if not taken:
            return
        if ins.rombank is not None:
            self.fb = ins.rombank
            if ins.kind in ('jcc', 'jbit', 'djnz'):
                self.mb = ins.rombank
            else:
                self.pending_mb = ins.rombank
            self.popp_mb = None
        elif self.popp_mb is not None:
            self.fb = self.popp_mb
            self.popp_mb = None

    def exec(self, ins, pc):
        nxt = (pc + ins.len) & 0xFFFF
        self.rombank = ins.rombank
        k = ins.kind
        taken = False
        try:
            if k in ('nop', 'di', 'ei', 'clrvt', 'bank') or k in ('clc', 'stc'):
                if k == 'clc':
                    self.c = False
                elif k == 'stc':
                    self.c = True
                elif k == 'clrvt':
                    self.vt = False
                elif k == 'bank':
                    self.rb = ins.bank
                elif k == 'di':
                    self.i = False
                elif k == 'ei':
                    self.i = True
            elif k == 'skip':
                nxt = (pc + 2) & 0xFFFF
            elif k == 'unary':
                s = ins.size
                x = self.regr(ins.reg, s)
                if ins.alu == 'clr':
                    self.regw(ins.reg, s, 0)
                    self.z, self.n, self.c, self.v = True, False, False, False
                elif ins.alu == 'cpl':
                    self.regw(ins.reg, s, self.fz(~x, s))
                elif ins.alu == 'neg':
                    self.regw(ins.reg, s, self.sub(0, x, s))
                elif ins.alu == 'inc':
                    self.regw(ins.reg, s, self.add(x, 1, s))
                elif ins.alu == 'dec':
                    self.regw(ins.reg, s, self.sub(x, 1, s))
                elif ins.alu == 'sex':
                    if s == 1:
                        self.regw(ins.reg, 2, (x | 0xFF00) if x & 0x80 else x)
                    else:
                        self.regw(ins.reg, 4, (x | 0xFFFF0000) if x & 0x8000 else x)
            elif k == 'shift':
                s = ins.size
                cnt = ins.count[1] if ins.count[0] == 'imm' else self.regr(ins.count[1], 1)
                x = self.regr(ins.reg, s)
                m = MASK[s]
                if cnt:
                    if ins.alu == 'shl':
                        self.c = bool((x << (cnt - 1)) & SIGN[s])
                        r = (x << cnt) & m
                    elif ins.alu == 'shr':
                        self.c = bool((x >> (cnt - 1)) & 1)
                        r = x >> cnt
                    else:
                        sx = x - (m + 1) if x & SIGN[s] else x
                        self.c = bool((sx >> (cnt - 1)) & 1)
                        r = (sx >> cnt) & m
                    self.regw(ins.reg, s, self.fz(r, s))
            elif k == 'norm':
                x = self.regr(ins.reg, 4)
                n = 0
                while n < 31 and x and not x & 0x80000000:
                    x = (x << 1) & 0xFFFFFFFF
                    n += 1
                self.regw(ins.reg, 4, x)
                self.regw(ins.count[1], 1, n)
                self.z = x == 0
            elif k in ('alu2', 'alu3'):
                s = ins.size
                a = self.opnd(ins.a, s)
                b = self.regr(ins.b, s)
                dst = ins.d if k == 'alu3' else ins.b
                op = ins.alu
                if op == 'and':
                    self.regw(dst, s, self.fz(a & b, s))
                    self.c = self.v = False
                elif op == 'or':
                    self.regw(dst, s, self.fz(a | b, s))
                    self.c = self.v = False
                elif op == 'xor':
                    self.regw(dst, s, self.fz(a ^ b, s))
                    self.c = self.v = False
                elif op == 'add':
                    self.regw(dst, s, self.add(b, a, s))
                elif op == 'adc':
                    self.regw(dst, s, self.add(b, a, s, int(self.c)))
                elif op == 'sub':
                    self.regw(dst, s, self.sub(b, a, s))
                elif op == 'sbb':
                    self.regw(dst, s, self.sub(b, a, s, int(not self.c)))
                elif op == 'cmp':
                    self.sub(b, a, s)
                elif op == 'mul':
                    if ins.signed:
                        sa = a - (MASK[s] + 1) if a & SIGN[s] else a
                        sb_ = b - (MASK[s] + 1) if b & SIGN[s] else b
                        r = (sa * sb_) & MASK[2 * s if s < 4 else 4]
                    else:
                        r = a * b
                    self.regw(dst, 2 * s, r)
                elif op == 'div':
                    d = self.regr(ins.b, 2 * s)
                    if a == 0:
                        self.v = True
                        q = r = 0
                    else:
                        q, r = divmod(d, a)
                    if s == 1:
                        self.regw(ins.b, 2, (q & 0xFF) | ((r & 0xFF) << 8))
                    else:
                        self.regw(ins.b, 4, (q & 0xFFFF) | ((r & 0xFFFF) << 16))
            elif k == 'ld':
                if ins.alu == 'ld':
                    v = self.opnd(ins.a, ins.size)
                    self.regw(ins.b, ins.size, v)
                else:
                    v = self.opnd(ins.a, 1)
                    if ins.alu == 'ldsbw' and v & 0x80:
                        v |= 0xFF00
                    self.regw(ins.b, 2, v)
            elif k == 'st':
                v = self.regr(ins.b, ins.size)
                a = ins.a
                if a[0] == 'dir':
                    self.regw(a[1], ins.size, v)
                elif a[0] == 'imm':
                    raise Stop('store to immediate')
                else:
                    addr = self.ea(a)
                    if 0x20 <= addr < 0x24:
                        pass     # a zeroed-RAM pointer aimed at SP/ASP: not what the code does
                    elif ins.size == 1:
                        self.wr8(addr, v)
                    else:
                        self.wr16(addr, v)
                    if a[0] == 'inc':
                        p = self.rptr(a[1])
                        self.wr16(p, self.rd16(p) + ins.size)
            elif k == 'push':
                v = self.opnd(ins.a, 2)
                self.push(v, ins.alt)
            elif k == 'pop':
                v = self.pop(ins.alt)
                a = ins.a
                if a[0] == 'dir':
                    self.regw(a[1], 2, v)
                else:
                    addr = self.ea(a)
                    self.wr16(addr, v)
                    if a[0] == 'inc':
                        p = self.rptr(a[1])
                        self.wr16(p, self.rd16(p) + 2)
            elif k == 'pushp':
                self.push(self.psw(), ins.alt)
            elif k == 'popp':
                w = self.pop(ins.alt)
                self.set_psw(w)
                self.popp_mb = self.mb if self.fb != self.mb else None
            elif k in ('sjmp', 'jump'):
                nxt = ins.target
                taken = True
            elif k in ('scall', 'call'):
                self.push(nxt, ins.alt)
                nxt = ins.target
                taken = True
            elif k == 'jcc':
                if self.cond(ins.cond):
                    nxt, taken = ins.target, True
            elif k == 'jbit':
                x = self.regr(ins.reg, 1)
                if bool(x & (1 << ins.bit)) == ins.set:
                    nxt, taken = ins.target, True
            elif k == 'djnz':
                x = (self.regr(ins.reg, 1) - 1) & 0xFF
                self.regw(ins.reg, 1, x)
                if x:
                    nxt, taken = ins.target, True
            elif k in ('ret', 'retei'):
                self.in_ret = True
                try:
                    nxt = self.pop(ins.alt)
                finally:
                    self.in_ret = False
                taken = True
                if k == 'retei':
                    self.i = True
            else:
                raise Stop('unmodelled %s' % k)
        finally:
            self.rombank = None
        self.branch(ins, nxt, taken)
        return nxt, taken
