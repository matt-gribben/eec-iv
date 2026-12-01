#!/usr/bin/env python3
"""Summarise a sweep_all.py output folder: the union of what no entry defines.

usage: sweep_union.py OUT_DIR [--json FILE]

Prints the undefined lookups (from `undefined` and the census rows with no entry) with the
conditions that read each, the gated census rows with no entry, and the calibration read-heat runs
(0xC000 and up) no entry covers, with their read counts per condition. With --json, writes the
same as JSON for the next tool.
"""
import glob
import json
import os
import sys

d = sys.argv[1]
und, gated, heat, census_rows = {}, {}, {}, {}
for f in sorted(glob.glob(os.path.join(d, '*.json'))):
    c = os.path.basename(f)[:-5]
    for r in json.load(open(f)):
        if r.get('cmd') == 'undefined' and r.get('ok'):
            for l in r['lookups']:
                und.setdefault((l['kind'], l['addr']), {})[c] = l
        if r.get('cmd') == 'census' and r.get('ok'):
            for row in r['rows']:
                census_rows.setdefault(row.get('addr') or 'site:' + ','.join(row.get('call_sites') or []), []).append((c, row))
                if row.get('entry'):
                    continue
                kind = 'table' if row['kind'] == 'table' else 'function'
                if row.get('read'):
                    und.setdefault((kind, row['addr']), {})[c] = row
                else:
                    key = row.get('addr') or 'site:' + ','.join(row.get('call_sites') or [])
                    gated.setdefault(key, {})[c] = row
        if r.get('cmd') == 'read_heat' and r.get('ok'):
            for run in r['runs']:
                heat.setdefault((run['lo'], run['hi']), {})[c] = run['reads']

# a gated row read under another condition is not gated
for k in list(gated):
    if any(k == a for (_, a) in und):
        del gated[k]

print('undefined lookups:', len(und))
for k in sorted(und, key=lambda k: int(k[1], 16)):
    print('  %-8s %s  %s' % (k[0], k[1], ' '.join(sorted(und[k]))))
print('gated rows with no entry:', len(gated))
for k, v in gated.items():
    row = next(iter(v.values()))
    print('  %s kind=%s dims=%s sites=%s reason=%s' % (k, row.get('kind'), row.get('dims'), row.get('call_sites'), row.get('reason')))
cal = {k: v for k, v in heat.items() if int(k[0], 16) >= 0xC000}
print('calibration heat runs no entry covers: %d runs, %d bytes' % (len(cal), sum(int(k[1], 16) - int(k[0], 16) + 1 for k in cal)))
if '--json' in sys.argv:
    out = sys.argv[sys.argv.index('--json') + 1]
    json.dump({'undefined': [{'kind': k[0], 'addr': k[1], 'conditions': sorted(v)} for k, v in und.items()],
               'gated': [{'key': k, 'conditions': sorted(v), 'row': next(iter(v.values()))} for k, v in gated.items()],
               'heat': [{'lo': k[0], 'hi': k[1], 'reads': v} for k, v in sorted(heat.items())]},
              open(out, 'w'), indent=1)
