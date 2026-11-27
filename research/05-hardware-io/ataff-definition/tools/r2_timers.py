#!/usr/bin/env python3
"""Decodes RUTH's background timer table (1:8394, walked by 0:729D-0:7323; r2-fuel-air.md).

usage: python3 -I r2_timers.py IMAGE

The table is a list of groups. A group is a flags byte (0 ends the table) and a count byte, then
per timer nothing, or (flags bit 0) one or more 4-byte conditions: flags, mask, RAM address (2).
Timers are laid out in RAM from 0x16B8 in table order (a word timer is aligned to an even address).
Flags: bit 0 a condition follows; bit 1 word timer (else byte); bit 2 counts down; bit 3 the timer
runs while the masked byte is zero (else while it is non-zero); bit 4 another condition follows;
bit 5 time base R3C, bit 6 time base R28, neither: R2A (0:7245-0:728F).
"""
import sys

rom = open(sys.argv[1], "rb").read()
p = 0x10000 + 0x8394
ram = 0x16B8


def base(f):
    return "R3C" if f & 0x20 else "R28" if f & 0x40 else "R2A"


while True:
    flags = rom[p]
    p += 1
    if flags == 0:
        break
    count = rom[p]
    p += 1
    for _ in range(count):
        f = flags
        if f & 2:
            ram = (ram + 1) & 0xFFFE
        conds = []
        if f & 1:
            while True:
                f, mask, addr = rom[p], rom[p + 1], rom[p + 2] | rom[p + 3] << 8
                p += 4
                conds.append(f"{'while zero' if f & 8 else 'while set '} [{addr:04X}] & {mask:02X} ({'down' if f & 4 else 'up'})")
                if not f & 0x10:
                    break
        kind = "word" if flags & 2 else "byte"
        print(f"{ram:04X} {kind} base {base(flags)} {'down' if flags & 4 else 'up  '} " + ("; ".join(conds) if conds else "free running"))
        ram += 2 if flags & 2 else 1
print(f"table ends at 1:{p - 0x10000 - 1:04X}")
