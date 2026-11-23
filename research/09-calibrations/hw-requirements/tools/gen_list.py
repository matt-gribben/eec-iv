"""Write the image list for `hwscan run`: one row per EEC-IV image in the strategy ledgers.

usage (from the repo root): python3 research/09-calibrations/hw-requirements/tools/gen_list.py > list.tsv
Columns: key, image path under research/09-calibrations (<ledger dir>/roms/<file>), PIPs per rev, tick factor, matrix, ledger dir, member id,\nreference (1/0), source of the PIP rate, stimulus added to every run.
PIPs per rev = cylinders / 2. Cylinders: the run-time PIPsC index in
research/05-hardware-io/edis-research/cyl.tsv when it has one, otherwise the first number in the
catalogue's cylinders cell, otherwise 8 (marked 'guess' in the last column).
Tick factor 1.2 for the three 2.0 us builds named in the catalogue (HUG2, W4D2, DZA1).
"""
import glob, os, re, sys

CAL = 'research/09-calibrations'
# The tables below and cyl.tsv name images by their catalogue path before the move beside the
# ledgers (under roms/public/); roms/MOVED.tsv maps today's path to it.
OLD = {}
for line in open(f'{CAL}/roms/MOVED.tsv').read().splitlines()[1:]:
    f = line.split('\t')
    OLD[f[1]] = f[0][len('public/'):]
cyl_run = {}
for line in open('research/05-hardware-io/edis-research/cyl.tsv'):
    f = line.rstrip('\n').split('\t')
    m = re.findall(r'idx=(\d+)', line)
    if m:
        cyl_run[f[1]] = int(m[-1])
cat = {}
rows = [l.rstrip('\n').split('\t') for l in open(f'{CAL}/strategy-catalog.tsv') if not l.startswith('#')]
h = rows[0]
for r in rows[1:]:
    d = dict(zip(h, r))
    cat[d['key']] = d
# Rows whose PIP rate or stimulus was settled by a run (README.md, "Traced by hand").
PIPS = {
    # LA: its engine-speed word reads 6.4 counts per rpm at 4 PIPs/rev and 3.2 at 2, the same
    # 3.2 that the LA3 family (2.3 four) reads at 2 PIPs/rev (rpmscan).
    'eec-iv/eecanalyzer/LA/LA.BIN': (2, 'rpmscan'),
    # The PE MAF variants share PE's code family; PE's catalogue count is 4 (INFERENCE).
    'eec-iv/eecanalyzer/PE/PE MAF.BIN': (2, 'as PE'),
    'eec-iv/eecanalyzer/PE/PE_MAF.BIN': (2, 'as PE'),
}
# 91DA and 93DA ignore PIP until a code arrives on HSI7 (README.md); every run gets the code.
EXTRA = {
    'eec-iv/dantob/93DA/3DAC.56k.bin': 'train7=09b:11:820',
    'eec-iv/dantob/91DA/1DCD.56k.bin': 'train7=09b:11:820',
    'eec-iv/dantob/91DA/1DKD.56k.bin': 'train7=09b:11:820',
    'eec-iv/dantob/93DA/3DBC.56k.bin': 'train7=09b:11:820',
}
TICK20 = {'eecanalyzer/CBAZ0/HUG2.BIN', 'eecanalyzer/CZAW0/W4D2.bin', 'eecanalyzer/CZAJL/DZA1.bin'}
out = []
for path in sorted(glob.glob(f'{CAL}/*/ledger.toml')):
    txt = open(path).read()
    key = re.search(r'^key\s*=\s*"([^"]+)"', txt, re.M).group(1)
    ref = re.search(r'^reference\s*=\s*"([^"]+)"', txt, re.M).group(1)
    for m in re.finditer(r'^\[members\.([^\]]+)\]\n(.*?)(?=^\[|\Z)', txt, re.M | re.S):
        mid, body = m.group(1), m.group(2)
        new = os.path.basename(os.path.dirname(path)) + '/' + re.search(r'^image\s*=\s*"([^"]+)"', body, re.M).group(1)
        img = OLD[new]
        rel = img[len('eec-iv/'):] if img.startswith('eec-iv/') else img
        src = 'run'
        if rel in cyl_run:
            cyl = cyl_run[rel]
        else:
            c = cat.get(key, {}).get('cylinders', '')
            n = re.match(r'\s*(\d+)', c)
            if n:
                cyl, src = int(n.group(1)), 'catalogue'
            else:
                cyl, src = 8, 'guess'
        tick = 1.2 if rel in TICK20 else 1.0
        pips = cyl / 2
        if img in PIPS:
            pips, src = PIPS[img]
        if '8065' in open(path).read() and 'P3M' in img:
            continue  # 8065 code: hwscan65
        out.append((key, new, pips, tick, 'full', os.path.basename(os.path.dirname(path)), mid, 1 if mid == ref else 0, src, EXTRA.get(img, '')))
for o in out:
    print('\t'.join(str(x) for x in o))
