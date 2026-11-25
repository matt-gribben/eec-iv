"""Decode the JCOL table at 0:fe00 the way the routine 8:ff57-ffff reads it (static, addresses only)."""
import sys; sys.path.insert(0, sys.argv[1])
from common import *
B = banks('JCOL')
p = 0xfe00
def rd():
    global p
    v = w(B, 0, p); p += 2; return v
# part 1: word copies into 0x1F20 + 2n
dst = 0x1f20; part1 = []
while True:
    v = rd()
    if v == 0xfffe: part1.append(('0', dst)); dst += 2; continue
    if v == 0xffff: part1.append(('skip', dst)); dst += 2; continue
    if v == 0: break
    part1.append(('w[%04x]' % v, dst)); dst += 2
print('part 1 (ldw [src] -> stw [0x1F20+2n]):', len(part1), 'slots, 0x%04x-0x%04x' % (0x1f20, dst - 1))
print('  ', ' '.join('%s->%04x' % x for x in part1))
part2 = []
while True:
    v = rd()
    if v == 0xfffe: val = '0'
    elif v == 0: break
    else: val = 'b[%04x]' % v
    d = rd(); part2.append((val, d))
print('part 2 (byte copies):', ' '.join('%s->%04x' % x for x in part2))
# part 3: bit packing groups
groups = []
while True:
    cur = None; bits = []; n = 0
    while True:
        v = rd()
        if v == 0: break
        if v == 0xfffe:
            bits.append('0'); n += 1
            if n == 8: break
            continue
        m = rd()
        hi = m >> 8
        if cur is not None and cur != hi: p -= 4; break
        cur = hi; bits.append('b[%04x]&%02x' % (v, m & 0xff)); n += 1
        if n == 8: break
    if cur is None and not bits: break
    groups.append(('%02x' % cur if cur is not None else '?', bits))
    if v == 0: break
for g in groups: print('part 3 byte 0x1F%s <- bits %s' % g)
print('table ends at 0:%04x' % p)
