#!/usr/bin/env python3
"""Every instruction in covered listings that names a RAM address, by any of its operand forms.

usage: python3 -I xref.py LISTING_DIR ADDR_HEX [ADDR_HEX ...]

LISTING_DIR holds full0.txt, full8.txt and full9.txt (sdis.py over 2000-FF00 of each code bank,
with a cover file). An address is matched as `[Rbase+off]` for each RAM base register of
census-method.md section 1 (Rd2 = 0280 ... Rec = 1780). A one-byte offset is signed and the
listing prints it unsigned, so `[Rde+ad]` is 0x102D in the short form (index byte de) and
0x112D in the long form (index byte df): the instruction's bytes decide. Also matched:
`[R0+addr]`, and below 0x100 the register itself (`Rxx`; a word operand at the odd address
below it is not matched, and an odd word register is RAM bank 1, not this byte).
Prints `w`/`r` (the destination is the last operand of st*, the first of the others), the run's
count or `.`, and the line. Accesses through a computed pointer are not found.
"""
import re
import sys

BASES = {"d2": 0x280, "d4": 0x380, "d6": 0x680, "d8": 0x880, "da": 0x980, "dc": 0xA80, "de": 0x1080, "e0": 0x1180, "e2": 0x1280, "e4": 0x1380, "e6": 0x1480, "e8": 0x1580, "ea": 0x1680, "ec": 0x1780}
NO_WRITE = ("cmp", "j", "push", "djnz", "call", "scall")
d = sys.argv[1]
for arg in sys.argv[2:]:
    a = int(arg, 16)
    # operand text -> the index byte the instruction must hold (None: the text is unambiguous)
    forms = {f"[R0+{a:x}]": None}
    for r, b in BASES.items():
        off = a - b
        if 0 <= off <= 0x7F or 0xFF < off <= 0x7FFF:
            forms[f"[R{r}+{off:x}]"] = None
        elif -0x80 <= off < 0:
            forms[f"[R{r}+{off & 0xFF:x}]"] = int(r, 16)
        elif 0x80 <= off <= 0xFF:
            forms[f"[R{r}+{off:x}]"] = int(r, 16) | 1
    if a < 0x100:
        forms[f"R{a:x}"] = None
    print(f"== {a:04X}: {' '.join(forms)}")
    for bank in "089":
        for l in open(f"{d}/full{bank}.txt"):
            m = re.match(r"\s*(\d+|\.)\s+(\S+:)\s+([0-9a-f,]+)\s+(.*)", l)
            if not m:
                continue
            raw = [int(x, 16) for x in m.group(3).split(",")]
            text = m.group(4).split(";")[-1].strip()
            parts = text.split(None, 1)
            op = parts[0]
            ops = [o.strip() for o in parts[1].split(",")] if len(parts) > 1 else []
            hit = [i for i, o in enumerate(ops) if o in forms and (forms[o] is None or forms[o] in raw[1:])]
            if not hit:
                continue
            dest = (len(ops) - 1) if op.startswith("st") else 0
            three = op[:3] in ("ad3", "sb3", "an3", "ml3") or op.startswith("sml3")
            modifies = not op.startswith(("ld", "st", "clr")) and not three
            k = ""
            for i in hit:
                if i == dest and not op.startswith(NO_WRITE):
                    k += "wr" if modifies else "w"
                else:
                    k += "r"
            print(f"  {k:3} {m.group(1):>6} {m.group(2)} {text}")
