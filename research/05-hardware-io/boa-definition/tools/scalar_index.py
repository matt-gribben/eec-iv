#!/usr/bin/env python3
"""Index the calibration scalars and flags the code reads that no entry defines, with proposals.

usage: scalar_index.py IMAGE REGIONS_OUT ALIGN_DIR PREFIX > scalars.tsv

IMAGE        the 8061 image (its bytes give each value)
REGIONS_OUT  eec-bench output holding a `regions` response over 0xC000-0xDFFF taken after a drive
             (so recorded lookups count as covered) and a `cal_reads` response
ALIGN_DIR    holds PREFIX.lst (the walked listing), a9l_PREFIX.ann and a9l_PREFIX.map
             (align_a9l.py), any1_PREFIX.ann (align2.py, ANY1 -> this image); A9L's annotated
             listing is emulator/testdata/A9L_lst.txt
One line per calibration read address (0xC000-0xDFFF and the code-area constants) not inside a
ledger entry or a recorded lookup: address, width, signed, bits, the value, the read sites with
their instruction text, the A9L instruction and comment aligned with the first site, and the A9L
calibration address the alignment pairs with it, with that byte's listing comment and section
header. Proposals: the code at the site decides.
"""
import json
import os
import re
import sys

image, regout, ad, pre = sys.argv[1:5]
ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../../..'))
rom = open(image, 'rb').read()
R = [json.loads(l) for l in open(regout) if l.startswith('{')]
regions = [r for r in R if r.get('cmd') == 'regions'][-1]['regions']
cal = [r for r in R if r.get('cmd') == 'cal_reads'][-1]['reads']
covered = []
for g in regions:
    if g['kind'] in ('table', 'curve', 'scalar', 'flag'):
        covered.append((int(g['lo'], 16), int(g['hi'], 16), g['entry'] or g['name']))


def cover(a):
    for lo, hi, e in covered:
        if lo <= a <= hi:
            return e
    return None


lst = {}
for l in open(os.path.join(ad, pre + '.lst')):
    m = re.match(r'^([0-9a-f]{4}): \S+\s+(.*)$', l.rstrip())
    if m:
        lst[int(m.group(1), 16)] = re.sub(r'\s+', ' ', m.group(2))
a9l_site = {}
for l in open(os.path.join(ad, 'a9l_' + pre + '.ann')):
    i = l.find('; A9L ')
    if i >= 0:
        a9l_site[int(l[:4], 16)] = l[i + 6:].strip()
any1_site = {}
for l in open(os.path.join(ad, 'any1_' + pre + '.ann')):
    m = re.search(r'; A ([0-9a-f]{4})', l)
    if m:
        any1_site[int(l[:4], 16)] = m.group(1)
inv = {}
for l in open(os.path.join(ad, 'a9l_' + pre + '.map')):
    m = re.match(r'^([0-9A-F]{4})\s+->\s+(.*)\(n=', l)
    if not m:
        continue
    for t in m.group(2).split(','):
        t = t.strip()
        if re.match(r'^[0-9A-F]{4} x\d+$', t):
            x, n = t.split(' x')
            inv.setdefault(int(x, 16), []).append((m.group(1), int(n)))
a9l_com, a9l_hdr = {}, {}
hdr = ''
for l in open(os.path.join(ROOT, 'emulator/testdata/A9L_lst.txt'), errors='replace'):
    if l.startswith('#'):
        h = l.strip('# \n')
        if h:
            hdr = h[:80]
        continue
    m = re.match(r'^([0-9a-f]{4}): [0-9a-f,]+\s+(word|byte|func|table)\s+(.*)$', l.rstrip())
    if m:
        a = int(m.group(1), 16)
        rest = m.group(3)
        i = rest.find('#')
        a9l_com[a] = (re.sub(r'\s+', ' ', rest[:i]).strip() + ' # ' + rest[i + 1:].strip()) if i >= 0 else re.sub(r'\s+', ' ', rest).strip()
        a9l_hdr[a] = hdr

for r in cal:
    a = int(r['addr'], 16)
    if cover(a):
        continue
    w = 'word' if 'word' in r['widths'] else 'byte'
    if a - 0x2000 + (2 if w == 'word' else 1) > len(rom):
        continue
    v = rom[a - 0x2000] | (rom[a - 0x1FFF] << 8 if w == 'word' else 0)
    sites = [int(s, 16) for s in r['sites']]
    st = '; '.join('%04x %s' % (s, lst.get(s, '?')) for s in sites[:4])
    a9 = ''
    for s in sites:
        if s in a9l_site:
            a9 = '%04x: %s' % (s, a9l_site[s])
            break
    an = ','.join(any1_site[s] for s in sites[:3] if s in any1_site)
    props = []
    for a9a, n in inv.get(a, []):
        ai = int(a9a, 16)
        props.append('A9L %s [%s] %s' % (a9a, a9l_hdr.get(ai, ''), a9l_com.get(ai, '')))
    print('\t'.join(['0x%04X' % a, w, 'signed' if r['signed'] else 'unsigned', str(r.get('bits') or ''),
                     str(v), st, 'ANY1 ' + an if an else '', a9, ' | '.join(props)]))
