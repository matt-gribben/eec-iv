#!/usr/bin/env python3
"""Drive the existing eec-bench session; emit one aggregate per independent run."""

import argparse
from collections import Counter
import json
import math
from pathlib import Path
import subprocess
import tomllib


ROOT = Path(__file__).resolve().parents[1]
EMU = ROOT.parents[1] / "emulator"
ENGINES = {
    "CRAJ0": "ford-modular-4.6-dohc-4v",
    "ODAL1FA": "ford-modular-5.4-sohc-3v",
    "BWAK3N2": "ford-duratec-3.0-24v-v6",
}


def check(condition, message):
    if not condition:
        raise ValueError(message)


def close(x, y, field):
    check(math.isclose(x, y, rel_tol=1e-9, abs_tol=1e-7), f"{field}: {x} vs {y}")


class Bench:
    def __init__(self, exe):
        self.exe = exe
        self.instructions = 0

    def __enter__(self):
        self.child = subprocess.Popen([self.exe, "--no-ledgers"], text=True,
                                      stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        return self

    def __exit__(self, kind, *_):
        self.child.stdin.close()
        self.child.stdout.close()
        if kind:
            self.child.terminate()
        code = self.child.wait(timeout=20)
        if not kind:
            check(code == 0, "bench exited unsuccessfully")

    def ask(self, request):
        print(json.dumps(request), file=self.child.stdin, flush=True)
        r = json.loads(self.child.stdout.readline(2**22))
        check(r.get("ok") and r["cmd"] == request["cmd"], r.get("error", "bench error"))
        if r["cmd"] == "run":
            check(not r["illegal"] and not r["watchdog_resets"], "unclean run")
            self.instructions += r["instructions"]
        return r


def vary_cell(text, changes):
    """A bounded test-cell perturbation, never a calibration or sensor write."""
    limits = {"manifold_pa": 10000, "exhaust_pa": 10000, "fresh_k": 20, "wall_k": 30}
    base = tomllib.loads(text)
    for key, delta in changes.items():
        check(key in limits and type(delta) is int and abs(delta) <= limits[key],
              "unsupported boundary change")
        base[key] += delta
    lines = []
    for line in text.splitlines():
        name = line.partition("=")[0].strip()
        lines.append(f"{name} = {base[name]}" if name in changes else line)
    updated = "\n".join(lines) + "\n"
    check(tomllib.loads(updated) == base, "test-cell change did not round trip")
    return updated


def run(key, image, *, feedback=True, rpm=None, target=None, watts=1200,
        cap=20, load=None, inertia=1.0, samples=None, curve=False,
        bench=EMU / "target/release/eec-bench", observer=None, boundary=None):
    folder = ROOT / key
    plan = json.loads((folder / "experiment.json").read_text())
    profile = (folder / "charge.toml").read_text()
    config = tomllib.loads(profile)
    engine = (EMU / "definitions/engines" / (ENGINES[key] + ".toml")).read_text()
    order = tomllib.loads(engine)["geometry"]["firing_order"]["v"]
    cell = (folder / "cell.toml").read_text()
    if boundary:
        cell = vary_cell(cell, boundary)
    shaft = tomllib.loads((folder / "shaft.toml").read_text())["shaft"]
    default_rpm = next(q["rpm"] for q in plan["stimulus"] if q["cmd"] == "set_pip_rpm")
    v6 = config["cylinders"] == 6
    rpm = default_rpm if rpm is None else rpm
    target = (256 if v6 else 32768) if target is None else target
    load = shaft["load_nm"] if load is None else load
    samples = (46 if v6 else 64) if samples is None else samples
    check(1 <= samples <= 1024 and 600 <= rpm <= 4000, "outside the test window")
    check(0 <= target <= (1023 if v6 else 65535), "invalid converter input")
    check(0 <= watts <= 10000 and 0 < cap <= 200 and 0 <= load <= 1000
          and 0.1 <= inertia <= 10, "invalid test-cell load")
    top = shaft["max_rpm"]
    cell += (
        '\n[shaft]\nsrc = "INFERENCE: controlled load experiment, not measured hardware"\n'
        f"inertia_kg_m2 = {inertia}\nmax_rpm = {top}\n"
    )
    if curve:
        # Dissipative brake linear in speed up to the requested load at the
        # timing-generator seed speed. Hold that load above the knee.
        cell += (f"load_curve = [{{rpm=0,nm=0}},{{rpm={rpm},nm={load}}},"
                 f"{{rpm={top},nm={load}}}]\n")
    else:
        cell += f"load_nm = {load}\n"
    if watts:
        cell += f"accessory = {{power_w={watts},max_nm={cap}}}\n"
    pulse = round(plan["load"]["states_per_second"] * 120 / (rpm * len(order)))
    watch = plan["observe"]
    if isinstance(watch, list):
        watch = next(q for q in watch if q["cmd"] == "watch")
    step = plan.get("step", {"cmd": "set_ext", "channel": 1}) | {"counts": target}
    n_step = plan.get("after", 8)
    theta = 4 * math.pi / len(order)
    fills, sources = {}, Counter()
    start = None
    checked = capped = reused = 0
    prev_fill = None
    peak_balance_error = 0.0
    mass, work, dyno_work, brake_work = 0.0, 0.0, 0.0, 0.0
    active = False
    end = "sample_limit"
    with Bench(bench) as b:
        info = b.ask(plan["load"] | {"path": str(image)})
        check(info["identity"]["calibration"] == config["calibration"]
              and info["identity"]["strategy"] == config["strategy"]
              and info["ledger_state"] == "none" and info["edits"] == 0, "incorrect image")
        b.ask({"cmd": "charge_plant", "profile": profile})
        b.ask({"cmd": "charge_engine", "engine": engine, "cell": cell})
        for q in plan["stimulus"]:
            if q["cmd"] == "set_pip_rpm":
                q["rpm"] = rpm
            if q["cmd"] == "set_hsi_pulse":
                q.update(high_states=pulse * (len(order) - 1), low_states=pulse)
            reply = b.ask(q)
            if v6 and q["cmd"] == "run":
                check(reply.get("stop", {}).get("addr") == plan["stimulus"][0]["addr"],
                      "missed startup event")
        if feedback:
            b.ask(plan["feedback"])
        b.ask(watch)
        for n in range(1, samples + 1):
            stop = b.ask(plan["sample"][0]).get("stop")
            c = b.ask({"cmd": "charge"})
            r = c["shaft"]
            active |= c["feedback_active"]
            # A full run budget can still finish a mechanical sector before
            # freshness expires. Drain history even without a new publication.
            if not stop:
                end = "no_store_in_window"
                check(c["publications"] == n - 1, "missed a selected store")
            else:
                check(stop["kind"] == "watchpoint" and c["publications"] == n,
                      "skipped a selected store")
                if c["rejected"]:
                    end = "unbound_source"
                else:
                    f = c["fill"]
                    check(f["age_states"] == 0 and f["states"] not in fills,
                          "not a new publication")
                    fills[f["states"]] = f
                    sources[f["source"]] += 1
                    if observer is not None:
                        observer("publication", f.copy())
                    if n == n_step:
                        b.ask(step)
            if r["status"] == "waiting":
                if end != "sample_limit":
                    break
                continue
            if start is None:
                check(r["origin_states"] in fills and r["angle_deg"] == 0, "missed rotor origin")
                start = r["kinetic_j"]
            residual = abs(r["kinetic_j"] - start - r["brake_j"] + r["load_j"])
            peak_balance_error = max(peak_balance_error, residual)
            close(residual, 0, "shaft energy")
            close(r["load_j"], r["dyno_j"] + r["accessory_j"], "shaft resistance")
            if r["completed"] != checked:
                block = b.ask({"cmd": "charge_sectors"})
                check(block["omitted"] <= checked, "missing history")
                for row in block["sectors"]:
                    if row["number"] <= checked:
                        continue
                    check(row["number"] == checked + 1 and row["cylinder"] == order[checked % len(order)],
                          "nonconsecutive sector or wrong firing order")
                    s = row["fill_states"]
                    source = fills[s]
                    check(s <= row["start_states"] < row["end_states"]
                          and all(source[x] == row[x] for x in
                                  ("raw", "source", "source_states", "source_writer")),
                          "sector relabelled or paired with a future fill")
                    omega = row["start_rpm"] * math.pi / 30
                    w1 = row["end_rpm"] * math.pi / 30
                    accessory = min(cap, watts / omega)
                    dyno = load * min(1, row["start_rpm"] / rpm) if curve else load
                    close(row["accessory_nm"], accessory, "accessory torque")
                    close(row["dyno_nm"], dyno, "brake demand")
                    close(row["load_nm"], dyno + accessory, "sector resistance")
                    close(row["accessory_j"], accessory * theta, "accessory work")
                    close(row["dyno_j"], dyno * theta, "dyno work")
                    close(row["load_j"], (dyno + accessory) * theta, "resistance")
                    close(0.5 * inertia * (w1*w1 - omega*omega),
                          row["brake_j"] - row["load_j"], "sector energy")
                    air = source["raw"] * 0.45359237 / config["counts_per_lb"]
                    close(row["air_kg"], air, "selected air")
                    mass += air
                    work += row["accessory_j"]
                    dyno_work += row["dyno_j"]
                    brake_work += row["brake_j"]
                    capped += int(accessory == cap)
                    reused += int(prev_fill == s)
                    prev_fill = s
                    checked += 1
                    if observer is not None:
                        observer("sector", row.copy())
                check(r["completed"] == checked, "sector count mismatch")
            close(r["air_kg"], mass, "completed cylinder air")
            travel = math.radians(r["angle_deg"]) - checked * theta
            check(-1e-8 <= travel <= theta + 1e-8, "unexpected partial sector")
            sector = r.get("sector")
            check(sector is not None or abs(travel) < 1e-8, "unattributed rotation")
            for component, total in (("accessory", work), ("dyno", dyno_work),
                                     ("brake", brake_work)):
                nm = sector[component + "_nm"] if sector else 0.0
                close(r[component + "_j"], total + travel * nm, component + " total")
            if end != "sample_limit":
                break
            if r["status"] != "running":
                end = "terminal_shaft"
                break
    if observer is not None:
        observer("endpoint", r.copy())
    return dict(strategy=key, feedback=feedback, seed_rpm=rpm, target=target,
                load_nm=load, curve=curve, inertia=inertia, watts=watts, cap_nm=cap,
                requested=samples, accepted=len(fills), sources=dict(sources), end=end,
                status=r["status"], feedback_seen=active, completed=r.get("completed", 0),
                stale_after_states=r.get("stale_after_states"),
                checked=checked, reused=reused, capped=capped,
                air_kg=mass, complete_accessory_j=work, shaft_rpm=r.get("rpm"),
                accessory_j=r.get("accessory_j"), dyno_j=r.get("dyno_j"),
                max_residual_j=peak_balance_error, instructions=b.instructions)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("key", choices=ENGINES)
    cli.add_argument("image", type=Path)
    cli.add_argument("--fixed", dest="feedback", action="store_false")
    cli.add_argument("--curve", action="store_true")
    for name, default in [("rpm", None), ("target", None), ("load", None),
                          ("samples", None), ("watts", 1200), ("cap", 20)]:
        cli.add_argument("--" + name, type=int, default=default)
    cli.add_argument("--inertia", type=float, default=1.0)
    print(json.dumps(run(**vars(cli.parse_args())), indent=2))
