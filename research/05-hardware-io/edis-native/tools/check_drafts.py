# Checks every ../drafts/*.toml against the bytes of the draft's reference image.
# Run from research/: python3 05-hardware-io/edis-native/tools/check_drafts.py
#  - [scalar.*]: reference equals the byte at addr.
#  - [function.*]: the ROM's pairs are read from addr up to and including the first pair with
#    X = 0 (the Ford terminator), and reference must equal that whole list, so a truncated or an
#    over-long reference fails. X must fall strictly.
#  - [plant.ignition] with selector: the selector scalar must carry reference, and
#    reference >= edis_from must hold exactly when output is "saw" (the proposal's loader check);
#    edis_from needs selector, and output is "saw" or "spout" ("coil" is refused in the proposal).
# Also checks the ANY1, VET1, T4J1 and ANTI ledgers (LEDGER_DRAFTS below; ANY1's draft file was removed in EDIS E4 S10)
# with a TOML parser:
#  - every [scalar.*] and [function.*] with reference is compared with the reference member's
#    bytes (word or byte, signed or not, count elements for arrays, region "code" allowed);
#  - [table.*] entries must lie inside the image, and their rows x cols bytes are printed;
#  - for every reference, the other members' values are printed (same, or the differing value),
#    so a member that differs is visible.
# Exits 1 if anything fails.
import glob, os, re, sys
# A draft names its reference image by its catalogue path of the day, under roms/public/eec-iv/;
# roms/MOVED.tsv maps that to the image's place beside its ledger (09-calibrations/<folder>/roms/).
MOVED = {l.split('\t')[0]: l.split('\t')[1] for l in open('09-calibrations/roms/MOVED.tsv').read().splitlines()[1:]}
MAX_PAIRS = 64
total = 0
for f in sorted(glob.glob('05-hardware-io/edis-native/drafts/*.toml')):
    s = open(f).read()
    img = re.search(r'reference image (\S+)\)', s).group(1)
    rom = open('09-calibrations/' + MOVED['public/eec-iv/' + img], 'rb').read()
    rd = lambda a, w: rom[a - 0x2000] if w == 1 else rom[a - 0x2000] | rom[a - 0x1fff] << 8
    bad = []
    scalars = {}
    for sec in re.split(r'\n(?=\[)', s):
        m = re.match(r'\[(scalar|function)\.(\w+)\]', sec)
        if not m:
            continue
        kind, name = m.group(1), m.group(2)
        addr = int(re.search(r'addr\s*=\s*"0x([0-9A-F]+)"', sec).group(1), 16)
        w = 2 if re.search(r'width\s*=\s*"word"', sec) else 1
        if kind == 'scalar':
            r = re.search(r'reference\s*=\s*(\d+)', sec)
            scalars[name] = int(r.group(1)) if r else None
            if r is None:
                bad.append('%s: no reference' % name)
            elif rd(addr, 1) != scalars[name]:
                bad.append('%s: reference %s, ROM %d' % (name, scalars[name], rd(addr, 1)))
            continue
        ref = eval(re.search(r'reference\s*=\s*(\[\[.*\]\])', sec).group(1))
        rom_pairs = []
        while len(rom_pairs) < MAX_PAIRS:
            a = addr + len(rom_pairs) * 2 * w
            rom_pairs.append([rd(a, w), rd(a + w, w)])
            if rom_pairs[-1][0] == 0:
                break
        if rom_pairs[-1][0] != 0:
            bad.append('%s: no X = 0 pair within %d pairs of the ROM' % (name, MAX_PAIRS))
        elif ref != rom_pairs:
            bad.append('%s: reference has %d pairs, the ROM %d to X = 0, or a pair differs' % (name, len(ref), len(rom_pairs)))
        if any(ref[i][0] <= ref[i + 1][0] for i in range(len(ref) - 1)):
            bad.append('%s: X does not fall strictly' % name)
    ign = s.split('\n[plant.ignition]\n', 1)
    if len(ign) == 2:
        sel = re.search(r'^selector\s*=\s*"scalar\.(\w+)"', ign[1], re.M)
        out = re.search(r'^output\s*=\s*\{\s*v\s*=\s*"(\w+)"', ign[1], re.M).group(1)
        frm = re.search(r'^edis_from\s*=\s*\{\s*v\s*=\s*(\d+)', ign[1], re.M)
        if out not in ('saw', 'spout'):
            bad.append('plant.ignition: output "%s" is neither "saw" nor "spout"' % out)
        if sel:
            ref = scalars.get(sel.group(1))
            if frm is None:
                bad.append('plant.ignition: selector without edis_from')
            elif ref is None:
                bad.append('plant.ignition: selector scalar.%s has no reference' % sel.group(1))
            elif (ref >= int(frm.group(1))) != (out == 'saw'):
                bad.append('plant.ignition: selector reference %d, edis_from %s, output "%s" disagree' % (ref, frm.group(1), out))
        elif frm is not None:
            bad.append('plant.ignition: edis_from without selector')
    for b in bad:
        print(f, 'MISMATCH', b)
    total += len(bad)
    print(f, img, 'mismatches', len(bad))

