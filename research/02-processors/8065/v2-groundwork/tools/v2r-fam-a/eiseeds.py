"""For every EI (fb) in a walk, list the seed tags that reach it (vector seeds marked)."""
import sys, json
walk, graph = sys.argv[1], sys.argv[2]
g = json.load(open(graph)); own, callers, tag = g['owner'], g['callers'], g['seedtag']
def seeds(k):
    out = set(); seen = set(); st = list(own.get(k, []))
    while st:
        e = st.pop()
        if e in seen: continue
        seen.add(e)
        if e in tag: out.add(tag[e])
        for c in callers.get(e, []): st.extend(own.get(c, []))
    return out
for l in open(walk):
    k, by, t, s = l.rstrip('\n').split('\t')
    if by == 'fb':
        ss = seeds(k)
        vec = sorted(set(x.split(':')[-1] for x in ss if 'vector' in x))
        print(k, 'vectors=' + ','.join(vec), 'other=%d' % len([x for x in ss if 'vector' not in x]))
