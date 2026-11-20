# Compares every [scalar.*] and [function.*] reference in ../drafts/*.toml with the bytes of the
# draft's reference image. Run from research/: python3 05-hardware-io/edis-native/tools/check_drafts.py
import glob, re
ROOT = '09-calibrations/roms/public/eec-iv/'
for f in sorted(glob.glob('05-hardware-io/edis-native/drafts/*.toml')):
    s = open(f).read()
    img = re.search(r'reference image (\S+)\)', s).group(1)
    rom = open(ROOT + img, 'rb').read()
    rd = lambda a, w: rom[a - 0x2000] if w == 1 else rom[a - 0x2000] | rom[a - 0x1fff] << 8
    bad = 0
    for sec in re.split(r'\n(?=\[)', s):
        m = re.match(r'\[(scalar|function)\.(\w+)\]', sec)
        if not m:
            continue
        addr = int(re.search(r'addr\s*=\s*"0x([0-9A-F]+)"', sec).group(1), 16)
        w = 2 if re.search(r'width\s*=\s*"word"', sec) else 1
        if m.group(1) == 'scalar':
            ok = rd(addr, 1) == int(re.search(r'reference\s*=\s*(\d+)', sec).group(1))
        else:
            ref = eval(re.search(r'reference\s*=\s*(\[\[.*\]\])', sec).group(1))
            ok = [[rd(addr + i * 2 * w, w), rd(addr + i * 2 * w + w, w)] for i in range(len(ref))] == ref
        if not ok:
            bad += 1
            print(f, m.group(2), 'MISMATCH')
    print(f, img, 'mismatches', bad)
