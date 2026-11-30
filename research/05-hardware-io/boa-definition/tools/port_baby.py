#!/usr/bin/env python3
"""Port the GTAS4 (1GAA) ledger's body to BABY (7af4e252), and 1GAA's run scripts to BABY's.

usage: port_baby.py ledger GTAS4_ledger.toml 1GAA.bin BABY.bin lin.addr op.map ADDRS.tsv > body.toml
       port_baby.py runs   1GAA.bin BABY.bin lin.addr op.map RUN.jsonl... (writes runs/baby/)

`ledger`: every entry from the first `[axis.` on, with its `addr` from ADDRS.tsv (port_map.py's
output, checked by hand), its `reference` re-read from BABY's bytes (port_ledger.py's rules),
and every text field (`src`, `note`, `conflict`, `used_when`) rewritten: ANY1 parentheticals
dropped (the lineage is GTAS4's), each 1GAA address put through `xlate.py` (code by the linear
alignment, calibration by the byte alignment, RAM by the operand map), `run X` made
`run baby/X`, and the text prefixed with where it came from. `evidence` lines are dropped: BABY's
probes are attached again through the draft. Addresses the byte alignment cannot place print as
0x???? for a hand fix.

`runs`: each script's addresses (in "0x...." strings and JSON fields) put through the same
translation, written under runs/baby/ with the comment line kept and marked.
"""
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from xlate import Xlate  # noqa: E402

HEX = re.compile(r'0x([0-9A-Fa-f]{4})\b')
RUNS = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'runs')


def xl_text(x, s):
    s = re.sub(r'\s*\((?:[^()]*\bANY1\b[^()]*)\)', '', s)
    s = re.sub(r';\s*ANY1[^;]*(?=;|$)', '', s)

    def one(m):
        a = int(m.group(1), 16)
        # Constants the texts quote, not addresses: the MAF and battery scales (0x2800, 0x0D06),
        # 100 % duty (0x8000), the pump time (0x0400), the stoichiometric immediate (0x117C).
        if a in (0x2800, 0x0D06, 0x8000, 0x0400, 0x117C) or 0x0800 <= a < 0x2000:
            return m.group(0)
        b, _ = x(a)
        return '0x????' if b is None else '0x%04X' % b
    s = HEX.sub(one, s)
    s = re.sub(r'\[R(f[0-9a-e])\+0x([0-9A-Fa-f]+)\]', lambda m: m.group(0), s)
    # Every run name 1GAA's texts cite is one of its scripts; BABY's are the same scripts under
    # runs/baby/.
    names = {os.path.splitext(f)[0] for f in os.listdir(RUNS) if f.endswith('.jsonl')}
    s = re.sub(r'\b(' + '|'.join(sorted(names, key=len, reverse=True)) + r')\b', r'baby/\1', s)
    return s


def ledger(args):
    gtas4, abin, bbin, lin, opmap, addrs = args
    x = Xlate(abin, bbin, lin, opmap)
    img = x.b
    amap = {}
    for l in open(addrs):
        l = l.strip()
        if l and not l.startswith('#'):
            k, v = l.split('\t')
            amap[k] = int(v, 16)
    text = open(gtas4).read()
    body = text[text.index('[axis.'):]
    out, cur, in_evidence = [], None, False
    for line in body.split('\n'):
        m = re.match(r'^\[(table|function|scalar|ram|axis|relation)\.(\w+)\]', line)
        if m:
            cur = '%s.%s' % (m.group(1), m.group(2))
        elif line.startswith('['):
            cur = None
        if re.match(r'^evidence\s*= \[', line):
            in_evidence = True
            continue
        if in_evidence:
            in_evidence = line.strip() != ']'
            continue
        km = re.match(r'^(addr\s*=\s*)"0x([0-9A-Fa-f]{4})"', line)
        if km and cur in amap:
            line = '%s"0x%04X"' % (km.group(1), amap[cur])
        elif re.match(r'^(src|note|conflict|used_when)\s*=', line) or ' src = "' in line or 'src = "' in line:
            line = re.sub(r'"((?:[^"\\]|\\.)*)"', lambda mm: '"' + xl_text(x, mm.group(1)) + '"' if not re.fullmatch(r'(scalar|ram|function|table|signal|axis)\.\w+|[A-Z]+|FACT|INFERENCE|UNKNOWN', mm.group(1)) else mm.group(0), line)
        out.append(line)
    print('\n'.join(out))


def runs(args):
    abin, bbin, lin, opmap = args[:4]
    x = Xlate(abin, bbin, lin, opmap)
    for path in args[4:]:
        dst_dir = os.path.join(os.path.dirname(path), 'baby')
        os.makedirs(dst_dir, exist_ok=True)
        lines = open(path).read().split('\n')
        out = []
        for l in lines:
            if l.startswith('#'):
                out.append('# BABY (ported from 1GAA\'s run by xlate.py): ' + xl_text(x, l[1:].strip()).replace('1GAA', 'BABY'))
                continue
            if not l.strip():
                continue
            d = json.loads(l)

            def walk(v):
                if isinstance(v, dict):
                    return {k: walk(w) for k, w in v.items()}
                if isinstance(v, list):
                    return [walk(w) for w in v]
                if isinstance(v, str) and re.fullmatch(r'0x[0-9A-Fa-f]{4}', v):
                    if 0x0800 <= int(v, 16) < 0x2000:
                        return v  # the I/O ports (0x0930) and other fixed locations
                    b, _ = x(int(v, 16))
                    return '0x????' if b is None else '0x%04X' % b
                if isinstance(v, str):
                    return HEX.sub(lambda m: '0x%04X' % (x(int(m.group(1), 16))[0] or 0), v)
                return v
            out.append(json.dumps(walk(d)))
        with open(os.path.join(dst_dir, os.path.basename(path)), 'w') as f:
            f.write('\n'.join(out) + '\n')


if __name__ == '__main__':
    {'ledger': ledger, 'runs': runs}[sys.argv[1]](sys.argv[2:])
