#!/usr/bin/env python3
"""Pair fixed-input dyno runs. Report aggregate differences, not firmware data."""

from argparse import ArgumentParser
import json
import math
from pathlib import Path
import runpy


api = runpy.run_path(str(Path(__file__).with_name("run-dyno.py")))


def collect(key, image, watts, **args):
    series = {"publication": [], "sector": [], "endpoint": []}
    result = api["run"](key, image, feedback=False, watts=watts,
                        observer=lambda role, row: series[role].append(row), **args)
    if result["end"] != "sample_limit" or result["status"] != "running":
        raise ValueError("comparison needs two complete running endpoints")
    return result, series["publication"], series["sector"], series["endpoint"][0]


def compare(key, image, watts=1200, **args):
    if watts <= 0:
        raise ValueError("the loaded case needs positive demand")
    a, f0, s0, r0 = collect(key, image, 0, **args)
    b, f1, s1, r1 = collect(key, image, watts, **args)
    if f0 != f1 or a["instructions"] != b["instructions"]:
        raise ValueError("the fixed-wave firmware publications are not identical")
    if not s0 or not s1 or r0["origin_states"] != r1["origin_states"]:
        raise ValueError("no comparable rotation")
    publications = {f["states"]: i for i, f in enumerate(f0, 1)}
    diff = [x["number"] for x, y in zip(s0, s1) if x["fill_states"] != y["fill_states"]]
    mass = [x["number"] for x, y in zip(s0, s1) if x["raw"] != y["raw"]]
    result = dict(strategy=key, same_publications=len(f0), matched_sectors=min(len(s0), len(s1)),
                  completed=[len(s0), len(s1)], different_selections=len(diff),
                  different_masses=len(mass), first_mass_change=mass[0] if mass else None,
                  rpm=[r0["rpm"], r1["rpm"]])
    if mass:
        i = mass[0] - 1
        result["first_mass_publications"] = [publications[x[i]["fill_states"]] for x in (s0, s1)]
        result["first_mass_sources"] = [x[i]["source"] for x in (s0, s1)]
        newer = max(x[i]["fill_states"] for x in (s0, s1))
        result["start_minus_newer_states"] = [x[i]["start_states"] - newer for x in (s0, s1)]
    delta = {k: r1[k] - r0[k] for k in ("kinetic_j", "brake_j", "dyno_j", "accessory_j", "air_kg")}
    api["close"](delta["kinetic_j"], delta["brake_j"] - delta["dyno_j"] - delta["accessory_j"],
                 "paired energy")
    api["close"](delta["kinetic_j"], 0.5 * a["inertia"] * (math.pi / 30) ** 2
                 * (r1["rpm"] ** 2 - r0["rpm"] ** 2), "paired speed")
    result["loaded_minus_control"] = delta
    return result


if __name__ == "__main__":
    cli = ArgumentParser(description=__doc__)
    cli.add_argument("key", choices=api["ENGINES"])
    cli.add_argument("image", type=Path)
    for name in ("rpm", "target", "samples", "load"):
        cli.add_argument("--" + name, type=int)
    cli.add_argument("--curve", action="store_true")
    cli.add_argument("--watts", type=int, default=1200)
    cli.add_argument("--cap", type=int, default=20)
    cli.add_argument("--inertia", type=float, default=1.0)
    print(json.dumps(compare(**vars(cli.parse_args())), indent=2))
