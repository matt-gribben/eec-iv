#!/usr/bin/env python3
"""Merge package fragments into a ledger: each entry after the last entry of its kind.

usage: merge_fragments.py LEDGER.toml OUT.toml FRAGMENT.toml... [--report]

- Entries are `[kind.id]` blocks (axis, table, function, scalar, flag, ram); a fragment's text
  before its first entry is dropped.
- RAM entries naming the same address (and bit) as an earlier one, in the ledger or a fragment
  already merged, are dropped, and every `"ram.<dropped id>"` string in the merged entries is
  rewritten to the kept id; the dropped ids are reported.
- An id already used by an entry of the same kind is renamed `<id>_2` (reported).
- Two entries of the definition kinds at one address are reported, not resolved.
Writes OUT; the input ledger is not changed.
"""
import re
import sys
from collections import OrderedDict

KINDS = ['axis', 'table', 'function', 'scalar', 'flag', 'ram']
HDR = re.compile(r'^\[(axis|table|function|scalar|flag|ram|relation)\.([A-Za-z0-9_]+)\]\s*$')


def entries(text):
    out, cur = [], None
    for l in text.split('\n'):
        m = HDR.match(l)
        if m:
            cur = [m.group(1), m.group(2), [l]]
            out.append(cur)
        elif l.startswith('[') and not l.startswith('[['):
            cur = None
        elif cur is not None:
            cur[2].append(l)
    for e in out:
        while e[2] and (not e[2][-1].strip() or e[2][-1].startswith('# ---')):
            e[2].pop()
    return out


def key(e, k):
    for l in e[2]:
        m = re.match(r'^%s\s*=\s*(.*)$' % k, l)
        if m:
            return m.group(1).strip().strip('"')
    return None


def addr_of(e):
    a = key(e, 'addr')
    if a is None:
        return None
    b = key(e, 'bit')
    return (int(a, 16), int(b) if b is not None and b.isdigit() else None)


ledger_path, out_path = sys.argv[1], sys.argv[2]
frags = [a for a in sys.argv[3:] if not a.startswith('--')]
text = open(ledger_path).read()
existing = entries(text)
ids = {(e[0], e[1]) for e in existing}
ram_at = {}
for e in existing:
    if e[0] == 'ram' and addr_of(e):
        ram_at.setdefault(addr_of(e), e[1])
def_at = {}
for e in existing:
    if e[0] in ('table', 'function', 'scalar', 'flag') and addr_of(e):
        def_at.setdefault((e[0] if e[0] != 'flag' else 'flag%s' % addr_of(e)[1], addr_of(e)[0]), e[1])

new = OrderedDict((k, []) for k in KINDS)
renames, dropped, clashes = {}, [], []
for f in frags:
    for e in entries(open(f).read()):
        kind, eid, lines = e
        if kind == 'relation':
            clashes.append('%s: relation.%s not merged (by hand)' % (f, eid))
            continue
        if kind == 'ram' and addr_of(e) in ram_at:
            keep = ram_at[addr_of(e)]
            renames['ram.' + eid] = 'ram.' + keep
            dropped.append('%s: ram.%s (0x%04X) -> ram.%s' % (f.split('/')[-1], eid, addr_of(e)[0], keep))
            continue
        if (kind, eid) in ids:
            nid = eid + '_2'
            while (kind, nid) in ids:
                nid += '_'
            renames['%s.%s' % (kind, eid)] = '%s.%s' % (kind, nid)
            clashes.append('%s: %s.%s renamed %s' % (f.split('/')[-1], kind, eid, nid))
            lines[0] = '[%s.%s]' % (kind, nid)
            eid = nid
        ids.add((kind, eid))
        if kind == 'ram' and addr_of(e):
            ram_at[addr_of(e)] = eid
        if kind in ('table', 'function', 'scalar', 'flag') and addr_of(e):
            k = (kind if kind != 'flag' else 'flag%s' % addr_of(e)[1], addr_of(e)[0])
            if k in def_at:
                clashes.append('%s: %s.%s at 0x%04X as %s' % (f.split('/')[-1], kind, eid, addr_of(e)[0], def_at[k]))
            def_at.setdefault(k, eid)
        new[kind].append(lines)


def rewrite(lines):
    s = '\n'.join(lines)
    for a, b in renames.items():
        s = re.sub(r'(?<![A-Za-z0-9_.])%s(?![A-Za-z0-9_])' % re.escape(a), b, s)
    # a short id inside an axis's rows/cols or a relation
    return s


lines = text.split('\n')
for kind in KINDS:
    if not new[kind]:
        continue
    last = None
    for i, l in enumerate(lines):
        m = HDR.match(l)
        if m and m.group(1) == kind:
            last = i
    if last is None:
        # flags go after the scalars, anything else after the ram
        anchor = {'flag': 'scalar'}.get(kind, 'ram')
        for i, l in enumerate(lines):
            m = HDR.match(l)
            if m and m.group(1) == anchor:
                last = i
    j = last + 1
    while j < len(lines) and not lines[j].startswith('[') and not lines[j].startswith('# ---'):
        j += 1
    while j > last + 1 and not lines[j - 1].strip():
        j -= 1
    block = []
    for e in new[kind]:
        block += [''] + rewrite(e).split('\n')
    lines[j:j] = block
merged = '\n'.join(lines)
# references to tables and axes by short id (rows, cols, relation lists) for renamed ids
for a, b in renames.items():
    k, old = a.split('.', 1)
    if k in ('axis', 'table'):
        nk = b.split('.', 1)[1]
        merged = re.sub(r'^((?:rows|cols)\s*=\s*)"%s"' % re.escape(old), r'\1"%s"' % nk, merged, flags=re.M)
open(out_path, 'w').write(merged)
print('merged:', ', '.join('%s %d' % (k, len(v)) for k, v in new.items()))
for x in dropped:
    print('  dedup', x)
for x in clashes:
    print('  CHECK', x)
