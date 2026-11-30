#!/usr/bin/env python3
"""hx.py bank:addr [len] [w]  - hex dump of EXIT.bin (slot 0 = bank 1, slot 1 = bank 8); w = words LE"""
import sys
ROM = "/Users/matthew/Development/Personal/eec-iv/.claude/worktrees/agent-a42538b524852347a/research/09-calibrations/ABAR0/roms/EXIT.bin"
data = open(ROM, "rb").read()
def off(bank, a):
    slot = {1: 0, 8: 1}[bank]
    return slot * 0xE000 + a - 0x2000
def rd(bank, a, n):
    o = off(bank, a)
    return data[o:o + n]
if __name__ == "__main__":
    b, a = sys.argv[1].split(":")
    b = int(b); a = int(a, 16)
    n = int(sys.argv[2], 0) if len(sys.argv) > 2 else 64
    w = len(sys.argv) > 3 and sys.argv[3] == "w"
    bs = rd(b, a, n)
    for i in range(0, n, 16):
        row = bs[i:i + 16]
        if w:
            ws = [row[j] | (row[j + 1] << 8) for j in range(0, len(row) - 1, 2)]
            print(f"{b}:{a+i:04X}: " + " ".join(f"{x:04X}" for x in ws))
        else:
            print(f"{b}:{a+i:04X}: " + " ".join(f"{x:02X}" for x in row) + "  " + "".join(chr(x) if 32 <= x < 127 else "." for x in row))
