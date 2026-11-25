"""Every walked instruction that writes SFR 0x11 (data/stack bank select), per image
(out/r11.tsv). A write is: a destination register 0x11 (byte) or 0x10 (word: 0x10-0x11),
a store whose address operand is direct 0x10/0x11, a POP into 0x10. Prints one line per
distinct (bank:addr, text) per family representative.
Usage: python3 -I r11.py"""
import glob, os, pickle, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import Image, DIS, short
from dec65 import decode
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'out')
rows = []
for p in sorted(glob.glob(os.path.join(OUT, 'walks', '*.pkl'))):
    r = pickle.load(open(p, 'rb'))
    img = Image(r['group'], r['member'], r['path'])
    for (b, a) in sorted(r['ins']):
        buf = img.banks[b]
        ins = decode(lambda x: buf[x & 0xFFFF], a)
        hit = False
        word = (ins.size or 1) >= 2
        if ins.kind in ('ld', 'alu2', 'alu3', 'unary', 'shift', 'norm'):
            dst = ins.d if ins.kind == 'alu3' else (ins.b if ins.b is not None else ins.reg)
            if dst == 0x11 or (word and dst == 0x10):
                hit = True
        if ins.kind == 'st' and isinstance(ins.a, tuple) and ins.a[0] == 'dir' and (ins.a[1] == 0x11 or (word and ins.a[1] == 0x10)):
            hit = True
        if ins.kind == 'pop' and isinstance(ins.a, tuple) and ins.a[0] == 'dir' and ins.a[1] in (0x10, 0x11):
            hit = True
        if hit:
            line = subprocess.run([DIS, r['path'], '%x:%x' % (b, a), '1'], capture_output=True, text=True).stdout.splitlines()[-1]
            rows.append((r['group'], short(r['member']), line))
with open(os.path.join(OUT, 'r11.tsv'), 'w') as f:
    f.write('group\timage\tinstruction\n')
    for row in rows:
        f.write('\t'.join(row) + '\n')
seen = set()
for g, m, line in rows:
    if (g, line) in seen:
        continue
    seen.add((g, line))
    print(g, m[:14], line)
