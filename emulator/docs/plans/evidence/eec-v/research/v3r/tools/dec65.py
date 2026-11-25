"""8065 instruction decoder: a line-for-line port of emulator/src/decode.rs decode_8065 (f5d7b00).

decode(fetch, addr) -> Ins. `fetch(a)` returns the byte at a in the bank being decoded.
Checked against the pinned eec-dis by check_dec.py (length, mnemonic class, target).
"""

COND = ['jnst', 'jleu', 'jgt', 'jnc', 'jnvt', 'jnv', 'jge', 'jne',
        'jst', 'jgtu', 'jle', 'jc', 'jvt', 'jv', 'jlt', 'je']


def takes_alt(op):
    return 0x28 <= op <= 0x2F or 0xC8 <= op <= 0xCF or op == 0xEF or 0xF0 <= op <= 0xF3


class Ins:
    __slots__ = ('addr', 'len', 'op', 'kind', 'rombank', 'alt', 'signed', 'size', 'alu', 'a', 'b', 'd',
                 'reg', 'count', 'target', 'cond', 'bit', 'set', 'bank')

    def __init__(self, addr):
        self.addr = addr
        self.len = 0
        self.op = None
        self.kind = 'ill'
        self.rombank = None
        self.alt = self.signed = False
        self.size = self.alu = self.a = self.b = self.d = self.reg = self.count = None
        self.target = self.cond = self.bit = self.set = self.bank = None

    def __repr__(self):
        return '<%04x %s %s len=%d rb=%s a=%s b=%s d=%s t=%s>' % (
            self.addr, self.kind, self.alu, self.len, self.rombank, self.a, self.b, self.d,
            None if self.target is None else '%04x' % self.target)


class _C:
    def __init__(self, fetch, addr):
        self.f, self.pc, self.start = fetch, addr, addr
        self.over = False

    def u8(self):
        if self.pc > 0xFFFF:
            self.over = True
            return 0xFF
        b = self.f(self.pc)
        self.pc += 1
        return b

    def u16(self):
        lo = self.u8()
        return lo | (self.u8() << 8)

    def aop(self, op, imm_size):
        m = op & 3
        if m == 0:
            return ('dir', self.u8())
        if m == 1:
            return ('imm', self.u8() if imm_size == 1 else self.u16())
        x = self.u8()
        if m == 2:
            return ('ind', x) if x & 1 == 0 else ('inc', x & 0xFE)
        if x & 1 == 0:
            d = self.u8()
            return ('sidx', x, d - 256 if d >= 128 else d)
        return ('lidx', x & 0xFE, self.u16())


def _rel(nxt, disp):
    return (nxt + disp) & 0xFFFF


def decode(fetch, addr):
    c = _C(fetch, addr)
    ins = Ins(addr)
    op = c.u8()
    if op == 0x10:
        ins.rombank = c.u8() & 0x0F
        op = c.u8()
    if op == 0xFE:
        op = c.u8()
        if takes_alt(op):
            ins.alt = True
        else:
            ins.signed = True
    ins.op = op
    if op == 0xF1:
        ins.kind = 'retei'
    elif op in (0xF4, 0xF5, 0xF6, 0xFD):
        ins.kind = 'bank'
        ins.bank = {0xF4: 0, 0xF5: 1, 0xF6: 2, 0xFD: 3}[op]
    elif op == 0x10:
        ins.kind = 'ill'
    else:
        _body(op, c, ins)
    ins.len = c.pc - addr
    if c.over:
        ins.kind = 'ill'
    return ins


