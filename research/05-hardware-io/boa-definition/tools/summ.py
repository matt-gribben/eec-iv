#!/usr/bin/env python3
"""Summarises an eec-bench log of a gearbox run: one line per engine status (speed, the gearbox,
the solenoids), the bytes each `read` returned, and the routine, codes and phase answers.

usage: tools/summ.py runs/gearbox/NAME.log
"""
import json
import sys


def main(path):
    for line in open(path):
        try:
            d = json.loads(line)
        except ValueError:
            print(line.rstrip()[:300])
            continue
        cmd = d.get("cmd")
        if not d.get("ok", True):
            print("ERROR", json.dumps(d)[:400])
        elif cmd == "engine" and "rpm" in d:
            g = d.get("gearbox") or {}
            sol = ",".join(f"{k}={'1' if v else '0'}" for k, v in (g.get("solenoids") or {}).items())
            print(
                "t%6.1f rpm %5.0f mph %5.1f thr %3.0f ect %5.1f lam %.2f isc %4.1f | %s %s r%.2f out %4.0f lock %3.0f duty %3.0f %s%s"
                % (
                    d.get("time_s", 0.0),
                    d["rpm"],
                    d["mph"],
                    d["throttle"],
                    d["ect_c"],
                    sum(d["lambda"]) / max(1, len(d["lambda"])),
                    d["isc_duty"],
                    g.get("lever", "-"),
                    g.get("range", "-"),
                    g.get("ratio", 0.0),
                    g.get("output_rpm", 0.0),
                    g.get("lockup", 0.0),
                    g.get("lockup_duty", 0.0),
                    sol,
                    " UNPLUGGED" if d.get("gearbox_unplugged") else "",
                )
            )
        elif cmd == "read":
            print("   read", d.get("addr"), d.get("hex") or d.get("bytes"))
        elif cmd in ("codes", "stored_codes"):
            print("   codes", json.dumps({k: v for k, v in d.items() if k not in ("ok", "cmd")})[:600])
        elif cmd == "routine":
            print("   routine", d.get("status"), d.get("reason"), "%.1f s" % d.get("seconds", 0), [x["text"] for x in d.get("log", []) if x["kind"] != "step"][-6:])
        elif cmd == "readings":
            r = {k: d.get(k) for k in ("rpm", "closed_loop", "spark_adv", "pw_ms", "idle_rpm", "load")}
            print("   readings", r)


if __name__ == "__main__":
    main(sys.argv[1])
