#!/usr/bin/env python3
"""Import the strategy catalogue rows (data.py) into the strategy ledgers, once.

Writes, under research/09-calibrations/:
  - <NAME>/ledger.toml, a stub ledger, for every EEC-IV key except GUFB;
  - the description block ([sources], [application.all], [features], [catalogue]) into
    GUFB/ledger.toml, between the BEGIN and END marker comments, leaving the rest of the file as it was;
  - <NAME>/group.toml for every EEC-V group: since EEC-V V3c an intermediate form only, which
    eecv_ledgers.py beside this file turns into <NAME>/ledger.toml (one per strategy key) with
    the keys and signatures of the 8065 walk (emulator/examples/eecv_identities.rs).
Format: emulator/docs/plans/ledger-format.md section 14. After the import the ledgers are the source of
the catalogue (gen.py reads them); data.py is read by nothing else. An existing file or GUFB block is
left alone unless --force is given.

Run from the repo root:  python3 research/09-calibrations/tools/strategy-catalog/import.py . [--force]
"""
import collections
import os
import re
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from data import EEC4, EEC5, F, U, I, X, C  # noqa: E402
from sources import SRC, citation  # noqa: E402
from codes import is_catch  # noqa: E402

REPO = sys.argv[1]
FORCE = "--force" in sys.argv[2:]
CAL = os.path.join(REPO, "research/09-calibrations")
PUB = os.path.join(CAL, "roms/public")
GOLDEN = os.path.join(REPO, "emulator/tests/data/identity-golden.tsv")
TAG_RE = re.compile(r"\[([A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*)\]")
GUFB_KEY = "v3-2c550ab8f545f046"
BEGIN = "# BEGIN strategy description (ledger-format.md section 14; imported from the strategy catalogue)"
END = "# END strategy description"

# ------------------------------------------------------------------ inputs
def lines_of(path):
    """(1-based file line, columns) of every data line."""
    out = []
    with open(path) as f:
        for n, line in enumerate(f, 1):
            if line.startswith("#") or not line.strip():
                continue
            out.append((n, line.rstrip("\n").split("\t")))
    return out

# The rows below work on each image's catalogue path from before the move beside the ledgers
# (eec-iv/<collection>/...; member ids and catch codes come from it). roms/MOVED.tsv maps it to
# today's path (relative to research/09-calibrations/), whose part after the folder is the member's
# image (ledger-format.md section 4.2).
NEW = {}
with open(os.path.join(CAL, "roms/MOVED.tsv")) as f:
    for line in f.read().splitlines()[1:]:
        old, new, _ = line.split("\t")
        NEW[old[len("public/"):]] = new
OLD = {new: old for old, new in NEW.items()}

def old_of(p):
    """Catalogue path p as it was before the move (images that did not move keep theirs)."""
    return OLD.get(p, p.removeprefix("roms/public/"))

def image_of(p):
    """The member image written for catalogue path p: relative to the ledger's folder."""
    return NEW[p].split("/", 1)[1]

gold = [(n, [old_of(r[0])] + r[1:]) for n, r in lines_of(GOLDEN)]
cat = lines_of(os.path.join(PUB, "catalog.tsv"))
cat_hdr, cat = cat[0][1], [(n, [r[0], old_of(r[1])] + r[2:]) for n, r in cat[1:]]
catd = {r[1]: (n, r) for n, r in cat}
by_key = collections.OrderedDict()
for n, (p, scheme, strat, calib, verdict, fp) in gold:
    assert scheme == "3"
    by_key.setdefault("v3-" + strat, []).append((n, p, calib, fp))
assert len(gold) == 113 and len(by_key) == 53
eecv_paths = [r[1] for _, r in cat if r[0] == "eec-v"]
assert len(eecv_paths) == 39

# ------------------------------------------------------------------ rows, completed as gen.py did
def short(p):
    return p.split("/", 2)[2] if p.startswith("eec-iv/eecanalyzer/") else p.split("/", 1)[1]

def cks_summary(paths):
    res = collections.OrderedDict()
    for p in paths:
        v = catd[p][1][4]
        m = re.search(r"cksum-OK (\S+)@(\S+)", v)
        k = f"{m.group(1)} @{m.group(2)}" if m else ("not found; no FF FA stub / vector rule fails" if "NO-STUB" in v else "not found")
        res.setdefault(k, []).append(short(p))
    parts = []
    for k, ps in res.items():
        if k.startswith("not found"):
            parts.append(f"table {k} in {', '.join(ps)}")
        else:
            parts.append(f"{k} sums to zero in {len(ps)} of {len(paths)}")
    return "; ".join(parts)

