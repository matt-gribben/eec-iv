"""Read bytes/words from a 56 KB EEC-IV image (address 0x2000 at file offset 0).

usage: python3 -I peek.py IMAGE spec...
spec: b:ADDR (byte), w:ADDR (word LE), s:ADDR (signed word), r:ADDR:N (N raw bytes),
      p:ADDR:N (N word pairs, X then Y), t:ADDR:ROWS:COLS (byte table)
"""
import sys

img = open(sys.argv[1], "rb").read()
base = 0x10000 - len(img)


def at(a):
    return a - base


for spec in sys.argv[2:]:
    k, *rest = spec.split(":")
    a = int(rest[0], 16)
    o = at(a)
    if k == "b":
        print(f"0x{a:04X} b = {img[o]} (0x{img[o]:02X})")
    elif k in ("w", "s"):
        v = img[o] | img[o + 1] << 8
        if k == "s" and v >= 0x8000:
            v -= 0x10000
        print(f"0x{a:04X} w = {v} (bytes {img[o]:02X} {img[o+1]:02X})")
    elif k == "r":
        n = int(rest[1])
        print(f"0x{a:04X} raw = " + " ".join(f"{x:02X}" for x in img[o:o + n]))
    elif k == "p":
        n = int(rest[1])
        ps = []
        for i in range(n):
            x = img[o + 4 * i] | img[o + 4 * i + 1] << 8
            y = img[o + 4 * i + 2] | img[o + 4 * i + 3] << 8
            ps.append((x, y))
        print(f"0x{a:04X} pairs = {ps}")
    elif k == "t":
        r, c = int(rest[1]), int(rest[2])
        print(f"0x{a:04X} table {r}x{c}:")
        for i in range(r):
            print("  " + " ".join(f"{img[o + i*c + j]:3d}" for j in range(c)))
