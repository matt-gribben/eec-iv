"""For each bank:addr given, print the walked instructions from n before to m after it."""
import sys
walk = sys.argv[1]; before = int(sys.argv[2]); after = int(sys.argv[3]); keys = sys.argv[4:]
L = [l.rstrip('\n').split('\t') for l in open(walk)]
idx = {r[0]: i for i, r in enumerate(L)}
for k in keys:
    i = idx.get(k)
    if i is None: print('?? ' + k); continue
    for r in L[max(0, i - before): i + after + 1]:
        print(('>> ' if r[0] == k else '   ') + '%s  %-18s %s' % (r[0], r[1], r[2]))
    print('   ---')
