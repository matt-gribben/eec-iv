"""The response sweep of b2-response (settle.py's grid and score), with every pass of EXIT's desired EGR
rate logged (a log point at 8:5FD6, where 0x1167 is stored) and the regulator's output (8:63D5).
Labelled experiment (research/08-emulator-notes/egr-and-bob-sensors.md section 9): variant engine files
with `[egr] response` alone changed are written beside the BOB file and removed after, as sweep.py does.

For each hold in the loop it reports: settled or not (settle.py's criterion, unchanged), how many
times the desired rate 0x1167 changed during the scored 5 s, the wanted reading's step for one count
of it, and the duty's spread with and without the regulator's two-pass alternation (the mean of
consecutive passes).

usage: flips.py <taus comma> [grid] [area_mm2]
"""
import concurrent.futures as cf
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
W = os.path.abspath(os.path.join(HERE, *[".."] * 6))
ENG = W + "/emulator/definitions/engines/"
ROM = W + "/research/09-calibrations/ABAR0/roms/EXIT.bin"
GRID = sys.argv[2] if len(sys.argv) > 2 else "grid:2000,2500,3000,3250,3500,4000,4500:16,22,28,32,36,40,45,48,50,55,60"
AREA = float(sys.argv[3]) if len(sys.argv) > 3 else None
CAP = 29491
LOGD = "D t={t} d={R36 & 255} load={word[0x01A4]}"
LOGM = "M t={t} u={R34} Y={R3c & 255} e={sword[0x116C]} want={word[0x1174]} zero={word[0x083E]}"


def variant(eid, tau):
    t = open(ENG + "ford-cosworth-bob-2.9-24v.toml").read()
    t = re.sub(r'^id     = "[^"]*"', f'id     = "{eid}"', t, count=1, flags=re.M)
    t = re.sub(r"^response     = \{ v = [0-9.]+,", f"response     = {{ v = {tau},", t, count=1, flags=re.M)
    if AREA is not None:
        t = re.sub(r"^y      = \[0\.0, 0\.0, [0-9.]+, [0-9.]+\]", f"y      = [0.0, 0.0, {AREA}, {AREA}]", t, count=1, flags=re.M)
    open(ENG + eid + ".toml", "w").write(t)


def script(eid, out):
    rpms, thrs = GRID.split(":")[1].split(","), GRID.split(":")[2].split(",")
    L = [{"cmd": "load", "path": ROM}, {"cmd": "plant_files", "engine": eid, "vehicle": "ford-scorpio-24v-auto-1995"}, {"cmd": "plant", "plant": "engine"},
         {"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 40\n", "max_seconds": 80},
         {"cmd": "break", "addr": "8:0x5FD6", "log": LOGD}, {"cmd": "break", "addr": "8:0x63D5", "log": LOGM}]
    for r in rpms:
        for t in thrs:
            L.append({"cmd": "engine", "hold": True, "rpm": float(r), "throttle": float(t)})
            L.append({"cmd": "run", "seconds": 10})
            L.append({"cmd": "eval", "expr": "t"})
            for _ in range(10):
                L.append({"cmd": "run", "seconds": 0.5})
                for e in ("word[0x0164]", "byte[0x1167]", "byte[0x1166]"):
                    L.append({"cmd": "eval", "expr": e})
            L.append({"cmd": "eval", "expr": "-1"})
            L.append({"cmd": "debug_log", "last": 400})
    open(out, "w").write("\n".join(json.dumps(x) for x in L) + "\n")


def evaluate(out):
    holds, cur, t0, logs = [], None, None, {}
    for line in open(out):
        if not line.startswith("{"):
            continue
        r = json.loads(line)
        if r.get("cmd") == "debug_log":
            for ln in r.get("lines", []):
                d = {k: float(v) for k, v in (kv.split("=") for kv in ln["text"][2:].split())}
                logs[(ln["text"][0], round(d["t"], 6))] = d
            continue
        if r.get("cmd") != "eval":
            continue
        if r.get("expr") == "t":
            cur, t0 = [], r["value"]
        elif r.get("expr") == "-1":
            holds.append((t0, cur))
        elif cur is not None:
            cur.append(r.get("value"))
    rows = []
    for i, (t0, v) in enumerate(holds):
        trip = [v[k:k + 3] for k in range(0, len(v), 3)]
        if not trip or any(d[1] == 0 for d in trip) or any(d[0] == 0 for d in trip):
            continue
        duties = [d[0] for d in trip]
        mean = sum(duties) / len(duties)
        ok = all(0 < d < CAP for d in duties) and all(abs(d - mean) <= 0.03 * 32768 for d in duties)
        des = [d for (k, t), d in sorted(logs.items()) if k == "D" and t0 <= t <= t0 + 5.0]
        mod = [d for (k, t), d in sorted(logs.items()) if k == "M" and t0 <= t <= t0 + 5.0]
        flips = sum(1 for a, b in zip(des, des[1:]) if a["d"] != b["d"])
        duty = [m["u"] + 256 * m["Y"] for m in mod]
        pair = [(a + b) / 2 for a, b in zip(duty, duty[1:])]
        spread = (max(duty) - min(duty)) / 327.68 if duty else 0
        pspread = (max(pair) - min(pair)) / 327.68 if pair else 0
        d0 = trip[-1][1]
        # The wanted reading's step for one count of the desired rate: 2 x dD/D x 400/(400-D) of the drop it wants.
        kick = (sum(m["want"] - m["zero"] for m in mod) / len(mod) / 8) * 2 * 400 / (d0 * (400 - d0)) if mod and d0 else 0
        rows.append((i, ok, flips, round(kick), round(spread, 1), round(pspread, 1), int(d0)))
    return rows


def job(tau):
    eid = f"zz-wander-{int(round(tau * 1000)):04d}"
    js = f"{HERE}/out/{eid}.jsonl"
    script(eid, js)
    out = js.replace(".jsonl", ".out")
    with open(out, "w") as f:
        subprocess.run([W + "/emulator/target/release/eec-bench", "--script", js], stdout=f, stderr=subprocess.STDOUT)
    return tau, evaluate(out)


if __name__ == "__main__":
    taus = [float(x) for x in sys.argv[1].split(",")]
    os.makedirs(HERE + "/out", exist_ok=True)
    made = []
    for tau in taus:
        eid = f"zz-wander-{int(round(tau * 1000)):04d}"
        variant(eid, tau)
        made.append(eid)
    rpms, thrs = GRID.split(":")[1].split(","), GRID.split(":")[2].split(",")
    names = [f"{r}/{t}" for r in rpms for t in thrs]
    try:
        with cf.ThreadPoolExecutor(8) as ex:
            for tau, rows in ex.map(job, taus):
                bad = [r for r in rows if not r[1]]
                fl = [r for r in rows if r[2] > 0]
                print(f"tau {tau:.2f}: {len(rows)} holds, {len(bad)} unsettled; holds whose desired rate changed in the window: {len(fl)}")
                for r in rows:
                    if not r[1] or r[2] > 0:
                        print(f"   {names[r[0]]:>8s} {'settled  ' if r[1] else 'UNSETTLED'} flips {r[2]:2d} kick/count {r[3]:4d} duty spread {r[4]:5.1f} % pair-mean spread {r[5]:4.1f} % des {r[6]}")
                big = sorted(rows, key=lambda r: -r[3])[:5]
                print("   largest kicks:", [(names[r[0]], r[3], 'ok' if r[1] else 'UNSETTLED', r[2]) for r in big])
    finally:
        for m in made:
            os.remove(ENG + m + ".toml")
