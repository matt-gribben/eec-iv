"""hso.py NAME...: every write to the HSO command register 0x0D in the linear listings, grouped.
Immediate commands are decoded (b4-b0 channel, b5 level, b7 T). Linear sweep: sites inside data are possible."""
import sys, os, re, glob, collections
L = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'lin')
LN = re.compile(r'^([0-9a-f]):([0-9a-f]{4}): ([0-9a-f,]+)\s+(\S+)\s*(.*)$')
for n in sys.argv[1:]:
    imm = collections.defaultdict(list); reg = []
    for p in sorted(glob.glob(os.path.join(L, n + '.*.txt'))):
        for ln in open(p):
            m = LN.match(ln.rstrip())
            if not m: continue
            bk, a, by, mn, ops = m.groups(); bs = by.split(',')
            site = '%s:%s' % (bk, a.upper())
            if mn == 'ldb' and len(bs) == 3 and bs[0] == 'b1' and bs[2] == '0d':
                imm[int(bs[1], 16)].append(site)
            elif bs[-1] == '0d' and mn in ('ldb', 'ad3b', 'orb', 'or3b') or (mn == 'stb' and ops.endswith(',Rd') is False and bs[:2] == ['c4', '0d']):
                reg.append('%s %s %s' % (site, mn, ops))
    print('==', n)
    for c in sorted(imm):
        ch = c & 0x1f; t = 'T' if c & 0x80 else ' '; lv = 'set' if c & 0x20 else 'clr'
        s = imm[c]
        print('  %02X ch%-2d %s %s %3d  %s' % (c, ch, lv, t, len(s), ' '.join(s[:6]) + (' ...' if len(s) > 6 else '')))
    for r in reg: print('  reg', r)
