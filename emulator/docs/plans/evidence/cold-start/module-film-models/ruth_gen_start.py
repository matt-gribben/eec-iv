"""Write an eec-bench script: RUTH cold-soaked key start at T degC, then read the module's film RAM
every DT s for SECS. EXPERIMENT log only: reads RAM, writes nothing to the module.
usage: python3 -I gen_ruth.py TEMP SECS DT OUT [warm]
"""
import json, sys

temp, secs, dt, out = float(sys.argv[1]), float(sys.argv[2]), float(sys.argv[3]), sys.argv[4]
import os
rom = os.path.abspath(os.path.join(os.path.dirname(__file__), "../../../../../../research/09-calibrations/ATAFF/roms/RUTH.bin"))
L = [{"cmd": "load", "path": rom}, {"cmd": "plant", "plant": "engine"}]
amb = min(temp, 20.0)
L.append({"cmd": "routine", "text": f"ambient {amb}\nwarmup 1\nengine-temp {temp}\nwait 0.3\n", "max_seconds": 30})
L.append({"cmd": "key", "position": "start", "release": "running", "max_s": 10})
READS = [("0x13B2", 24), ("0x1204", 4), ("0x033A", 4), ("0x0304", 4), ("0x019A", 2), ("0x0176", 2),
         ("0x00C5", 4), ("0x17BF", 1), ("0x1314", 2), ("0x120C", 4), ("0x02CC", 2), ("0x0058", 10),
         ("0x0066", 2), ("0x15C2", 2), ("0x1208", 4), ("0x0286", 1)]
n = int(round(secs / dt))
for _ in range(n):
    L.append({"cmd": "run", "seconds": dt})
    L.append({"cmd": "engine"})
    for a, l in READS:
        L.append({"cmd": "read", "addr": a, "len": l})
with open(out, "w") as f:
    for x in L:
        f.write(json.dumps(x) + "\n")
