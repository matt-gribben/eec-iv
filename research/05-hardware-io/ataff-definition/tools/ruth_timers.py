#!/usr/bin/env python3
"""RUTH (ATAFF): decode the background timer list 1:8394 as the loop 0:729D-0:7323 walks it
(r2-io-monitors.md, "Timers").

usage: python3 -I ruth_timers.py RUTH.bin

The list is groups of `flags, count` (flags 00 ends the list, count 00 skips to the next group).
The timers lie one after another from 0x16B8 (R36); flags bit 1 makes them words (aligned up),
else signed bytes. Rate: bit 5 = R3C (1/1024 s), bit 6 = R28 (1/8 s), else R2A (1 s) (0:7234-728F).
With bit 0 each timer carries condition descriptors `flags', mask, address (word)`: it counts while
`[address] & mask` is non-zero (bit 3 of flags' clear) or zero (set); bit 4 chains another
descriptor, applied after the first; bit 2 counts down to zero instead of up to the type
maximum. Prints one line per timer.
"""
import sys

rom = open(sys.argv[1], "rb").read()
p = 0x10000 + 0x8394
addr = 0x16B8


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
                a = rd() | rd() << 8
                conds.append(f"{'down' if g & 4 else 'up'} while {'zero' if g & 8 else 'set'} [0x{a:04X}] & {mask:02X}")
                if not g & 0x10:
                    break
        kind = "word" if f & 2 else "byte"
        free = ("down" if f & 4 else "up") + " always"
        print(f"0x{addr:04X} {kind} {rate:8} {'; '.join(conds) if conds else free}")
        addr += 2 if f & 2 else 1
