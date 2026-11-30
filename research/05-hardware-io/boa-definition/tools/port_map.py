#!/usr/bin/env python3
"""Map every addressed entry of one ledger to the aligned image's address, and compare values.

usage: port_map.py A_ledger.toml A.bin B.bin AB.map AB_census_pair.txt [A_census.json B_census.json AB.addr]

For each entry of A's ledger with an `addr` (axis entries have none), it prints A's address, the
address B's aligned code uses for it, how that was found, and both images' values:
  map     the operand correspondence of `align2.py` (the aligned instructions that read or write
          A's address read or write this one in B), with its count;
  census  a curve or table whose lookup call sites align (`census_pair.py`);
  shift   neither: A's address moved by the shift of its base-register region (Rf8 and above
          0x1E lower in 1GAA), to be confirmed by hand.
A register (below 0x0100) maps to itself when the .map says so.
"""
import json
import re
import sys
import tomllib

ledger = tomllib.load(open(sys.argv[1], 'rb'))
A = open(sys.argv[2], 'rb').read()
B = open(sys.argv[3], 'rb').read()
corr = {}
for l in open(sys.argv[4]):
    m = re.match(r'^(\S+)\s+-> (\S+) x(\d+)', l)
    if m:
        corr[m.group(1)] = (m.group(2), int(m.group(3)), l.rstrip())
cens = {}
for l in open(sys.argv[5]):
    p = l.split()
    if len(p) >= 4 and p[0].startswith('0x') and '->' in p:
        i = p.index('->')
        if i + 1 < len(p) and p[i + 1].startswith('0x'):
            cens[int(p[0], 16)] = int(p[i + 1], 16)


def regname(addr):
    return 'R%x' % addr


def val(img, addr, width, signed, count=1):
    out = []
    for k in range(count):
        a = addr + k * (2 if width == 'word' else 1) - 0x2000
        if a < 0 or a + 1 >= len(img):
            return None
        v = img[a] | (img[a + 1] << 8) if width == 'word' else img[a]
        if signed:
            bits = 16 if width == 'word' else 8
            if v >= 1 << (bits - 1):
                v -= 1 << bits
        out.append(v)
    return out if count > 1 else out[0]


def shift(addr):
    if 0xCE4E <= addr < 0xE000:
        return addr - 0x1E
    return addr


for kind in ('table', 'function', 'scalar', 'ram'):
    for eid, e in ledger.get(kind, {}).items():
        if 'addr' not in e:
            continue
        a = int(e['addr'], 16)
        how, b = '', None
        if a < 0x100:
            k = regname(a)
            # registers are printed as Rxx in the listing
            for key in (k, 'R%02x' % a):
                if key in corr:
                    t = corr[key][0]
                    if re.fullmatch(r'R[0-9a-f]+', t):
                        b, how = int(t[1:], 16), 'map x%d' % corr[key][1]
                        break
        if b is None:
            k = '%04X' % a
            if k in corr:
                b, how = int(corr[k][0], 16), 'map x%d' % corr[k][1]
        if b is None and a in cens:
            b, how = cens[a], 'census'
        if b is None:
            b, how = shift(a), 'shift'
        line = '%-9s %-22s A %04X  B %04X  %-9s' % (kind, eid, a, b, how)
        if a >= 0x2000:
            w = e.get('width', 'byte')
            s = bool(e.get('signed', False))
            n = int(e.get('count', 1))
            if kind == 'scalar':
                line += '  A=%s  B=%s' % (val(A, a, w, s, n), val(B, b, w, s, n))
        print(line)
