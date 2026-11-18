#!/usr/bin/env python3
"""Sanity-check a Ford EEC-IV (8061, single-bank) ROM image.

Checks:
  1. Layout: maps the file into the 0x0000-0xFFFF CPU address space.
     - 64 KiB  -> file offset 0 = address 0x0000 (ROM starts at 0x2000)
     - <=56 KiB -> file offset 0 = address 0x2000
  2. Reset stub at 0x2000 (8061 starts executing there; usually begins FF FA = nop; di).
  3. Interrupt vectors at 0x2010-0x201F point inside the ROM.
  4. ROM checksum: A9L-style table of (start,end) word pairs, zero-start-terminated,
     whose 16-bit little-endian word sum must be 0 (else KOEO code 15). The script
     searches for word pairs (0x2000, end) and reports ranges that sum to zero, plus
     the plain whole-image word sum.

Usage: python3 validate_bin.py FILE [FILE ...]
"""
import hashlib
import sys


def load(path):
    raw = open(path, "rb").read()
    mem = bytearray(b"\xff" * 0x10000)
    if len(raw) == 0x10000:
        mem[:] = raw
        layout = "64K image, file offset 0 = 0x0000"
        rom_end = 0xFFFF
    elif len(raw) <= 0xE000:
        mem[0x2000:0x2000 + len(raw)] = raw
        layout = f"{len(raw)//1024}K image, file offset 0 = 0x2000"
        rom_end = 0x2000 + len(raw) - 1
    else:
        return raw, None, f"unsupported size {len(raw)} (multi-bank 8065? split banks first)", None
    return raw, mem, layout, rom_end


def w(mem, a):
    return mem[a] | mem[a + 1] << 8


def wsum(mem, a, b):
    return sum(w(mem, x) for x in range(a, b + 1, 2)) & 0xFFFF


def main(path):
    raw, mem, layout, rom_end = load(path)
    print(f"== {path}")
    print(f"   size {len(raw)}  sha256 {hashlib.sha256(raw).hexdigest()}")
    print(f"   layout: {layout}")
    if mem is None:
        return
    head = mem[0x2000:0x2010]
    print("   0x2000:", head.hex(" "), "<- reset stub OK (FF FA)" if head[:2] == b"\xff\xfa" else "<- no FF FA stub")
    vecs = [w(mem, a) for a in range(0x2010, 0x2020, 2)]
    ok = all(0x2000 <= v <= rom_end for v in vecs)
    print("   vectors 0x2010-1F:", " ".join(f"{v:04x}" for v in vecs), "(all in ROM)" if ok else "(some outside ROM!)")
    end_guess = rom_end - 1 if rom_end % 2 else rom_end
    print(f"   word sum 0x2000-{end_guess:04x} = {wsum(mem, 0x2000, end_guess):04x}")
    hits = []
    for a in range(0x2000, rom_end - 3, 2):
        if w(mem, a) == 0x2000:
            e = w(mem, a + 2)
            if 0x2100 < e <= rom_end and (e & 1) == 0 and wsum(mem, 0x2000, e) == 0:
                hits.append((a, e))
    for a, e in hits[:5]:
        print(f"   checksum table candidate @ {a:04x}: range 2000-{e:04x} sums to 0000  <- PASS")
    if not hits:
        print("   no (2000,end) table found that sums to zero (multi-range table, other base, or modified/bad dump)")


if __name__ == "__main__":
    for p in sys.argv[1:]:
        main(p)
