#!/usr/bin/env python3
"""Run every condition of agent-tools.md section 6.1 on one image and collect what no entry defines.

usage: sweep_all.py IMAGE OUT_DIR [CONDITION...]

Each condition runs in a fresh eec-bench process (a fresh load), with read heat on:
  census-bench, census-engine   `census` with heat (the rows no entry defines, and the gated rows)
  the built-in routines         koeo, key-start, cold-start, hot-restart, dyno-sweep, koer,
                                flood-clear, wire-fault-koeo
  automatic drives              city-drive, highway, wot-pull, zero-to-sixty, stall: the built-in
                                routines' text with the gear steps given to the lever (`gear 1..top`
                                becomes `lever OD` once, `gear N` becomes `lever N`), since the
                                built-in text refuses `gear` on a car with an automatic
After each: `undefined` and `read_heat` with `undefined: true`. Writes OUT_DIR/<condition>.json
(the responses) and prints one summary line per condition. Nothing here edits the image or the
ledger: the session loads the ledger beside the image as it is.
"""
import json
import os
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '../../../..'))
BENCH = os.path.join(ROOT, 'emulator/target/release/eec-bench')
ROUTINES = os.path.join(ROOT, 'emulator/routines')

BUILTIN = ['koeo', 'key-start', 'cold-start', 'hot-restart', 'dyno-sweep', 'koer', 'flood-clear',
           'wire-fault-koeo']
DRIVES = ['city-drive', 'highway', 'wot-pull', 'zero-to-sixty', 'stall']
CENSUS = ['census-bench', 'census-engine']
# The census's engine conditions as routines, for the lookups only they read (details_dump.py).
CUSTOM = {
    'purge': 'ambient 20\nwarmup 1\nengine-temp 88\nhold 2500\nstart\nwait 3\nthrottle 25\nwait 240\n',
    'idle-gear': 'ambient 20\nwarmup 1\nengine-temp 88\nlever P\nstart\nwait 8\nbrake 100\nlever OD\nwait 20\n',
}


def auto_text(name):
    """The built-in routine's text for a car with an automatic: the lever in place of the gears."""
    out, in_drive = [], False
    for line in open(os.path.join(ROUTINES, name + '.routine')):
        m = re.match(r'^(\s*)gear (\S+)', line)
        if m:
            ind, g = m.group(1), m.group(2)
            if g == 'N':
                out.append(ind + 'lever N\n')
                in_drive = False
            elif not in_drive:
                out.append(ind + 'lever OD\n')
                in_drive = True
            continue
        if line.strip().startswith('launch'):
            # a launch against the converter: the brake held, the throttle at the launch level
            continue
        out.append(line)
    return ''.join(out)


def script_for(cond):
    req = []
    if cond.startswith('census'):
        plant = cond.split('-')[1]
        req.append({'cmd': 'census', 'plant': plant, 'heat': True})
    else:
        req.append({'cmd': 'plant', 'plant': 'engine'})
        req.append({'cmd': 'track_reads', 'on': True})
        if cond in DRIVES:
            req.append({'cmd': 'routine', 'text': auto_text(cond), 'max_seconds': 900})
        elif cond in CUSTOM:
            req.append({'cmd': 'routine', 'text': CUSTOM[cond], 'max_seconds': 900})
        else:
            req.append({'cmd': 'routine', 'builtin': cond, 'max_seconds': 900})
    req.append({'cmd': 'undefined'})
    req.append({'cmd': 'read_heat', 'undefined': True, 'lo': '0x2000', 'hi': '0xFFFF', 'limit': 20000})
    return req


def run(image, out_dir, cond):
    reqs = script_for(cond)
    path = os.path.join(out_dir, cond + '.in.jsonl')
    with open(path, 'w') as f:
        for r in reqs:
            f.write(json.dumps(r) + '\n')
    p = subprocess.run([BENCH, image, '--script', path], capture_output=True, text=True)
    resp = [json.loads(l) for l in p.stdout.splitlines() if l.startswith('{')]
    with open(os.path.join(out_dir, cond + '.json'), 'w') as f:
        json.dump(resp, f)
    by = {}
    for r in resp:
        by.setdefault(r.get('cmd'), r)
    s = cond
    rt = by.get('routine')
    if rt:
        s += ' routine=%s passed=%s failed=%s' % (rt.get('status'), rt.get('passed'), rt.get('failed'))
    c = by.get('census')
    if c and c.get('ok'):
        und = [r for r in c['rows'] if not r.get('entry')]
        s += ' census read=%s gated=%s undefined_rows=%d' % (c.get('read'), c.get('gated'), len(und))
    elif c:
        s += ' census ERROR %s' % c.get('error')
    u = by.get('undefined')
    if u:
        s += ' undefined=%s' % u.get('count')
    h = by.get('read_heat')
    if h:
        s += ' heat_undefined_bytes=%s runs=%s' % (h.get('undefined_bytes'), h.get('undefined_runs'))
    err = [r for r in resp if not r.get('ok')]
    if err:
        s += ' ERRORS %s' % [(e.get('cmd'), e.get('error')) for e in err]
    return s


def main():
    image, out_dir = sys.argv[1], sys.argv[2]
    conds = sys.argv[3:] or CENSUS + BUILTIN + DRIVES
    os.makedirs(out_dir, exist_ok=True)
    with ThreadPoolExecutor(max_workers=8) as ex:
        for line in ex.map(lambda c: run(image, out_dir, c), conds):
            print(line, flush=True)


if __name__ == '__main__':
    main()
