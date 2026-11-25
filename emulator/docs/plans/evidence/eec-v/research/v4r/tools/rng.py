"""rng.py NAME b:start-end ... : print linear-listing lines in the range (lin/NAME.b.txt)."""
import sys, re, os
L = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'lin')
name = sys.argv[1]
for spec in sys.argv[2:]:
    bk, r = spec.split(':'); s, e = [int(x, 16) for x in r.split('-')]
    for ln in open(os.path.join(L, '%s.%s.txt' % (name, bk))):
        m = re.match(r'^[0-9a-f]:([0-9a-f]{4}):', ln)
        if m and s <= int(m.group(1), 16) <= e: print(ln.rstrip())
    print('----')
