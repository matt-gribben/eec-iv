#!/usr/bin/env python3
"""Generate research/09-calibrations/strategy-catalog.{tsv,md} from the strategy ledgers.

The rows come only from the ledgers: research/09-calibrations/<NAME>/ledger.toml (format:
emulator/docs/plans/ledger-format.md section 14). Since EEC-V V3c the EEC-V groups are ledgers too;
a ledger split off a group by its key (<GROUP>-<key8>, no [catalogue]) is joined to its group's row
through its `[identity] aliases = ["eecv-<GROUP>"]`. The source table is sources.py and the closing sections are tail.md, beside this file.
The ledgers were imported from data.py once, by import.py; data.py is not read here.

Run from the repo root:  python3 research/09-calibrations/tools/strategy-catalog/gen.py .
With --check it writes nothing: it exits 1, naming each file, when the committed catalogue differs
from what the ledgers give (tests/ledger_catalogue.rs runs it so).
"""
import os, re, sys, collections, tomllib

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sources import SRC, citation  # noqa: E402
from codes import is_catch  # noqa: E402

REPO = sys.argv[1]
CHECK = "--check" in sys.argv[2:]
CAL = os.path.join(REPO, "research/09-calibrations")
PUB = os.path.join(CAL, "roms/public")
X, I, U, C = "FACT", "INFERENCE", "UNKNOWN", "CONFLICT"
LABELS = {X, I, U, C}

FIELDS = ["strategy_name", "catch_codes", "vehicle", "years", "market", "engine_code", "displacement_l",
          "cylinders", "valves", "aspiration", "fuel_metering", "transmission", "box_code", "processor",
          "banks", "checksum", "ignition", "dcl", "duce", "pats", "emulator_support"]
# Where each column lives in a ledger (ledger-format.md section 14).
WHERE = {f: ("catalogue", f) for f in ("strategy_name", "catch_codes", "emulator_support")}
WHERE.update({f: ("application", f) for f in ("vehicle", "years", "market", "engine_code", "valves", "aspiration", "transmission")})
WHERE["displacement_l"] = ("application", "displacement")
WHERE.update({f: ("features", f) for f in ("cylinders", "fuel_metering", "box_code", "processor", "banks", "checksum", "ignition", "dcl", "duce", "pats")})

REPO_LINK = {k: v[2] for k, v in SRC.items() if v[0] == "repo"}

TAG_RE = re.compile(r"\[([A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*)\]")

# ------------------------------------------------------------------ load repo data
def read_tsv(path):
    rows = []
    with open(path) as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            rows.append(line.rstrip("\n").split("\t"))
    return rows

gold = read_tsv(os.path.join(REPO, "emulator/tests/data/identity-golden.tsv"))
cat = read_tsv(os.path.join(PUB, "catalog.tsv"))
cat_hdr, cat = cat[0], cat[1:]
catd = {r[1]: r for r in cat}
cat_row = {r[1]: i for i, r in enumerate(cat)}

by_key = collections.OrderedDict()
for p, scheme, strat, *_ in gold:
    # Scheme 3 is the 8061's; 4 the 8065's (P3M is 8065 code in the EEC-IV catalogue).
    assert scheme in ("3", "4"), scheme
    by_key.setdefault(f"v{scheme}-" + strat, []).append(p)
assert len(gold) == 117, len(gold)
assert len(by_key) == 57, len(by_key)
eecv_paths = [r[1] for r in cat if r[0] == "eec-v"]
assert len(eecv_paths) == 79
# EEC-V catalog rows that no group ledger lists. None since 2026-11-23: the ledgers cover all 79 EEC-V
# images (the 39 of the 2026-11-20 census, the 12 owner-supplied images catalogued on 2026-11-23 and the
# PYAF2 image downloaded 2026-11-25, the 24 eecanalyzer images imported 2026-11-25 in EEC-V V3e, and the
# owner-supplied EXIT image of 2026-11-30, and the owner-supplied 22CA and 22NA of 2026-12-01).
EECV_UNGROUPED = []
assert set(EECV_UNGROUPED) <= set(eecv_paths)

