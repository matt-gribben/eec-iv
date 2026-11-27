#!/usr/bin/env python3
"""What a block of code hands to the rest of the program in a run.

usage: python3 -I outflow.py LISTING_DIR BANK:START-END [BANK:START-END ...]

LISTING_DIR holds full0.txt, full8.txt and full9.txt (sdis.py with a cover file). The ranges
are the block (for task 81: its routines). Prints every RAM byte that an executed instruction
inside the block writes and an executed instruction outside the block reads, with both sides.
Operands: `[Rbase+off]` through the RAM base registers (short offsets signed, by the index
byte), `[R0+addr]`, and direct registers 0x50-0xCF (the flag bytes; scratch registers below
0x50 are left out). Word instructions cover two bytes. Bit tests (`jb Bn,Rxx`) are reads.
Accesses through a computed pointer are not seen, so the list is a lower bound.
"""
import collections
import re
import sys

BASES = {"d2": 0x280, "d4": 0x380, "d6": 0x680, "d8": 0x880, "da": 0x980, "dc": 0xA80, "de": 0x1080, "e0": 0x1180, "e2": 0x1280, "e4": 0x1380, "e6": 0x1480, "e8": 0x1580, "ea": 0x1680, "ec": 0x1780}
NO_WRITE = ("cmp", "j", "push", "djnz", "call", "scall")
d = sys.argv[1]
ranges = []
for r in sys.argv[2:]:
    b, se = r.split(":")
    s, e = se.split("-")
    ranges.append((b, int(s, 16), int(e, 16)))


def addr_of(o, raw):
    m = re.fullmatch(r"\[R([0-9a-f]+)\+([0-9a-f]+)\]", o)
    if m:
        r, off = m.group(1), int(m.group(2), 16)
        if r == "0":
            return off
        if r in BASES:
            if 0x80 <= off <= 0xFF and int(r, 16) in raw[1:] and (int(r, 16) | 1) not in raw[1:]:
                off -= 0x100
            return BASES[r] + off
        return None
    m = re.fullmatch(r"R([0-9a-f]+)", o)
    if m and 0x50 <= int(m.group(1), 16) < 0xD0:
        return int(m.group(1), 16)
    return None


writes = collections.defaultdict(list)
reads = collections.defaultdict(list)
for bank in "089":
    for l in open(f"{d}/full{bank}.txt"):
        m = re.match(r"\s*(\d+)\s+(\S+):([0-9a-f]{4}):\s+([0-9a-f,]+)\s+(.*)", l)
        if not m:
            continue
        pc = int(m.group(3), 16)
        inside = any(b == bank and s <= pc < e for b, s, e in ranges)
        raw = [int(x, 16) for x in m.group(4).split(",")]
        text = m.group(5).split(";")[-1].strip()
        parts = text.split(None, 1)
        op = parts[0]
        ops = [o.strip() for o in parts[1].split(",")] if len(parts) > 1 else []
        dest = (len(ops) - 1) if op.startswith("st") else 0
        three = op[:3] in ("ad3", "sb3", "an3", "ml3") or op.startswith("sml3")
        modifies = not op.startswith(("ld", "st", "clr")) and not three
        width = 2 if op.endswith("w") and not op.startswith(("ldzbw", "ldsbw")) else 1
        for i, o in enumerate(ops):
            a = addr_of(o, raw)
            if a is None:
                continue
            is_w = i == dest and not op.startswith(NO_WRITE)
            is_r = not is_w or modifies
            w = width if not (op.startswith(("ldzbw", "ldsbw")) and i != 0) else 1
            for k in range(w):
                if is_w and inside:
                    writes[a + k].append(f"{bank}:{pc:04x} {text}")
                if is_r and not inside:
                    reads[a + k].append(f"{bank}:{pc:04x} {text}")
for a in sorted(writes):
    if a in reads:
        print(f"{a:04X}  written {len(writes[a])}x inside, e.g. {writes[a][0]}")
        for r in reads[a][:8]:
            print(f"        read outside: {r}")
        if len(reads[a]) > 8:
            print(f"        ... {len(reads[a]) - 8} more")
