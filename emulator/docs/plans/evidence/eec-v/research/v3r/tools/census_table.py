"""Join the census outputs into one table (out/census.tsv) and a markdown table on stdout.
Columns: group, image, file order, sha256 (first 12), instructions walked (per bank), inline
sites, program bytes, full-key class (letter per group), immediates-masked class, banks shared
byte for byte with another image (from banks.tsv clusters)."""
import csv, glob, os, pickle, sys
from collections import defaultdict
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import short
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'out')
cls = {r['member']: r for r in csv.DictReader(open(os.path.join(OUT, 'classes.tsv')), delimiter='\t')}
banks = {r['member']: r for r in csv.DictReader(open(os.path.join(OUT, 'banks.tsv')), delimiter='\t')}
recs = {}
for p in glob.glob(os.path.join(OUT, 'walks', '*.pkl')):
    r = pickle.load(open(p, 'rb'))
    recs[r['member']] = r
# class letters per group, in member order
letters = {}
for kind in ('full', 'noimm'):
    seen = defaultdict(dict)
    for m in sorted(recs, key=lambda m: (recs[m]['group'], m)):
        g = recs[m]['group']
        k = cls[m][kind]
        if k not in seen[g]:
            seen[g][k] = chr(ord('A') + len(seen[g]))
        letters[(kind, m)] = seen[g][k]
# bank sharing
share = defaultdict(list)
for col in ('bank0', 'bank1', 'bank8', 'bank9_below_FF00'):
    by = defaultdict(list)
    for m, r in banks.items():
        if r.get(col):
            by[r[col]].append(m)
    for h, ms in by.items():
        if len(ms) > 1:
            for m in ms:
                share[m].append('%s x%d' % (col.replace('bank9_below_FF00', 'b9<FF00').replace('bank', 'b'), len(ms)))
rows = []
for m in sorted(recs, key=lambda m: (recs[m]['group'], m)):
    r = recs[m]
    st = r['stats']
    rows.append([r['group'], short(m), ','.join(map(str, r['order'])), r['sha256'][:12],
                 '%d (%s)' % (st['instructions'], ' '.join('%x:%d' % kv for kv in st['per_bank'].items())),
                 str(st['inline_sites']), str(len(r['prog'])), cls[m]['full'], letters[('full', m)],
                 letters[('noimm', m)], ' '.join(share[m]) or 'none'])
hdr = ['group', 'image', 'file_order', 'sha256_12', 'instructions_walked', 'inline_sites', 'program_bytes',
       'program_fingerprint', 'key_class', 'key_class_immediates_masked', 'banks_shared_byte_for_byte']
with open(os.path.join(OUT, 'census.tsv'), 'w') as f:
    f.write('\t'.join(hdr) + '\n')
    for row in rows:
        f.write('\t'.join(row) + '\n')
print('| ' + ' | '.join(hdr) + ' |')
print('|' + '---|' * len(hdr))
for row in rows:
    print('| ' + ' | '.join(row) + ' |')
