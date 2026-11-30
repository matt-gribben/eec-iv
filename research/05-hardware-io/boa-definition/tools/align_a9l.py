#!/usr/bin/env python3
"""Align a walked listing of one 8061 image with the annotated A9L listing by instruction shape.

usage: align_a9l.py A9L_lst.txt X.lst OUT_PREFIX BASES

BASES is the image's base registers as reg=value pairs, comma separated (f8=ce4e,fa=d42e,...),
from eec-bench's `program`; the RAM bases R72-R7C are ANY1's and 1GAA's. A copy of
../../edis-native/tools/align.py with the bases as an argument.

Writes OUT_PREFIX.ann (X's listing with the A9L address and comment of each aligned instruction)
and OUT_PREFIX.map (operand correspondences: A9L operand -> X operand, with counts and the
effective addresses of indexed operands). Effective addresses use each image's base registers
(short-indexed offsets are sign-extended, long-indexed ones are not).
"""
import re
import sys
import difflib
from collections import Counter, defaultdict

A9L_BASES = {0x72: 0x180, 0x74: 0x27E, 0x76: 0x37A, 0xF0: 0x8C00, 0xF2: 0x8E5A, 0xF4: 0x8FD6, 0xF6: 0x93A8,
             0xF8: 0x9430, 0xFA: 0x97A8, 0xFC: 0x9A7E, 0xFE: 0x9E5A}
X_BASES = {0x72: 0x180, 0x74: 0x280, 0x76: 0x380, 0x78: 0x480, 0x7A: 0x580, 0x7C: 0x780}
for kv in sys.argv[4].split(","):
    k, v = kv.split("=")
    X_BASES[int(k, 16)] = int(v, 16)
_ANY1 = {0xF0: 0xC000,
           0xF2: 0xC2EC, 0xF4: 0xC4C6, 0xF6: 0xCBEA, 0xF8: 0xCE6C, 0xFA: 0xD44C, 0xFC: 0xD6FC, 0xFE: 0xD710}

LINE = re.compile(r'^([0-9a-f]{4}): ([0-9a-f,]+)\s+(\S+)\s*(.*)$')


def parse(path, annotated):
    out = []
    for l in open(path, errors='replace'):
        m = LINE.match(l.rstrip('\n'))
        if not m:
            continue
        addr = int(m.group(1), 16)
        bys = [int(b, 16) for b in m.group(2).split(',') if b]
        mn = m.group(3)
        rest = m.group(4)
        if annotated:
            # operands end at the first run of 2+ spaces
            parts = re.split(r'\s{2,}', rest, maxsplit=1)
            ops = parts[0].strip()
            com = parts[1].strip() if len(parts) > 1 else ''
        else:
            ops, com = rest.strip(), ''
        if mn in ('func', 'word', 'byte', 'vect', 'table', 'struct', 'fill', 'text'):
            continue
        out.append((addr, bys, mn, ops, com))
    return out


def split_ops(ops):
    res, cur, depth = [], '', 0
    for ch in ops:
        if ch == '[':
            depth += 1
        elif ch == ']':
            depth -= 1
        if ch == ',' and depth == 0:
            res.append(cur)
            cur = ''
        else:
            cur += ch
    if cur:
        res.append(cur)
    return [r.strip() for r in res]


def kind(op):
    if op.startswith('['):
        return 'I+' if '+' in op else ('I++' if op.endswith('++]') else 'I')
    if re.fullmatch(r'R[0-9a-f]+', op):
        return 'R'
    if re.fullmatch(r'B[0-7]', op):
        return op
    return '#'


def ea(op, bys, bases):
    m = re.fullmatch(r'\[R([0-9a-f]+)\+([0-9a-f]+)\]', op)
    if not m:
        return None
    r = int(m.group(1), 16)
    off = int(m.group(2), 16)
    i = 2 if bys[0] == 0xFE else 1
    long_ = bys[i] == (r | 1)
    if not long_ and off >= 0x80:
        off -= 0x100
    base = bases.get(r & 0xFE)
    if base is None:
        return None
    return (base + off) & 0xFFFF


