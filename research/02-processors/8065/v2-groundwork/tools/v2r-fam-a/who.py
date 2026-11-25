"""Reachability: for a bank:addr, list the routine entries that contain it and, transitively, the
callers up to seeds (reset, vectors, task words). Usage: who.py <graph.json> <bank:addr> [depth]"""
import sys, json
g = json.load(open(sys.argv[1]))
own, callers, tag = g['owner'], g['callers'], g['seedtag']
k = sys.argv[2]; depth = int(sys.argv[3]) if len(sys.argv) > 3 else 8
seen = set()
def up(e, d, path):
    if e in seen or d > depth: return
    seen.add(e)
    t = tag.get(e)
    if t: print('  ' * d + '%s  <- seed: %s' % (e, t))
    for c in callers.get(e, []):
        for e2 in own.get(c, []):
            print('  ' * d + '%s called at %s (in %s)' % (e, c, e2))
            up(e2, d + 1, path)
for e in own.get(k, []):
    print('%s is in routine %s' % (k, e))
    up(e, 1, [])
