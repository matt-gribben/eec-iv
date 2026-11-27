#!/usr/bin/env python3
"""Linear listing of RUTH (ATAFF) code that steps over inline arguments, so the listing keeps step.

usage: python3 -I ruth_sd.py EEC_DIS RUTH.bin BANK START_HEX END_HEX

Inline arguments (census-method.md section 2, ATAFF-v5r.md "Inline arguments"):
  8:26BA/26AA/26B5/26B0, 8:271D/270D/2718/2713  4 bytes: calibration word (bits 13-15 pick the
      base Rf0+2n, bits 0-12 the offset), then the input's RAM address. Printed resolved.
  8:7A23, 8:7A88, 8:7C08                        2 bytes (a fault word 0x900-0x9EE)
  0:43CB                                        7 bytes
  0:8525/87D5/8857/8961/8994/89C7/8A7B          the count in the stub's byte after its call 8:7EC1
  8:7EC1 (inside those stubs)                   2 bytes
A call from bank 0 or 9 into bank 8 carries the prefix `rombank 8;`; a plain call stays in its bank.
"""
import subprocess
import sys

dis, img, bank, start, end = sys.argv[1], sys.argv[2], int(sys.argv[3], 16), int(sys.argv[4], 16), int(sys.argv[5], 16)
rom = open(img, "rb").read()
SLOT = {0: 0, 1: 1, 8: 2, 9: 3}
BASE = [0x2060, 0x2348, 0x25C8, 0x36DE, 0x3EE4, 0x4824, 0x4F56, 0x63F4]
FN = {0x26BA: "byte fn", 0x26AA: "byte fn, x signed", 0x26B5: "byte fn, y signed", 0x26B0: "byte fn, x and y signed",
      0x271D: "word fn", 0x270D: "word fn, x signed", 0x2718: "word fn, y signed", 0x2713: "word fn, x and y signed"}
STUBS = (0x8525, 0x87D5, 0x8857, 0x8961, 0x8994, 0x89C7, 0x8A7B)


def byte(b, a):
    return rom[SLOT[b] * 0x10000 + a]


def stub_count(a):
    # f2 (pushp); 10 08 ef lo hi (rombank 8; call 7ec1); count
    return byte(0, a + 6)


def inline(target_bank, target):
    if target_bank == 8 and target in FN:
        return 4
    if target_bank == 8 and target in (0x7A23, 0x7A88, 0x7C08):
        return 2
    if target_bank == 8 and target == 0x7EC1:
        return 2
    if target_bank == 0 and target == 0x43CB:
        return 7
    if target_bank == 0 and target in STUBS:
        return stub_count(target)
    return 0


pc = start
while pc < end:
    out = subprocess.run([dis, img, f"{bank:x}:{pc:x}", "600"], capture_output=True, text=True).stdout.splitlines()
    moved = False
    a = pc
    for line in out:
        if line.startswith("#"):
            continue
        a = int(line.split(":")[1], 16)
        if a >= end:
            pc = end
            moved = True
            break
        print(line)
        parts = line.split()
        nbytes = len(parts[1].split(","))
        tb = bank
        ops = parts[2:]
        if ops and ops[0] == "rombank":
            tb = int(ops[1].rstrip(";"), 16)
            ops = ops[2:]
        if len(ops) >= 2 and ops[0] in ("call", "scall"):
            try:
                target = int(ops[1], 16)
            except ValueError:
                continue
            n = inline(tb, target)
            if n:
                p = a + nbytes
                b = [byte(bank, p + i) for i in range(n)]
                text = ",".join(f"{x:02x}" for x in b)
                if n == 4 and target in FN:
                    w, inp = b[0] | b[1] << 8, b[2] | b[3] << 8
                    text += f"   .inline {FN[target]} 1:{BASE[w >> 13] + (w & 0x1FFF):04x} (Rf{(w >> 13) * 2:x}+{w & 0x1FFF:x}), input {inp:04x}"
                else:
                    text += "   .inline"
                print(f"{bank:x}:{p:04x}: {text}")
                pc = p + n
                moved = True
                break
    if not moved:
        pc = a + 1
