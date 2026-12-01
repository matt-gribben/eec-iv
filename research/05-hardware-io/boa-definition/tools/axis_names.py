#!/usr/bin/env python3
"""List the axis names and curve input names of ledgers that the UI glossary does not define.

usage: axis_names.py GLOSSARY.rs LEDGER.toml...
"""
import re
import sys

g = open(sys.argv[1]).read()
have = set(re.findall(r'\("(?:axis|sig|readout)\.([^"]+)"', g))
for p in sys.argv[2:]:
    s = open(p).read()
    names = set()
    for m in re.finditer(r'^\[axis\.\w+\]\n(.*?)(?=^\[|\Z)', s, re.M | re.S):
        names.add(re.search(r'^name\s*=\s*"(.*)"', m.group(1), re.M).group(1))
    names |= set(re.findall(r'^x_name\s*=\s*"(.*)"', s, re.M))
    print(p, sorted(n for n in names if n not in have))
