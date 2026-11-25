"""Check the emissions-test data in this folder.

usage: python3 -I check.py [folder]          (python 3.11 or later, standard library only)

What it checks:
  1. standards.toml and inservice.toml parse, and keep to the emulator's TOML subset (src/toml.rs):
     no arrays of tables, no multi-line or literal strings, no bare dates, no dotted keys,
     single-line inline tables.
  2. Every row carries label = FACT, INFERENCE or UNKNOWN and a src whose keys are in [sources]
     (each source has an https URL).
  3. Every trace CSV: a '#' header, the column line time_s,speed_<unit>, 1 Hz from t = 0, no
     negative speed, its data rows equal to [trace.*].rows_sha256 (any edit fails until the hash
     is updated); its duration, distance and speeds against the published figures in
     [trace.*].published. A figure with `known` is a documented difference, pinned to the value
     the file gives.
  4. Phases inside the trace, WLTC phase checksums (the sum of the samples with from_s < t <= to_s,
     the first phase including t = 0), and built_from identities (the FTP drive = UDDS 0-1369 then
     0-505; the NEDC = 4 x ECE-15 + EUDC; the pre-2000 NEDC = 40 s idle + the NEDC).
  5. Every reference resolves: procedures to traces, tolerances, gear rules and parts; limits and
     bins to procedures; in-service tiers, flows and tables to tests and files.
Exit status 1 on any failure. Distances are trapezoidal integrals of the 1 Hz samples (equal to the
rectangular sum here, since every trace starts and ends at zero).
"""
import csv
import hashlib
import math
import os
import re
import sys
import tomllib

HERE = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
MI = 1.609344  # km per international mile
LABELS = {"FACT", "INFERENCE", "UNKNOWN"}
fails = []
known = 0
checked = 0


def fail(msg):
    fails.append(msg)
    print("FAIL", msg)


# ------------------------------------------------------------------------------------------------
# 1. TOML subset
# ------------------------------------------------------------------------------------------------
def strip_strings(line):
    out, i, in_s = [], 0, False
    while i < len(line):
        c = line[i]
        if in_s:
            if c == "\\":
                i += 2
                continue
            if c == '"':
                in_s = False
            i += 1
            continue
        if c == '"':
            in_s = True
            i += 1
            continue
        if c == "#":
            break
        out.append(c)
        i += 1
    return "".join(out)


def lint_subset(path):
    for n, raw in enumerate(open(path, encoding="utf-8"), 1):
        if '"""' in raw or "'''" in raw:
            fail(f"{os.path.basename(path)}:{n}: multi-line string")
        line = strip_strings(raw)
        s = line.strip()
        if s.startswith("[["):
            fail(f"{os.path.basename(path)}:{n}: array of tables")
        if re.match(r"^[A-Za-z0-9_-]+\.[A-Za-z0-9_.-]+\s*=", s):
            fail(f"{os.path.basename(path)}:{n}: dotted key")
        if re.search(r"[=,\[{]\s*'", line):
            fail(f"{os.path.basename(path)}:{n}: literal string")
        if re.search(r"[=,\[{]\s*\d{4}-\d{2}", line):
            fail(f"{os.path.basename(path)}:{n}: bare date")
        if re.search(r"[=,\[{]\s*[+-]?0[xob]", line):
            fail(f"{os.path.basename(path)}:{n}: non-decimal number")
        if line.count("{") != line.count("}"):
            fail(f"{os.path.basename(path)}:{n}: inline table over more than one line")


def load(name):
    path = os.path.join(HERE, name)
    lint_subset(path)
    with open(path, "rb") as f:
        return tomllib.load(f)


std = load("standards.toml")
ins = load("inservice.toml")


# ------------------------------------------------------------------------------------------------
# 2. Labels and sources
# ------------------------------------------------------------------------------------------------
def check_sources(doc, name):
    for k, v in doc.get("sources", {}).items():
        if not isinstance(v, dict) or not str(v.get("url", "")).startswith("https://") or not v.get("title"):
            fail(f"{name} [sources] {k}: needs title and an https url")