# ------------------------------------------------------------------ rows, from the ledgers
def cell(f, ledger_path):
    """A Form D fact as the catalogue cell (value, label, [source ids])."""
    assert isinstance(f, dict) and set(f) <= {"v", "label", "src", "note"}, (ledger_path, f)
    l = f["label"]
    v = f["v"] if l != U else f.get("note", "UNKNOWN")
    ids = []
    for tok in f.get("src", "").split(", "):
        if tok:
            assert tok.startswith("S-"), (ledger_path, tok)
            ids.append(tok[2:])
    return (v, l, ids)

rows = []
# EEC-V ledgers with no row of their own, by the group their alias names: [(folder, ledger)].
joined = {}
for name in sorted(os.listdir(CAL)):
    for fname in ("ledger.toml",):
        path = os.path.join(CAL, name, fname)
        if not os.path.isfile(path):
            continue
        with open(path, "rb") as fh:
            led = tomllib.load(fh)
        assert not os.path.isfile(os.path.join(CAL, name, "group.toml")), (name, "group.toml is gone since EEC-V V3c")
        if "catalogue" not in led:
            for a in led["identity"].get("aliases", []):
                if a.startswith("eecv-"):
                    joined.setdefault(a[len("eecv-"):], []).append((name, led))
            continue
        rel = os.path.relpath(path, REPO)
        ident, catl = led["identity"], led["catalogue"]
        apps = list(led.get("application", {}).values())
        assert len(apps) == 1, (rel, "the catalogue shows one application per strategy")
        app, feat = apps[0], led.get("features", {})
        r = {"key": ident["key"], "family": catl["family"], "row": catl["row"], "sec": catl["section"], "vs": app["summary"], "name": name}
        for f, (sec, k) in WHERE.items():
            src = {"catalogue": catl, "application": app, "features": feat}[sec]
            assert k in src, (rel, f)
            r[f] = cell(src[k], rel)
        if "census" in catl:
            r["census"] = catl["census"]
        r["notes"] = catl.get("notes", [])
        if catl.get("per_catch"):
            r["extra"] = "\n" + "\n".join(catl["per_catch"])
        # A member's image is relative to its ledger's folder (ledger-format.md section 4.2); the
        # catalogue names it relative to research/09-calibrations/, in catalog.tsv row order.
        images = [f"{name}/{m['image']}" for m in led["members"].values()]
        assert all(p in cat_row for p in images), (rel, [p for p in images if p not in cat_row])
        images.sort(key=lambda p: cat_row[p])
        # A member's catch code is one the catch_codes cell lists (ledger-format.md section 14.7).
        for mid, m in led["members"].items():
            if "catch" in m:
                assert is_catch(m["catch"], catl["catch_codes"].get("v", "")), (rel, mid, m["catch"], "not a code the catch_codes cell lists")
        assert all(p.startswith(f"{name}/roms/") for p in images), rel
        r["images"] = images
        # Every source the ledger names is cited as the source table gives it.
        ids = {i for f in FIELDS for i in r[f][2] + TAG_RE.findall(r[f][0])}
        ids |= {i for t in r["notes"] + [r.get("census", ""), r.get("extra", "")] for i in TAG_RE.findall(t)}
        cited = led.get("sources", {})
        for i in ids:
            assert ("S-" + i) in cited, (rel, "not in [sources]", i)
        for k, v in cited.items():
            assert k[2:] in SRC and v == citation(k[2:]), (rel, k, v)
        r["ledger"] = rel
        rows.append(r)
# The split EEC-V ledgers' images join their group's row (in catalog.tsv order), and their keys are
# listed after the row's own.
for r in rows:
    for (sub, led) in joined.pop(r["name"], []):
        assert r["family"] == "EEC-V", (sub, "joins an EEC-IV row")
        extra = [f"{sub}/{m['image']}" for m in led["members"].values()]
        assert all(p in cat_row for p in extra), (sub, [p for p in extra if p not in cat_row])
        r["images"] = sorted(r["images"] + extra, key=lambda p: cat_row[p])
        r.setdefault("split_keys", []).append(led["identity"]["key"])
assert not joined, ("aliases naming no EEC-V row", sorted(joined))
rows.sort(key=lambda r: r["row"])
assert [r["row"] for r in rows] == list(range(1, len(rows) + 1)), [r["row"] for r in rows]
EEC4 = [r for r in rows if r["family"] == "EEC-IV"]
EEC5 = [r for r in rows if r["family"] == "EEC-V"]
assert rows == EEC4 + EEC5
assert len(EEC4) == 57 and {r["key"] for r in EEC4} == set(by_key)
for r in EEC4:
    assert r["images"] == by_key[r["key"]], (r["key"], "members differ from identity-golden.tsv")
    for p in r["images"]:
        assert os.path.exists(os.path.join(CAL, p)), p
        assert p in catd, p
