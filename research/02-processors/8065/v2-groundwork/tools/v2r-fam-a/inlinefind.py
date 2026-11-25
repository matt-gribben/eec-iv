"""Find inline-argument routine entries: callers of the copier (count byte after the call) and of the
2-byte reader. Prints entry, count and the call line. Leads from the linear listing; checked by eye."""
import sys, re, glob; sys.path.insert(0, sys.argv[1])
from common import LINE
name, lindir, copiers, reader = sys.argv[2], sys.argv[3], sys.argv[4].split(','), sys.argv[5]
L = []
for b in '0189':
    for l in open('%s/%s.%s.txt' % (lindir, name, b)):
        m = LINE.match(l.rstrip('\n'))
        if not m: continue
        L.append((int(m.group(1), 16), int(m.group(2), 16), [int(x, 16) for x in m.group(3).split(',')], m.group(4).strip()))
idx = {(b, a): i for i, (b, a, _, _) in enumerate(L)}
def tgt(i):
    b, a, byts, t = L[i]
    m = re.match(r'(?:rombank (\d); )?s?call\s+([0-9a-f]+)$', t)
    if not m: return None
    return ((int(m.group(1)) if m.group(1) else b), int(m.group(2), 16))
cop = [tuple(int(x, 16) for x in c.split(':')) for c in copiers]
rd = tuple(int(x, 16) for x in reader.split(':'))
for i in range(len(L)):
    t = tgt(i)
    if t is None: continue
    if t in cop or t == rd:
        b, a, byts, txt = L[i]
        # back to the routine's pushp (stop at ret/retei/sjmp)
        j = i - 1; ent = None; pre = []
        while j >= 0 and i - j < 6:
            if L[j][2][0] == 0xf2: ent = j; break
            j -= 1
        n = L[i][1] + len(L[i][2])
        if t in cop:
            # count byte right after the call
            import struct
            cnt = None
            for k in range(i + 1, min(i + 3, len(L))):
                if L[k][1] == n: cnt = L[k][2][0]; break
                if L[k][1] > n: break
            extra = ''
            if ent is not None and ent > 0 and L[ent - 1][3].startswith('skip'):
                extra = ' (skip before: also the entry before)'
            print('%x:%04x  copier-call  entry=%s  count=%s%s   | %s' % (b, a, ('%x:%04x' % L[ent][:2]) if ent is not None else '?', cnt, extra, txt))
        else:
            print('%x:%04x  reader-call  entry=%s  count=2   | %s' % (b, a, ('%x:%04x' % L[ent][:2]) if ent is not None else '?', txt))
