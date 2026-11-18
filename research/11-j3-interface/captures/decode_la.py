#!/usr/bin/env python3
"""Decode Andrew March's PCLA logic-analyser captures of the EEC J3 port.

File layout (reverse-engineered 2026-11-18, verified by decoding valid 8061
instruction streams):
  bytes 0x00000-0x07FFF  plane 0, one byte per sample
  bytes 0x08000-0x0FFFF  plane 1
  bytes 0x10000-0x1FFFF  planes 2-3 (even-side J3 pins; all 0xFF = not captured)
  bytes 0x20000-...      trailer with 32 channel names (J3 odd side 31..1, even 32..2)

  plane0: bit0 SPARE, bit1 PGND, bit2 VPWR, bit3 DI, bit4 IT, bit5 STB\\, bit6 MB7, bit7 MB6
  plane1: bit0 MB5, bit1 MB4, bit2 MB3, bit3 MB2, bit4 MB1, bit5 MB0, bit6 KA5V, bit7 VREF

Usage:
  python3 decode_la.py SD20.LA 50          # EEC-IV, 50 ns/sample
  python3 decode_la.py VFA2.LA 25 --trace  # EEC-V, 25 ns/sample, print bus transactions
"""
import bisect
import sys
from collections import Counter

N = 32768


def load(path):
    raw = open(path, "rb").read()
    p0, p1 = raw[0:N], raw[N:2 * N]
    s = []
    for a, b in zip(p0, p1):
        di, it, stb = (a >> 3) & 1, (a >> 4) & 1, (a >> 5) & 1
        mb = ((a >> 6) & 1) << 7 | ((a >> 7) & 1) << 6
        for k in range(6):  # plane1 bit0..5 = MB5..MB0
            mb |= ((b >> k) & 1) << (5 - k)
        s.append((di, it, stb, mb))
    return s


def transactions(s):
    edges = [i for i in range(1, N) if s[i - 1][2] == 1 and s[i][2] == 0]
    out, spc, dar, ld, mode = [], None, None, [], None
    for e in edges:
        di, it, _, d = s[e]
        if (di, it) != mode:
            ld, mode = [], (di, it)
        if mode == (0, 1):
            ld.append(d)
            if len(ld) == 2:
                spc = ld[0] | ld[1] << 8
                out.append((e, f"SPC <- {spc:04X}"))
                ld = []
        elif mode == (0, 0):
            ld.append(d)
            if len(ld) == 2:
                dar = ld[0] | ld[1] << 8
                out.append((e, f"DAR <- {dar:04X}"))
            elif len(ld) > 2:
                out.append((e, f"WR  [{dar:04X}] = {d:02X}" if dar is not None else f"WR ? = {d:02X}"))
        elif mode == (1, 1):
            out.append((e, f"IF  {spc:04X}: {d:02X}" if spc is not None else f"IF  ????: {d:02X}"))
            if spc is not None:
                spc += 1
        else:
            out.append((e, f"RD  [{dar:04X}] = {d:02X}" if dar is not None else f"RD ? = {d:02X}"))
    return edges, out


def timing(s, edges, ts):
    def hist(c):
        return sorted((k * ts, v) for k, v in c.items())[:8]
    di_up = [i for i in range(1, N) if s[i - 1][0] == 0 and s[i][0] == 1]
    di_dn = [i for i in range(1, N) if s[i - 1][0] == 1 and s[i][0] == 0]

    def to_next(ev):
        c = Counter()
        for r in ev:
            j = bisect.bisect_left(edges, r)
            if j < len(edges):
                c[edges[j] - r] += 1
        return c
    width = Counter()
    for e in edges:
        k = e
        while k < N and s[k][2] == 0:
            k += 1
        width[k - e] += 1
    print(f"strobes: {len(edges)}")
    print("STB low width (ns,count):", hist(width))
    print("STB->STB spacing (ns,count):", hist(Counter(b - a for a, b in zip(edges, edges[1:]))))
    print("DI rise -> next STB fall (ns,count):", hist(to_next(di_up)))
    print("DI fall -> next STB fall (ns,count):", hist(to_next(di_dn)))


if __name__ == "__main__":
    path, ts = sys.argv[1], float(sys.argv[2])
    s = load(path)
    edges, tx = transactions(s)
    timing(s, edges, ts)
    if "--trace" in sys.argv:
        for e, t in tx:
            print(f"{e * ts:9.0f} ns  {t}")
