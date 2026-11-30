#!/usr/bin/env python3
"""Align the walked listings of two 8061 images of one code family, instruction by instruction.

usage: align2.py EEC_BENCH A.bin A.lst B.bin B.lst OUT_PREFIX

The listings come from `listing.py` (eec-bench's program database). The base registers of each
image come from eec-bench's `program` (the sandbox run of the reset path). The two instruction
sequences are aligned by shape (mnemonic and operand kinds) with difflib's matching blocks, which
suits two revisions of one program (ANY1 against 1GAA, 1GAA against BABY): long runs in order, at
moved addresses.

Writes
  OUT.ann  B's listing; each aligned instruction carries A's address, and every indexed operand
           its effective address in both images (short offsets sign-extended, as the CPU does);
  OUT.addr A address -> B address for every aligned instruction (one pair per line);
  OUT.map  operand correspondences over the aligned instructions: A's effective address (RAM,
           calibration, code constant) -> B's, with counts, for indexed operands, direct [R0+x]
           operands, registers and long immediates.

Labels: an aligned pair is the same instruction shape in the same order (FACT of the listings);
that it does the same job is INFERENCE until the code around it is read or a run shows it.
"""
import difflib
import json
import re
import subprocess
import sys
from collections import Counter, defaultdict

LINE = re.compile(r'^([0-9a-f]{4}): ([0-9a-f,]+)\s+(\S+)\s*(.*)$')


def bases_of(exe, image):
    out = subprocess.run([exe, image], input='{"cmd":"program"}\n', capture_output=True, text=True, check=True).stdout
    prog = [json.loads(l) for l in out.splitlines() if l.startswith('{')][1]
    b = {0: 0}
    for e in prog['bases']:
        b[int(e['reg'][1:], 16)] = int(e['value'], 16)
    return b


def parse(path):
    out = []
    for l in open(path):
        m = LINE.match(l.rstrip('\n'))
        if not m:
            continue
        bys = [int(x, 16) for x in m.group(2).split(',') if x]
        out.append((int(m.group(1), 16), bys, m.group(3), m.group(4).strip()))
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
        if op.startswith('[R0+'):
            return 'D'
        return 'I+' if '+' in op else 'I'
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
    long_ = len(bys) > i and bys[i] == (r | 1)
    if not long_ and off >= 0x80:
        off -= 0x100
    base = bases.get(r & 0xFE)
    if base is None:
        return None
    return (base + off) & 0xFFFF


def shape(ins):
    mn, ops = ins[2], split_ops(ins[3])
    return mn + ':' + ','.join(kind(o) for o in ops)


def main():
    exe, abin, alst, bbin, blst, pre = sys.argv[1:7]
    ba, bb = bases_of(exe, abin), bases_of(exe, bbin)
    a, b = parse(alst), parse(blst)
    sa, sb = [shape(i) for i in a], [shape(i) for i in b]
    sm = difflib.SequenceMatcher(None, sa, sb, autojunk=False)
    pairs = {}
    for blk in sm.get_matching_blocks():
        if blk.size < 3:
            continue
        for k in range(blk.size):
            pairs[blk.b + k] = blk.a + k
    corr = defaultdict(Counter)
    for bi, ai in pairs.items():
        ia, ib = a[ai], b[bi]
        oa, ob = split_ops(ia[3]), split_ops(ib[3])
        for p, q in zip(oa, ob):
            ka = kind(p)
            if ka in ('I+', 'D'):
                ea_, eb_ = ea(p, ia[1], ba), ea(q, ib[1], bb)
                if ea_ is not None and eb_ is not None:
                    corr['%04X' % ea_]['%04X' % eb_] += 1
            elif ka == 'R':
                corr[p][q] += 1
            elif ka == '#' and len(p) >= 3:
                corr['#' + p]['#' + q] += 1
            # jump targets: the instruction's own target, mapped through the pair table below
    with open(pre + '.ann', 'w') as f:
        for bi, ins in enumerate(b):
            ai = pairs.get(bi)
            tag = ''
            if ai is not None:
                same = 'same' if (a[ai][2], a[ai][3]) == (ins[2], ins[3]) else a[ai][2] + ' ' + a[ai][3]
                tag = '  ; A %04x %s' % (a[ai][0], same)
            eas = [ea(o, ins[1], bb) for o in split_ops(ins[3])]
            eat = ' '.join('@%04X' % e for e in eas if e is not None)
            f.write('%04x: %-18s %-6s %-26s %-6s%s\n' % (ins[0], ','.join('%02x' % x for x in ins[1]), ins[2], ins[3], eat, tag))
    with open(pre + '.addr', 'w') as f:
        for bi in sorted(pairs, key=lambda k: a[pairs[k]][0]):
            f.write('%04x %04x\n' % (a[pairs[bi]][0], b[bi][0]))
    with open(pre + '.map', 'w') as f:
        for k in sorted(corr):
            tot = sum(corr[k].values())
            best = corr[k].most_common(4)
            f.write('%-8s -> %s  (n=%d)\n' % (k, ', '.join('%s x%d' % x for x in best), tot))
    print('aligned', len(pairs), 'of', len(b), 'instructions of B; A has', len(a))


main()
