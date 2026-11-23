"""Join the ROM-side board-demand data into one markdown table, one row per strategy id.

Inputs (all in the repo):
  research/05-hardware-io/boards/eec-iv/data/demand_2pip_1500rpm_4s.tsv  (boardscan demand)
  research/05-hardware-io/boards/eec-iv/data/hso_channels_by_cyl.tsv     (edis-research sweeps)
  research/05-hardware-io/boards/eec-iv/data/rpm_table_clock.tsv         (clock_scan.py)
  research/06-diagnostics/dcl-research/scan.tsv                           (window scan)
  research/09-calibrations/strategy-catalog.tsv, roms/public/catalog.tsv
Usage: python3 -I demand_table.py <repo-root>
"""
import csv, os, re, sys
root = sys.argv[1]
B = os.path.join(root, 'research/05-hardware-io/boards/eec-iv/data')
pub = os.path.join(root, 'research/09-calibrations/roms/public')
# catalog.tsv column 2 is relative to research/09-calibrations/ (each member image sits beside its
# ledger); the scan's output and data files name images by their catalogue path before that move,
# which roms/MOVED.tsv gives.
cal = os.path.join(root, 'research/09-calibrations')
old_path = {}
for _l in open(os.path.join(cal, 'roms/MOVED.tsv')).read().splitlines()[1:]:
    _f = _l.split('\t')
    old_path[_f[1]] = _f[0][len('public/'):]

def tsv(path):
    return [l.rstrip('\n').split('\t') for l in open(path) if l.strip() and not l.startswith('#')]

cat = {}
rows = [l for l in open(os.path.join(root, 'research/09-calibrations/strategy-catalog.tsv')) if not l.startswith('#')]
for d in csv.DictReader(rows, delimiter='\t'):
    cat[d['key'][:11]] = d
val = {old_path[r['path']][7:]: r['validation'] for r in csv.DictReader(open(os.path.join(pub, 'catalog.tsv')), delimiter='\t') if r['family'] == 'eec-iv'}
clock = {}
for f in tsv(os.path.join(B, 'rpm_table_clock.tsv')):
    clock[f[0].strip()[7:]] = f[1].strip()
inj = {}
for f in tsv(os.path.join(B, 'hso_channels_by_cyl.tsv')):
    inj[f[2]] = f[5]
scan = {}
for d in csv.DictReader(open(os.path.join(root, 'research/06-diagnostics/dcl-research/scan.tsv')), delimiter='\t'):
    scan[d['path'][7:]] = d

seen = {}
for f in tsv(os.path.join(B, 'demand_2pip_1500rpm_4s.tsv')):
    key, path = f[0][:11], f[1]
    if key in seen:
        seen[key][1].append(path.split('/')[-1].split('.')[0]); continue
    sw = re.search(r'A:0x([0-9a-f]+)', f[2])
    per = int(sw.group(1), 16) if sw else None
    tick = {True: '?'}
    t = '—'
    if per:
        t = '2.4' if 0x19c <= per <= 0x1aa else '3.0' if 0x14a <= per <= 0x154 else '2.0' if 0x1f0 <= per <= 0x1fa else f'?({per:#x})'
    k = clock.get(path, '')
    kt = '/'.join(sorted({m for m in re.findall(r'(\d+)MHz:hi@[0-9a-f]+,lo@', k)})) or '—'
    s = scan.get(path, {})
    a = s.get('addresses', '')
    comp = 'DUCE' if ('0940' in a or '0f40' in a) else ('092F' if '092f' in a else '—')
    rp = '0930' if '0930' in a else '—'
    ck = re.search(r'cksum-OK (\S+)@', val.get(path, ''))
    data = open(os.path.join(cal, {o: n for n, o in old_path.items()}['eec-iv/' + path]), 'rb').read()
    ncal = data[0x21] if len(data) > 0x21 and data[0x20] == 8 else None
    d = cat.get(key, {})
    seen[key] = ([key, d.get('strategy_name', '?').split(' ')[0], d.get('cylinders', '?')[:2].strip(),
                  t, kt, inj.get(path, '?'), comp, rp, str(ncal) if ncal is not None else '—',
                  ck.group(1) if ck else '—', s.get('ram_pages', '?')], [path.split('/')[-1].split('.')[0]])
print('| id | strategy | cyl | 1 ms tick → µs | K table (MHz) | injector HSO ch (run) | companion | ROM port | cals | checksum | RAM pages | images |')
print('|---|---|---|---|---|---|---|---|---|---|---|---|')
for key, (r, imgs) in seen.items():
    print('| ' + ' | '.join(r + [', '.join(imgs[:4]) + (' …' if len(imgs) > 4 else '')]) + ' |')
