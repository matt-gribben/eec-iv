#!/usr/bin/env python3
"""EXIT (ABAR0): decode the background timer list 1:5FE3 as the loop 1:8EC4-1:8F47 walks it
(trace/p07.md section 1). Adapted from ataff-definition/tools/ruth_timers.py: EXIT's condition
descriptor holds a one-byte (register) address where RUTH's holds a word (1:8F0C-1:8F15).

usage: python3 -I exit_timers.py EXIT.bin

The list is groups of `flags, count` (flags 00 ends the list, count 00 skips to the next group).
The timers lie one after another from 0x1600 (R36, 1:8EC8); flags bit 1 makes them words
(aligned up), else bytes read sign-extended that saturate at 0xFF. Rate (1:8E6A-1:8EBA):
bit 5 = R3C (1/1024 s, ticks x 128 / 0x5B8D), bit 6 = R28 (1/8 s), else R2A (1 s).
With bit 0 each timer carries condition descriptors `flags', mask, address (byte)`: it counts
while `[address] & mask` is non-zero (bit 3 of flags' clear) or zero (set); bit 4 chains another
descriptor; bit 2 counts down to zero instead of up. Prints one line per timer.
"""
import sys

rom = open(sys.argv[1], "rb").read()
p = 0x5FE3 - 0x2000
addr = 0x1600


def rd():
    global p
    v = rom[p]
    p += 1
    return v


while True:
    f = rd()
    if f == 0:
        break
    n = rd()
    if n == 0:
        continue
    if f & 2:
        addr = (addr + 1) & 0xFFFE
    rate = "1/1024 s" if f & 0x20 else "1/8 s" if f & 0x40 else "1 s"
    for _ in range(n):
        conds = []
        g = f
        if f & 1:
            while True:
                g, mask = rd(), rd()
                a = rd()
                conds.append(f"{'down' if g & 4 else 'up'} while {'zero' if g & 8 else 'set'} [0x{a:02X}] & {mask:02X}")
                if not g & 0x10:
                    break
        kind = "word" if f & 2 else "byte"
        free = ("down" if f & 4 else "up") + " always"
        print(f"0x{addr:04X} {kind} {rate:8} {'; '.join(conds) if conds else free}")
        addr += 2 if f & 2 else 1
