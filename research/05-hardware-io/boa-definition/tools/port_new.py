#!/usr/bin/env python3
"""Port the GTAS4 (1GAA) definition entries BABY's ledger does not have yet, by matching code.

usage: port_new.py GTAS4_ledger.toml BABY_ledger.toml A_SITES.json B_SITES.json OUT.toml

A_SITES / B_SITES: each image's read sites, from eec-bench: a JSON object
  {"lookups": [{"addr", "kind", "sites": [...]}, ...], "cal_reads": [{"addr", "sites"}, ...]}
(sites_dump.py writes them: the census rows' call sites and return addresses, and `cal_reads`).

For each `[axis|table|function|scalar|flag|ram.<id>]` of GTAS4 that BABY's ledger lacks:
- the address: a table or curve by the BABY lookup read from an aligned call site; a scalar or
  flag by the BABY calibration read at an aligned read site (the same offset into the entry);
  RAM by the operand map; else the byte alignment of the calibration areas (xlate.py); an address
  none of these places prints 0x???? and is reported;
- `reference` re-read from BABY's bytes (a curve's pairs down to its X minimum, as the lookup
  stops; a scalar's value or values);
- the texts' addresses moved (xlate.py, as port_baby.py), prefixed with where the entry came from.
Axis entries are copied; an axis whose normaliser curve's BABY pairs differ from 1GAA's is
reported, its breakpoints to be inverted again. Prints the report; writes OUT.
"""
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from xlate import Xlate  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
ALIGN = os.path.join(HERE, '..', 'align')
ROOT = os.path.abspath(os.path.join(HERE, '../../../..'))
A_BIN = os.path.join(ROOT, 'research/09-calibrations/GTAS4/roms/1GAA.bin')
B_BIN = os.path.join(ROOT, 'research/09-calibrations/7af4e252/roms/BABY.bin')
HDR = re.compile(r'^\[(axis|table|function|scalar|flag|ram|relation)\.([A-Za-z0-9_]+)\]\s*$')
HEX = re.compile(r'0x([0-9A-Fa-f]{4})\b')

x = Xlate(A_BIN, B_BIN, os.path.join(ALIGN, '1gaa_baby_linear.addr'), os.path.join(ALIGN, '1gaa_baby.map'))
A, B = x.a, x.b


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
        while e[2] and (not e[2][-1].strip() or e[2][-1].startswith('# ---') or e[2][-1].startswith('# ===')):
            e[2].pop()
    return out


def key(lines, k):
    for l in lines:
        m = re.match(r'^%s\s*=\s*(.*)$' % k, l)
        if m:
            return m.group(1).strip()
    return None


def u(img, a, word):
    i = a - 0x2000
    return img[i] | (img[i + 1] << 8) if word else img[i]


