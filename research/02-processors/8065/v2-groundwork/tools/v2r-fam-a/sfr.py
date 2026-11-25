"""List every walked instruction that references an SFR (0x02-0x1F) directly, with register bank states.
A word-direct reference to an odd register is bank-1 RAM (HWREF Table 6-6), shown as 'oddRAM'."""
import sys, os
GW = __import__('os').environ.get('EEC_GW_TOOLS', 'research/02-processors/8065/v2-groundwork/tools')
sys.path.insert(0, GW)
import ptrstores as P
walk = sys.argv[1]
want = set(int(x, 16) for x in sys.argv[2].split(',')) if len(sys.argv) > 2 and sys.argv[2] else set(range(2, 0x20))
for l in open(walk):
    k, by, t, st = l.rstrip('\n').split('\t')
    bys = [int(x, 16) for x in by.split(',')]
    i = P.Ins(P.pk(k), bys, t)
    regs = []
    sz = i.size or 1
    if i.aop and i.aop[0] == 'dir': regs.append((i.aop[1], 'src', sz if i.kind not in ('ld',) or i.alu == 'ld' else 1))
    if i.aop and i.aop[0] in ('ind', 'inc', 'sidx', 'lidx') and i.aop[1] < 0x20: regs.append((i.aop[1], 'ptr', 2))
    for f, role in (('b', 'b'), ('d', 'd'), ('reg', 'reg')):
        v = getattr(i, f)
        if v is not None: regs.append((v, role, sz))
    if i.count and i.count[0] == 'dir': regs.append((i.count[1], 'cnt', 1))
    hits = []
    for r, role, s in regs:
        if 2 <= r < 0x20 and r in want:
            if s == 2 and r & 1 and role != 'ptr':
                hits.append('R%x:%s:oddRAM' % (r, role))
            else:
                hits.append('R%x:%s' % (r, role))
    if hits:
        print('%s\t%-22s\t%-34s\trb=%s\t%s' % (k, by, t, st, ' '.join(hits)))
