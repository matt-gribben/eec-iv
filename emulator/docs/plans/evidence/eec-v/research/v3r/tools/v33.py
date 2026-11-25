"""V3.3 pre-check: the pinned eec-dis against dantob's NGIC9_lst.txt at the reset path and the
vector stubs of NGIC9A5 (NGIC9.bin is byte-identical to 12AF_NGIC9A5.256k.bin).

Regions (from the listing itself):
  reset    8:2000-2004 and the first N instruction lines from 8:2597 (the reset jump's target)
  vectors  the 40 vector words of each bank (n:2010-205F): listing 'vect' lines
  stubs    8:2072-20F0 (3-byte ljmp stubs), 0:2060-2127 and 9:2060-2127 (rombank 8; jump),
           1:86A4-876B (rombank 8; jump)
Each listing instruction line is compared with eec-dis started at the same bank:addr (1 instr):
bytes, and mnemonic after the format map below. SAD prints the ROMBANK prefix '10 nn' as its
own line 'bank n' and the instruction at +2; eec-dis prints one line 'rombank n; <ins>'.
Vector words: SAD 'vect T' against the little-endian word at the address.
Usage: python3 -I v33.py LISTING IMAGE [N]
"""
import re
import subprocess
import sys

sys.path.insert(0, __file__.rsplit('/', 1)[0])
from common import DIS  # noqa: E402

LINE = re.compile(r'^([0-9a-f])([0-9a-f]{4}): ([0-9a-f,]+)\s+(\S+)\s*(\S*)')
MAP = {'ldzbw': 'ldzbw', 'ljmp': 'jump', 'lcall': 'call'}


def listing(path):
    out = []
    with open(path, encoding='latin-1') as f:
        for ln in f:
            m = LINE.match(ln)
            if m:
                out.append((int(m.group(1), 16), int(m.group(2), 16), m.group(3), m.group(4), m.group(5)))
    return out


def dis(img, b, a):
    o = subprocess.run([DIS, img, '%x:%x' % (b, a), '1'], capture_output=True, text=True).stdout.splitlines()[-1]
    m = re.match(r'^([0-9a-f]):([0-9a-f]{4}): ([0-9a-f,]+)\s*(.*)$', o)
    return m.group(3), m.group(4).strip()


def main():
    lst, img = sys.argv[1], sys.argv[2]
    n = int(sys.argv[3]) if len(sys.argv) > 3 else 60
    L = listing(lst)
    want = []
    i0 = next(i for i, x in enumerate(L) if x[0] == 8 and x[1] == 0x2597)
    want += [x for x in L if x[0] == 8 and 0x2000 <= x[1] <= 0x2004 and x[3] != '???']
    want += [x for x in L[i0:i0 + n]]
    for x in L:
        b, a = x[0], x[1]
        if (0x2010 <= a < 0x2060) or (b == 8 and 0x2072 <= a < 0x20F0) or (b in (0, 9) and 0x2060 <= a < 0x2128) \
                or (b == 1 and 0x86A4 <= a < 0x876C):
            want.append(x)
    ok = bad = 0
    pend = None
    report = []
    for (b, a, bys, mn, arg) in want:
        if mn == 'bank':
            pend = (b, a, bys)
            continue
        if mn == 'vect':
            w = bytes(int(h, 16) for h in bys.split(','))
            t = int(arg, 16) & 0xFFFF
            good = (w[0] | w[1] << 8) == t
            ok += good
            bad += not good
            if not good:
                report.append('VECT %x:%04x %s %s' % (b, a, bys, arg))
            continue
        start, sbys = a, bys
        if pend and pend[0] == b and pend[1] == a - 2:
            start, sbys = a - 2, pend[2] + ',' + bys
        pend = None
        dbys, dtext = dis(img, b, start)
        dm = dtext.split(';')[-1].split()[0] if dtext else ''
        good = dbys == sbys and (MAP.get(mn, mn) == dm or mn.rstrip('w') == dm.rstrip('w'))
        ok += good
        bad += not good
        if not good:
            report.append('DIFF %x:%04x listing %s %s %s | eec-dis %s %s' % (b, start, sbys, mn, arg, dbys, dtext))
    print('compared %d lines: %d agree, %d differ' % (ok + bad, ok, bad))
    for r in report[:60]:
        print('  ' + r)


if __name__ == '__main__':
    main()