def walk_labels(node, where, sources, need):
    """Every dict with a label has a valid one and a resolvable src; `need` dicts must have both."""
    if isinstance(node, dict):
        if need and ("label" not in node or "src" not in node):
            fail(f"{where}: missing label or src")
        if "label" in node:
            if node["label"] not in LABELS:
                fail(f"{where}: label {node['label']!r}")
            if "src" in node:
                for key in str(node["src"]).split("; "):
                    if key not in sources:
                        fail(f"{where}: src key {key!r} not in [sources]")
            elif node["label"] != "UNKNOWN":
                fail(f"{where}: a {node['label']} row with no src")
        for k in ("durability_label", "date_label", "class_label"):
            if k in node and node[k] not in LABELS:
                fail(f"{where}: {k} {node[k]!r}")
        for k, v in node.items():
            walk_labels(v, f"{where}.{k}", sources, False)
    elif isinstance(node, list):
        for i, v in enumerate(node):
            walk_labels(v, f"{where}[{i}]", sources, False)


check_sources(std, "standards.toml")
check_sources(ins, "inservice.toml")
for sect in ("trace", "tolerance", "gears", "procedure", "limit", "tier2_bin"):
    for k, v in std.get(sect, {}).items():
        walk_labels(v, f"standards.toml [{sect}.{k}]", std["sources"], True)
for sect in ("test", "tier", "flow", "table"):
    for k, v in ins.get(sect, {}).items():
        walk_labels(v, f"inservice.toml [{sect}.{k}]", ins["sources"], True)
        # each step of a test is labelled too
        for i, st in enumerate(v.get("steps", [])):
            if "label" not in st:
                fail(f"inservice.toml [{sect}.{k}] step {i}: no label")


# ------------------------------------------------------------------------------------------------
# 3-4. Traces
# ------------------------------------------------------------------------------------------------
def read_trace(path, unit):
    with open(path, encoding="utf-8") as f:
        lines = f.read().splitlines()
    hdr = [l for l in lines if l.startswith("#")]
    body = [l for l in lines if l and not l.startswith("#")]
    if not hdr or not lines[0].startswith("#"):
        fail(f"{os.path.basename(path)}: no '#' header")
    if not any("source:" in h for h in hdr) or not any("licence:" in h for h in hdr) or not any("published:" in h for h in hdr):
        fail(f"{os.path.basename(path)}: header lacks source, licence or published lines")
    if body[0] != f"time_s,speed_{unit}":
        fail(f"{os.path.basename(path)}: column line {body[0]!r}")
    pts = []
    for row in csv.reader(body[1:]):
        pts.append((int(row[0]), float(row[1])))
    digest = hashlib.sha256("".join(l + "\n" for l in body[1:]).encode()).hexdigest()
    for i, (t, v) in enumerate(pts):
        if t != i:
            fail(f"{os.path.basename(path)}: t = {t} at row {i} (not 1 Hz from 0)")
            break
        if v < 0 or not math.isfinite(v):
            fail(f"{os.path.basename(path)}: speed {v} at t = {t}")
    return [v for _, v in pts], digest


def stats(unit, v):
    kmh = [x * MI if unit == "mph" else x for x in v]
    dist = sum((kmh[i] + kmh[i - 1]) / 2 for i in range(1, len(kmh))) / 3600
    dur = len(v) - 1
    vmax = max(v)
    return {"dur_s": dur, "dist_km": dist, "dist_mi": dist / MI,
            "vavg_kmh": dist / dur * 3600, "vavg_mph": dist / MI / dur * 3600,
            "vmax_kmh": vmax if unit == "kmh" else vmax * MI, "vmax_mph": vmax if unit == "mph" else vmax / MI,
            "checksum": round(sum(v), 1)}


