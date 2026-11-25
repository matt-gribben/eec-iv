"""Print walked instructions of <walk.tsv> between bank:start and bank:end (inclusive); '.' marks a gap."""
import sys
walk, lo, hi = sys.argv[1], sys.argv[2], sys.argv[3]
b0, a0 = lo.split(':'); b1, a1 = hi.split(':')
b0, a0, a1 = int(b0, 16), int(a0, 16), int(a1, 16)
prev = None
for l in open(walk):
    k, by, t, st = l.rstrip('\n').split('\t')
    b, a = k.split(':'); b = int(b, 16); a = int(a, 16)
    if b == b0 and a0 <= a <= a1:
        if prev is not None and a != prev: print('   . gap %04x-%04x' % (prev, a - 1))
        print('%s  %-18s %s' % (k, by, t))
        prev = a + len(by.split(','))
