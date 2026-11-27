#!/usr/bin/env python3
"""Byte-scan RUTH's code banks for tests and writes of one bit of a register byte
(r3-fuel-scaling.md section 8; a scan, so check each hit against an aligned listing or a
coverage file: a hit inside another instruction is false).

usage: python3 -I r3d_bits.py RUTH.bin REG_HEX BIT
"""
import sys

rom = open(sys.argv[1], "rb").read()
reg, bit = int(sys.argv[2], 16), int(sys.argv[3])
for slot, bank in ((0, 0), (2, 8), (3, 9)):
    seg = rom[slot * 0x10000:(slot + 1) * 0x10000]
    for i in range(0x2000, 0xFFFB):
        b = seg[i]
        if seg[i + 1] == reg and b in (0x30 + bit, 0x38 + bit):
            off = seg[i + 2] - 256 if seg[i + 2] > 127 else seg[i + 2]
            print(f"{bank}:{i:04X} {'jb ' if b & 8 else 'jnb'} B{bit},R{reg:02x} -> {i + 3 + off:04X}")
        if seg[i + 2] == reg and b == 0x91 and seg[i + 1] >> bit & 1:
            print(f"{bank}:{i:04X} orb R{reg:02x},{seg[i + 1]:02x}")
        if seg[i + 2] == reg and b == 0x71 and not seg[i + 1] >> bit & 1:
            print(f"{bank}:{i:04X} an2b R{reg:02x},{seg[i + 1]:02x}")
        if b == 0xB0 and seg[i + 1] == reg:
            print(f"{bank}:{i:04X} ldb R{seg[i + 2]:02x},R{reg:02x} (copy)")
