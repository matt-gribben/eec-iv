"""Generate an eec-bench script: EXIT cold-soaked key start, the module's film model read every step.
EXPERIMENT, read-only: no pokes, no holds (a cold-soaked car at the temperature).
usage: python3 gen_exit.py <temp> <secs> <dt> <out.jsonl> [warm]"""
import json, sys
temp = float(sys.argv[1]); secs = float(sys.argv[2]); dt = float(sys.argv[3]); out = sys.argv[4]
warm = len(sys.argv) > 5
rom = str(__import__("pathlib").Path(__file__).resolve().parents[6] / "research") + "/09-calibrations/ABAR0/roms/EXIT.bin"
L = [{"cmd": "load", "path": rom}, {"cmd": "plant", "plant": "engine"}]
amb = min(temp, 20.0)
L.append({"cmd": "routine", "text": f"ambient {amb}\nwarmup 1\nengine-temp {temp}\nwait 0.3\n", "max_seconds": 30})
L.append({"cmd": "key", "position": "start", "release": "running", "max_s": 10})
n = int(round(secs / dt))
for i in range(n):
    L.append({"cmd": "run", "seconds": dt})
    L.append({"cmd": "engine"})
    for a, ln in [("0x00DD", 1), ("0x00B1", 1), ("0x0067", 1), ("0x0120", 2), ("0x016C", 2), ("0x0124", 12),
                  ("0x017C", 4), ("0x1108", 4), ("0x029E", 2), ("0x00AE", 2), ("0x0366", 2), ("0x16CB", 1)]:
        L.append({"cmd": "read", "addr": a, "len": ln})
open(out, "w").write("\n".join(json.dumps(x) for x in L) + "\n")
