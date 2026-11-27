#!/usr/bin/env python3
"""Linear listing of RUTH code that steps over inline arguments and marks what a run executed.

usage: python3 -I sdis.py EEC_DIS IMAGE BANK START_HEX END_HEX [COVER.txt]

Inline arguments (census-method.md section 2): 4 bytes after a call to a function lookup in
bank 8 (26BA/26AA/26B5/26B0, 271D/270D/2718/2713), 2 after 8:7A23/7A88/7C08, 7 after 0:43CB.
COVER.txt is the probe's cover file (`bank:pc count` per line, tools/probes/probe_ruth_r2d.rs):
each line is prefixed with the count, or `.` when the run never executed it. Where a covered
address falls inside a decoded instruction the listing restarts on it (other inline data).
A function-lookup call prints its inline words resolved: the bank-1 address and the input.
"""
import bisect
import subprocess
import sys

dis, img, bank, start, end = sys.argv[1], sys.argv[2], int(sys.argv[3], 16), int(sys.argv[4], 16), int(sys.argv[5], 16)
rom = open(img, "rb").read()
SLOT = {0: 0, 1: 1, 8: 2, 9: 3}
BASE = [0x2060, 0x2348, 0x25C8, 0x36DE, 0x3EE4, 0x4824, 0x4F56, 0x63F4]
FN = {0x26BA: "bfn", 0x26AA: "bfn xs", 0x26B5: "bfn ys", 0x26B0: "bfn xs ys", 0x271D: "wfn", 0x270D: "wfn xs", 0x2718: "wfn ys", 0x2713: "wfn xs ys"}
TWO = {0x7A23, 0x7A88, 0x7C08}
cover = {}
if len(sys.argv) > 6:
    for l in open(sys.argv[6]):
        a, n = l.split()
        b, p = a.split(":")
        if int(b, 16) == bank:
            cover[int(p, 16)] = int(n)
covered = sorted(cover)


def byte(a):
    return rom[SLOT[bank] * 0x10000 + a]


pc = start
while pc < end:
    out = subprocess.run([dis, img, f"{bank:x}:{pc:x}", "300"], capture_output=True, text=True).stdout.splitlines()[1:]
    nxt = None
    a, n = pc, 1
    for line in out:
        f = line.split()
        a = int(f[0].split(":")[1], 16)
        if a >= end:
            nxt = end
            break
        n = len(f[1].split(","))
        i = bisect.bisect_right(covered, a)
        if cover and a not in cover and i < len(covered) and covered[i] < a + n:
            print(f"        {bank:x}:{a:04x}: .data (resync on executed {covered[i]:04x})")
            nxt = covered[i]
            break
        mark = f"{cover[a]:7d}" if a in cover else "      ."
        print(f"{mark} {line}" if cover else line)
        text = line.split(None, 2)[2] if len(f) > 2 else ""
        tb = bank
        if "rombank" in text:
            tb = int(text.split("rombank")[1].split(";")[0], 16)
        if "call" in text:
            try:
                tgt = int(text.split()[-1], 16)
            except ValueError:
                continue
            skip = 0
            if tb == 8 and tgt in FN:
                w1 = byte(a + n) | byte(a + n + 1) << 8
                w2 = byte(a + n + 2) | byte(a + n + 3) << 8
                print(f"        {bank:x}:{a + n:04x}: .inline {FN[tgt]} 1:{BASE[w1 >> 13] + (w1 & 0x1FFF):04X} input {w2:04X}")
                skip = 4
            elif tb == 8 and tgt in TWO:
                w1 = byte(a + n) | byte(a + n + 1) << 8
                print(f"        {bank:x}:{a + n:04x}: .inline word {w1:04X}")
                skip = 2
            elif tb == 0 and tgt == 0x43CB:
                print(f"        {bank:x}:{a + n:04x}: .inline 7 bytes " + " ".join(f"{byte(a + n + k):02x}" for k in range(7)))
                skip = 7
            if skip:
                nxt = a + n + skip
                break
    else:
        nxt = a + n
    pc = nxt