def curve(img, a, word, xs):
    step = 4 if word else 2
    xmin = (0x8000 if word else 0x80) if xs else 0
    pairs = []
    while a - 0x2000 + step <= len(img) and len(pairs) < 64:
        px, py = u(img, a, word), u(img, a + step // 2, word)
        pairs.append([px, py])
        if px == xmin:
            return pairs
        a += step
    return None


def scalar_ref(img, a, word, signed, count):
    vals = []
    for k in range(count):
        v = u(img, a + k * (2 if word else 1), word)
        if signed:
            v = v - (1 << (16 if word else 8)) if v >= (1 << (15 if word else 7)) else v
        vals.append(v)
    return vals[0] if count == 1 else vals


def fmt_ref(v):
    if isinstance(v, list) and v and isinstance(v[0], list):
        return '[' + ', '.join('[%d, %d]' % (p[0], p[1]) for p in v) + ']'
    if isinstance(v, list):
        return '[' + ', '.join(str(i) for i in v) + ']'
    return str(v)


def xl_text(s):
    def one(m):
        a = int(m.group(1), 16)
        if a in (0x2800, 0x0D06, 0x8000, 0x0400, 0x117C, 0xFFFF, 0x7FFF, 0x0100) or 0x0800 <= a < 0x2000:
            return m.group(0)
        b, _ = x(a)
        return '0x????' if b is None else '0x%04X' % b
    return HEX.sub(one, s)


gt_text = open(sys.argv[1]).read()
bb_text = open(sys.argv[2]).read()
sa, sb = json.load(open(sys.argv[3])), json.load(open(sys.argv[4]))
out_path = sys.argv[5]
have = {(e[0], e[1]) for e in entries(bb_text)}
bb_addrs = {}
for e in entries(bb_text):
    a = key(e[2], 'addr')
    if a:
        bb_addrs[(e[0], a.strip('"'))] = e[1]

# lookups: 1GAA addr -> sites; BABY site -> addr
a_sites = {}
for l in sa['lookups']:
    a_sites.setdefault(int(l['addr'], 16), set()).update(int(s, 16) for s in l['sites'])
b_by_site = {}
for l in sb['lookups']:
    for s in l['sites']:
        b_by_site[int(s, 16)] = int(l['addr'], 16)
a_reads = {int(r['addr'], 16): [int(s, 16) for s in r['sites']] for r in sa['cal_reads']}
b_read_at = {}
for r in sb['cal_reads']:
    for s in r['sites']:
        b_read_at.setdefault(int(s, 16), []).append(int(r['addr'], 16))


def site_map(s):
    b, how = x(s)
    return b


def place(kind, a, lines):
    if kind in ('table', 'function'):
        for s in a_sites.get(a, ()):
            b = b_by_site.get(site_map(s))
            if b is not None:
                return b, 'lookup site'
    if kind in ('scalar', 'flag'):
        width = 2 if (key(lines, 'width') or '').strip('"') == 'word' else 1
        count = int(key(lines, 'count') or 1)
        for k in range(count * width):
            for s in a_reads.get(a + k, ()):
                bs = site_map(s)
                for cand in b_read_at.get(bs, ()):
                    return cand - k, 'read site'
    if kind == 'ram':
        b, how = x(a)
        return b, how
    b, how = x(a)
    return b, how


out, report = [], []
gt = entries(gt_text)
gt_curves = {e[1]: e[2] for e in gt if e[0] == 'function'}
for kind, eid, lines in gt:
    if kind == 'relation' or (kind, eid) in have:
        continue
    lines = list(lines)
    a = key(lines, 'addr')
    newaddr = None
    if a and kind != 'axis':
        av = int(a.strip('"'), 16)
        region = (key(lines, 'region') or '').strip('"')
        if region == 'code':
            b, how = x(av)
        else:
            b, how = place(kind, av, lines)
        if b is None:
            report.append('UNPLACED %s.%s 0x%04X (%s)' % (kind, eid, av, how))
        else:
            newaddr = b
            if (kind, '0x%04X' % b) in bb_addrs:
                report.append('ALREADY %s.%s 0x%04X -> 0x%04X is BABY %s' % (kind, eid, av, b, bb_addrs[(kind, '0x%04X' % b)]))
    res = []
    i = 0
    while i < len(lines):
        l = lines[i]
        if re.match(r'^addr\s*=', l) and newaddr is not None:
            l = re.sub(r'"0x[0-9A-Fa-f]{4}"', '"0x%04X"' % newaddr, l)
        elif re.match(r'^reference\s*=', l) and newaddr is not None:
            # a multi-line reference ends at its closing bracket
            j = i
            depth = l.count('[') - l.count(']')
            while depth > 0:
                j += 1
                depth += lines[j].count('[') - lines[j].count(']')
            pre = l[:l.index('=') + 1]
            word = (key(lines, 'width') or '').strip('"') == 'word'
            signed_x = (key(lines, 'x_signed') or 'false') == 'true'
            if kind == 'function':
                ref = curve(B, newaddr, word, signed_x)
                old = curve(A, int(a.strip('"'), 16), word, signed_x)
                if ref is None:
                    report.append('NOREF function.%s' % eid)
                    ref = []
                elif old != ref:
                    report.append('DIFFERS function.%s (%d pairs in 1GAA, %d in BABY)' % (eid, len(old or []), len(ref)))
            else:
                count = int(key(lines, 'count') or 1)
                signed = (key(lines, 'signed') or 'false') == 'true'
                ref = scalar_ref(B, newaddr, word, signed, count) if kind == 'scalar' else (B[newaddr - 0x2000] >> int(key(lines, 'bit') or 0)) & 1
                old = scalar_ref(A, int(a.strip('"'), 16), word, signed, count) if kind == 'scalar' else (A[int(a.strip('"'), 16) - 0x2000] >> int(key(lines, 'bit') or 0)) & 1
                if old != ref:
                    report.append('DIFFERS %s.%s %s -> %s' % (kind, eid, old, ref))
            l = pre + ' ' + fmt_ref(ref)
            i = j
        elif re.match(r'^(src|note|used_when|conflict)\s*=', l) or 'src = "' in l:
            l = re.sub(r'"((?:[^"\\]|\\.)*)"', lambda mm: '"' + xl_text(mm.group(1)) + '"' if len(mm.group(1)) > 20 else mm.group(0), l)
            if re.match(r'^src\s*=', l):
                l = re.sub(r'^(src\s*=\s*)"', r'\1"Ported from GTAS4 (1GAA) by matching code (research/05-hardware-io/boa-definition/BABY.md section 5; tools/port_new.py): the aligned BABY code reads this address; addresses below are BABY\'s, runs cited are 1GAA\'s unless under baby/. ', l, count=1)
        res.append(l)
        i += 1
    if kind == 'axis':
        srcf = (key(lines, 'source') or '').strip('"')
        if srcf.startswith('function.'):
            f = gt_curves.get(srcf.split('.', 1)[1])
            if f:
                fa = int(key(f, 'addr').strip('"'), 16)
                fw = (key(f, 'width') or '').strip('"') == 'word'
                fs = (key(f, 'x_signed') or 'false') == 'true'
                fb, _ = place('function', fa, f)
                if fb is None or curve(A, fa, fw, fs) != curve(B, fb, fw, fs):
                    report.append('AXIS %s: its normaliser %s differs in BABY: invert again' % (eid, srcf))
        else:
            report.append('AXIS %s: no source; check its breakpoints on BABY' % eid)
    out.append('\n'.join(res))
open(out_path, 'w').write('\n\n'.join(out) + '\n')
print('ported', len(out))
for r in report:
    print(' ', r)