assert sorted([p for r in EEC5 for p in r["images"]] + EECV_UNGROUPED) == sorted(eecv_paths)

# ------------------------------------------------------------------ checks
for r in rows:
    for f in FIELDS:
        assert f in r, (r["key"], f)
        v, l, t = r[f]
        assert l in LABELS, (r["key"], f, l)
        assert v.strip(), (r["key"], f)
        assert "\t" not in v and "\n" not in v, (r["key"], f)
        assert t, ("no source", r["key"], f)
        for s in t + TAG_RE.findall(v):
            assert s in SRC, ("undefined source", r["key"], f, s)
        if l == U:
            assert "UNKNOWN" in v, ("UNKNOWN label without UNKNOWN text", r["key"], f, v)
        if l == C:
            assert "|" in v, ("CONFLICT without both sides", r["key"], f, v)
    for n in r.get("notes", []):
        for s in TAG_RE.findall(n):
            assert s in SRC, ("undefined source in note", r["key"], s)

# ------------------------------------------------------------------ TSV
COLS = ["key", "family"]
for f in FIELDS:
    if f == "catch_codes":
        COLS += [f, f + "_label", "images"]
    else:
        COLS += [f, f + "_label"]
COLS.append("sources")

HEADER = """# Strategy catalogue: one row per public strategy. EEC-IV rows are keyed by identity scheme 3 (v3-...),
# 8065 code by scheme 4 (v4-...: P3M among the EEC-IV images, and the EEC-V rows, each the key of the
# group's ledger: the 8065 walk by banks, EEC-V V3b, its call sandbox as after start-up); a group whose
# members give several keys has one ledger per key, and the row lists every member image.
# Generated together with strategy-catalog.md by tools/strategy-catalog/gen.py from the strategy ledgers
# (research/09-calibrations/<NAME>/ledger.toml; edit those, then run:
# python3 research/09-calibrations/tools/strategy-catalog/gen.py .). The md holds the method, the
# per-strategy notes, the conflicts, the targets with no image, and the source table for every source id below.
# Each descriptive column <field> has a <field>_label: FACT (a source or a run states it), INFERENCE
# (reasoned, a search summary, or general knowledge), UNKNOWN (searched, not found) or CONFLICT (sources
# disagree; the cell gives each side as 'A [src] | B [src]'). Multi-valued cells use '; '.
# Columns:
#   key               v3-<16 hex> or, for 8065 code, v4-<16 hex> (EEC-IV: emulator/tests/data/identity-golden.tsv; EEC-V: the group's ledger)
#   family            EEC-IV or EEC-V
#   strategy_name     Ford strategy name (e.g. GUFB, CDAN4)
#   catch_codes       catch (box) codes of the images, normally the file stem
#   images            image paths relative to research/09-calibrations/, joined by '; '
#   vehicle           make and model the strategy is for; per-image differences in the cell
#   years             model years
#   market            country or region
#   engine_code       Ford engine code or engine family
#   displacement_l    litres
#   cylinders         cylinder count
#   valves            valves per cylinder
#   aspiration        naturally aspirated, turbocharged or supercharged
#   fuel_metering     air metering (MAF, speed density, vane, Alpha-N, LPG) and the bench injector pattern
#   transmission      manual or automatic, type where known
#   box_code          Ford 12A650 part number and module (hardware) type; the catch code is in catch_codes
#   processor         8061 or 8065
#   banks             memory banks and image size or file bank order
#   checksum          catalogue checksum result (EEC-IV: range @ table address; EEC-V: whole-bank sum)
#   ignition          TFI (SPOUT) or EDIS (SAW), HSO channel and calibration byte
#   dcl               DCL/CART code: absent, present but off, or on (9600 or 19200 design, Go CART CCR)
#   duce              DUCE (or HLOS) window use
#   pats              immobiliser evidence
#   emulator_support  what eec-emu does with the strategy today
#   sources           <field>=<id>,<id>; ... : source ids per field, defined in strategy-catalog.md
"""

