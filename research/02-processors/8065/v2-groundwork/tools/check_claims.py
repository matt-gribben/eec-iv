"""Check the groundwork claim tables, the oracle and the byte quotes against the ROM images.

Usage (stdlib only):
    python3 -I tools/check_claims.py --cal <research/09-calibrations> [--quotes FILE ...]

Run from this folder (v2-groundwork). Checks:
  1. every claim table (*.tsv here except oracle.tsv and sm-ch3-states.tsv): the five columns
     id, claim, evidence, label, verified; ids unique across all tables; label and verified
     vocabularies; prints the counts per family (README "Claim counts").
  2. oracle.tsv: eight columns; kind must / must-not; label FACT / INFERENCE; every cited claim id
     exists; a FACT row that cites only non-FACT claims is reported.
  3. byte quotes in the claim tables (and in any --quotes file): `b:addr xx,yy,...` code quotes
     and `b:addr = XX XX` data quotes (not the end of a range `b:x-b:y`, nor `after b:addr`), compared with the family's reference image, then with the
     other images (a row may quote another member, as it says). Prints ok / other-image / bad per
     file. The fallback is limited to the family's other members and the images the line names;
     an "other-image" hit is printed with the image it matched. A file with few quotes, or whose
     reference image is missing under --cal, is reported as not checked.
"""
import argparse, glob, os, re, sys
from collections import Counter, defaultdict

ap = argparse.ArgumentParser()
ap.add_argument('--cal', default='../../../09-calibrations', help='research/09-calibrations')
ap.add_argument('--quotes', nargs='*', default=[], help='extra .md/.tsv files to quote-check')
a = ap.parse_args()
HERE = os.path.dirname(os.path.abspath(__file__))
GW = os.path.dirname(HERE)

# ---- images: name -> (path under --cal, file order of banks)
IMG = {
    'P3M': ('P3MA/roms/P3M.bin', [8]),
    'A4X2': ('CCAQA/roms/A4X2.BIN', [1, 8]), 'VML0': ('CCAQA/roms/VML0.BIN', [1, 8]),
    'BBS4': ('CDAN4/roms/BBS4.BIN', [1, 8]), 'CCA1': ('CDAN4/roms/CCA1.BIN', [1, 8]),
    'FTE1': ('CDAN4/roms/FTE1.BIN', [1, 8]), 'LLX4': ('CDAN4/roms/LLX4.BIN', [1, 8]),
    'RCX5': ('CDAN4/roms/RCX5.BIN', [1, 8]), 'LJC1': ('CDAN4/roms/LJC1.BIN', [1, 8]),
    'GLS0': ('CDAN4/roms/GLS0.BIN', [1, 8]), 'DDX3': ('CDAN4/roms/DDX3.BIN', [1, 8]),
    'JJE1': ('CDAN6/roms/JJE1.BIN', [1, 8]), 'XDT2': ('CQAB1/roms/XDT2.BIN', [8, 1]),
    'CBR2': ('RZAU1/roms/CBR2.bin', [0, 1, 8, 9]), 'MPON': ('RZASA/roms/MPON_200601b3b2.bin', [0, 1, 8, 9]),
    'NGIC9A5': ('NGIC9/roms/12AF_NGIC9A5.256k.bin', [0, 1, 8, 9]),
    'NGICA2Z': ('NGICA/roms/22VA_NGICA2Z.256k.bin', [0, 1, 8, 9]),
    'DNL0': ('CVAF1/roms/DNL0_256k.bin', [0, 1, 8, 9]), 'BNQ0': ('CVAF1/roms/Drosos_Stock.bin', [0, 1, 8, 9]),
    'MEZ0': ('CVAF1/roms/Stock_Read_Cesar.bin', [0, 1, 8, 9]),
    'JCOL': ('JCOL/roms/JCOL_170919c2_NW.bin', [0, 1, 8, 9]),
    'HIA0': ('MPAL6/roms/Roger_Stock.bin', [0, 1, 8, 9]),
    'N9XJ6': ('N9XJ6/roms/WADC (updated to WADE)(N9XJ6D7).bin', [0, 1, 8, 9]),
    'N9XL1': ('N9XL1/roms/WANA AU1 (N9XL1N6).bin', [0, 1, 8, 9]),
    'RUTH': ('ATAFF/roms/RUTH.bin', [0, 1, 8, 9]),
    'PYAF2': ('PYAF2/roms/2L2AAC_PYAF246.256k.bin', [0, 1, 8, 9]),
}
REF = {'P3M': 'P3M', 'CCAQA': 'A4X2', 'CDAN4': 'BBS4', 'CDAN6': 'JJE1', 'CQAB1': 'XDT2', 'RZASA': 'CBR2',
       'NGIC9': 'NGIC9A5', 'NGICA2Z': 'NGICA2Z', 'CVAF1': 'DNL0', 'JCOL': 'JCOL', 'MPAL6': 'HIA0',
       'N9XJ6': 'N9XJ6', 'N9XL1': 'N9XL1', 'ATAFF': 'RUTH', 'PYAF2': 'PYAF2'}
