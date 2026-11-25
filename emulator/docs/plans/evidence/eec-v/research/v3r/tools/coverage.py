"""Walked program bytes against non-FF bytes per bank, every image (out/coverage.tsv).
Usage: python3 -I coverage.py"""
import glob, os, pickle, sys
from collections import Counter
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import Image, short
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'out')
rows = []
for p in sorted(glob.glob(os.path.join(OUT, 'walks', '*.pkl'))):
    r = pickle.load(open(p, 'rb'))
    img = Image(r['group'], r['member'], r['path'])
    per = Counter(b for (b, a) in r['prog'])
    cells = []
    for b in sorted(img.banks):
        nonff = sum(1 for x in img.banks[b][0x2000:0x10000] if x != 0xFF)
        cells.append('%x:%d/%d' % (b, per[b], nonff))
    rows.append((r['group'], short(r['member']), ' '.join(cells), sum(per.values()),
                 sum(sum(1 for x in img.banks[b][0x2000:0x10000] if x != 0xFF) for b in img.banks)))
with open(os.path.join(OUT, 'coverage.tsv'), 'w') as f:
    f.write('group\timage\tper_bank_walked/nonFF\twalked_total\tnonFF_total\n')
    for row in rows:
        f.write('\t'.join(str(x) for x in row) + '\n')
seen = set()
for row in rows:
    if (row[0], row[2].split()[0][:3]) in seen and row[0] in ('CDAN4', 'NGIC9', 'CVAF1', 'NGICA'):
        continue
    seen.add((row[0], row[2].split()[0][:3]))
    print('%-6s %-18s %s  %d/%d' % (row[0], row[1][:18], row[2], row[3], row[4]))
