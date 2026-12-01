"""Settling sweeps of the EGR valve's response (labelled experiments, build B2).

gen: settle.py gen <module> <engine_id> <out.jsonl> <grid|d2>
  module exit: duty word 0x0164, desired 0x1167, measured 0x1166, cap 29491
  module boa:  duty word 0x00D2, desired 0x0229, actual 0x0228, cap 29491
score: settle.py score <module> <out>  -> one line per hold: settled or not, and a summary
"""
import json, sys

MOD = {
    "exit": {"duty": 0x0164, "des": 0x1167, "meas": 0x1166},
    "boa": {"duty": 0x00D2, "des": 0x0229, "meas": 0x0228},
}
CAP = 29491


def gen(module, rom, engine, vehicle, out, kind):
    m = MOD[module]
    L = [{"cmd": "load", "path": rom}, {"cmd": "plant_files", "engine": engine, "vehicle": vehicle}, {"cmd": "plant", "plant": "engine"}]
    ev = [f"word[{m['duty']:#06x}]", f"byte[{m['des']:#06x}]", f"byte[{m['meas']:#06x}]"]

    def samples(tag):
        L.append({"cmd": "eval", "expr": "t"})
        for _ in range(10):
            L.append({"cmd": "run", "seconds": 0.5})
            for e in ev:
                L.append({"cmd": "eval", "expr": e})
        L.append({"cmd": "eval", "expr": "-1"})
        L.append({"cmd": "engine"})

    if kind == "d2":
        L.append({"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nbrake 100\nlever D\nwait 3\nbrake 0\nthrottle 30\nwait 34\nthrottle 15\nwait 10\n", "max_seconds": 120})
        samples("d2")
        L.append({"cmd": "routine", "text": "throttle 12\nwait 20\n", "max_seconds": 60})
        samples("d2-12")
    else:
        L.append({"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 40\n", "max_seconds": 80})
        rpms, thrs = (kind.split(":")[1].split(","), kind.split(":")[2].split(","))
        for r in rpms:
            for t in thrs:
                L.append({"cmd": "engine", "hold": True, "rpm": float(r), "throttle": float(t)})
                L.append({"cmd": "run", "seconds": 10})
                samples(f"{r}/{t}")
    open(out, "w").write("\n".join(json.dumps(x) for x in L) + "\n")


def evaluate(out):
    rows, cur, tag, areas = [], None, None, []
    for line in open(out):
        if not line.startswith("{"):
            continue
        r = json.loads(line)
        if r.get("cmd") == "engine" and "egr" in r and cur is not None and len(areas) < len(rows):
            areas.append((r.get("egr") or {}).get("valve_mm2", 0.0))
            continue
        if r.get("cmd") != "eval":
            continue
        if r.get("expr") == "t":
            cur = []
            continue
        if r.get("expr") == "-1":
            rows.append(cur)
            continue
        if cur is not None:
            cur.append(r.get("value"))
    bad, n, amax, far = [], 0, (0.0, None), []
    for i, v in enumerate(rows):
        trip = [v[k:k + 3] for k in range(0, len(v), 3)]
        if not trip or any(d[1] == 0 for d in trip) or any(d[0] == 0 for d in trip):
            continue  # EGR not asked for at every read: not a hold this check covers
        n += 1
        duties = [d[0] for d in trip]
        mean = sum(duties) / len(duties)
        ok = all(0 < d < CAP for d in duties) and all(abs(d - mean) <= 0.03 * 32768 for d in duties)
        if ok and abs(trip[-1][2] - trip[-1][1]) > 2:
            far.append((i, trip[-1][1], trip[-1][2]))
        if ok and i < len(areas) and areas[i] > amax[0]:
            amax = (round(areas[i], 2), i)
        if not ok:
            bad.append((i, min(duties), max(duties), trip[-1][1], trip[-1][2]))
    return n, bad, amax, far


if __name__ == "__main__":
    if sys.argv[1] == "gen":
        gen(*sys.argv[2:8])
    else:
        n, bad, amax, far = evaluate(sys.argv[3])
        print(f"{sys.argv[3]}: {n} holds in loop, {len(bad)} not settled {bad[:6]}; largest settled valve area {amax}; settled but rate off by >2 {far}")