def cell(r, c):
    if c in ("key", "family"):
        return r[c]
    if c == "images":
        return "; ".join(r["images"])
    if c == "sources":
        return "; ".join(f"{f}=" + ",".join(dict.fromkeys(r[f][2] + TAG_RE.findall(r[f][0]))) for f in FIELDS)
    if c.endswith("_label"):
        return r[c[:-6]][1]
    return r[c][0]

tsv_lines = [HEADER.rstrip("\n"), "\t".join(COLS)]
for r in rows:
    vals = [cell(r, c) for c in COLS]
    assert len(vals) == len(COLS)
    for v in vals:
        assert "\t" not in v and "\n" not in v
    tsv_lines.append("\t".join(vals))
tsv = "\n".join(tsv_lines) + "\n"

# ------------------------------------------------------------------ counts
def count(rs, f):
    c = collections.Counter(r[f][1] for r in rs)
    return {l: c.get(l, 0) for l in (X, I, C, U)}

cnt_all = count(rows, "vehicle")
cnt4 = count(rows[:55], "vehicle")
cnt5 = count(rows[55:], "vehicle")

# ------------------------------------------------------------------ MD
here = os.path.join(REPO, "research/09-calibrations")
def link(path, text=None):
    full = os.path.join(REPO, path)
    assert os.path.exists(full), path
    rel = os.path.relpath(full, here)
    return f"[{text or path}]({rel})"

SECTIONS = collections.OrderedDict([
    ("eu", "European EEC-IV: Escort RS Cosworth, Granada, Sierra and Scorpio"),
    ("fox", "Fox-body Mustang 5.0 MAF (GUFB, GUF1, GUFA)"),
    ("sd", "Mustang 5.0 speed density, 1987-88 (DC, LUX0)"),
    ("sn95", "1994-95 CBAZA and CBAZ0"),
    ("tbird", "Thunderbird, Cougar and Mark VIII"),
    ("truck", "F-series, Lightning and other trucks"),
    ("ranger", "Ranger and Explorer"),
    ("i4", "2.3 four-cylinder Mustang, Thunderbird and Merkur"),
    ("falcon", "Australian Falcon EEC-IV (dantob)"),
    ("unk", "Vehicle not identified, and P3M"),
    ("eecv", "EEC-V (8065) groups"),
])

FIELD_NAMES = {
    "strategy_name": "Strategy name", "catch_codes": "Catch codes", "vehicle": "Vehicle", "years": "Years",
    "market": "Market", "engine_code": "Engine code", "displacement_l": "Displacement (L)",
    "cylinders": "Cylinders", "valves": "Valves", "aspiration": "Aspiration", "fuel_metering": "Fuel metering",
    "transmission": "Transmission", "box_code": "Part no. / module", "processor": "Processor", "banks": "Banks",
    "checksum": "Checksum", "ignition": "Ignition", "dcl": "DCL / CART", "duce": "DUCE",
    "pats": "PATS", "emulator_support": "Emulator support",
}

def esc(s):
    return s.replace("|", "\\|")

def name_short(r):
    v = r["strategy_name"][0]
    s = re.split(r" \(| \[| \||;", v)[0]
    if s == "UNKNOWN":
        c = re.split(r" \(|,|;| \[", r["catch_codes"][0])[0].strip("'")
        s = f"UNKNOWN ({c})" if c != "UNKNOWN" else "UNKNOWN (MPON)"
    return s

def sum_ign(r):
    v = r["ignition"][0]
    for k in ("EDIS-4", "EDIS-6", "EDIS-8"):
        if v.startswith(k):
            return k
    if v.startswith("UNKNOWN"):
        return "UNKNOWN"
    if v.startswith("waste-spark"):
        return "waste spark (source)"
    if v.startswith("coil per cylinder"):
        return "coil per cyl. (DTCs)"
    if "vendor text" in v:
        return "EDIS + 36-1 (vendor)"
    if "SAW code present" in v or "SAW path" in v or "type byte" in v or "SAW guard" in v:
        return "SPOUT; SAW off"
    return "TFI"

