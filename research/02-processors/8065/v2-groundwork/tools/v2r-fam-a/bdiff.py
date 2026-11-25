"""Byte compare two images per bank; print counts and clustered ranges (gap <= 4 merges)."""
import sys; sys.path.insert(0, sys.argv[1])
from common import *
a, b = sys.argv[2], sys.argv[3]
show = sys.argv[4:] and sys.argv[4].split(',') or []
A, Bb = banks(a), banks(b)
for bk in ORDER:
    d = [i for i in range(0x2000, 0x10000) if A[bk][i] != Bb[bk][i]]
    print('bank %x: %d bytes differ (0x2000-0xFFFF)' % (bk, len(d)))
    if str(bk) in show or ('%x' % bk) in show:
        rs = []
        for i in d:
            if rs and i - rs[-1][1] <= 4:
                rs[-1][1] = i
            else:
                rs.append([i, i])
        for lo, hi in rs:
            print('  %x:%04x-%04x  %s  |  %s' % (bk, lo, hi, A[bk][lo:hi+1].hex(), Bb[bk][lo:hi+1].hex()))
