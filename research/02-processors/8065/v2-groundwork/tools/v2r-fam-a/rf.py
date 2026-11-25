"""Print the Rf0-Rfe register-file words copied from 8:2062 (count byte 8:2060) per image, and
read bank-1 bytes/words at given addresses: rf.py <tools> <names,> [b:addr[w] ...]"""
import sys; sys.path.insert(0, sys.argv[1])
from common import *
for n in sys.argv[2].split(','):
    B = banks(n)
    cnt = B[8][0x2060]
    rf = {0xf0 + 2*i: w(B, 8, 0x2062 + 2*i) for i in range(cnt)}
    out = ['%s cnt=%d' % (n, cnt), ' '.join('R%02x=%04x' % kv for kv in sorted(rf.items()))]
    for spec in sys.argv[3:]:
        wd = spec.endswith('w'); s = spec.rstrip('w')
        b, a = s.split(':'); b = int(b, 16)
        if '+' in a:
            r, d = a.split('+'); a = rf[int(r[1:], 16)] + int(d, 16)
        else:
            a = int(a, 16)
        v = w(B, b, a) if wd else B[b][a]
        out.append('%s=%x:%04x:%s' % (spec, b, a, ('%04x' % v) if wd else ('%02x' % v)))
    print('  '.join(out))
