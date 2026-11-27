#!/usr/bin/env python3
"""Linear listing of ANY1-family code that steps over the inline arguments of the function
lookups: a call to 0x61AF, 0x61BA, 0x6225 or 0x6230 is followed by a table word and an input
address, 4 bytes (ANY1.md section 9.6, tools/inlinefn.py). eec-dis alone reads those bytes as
opcodes and loses step.

usage: sd.py EEC_DIS IMAGE START_HEX END_HEX
"""
import subprocess
import sys

dis, img, start, end = sys.argv[1], sys.argv[2], int(sys.argv[3], 16), int(sys.argv[4], 16)
rom = open(img, "rb").read()
base = 0x2000
INLINE = {"61af", "61ba", "6225", "6230"}
pc = start
while pc < end:
    out = subprocess.run([dis, img, f"{pc:x}", "400"], capture_output=True, text=True).stdout.splitlines()
    moved = False
    a = pc
    for line in out:
        a = int(line.split(":")[0], 16)
        if a >= end:
            pc = end
            moved = True
            break
        print(line)
        parts = line.split()
        nbytes = len(parts[1].split(","))
        if len(parts) >= 4 and parts[2] in ("call", "scall") and parts[3] in INLINE:
            p = a + nbytes
            b = rom[p - base : p - base + 4]
            w = b[0] | b[1] << 8
            print(f"{p:04x}: {b[0]:02x},{b[1]:02x},{b[2]:02x},{b[3]:02x}         .inline fn word {w:04x}, input {b[2] | b[3] << 8:04x}")
            pc = p + 4
            moved = True
            break
    if not moved:
        pc = a + 1
