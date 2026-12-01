#!/usr/bin/env python3
"""p9's correction of four p8 entries: the code logger's store limits, not EGR monitor timers.

usage: rename_logger_limits.py LEDGER.toml [ADDR_A ADDR_B ADDR_C ADDR_D]
(default the 1GAA addresses 0xD90A 0xD90F 0xD90E 0xD90D)
"""
import re
import sys

p = sys.argv[1]
s = open(p).read()
ENT = [('egr_mon_timer_a', 60, 326), ('egr_mon_timer_b', 65, 336), ('egr_mon_timer_c', 64, 334), ('egr_mon_timer_d', 63, 332)]
for eid, entry, code in ENT:
    m = re.search(r'^\[scalar\.%s\]\n(.*?)(?=^\[|\Z)' % eid, s, re.M | re.S)
    if not m:
        print('missing', eid)
        continue
    b = m.group(1)
    b = re.sub(r'^(name\s*=\s*)".*"', lambda mm: mm.group(1) + '"Code logger store limit: code %d"' % code, b, count=1, flags=re.M)
    b = re.sub(r'^(unit\s*=\s*)".*"', lambda mm: mm.group(1) + '"counts"', b, count=1, flags=re.M)
    b = re.sub(r'^(src\s*=\s*")', lambda mm: mm.group(1) + ('Renamed 2026-12-01 (fragments/p9-read-heat.notes.md): the store limit of code-logger '
                                                            'entry %d (code %d); the byte it is compared with is the logger\'s own counter '
                                                            '0x017C + entry (0x01B8-0x01BD). ' % (entry, code)), b, count=1, flags=re.M)
    b = re.sub(r'^field_labels\s*=.*\n', '', b, flags=re.M)
    s = s[:m.start(1)] + b + s[m.end(1):]
open(p, 'w').write(s)
print('ok')
