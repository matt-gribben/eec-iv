"""EXPERIMENT (read-only): EXIT on the dyno, a tip-in and a tip-out, the film model read each step.
usage: python3 gen_tip.py <coolant degC> <rpm> <out.jsonl>"""
import json, sys
temp = float(sys.argv[1]); rpm = float(sys.argv[2]); out = sys.argv[3]
rom = str(__import__("pathlib").Path(__file__).resolve().parents[6] / "research") + "/09-calibrations/ABAR0/roms/EXIT.bin"
L = [{"cmd": "load", "path": rom}, {"cmd": "plant", "plant": "engine"},
     {"cmd": "engine", "hold": True, "rpm": rpm, "temperature": temp, "ambient": 20},
     {"cmd": "run", "seconds": 0.5},
     {"cmd": "engine", "mode": "crank"}, {"cmd": "run", "seconds": 3},
     {"cmd": "engine", "throttle": 8}, {"cmd": "run", "seconds": 6}]
def sample(n, dt):
    for _ in range(n):
        L.append({"cmd": "run", "seconds": dt})
        L.append({"cmd": "engine"})
        for a, ln in [("0x00DD", 1), ("0x00B1", 1), ("0x0067", 1), ("0x0120", 2), ("0x016C", 2), ("0x0124", 12),
                      ("0x017C", 4), ("0x1108", 4), ("0x029E", 2), ("0x00AE", 2), ("0x0366", 2), ("0x16CB", 1)]:
            L.append({"cmd": "read", "addr": a, "len": ln})
sample(5, 0.1)
L.append({"cmd": "engine", "throttle": 35})
sample(60, 0.02)
L.append({"cmd": "engine", "throttle": 8})
sample(60, 0.02)
open(out, "w").write("\n".join(json.dumps(x) for x in L) + "\n")
