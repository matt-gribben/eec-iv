#!/usr/bin/env python3
"""Check fragments' screen texts against the UI copy rules and the definition of done.

usage: lint_fragment.py FRAGMENT.toml...

The keys the UI shows (name, unit, used_when, x_name, x_unit, y_unit; an axis's name and unit)
must hold no address, register, run or strategy name, and none of the copy lint's banned words
(emulator/ui/src/copy_lint.rs); names must not be placeholders. Prints each breach.
"""
import re
import sys

SHOWN = ('name', 'unit', 'used_when', 'x_name', 'x_unit', 'y_unit')
BANNED = ['—', '–', '…', '...', '(s)', 'docs/', '.md', 'Cmd-', '(Cmd', 'A/F']
WORDS = ['yet', 'todo', 'planned', 'not supported', 'not known', 'assumed', 'research', 'engine simulator', 'module',
         'not modelled', 'not modeled', 'no model', 'unmodelled', 'unmodeled']
BAD = [re.compile(r'\b0x[0-9A-Fa-f]+\b'), re.compile(r'\b[0-9A-F]{4}\b'), re.compile(r'\bR[0-9a-f]{2}\b'),
       re.compile(r'\b(A9L|ANY1|1GAA|BABY|GTAS4?|GUFB|EXIT|ABAR0)\b'), re.compile(r'\bfn ?[0-9A-F]', re.I),
       re.compile(r'\b(Unidentified|Unknown|Input at|Table \d|Curve \d)\b', re.I)]
n = 0
for f in sys.argv[1:]:
    cur = None
    for i, l in enumerate(open(f), 1):
        m = re.match(r'^\[(\w+)\.(\w+)\]', l)
        if m:
            cur = '%s.%s' % (m.group(1), m.group(2))
            continue
        m = re.match(r'^(\w+)\s*=\s*"(.*)"\s*$', l)
        if not m or m.group(1) not in SHOWN:
            continue
        k, v = m.group(1), m.group(2)
        why = [b for b in BANNED if b in v]
        why += [w for w in WORDS if re.search(r'(?<![\w])%s(?![\w])' % re.escape(w), v.lower())]
        why += [p.pattern for p in BAD if p.search(v)]
        if why:
            n += 1
            print('%s:%d %s %s = %r: %s' % (f.split('/')[-1], i, cur, k, v, why))
print(n, 'breaches')