def sum_dcl(r):
    v = r["dcl"][0]
    if r["dcl"][1] == U:
        return "UNKNOWN"
    if v.startswith("9600"):
        return "9600"
    if v.startswith("19200"):
        return "19200"
    if v.startswith("none"):
        return "none"
    if v.startswith("CART code present, switched off"):
        return "off"
    if v.startswith("on;"):
        return "on (CART mode)"
    if v.startswith("code present"):
        return "code (not run)"
    if v.startswith("'unclear'"):
        return "unclear"
    return "no"

def sum_emu(r):
    v = r["emulator_support"][0]
    if v.startswith("full"):
        return "full"
    if v.startswith("EEC-V V1"):
        return "V1 core"
    if v.startswith("not run"):
        return "not run"
    if v.startswith("loads; the health check fails"):
        return "loads; health check fails"
    if "no 2-D or 1-D table routine found" in v:
        return "load and run (no tables)"
    return "load and run" + (" (2-D only)" if "2-D table discovery only" in v else "")

def sum_cyl(r):
    v, l, _ = r["cylinders"]
    s = re.sub(r"\s*\([^)]*\)", "", v)
    if l == C:
        s = "4 or 8"
    return f"{s} ({l[0] if l != C else 'C'})"

md = []
w = md.append
w("# Strategy catalogue: every public EEC-IV and EEC-V strategy")
w("")
w("**Date:** 2026-11-20, built on main 089278d. **Machine-readable copy:** [strategy-catalog.tsv](./strategy-catalog.tsv) (same rows, same values, same labels).")
w("")
w("This page gives one entry per strategy in the public ROM set: what car it is for, its engine, and what the ECU does (processor, banks, checksum, ignition, DCL, DUCE, PATS), with how far the emulator supports it. The user's own targets, which have no public image, are listed after the strategies.")
w("")
w("## Contents")
w("")
w("1. [Summary counts](#summary-counts)")
w("2. [How it was built](#how-it-was-built)")
w("3. [Summary table](#summary-table)")
w("4. [Strategies, one section each](#strategies)")
w("5. [Targets with no public image](#targets-with-no-public-image)")
w("6. [Conflicts](#conflicts)")
w("7. [Repo files this catalogue overtakes](#repo-files-this-catalogue-overtakes)")
w("8. [Still unknown](#still-unknown)")
w("9. [How the ROM columns were measured](#how-the-rom-columns-were-measured)")
w("10. [Sources](#sources)")
w("")
w("## Summary counts")
w("")
w(f"- **Rows:** {len(rows)}. {len(EEC4)} EEC-IV strategies (scheme-3 keys, scheme 4 for P3M, covering {sum(len(r['images']) for r in EEC4)} images) and {len(EEC5)} EEC-V groups (covering {sum(len(r['images']) for r in EEC5)} images, with {len(EEC5) + sum(len(r.get('split_keys', [])) for r in EEC5)} keys).")
w("- **Vehicle known, by the label of the vehicle column:**")
w("")
w("  | Label | EEC-IV | EEC-V | All |")
w("  |---|---|---|---|")
for l in (X, I, C, U):
    w(f"  | {l} | {cnt4[l]} | {cnt5[l]} | {cnt_all[l]} |")
