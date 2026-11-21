"""Per-strategy HSO demand from the edis-research sweeps (repo data).

Usage: python3 -I hso_demand.py <repo-root>
Prints one line per (strategy key, image): cylinders, sweep used, and each active
HSO channel with events per PIP and high time, plus a coarse class.
"""
import csv, re, sys, os, collections

root = sys.argv[1]
er = os.path.join(root, 'research/05-hardware-io/edis-research')
cat = os.path.join(root, 'research/09-calibrations/strategy-catalog.tsv')

cyl = {}
names = {}
rows = [l for l in open(cat) if not l.startswith('#')]
for d in csv.DictReader(rows, delimiter='\t'):
    m = re.match(r'\s*(\d)', d['cylinders'])
    cyl[d['key']] = int(m.group(1)) if m else None
    names[d['key']] = d['strategy_name'].split(' ')[0]

sweeps = {}
for p in (2, 3, 4):
    for line in open(os.path.join(er, f'sweep_{p}_1500.tsv')):
        f = line.rstrip('\n').split('\t')
        sweeps[(f[0], f[1], p)] = f[2] if len(f) > 2 else ''

seen = set()
for (key, path, p), rest in sorted(sweeps.items()):
    c = cyl.get(key)
    want = {4: 2, 6: 3, 8: 4}.get(c, 4)
    if p != want:
        continue
    per = 60e6 / (1500 * p)
    chans = []
    inj = []
    for m in re.finditer(r'c(\d):([\d.]+)/pip h(\S+) l(\S+)', rest):
        ch, ev, h, l = m.groups()
        ev = float(ev)
        hh = int(h) if h != '-' else None
        cls = '?'
        if hh is None:
            cls = 'irq/none'
        elif 1.8 <= ev <= 2.2 or 0.9 <= ev <= 1.1 and hh < 4000:
            cls = 'spark'
        elif ev <= 1.2 and hh >= 1000:
            cls = 'inj'
            inj.append(int(ch))
        elif ev > 2.2:
            cls = 'fast'
        chans.append(f'c{ch}:{ev:.2f}/pip h{h}={cls}')
    print('\t'.join([key[:11], names.get(key, '?'), path, f'cyl={c}', f'pips={p}',
                     f'inj={len(inj)}:{",".join(map(str, inj))}', ' '.join(chans)]))
