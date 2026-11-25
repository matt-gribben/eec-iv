"""walkchk.py WALKED NOTE...: list code sites (bank 0/8/9) cited in the notes that are not in the walk listing."""
import sys, re
walked = set(l.split()[0].lower() for l in open(sys.argv[1]) if re.match(r'^[0-9a-f]:[0-9a-f]{4} ', l))
for f in sys.argv[2:]:
    sites = set(m.group(1).lower() for m in re.finditer(r'(?<![0-9A-Fa-f])([089]:[0-9A-Fa-f]{4})(?![0-9A-Fa-f])', open(f).read()))
    print(f, len(walked), len(sites), 'missing', sorted(x for x in sites if x not in walked))