traces = {}
for tid, t in std["trace"].items():
    path = os.path.join(HERE, t["file"])
    if t["file"] != tid + ".csv" or not os.path.exists(path):
        fail(f"[trace.{tid}]: file {t['file']!r} missing or misnamed")
        continue
    v, digest = read_trace(path, t["unit"])
    traces[tid] = v
    checked += 1
    if digest != t.get("rows_sha256"):
        fail(f"[trace.{tid}]: data rows differ from rows_sha256 (a changed trace: re-check it, then update the hash)")
    s = stats(t["unit"], v)
    print("%-24s %4d s  %8.4f km (%7.4f mi)  vmax %5.1f %s" % (tid, s["dur_s"], s["dist_km"], s["dist_mi"],
          s["vmax_kmh"] if t["unit"] == "kmh" else s["vmax_mph"], t["unit"]))
    for p in t.get("published", []):
        checked += 1
        got = s[p["q"]]
        ok = abs(got - p["v"]) <= p["tol"] + 1e-9
        tag = "OK"
        if "known" in p:
            if ok:
                tag = "FAIL"  # a documented difference that has gone away: update the data
            else:
                tag = "KNOWN" if abs(got - p["known"]) <= 0.0005 * max(1.0, abs(p["known"])) else "FAIL"
        elif not ok:
            tag = "FAIL"
        known += tag == "KNOWN"
        line = f"    {tag:5} {p['q']:9} published {p['v']:<9g} (+/-{p['tol']:g}) file {got:<10.4f} [{p['src']}: {p['text']}]"
        print(line)
        if tag == "FAIL":
            fail(f"[trace.{tid}] {p['q']}: published {p['v']}, file {got:.4f}" + (f", pinned {p['known']}" if "known" in p else ""))
    for ph in t.get("phases", []):
        if not (0 <= ph["from_s"] < ph["to_s"] <= len(v) - 1):
            fail(f"[trace.{tid}] phase {ph['name']}: {ph['from_s']}..{ph['to_s']} outside 0..{len(v) - 1}")
        if "checksum" in ph:
            lo = ph["from_s"] if ph["from_s"] == 0 else ph["from_s"] + 1
            got = round(sum(v[lo:ph["to_s"] + 1]), 1)
            checked += 1
            if abs(got - ph["checksum"]) > 1e-6:
                fail(f"[trace.{tid}] phase {ph['name']} checksum {got} != {ph['checksum']}")
            else:
                print(f"    OK    checksum  {ph['name']:10} {got}")

for tid, t in std["trace"].items():
    if "built_from" not in t or tid not in traces:
        continue
    out = []
    for piece in t["built_from"]:
        if "idle_s" in piece:
            seg = [0.0] * (piece["idle_s"] + 1)
        else:
            src = traces.get(piece["trace"])
            if src is None:
                fail(f"[trace.{tid}] built_from {piece['trace']!r} unknown")
                break
            a, b = piece.get("from_s", 0), piece.get("to_s", len(src) - 1)
            seg = src[a:b + 1] * 1
            seg = (seg[:-1] * (piece.get("repeat", 1) - 1) + seg) if piece.get("repeat", 1) > 1 else seg
        if out:
            if out[-1] != seg[0]:
                fail(f"[trace.{tid}] built_from joint {out[-1]} != {seg[0]}")
            out += seg[1:]
        else:
            out = list(seg)
    checked += 1
    if out == traces[tid]:
        print(f"    OK    {tid} = {' + '.join(p.get('trace', 'idle %d s' % p.get('idle_s', 0)) + (' x%d' % p['repeat'] if 'repeat' in p else '') for p in t['built_from'])}")
    else:
        fail(f"[trace.{tid}] differs from its built_from pieces ({len(out)} vs {len(traces[tid])} samples)")


# ------------------------------------------------------------------------------------------------
# 5. References
# ------------------------------------------------------------------------------------------------
TR, TOL, GEARS, PROC = std["trace"], std["tolerance"], std["gears"], std["procedure"]


def need(ref, table, where):
    for r in str(ref).split("; "):
        if r not in table:
            fail(f"{where}: {r!r} not found")


def in_trace(tid, a, b, where):
    if tid not in TR:
        fail(f"{where}: trace {tid!r} not found")
    elif tid in traces and not (0 <= a < b <= len(traces[tid]) - 1):
        fail(f"{where}: {a}..{b} outside trace {tid}")


for gid, g in GEARS.items():
    for k in ("trace",):
        if k in g:
            need(g[k], TR, f"[gears.{gid}]")
    for t in g.get("traces", []):
        need(t, TR, f"[gears.{gid}]")
    if g["rule"] == "table":
        ops, end = g["ops"], 0
        for o in ops:
            if o["from_s"] != end or o["to_s"] <= o["from_s"]:
                fail(f"[gears.{gid}] op {o} does not follow {end}")
            end = o["to_s"]
        if g["trace"] in traces and end != len(traces[g["trace"]]) - 1:
            fail(f"[gears.{gid}] ops end at {end}, trace at {len(traces[g['trace']]) - 1}")
    for s in g.get("shifts", []):
        if g["trace"] in traces and not (0 <= s["t_s"] <= len(traces[g["trace"]]) - 1):
            fail(f"[gears.{gid}] shift at {s['t_s']} s outside the trace")

