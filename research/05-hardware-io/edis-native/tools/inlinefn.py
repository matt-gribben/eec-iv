#!/usr/bin/env python3
"""List every inline-argument function lookup in ANY1: caller, function address, input address.
usage: inlinefn.py IMAGE LISTING"""
import sys, re
img = open(sys.argv[1], 'rb').read()
b = lambda a: img[a - 0x2000]
BASES = {0xF0: 0xC000, 0xF2: 0xC2EC, 0xF4: 0xC4C6, 0xF6: 0xCBEA, 0xF8: 0xCE6C, 0xFA: 0xD44C, 0xFC: 0xD6FC, 0xFE: 0xD710}
ENTRY = {0x61af: ('byte', 'xs'), 0x61b4: ('byte', 'xs ys'), 0x61b7: ('byte', 'ys'), 0x61ba: ('byte', ''),
         0x6225: ('word', 'xs'), 0x622a: ('word', 'xs ys'), 0x622d: ('word', 'ys'), 0x6230: ('word', '')}
for l in open(sys.argv[2]):
    m = re.match(r'^([0-9a-f]{4}): \S+\s+(call|scall)\s+([0-9a-f]+)', l)
    if not m: continue
    tgt = int(m.group(3), 16)
    if tgt not in ENTRY: continue
    pc = int(m.group(1), 16)
    ln = 3 if m.group(2) == 'call' else 2
    a = pc + ln
    lo, hi = b(a), b(a + 1)
    base = BASES.get(0xF0 + (hi >> 4))
    fn = (base + (lo | (hi & 0x0F) << 8)) & 0xFFFF if base is not None else None
    inp = b(a + 2) | b(a + 3) << 8
    w, s = ENTRY[tgt]
    print('%04x fn %s %s %-5s input %04x' % (pc, ('%04x' % fn) if fn is not None else '????', w, s or 'uu', inp))
