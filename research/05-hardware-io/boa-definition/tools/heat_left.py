#!/usr/bin/env python3
"""The read heat no entry covers, the ROM checksum's pass left out.

usage: heat_left.py UNION.json [OUT.tsv]

UNION.json from sweep_union.py --json. The census's runs are left out (each census condition
is one of the routines' drives, and its self-test condition mixes the ROM checksum's pass over
0x2000-0xDFFE into the same runs); a KOEO routine's run of at most 3 reads a byte is the checksum's
pass, not a calibration read, and is left out too; every other run is listed, merged where runs
touch.
"""
import json
import sys

u = json.load(open(sys.argv[1]))
KO = ('koeo', 'wire-fault-koeo', 'census-engine', 'census-bench')
out = []
for h in u['heat']:
    lo, hi = int(h['lo'], 16), int(h['hi'], 16)
    n = hi - lo + 1
    r = dict(h['reads'])
    other = {k: v for k, v in r.items() if k not in KO}
    ko = {k: v for k, v in r.items() if k in ('koeo', 'wire-fault-koeo') and v > 3 * n}
    if (not other and not ko) or lo < 0x2000:
        continue
    out.append((lo, hi, max(r.values()), sorted(set(other) | set(ko))))
out.sort()
m = []
for lo, hi, mx, c in out:
    if m and lo <= m[-1][1] + 1:
        m[-1] = (m[-1][0], max(hi, m[-1][1]), max(mx, m[-1][2]), sorted(set(m[-1][3]) | set(c)))
    else:
        m.append((lo, hi, mx, c))
print(len(m), 'runs', sum(b - a + 1 for a, b, _, _ in m), 'bytes')
lines = ['0x%04X\t0x%04X\t%d\t%d\t%s' % (a, b, b - a + 1, mx, ','.join(c)) for a, b, mx, c in m]
print('\n'.join(lines))
if len(sys.argv) > 2:
    open(sys.argv[2], 'w').write('# lo\thi\tlen\tmax reads\tconditions (heat_left.py)\n' + '\n'.join(lines) + '\n')
