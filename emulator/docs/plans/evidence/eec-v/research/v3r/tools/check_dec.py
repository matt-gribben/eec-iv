"""Check dec65 against the pinned eec-dis: linear sweeps of several banks, compare length and target.
Usage: python3 -I check_dec.py"""
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import Image, DIS, CAL  # noqa: E402
from dec65 import decode  # noqa: E402

LINE = re.compile(r'^([0-9a-f]):([0-9a-f]{4}): ((?:[0-9a-f]{2},)*[0-9a-f]{2})\s*(.*)$')
TGT = re.compile(r'\b([0-9a-f]{4})\b')

CASES = [('ATAFF/roms/RUTH.bin', b, 0x2000, 6000) for b in (0, 8, 9)] + \
        [('CDAN4/roms/BBS4.BIN', b, 0x2000, 6000) for b in (1, 8)] + \
        [('P3MA/roms/P3M.bin', 8, 0x2000, 6000), ('NGIC9/roms/12AF_NGIC9A5.256k.bin', 0, 0x2000, 4000)]


def main():
    bad = n = 0
    for rel, b, start, cnt in CASES:
        p = os.path.join(CAL, rel)
        im = Image('x', 'x-x', p)
        out = subprocess.run([DIS, p, '%x:%x' % (b, start), str(cnt)], capture_output=True, text=True).stdout
        for l in out.splitlines():
            m = LINE.match(l)
            if not m:
                continue
            a = int(m.group(2), 16)
            bys = m.group(3).split(',')
            ins = decode(lambda x: im.byte(b, x), a)
            n += 1
            ok = ins.len == len(bys)
            text = m.group(4)
            if ok and ins.target is not None and ins.kind in ('sjmp', 'scall', 'jump', 'call', 'jcc', 'jbit', 'djnz'):
                ok = ('%04x' % ins.target) in text
            if ok and text.startswith('!') != (ins.kind == 'ill'):
                ok = False
            if not ok:
                bad += 1
                if bad < 20:
                    print('MISMATCH', rel, '%x:%04x' % (b, a), m.group(3), text, ins)
    print('checked', n, 'mismatches', bad)


if __name__ == '__main__':
    main()