import tomllib
LEDGER_DRAFTS = ['09-calibrations/58665f2f/ledger.toml', '09-calibrations/50a1cbf8/ledger.toml', '09-calibrations/CZAW0-e708e5b1/ledger.toml', '09-calibrations/GHAJ0/ledger.toml']


def _pairs(rd, addr, w, x_signed=False):
    # Raw pairs up to the X minimum: 0 unsigned, -128 / -32768 signed (as tables::read_function).
    end = (0x80 if w == 1 else 0x8000) if x_signed else 0
    out = []
    while len(out) < MAX_PAIRS:
        a = addr + len(out) * 2 * w
        out.append([rd(a, w), rd(a + w, w)])
        if out[-1][0] == end:
            break
    return out


def _falls(v, w, x_signed):
    xs = [p[0] - ((0x100 if w == 1 else 0x10000) if x_signed and p[0] >= (0x80 if w == 1 else 0x8000) else 0) for p in v]
    return all(xs[i] > xs[i + 1] for i in range(len(xs) - 1))


def _reader(path):
    rom = open(path, 'rb').read()

    def rd(a, w, signed=False):
        v = rom[a - 0x2000] if w == 1 else rom[a - 0x2000] | rom[a - 0x1fff] << 8
        if signed and v >= (0x80 if w == 1 else 0x8000):
            v -= 0x100 if w == 1 else 0x10000
        return v
    return rd, len(rom)


for f in LEDGER_DRAFTS:
    d = tomllib.load(open(f, 'rb'))
    ref_key = d['identity']['reference']
    members = d['members']
    # A member's image is relative to the ledger's own folder (ledger-format.md section 4.2).
    readers = {k: _reader(os.path.join(os.path.dirname(f), m['image'])) for k, m in members.items()}
    rd0, size0 = readers[ref_key]
    bad = []
    report = []
    axes = {k: len(v['values']) for k, v in d.get('axis', {}).items()}

    def value(rd, e, kind):
        addr = int(e['addr'], 16)
        w = 2 if e.get('width') == 'word' else 1
        if kind == 'function':
            return _pairs(rd, addr, w, e.get('x_signed', False))
        n = e.get('count')
        if n is None:
            return rd(addr, w, e.get('signed', False))
        return [rd(addr + i * w, w, e.get('signed', False)) for i in range(n)]

    for kind in ('scalar', 'function'):
        for name, e in d.get(kind, {}).items():
            if 'reference' not in e:
                continue
            v = value(rd0, e, kind)
            if v != e['reference']:
                bad.append('%s.%s: reference %s, ROM %s' % (kind, name, e['reference'], v))
            if kind == 'function' and not _falls(v, 2 if e.get('width') == 'word' else 1, e.get('x_signed', False)):
                bad.append('function.%s: X does not fall strictly' % name)
            diff = []
            for k in members:
                if k == ref_key:
                    continue
                o = value(readers[k][0], e, kind)
                if o != v:
                    diff.append('%s=%s' % (members[k]['catch'], o if kind == 'scalar' else 'differs'))
            report.append('%-8s %-16s %s' % (kind, name, 'same in all members' if not diff else 'differs: ' + ', '.join(diff)))
    for name, e in d.get('table', {}).items():
        addr = int(e['addr'], 16)
        n = axes[e['rows']] * axes[e['cols']]
        if addr < 0x2000 or addr + n > 0x2000 + size0:
            bad.append('table.%s: outside the image' % name)
            continue
        diff = []
        for k in members:
            if k == ref_key:
                continue
            rdk = readers[k][0]
            if any(rdk(addr + i, 1) != rd0(addr + i, 1) for i in range(n)):
                diff.append(members[k]['catch'])
        report.append('%-8s %-16s %d bytes, %s' % ('table', name, n, 'same in all members' if not diff else 'differs in ' + ', '.join(diff)))
    for line in report:
        print(f, line)
    for b in bad:
        print(f, 'MISMATCH', b)
    total += len(bad)
    print(f, members[ref_key]['image'], 'mismatches', len(bad))
sys.exit(1 if total else 0)
