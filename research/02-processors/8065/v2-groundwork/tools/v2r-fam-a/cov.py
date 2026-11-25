"""Byte coverage of a walk: per bank bytes covered, overlapping instruction starts, walked bytes in 0xFF fill and in 9:FF00-FFFF."""
import sys; sys.path.insert(0, sys.argv[1])
from common import *
name = sys.argv[2]
B = banks(name)
cov = {b: {} for b in ORDER}
for l in open(sys.argv[3]):
    k, by, t, st = l.rstrip('\n').split('\t')
    b, a = k.split(':'); b = int(b, 16); a = int(a, 16)
    n = len(by.split(','))
    for i in range(n):
        cov[b].setdefault(a + i, set()).add(a)
for b in ORDER:
    ov = [x for x, s in cov[b].items() if len(s) > 1]
    ff = [x for x in cov[b] if B[b][x & 0xFFFF] == 0xFF]
    vid = [x for x in cov[b] if b == 9 and x >= 0xFF00]
    print('bank %x: %d bytes covered; %d bytes with two instruction starts %s; %d covered bytes are 0xFF; %d in 9:FF00-' % (
        b, len(cov[b]), len(ov), ' '.join('%04x' % x for x in sorted(ov)[:12]), len(ff), len(vid)))
    if len(sys.argv) > 4:
        lo, hi = int(sys.argv[4], 16), int(sys.argv[5], 16)
        print('  in %04x-%04x: %d' % (lo, hi, len([x for x in cov[b] if lo <= x <= hi])))
