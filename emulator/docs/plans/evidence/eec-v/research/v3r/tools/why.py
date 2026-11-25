"""Show where a callee's non-clean outcomes are: python3 -I why.py MEMBER BANK:ADDR [...]"""
import os, pickle, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import Image
import stackchk
from collections import Counter

class Where(stackchk.Checker):
    pass

def main():
    m = sys.argv[1]
    r = pickle.load(open(os.path.join(stackchk.OUT, 'walks', m + '.pkl'), 'rb'))
    img = Image(r['group'], m, r['path'])
    ck = stackchk.Checker(img, r)
    orig = Counter.__iadd__
    for spec in sys.argv[2:]:
        b, a = spec.split(':')
        b, a = int(b, 16), int(a, 16)
        # re-run the walk of this callee only, logging event addresses
        events = []
        real_dec = ck.dec
        def dec(bb, aa, real_dec=real_dec):
            ins = real_dec(bb, aa)
            if ins is not None:
                regs = stackchk.regs_of(ins)
                if any(x in stackchk.SPREGS for x in regs) or ins.kind in ('retei', 'pop') or ins.kind == 'ill':
                    events.append('%x:%04x %s' % (bb, aa, ins.kind))
            return ins
        ck.dec = dec
        ck.memo = {}
        res = ck.check(b, a)
        ck.dec = real_dec
        print('==', spec, dict(res))
        for e in sorted(set(events))[:40]:
            print('   ', e)

main()