def _body(op, c, ins):
    if op == 0x00:
        ins.kind = 'skip'
    elif op in (0x01, 0x02, 0x03, 0x05, 0x06, 0x07, 0x11, 0x12, 0x13, 0x15, 0x16, 0x17):
        ins.kind = 'unary'
        ins.alu = {1: 'clr', 2: 'cpl', 3: 'neg', 5: 'dec', 6: 'sex', 7: 'inc'}[op & 0xF]
        ins.size = 1 if op >= 0x10 else 2
        ins.reg = c.u8()
    elif op in (0x08, 0x09, 0x0A, 0x0C, 0x0D, 0x0E, 0x18, 0x19, 0x1A):
        ins.kind = 'shift'
        ins.alu = {8: 'shr', 9: 'shl', 0xA: 'asr', 0xC: 'shr', 0xD: 'shl', 0xE: 'asr'}[op & 0xF]
        ins.size = 1 if op >= 0x10 else (4 if op >= 0x0C else 2)
        n = c.u8()
        ins.count = ('imm', n) if n < 16 else ('dir', n)
        ins.reg = c.u8()
    elif op == 0x0F:
        ins.kind = 'norm'
        ins.count = ('dir', c.u8())
        ins.reg = c.u8()
        ins.size = 4
    elif 0x20 <= op <= 0x2F:
        lo = c.u8()
        disp = ((op & 7) << 8) | lo
        if disp & 0x400:
            disp -= 0x800
        ins.target = _rel(c.pc, disp)
        ins.kind = 'sjmp' if op & 8 == 0 else 'scall'
    elif 0x30 <= op <= 0x3F:
        ins.reg = c.u8()
        d = c.u8()
        d = d - 256 if d >= 128 else d
        ins.target = _rel(c.pc, d)
        ins.kind = 'jbit'
        ins.set = bool(op & 8)
        ins.bit = op & 7
    elif 0x40 <= op <= 0x5F:
        ins.kind = 'alu3'
        ins.size = 2 if op < 0x50 else 1
        ins.alu = ['and', 'add', 'sub', 'mul'][(op >> 2) & 3]
        ins.a = c.aop(op, ins.size)
        ins.b = c.u8()
        ins.d = c.u8()
    elif 0x60 <= op <= 0x7F:
        ins.kind = 'alu2'
        ins.size = 2 if op < 0x70 else 1
        ins.alu = ['and', 'add', 'sub', 'mul'][(op >> 2) & 3]
        ins.a = c.aop(op, ins.size)
        ins.b = c.u8()
    elif 0x80 <= op <= 0x9F:
        ins.kind = 'alu2'
        ins.size = 2 if op < 0x90 else 1
        ins.alu = ['or', 'xor', 'cmp', 'div'][(op >> 2) & 3]
        ins.a = c.aop(op, ins.size)
        ins.b = c.u8()
    elif 0xA0 <= op <= 0xBF:
        word = op < 0xB0
        sel = (op >> 2) & 3
        if sel == 0:
            ins.kind = 'ld'
            ins.alu = 'ld'
            ins.size = 2 if word else 1
            ins.a = c.aop(op, ins.size)
        elif sel == 3:
            ins.kind = 'ld'
            ins.alu = 'ldzbw' if word else 'ldsbw'
            ins.size = 2
            ins.a = c.aop(op, 1)
        else:
            ins.kind = 'alu2'
            ins.size = 2 if word else 1
            ins.alu = 'adc' if sel == 1 else 'sbb'
            ins.a = c.aop(op, ins.size)
        ins.b = c.u8()
    elif op in (0xC1, 0xC5, 0xCD):
        ins.kind = 'ill'
    elif 0xC0 <= op <= 0xC7:
        ins.kind = 'st'
        ins.size = 2 if op < 0xC4 else 1
        ins.a = c.aop(op, ins.size)
        ins.b = c.u8()
    elif 0xC8 <= op <= 0xCB:
        ins.kind = 'push'
        ins.size = 2
        ins.a = c.aop(op, 2)
    elif 0xCC <= op <= 0xCF:
        ins.kind = 'pop'
        ins.size = 2
        ins.a = c.aop(op, 2)
    elif 0xD0 <= op <= 0xDF:
        d = c.u8()
        d = d - 256 if d >= 128 else d
        ins.target = _rel(c.pc, d)
        ins.kind = 'jcc'
        ins.cond = COND[op & 0xF]
    elif op == 0xE0:
        ins.reg = c.u8()
        d = c.u8()
        d = d - 256 if d >= 128 else d
        ins.target = _rel(c.pc, d)
        ins.kind = 'djnz'
    elif op in (0xE7, 0xEF):
        d = c.u16()
        d = d - 0x10000 if d >= 0x8000 else d
        ins.target = _rel(c.pc, d)
        ins.kind = 'jump' if op == 0xE7 else 'call'
    elif op == 0xF0:
        ins.kind = 'ret'
    elif op == 0xF2:
        ins.kind = 'pushp'
    elif op == 0xF3:
        ins.kind = 'popp'
    elif op in (0xF7, 0xFF):
        ins.kind = 'nop'
    elif op in (0xF8, 0xF9, 0xFC):
        ins.kind = {0xF8: 'clc', 0xF9: 'stc', 0xFC: 'clrvt'}[op]
    elif op == 0xFA:
        ins.kind = 'di'
    elif op == 0xFB:
        ins.kind = 'ei'
    else:
        ins.kind = 'ill'
