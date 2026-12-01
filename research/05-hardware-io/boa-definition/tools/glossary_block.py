#!/usr/bin/env python3
"""Add the package glossary lines (NAME<TAB>TEXT) to emulator/ui/src/glossary.rs as one block.

usage: glossary_block.py GLOSSARY.rs FILE.glossary.tsv...

Names the glossary already defines (`axis.NAME` or `sig.NAME`) are skipped; the rest go, sorted,
in one commented block after the axis entries, as `("axis.NAME", "TEXT")`.
"""
import re
import sys

path = sys.argv[1]
src = open(path).read()
have = set(re.findall(r'\("((?:axis|sig|readout)\.[^"]+)"', src))
new = {}
for f in sys.argv[2:]:
    for l in open(f):
        l = l.rstrip('\n')
        if not l.strip() or '\t' not in l:
            continue
        name, text = l.split('\t', 1)
        name = name.strip()
        if any(k + '.' + name in have for k in ('axis', 'sig', 'readout')) or name in new:
            continue
        new[name] = text.strip().replace('"', '\\"')
if not new:
    print('nothing to add')
    sys.exit(0)
block = ['    // The axes of the BOA strategies\' complete definitions (GTAS4, 7af4e252): each named for',
         '    // what the code feeds the table or curve (research/05-hardware-io/boa-definition/fragments/).']
for name in sorted(new):
    block.append('    ("axis.%s", "%s"),' % (name, new[name]))
anchor = '    ("axis.Atmr1",'
i = src.index(anchor)
j = src.index('\n', i) + 1
src = src[:j] + '\n'.join(block) + '\n' + src[j:]
open(path, 'w').write(src)
print('added', len(new), ':', ', '.join(sorted(new)))
