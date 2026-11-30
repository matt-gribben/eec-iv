#!/usr/bin/env python3
"""Port a ledger's entries to an aligned image: move each `addr`, re-read each `reference`.

usage: port_ledger.py A_ledger.toml B.bin ADDRS.tsv > B_draft.toml

ADDRS.tsv has one line per entry, `kind.id<TAB>B address`, from `port_map.py` checked by hand
(a line `kind.id<TAB>-` drops the entry). The output is A's ledger text with each listed entry's
`addr` set to B's address and its `reference` read from B's bytes (scalars as signed values when
`signed`, functions as raw pairs down to the X terminator, the ledger format's rule). Everything
else (names, scales, sources) is A's text and must be rewritten for B before the file is used as
B's ledger: this is a scaffold for the first runs, not evidence.
"""
import re
import sys

text = open(sys.argv[1]).read()
img = open(sys.argv[2], 'rb').read()
addrs = {}
for l in open(sys.argv[3]):
    l = l.strip()
    if not l or l.startswith('#'):
        continue
    k, v = l.split('\t')
    addrs[k] = v


def rd(a, w, s):
    o = a - 0x2000
    v = img[o] if w == 'byte' else img[o] | img[o + 1] << 8
    bits = 8 if w == 'byte' else 16
    if s and v >= 1 << (bits - 1):
        v -= 1 << bits
    return v


def fn(a, w, xs):
    st = 1 if w == 'byte' else 2
    out, p = [], a
    end = 0 if not xs else (0x80 if st == 1 else 0x8000)
    while True:
        x, y = rd(p, w, False), rd(p + st, w, False)
        out.append('[%d, %d]' % (x, y))
        p += 2 * st
        if x == end or len(out) > 80:
            break
    return '[' + ', '.join(out) + ']'


out, cur, body = [], None, []


def flush():
    global body
    if cur is None:
        out.extend(body)
        body = []
        return
    key = '%s.%s' % cur
    if key in addrs and addrs[key] == '-':
        body = []
        return
    joined = '\n'.join(body)
    if key in addrs:
        new = int(addrs[key], 16)
        joined = re.sub(r'(?m)^(addr\s*=\s*)"0x[0-9A-Fa-f]+"', lambda m: '%s"0x%04X"' % (m.group(1), new), joined)
        w = re.search(r'(?m)^width\s*=\s*"(\w+)"', joined)
        sg = re.search(r'(?m)^signed\s*=\s*(\w+)', joined)
        xs = re.search(r'(?m)^x_signed\s*=\s*(\w+)', joined)
        cnt = re.search(r'(?m)^count\s*=\s*(\d+)', joined)
        if cur[0] == 'scalar' and w and re.search(r'(?m)^reference', joined):
            width = w.group(1)
            signed = bool(sg and sg.group(1) == 'true')
            n = int(cnt.group(1)) if cnt else 1
            st = 1 if width == 'byte' else 2
            vals = [rd(new + i * st, width, signed) for i in range(n)]
            ref = str(vals[0]) if n == 1 else '[' + ', '.join(map(str, vals)) + ']'
            joined = re.sub(r'(?m)^(reference\s*=\s*).*$', lambda m: m.group(1) + ref, joined)
        if cur[0] == 'function' and w:
            ref = fn(new, w.group(1), bool(xs and xs.group(1) == 'true'))
            joined = re.sub(r'(?m)^(reference\s*=\s*).*$', lambda m: m.group(1) + ref, joined)
    out.append(joined)
    body = []


for line in text.split('\n'):
    m = re.match(r'^\[(table|function|scalar|ram|axis|relation)\.(\w+)\]', line)
    if m or re.match(r'^\[', line):
        flush()
        cur = (m.group(1), m.group(2)) if m else None
    body.append(line)
flush()
print('\n'.join(out))