MEMBERS = {'CCAQA': ['A4X2', 'VML0'], 'CDAN4': ['BBS4', 'CCA1', 'FTE1', 'LLX4', 'RCX5', 'LJC1', 'GLS0', 'DDX3'],
           'RZASA': ['CBR2', 'MPON'], 'CVAF1': ['DNL0', 'BNQ0', 'MEZ0'], 'JCOL': ['JCOL', 'DNL0', 'BNQ0', 'MEZ0']}
ALIAS = {'ROGER': 'HIA0', 'Roger_Stock': 'HIA0', 'NGIC9': 'NGIC9A5', 'RZAU1': 'CBR2', 'MPAL6': 'HIA0', 'ATAFF': 'RUTH',
         'CDAN6': 'JJE1', 'CQAB1': 'XDT2', 'NGICA': 'NGICA2Z', 'Drosos': 'BNQ0', 'Cesar': 'MEZ0'}
# Text that has the quote form but is not a quote of the image (line marker, quoted text, reason).
NOT_QUOTES = [
    ('', '1:2067 = 00', 'the route-(c) patch value for RUTH, which holds 01'),
    ('v4r wrote "1:252F', '1:252F = 00 00 00 02 02 02', "V4-R's earlier wrong reading, quoted to correct it"),
]
_cache = {}
def bank(name, b):
    if name not in _cache:
        p, order = IMG[name]
        full = os.path.join(a.cal, p)
        _cache[name] = (open(full, 'rb').read(), order) if os.path.exists(full) else None
    d = _cache[name]
    if d is None:
        return None
    data, order = d
    if b not in order:
        return None
    if len(data) == 262144:
        return data[order.index(b) * 0x10000:(order.index(b) + 1) * 0x10000]
    i = order.index(b)
    return bytes(0x2000) + data[i * 0xE000:(i + 1) * 0xE000]

problems = 0
def bad(msg):
    global problems
    problems += 1
    print('PROBLEM', msg)

# ---- 1. claim tables
LABELS = ('FACT', 'INFERENCE', 'UNKNOWN')
VERIFIED = ('confirmed', 'corrected', 'disputed', 'critic', 'follow-up')
claims = {}
counts = {}
for p in sorted(glob.glob(os.path.join(GW, '*.tsv'))):
    n = os.path.basename(p)
    if n in ('oracle.tsv', 'sm-ch3-states.tsv'):
        continue
    lines = open(p, encoding='utf-8').read().splitlines()
    if lines[0].split('\t') != ['id', 'claim', 'evidence', 'label', 'verified']:
        bad('%s: header %r' % (n, lines[0][:60]))
    lab = Counter(); ver = Counter()
    for i, l in enumerate(lines[1:], 2):
        c = l.split('\t')
        if len(c) != 5:
            bad('%s:%d: %d fields' % (n, i, len(c))); continue
        if c[0] in claims:
            bad('%s:%d: duplicate id %s' % (n, i, c[0]))
        # a compound label ("FACT (sites); INFERENCE (meaning)") counts as its weakest part
        words = [w for w in LABELS if w in c[3]]
        if not words:
            bad('%s:%d: label %r' % (n, i, c[3]))
            continue
        weakest = 'UNKNOWN' if 'UNKNOWN' in words else ('INFERENCE' if 'INFERENCE' in words else 'FACT')
        if c[4] not in VERIFIED:
            bad('%s:%d: verified %r' % (n, i, c[4]))
        claims[c[0]] = (weakest, n)
        lab[weakest] += 1; ver[c[4]] += 1
    counts[n[:-4]] = (len(lines) - 1, lab, ver)

print('Claim tables (rows | FACT / INFERENCE / UNKNOWN | confirmed / corrected / disputed / critic / follow-up):')
TL = Counter(); TV = Counter(); TN = 0
for fam, (nrows, lab, ver) in counts.items():
    print('  %-8s %4d | %d / %d / %d | %s' % (fam, nrows, lab['FACT'], lab['INFERENCE'], lab['UNKNOWN'],
          ' / '.join(str(ver[v]) for v in VERIFIED)))
    TL.update(lab); TV.update(ver); TN += nrows
print('  %-8s %4d | %d / %d / %d | %s' % ('total', TN, TL['FACT'], TL['INFERENCE'], TL['UNKNOWN'],
      ' / '.join(str(TV[v]) for v in VERIFIED)))

# ---- 2. oracle
op = os.path.join(GW, 'oracle.tsv')
ol = open(op, encoding='utf-8').read().splitlines()
if ol[0].split('\t') != ['family', 'priority', 'kind', 'stimulus', 'gap_ticks', 'observable', 'label', 'claim']:
    bad('oracle.tsv header')