w(f"  | Total | {len(EEC4)} | {len(EEC5)} | {len(rows)} |")
w("")
w("- FACT means at least one source names the vehicle for this strategy. INFERENCE means the vehicle is reasoned (a patched copy or a file name) or rests on one forum list (0DBF). CONFLICT means sources disagree about the vehicle. UNKNOWN means no source names one.")
w("")
w("## How it was built")
w("")
w("- **Rows.**")
w(f"  - EEC-IV: one row per identity key (scheme 3; scheme 4 for P3M, which is 8065 code) in {link('emulator/tests/data/identity-golden.tsv', 'identity-golden.tsv')} (117 images, 57 keys). The key and image list come from that file; the checksum column comes from {link('research/09-calibrations/roms/public/catalog.tsv', 'catalog.tsv')}.")
w(f"  - EEC-V: since EEC-V V3b 8065 code has its own key (the walk by banks; scheme 4 since 2026-11-29, when its call sandbox began to run as the module does after start-up; {link('research/09-calibrations/strategy-identity.md', 'strategy-identity.md')} §7), and since V3c each group is a ledger with that key; CDAN4's members give 9 keys and CCAQA's 2, so those groups have one ledger per key (the others in `<GROUP>-<key8>` folders, each listed in the group's `MOVED.tsv`), joined here in one row per group. The 52 EEC-V images are grouped as the EEC-V census groups them: the census walk counts in {link('emulator/docs/plans/evidence/eec-v/scan-all.txt', 'scan-all.txt')}, the bank hashes in {link('emulator/docs/plans/evidence/eec-v/survey.txt', 'survey.txt')}, and the VID text in each image. The 39 images of 2026-11-20 give 8 groups: the eecanalyzer and dantob folders, with two splits the ROM shows. 22VA_NGICA2Z has its own code banks and VID name, and the two mercury64 'RZASA' files differ in every bank and name different strategies in their VID. The 12 images catalogued on 2026-11-23 (from pcmhacking, and RUTH from eecforum) add 4 members to NGIC9 and NGICA and 6 groups: ATAFF, CVAF1, JCOL (a tuner's patched CVAF1, its own group because its code banks differ), MPAL6, N9XJ6 and N9XL1. The 12ND image (roms/public/unknown-layout) has no code banks, so the census cannot place it; it is a note under NGIC9. The PYAF2 image added 2026-11-25 (EFIDynoTuning forum, a 2002 Explorer Sport Trac 4.0 SOHC) is a group of one by its bank hashes; it is not in the census yet.")
w("- **Inputs.** Three surveys of 2026-11-20, merged here:")
w("  - the repo and the ROMs (existing research files plus new ROM runs, [SCAN]);")
w("  - the web for EEC-IV (Moates, CoreTuning, xanthefin, OpenEEC, passionford, Falcon lists);")
w("  - the web and ROMs for EEC-V (FS1, Moates, dantob, SPUD, the VID blocks).")
w("  Where the surveys disagreed, the source text decides. Where a later source names a vehicle that an older repo file gives as UNKNOWN, the row uses the source and the older file is listed under [Repo files this catalogue overtakes](#repo-files-this-catalogue-overtakes).")
w("- **Labels.**")
w("  - **FACT:** a source states it (a quoted page, a repo file, the ROM bytes, or a run).")
w("  - **INFERENCE:** reasoned from facts. Also used for a web page seen only as a search summary (the cell or source says 'search summary') and for general knowledge (source GK).")
w("  - **UNKNOWN:** searched and not found. The sources of an UNKNOWN cell are the places searched.")
w("  - **CONFLICT:** sources disagree. The cell gives both sides as 'A [src] | B [src]'.")
w("- **What a label grades.**")
w("  - A label grades the row as a whole. In a row with several images, per-image differences are given in the cell. They make the label CONFLICT only when the sources disagree about the strategy as a whole. Per-image disagreements (WAY1, X2P, LLX4, DDX3, 22AB) are in [Conflicts](#conflicts).")
w("  - `fuel_metering`: the label grades the air-metering claim. The bench injector pattern in the same cell is always FACT for the bench and INFERENCE for the car (see [How the ROM columns were measured](#how-the-rom-columns-were-measured)).")
w("  - `catch_codes`: FACT when a list names the codes under this strategy; INFERENCE when the code is only a file stem. BERTHA, A9L2_220405, LA3_MAF, LA3_SD, 'PE MAF', PE_MAF, KID2 and MPON_200601b3b2 are file names, not catch codes. CBR2.bin's VID matches catch code MRA0, MPON's matches JHM1, and the DDX3 file's VID is DDX4's calibration; these readings are INFERENCE or CONFLICT as the cells say.")
w("- **Sources.** Each cell's sources are in the TSV `sources` column as `field=ID,ID`. Inline tags such as [MC] point to the same ids, which are defined in [Sources](#sources).")
w(f"- **Where the rows live.** Each strategy's row is its strategy ledger, `<NAME>/ledger.toml` beside this page (the EEC-V groups too, since EEC-V V3c), in the format of {link('emulator/docs/plans/ledger-format.md', 'ledger-format.md')} §14: the vehicle columns in `[application.all]`, the ECU columns in `[features]`, and the name, catch codes, emulator support, notes and section in `[catalogue]`. The ledgers are the source. They were imported once from the survey rows (`tools/strategy-catalog/data.py`) by `import.py`, on 2026-11-21.")
w("- **Regenerating.** Both files are written by [tools/strategy-catalog/gen.py](./tools/strategy-catalog/gen.py) from the ledgers, the source table in `sources.py` and the closing sections in `tail.md` beside it. Run `python3 research/09-calibrations/tools/strategy-catalog/gen.py .` from the repo root. It checks that the ledgers hold the 57 keys and 117 EEC-IV images of identity-golden.tsv, that the EEC-V ledgers cover the 79 EEC-V catalog rows (it lists none as ungrouped), that every image path exists, that every cell has a label and at least one defined source, that every ledger cites each source as the source table does, that every member's catch code is one its `catch_codes` cell lists, and that every relative link resolves. With `--check` it writes nothing and fails, naming the file, when the committed TSV or page differs from what the ledgers give; `tests/ledger_catalogue.rs` runs it so. Then `python3 research/09-calibrations/tools/strategy-catalog/check_tsv.py` reads the written TSV back, splitting on tabs only, and checks that every row has the header's 46 columns, that there are 83 unique keys (57 EEC-IV, 26 EEC-V; scheme 3, and scheme 4 for 8065 code), that every label cell is one of the four labels, and that the image lists total 117 and 79.")
w("- **Privacy.** Six EEC-V images carry a VIN or part of one in their VID block (RZASA's MPON, RZAU1's CBR2, MPAL6, JCOL, ATAFF's RUTH and PYAF2's 2L2AAC_PYAF246, whose repo copy has VIN positions 12-17 overwritten with '*'), and two carry a tuner's contact string (MPON and JCOL). Their serial numbers and the contact strings were decoded offline and are not reproduced here; a vehicle cell may quote the first eight VIN characters (the make, model and engine code), which identify no vehicle.")
w("")
w("### Columns that are the same for every EEC-IV row")
w("")
w("- **Processor and banks:** 116 of 117 images are 8061 code in one bank; 115 pass the `eec-run` health check (emulator README, M6, for the 113 of the 2026-11-20 survey; [REG] for the two Sierra images added on 2026-11-25, of which 8BAC fails, see its row, and the two BOA images added on 2026-11-30, which pass). P3M is 8065 code in a 56 KB single-bank image. BE Help gives one bank for 1986-95 single-bank modules ([T] §3).")
w("- **PATS:** no EEC-IV image has a VID block (a strings search for `.HEX*` and 'Copyright Ford' over the 113 of the survey finds nothing, [SCAN]; the two Sierra images added later were not searched), and no PATS routine has been identified. So PATS is UNKNOWN in every EEC-IV row except where a list notes an immobiliser (ANTI, 3DAC). One field report says the 1GAA and BABY cars in it had no PATS ([G1]); that no 1991-93 BOA module had PATS is INFERENCE.")
w("- **Emulator support:**")
w("  - GUFB is the only strategy with the full plant; ANY1 and VET1 (the 4.0 OHV) and T4J1 (CZAW0, the supercharged 3.8) run on their own engine profiles (native EDIS-6), and ANTI (GHAJ0, the Cosworth YB 2.0 turbo) on its own (native EDIS-4); each row says how far.")
w("  - Every other 8061 strategy loads and runs. Generic 2-D table discovery works on all 113 images of the survey and finds no table routine in the two Sierra images. 1-D curve discovery works on 96; it does not work on LA, LA3, LA3_MAF, LA3_SD, LB2, the PE family or aa.bin.")
w("  - The other native EDIS strategies (CZAW0's W4D2, CZAJL) have no plant profile.")
w("  - The A9L-only session commands refuse every other strategy, including the patched A9L2.")
w("")
w("## Summary table")
w("")
w("Labels in brackets: F = FACT, I = INFERENCE, U = UNKNOWN, C = CONFLICT. Ign. = ignition in the ROM; DCL = the design in [DCL].")
w("")
w("| # | Key | Strategy | Images | Vehicle (short) | Veh. label | Cyl. | Ign. | DCL | Emulator |")
w("|---|---|---|---|---|---|---|---|---|---|")
for n, r in enumerate(rows, 1):
    k = r["key"] if r["family"] == "EEC-V" else r["key"][:11]
    w(f"| {n} | [`{k}`](#{r['key'].lower()}) | {esc(name_short(r))} | {len(r['images'])} | {esc(r['vs'])} | {r['vehicle'][1]} | {sum_cyl(r)} | {sum_ign(r)} | {sum_dcl(r)} | {sum_emu(r)} |")
