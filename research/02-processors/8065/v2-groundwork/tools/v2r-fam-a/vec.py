import sys; sys.path.insert(0, sys.argv[1])
from common import *
name = sys.argv[2]
B = banks(name)
for p in range(40):
    row = []
    for b in ORDER:
        v = w(B, b, 0x2010 + 2*p)
        ins = dis(name, b, v, 3)
        t = ' ; '.join(x[3] for x in ins[:2])
        row.append('%x:%04x[%s]' % (b, v, t))
    print('p%-2d ' % p + ' | '.join(row))
