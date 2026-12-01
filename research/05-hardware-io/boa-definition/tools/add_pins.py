#!/usr/bin/env python3
"""Put the pins package's signal lines into a ledger's [signals] and correct its "Not used by" line.

usage: add_pins.py LEDGER.toml PINS.toml NAME CHECKSUM_SHIFT_SITE
(NAME 1GAA or BABY; the site of the shlb that drops port 0x0930 bits 6-7: 0x4BD4 or 0x4CB2)
"""
import re
import sys

p, pins, name, site = sys.argv[1:5]
s = open(p).read()
lines = [l for l in open(pins).read().split('\n') if re.match(r'^\w+\s*=\s*\{ pin', l)]
old = re.search(r'^# Not used by [^\n]*\n', s, re.M)
new = ('# Not used by %s (FACT): ad0, ad5, ad13-15 (not converted); LSO 1, 3, 5 (never written);\n'
       '# HSO 3 (never commanded); port 0x0930 bits 6-7 (shifted out at %s); port 0x092F bits 0,\n'
       '# 2 and 3 (always written 0: masked, or R47.5 never set). HSO 0 has a signal (rpm_output),\n'
       '# calibrated off. HSO 10-15 are timers, not pins (research/05-hardware-io/boa-definition/\n'
       '# fragments/pins.notes.md).\n') % (name, site)
have = set(re.findall(r'^(\w+)\s*=\s*\{ pin', s, re.M))
add = [l for l in lines if l.split('=')[0].strip() not in have]
s = s[:old.start()] + ''.join(l + '\n' for l in add) + new + s[old.end():]
open(p, 'w').write(s)
print(p, 'added', len(add))
