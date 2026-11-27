#!/usr/bin/env python3
"""RUTH full build R2: the ledger entries whose role is open, split into the four research groups.

Usage: python3 -I r2_partition.py <ledger.toml> [A|B|C|D]
An entry is open when its text says an input or role is untraced ("untraced", "not traced",
"role is not"). Groups, in this order (the first that applies):
  D  transmission: the entry's name or note mentions the transmission
  A  fuel and air: group "fuel" or "air"
  B  spark: group "spark"
  C  the rest: group "sensor" or none (I/O, monitors, outputs)
Prints "<kind>.<id>  <addr>  <name>" per entry, or the counts with no group given.
"""
import re
import sys


def entries(text):
    for block in re.split(r"\n(?=\[)", text):
        m = re.match(r"\[(table|function|axis|scalar)\.([^\]]+)\]", block)
        if m and re.search(r"not traced|untraced|role is not", block, re.I):
            yield m.group(1), m.group(2), block


def field(block, key):
    m = re.search(r"^" + key + r'\s*=\s*"([^"]*)"', block, re.M)
    return m.group(1) if m else ""


def group(block):
    name, note, g = field(block, "name"), field(block, "note"), field(block, "group")
    if re.search(r"transmission", name + " " + note, re.I):
        return "D"
    if g in ("fuel", "air"):
        return "A"
    if g == "spark":
        return "B"
    return "C"


def main():
    text = open(sys.argv[1], encoding="utf-8").read()
    want = sys.argv[2] if len(sys.argv) > 2 else None
    counts = {}
    for kind, ident, block in entries(text):
        g = group(block)
        counts[g] = counts.get(g, 0) + 1
        if want == g:
            print(f"{kind}.{ident}  {field(block, 'addr')}  {field(block, 'name')}")
    if want is None:
        print(dict(sorted(counts.items())))


main()
