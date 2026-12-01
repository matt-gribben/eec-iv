"""The EGR wander trace (labelled experiment, research/08-emulator-notes/egr-and-bob-sensors.md section 9).

Generates an eec-bench script that logs EXIT's EGR loop at one warm dyno hold: the plant every 10 ms
(the duty word 0x0164 and the `engine` response's `egr`, MAP and air) and every pass of the
regulator (a log point at 8:63D5, where the new output u is stored into 0x1168).

usage: gen.py <rom> <engine_id|-> <rpm> <throttle %> <settle_s> <log_s> <out.jsonl> [vehicle]
Reads RAM only; writes nothing to the module.
"""
import json
import sys

rom, eng, rpm, thr, settle, logs, out = sys.argv[1:8]
veh = sys.argv[8] if len(sys.argv) > 8 else "ford-scorpio-24v-auto-1995"
L = [{"cmd": "load", "path": rom}]
if eng != "-":
    L.append({"cmd": "plant_files", "engine": eng, "vehicle": veh})
L.append({"cmd": "plant", "plant": "engine"})
L.append({"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 40\n", "max_seconds": 80})
if len(sys.argv) > 9:
    # The first <count> holds of settle.py's grid (each 15 s), so the logged hold starts from the
    # state the sweep reached it in: "grid:<rpms>:<throttles>:<count>".
    _, rs, ts, cnt = sys.argv[9].split(":")
    pre = [(r, t) for r in rs.split(",") for t in ts.split(",")][: int(cnt)]
    for r, t in pre:
        L.append({"cmd": "engine", "hold": True, "rpm": float(r), "throttle": float(t)})
        L.append({"cmd": "run", "seconds": 15})
L.append({"cmd": "engine", "hold": True, "rpm": float(rpm), "throttle": float(thr)})
L.append({"cmd": "run", "seconds": float(settle)})
log = ("M t={t} u={R34} u1={sword[0x1168]} u2={sword[0x116A]} e={sword[0x116C]} e1={sword[0x116E]} e2={sword[0x1170]} Y={R3c & 255} "
       "rd={word[0x117A]} want={word[0x1174]} P={sword[0x1176]} flow={word[0x1172]} des={byte[0x1167]} meas={byte[0x1166]} "
       "dm={word[0x1164]} air={word[0x0102]} drop={word[0x1323]} bp={word[0x131E]} vac={word[0x1322]} zero={word[0x083E]} r59={byte[0x59]} "
       "lt={word[0x025C]}")
L.append({"cmd": "break", "addr": "8:0x63D5", "log": log})
# The desired rate's own pass (8:5FD6 stores 0x1167): its row input, the load 0x01A4 (air per
# intake 0x0120), the row position 0x0168 (8.8) and the RPM word.
L.append({"cmd": "break", "addr": "8:0x5FD6", "log": "D t={t} d={R36 & 255} load={word[0x01A4]} row={word[0x0168]} chg={word[0x0120]} rpm4={word[0x010C]} air={word[0x0102]} maf={word[0x114A]}"})
n = int(round(float(logs) / 0.01))
for i in range(n):
    L.append({"cmd": "run", "seconds": 0.01})
    L.append({"cmd": "eval", "expr": "word[0x01BE]"})   # A/D 12 as the module last converted it
    L.append({"cmd": "eval", "expr": "word[0x0164]"})
    L.append({"cmd": "engine"})
    if i % 50 == 49:
        L.append({"cmd": "debug_log", "last": 200})
open(out, "w").write("\n".join(json.dumps(x) for x in L) + "\n")