for pid, p in PROC.items():
    w = f"[procedure.{pid}]"
    for part in p.get("parts", []):
        need(part, PROC, w)
    for k, table in (("tolerance", TOL), ("gears_manual", GEARS), ("gears_auto", GEARS)):
        if k in p:
            need(p[k], table, w)
    if "low_power_trace" in p:
        need(p["low_power_trace"], TR, w)
    for cls, tid in p.get("class_traces", {}).items():
        need(tid, TR, w + f" class {cls}")
    for leg in p.get("legs", []):
        if "trace" in leg and leg["trace"] != "class":
            in_trace(leg["trace"], leg["from_s"], leg["to_s"], w + " leg")
    for ph in p.get("phases", []):
        if "trace" in ph:
            in_trace(ph["trace"], ph["from_s"], ph["to_s"], w + f" phase {ph['name']}")
        else:
            for tid in p.get("class_traces", {}).values():
                in_trace(tid, ph["from_s"], ph["to_s"], w + f" phase {ph['name']}")
    if "legs" not in p and "parts" not in p:
        fail(f"{w}: neither legs nor parts")

DATE = re.compile(r"^\d{4}(-\d{2}-\d{2})?$")
for sect in ("limit", "tier2_bin"):
    for lid, r in std.get(sect, {}).items():
        w = f"[{sect}.{lid}]"
        if r["procedure"] != "unknown":
            need(r["procedure"], PROC, w)
        elif r["label"] != "UNKNOWN":
            fail(f"{w}: procedure unknown but label {r['label']}")
        if "units" not in r:
            fail(f"{w}: no units")
        for k in ("date_from", "date_all", "date_to"):
            if k in r and not DATE.match(str(r[k])):
                fail(f"{w}: {k} {r[k]!r}")

TEST, TIER, TABLE = ins["test"], ins["tier"], ins["table"]
for tid, t in TEST.items():
    w = f"inservice.toml [test.{tid}]"
    for st in t.get("steps", []):
        if "trace" in st:
            need(st["trace"], TR, w)
        if "gears_manual" in st:
            need(st["gears_manual"], GEARS, w)
        if "tolerance" in st:
            need(st["tolerance"], TOL, w)
    for k in ("specific_limits", "examples"):
        if k in t:
            need(t[k], TABLE, w)
    for s in t.get("standards", []):
        need(s, TABLE, w)
for k, t in TIER.items():
    need(t["test"], TEST, f"inservice.toml [tier.{k}]")
    for d in ("date_from", "date_to"):
        if d in t and not DATE.match(str(t[d])):
            fail(f"inservice.toml [tier.{k}]: {d} {t[d]!r}")
for k, f in ins["flow"].items():
    for r in f["rules"]:
        for t in r.get("tests", []):
            need(t, TEST, f"inservice.toml [flow.{k}]")
        if "tiers" in r:
            need(r["tiers"], TIER, f"inservice.toml [flow.{k}]")
for k, t in TABLE.items():
    path = os.path.join(HERE, t["file"])
    if not os.path.exists(path):
        fail(f"inservice.toml [table.{k}]: {t['file']} missing")
        continue
    with open(path, encoding="utf-8") as fh:
        rows = [l for l in fh.read().splitlines() if l and not l.startswith("#")]
    cols = rows[0].split(",")
    for key in t["key"]:
        if key not in cols:
            fail(f"inservice.toml [table.{k}]: key column {key!r} not in {t['file']}")
    if any(len(r.split(",")) != len(cols) for r in rows[1:] if '"' not in r):
        fail(f"inservice.toml [table.{k}]: ragged rows in {t['file']}")
    checked += 1
    print(f"    OK    table {k}: {t['file']} {len(rows) - 1} rows")

# Every CSV in the folder is named by a trace or a table.
named = {t["file"] for t in TR.values()} | {t["file"] for t in TABLE.values()}
for f in sorted(os.listdir(HERE)):
    if f.endswith(".csv") and f not in named:
        fail(f"{f}: not named by any [trace.*] or [table.*]")

print(f"checked {checked}; failures {len(fails)}; known differences {known}")
sys.exit(1 if fails else 0)