def shape(ins):
    mn, ops = ins[2], split_ops(ins[3])
    if mn.startswith('j') or mn in ('sjmp', 'call', 'scall', 'jump', 'djnz', 'ret', 'reti'):
        return mn + ':' + ','.join(kind(o) for o in ops if not re.fullmatch(r'[0-9a-f]{3,4}', o))
    return mn + ':' + ','.join(kind(o) for o in ops)


def main():
    a = parse(sys.argv[1], True)
    x = parse(sys.argv[2], False)
    pre = sys.argv[3]
    sa = [shape(i) for i in a]
    sx = [shape(i) for i in x]
    # Local alignment: anchor on 6-gram shapes, extend both ways while shapes agree. Each ANY1
    # instruction takes the longest run that covers it.
    N = 6
    idx = defaultdict(list)
    for i in range(len(sa) - N + 1):
        idx[tuple(sa[i:i + N])].append(i)
    pairs = {}
    runlen = {}
    xi = 0
    while xi <= len(sx) - N:
        cands = idx.get(tuple(sx[xi:xi + N]), [])
        best = None
        for ai in cands[:50]:
            lo = 0
            while xi - lo - 1 >= 0 and ai - lo - 1 >= 0 and sx[xi - lo - 1] == sa[ai - lo - 1]:
                lo += 1
            hi = N
            while xi + hi < len(sx) and ai + hi < len(sa) and sx[xi + hi] == sa[ai + hi]:
                hi += 1
            L = lo + hi
            if best is None or L > best[0]:
                best = (L, ai - lo, xi - lo)
        if best:
            L, a0, x0 = best
            for k in range(L):
                if runlen.get(x0 + k, 0) < L:
                    pairs[x0 + k] = a0 + k
                    runlen[x0 + k] = L
            xi = max(xi + 1, x0 + L - N + 1)
        else:
            xi += 1
    corr = defaultdict(Counter)
    for xi, ai in pairs.items():
        ia, ix = a[ai], x[xi]
        oa, ox = split_ops(ia[3]), split_ops(ix[3])
        if len(oa) != len(ox):
            continue
        for p, q in zip(oa, ox):
            if p == q and not p.startswith('['):
                continue
            ka, kx = kind(p), kind(q)
            if ka != kx:
                continue
            if ka == 'I+':
                ea_ = ea(p, ia[1], A9L_BASES)
                ex = ea(q, ix[1], X_BASES)
                if ea_ is not None and ex is not None:
                    corr['%04X' % ea_]['%04X' % ex] += 1
            elif ka == 'R':
                corr[p][q] += 1
            elif ka == '#' and len(p) >= 3 and len(q) >= 3:
                corr['#' + p]['#' + q] += 1
    with open(pre + '.ann', 'w') as f:
        for xi, ins in enumerate(x):
            ai = pairs.get(xi)
            tag = ''
            if ai is not None:
                tag = '  ; A9L %04x %s' % (a[ai][0], a[ai][4])
            eas = [ea(o, ins[1], X_BASES) for o in split_ops(ins[3])]
            eat = ' '.join('@%04X' % e for e in eas if e is not None)
            f.write('%04x: %-18s %-6s %-26s %-6s%s\n' % (ins[0], ','.join('%02x' % b for b in ins[1]), ins[2], ins[3], eat, tag))
    with open(pre + '.map', 'w') as f:
        for k in sorted(corr):
            tot = sum(corr[k].values())
            best = corr[k].most_common(3)
            f.write('%-8s -> %s  (n=%d)\n' % (k, ', '.join('%s x%d' % b for b in best), tot))
    print('aligned', len(pairs), 'of', len(x), 'instructions; A9L', len(a))


main()
