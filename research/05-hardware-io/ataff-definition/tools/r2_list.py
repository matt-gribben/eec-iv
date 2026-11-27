#!/usr/bin/env python3
"""Linear listing of RUTH (ATAFF) code that steps over inline call arguments and names what the
operands address (census-method.md sections 1 and 2).

usage: python3 -I r2_list.py EEC_DIS IMAGE BANK START_HEX END_HEX [COVERAGE]

- A call to a function lookup (8:26BA/26AA/26B5/26B0, 8:271D/270D/2718/2713) is followed by 4
  inline bytes: the calibration word (bits 13-15 pick Rf0+2n, bits 0-12 the offset) and the input
  address. 8:7A23/7A88/7C08 take 2 inline bytes and 0:43CB takes 7.
- `[Rf0..Rfe+off]` operands get their bank-1 address and the bytes there; `[Rd2..Rec+off]`
  operands get their RAM address (a short-indexed offset is a signed byte, so `[Re4+94]` with
  Re4 = 0x1380 is 0x1314).
- COVERAGE: a file of executed `bank:pc` lines (probes/probe_ruth_r2.rs, PROBE_OUT); executed
  lines are marked `*`.
"""
import re
import subprocess
import sys

dis, img, bank = sys.argv[1], sys.argv[2], sys.argv[3]
start, end = int(sys.argv[4], 16), int(sys.argv[5], 16)
cov = set(open(sys.argv[6]).read().split()) if len(sys.argv) > 6 else None
rom = open(img, "rb").read()
SLOT = {"0": 0, "1": 1, "8": 2, "9": 3}
CAL = {0xF0: 0x2060, 0xF2: 0x2348, 0xF4: 0x25C8, 0xF6: 0x36DE, 0xF8: 0x3EE4, 0xFA: 0x4824, 0xFC: 0x4F56, 0xFE: 0x63F4}
RAM = {0xD2: 0x280, 0xD4: 0x380, 0xD6: 0x680, 0xD8: 0x880, 0xDA: 0x980, 0xDC: 0xA80, 0xDE: 0x1080, 0xE0: 0x1180,
       0xE2: 0x1280, 0xE4: 0x1380, 0xE6: 0x1480, 0xE8: 0x1580, 0xEA: 0x1680, 0xEC: 0x1780}
FN = {"26ba": "byte fn", "26aa": "byte fn, x signed", "26b5": "byte fn, y signed", "26b0": "byte fn, both signed",
      "271d": "word fn", "270d": "word fn, x signed", "2718": "word fn, y signed", "2713": "word fn, both signed"}
TWO = {"7a23", "7a88", "7c08"}


def byte(b, a):
    return rom[SLOT[b] * 0x10000 + a]


def cal(a):
    return f"1:{a:04X}={byte('1', a):02X} {byte('1', a + 1):02X}"


def note(text, raw):
    out = []
    for m in re.finditer(r"\[R([0-9a-f]{2})\+([0-9a-f]+)\]", text):
        r, off = int(m.group(1), 16), int(m.group(2), 16)
        # A short-indexed offset is a signed byte (the base register byte is even); a long one
        # (base register byte odd) is 16 bits.
        if 0x80 <= off <= 0xFF and not any(raw[i] == (r | 1) and raw[i + 1] == off and raw[i + 2] == 0 for i in range(len(raw) - 2)):
            off -= 0x100
        if r in CAL:
            out.append(cal(CAL[r] + off))
        elif r in RAM:
            out.append(f"ram {RAM[r] + off:04X}")
    for m in re.finditer(r"\[R(f[0-9a-f])\]", text):
        out.append(cal(CAL[int(m.group(1), 16)]))
    return ("   ; " + ", ".join(out)) if out else ""


pc = start
while pc < end:
    lines = subprocess.run([dis, img, f"{bank}:{pc:x}", "300"], capture_output=True, text=True).stdout.splitlines()
    moved = False
    a = pc
    for line in lines:
        m = re.match(r"([0-9a-f]):([0-9a-f]{4}): (\S+)\s+(.*)", line)
        if not m:
            continue
        a = int(m.group(2), 16)
        if a >= end:
            pc, moved = end, True
            break
        nbytes = len(m.group(3).split(","))
        text = m.group(4)
        mark = "" if cov is None else ("*" if f"{bank.upper()}:{a:04X}" in cov else " ")
        print(f"{mark}{line}{note(text, [int(x, 16) for x in m.group(3).split(',')])}")
        c = re.search(r"(?:rombank ([0-9a-f]); )?s?call\s+([0-9a-f]{4})", text)
        if c:
            tb, target = c.group(1) or bank, c.group(2)
            skip = 4 if (tb == "8" and target in FN) else 2 if (tb == "8" and target in TWO) else 7 if (tb == "0" and target == "43cb") else 0
            if skip:
                p = a + nbytes
                b = [byte(bank, p + i) for i in range(skip)]
                hx = ",".join(f"{x:02x}" for x in b)
                if skip == 4:
                    w = b[0] | b[1] << 8
                    ca = CAL[0xF0 + 2 * (w >> 13)] + (w & 0x1FFF)
                    print(f"{mark}{bank}:{p:04x}: {hx}   .inline {FN[target]} 1:{ca:04X}, input {b[2] | b[3] << 8:04X}")
                else:
                    print(f"{mark}{bank}:{p:04x}: {hx}   .inline")
                pc, moved = p + skip, True
                break
    if not moved:
        pc = a + 1
