"""Parse a gen.py run: plant rows (every 10 ms) and module rows (each regulator pass)."""
import json
import sys


def parse_des(path):
    """The desired-rate passes (log point at 8:5FD6), by time."""
    des = {}
    for line in open(path):
        if line.startswith("{") and '"debug_log"' in line:
            for ln in json.loads(line).get("lines", []):
                if ln["text"].startswith("D "):
                    d = {k: float(v) for k, v in (kv.split("=") for kv in ln["text"][2:].split())}
                    des[round(d["t"], 6)] = d
    return [des[k] for k in sorted(des)]


def parse(path):
    plant, mod, duty, ad, t = [], {}, None, None, None
    for line in open(path):
        if not line.startswith("{"):
            continue
        r = json.loads(line)
        c = r.get("cmd")
        if c == "run":
            t = r.get("time_s")
        elif c == "eval" and r.get("expr") == "word[0x01BE]":
            ad = r.get("value")
        elif c == "eval":
            duty = r.get("value")
        elif c == "engine" and duty is not None:
            e = r.get("egr") or {}
            plant.append(dict(t=t, ad=ad, duty_word=duty, rpm=r.get("rpm"), map=r.get("map_kpa"), maf=r.get("airflow_kgh"), lam=r.get("lambda"),
                              vduty=e.get("duty"), area=e.get("valve_mm2"), gps=e.get("flow_gps"), share=e.get("share"),
                              pex=e.get("exhaust_kpa"), ptube=e.get("tube_kpa"), tq=r.get("torque_nm")))
            duty = None
        elif c == "debug_log":
            for ln in r.get("lines", []):
                txt = ln["text"]
                if not txt.startswith("M "):
                    continue
                d = {k: float(v) for k, v in (kv.split("=") for kv in txt[2:].split())}
                mod[round(d["t"], 6)] = d
    return plant, [mod[k] for k in sorted(mod)]


if __name__ == "__main__":
    p, m = parse(sys.argv[1])
    print(len(p), "plant rows", len(m), "module passes")
