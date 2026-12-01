#!/usr/bin/env python3
"""The merge's cross-package decisions, applied to a merged GTAS4 ledger (in place).

usage: post_merge.py LEDGER.toml

1. Road speed (0x00A9, `ram.road_speed`) is in VSS frequency, 10/9 Hz a count, from the code
   (0x6B3F-0x6B66: 96000000 / the pulse period, 0.9 count per Hz); mph needs the car's pulses
   per mile, a vehicle-file PLACEHOLDER. Entries that read it and were written in mph (from A9L's
   unit, or 2 counts per mph on the placeholder car) are put in the same unit.
2. Perload (0x0348) in this strategy is the throttle-air model's load over its full-throttle
   value ([0x013A], selected by scalar.perload_source = 2 at 0x6DF6-0x6E09), not load over peak
   load: the axis and the curves on it are named for what it is.
"""
import re
import sys

p = sys.argv[1]
s = open(p).read()


def entry(kind, eid):
    m = re.search(r'^\[%s\.%s\]\n(.*?)(?=^\[|\Z)' % (kind, eid), s, re.M | re.S)
    return m


def set_keys(kind, eid, keys, note=None):
    global s
    m = entry(kind, eid)
    if not m:
        print('missing', kind, eid)
        return
    body = m.group(1)
    for k, v in keys.items():
        body, n = re.subn(r'^(%s\s*=\s*).*$' % k, lambda mm: mm.group(1) + v, body, count=1, flags=re.M)
        if n == 0:
            print('no key', k, 'in', kind, eid)
    if note:
        body = re.sub(r'^(src\s*=\s*".*)"$', lambda mm: mm.group(1) + ' ' + note + '"', body, count=1, flags=re.M)
    s = s[:m.start(1)] + body + s[m.end(1):]


HZ = '(Unit set at the merge: road speed 0x00A9 is VSS frequency, 10/9 Hz a count, from the code at 0x6B3F-0x6B66; mph needs the car\'s pulses per mile, a vehicle-file PLACEHOLDER.)'
for eid in ('hego_bias_speed_mult', 'speed_limit_lambda_mult'):
    set_keys('function', eid, {'x_scale': '"10/9"', 'x_unit': '"Hz"'}, HZ)
for eid in ('dfso_speed_min', 'dfso_speed_hyst'):
    set_keys('scalar', eid, {'scale': '"10/9"', 'unit': '"Hz"'}, HZ)
# a 0.5 mph count is the same raw count; the field label on the unit, if any, stays INFERENCE

PL = ('(Named at the merge: 0x0348 is [0x013A] in 1GAA, the throttle-air model load over its full-throttle value, '
      'since scalar.perload_source = 2 selects it at 0x6DF6-0x6E09; A9L\'s Perload, load over peak load, is not used.)')
set_keys('axis', 'perload', {'name': '"TP air relative to full throttle"'}, PL)
set_keys('function', 'perload_norm', {'name': '"Throttle-air ratio normaliser (open-loop fuel rows)"', 'x_name': '"TP air relative to full throttle"'}, PL)
for eid in ('hl_perload_ect', 'hl_perload_rpm'):
    m = entry('function', eid)
    if m:
        set_keys('function', eid, {'y_unit': '"× full-throttle air"'}, PL)
        body = entry('function', eid).group(1)
        nm = re.search(r'^name\s*=\s*"(.*)"', body, re.M).group(1)
        set_keys('function', eid, {'name': '"%s"' % nm.replace('Perload', 'throttle-air ratio')})
open(p, 'w').write(s)
print('ok')
