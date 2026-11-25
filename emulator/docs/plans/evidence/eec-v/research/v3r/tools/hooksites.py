"""Call sites of each image's 2-D table hook with the base and column-count setup found in the
8 instructions before the call (straight-line, by address order of the walk).
Usage: python3 -I hooksites.py MEMBER ENTRY BASE_REG NCOLS_REG   (hex)"""
import os, pickle, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import DIS
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'out')
m, entry, base, ncols = sys.argv[1], sys.argv[2], int(sys.argv[3], 16), int(sys.argv[4], 16)
eb, ea = [int(x, 16) for x in entry.split(':')]
r = pickle.load(open(os.path.join(OUT, 'walks', m + '.pkl'), 'rb'))
starts = sorted(r['ins'])
idx = {k: i for i, k in enumerate(starts)}
for k in starts:
    ln, kind, rb, tgt = r['ins'][k]
    if kind in ('call', 'scall') and tgt == ea and (rb if rb is not None else k[0]) == eb:
        i = idx[k]
        prev = starts[max(0, i - 8):i]
        lines = subprocess.run([DIS, r['path'], '%x:%x' % prev[0], str(len(prev) + 1)], capture_output=True, text=True).stdout.splitlines()[1:]
        keep = [l.split(None, 1)[0] + ' ' + ' '.join(l.split()[2:]) for l in lines if ('R%02x' % base) in l or ('R%02x' % ncols) in l]
        print('%x:%04x' % k, ' | '.join(keep[-3:]))
