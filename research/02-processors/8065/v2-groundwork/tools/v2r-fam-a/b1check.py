"""Bank-1 differences of JCOL (and BNQ0/MEZ0) against DNL0 that fall in code-relevant ranges."""
import sys; sys.path.insert(0, sys.argv[1])
from common import *
RANGES = [('vector stubs', 0x2010, 0x205f), ('vector stubs 2', 0xab8a, 0xac10), ('task lists+copy table', 0xa69a, 0xa8af),
          ('period tables', 0xa8b0, 0xaa60), ('word table ab18', 0xab18, 0xab36), ('word table 98dc', 0x98dc, 0x98f0),
          ('svc table 963e', 0x963e, 0x9664), ('loopback table', 0x923e, 0x9245), ('cyl count', 0x5ad3, 0x5ad3),
          ('Rf0 block', 0x2060, 0x2070), ('Rf4 block', 0x273c, 0x2745), ('Rf8+3e..4e', 0x4776, 0x4786), ('Rf6+1d4', 0x3db8, 0x3db9),
          ('HSI/expander tables 9300', 0x9300, 0x9320), ('checksum/code bank-1 walked', 0, 0)]
walk = sys.argv[2]
code = set()
for l in open(walk):
    k, by, t, s = l.rstrip('\n').split('\t')
    if k.startswith('1:'):
        a = int(k[2:], 16)
        for i in range(len(by.split(','))): code.add(a + i)
base = banks('DNL0')
for n in sys.argv[3:]:
    B = banks(n)
    d = [i for i in range(0x2000, 0x10000) if base[1][i] != B[1][i]]
    print('== %s vs DNL0 bank 1: %d bytes differ; %d in walked bank-1 instructions' % (n, len(d), len([x for x in d if x in code])))
    for name, lo, hi in RANGES:
        if hi == 0: continue
        h = [x for x in d if lo <= x <= hi]
        if h: print('   %s 1:%04x-%04x: %d differ: %s' % (name, lo, hi, len(h), ' '.join('%04x' % x for x in h[:12])))
    print('   min/max differing address: %04x-%04x' % (min(d), max(d)) if d else '')
