# Decode inline-argument calls (call 7530/74ba/7525/752a/74af etc.) in T4J1: rom.py-style.
# usage: inl.py ROM ADDR...   (ADDR = address of the 3-byte call instruction)
import sys
rom = open(sys.argv[1], 'rb').read()
BASE = 0x2000
bases = {0:0xD992, 2:0xDBBA, 4:0xDD88, 6:0xE6E6, 8:0xEA42, 0xa:0xEF44, 0xc:0xF1DA, 0xe:0xFD2C}
def b(a): return rom[a-BASE]
for s in sys.argv[2:]:
    a = int(s, 16)
    op = b(a)
    if op == 0xef:
        tgt = (a + 3 + (b(a+1) | b(a+2) << 8)) & 0xffff; p = a + 3
    elif (op & 0xf8) == 0x28:
        off = ((op & 7) << 8) | b(a+1)
        if off & 0x400: off -= 0x800
        tgt = (a + 2 + off) & 0xffff; p = a + 2
    else:
        print(f"{a:04x}: not a call ({op:02x})"); continue
    lo, hi = b(p), b(p+1)
    n = hi >> 4
    tbl = bases.get(n, 0) + (lo | (hi & 0x0f) << 8)
    var = b(p+2) | b(p+3) << 8
    print(f"{a:04x}: call {tgt:04x} table/fn 0x{tbl:04x} (R{0xf0+n:02x}+0x{lo | (hi & 0xf) << 8:03x}) input 0x{var:04x}")
