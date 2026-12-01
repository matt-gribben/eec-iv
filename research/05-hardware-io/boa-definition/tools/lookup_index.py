#!/usr/bin/env python3
"""Index the lookups no entry defines: call sites, the aligned ANY1 and A9L code, the axes.

usage: lookup_index.py DETAILS.json UNION.json ALIGN_DIR > index.tsv

DETAILS.json from details_dump.py, UNION.json from sweep_union.py --json (for the gated rows),
ALIGN_DIR holding a9l_1gaa.ann (align_a9l.py) and any1_1gaa.ann (align2.py). One line per
lookup: address, kind, layout, the call sites (return addresses), the ANY1 address and the A9L
address and comment aligned with the call instruction, and for tables the normalisers `axis`
names for rows and columns. Proposals only: what the code at the 1GAA call site does decides.
"""
import json
import re
import sys

det = json.load(open(sys.argv[1]))
uni = json.load(open(sys.argv[2]))
ad = sys.argv[3]


def load_ann(path, tag):
    m = {}
    for l in open(path):
        a = int(l[:4], 16)
        i = l.find(tag)
        m[a] = l[i + len(tag):].strip() if i >= 0 else ''
    return m


a9l = load_ann(ad + '/a9l_1gaa.ann', '; A9L ')
any1 = {}
for l in open(ad + '/any1_1gaa.ann'):
    a = int(l[:4], 16)
    mm = re.search(r'; A ([0-9a-f]{4})', l)
    any1[a] = mm.group(1) if mm else ''


def near(m, a, back=12):
    """The annotation of the instruction at or just before a (a call is 2-3 bytes before its return)."""
    for k in range(a - 1, a - back, -1):
        if k in m:
            return '%04x:%s' % (k, m[k])
    return ''


rows = []
for addr, x in det.items():
    l = x['lookup']
    kind = x['kind']
    lay = ('%dc %dr' % (l.get('cols', 0), l.get('rows_seen', 0))) if kind == 'table' else (
        ('word' if l.get('word') else 'byte') + (' xs' if l.get('x_signed') else '') + (' ys' if l.get('y_signed') else ''))
    rets = l.get('returns', [])
    ax = ''
    if x.get('axis'):
        ax = ' | '.join('%s:%s%s' % (a['axis'][0], a.get('normaliser'), '?' if a.get('ambiguous') else '') for a in x['axis']['axes'])
    rows.append((int(addr, 16), addr, kind, lay, ','.join(rets),
                 ' / '.join(near(any1, int(r, 16)) for r in rets[:2]),
                 ' / '.join(near(a9l, int(r, 16)) for r in rets[:2]), ax, x['condition']))
for g in uni['gated']:
    r = g['row']
    sites = r.get('call_sites') or []
    rows.append((int(r['addr'], 16) if r.get('addr') else 0, r.get('addr') or '?', r['kind'] + ' GATED', str(r.get('dims') or ''),
                 ','.join(sites), ' / '.join(near(any1, int(s, 16) + 3) for s in sites[:2]),
                 ' / '.join(near(a9l, int(s, 16) + 3) for s in sites[:2]), '', 'gated'))
for r in sorted(rows):
    print('\t'.join(str(v) for v in r[1:]))
