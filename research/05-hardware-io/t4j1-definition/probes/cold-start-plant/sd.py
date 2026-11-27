#!/usr/bin/env python3
"""eec-dis with a resync after T4J1's inline-argument lookup calls.
usage: sd.py <eec-dis> <rom> <start_hex> <end_hex>
The stubs 0x74AF/0x74B4/0x74BA (byte functions) and 0x7525/0x752A/0x7530 (word functions) pop
their return address and read 4 inline bytes: a word (high nibble n picks the base register
R(f0+n), low 12 bits the offset) and the input's address."""
import subprocess, sys, re
dis, rom, start, end = sys.argv[1], sys.argv[2], int(sys.argv[3], 16), int(sys.argv[4], 16)
img = open(rom, "rb").read()
B = {0x0: 0xD992, 0x2: 0xDBBA, 0x4: 0xDD88, 0x6: 0xE6E6, 0x8: 0xEA42, 0xA: 0xEF44, 0xC: 0xF1DA, 0xE: 0xFD2C}
STUBS = {0x74AF: "fn8u", 0x74B4: "fn8ss", 0x74B7: "fn8sy", 0x752D: "fn16sy", 0x74BA: "fn8", 0x7525: "fn16u", 0x752A: "fn16ss", 0x7530: "fn16"}
pc = start
while pc < end:
    out = subprocess.run([dis, rom, "%x" % pc, "200"], capture_output=True, text=True).stdout.splitlines()
    moved = False
    for line in out:
        m = re.match(r"([0-9a-f]{4}): ([0-9a-f,]+)\s+(.*)", line)
        if not m:
            continue
        a = int(m.group(1), 16)
        if a >= end:
            pc = end
            moved = True
            break
        n = len(m.group(2).split(","))
        print(line)
        c = re.match(r"s?call\s+([0-9a-f]{4})", m.group(3))
        if c and int(c.group(1), 16) in STUBS:
            p = a + n
            b = img[p - 0x2000:p - 0x2000 + 4]
            w = b[0] | b[1] << 8
            tab = B[w >> 12] + (w & 0xFFF)
            inp = b[2] | b[3] << 8
            print("%04x: %s   .inline %s table 0x%04X input 0x%04X" % (p, ",".join("%02x" % x for x in b), STUBS[int(c.group(1), 16)], tab, inp))
            pc = p + 4
            moved = True
            break
        pc = a + n
        moved = True
    if not moved:
        break
