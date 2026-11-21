"""Which cylinder-count immediate sites (from cyl_diff.py output) execute in an eec-run trace.
usage: executed_sites.py <cdan4-cyl-sites.txt> <eec-run trace of a V8 image> [<trace of a V6 image>]
Trace made with: eec-run <img> --steps 3000000 --trace 3000000 --no-watchdog --lsi-echo"""
import re, sys
def trace(path):
    t = {}
    for l in open(path):
        m = re.match(r'\s*\d+ ([18]:[0-9a-f]{4}): (.*?)\s{2,}SP=', l)
        if m and m.group(1) not in t: t[m.group(1)] = m.group(2).strip()
    return t
sites = [l.split('\t')[1].split(':', 2)[:2] for l in open(sys.argv[1]) if re.match(r'[18]:[0-9a-f]{4}\t[18]:', l)]
sites = [f'{b}:{a}' for b, a in sites]
tr = [trace(p) for p in sys.argv[2:]]
print(f'# {len(sites)} immediate sites; distinct PCs per trace: {[len(t) for t in tr]}')
for s in sites:
    if s in tr[0]:
        print(s, ' | '.join(t.get(s, '-') for t in tr))
