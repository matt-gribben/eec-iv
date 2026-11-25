"""Validate the sandbox on inline counts already known (SAD #args for NGIC9A5, RUTH 0:43CB,
CDAN6 8:264e/8:7a5b/8:4669, P3M helpers). Usage: python3 -I sbtest.py"""
import os
import sys
from collections import Counter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import Image, CAL  # noqa: E402
from dec65 import decode  # noqa: E402
from sb65 import SB  # noqa: E402


def call_sites(im, tbank, target, banks=None):
    """Byte scan for call/scall to target (plain in tbank, or rombank tbank; call from other banks)."""
    out = []
    for b in (banks or sorted(im.banks)):
        buf = im.banks[b]
        for a in range(0x2000, 0xFFF0):
            ins = decode(lambda x: buf[x & 0xFFFF], a)
            if ins.kind not in ('call', 'scall') or ins.target != target:
                continue
            dst = ins.rombank if ins.rombank is not None else b
            if dst == tbank:
                out.append((b, a, ins.len))
    return out


def test(rel, tbank, target, expect, maxsites=40, banked=True):
    im = Image('x', 'x-x', os.path.join(CAL, rel))
    sites = call_sites(im, tbank, target)
    res = Counter()
    ex = []
    for (b, a, ln) in sites[:maxsites]:
        r = SB(im, banked).run_call(tbank, target, b, a + ln)
        res[r] += 1
        if len(ex) < 2 and r != ('ret', expect):
            ex.append(('%x:%04x' % (b, a), r))
    print('%-40s %x:%04x expect %s: %d sites, %s %s' % (rel, tbank, target, expect, len(sites), dict(res), ex))


if __name__ == '__main__':
    test('ATAFF/roms/RUTH.bin', 0, 0x43cb, 7)
    ng = 'NGIC9/roms/12AF_NGIC9A5.256k.bin'
    for t, n in [(0x420d, 8), (0x4258, 6), (0x4295, 6), (0x42e5, 4), (0x42e8, 6), (0x432d, 4), (0x435d, 8),
                 (0x4b0e, 2), (0x4b13, 2), (0x4b7f, 2), (0x513b, 2), (0x51cc, 4), (0x5321, 2)]:
        test(ng, 0, t, n)
    for t in (0x4653, 0x4659, 0x465e, 0x4663, 0x46fd, 0x4703, 0x4708, 0x470d):
        test(ng, 8, t, 4)
    j = 'CDAN6/roms/JJE1.BIN'
    test(j, 8, 0x264e, 4)
    test(j, 8, 0x7a5b, 2)
    test(j, 8, 0x4669, 7)
    p = 'P3MA/roms/P3M.bin'
    for t, n in [(0x3107, 2), (0x30F5, 4), (0x323F, 4), (0x3418, 4), (0x341B, 6), (0x3410, 6), (0x3457, 2)]:
        test(p, 8, t, n, banked=False)