def size_summary(paths):
    c = collections.Counter(int(catd[p][1][2]) for p in paths)
    def kb(n):
        return f"{n // 1024} KB" + (f"+{n % 1024} B" if n % 1024 else "")
    return ", ".join(f"{kb(n)}" + (f" x{k}" if len(c) > 1 else "") for n, k in sorted(c.items()))

rows = []
for r in EEC4:
    paths = [p for _, p, _, _ in by_key[r["key"]]]
    r["family"] = "EEC-IV"
    r["images"] = paths
    r.setdefault("processor", F("8061", X, "GOLD", "EMU"))
    r.setdefault("banks", F(f"1 ({size_summary(paths)} image)", X, "CAT", "T"))
    if "checksum" not in r:
        extra = ""
        if r["key"] == GUFB_KEY:
            extra = "; kvitek/A9L.BIN word sum 8D90, 2 bytes differ from the other A9L copies at 0x72C3"
        r["checksum"] = F(cks_summary(paths) + extra, X, "CAT", "RD")
    r.setdefault("pats", F("UNKNOWN: no VID block in the image and no PATS routine identified", U, "SCAN"))
    r.setdefault("engine_code", F(U, U, "MS", "MC", "CT"))
    r.setdefault("valves", F(U, U, "MS", "MC", "CT"))
    rows.append(r)
used = set()
for r in EEC5:
    paths = [p for p in eecv_paths if r["match"](p)]
    assert paths, r["key"]
    used.update(paths)
    r["family"] = "EEC-V"
    r["images"] = paths
    r.setdefault("processor", F("8065", X, "EV", "CAT"))
    r.setdefault("pats", F("UNKNOWN: VID block present; no PATS byte identified for 112 KB images", U, "SCAN", "EV"))
    r.setdefault("engine_code", F(U, U, "MS", "MC", "CT"))
    r.setdefault("valves", F(U, U, "MS", "CT"))
    rows.append(r)
assert used == set(eecv_paths)
for n, r in enumerate(rows, 1):
    r["row"] = n

# Where each catalogue field goes in a ledger (section 14).
APP = [("vehicle", "vehicle"), ("years", "years"), ("market", "market"), ("engine_code", "engine_code"),
       ("displacement_l", "displacement"), ("valves", "valves"), ("aspiration", "aspiration"), ("transmission", "transmission")]
FEAT = [("processor", "processor"), ("banks", "banks"), ("checksum", "checksum"), ("box_code", "box_code"),
        ("cylinders", "cylinders"), ("ignition", "ignition"), ("fuel_metering", "fuel_metering"), ("dcl", "dcl"),
        ("duce", "duce"), ("pats", "pats")]
CATF = ["strategy_name", "catch_codes", "emulator_support"]
# GUFB's application also links to the engine definition its build file pairs it with (section 14.5).
GUFB_ENGINE = F("ford-302-ho-1989", I, "BLD")

# ------------------------------------------------------------------ TOML writing
def q(s):
    out = []
    for ch in s:
        if ch == "\\":
            out.append("\\\\")
        elif ch == '"':
            out.append('\\"')
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\t":
            out.append("\\t")
        elif ord(ch) < 0x20:
            out.append(f"\\u{ord(ch):04X}")
        else:
            out.append(ch)
    return '"' + "".join(out) + '"'

def src_of(ids):
    return ", ".join("S-" + i for i in ids)

def fact(cell):
    v, l, t = cell
    parts = []
    if l != U:  # an UNKNOWN fact has no v; its cell text goes in note
        parts.append(f"v = {q(v)}")
    parts.append(f"label = {q(l)}")
    parts.append(f"src = {q(src_of(t))}")
    if l == U and v != "UNKNOWN":
        parts.append(f"note = {q(v)}")
    return "{ " + ", ".join(parts) + " }"

def array(items, indent="  "):
    if not items:
        return "[]"
    return "[\n" + "".join(f"{indent}{q(x)},\n" for x in items) + "]"

def used_ids(r):
    ids = []
    def add(i):
        if i not in ids:
            ids.append(i)
    for f in ([a for a, _ in APP] + [a for a, _ in FEAT] + CATF):
        v, l, t = r[f]
        for i in t + TAG_RE.findall(v):
            add(i)
    for txt in r.get("notes", []) + [r.get("census", ""), r.get("extra", "")]:
        for i in TAG_RE.findall(txt):
            add(i)
    if r["key"] == GUFB_KEY:
        for i in GUFB_ENGINE[2]:
            add(i)
    if r["family"] == "EEC-V":  # cited by the group's identity and member src
        add("EVC")
        add("ROM")
    for i in ids:
        assert i in SRC, (r["key"], i)
    return ids

