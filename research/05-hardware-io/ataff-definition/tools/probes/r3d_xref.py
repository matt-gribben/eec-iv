#!/usr/bin/env python3
"""Byte-scan RUTH's code banks for operands that address a RAM or calibration address
(r3-fuel-scaling.md; a scan, so every hit must be checked against an aligned listing).

usage: python3 -I r3d_xref.py RUTH.bin ADDR_HEX ...      (prefix an address with `c` for bank 1)

Forms found: short-indexed on a base register (signed 8-bit offset), long-indexed on a base
register, `[R0+addr]`, and long-indexed on the scratch registers R24-R44. `op` is the byte before
the operand (c3/c7 = a store).
"""
import sys

rom = open(sys.argv[1], "rb").read()
RAM = {0xD2: 0x280, 0xD4: 0x380, 0xD6: 0x680, 0xD8: 0x880, 0xDA: 0x980, 0xDC: 0xA80, 0xDE: 0x1080, 0xE0: 0x1180,
       0xE2: 0x1280, 0xE4: 0x1380, 0xE6: 0x1480, 0xE8: 0x1580, 0xEA: 0x1680, 0xEC: 0x1780}
CAL = {0xF0: 0x2060, 0xF2: 0x2348, 0xF4: 0x25C8, 0xF6: 0x36DE, 0xF8: 0x3EE4, 0xFA: 0x4824, 0xFC: 0x4F56, 0xFE: 0x63F4}
for arg in sys.argv[2:]:
    cal = arg.startswith("c")
    a = int(arg.lstrip("c"), 16)
    pats = []
    for r, b in (CAL if cal else RAM).items():
        d = a - b
        if -128 <= d <= 127:
            pats.append((bytes([r, d & 0xFF]), "short"))
        if 0 <= d <= 0xFFFF:
            pats.append((bytes([r | 1, d & 0xFF, d >> 8]), "long"))
    if not cal:
        pats.append((bytes([0x01, a & 0xFF, a >> 8]), "abs"))
        for rr in range(0x25, 0x47, 2):
            pats.append((bytes([rr, a & 0xFF, a >> 8]), "idx%02x" % (rr - 1)))
    for slot, bank in ((0, 0), (2, 8), (3, 9)):
        seg = rom[slot * 0x10000:(slot + 1) * 0x10000]
        for p, k in pats:
            i = seg.find(p, 0x2000)
            while i >= 0:
                print(f"{arg} {bank}:{i - 1:04X} op={seg[i - 1]:02x} {k} ctx={seg[i - 3:i + len(p) + 2].hex()}")
                i = seg.find(p, i + 1)
