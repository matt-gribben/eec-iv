#!/usr/bin/env python3
"""Separate a first-cylinder pumping-work check from later shaft sensitivity."""

from argparse import ArgumentParser
import json
import math
from pathlib import Path
import runpy
import tomllib


pair = runpy.run_path(str(Path(__file__).with_name("compare-demand.py")))
api = pair["api"]


def evaluate(key, image, **settings):
    name = api["ENGINES"][key]
    file = api["EMU"] / "definitions/engines" / (name + ".toml")
    geometry = tomllib.loads(file.read_text())["geometry"]
    check, close = api["check"], api["close"]
    check(all(geometry[k]["unit"] == "mm" for k in ("bore", "stroke")), "expected millimetres")
    volume = math.pi / 4 * geometry["bore"]["v"] ** 2 * geometry["stroke"]["v"] * 1e-9
    control, fills, sectors, endpoint = pair["collect"](key, image, 1200, **settings)
    check(bool(sectors), "no first cylinder")
    first = sectors[0]
    report = {}
    variants = {
        "exhaust_up": {"exhaust_pa": 5000},
        "intake_down": {"manifold_pa": -5000},
        "common_up": {"manifold_pa": 5000, "exhaust_pa": 5000},
        "cool_charge": {"fresh_k": -15},
        "warm_charge": {"fresh_k": 15},
        "cool_wall": {"wall_k": -25},
        "warm_wall": {"wall_k": 25},
    }
    for label, delta in variants.items():
        experiment, updates, events, end = pair["collect"](key, image, 1200, boundary=delta, **settings)
        check(fills == updates and experiment["instructions"] == control["instructions"],
              "boundary experiment changed the fixed-input controller")
        check(events and all(first[k] == events[0][k] for k in
              ("cylinder", "start_rpm", "start_states", "fill_states", "raw", "source", "air_kg")),
              "first cylinder not comparable")
        change = events[0]["brake_j"] - first["brake_j"]
        if "exhaust_pa" in delta or "manifold_pa" in delta:
            close(change, volume * (delta.get("manifold_pa", 0) - delta.get("exhaust_pa", 0)),
                  "pumping work per swept cylinder")
        if label == "common_up":
            check(events == sectors and end == endpoint, "common pressure shift changed projection")
        if label == "exhaust_up":
            same_drop = events, end
        if label == "intake_down":
            check((events, end) == same_drop, "equal pressure differences changed the projection")
        report[label] = dict(first_brake_delta_j=change, rpm_delta=end["rpm"] - endpoint["rpm"],
                             completed=len(events), different_mass=sum(
                                 a["raw"] != b["raw"] for a, b in zip(events, sectors)))
    return dict(strategy=key, same_publications=len(fills), swept_cm3=volume * 1e6,
                control_sectors=len(sectors), control_rpm=endpoint["rpm"], results=report)


if __name__ == "__main__":
    cli = ArgumentParser(description=__doc__)
    cli.add_argument("key", choices=api["ENGINES"])
    cli.add_argument("image", type=Path)
    for name in ("rpm", "target", "samples", "load"):
        cli.add_argument("--" + name, type=int)
    cli.add_argument("--curve", action="store_true")
    cli.add_argument("--inertia", type=float, default=1.0)
    print(json.dumps(evaluate(**vars(cli.parse_args())), indent=2))