def description(r, w):
    """The [sources], [application.all], [features] and [catalogue] lines of row r."""
    w("[sources]")
    for i in used_ids(r):
        w(f"{'S-' + i} = {q(citation(i))}")
    w("")
    w("[application.all]")
    w(f"summary = {q(r['vs'])}")
    for f, k in APP:
        w(f"{k} = {fact(r[f])}")
    if r["key"] == GUFB_KEY:
        w(f"engine = {fact(GUFB_ENGINE)}")
    w("")
    w("[features]")
    for f, k in FEAT:
        w(f"{k} = {fact(r[f])}")
    w("")
    w("[catalogue]")
    w(f"family = {q(r['family'])}")
    w(f"row = {r['row']}")
    w(f"section = {q(r['sec'])}")
    for f in CATF:
        w(f"{f} = {fact(r[f])}")
    if r.get("census"):
        w(f"census = {q(r['census'])}")
    if r.get("notes"):
        w(f"notes = {array(r['notes'])}")
    if r.get("extra"):
        lines = r["extra"].strip("\n").split("\n")
        w(f"per_catch = {array(lines)}")

# ------------------------------------------------------------------ names
def name_short(r):
    return re.split(r" \(| \[| \||;", r["strategy_name"][0])[0]

shorts = collections.Counter(name_short(r) for r in EEC4)
# A name cell that describes a changed copy of a strategy ("AHACB (HOG0) with patched code", "GUFB
# with patched code (...)") does not name the copy, whatever its label (section 14.7, rule 2).
CHANGED_COPY = re.compile(r"\b(patched|changed|different) code\b")

def plain_name(r):
    """The short name when the cell is FACT, the short name is letters and digits only and the cell
    does not describe a changed copy; else None."""
    s, (v, label, _) = name_short(r), r["strategy_name"]
    if label == X and re.fullmatch(r"[A-Za-z0-9]+", s) and not CHANGED_COPY.search(v):
        return s
    return None

def folder(r):
    """Section 14.7: the plain name when it is unique; name-<8 hex> when shared; else 8 hex."""
    s, hex8 = plain_name(r), r["key"][3:11]
    if s is None:
        return hex8
    return s if shorts[s] == 1 else f"{s}-{hex8}"

def short_name(r):
    """The plain name (CBAZ0 for both CBAZ0 keys); else None."""
    return plain_name(r)

def member_id(path, full=False):
    """<collection>-<file stem>, lowercased, other characters as '-'; with every folder when full."""
    parts = path.split("/")
    stem = re.sub(r"\.(bin|BIN)$", "", parts[-1])
    name = "-".join(parts[1:-1] + [stem]) if full else f"{parts[1]}-{stem}"
    return re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")

def member_ids(paths):
    """Member ids; the folders are added to ids two images would share (DC/DE.bin, LUX0/DE.BIN)."""
    short_ids = [member_id(p) for p in paths]
    ids = [member_id(p, full=short_ids.count(i) > 1) for p, i in zip(paths, short_ids)]
    assert len(set(ids)) == len(ids), ids
    return ids

def catch_of(path, r):
    """The file name up to its first '.', when codes.is_catch allows it under the row's catch_codes
    cell; else None."""
    c = path.split("/")[-1].split(".")[0]
    return c if is_catch(c, r["catch_codes"][0]) else None

def ranges(ns):
    out, start, prev = [], None, None
    for n in ns:
        if start is None:
            start = prev = n
        elif n == prev + 1:
            prev = n
        else:
            out.append(f"{start}" if start == prev else f"{start}-{prev}")
            start = prev = n
    out.append(f"{start}" if start == prev else f"{start}-{prev}")
    return ", ".join(out)

HEADER = """schema = "ledger/1"

# Strategy ledger for {name}: {vs}.
# A stub ledger (emulator/docs/plans/ledger-format.md section 14.7): identity, members, vehicles and
# ECU features, and no capability. Imported on 2026-11-21 from the strategy catalogue by
# tools/strategy-catalog/import.py; edit this file, then regenerate the catalogue with
# tools/strategy-catalog/gen.py.
"""

GROUP_HEADER = """schema = "ledger/1"

# EEC-V group {name}: {vs}.
# An interim file (emulator/docs/plans/ledger-format.md section 14.8) that the loader holds apart
# from the ledgers and never matches to an image, until EEC-V V3 gives 8065 code an identity key.
# Imported on 2026-11-21 from the strategy catalogue by tools/strategy-catalog/import.py; edit this
# file, then regenerate the catalogue with tools/strategy-catalog/gen.py.
"""

def write(path, text):
    if os.path.exists(path) and not FORCE:
        print("kept", os.path.relpath(path, REPO))
        return
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as fh:
        fh.write(text)
    print("wrote", os.path.relpath(path, REPO))

