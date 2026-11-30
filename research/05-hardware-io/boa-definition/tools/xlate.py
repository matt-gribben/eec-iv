#!/usr/bin/env python3
"""Translate addresses from one image of a code family to its revision.

A library for the BABY port (`port_baby.py`) and a command line:

    xlate.py A.bin B.bin AB_linear.addr AB.map ADDR...

prints each address's counterpart in B and how it was found:
  code (0x2000-0xBFFF)        the linear-listing alignment (`align2.py` .addr file): the aligned
                              instruction, or the nearest aligned one before it plus the offset;
  calibration (0xC000-0xDFFF) a byte-level alignment of the two calibration areas (difflib on
                              the bytes): the byte at the same place in an equal run, or `?` when
                              the byte is in a changed or inserted run;
  RAM (0x0100-0x07FF)         the operand map (`align2.py` .map file) when the aligned code uses
                              the address, else the address itself (unused by aligned code).
Registers (below 0x0100) map to themselves (every aligned register operand does, GTAS4.md 1).
"""
import bisect
import difflib
import re
import sys


class Xlate:
    def __init__(self, a_bin, b_bin, linear_addr, opmap):
        self.a = open(a_bin, 'rb').read()
        self.b = open(b_bin, 'rb').read()
        self.code = {}
        for l in open(linear_addr):
            x, y = l.split()
            self.code[int(x, 16)] = int(y, 16)
        self.keys = sorted(self.code)
        self.ram = {}
        for l in open(opmap):
            m = re.match(r'^([0-9A-F]{4})\s+-> ([0-9A-F]{4}) x(\d+)', l)
            if m:
                k = int(m.group(1), 16)
                if 0x0100 <= k < 0x0800:
                    self.ram[k] = int(m.group(2), 16)
        ga, gb = self.a[0xC000 - 0x2000:], self.b[0xC000 - 0x2000:]
        sm = difflib.SequenceMatcher(None, ga, gb, autojunk=False)
        self.cal = {}
        for blk in sm.get_matching_blocks():
            for k in range(blk.size):
                self.cal[0xC000 + blk.a + k] = 0xC000 + blk.b + k

    def __call__(self, a):
        if a < 0x0100:
            return a, 'register'
        if a < 0x0800:
            return self.ram.get(a, a), 'ram map' if a in self.ram else 'ram same'
        if a < 0xC000:
            if a in self.code:
                return self.code[a], 'code'
            i = bisect.bisect_right(self.keys, a) - 1
            k = self.keys[i]
            return self.code[k] + a - k, 'code +%d' % (a - k)
        if a in self.cal:
            return self.cal[a], 'cal'
        return None, 'cal changed'


if __name__ == '__main__':
    x = Xlate(*sys.argv[1:5])
    for s in sys.argv[5:]:
        b, how = x(int(s, 16))
        print('%s -> %s (%s)' % (s, '?' if b is None else '0x%04X' % b, how))
