#!/usr/bin/env python3
"""Linear listing of RUTH (ATAFF) code that steps over inline arguments and resolves the
base-register operands (census-method.md section 2; r2-io-monitors.md "Tools").

usage: python3 -I ruthdis.py EEC_DIS RUTH.bin BANK START_HEX END_HEX

Inline arguments stepped over:
  4 bytes after the function lookups 8:26BA/26AA/26B5/26B0/271D/270D/2718/2713 (calibration
    word: bits 13-15 pick Rf0+2n, bits 0-12 the offset; then the input's RAM address);
  2 bytes after the fault-flag helpers 8:7A23/7A88/7C08;
  3/7/4/6/9/9/9 bytes after the copy stubs 0:8525/87D5/8857/8961/8994/89C7/8A7B;
  7 bytes after 0:43CB.
Each `[Rxx+d]` operand on a RAM base (Rd2-Rec) or a calibration base (Rf0-Rfe) gets its absolute
address appended as `{0x....}` or `{1:....}`; the short form's 8-bit displacement is signed, the
long form's 16-bit displacement is not (the instruction bytes tell them apart).
"""
import re
import subprocess
import sys

RAM = {0xD2: 0x0280, 0xD4: 0x0380, 0xD6: 0x0680, 0xD8: 0x0880, 0xDA: 0x0980, 0xDC: 0x0A80, 0xDE: 0x1080,
       0xE0: 0x1180, 0xE2: 0x1280, 0xE4: 0x1380, 0xE6: 0x1480, 0xE8: 0x1580, 0xEA: 0x1680, 0xEC: 0x1780}
CAL = {0xF0: 0x2060, 0xF2: 0x2348, 0xF4: 0x25C8, 0xF6: 0x36DE, 0xF8: 0x3EE4, 0xFA: 0x4824, 0xFC: 0x4F56, 0xFE: 0x63F4}
FN = {0x26BA, 0x26AA, 0x26B5, 0x26B0, 0x271D, 0x270D, 0x2718, 0x2713}
FLAG = {0x7A23, 0x7A88, 0x7C08}
STUB = {0x8525: 3, 0x87D5: 7, 0x8857: 4, 0x8961: 6, 0x8994: 9, 0x89C7: 9, 0x8A7B: 9, 0x43CB: 7}
SLOT = {0: 0, 1: 1, 8: 2, 9: 3}


def resolve(text):
    """Append the absolute address to each `[Rxx+d]` on a known base. The long-indexed form
    (the base byte odd in the encoding, a 16-bit displacement) is unsigned; the short form's
    8-bit displacement is signed. The listing prints both alike, so the bytes decide."""
    parts = text.split(None, 2)
    raw = [int(b, 16) for b in parts[1].split(",")] if len(parts) > 1 and "," in parts[1] else []

    def one(m):
        r, d = int(m.group(1), 16), m.group(2)
        v = int(d, 16)
        long_form = any(raw[i] == (r | 1) and raw[i + 1] == (v & 0xFF) and raw[i + 2] == (v >> 8) for i in range(len(raw) - 2))
        if not long_form and v >= 0x80:
            v -= 0x100
        if r in RAM:
            return f"{m.group(0)}{{0x{(RAM[r] + v) & 0xFFFF:04X}}}"
        if r in CAL:
            return f"{m.group(0)}{{1:{(CAL[r] + v) & 0xFFFF:04X}}}"
        return m.group(0)
    return re.sub(r"\[R([0-9a-f]{2})\+([0-9a-f]+)\]", one, text)


def main():
    dis, img, bank, start, end = sys.argv[1], sys.argv[2], int(sys.argv[3], 16), int(sys.argv[4], 16), int(sys.argv[5], 16)
    rom = open(img, "rb").read()

    def byte(a):
        return rom[SLOT[bank] * 0x10000 + a]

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
                return
            print(resolve(line))
            body = line.split(None, 2)
            nbytes = len(body[1].split(","))
            m = re.search(r"(?:rombank ([0-9a-f]+); )?s?call\s+([0-9a-f]{4})$", line.rstrip())
            if not m:
                continue
            tb = int(m.group(1), 16) if m.group(1) else bank
            t = int(m.group(2), 16)
            p = a + nbytes
            n = 0
            note = ""
            if tb == 8 and t in FN:
                n = 4
                w, x = byte(p) | byte(p + 1) << 8, byte(p + 2) | byte(p + 3) << 8
                note = f".inline fn 1:{CAL[0xF0 + 2 * (w >> 13)] + (w & 0x1FFF):04X}, input 0x{x:04X}"
            elif tb == 8 and t in FLAG:
                n = 2
                note = f".inline flag word 0x{byte(p) | byte(p + 1) << 8:04X}"
            elif tb == 0 and t in STUB:
                n = STUB[t]
                note = ".inline " + " ".join(f"{byte(p + i):02x}" for i in range(n))
            if n:
                print(f"{bank:x}:{p:04x}: {note}")
                pc = p + n
                moved = True
                break
        if not moved:
            pc = max(a + 1, pc + 1)


main()
