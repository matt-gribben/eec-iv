#!/usr/bin/env python3
"""Check that research/09-calibrations/strategy-catalog.tsv parses with a consistent column count.

Reads the written file, not gen.py's rows. Lines starting with '#' are the header comment. The file is
split on tabs only: cells contain quote characters, so a csv reader with default quoting would misparse it.

Run from the repo root:  python3 research/09-calibrations/tools/strategy-catalog/check_tsv.py
"""
import os
import re
import sys

LABELS = {"FACT", "INFERENCE", "UNKNOWN", "CONFLICT"}
HERE = os.path.dirname(os.path.abspath(__file__))
TSV = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "..", "..", "strategy-catalog.tsv")

with open(TSV, encoding="utf-8") as fh:
    lines = [ln.rstrip("\n") for ln in fh if not ln.startswith("#")]
assert lines and all(ln.strip() for ln in lines), "blank line in the table"

header = lines[0].split("\t")
rows = [ln.split("\t") for ln in lines[1:]]
ncol = len(header)
bad = [(i + 2, len(r)) for i, r in enumerate(rows) if len(r) != ncol]
assert not bad, f"rows with a column count other than {ncol} (table line, count): {bad}"
assert len(set(header)) == ncol, "duplicate column names"
assert header[:2] == ["key", "family"] and header[-1] == "sources", header

keys = [r[0] for r in rows]
assert len(keys) == 67, len(keys)
assert len(set(keys)) == len(keys), "duplicate keys"
fam = [r[1] for r in rows]
assert fam.count("EEC-IV") == 53 and fam.count("EEC-V") == 14, (fam.count("EEC-IV"), fam.count("EEC-V"))
for r in rows:
    k, f = r[0], r[1]
    assert re.fullmatch(r"v3-[0-9a-f]{16}", k) if f == "EEC-IV" else k.startswith("eecv-"), k

label_cols = [i for i, c in enumerate(header) if c.endswith("_label")]
for i in label_cols:
    assert header[i - 1] == header[i][:-6] or header[i - 2] == header[i][:-6], header[i]
for r in rows:
    for i in label_cols:
        assert r[i] in LABELS, (r[0], header[i], r[i])
        assert r[i - 1 if header[i - 1] == header[i][:-6] else i - 2].strip(), (r[0], header[i])

img = header.index("images")
n4 = sum(len(r[img].split("; ")) for r in rows if r[1] == "EEC-IV")
n5 = sum(len(r[img].split("; ")) for r in rows if r[1] == "EEC-V")
assert (n4, n5) == (113, 51), (n4, n5)

print(f"ok: {len(rows)} rows x {ncol} columns, {len(label_cols)} label columns, images {n4} EEC-IV + {n5} EEC-V")
