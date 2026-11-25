"""Walk every image and save the walk results (out/walks/<member>.pkl) plus a summary TSV.

Usage: python3 -I census.py [name-substring ...]
"""
import os
import pickle
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import images, Image  # noqa: E402
from walk65 import Walk  # noqa: E402

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'out')


def main():
    want = sys.argv[1:]
    os.makedirs(os.path.join(OUT, 'walks'), exist_ok=True)
    for g, m, p, sha in images():
        if want and not any(x.lower() in (g + m).lower() for x in want):
            continue
        t = time.time()
        im = Image(g, m, p, sha)
        w = Walk(im).run()
        prog = w.program_bytes()
        rec = dict(group=g, member=m, path=p, order=im.order, sha256=im.sha256, stats=w.stats(),
                   ins={k: (v.len, v.kind, v.rombank, v.target) for k, v in w.ins.items()},
                   inline=dict(w.inline), inline_how=dict(w.inline_how),
                   callees={k: dict(v) for k, v in w.callees.items()},
                   tables=list(w.tables), rejected=list(w.rejected), unres=list(w.unres),
                   vectors=dict(w.vectors), prog=prog, ram_targets=dict(w.ram_targets))
        with open(os.path.join(OUT, 'walks', m + '.pkl'), 'wb') as f:
            pickle.dump(rec, f)
        print('%-6s %-40s %5.1fs %s' % (g, m, time.time() - t, w.stats()), flush=True)


if __name__ == '__main__':
    main()
