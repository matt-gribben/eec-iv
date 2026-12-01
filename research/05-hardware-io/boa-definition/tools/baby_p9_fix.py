#!/usr/bin/env python3
"""BABY-specific corrections to the p9 entries ported from 1GAA (checked on BABY's bytes).

usage: baby_p9_fix.py BABY_LEDGER.toml

- scalar.timer_list: BABY appends two entries before the 0 terminator (0xA6C4 `80 5E 01`,
  0xA6C7 `22 5C 01`: fragments/baby-additions.notes.md), so its list is 300 bytes, not 294.
- scalar.bypass_air_row_past_end_col10: 1GAA's byte after the bypass-air table's last cell
  (0xC4CF) is 0xC4DF in BABY, inside BABY's own word scalar at 0xC4DE (baby-additions); the
  zero-weight read is covered there, so the ported entry is dropped.
"""
import re
import sys

p = sys.argv[1]
s = open(p).read()
B = open(__file__.rsplit('/', 3)[0] + '/../09-calibrations/7af4e252/roms/BABY.bin', 'rb').read()
m = re.search(r'^\[scalar\.timer_list\]\n(.*?)(?=^\[|\Z)', s, re.M | re.S)
b = m.group(1)
a = int(re.search(r'^addr\s*=\s*"(0x\w+)"', b, re.M).group(1), 16)
n = 300  # 1GAA's 294 and two 3-byte entries; the last byte is the 0 terminator
assert B[a - 0x2000 + n - 1] == 0
vals = list(B[a - 0x2000:a - 0x2000 + n])
b = re.sub(r'^(count\s*=\s*)\d+', lambda mm: mm.group(1) + str(n), b, count=1, flags=re.M)
b = re.sub(r'^(reference\s*=\s*)\[[^\]]*\]', lambda mm: mm.group(1) + '[' + ', '.join(map(str, vals)) + ']', b, count=1, flags=re.M)
b = re.sub(r'^(src\s*=\s*")', lambda mm: mm.group(1) + 'BABY: %d bytes, two entries more than 1GAA (0xA6C4 for 0x015E and 0xA6C7 for 0x015C, the latched mode\'s timers: fragments/baby-additions.notes.md) before the 0 terminator. ' % n, b, count=1, flags=re.M)
s = s[:m.start(1)] + b + s[m.end(1):]
s = re.sub(r'^\[scalar\.bypass_air_row_past_end_col10\]\n.*?(?=^\[|\Z)', '', s, count=1, flags=re.M | re.S)
open(p, 'w').write(s)
print('timer list', n, 'bytes')
