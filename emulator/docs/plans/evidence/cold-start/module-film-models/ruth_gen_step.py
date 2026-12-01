"""EXPERIMENT script: RUTH started at TEMP degC with the coolant held (warmup 0, a dyno cell's
conditioned coolant), idled 8 s, then the dyno holds RPM with throttle T0 for 4 s, then T1; the
module's film RAM is read every DT s from 0.5 s before the step for SECS.
usage: python3 -I gen_ruth_step.py TEMP RPM T0 T1 SECS DT OUT
"""
import json, sys

temp, rpm, t0, t1, secs, dt, out = sys.argv[1:8]
temp, rpm, t0, t1, secs, dt = float(temp), float(rpm), float(t0), float(t1), float(secs), float(dt)
import os
rom = os.path.abspath(os.path.join(os.path.dirname(__file__), "../../../../../../research/09-calibrations/ATAFF/roms/RUTH.bin"))
L = [{"cmd": "load", "path": rom}, {"cmd": "plant", "plant": "engine"}]
L.append({"cmd": "routine", "text": f"ambient {min(temp, 20.0)}\nwarmup 0\nengine-temp {temp}\nwait 0.3\n", "max_seconds": 30})
L.append({"cmd": "key", "position": "start", "release": "running", "max_s": 10})
L.append({"cmd": "run", "seconds": 8})
L.append({"cmd": "engine", "hold": True, "rpm": rpm, "throttle": t0})
L.append({"cmd": "run", "seconds": 3.5})
READS = [("0x13B2", 24), ("0x1204", 4), ("0x033A", 4), ("0x0304", 4), ("0x019A", 2), ("0x0176", 2),
         ("0x00C5", 4), ("0x17BF", 1), ("0x1314", 2), ("0x120C", 4), ("0x02CC", 2), ("0x0058", 10),
         ("0x0066", 2), ("0x15C2", 2), ("0x1208", 4), ("0x0286", 1)]
n = int(round(secs / dt))
for i in range(n):
    if i == int(round(0.5 / dt)):
        L.append({"cmd": "engine", "throttle": t1})
    L.append({"cmd": "run", "seconds": dt})
    L.append({"cmd": "engine"})
    for a, l in READS:
        L.append({"cmd": "read", "addr": a, "len": l})
with open(out, "w") as f:
    for x in L:
        f.write(json.dumps(x) + "\n")
