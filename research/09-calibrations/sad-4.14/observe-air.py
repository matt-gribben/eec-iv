#!/usr/bin/env python3
"""X3: compare stock reporting and dispatch using only session counters."""

from argparse import ArgumentParser
from pathlib import Path
import json
import subprocess


ROOT = Path(__file__).resolve().parent.parent
# Bank and offset in hex. Use instruction starts, not bytes after ROMBK.
SITES = {
    "CRAJ0": "94AA6 94AB0 94B47 94B76 94BC7 94BCE 94BD2 94C1B 94CE5 94CB8",
    "ODAL1FA": "95CF1 95CFB 95DA7 95DDA 95E2F 95E36 95E3A 959DB 95F38 95F0B",
    "BWAK3N2": "0789A 078A4 07953 07986 079DC 079E2 079E6 07A2D 07AE0 07AB5",
}
FIELDS = "entry report reset_gate reset_timers selector short long normal_or_test mark exit".split()


def observe(key, path, rolling=False):
    plan = json.loads((ROOT / key / "experiment.json").read_text())
    probes = [f"{a[0]}:0x{a[1:]}" for a in SITES[key].split()]
    commands = [dict(plan["load"], path=str(path))]
    if rolling:
        # BWAK removes the startup breakpoint before installing probes.
        commands.extend(plan["stimulus"])
    commands.extend(dict(cmd="break", addr=pc, ignore=10000000) for pc in probes)
    commands.extend([dict(cmd="run", seconds=2), dict(cmd="breakpoints")])
    exe = ROOT.parents[1] / "emulator/target/release/eec-bench"
    result = subprocess.run([exe, "--no-ledgers"], text=True, capture_output=True, check=True,
                            input="".join(json.dumps(q) + "\n" for q in commands), timeout=120)
    rows = [json.loads(x) for x in result.stdout.splitlines()]
    if len(rows) != len(commands) or any(not x["ok"] for x in rows):
        raise ValueError("bench rejected setup or image")
    if rows[0]["edits"] or rows[0]["ledger_state"] != "none":
        raise ValueError("expected clean no-ledger load")
    if any(x.get("illegal") or x.get("watchdog_resets") for x in rows) or rows[-2].get("stop"):
        raise ValueError("execution fault or truncated observation")
    if rolling and key == "BWAK3N2" and rows[2].get("stop", {}).get("addr") != "8:0x6A74":
        raise ValueError("startup event missing")
    counts = {b["addr"]: b["hits"] for b in rows[-1]["breakpoints"]}
    hits = {name: counts[pc] for name, pc in zip(FIELDS, probes, strict=True)}
    if not hits["selector"] or abs(hits["selector"] - hits["short"] - hits["long"]) > 1:
        raise ValueError("selector scope needs review")
    return dict(strategy=key, mode="seeded" if rolling else "reset", hits=hits)


if __name__ == "__main__":
    p = ArgumentParser(description=__doc__)
    p.add_argument("key", choices=SITES)
    p.add_argument("path", type=Path)
    args = p.parse_args()
    for seeded in (False, True):
        print(json.dumps(observe(args.key, args.path, seeded)))