fams = Counter(); weak = 0
for i, l in enumerate(ol[1:], 2):
    c = l.split('\t')
    if len(c) != 8:
        bad('oracle.tsv:%d: %d fields' % (i, len(c))); continue
    fams[c[0]] += 1
    if c[2] not in ('must', 'must-not'):
        bad('oracle.tsv:%d: kind %r' % (i, c[2]))
    if c[6] not in ('FACT', 'INFERENCE'):
        bad('oracle.tsv:%d: label %r' % (i, c[6]))
    if c[4] and not c[4].isdigit():
        bad('oracle.tsv:%d: gap %r' % (i, c[4]))
    ids = [x.strip() for x in c[7].split(',') if x.strip()]
    for x in ids:
        if x not in claims:
            bad('oracle.tsv:%d: unknown claim %s' % (i, x))
    labs = [claims[x][0] for x in ids if x in claims]
    if c[6] == 'FACT' and labs and 'FACT' not in labs:
        weak += 1
        print('NOTE oracle.tsv:%d (%s p%s): FACT row cites only %s' % (i, c[0], c[1], '/'.join(sorted(set(labs)))))
print('oracle.tsv: %d rows, %s' % (len(ol) - 1, dict(fams)))

# ---- 3. byte quotes
CODE = re.compile(r'(?<![0-9A-Za-z])([0189]):([0-9A-Fa-f]{4})`?[ \t]+`?((?:[0-9a-fA-F]{2},)+[0-9a-fA-F]{2})(?![0-9A-Za-z])')
DATA = re.compile(r'(?<![0-9A-Za-z])([0189]):([0-9A-Fa-f]{4}) = ((?:[0-9A-Fa-f]{2} )*[0-9A-Fa-f]{2})(?![0-9A-Za-z.x])')
def fam_of(path):
    b = os.path.basename(path)
    for f in sorted(REF, key=len, reverse=True):
        if b.startswith(f):
            return f
    return None
def named(line):
    out = []
    for k in IMG:
        if re.search(r'(?<![A-Za-z0-9])%s(?![A-Za-z0-9])' % re.escape(k), line):
            out.append(k)
    for k, v in ALIAS.items():
        if re.search(r'(?<![A-Za-z0-9])%s(?![A-Za-z0-9])' % re.escape(k), line) and v not in out:
            out.append(v)
    return out
def check_file(p):
    fam = fam_of(p)
    ref = REF[fam] if fam else None
    members = MEMBERS.get(fam, [])
    ok = other = nbad = unchecked = 0
    for ln_no, ln in enumerate(open(p, encoding='utf-8'), 1):
        cands = ([ref] if ref else []) + [m for m in members if m != ref] + [k for k in named(ln) if k != ref and k not in members]
        if not fam:
            cands = cands + [k for k in IMG if k not in cands]   # cross-family file: any image, named ones first
        for rx, kind in ((CODE, 'code'), (DATA, 'data')):
            for m in rx.finditer(ln):
                pre = ln[max(0, m.start() - 6):m.start()]
                if pre.endswith('-') or pre.endswith('after '):
                    continue        # the end of a range "b:x-b:y", or "bytes after b:addr"
                if any(mark in ln and m.group(0).startswith(q) for mark, q, _ in NOT_QUOTES):
                    continue        # not a quote of the image (NOT_QUOTES)
                b = int(m.group(1)); ad = int(m.group(2), 16)
                want = bytes(int(x, 16) for x in re.split('[ ,]', m.group(3)))
                alt = None
                if kind == 'data' and len(want) == 1 and m.group(3).isdigit() and int(m.group(3)) < 256:
                    alt = bytes([int(m.group(3))])   # a decimal value written as "= 50"
                if ref and bank(ref, b) is None and IMG.get(ref) and not os.path.exists(os.path.join(a.cal, IMG[ref][0])):
                    unchecked += 1
                    continue
                hit = None
                for k in cands:
                    mm = bank(k, b)
                    if mm is None:
                        continue
                    if mm[ad:ad + len(want)] == want or (alt is not None and mm[ad:ad + 1] == alt):
                        hit = k; break
                if hit is None:
                    nbad += 1
                    print('MISMATCH %s:%d %s' % (os.path.relpath(p, GW), ln_no, m.group(0)[:60]))
                elif ref and hit != ref:
                    other += 1
                    print('OTHER %s:%d %s -> %s%s' % (os.path.relpath(p, GW), ln_no, m.group(0)[:40], hit,
                          '' if hit in named(ln) else (' (family member)' if hit in members else '')))
                else:
                    ok += 1
    tot = ok + other + nbad
    note = ' (few quotes: not a check)' if tot < 5 else ''
    note += (' (%d not checked: reference image missing)' % unchecked) if unchecked else ''
    print('  %-40s ok %4d  other-image %3d  bad %3d%s' % (os.path.relpath(p, GW), ok, other, nbad, note))
    return nbad

print('Byte quotes:')
qbad = 0
files = [p for p in sorted(glob.glob(os.path.join(GW, '*.tsv'))) if os.path.basename(p) not in ('oracle.tsv', 'sm-ch3-states.tsv')]
for p in files + a.quotes:
    qbad += check_file(p)
print('quote mismatches: %d; structural problems: %d' % (qbad, problems))
sys.exit(1 if problems else 0)
