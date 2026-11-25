"""JCOL against a CVAF1 member: per bank, differing ranges (gap <= 4 merged) with a class:
walked code in the member's walk (M) and/or in JCOL's walk (J), member bytes all 0xFF (fill), VID block
(9:FF00-FFFF; printed as address and length only, never bytes). Bytes are printed for banks 0 and 8 and
for bank-9 ranges below 0xFF00 only.  jdiff.py <tools> <member> <member walk> <jcol walk> [banks]"""
import sys; sys.path.insert(0, sys.argv[1])
from common import *
mem, mw, jw = sys.argv[2], sys.argv[3], sys.argv[4]
want = sys.argv[5].split(',') if len(sys.argv) > 5 else ['0', '8', '9']
A, J = banks(mem), banks('JCOL')
def cov(p):
    c = {}
    for l in open(p):
        k, by, t, s = l.rstrip('\n').split('\t')
        b, a = k.split(':'); b = int(b, 16); a = int(a, 16)
        for i in range(len(by.split(','))): c[(b, a + i)] = (a, t)
    return c
MC, JC = cov(mw), cov(jw)
for bk in ORDER:
    d = [i for i in range(0x2000, 0x10000) if A[bk][i] != J[bk][i]]
    print('bank %x: %d bytes differ' % (bk, len(d)))
    if ('%x' % bk) not in want: continue
    rs = []
    for i in d:
        if rs and i - rs[-1][1] <= 4: rs[-1][1] = i
        else: rs.append([i, i])
    for lo, hi in rs:
        n = hi - lo + 1
        m = sorted({MC[(bk, x)][0] for x in range(lo, hi + 1) if (bk, x) in MC})
        j = sorted({JC[(bk, x)][0] for x in range(lo, hi + 1) if (bk, x) in JC})
        fill = all(A[bk][x] == 0xFF for x in range(lo, hi + 1))
        vid = bk == 9 and lo >= 0xFF00
        cls = []
        if m: cls.append('M-code@' + ','.join('%04x' % x for x in m[:4]))
        if j: cls.append('J-code@' + ','.join('%04x' % x for x in j[:4]) + ('...(%d)' % len(j) if len(j) > 4 else ''))
        if fill: cls.append('was-FF-fill')
        if vid: cls.append('VID')
        if not cls: cls.append('data')
        body = '' if vid else '  %s | %s' % (A[bk][lo:hi+1].hex()[:64], J[bk][lo:hi+1].hex()[:64])
        print('  %x:%04x-%04x n=%d %s%s' % (bk, lo, hi, n, ' '.join(cls), body))
