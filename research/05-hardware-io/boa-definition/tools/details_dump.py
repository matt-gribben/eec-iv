#!/usr/bin/env python3
"""After one condition of sweep_all.py, dump `undefined` with details and `axis` of every table.

usage: details_dump.py IMAGE OUT.json CONDITION [CONDITION...]

Each condition runs in a fresh eec-bench process as in sweep_all.py (a routine on the engine
plant); then `undefined` with `details: true`, then `axis` on each undefined table. The output is
one JSON object: {addr: {"kind", "details", "axis", "condition"}} for the first condition that read
each lookup. Only reads; nothing is edited.
"""
import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sweep_all  # noqa: E402


def run(image, cond):
    base = [r for r in sweep_all.script_for(cond) if r['cmd'] not in ('undefined', 'read_heat', 'track_reads')]
    p = subprocess.run([sweep_all.BENCH, image], input='\n'.join(json.dumps(r) for r in base + [{'cmd': 'undefined'}]) + '\n',
                       capture_output=True, text=True)
    resp = [json.loads(l) for l in p.stdout.splitlines() if l.startswith('{')]
    und = [r for r in resp if r.get('cmd') == 'undefined'][-1]
    reqs = base + [{'cmd': 'undefined', 'details': True}]
    for l in und['lookups']:
        if l['kind'] == 'table':
            reqs.append({'cmd': 'axis', 'addr': l['addr']})
    p = subprocess.run([sweep_all.BENCH, image], input='\n'.join(json.dumps(r) for r in reqs) + '\n',
                       capture_output=True, text=True)
    return [json.loads(l) for l in p.stdout.splitlines() if l.startswith('{')]


def main():
    image, out = sys.argv[1], sys.argv[2]
    res = json.load(open(out)) if os.path.exists(out) else {}
    for cond in sys.argv[3:]:
        resp = run(image, cond)
        und = [r for r in resp if r.get('cmd') == 'undefined'][-1]
        axes = {r['addr']: r for r in resp if r.get('cmd') == 'axis' and r.get('ok')}
        n = 0
        for l in und['lookups']:
            if l['addr'] in res:
                continue
            res[l['addr']] = {'kind': l['kind'], 'lookup': {k: v for k, v in l.items() if k != 'details'},
                              'details': l.get('details'), 'axis': axes.get(l['addr']), 'condition': cond}
            n += 1
        print(cond, 'new', n, 'total', len(res), flush=True)
        json.dump(res, open(out, 'w'), indent=1)


if __name__ == '__main__':
    main()
