"""Resolve each of the 40 vectors in every bank to its final handler (follows jump/sjmp/rombank jump)."""
import sys; sys.path.insert(0, sys.argv[1])
from common import *
import re
def resolve(name, b, a, hops=0):
    ins = dis(name, b, a, 1)[0]
    t = ins[3]
    m = re.match(r'(?:rombank (\d); )?(?:jump|sjmp)\s+([0-9a-f]+)$', t)
    if m and hops < 4:
        nb = int(m.group(1)) if m.group(1) else b
        return resolve(name, nb, int(m.group(2), 16), hops + 1)
    return (b, a, t, ins[2])
for name in sys.argv[2:]:
    B = banks(name)
    print('==', name)
    for p in range(40):
        cells = set()
        stubs = []
        for b in ORDER:
            v = w(B, b, 0x2010 + 2*p)
            r = resolve(name, b, v)
            cells.add((r[0], r[1]))
            stubs.append('%x:%04x' % (b, v))
        (rb, ra), = cells if len(cells) == 1 else (('?', 0),)
        r = resolve(name, 8, w(B, 8, 0x2010 + 2*p))
        print('p%-2d %s  first=%s  stubs=%s  %s' % (p, ('%x:%04x' % (rb, ra)) if len(cells) == 1 else 'MIXED %s' % cells, r[2], ' '.join(stubs), ''))
