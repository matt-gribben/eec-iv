#!/usr/bin/env python3
"""The last merge steps for GTAS4: the oxygen sensors' KOER codes, the DCL profile, the capability.

usage: finish_gtas4.py MERGED.toml DCL_FRAGMENT.toml OUT_LEDGER.toml
"""
import re
import sys

s = open(sys.argv[1]).read()
codes = {'ego1': ('172', '173', 'bank 1'), 'ego2': ('136', '137', 'bank 2')}
for n, (sg, sv, bank) in codes.items():
    m = re.search(r'^%s\s*=\s*\{ pin = "ad:.*\}$' % n, s, re.M)
    l = m.group(0)
    if 'expect' in l:
        continue
    e = (', expect = { short_ground = "%s", short_vref = "%s", label = "FACT", src = "KOER only: the EGO step 0x3CEE-0x3D70 '
         'drives the mixture rich and lean and sends a code for a sensor that never switched (%s): %s lean, %s rich; runs '
         'p2-inputs/koer_%s_short_ground and koer_%s_short_vref (the built-in KOER with the fault on 5 s before the test). '
         'No continuous code: every CM entry 14-35 (codes 171-178 among them) has up count 0 at 0xD927-0xD93C, so the fault '
         'filter 0x3603 never counts (jump at 0x3637); research/05-hardware-io/boa-definition/fragments/p2-ego-monitor.notes.md" }'
         ) % (sg, sv, bank, sg, sv, n, n)
    s = s.replace(l, l[:-2] + e + ' }')
old = 'capabilities = ["definition", "cal", "labels", "faults", "key_cycle", "self_test", "obd", "dashboard", "bench", "engine", "phase"]'
if old in s:
    s = s.replace(old, 'capabilities = ["definition", "cal", "labels", "faults", "key_cycle", "self_test", "obd", "dcl", "dashboard", "bench", "engine", "phase"]')
if '\n[dcl]\n' not in s:
    d = open(sys.argv[2]).read()
    s = s.rstrip('\n') + '\n\n# ---------------------------------------------------------------------------------------- DCL\n' + d.strip('\n') + '\n'
open(sys.argv[3], 'w').write(s)
print('written', s.count('\n'), 'lines')
