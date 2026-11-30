#!/usr/bin/env python3
"""Pair two images' census rows through an instruction alignment.

usage: census_pair.py A_census.json B_census.json AB.addr

For every lookup row of A (read or gated), map its return addresses and call sites through the
alignment (`align2.py`'s .addr file: A address -> B address) and print the B rows reached from the
same places: A's address and ledger entry, then B's address, kind and dims. A row whose sites do
not align prints `-`. Same place, same lookup routine kind: FACT of the listings; same role:
INFERENCE until the code or a run confirms it.
"""
import json
import sys

a = json.load(open(sys.argv[1]))
b = json.load(open(sys.argv[2]))
amap = {}
for l in open(sys.argv[3]):
    x, y = l.split()
    amap[int(x, 16)] = int(y, 16)


def sites(r):
    s = set()
    for k in ('returns', 'call_sites'):
        for v in r.get(k) or []:
            s.add(int(v, 16))
    return s


bidx = {}
for r in b['rows']:
    for s in sites(r):
        bidx.setdefault(s, []).append(r)
for r in a['rows']:
    hits = {}
    for s in sites(r):
        m = amap.get(s)
        if m is None:
            continue
        for rb in bidx.get(m, []):
            hits[rb['addr']] = rb
    tag = ' '.join('%s %s %s %s' % (h['addr'], h['kind'], h['dims'], 'read' if h['read'] else 'gated') for h in hits.values()) or '-'
    print('%-7s %-28s %-6s -> %s' % (r['addr'], r['entry'] or '', 'read' if r['read'] else 'gated', tag))
