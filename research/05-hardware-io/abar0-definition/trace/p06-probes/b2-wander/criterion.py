"""The EGR valve response bound under the owner's criterion (2026-12-01; research/08-emulator-notes/
egr-and-bob-sensors.md sections 8 and 9). Labelled experiment: variant engine files with `[egr]
response` alone changed are written beside the BOB and BOA files and removed after (as sweep.py).

Criterion, per hold (each hold run for HOLD s; reads begin 10 s into it, as settle.py's):
- the module's desired EGR rate and its loop-closed bit are read at every pass of its desired-rate
  code (a log point), with the regulator's duty word at the same instant;
- a window qualifies when the desired rate does not change in it (5 s, every pass) and the loop has
  been closed at every pass for 5 s before it and through it; the first qualifying window from 10 s
  is scored;
- scored as settle.py does: the duty at 0.5 s intervals (the pass nearest each) off its cap and
  within 3 % of 32768 of its mean;
- no qualifying window: "setpoint dithering" if the loop was closed for 10 s but the rate kept
  changing, else "loop not engaged" (not a hold this check covers, as settle.py skipped holds with
  EGR not asked for).

usage: criterion.py <taus comma> <jobs: exit-grid,exit-d2,gtas4-grid,baby-grid> [exit grid]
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
CAP = 29491
HOLD = 30.0
# Seconds the desired rate must already have held before the window opens. 0 is the owner's rule as
# written (5 s with the rate steady); the environment variable LEAD scores a variant for comparison.
LEAD = float(os.environ.get("LEAD", "0"))
ROMS = {"exit": W + "/research/09-calibrations/ABAR0/roms/EXIT.bin", "gtas4": W + "/research/09-calibrations/GTAS4/roms/1GAA.bin",
        "baby": W + "/research/09-calibrations/7af4e252/roms/BABY.bin"}
# The desired rate's pass (where the byte is read back just after it is written), the byte, the duty
# word and the loop-closed bit (FACT: xrefs and code, sections 9.1 and 9.6).
MOD = {
    "exit": ("8:0x5FD6","R36 & 255", "word[0x0164]", "byte[0x59] >> 5 & 1"),
    "gtas4": ("0x836F", "byte[0x0229]", "word[0x00D2]", "byte[0x98] >> 1 & 1"),
    "baby": ("0x84B3", "byte[0x0229]", "word[0x00D2]", "byte[0x98] >> 1 & 1"),
}
EXIT_GRID = sys.argv[3] if len(sys.argv) > 3 else "2000,2500,3000,3250,3500,4000,4500:16,22,28,32,36,40,45,48,50,55,60"
BOA_GRID = "1500,2000,2500,3000,3500,4000:10,14,18,22,26,30"


def variant(base, eid, tau):
    t = open(ENG + base + ".toml").read()
    t = re.sub(r'^id     = "[^"]*"', f'id     = "{eid}"', t, count=1, flags=re.M)
    t = re.sub(r"^response     = \{ v = [0-9.]+,", f"response     = {{ v = {tau},", t, count=1, flags=re.M)
    open(ENG + eid + ".toml", "w").write(t)


def script(module, eng, kind, out):
    addr, des, duty, loop = MOD[module]
    veh = "ford-scorpio-24v-auto-1995" if module == "exit" else "ford-scorpio-24v-auto-1991"
    L = [{"cmd": "load", "path": ROMS[module]}, {"cmd": "plant_files", "engine": eng, "vehicle": veh}, {"cmd": "plant", "plant": "engine"}]

    def hold(label):
        L.append({"cmd": "eval", "expr": "t"})
        labels.append(label)
        for _ in range(int(HOLD / 5)):
            L.append({"cmd": "run", "seconds": 5})
            L.append({"cmd": "debug_log", "last": 2000})

    labels = []
    if kind == "d2":
        L.append({"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nbrake 100\nlever D\nwait 3\nbrake 0\nthrottle 30\nwait 34\nthrottle 15\n", "max_seconds": 120})
        L.append({"cmd": "break", "addr": addr, "log": f"P t={{t}} d={{{des}}} u={{{duty}}} on={{{loop}}}"})
        hold("d2 15 %")
        L.append({"cmd": "routine", "text": "throttle 12\n", "max_seconds": 5})
        hold("d2 12 %")
    else:
        L.append({"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 40\n", "max_seconds": 80})
        L.append({"cmd": "break", "addr": addr, "log": f"P t={{t}} d={{{des}}} u={{{duty}}} on={{{loop}}}"})
        grid = EXIT_GRID if module == "exit" else BOA_GRID
        rpms, thrs = grid.split(":")[0].split(","), grid.split(":")[1].split(",")
        for r in rpms:
            for t in thrs:
                L.append({"cmd": "engine", "hold": True, "rpm": float(r), "throttle": float(t)})
                hold(f"{r}/{t}")
    open(out, "w").write("\n".join(json.dumps(x) for x in L) + "\n")
    return labels


def evaluate(out, labels):
    starts, passes, dropped = [], {}, 0
    for line in open(out):
        if not line.startswith("{"):
            continue
        r = json.loads(line)
        if r.get("cmd") == "debug_log":
            dropped = max(dropped, r.get("dropped", 0))
            for ln in r.get("lines", []):
                d = {k: float(v) for k, v in (kv.split("=") for kv in ln["text"][2:].split())}
                passes[round(d["t"], 6)] = d
        elif r.get("cmd") == "eval" and r.get("expr") == "t":
            starts.append(r["value"])
    ps = [passes[k] for k in sorted(passes)]
    res = []
    for i, t0 in enumerate(starts):
        h = [p for p in ps if t0 <= p["t"] < t0 + HOLD]
        verdict, detail = "loop not engaged", ""
        closed_since, des_since, last_d = None, None, None
        for p in h:
            if p["on"] != 1 or p["u"] == 0 or p["d"] == 0:
                closed_since, des_since = None, None
                continue
            if closed_since is None:
                closed_since = p["t"]
            if p["d"] != last_d or des_since is None:
                des_since, last_d = p["t"], p["d"]
            ws = max(des_since + LEAD, closed_since + 5.0, t0 + 10.0)
            if p["t"] - ws >= 5.0:
                win = [q for q in h if ws <= q["t"] <= ws + 5.0]
                samples = []
                for k in range(11):
                    tk = ws + 0.5 * k
                    samples.append(min(win, key=lambda q: abs(q["t"] - tk))["u"])
                mean = sum(samples) / len(samples)
                ok = all(0 < u < CAP for u in samples) and all(abs(u - mean) <= 0.03 * 32768 for u in samples)
                verdict = "settled" if ok else "UNSETTLED"
                detail = f"window {ws - t0:.1f}-{ws - t0 + 5:.1f} s, D {int(last_d)}, duty {min(samples) / 327.68:.1f}-{max(samples) / 327.68:.1f} %"
                break
        else:
            if closed_since is not None and h and h[-1]["t"] - closed_since >= 10.0:
                verdict = "setpoint dithering"
                ds = [p["d"] for p in h if p["t"] >= closed_since]
                detail = f"D {int(min(ds))}-{int(max(ds))}, {sum(1 for a, b in zip(ds, ds[1:]) if a != b)} changes after the loop closed"
        res.append((labels[i] if i < len(labels) else str(i), verdict, detail))
    return res, dropped


def job(w):
    tau, j = w
    mod, kind = j.split("-")
    base = "ford-cosworth-bob-2.9-24v" if mod == "exit" else "ford-cosworth-boa-2.9-24v"
    eid = f"zz-crit-{'bob' if mod == 'exit' else 'boa'}-{int(round(tau * 1000)):04d}"
    js = f"{HERE}/out/crit-{j}-{int(round(tau * 1000)):04d}.jsonl"
    labels = script(mod, eid, kind, js)
    out = js.replace(".jsonl", ".out")
    if not os.environ.get("RESCORE"):  # RESCORE=1: score the runs already in out/
        with open(out, "w") as f:
            subprocess.run([W + "/emulator/target/release/eec-bench", "--script", js], stdout=f, stderr=subprocess.STDOUT)
    return tau, j, evaluate(out, labels)


if __name__ == "__main__":
    taus = [float(x) for x in sys.argv[1].split(",")]
    jobs = sys.argv[2].split(",")
    os.makedirs(HERE + "/out", exist_ok=True)
    made = []
    for tau in taus:
        for base, short in (("ford-cosworth-bob-2.9-24v", "bob"), ("ford-cosworth-boa-2.9-24v", "boa")):
            eid = f"zz-crit-{short}-{int(round(tau * 1000)):04d}"
            variant(base, eid, tau)
            made.append(eid)
    try:
        with cf.ThreadPoolExecutor(8) as ex:
            for tau, j, (res, dropped) in sorted(ex.map(job, [(t, j) for t in taus for j in jobs])):
                n = {v: sum(1 for r in res if r[1] == v) for v in ("settled", "UNSETTLED", "setpoint dithering", "loop not engaged")}
                print(f"tau {tau:.2f} {j:10s} settled {n['settled']:2d} unsettled {n['UNSETTLED']:2d} dithering {n['setpoint dithering']:2d} not engaged {n['loop not engaged']:2d} (log dropped {dropped})", flush=True)
                for r in res:
                    if r[1] in ("UNSETTLED", "setpoint dithering"):
                        print(f"    {r[0]:>9s} {r[1]:18s} {r[2]}", flush=True)
    finally:
        for m in made:
            os.remove(ENG + m + ".toml")