def stub(r):
    name = folder(r)
    members = by_key[r["key"]]
    ids = member_ids([p for _, p, _, _ in members])
    ref = members[0]
    ref_catch = catch_of(ref[1], r)
    out = []
    w = out.append
    w(HEADER.format(name=name, vs=r["vs"]).rstrip("\n"))
    w("")
    w("[identity]")
    w(f"key        = {q(r['key'])}")
    w(f"strategy   = {q(name)}")
    w(f"short_name = {q(short_name(r) or ref_catch or name)}")
    w(f"reference  = {q(ids[0])}")
    w('label      = "FACT"')
    w(f"src        = {q('emulator/tests/data/identity-golden.tsv rows ' + ranges([n for n, _, _, _ in members]))}")
    w("")
    for mid, (n, p, calib, fp) in zip(ids, members):
        cn, crow = catd[p]
        catch = catch_of(p, r)
        w(f"[members.{mid}]")
        if catch:
            w(f"catch              = {q(catch)}")
        w(f"image              = {q(image_of(p))}")
        w(f"size               = {int(crow[2])}")
        w(f"sha256             = {q(crow[3])}")
        w(f"calibration        = {q(calib)}")
        w(f"fingerprint        = {q(fp)}")
        w("definition_checked = false")
        w('label              = "FACT"')
        if catch:
            w('field_labels       = { catch = "INFERENCE" }')
        src = f"identity-golden.tsv row {n}; roms/public/catalog.tsv row {cn} (size, sha256)"
        if catch:
            src += "; catch code from the file name"
        w(f"src                = {q(src)}")
        w("")
    description(r, w)
    w("")
    w("[profile]")
    w("capabilities = []")
    return name, "\n".join(out) + "\n"

def group(r):
    name = r["key"][len("eecv-"):]
    assert re.fullmatch(r"[A-Za-z0-9]+", name)
    out = []
    w = out.append
    w(GROUP_HEADER.format(name=name, vs=r["vs"]).rstrip("\n"))
    w("")
    w("[identity]")
    w(f"group      = {q(r['key'])}")
    w(f"strategy   = {q(name)}")
    w(f"short_name = {q(name)}")
    # The grouping is the census's (FACT); the name is the catalogue's strategy_name, so the identity
    # takes that cell's label (NGICA: INFERENCE). Section 14.8.
    name_label = r["strategy_name"][1]
    assert name_label in (X, I), (r["key"], name_label)
    w(f"label      = {q(name_label)}")
    w(f"src        = {q('images grouped by the EEC-V census, S-EVC (emulator/docs/plans/evidence/eec-v/scan-all.txt); the name from the VID text, S-ROM, as [catalogue] strategy_name gives it')}")
    w("")
    ids = member_ids(r["images"])
    for mid, p in zip(ids, r["images"]):
        cn, crow = catd[p]
        catch = catch_of(p, r)
        w(f"[members.{mid}]")
        if catch:
            w(f"catch  = {q(catch)}")
        w(f"image  = {q(image_of(p))}")
        w(f"size   = {int(crow[2])}")
        w(f"sha256 = {q(crow[3])}")
        w('label  = "FACT"')
        if catch:
            w('field_labels = { catch = "INFERENCE" }')
        src = f"roms/public/catalog.tsv row {cn} (size, sha256); in the group by the census, S-EVC"
        if catch:
            src += "; catch code from the file name"
        w(f"src    = {q(src)}")
        w("")
    description(r, w)
    return name, "\n".join(out) + "\n"

def gufb_block(r):
    out = []
    description(r, out.append)
    return BEGIN + "\n\n" + "\n".join(out) + "\n\n" + END + "\n"

names = set()
for r in rows:
    if r["key"] == GUFB_KEY:
        names.add("GUFB")
        path = os.path.join(CAL, "GUFB/ledger.toml")
        text = open(path).read()
        block = gufb_block(r)
        if BEGIN in text:
            if not FORCE:
                print("kept", os.path.relpath(path, REPO))
                continue
            a, b = text.index(BEGIN), text.index(END) + len(END) + 1
            text = text[:a] + block + text[b:]
        else:
            anchor = "# ---------------------------------------------------------------------------------------- axes"
            assert text.count(anchor) == 1
            text = text.replace(anchor, block + "\n" + anchor)
        with open(path, "w") as fh:
            fh.write(text)
        print("wrote", os.path.relpath(path, REPO))
        continue
    if r["family"] == "EEC-IV":
        name, text = stub(r)
        fname = "ledger.toml"
    else:
        name, text = group(r)
        fname = "group.toml"
    assert name not in names, name
    names.add(name)
    write(os.path.join(CAL, name, fname), text)
assert len(names) == 61
