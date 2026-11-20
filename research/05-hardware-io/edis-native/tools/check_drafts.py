# Checks every ../drafts/*.toml against the bytes of the draft's reference image.
# Run from research/: python3 05-hardware-io/edis-native/tools/check_drafts.py
#  - [scalar.*]: reference equals the byte at addr.
#  - [function.*]: the ROM's pairs are read from addr up to and including the first pair with
#    X = 0 (the Ford terminator), and reference must equal that whole list, so a truncated or an
#    over-long reference fails. X must fall strictly.
#  - [plant.ignition] with selector: the selector scalar must carry reference, and
#    reference >= edis_from must hold exactly when output is "saw" (the proposal's loader check);
#    edis_from needs selector, and output is "saw" or "spout" ("coil" is refused in the proposal).
# Exits 1 if anything fails.
import glob, re, sys
ROOT = '09-calibrations/roms/public/eec-iv/'
MAX_PAIRS = 64
total = 0
for f in sorted(glob.glob('05-hardware-io/edis-native/drafts/*.toml')):
    s = open(f).read()
    img = re.search(r'reference image (\S+)\)', s).group(1)
    rom = open(ROOT + img, 'rb').read()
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
sys.exit(1 if total else 0)
