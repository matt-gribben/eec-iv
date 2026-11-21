"""Byte-pattern scan of 8065 images for accesses to HSO SFRs 0x1A, 0x1B, 0x1E.

Raw byte matches, not a code walk: every hit must be checked with a listing.
Patterns (8061/8065 machine order, as shown by dclscan listing):
  b1 ii rr   ldb  Rrr,#ii       91 ii rr  orb  Rrr,#ii      71 ii rr  an2b Rrr,#ii
  c4 rr ss   stb  Rss,Rrr (store into rr)
  b0 rr dd   ldb  Rdd,Rrr (read rr)
  3n rr dd   jb/jnb bit n of Rrr
usage: python3 -I sfrscan.py <image> [<image> ...]
"""
import sys

SFR = {0x1A: "edge/mode", 0x1B: "used-slot-count", 0x1E: "last-slot-used"}


def scan(path):
    data = open(path, "rb").read()
    out = []
    n = len(data)
    for i in range(n - 2):
        op, a, b = data[i], data[i + 1], data[i + 2]
        if op in (0xB1, 0x91, 0x71) and b in SFR:
            name = {0xB1: "ldb", 0x91: "orb", 0x71: "an2b"}[op]
            out.append((i, f"{name} R{b:02x},#{a:02x}", SFR[b], a))
        elif op == 0xC4 and a in SFR:
            out.append((i, f"stb R{b:02x}->R{a:02x}", SFR[a], None))
        elif op == 0xB0 and a in SFR:
            out.append((i, f"ldb R{b:02x},R{a:02x}", SFR[a], None))
        elif 0x30 <= op <= 0x3F and a in SFR:
            kind = "jb" if op & 0x08 else "jnb"
            out.append((i, f"{kind} B{op & 7},R{a:02x}", SFR[a], None))
    return out


for p in sys.argv[1:]:
    hits = scan(p)
    alt = [h for h in hits if h[2] == "last-slot-used" and h[3] is not None and h[3] & 0xC0]
    cnt = [h for h in hits if h[2] == "used-slot-count" and not h[1].startswith(("orb", "an2b"))]
    print(f"## {p}  hits={len(hits)}  lsu_imm_with_bit6or7={len(alt)}  usc_reads_or_tests={len(cnt)}")
    for off, txt, name, imm in hits:
        print(f"  off {off:06x}  {txt:24s} {name}")
