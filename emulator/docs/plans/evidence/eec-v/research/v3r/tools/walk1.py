"""Walk one or more images and print the stats. Usage: python3 -I walk1.py <name-substring> ..."""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import images, Image  # noqa: E402
from walk65 import Walk  # noqa: E402


def main():
    want = sys.argv[1:]
    for g, m, p, sha in images():
        if want and not any(w.lower() in (g + m + p).lower() for w in want):
            continue
        t = time.time()
        im = Image(g, m, p, sha)
        w = Walk(im).run()
        st = w.stats()
        print('%-6s %-30s %.1fs %s' % (g, im.name[:30], time.time() - t, st))
        cal = sorted(((cb, c), dict(v)) for (cb, c), v in w.callees.items() if any(k for k in v if k not in (0,)))
        for (cb, c), v in cal:
            print('    callee %x:%04x %s' % (cb, c, v))
        for r in w.rejected[:8]:
            print('    rejected', r)
        for u in w.unres[:8]:
            print('    unresolved', u)
        print('    tables', [(hex(t[0]), hex(t[1]), t[2]) for t in w.tables][:12])


if __name__ == '__main__':
    main()
