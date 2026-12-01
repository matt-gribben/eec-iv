"""Generate an eec-bench script: A9L key start from a soak, module film RAM read every step.
EXPERIMENT, read-only: no pokes, no holds. Usage: gen.py <temp degC> <secs> <step s> <out>"""
import json, sys

temp = float(sys.argv[1]); secs = float(sys.argv[2]); step = float(sys.argv[3]); out = sys.argv[4]
rom = str(__import__("pathlib").Path(__file__).resolve().parents[6] / "research") + "/09-calibrations/GUFB/roms/A9L.bin"
amb = min(temp, 20.0)
L = [
    {"cmd": "load", "path": rom},
    {"cmd": "plant", "plant": "engine"},
    {"cmd": "routine", "text": f"ambient {amb}\nwarmup 1\nengine-temp {temp}\nwait 0.3\n", "max_seconds": 30},
    {"cmd": "key", "position": "start", "release": "running", "max_s": 10},
]
reads = [("0x0294", 2), ("0x0292", 2), ("0x0252", 2), ("0x020A", 2), ("0x00C8", 1), ("0x025C", 2), ("0x009E", 2),
         ("0x0028", 1), ("0x00A1", 1), ("0x0234", 2), ("0x03A2", 2), ("0x00A2", 2), ("0x00AE", 2)]
n = int(round(secs / step))
for _ in range(n):
    L.append({"cmd": "run", "seconds": step})
    for a, k in reads:
        L.append({"cmd": "read", "addr": a, "len": k})
    L.append({"cmd": "engine"})
with open(out, "w") as f:
    for x in L:
        f.write(json.dumps(x) + "\n")
