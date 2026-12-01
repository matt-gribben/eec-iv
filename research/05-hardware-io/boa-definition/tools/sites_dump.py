#!/usr/bin/env python3
"""Every lookup's call sites and every calibration read's sites, for port_new.py.

usage: sites_dump.py IMAGE SWEEP_DIR OUT.json

SWEEP_DIR is a sweep_all.py output folder for IMAGE (its census rows: each lookup's return
addresses and call sites, read or gated). Adds `cal_reads` from a fresh eec-bench load.
"""
import glob
import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sweep_all  # noqa: E402

image, sweep, out = sys.argv[1:4]
look = {}
for f in glob.glob(os.path.join(sweep, '*.json')):
    for r in json.load(open(f)):
        rows = []
        if r.get('cmd') == 'census' and r.get('ok'):
            rows = r['rows']
        elif r.get('cmd') == 'undefined' and r.get('ok'):
            rows = r['lookups']
        for row in rows:
            if not row.get('addr'):
                continue
            k = (row['addr'], 'table' if row['kind'] == 'table' else 'function')
            s = look.setdefault(k, set())
            s.update(row.get('returns') or [])
            s.update(row.get('call_sites') or [])
p = subprocess.run([sweep_all.BENCH, image], input='{"cmd":"cal_reads"}\n', capture_output=True, text=True)
cal = [json.loads(l) for l in p.stdout.splitlines() if l.startswith('{')][-1]['reads']
json.dump({'lookups': [{'addr': a, 'kind': k, 'sites': sorted(s)} for (a, k), s in sorted(look.items())],
           'cal_reads': [{'addr': r['addr'], 'sites': r['sites']} for r in cal]}, open(out, 'w'), indent=0)
print(len(look), 'lookups,', len(cal), 'calibration reads')
