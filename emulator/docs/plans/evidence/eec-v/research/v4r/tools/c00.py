"""c00.py NAME...: stores into the 0x0C00 device window: absolute [R0+0cXX] and [Rb+dd] within 40 lines after ldw Rb,0c00.
Prints offsets with site counts (linear sweep)."""
import sys, os, re, glob, collections
L = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'lin')
LN = re.compile(r'^([0-9a-f]):([0-9a-f]{4}): ([0-9a-f,]+)\s+(\S+)\s*(.*)$')
for n in sys.argv[1:]:
    st = collections.defaultdict(list); rd = collections.defaultdict(list)
    for p in sorted(glob.glob(os.path.join(L, n + '.*.txt'))):
        base = {}; k = 0
        for ln in open(p):
            m = LN.match(ln.rstrip())
            if not m: continue
            k += 1
            bk, a, by, mn, ops = m.groups(); site = '%s:%s' % (bk, a.upper())
            mm = re.match(r'(R[0-9a-f]+),c00$', ops)
            if mn == 'ldw' and mm: base[mm.group(1)] = k; continue
            for r, o in re.findall(r'\[(R[0-9a-f]+)\+([0-9a-f]+)\]', ops):
                if r == 'R0' and len(o) == 3 and o.startswith('c'):
                    off_ = int(o, 16) - 0xC00
                elif r in base and k - base[r] < 40 and len(o) <= 2:
                    off_ = int(o, 16)
                else: continue
                (st if mn.startswith('st') or mn in ('orb','an2b') and ops.startswith('[') else rd)[off_].append(site)
    print('==', n)
    print('  stores:', ' '.join('%02X(%d)' % (o, len(v)) for o, v in sorted(st.items())))
    print('  reads :', ' '.join('%02X(%d)' % (o, len(v)) for o, v in sorted(rd.items())))
