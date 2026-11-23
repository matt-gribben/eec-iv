"""Find Ford's RPM-constant table in each EEC-IV image and infer the master-timer tick.

The table holds K for 4, 6 and 8 cylinders as 32-bit values, stored as three hi words then
three lo words (edis-research report). K(8 cyl) = 25,000,000 at a 2.4 us tick (15 MHz), so
K scales with 1/tick: 30,000,000 at 2.0 us (18 MHz) and 20,000,000 at 3.0 us (12 MHz).
We search for the hi-word triple of each candidate tick and confirm with the lo-word triple.

Usage: python3 -I clock_scan.py <repo-root>
"""
import os, sys, struct, csv, re

root = sys.argv[1]
pub = os.path.join(root, 'research/09-calibrations/roms/public')
# catalog.tsv column 2 is relative to research/09-calibrations/ (each member image sits beside its
# ledger); the scan's output and data files name images by their catalogue path before that move,
# which roms/MOVED.tsv gives.
cal = os.path.join(root, 'research/09-calibrations')
old_path = {}
for _l in open(os.path.join(cal, 'roms/MOVED.tsv')).read().splitlines()[1:]:
    _f = _l.split('\t')
    old_path[_f[1]] = _f[0][len('public/'):]
gold = {}
for line in open(os.path.join(root, 'emulator/tests/data/identity-golden.tsv')):
    f = line.rstrip('\n').split('\t')
    if len(f) >= 2 and f[0].startswith('v3-'):
        gold[f[1]] = f[0]
    elif len(f) >= 2 and f[1].startswith('v3-'):
        gold[f[0]] = f[1]

def triple(ks):
    his = b''.join(struct.pack('<H', (k >> 16) & 0xffff) for k in ks)
    los = b''.join(struct.pack('<H', k & 0xffff) for k in ks)
    return his, los

cands = {}
for tick_us, mhz in ((2.4, 15), (2.0, 18), (3.0, 12)):
    # K for 4, 6, 8 cylinders: PIPs/rev = n/2, K = 60e6 / tick_us * (8/n) * ... use A9L anchor
    base8 = round(25_000_000 * 2.4 / tick_us)
    ks = [round(base8 * 2), int(base8 * 4 / 3), base8]   # Ford truncates the 6-cylinder value
    cands[mhz] = (tick_us, ks, triple(ks))

rows = [r for r in csv.DictReader(open(os.path.join(pub, 'catalog.tsv')), delimiter='\t')]
for r in rows:
    if r['family'] != 'eec-iv':
        continue
    data = open(os.path.join(cal, r['path']), 'rb').read()
    hits = []
    for mhz, (tick, ks, (his, los)) in cands.items():
        for m in re.finditer(re.escape(his), data):
            lo_at = data.find(los)
            hits.append(f'{mhz}MHz:hi@{m.start():x}' + (f',lo@{lo_at:x}' if lo_at >= 0 else ',lo-missing'))
    print(old_path.get(r['path'], r['path']), '\t', ' '.join(hits) or 'none')
