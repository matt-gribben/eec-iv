"""Count, per image, the walked instructions identity.rs's candidate rule calls unusual (at most 1
per ODD_PER = 50 instructions in an accepted candidate): a word register named at an odd address
(word-direct operand or destination), a SKIP, a RETEI/RETI outside a vector entry. Also the
densest 50-instruction window (address order within a bank).
Usage: python3 -I unusual.py  (writes out/unusual.tsv)"""
import glob, os, pickle, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import Image, short
from dec65 import decode
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'out')
rows = []
for p in sorted(glob.glob(os.path.join(OUT, 'walks', '*.pkl'))):
    r = pickle.load(open(p, 'rb'))
    img = Image(r['group'], r['member'], r['path'])
    vt = set((b, t) for (b, pp), t in r['vectors'].items())
    odd = skip = reti = 0
    flags = []
    ex = {}
    for (b, a) in sorted(r['ins']):
        buf = img.banks[b]
        ins = decode(lambda x: buf[x & 0xFFFF], a)
        u = None
        if (ins.size or 0) >= 2:
            regs = []
            if isinstance(ins.a, tuple) and ins.a[0] == 'dir':
                regs.append(ins.a[1])
            for f in (ins.b, ins.d):
                if isinstance(f, int):
                    regs.append(f)
            if any(x & 1 for x in regs):
                odd += 1; u = 'odd'
        if ins.kind == 'skip':
            skip += 1; u = 'skip'
        if ins.kind == 'retei':
            reti += 1; u = 'retei'
        flags.append((b, a, u))
        if u and u not in ex:
            ex[u] = '%x:%04x' % (b, a)
    best = 0
    for i in range(len(flags)):
        w = flags[i:i + 50]
        if w and w[-1][0] == w[0][0]:
            best = max(best, sum(1 for x in w if x[2]))
    rows.append((r['group'], short(r['member']), odd, skip, reti, best, ' '.join('%s@%s' % kv for kv in sorted(ex.items()))))
with open(os.path.join(OUT, 'unusual.tsv'), 'w') as f:
    f.write('group\timage\tword_odd_register\tskip\tretei\tmax_in_50\tfirst_example\n')
    for row in rows:
        f.write('\t'.join(map(str, row)) + '\n')
seen = set()
for row in rows:
    if (row[0], row[2], row[3]) in seen:
        continue
    seen.add((row[0], row[2], row[3]))
    print(*row)