w("")
w("## Strategies")
w("")
for sec, title in SECTIONS.items():
    rs = [r for r in rows if r["sec"] == sec]
    assert rs, sec
    w(f"### {title}")
    w("")
    for r in rs:
        w(f"#### {r['key']}")
        w("")
        w(f"**{esc(name_short(r))}**, {r['family']}, {len(r['images'])} image{'s' if len(r['images']) != 1 else ''}: " +
          ", ".join(f"`{p}`" for p in r["images"]) + ".")
        if r.get("census"):
            w("")
            w(f"Census grouping (FACT, [EVC][ROM]): {r['census']}.")
        w("")
        w("| Field | Value | Label | Sources |")
        w("|---|---|---|---|")
        for f in FIELDS:
            v, l, t = r[f]
            srcs = ", ".join(dict.fromkeys(t + TAG_RE.findall(v)))
            w(f"| {FIELD_NAMES[f]} | {esc(v)} | {l} | {srcs} |")
        if r.get("extra"):
            for line in r["extra"].strip("\n").split("\n"):
                for t in TAG_RE.findall(line):
                    assert t in SRC, ("undefined source in table", r["key"], t)
            w("")
            w("Per catch code:")
            w(r["extra"].rstrip("\n"))
        if r.get("notes"):
            w("")
            for n in r["notes"]:
                w(f"- {n}")
        w("")

