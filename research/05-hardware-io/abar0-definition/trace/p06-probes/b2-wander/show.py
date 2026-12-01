"""Print a gen.py run: module passes (every <step>th) beside the plant's 10 ms row at the same time.
usage: show.py <out> [step] [t0] [t1]"""
import sys

from parse import parse

p, m = parse(sys.argv[1])
step = int(sys.argv[2]) if len(sys.argv) > 2 else 1
t0 = float(sys.argv[3]) if len(sys.argv) > 3 else 0
t1 = float(sys.argv[4]) if len(sys.argv) > 4 else 1e9
print("    t      u   Y  duty%  des meas    dm  air     P     rd   want     e  drop   bp   vac | vduty  area  g/s share  pex ptube  map")
# The plant rows are every 10 ms from the first; their time is found from the module rows' range.
for d in m[::step]:
    if not t0 <= d["t"] <= t1:
        continue
    duty = (d["u"] + d["Y"] * 256) / 327.68
    print("%6.2f %6d %3d %5.1f %4d %4d %6d %4d %6d %6d %6d %5d %5d %4d %5d" % (
        d["t"], d["u"], d["Y"], duty, d["des"], d["meas"], d["dm"], d["air"], d["P"], d["rd"], d["want"], d["e"], d["drop"], d["bp"], d["vac"]))
