#!/usr/bin/env python3
"""Rephrase screen texts the UI's copy tests flag (used_when lines naming the strategy's own RAM
or scalar names, a glossary line too long). Plain words for the same condition.

usage: copy_fixes.py REPO_ROOT
"""
import sys

P = sys.argv[1].rstrip('/') + '/'
R = {
    '"Cranking, below full throttle: times the cranking pulse width."':
        '"While the starter turns the engine, below full throttle: times the start fuel pulse."',
    '"EGR enabled, with the sea-level table. Weighted by the altitude curve of barometric pressure, which is zero at every pressure here, so the table adds nothing."':
        '"EGR enabled, beside the sea-level values. Weighted by the altitude curve of barometric pressure, which is zero at every pressure here, so these cells add nothing."',
    '"Engine speed high for the road speed, as in a slipping converter or a low gear; subtracted from the spark at closed throttle, part throttle and WOT."':
        '"Engine speed high for the road speed, as in a slipping converter or a low gear; subtracted from the spark at closed, part and full throttle."',
}
for d in ('GTAS4', '7af4e252'):
    p = P + 'research/09-calibrations/%s/ledger.toml' % d
    s = open(p).read()
    n = 0
    for a, b in R.items():
        n += s.count(a)
        s = s.replace(a, b)
    open(p, 'w').write(s)
    print(d, n)
g = P + 'emulator/ui/src/glossary.rs'
s = open(g).read()
s = s.replace('Which side of a load threshold the engine is on: the first row below it, the last row at or above it.',
              'Which side of a load threshold the engine is on: the first row below it, the last at or above.')
open(g, 'w').write(s)