with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "tail.md")) as fh:
    tail = fh.read()
for s in TAG_RE.findall(tail):
    assert s in SRC, ("undefined source in tail", s)
w(tail.rstrip("\n"))
w("")
w("## Sources")
w("")
w("Ids used in the TSV `sources` column and in the inline tags. Repo paths are relative to the repo root. Web pages were fetched on 2026-11-20 (the FMW, HT, GA-LPG, FPD, OBDT, WMP and EBM rows on 2026-11-23; the WM97, A24 and WECU rows on 2026-11-24; EFI1, EFI2, EFI3 and OBDT-ST on 2026-11-25) and read as raw text unless the entry says 'search summary'.")
w("")
for kind, title in (("repo", "Repo files"), ("run", "Runs and bytes read for this catalogue"), ("none", "No source"), ("web", "Web")):
    w(f"### {title}")
    w("")
    w("| Id | Source | Where | What it gives |")
    w("|---|---|---|---|")
    for i, (k, t, loc, what) in SRC.items():
        if k != kind:
            continue
        if k == "repo":
            loc = link(loc, loc)
        elif k == "web":
            loc = " ".join(f"<{u}>" if u.startswith("http") else u for u in loc.split(" "))
        w(f"| {i} | {esc(t)} | {esc(loc)} | {esc(what)} |")
    w("")

out = "\n".join(md).rstrip("\n") + "\n"
# links in the tail
for m in re.finditer(r"\]\((\.{1,2}/[^)#]+)", out):
    p = os.path.normpath(os.path.join(here, m.group(1)))
    assert os.path.exists(p) or p.endswith("strategy-catalog.tsv") or "/tools/strategy-catalog/" in p, m.group(1)
BANNED = "load" + "-" + "bearing"  # a term the corpus does not use
for txt in (out, tsv):
    assert BANNED not in txt.lower()

if CHECK:
    stale = []
    for fname, text in (("strategy-catalog.tsv", tsv), ("strategy-catalog.md", out)):
        try:
            with open(os.path.join(CAL, fname)) as fh:
                same = fh.read() == text
        except FileNotFoundError:
            same = False
        if not same:
            stale.append(fname)
    if stale:
        print("not as the ledgers give them: " + ", ".join(stale) + "; run gen.py to regenerate")
        sys.exit(1)
    print("strategy-catalog.tsv and strategy-catalog.md are as the ledgers give them")
    sys.exit(0)

with open(os.path.join(CAL, "strategy-catalog.tsv"), "w") as fh:
    fh.write(tsv)
with open(os.path.join(CAL, "strategy-catalog.md"), "w") as fh:
    fh.write(out)

print("rows", len(rows), "vehicle labels EEC-IV", cnt4, "EEC-V", cnt5, "all", cnt_all)
for f in FIELDS:
    print(f, count(rows, f))
