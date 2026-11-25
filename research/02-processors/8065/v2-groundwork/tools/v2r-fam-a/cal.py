"""Print the bank-1 constants the interrupt/timer code reads, per image (CVAF1 layout or MPAL6 layout)."""
import sys; sys.path.insert(0, sys.argv[1])
from common import *
for n in sys.argv[2:]:
    B = banks(n)
    rf = {0xf0 + 2*i: w(B, 8, 0x2062 + 2*i) for i in range(B[8][0x2060])}
    b1 = lambda a: B[1][a]
    w1 = lambda a: w(B, 1, a)
    cyl = b1(rf[0xf4] + 2)
    tabs = {2: 'A', 4: 'B', 6: 'C'}
    print('==', n, 'Rf4+2 (cylinder selector) =', cyl, ' Rf4+3,4,5 =', b1(rf[0xf4]+3), b1(rf[0xf4]+4), b1(rf[0xf4]+5))
    print('   Rf8+4e =', b1(rf[0xf8]+0x4e), ' Rf8+40 =', b1(rf[0xf8]+0x40), ' Rf8+3e =', b1(rf[0xf8]+0x3e))
    print('   Rf0+2..6 =', [b1(rf[0xf0]+i) for i in range(2, 7)])
