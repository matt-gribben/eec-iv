#!/usr/bin/env python3
"""Hand placements for the BABY port where the aligned read site misleads (checked in the code).

usage: port_fix.py BABY_PORT.toml

- Tables read from one call site with the table address in a register (the gearbox schedules at
  0x9AE2/0x9B00, the HEGO delay pair, the ISC multiplier pair): the site names one BABY table for
  all; each goes where the calibration's byte alignment puts it (BABY.md section 1: the block
  1GAA 0xC114-0xC1E9 is BABY 0xC124-0xC1F9).
- BABY's alternate idle mode (BABY.md section 3) reads a second set of idle constants at
  0xCC8E-0xCCA4 at the aligned instructions; the normal constants are at the byte alignment
  (Nubase 0xCD0A/0xCD0C, 0xCD16, 0xCD1F).
- function.wot_spark_act: BABY's inline call at 0x8CEF carries 0x8224 (Rf8 + 0x224 = 0xD124).
"""
import re
import sys

FIX = {
    'table.isc_mult_neutral': 0xCE52, 'table.hego_delay_1': 0xCA62, 'table.ds43_speed': 0xC188,
    'table.tcc_release_4th': 0xC124, 'table.tcc_release_4th_tipin': 0xC156, 'table.tcc_apply_3rd': 0xD454,
    'table.tcc_release_3rd': 0xD486, 'table.tcc_apply_4th': 0xD4B8, 'function.wot_spark_act': 0xD124,
    'scalar.base_idle_neutral': 0xCD0A, 'scalar.start_idle_rpm_time': 0xCD1F, 'scalar.drive_idle_rpm_max': 0xCD16,
}
B = open(__file__.rsplit('/', 3)[0] + '/../09-calibrations/7af4e252/roms/BABY.bin', 'rb').read()


def u(a, w):
    return B[a - 0x2000] | (B[a - 0x1FFF] << 8 if w else 0)


p = sys.argv[1]
s = open(p).read()
for ent, addr in FIX.items():
    kind, eid = ent.split('.')
    m = re.search(r'^\[%s\.%s\]\n(.*?)(?=^\[|\Z)' % (kind, eid), s, re.M | re.S)
    if not m:
        print('missing', ent)
        continue
    body = m.group(1)
    body = re.sub(r'^(addr\s*=\s*)"0x[0-9A-Fa-f]{4}"', lambda mm: mm.group(1) + '"0x%04X"' % addr, body, count=1, flags=re.M)
    word = re.search(r'^width\s*=\s*"word"', body, re.M) is not None
    if kind == 'scalar':
        signed = re.search(r'^signed\s*=\s*true', body, re.M) is not None
        v = u(addr, word)
        if signed and v >= (1 << (15 if word else 7)):
            v -= 1 << (16 if word else 8)
        body = re.sub(r'^(reference\s*=\s*).*$', lambda mm: mm.group(1) + str(v), body, count=1, flags=re.M)
    if kind == 'function':
        xs = re.search(r'^x_signed\s*=\s*true', body, re.M) is not None
        step, xmin, a, pairs = (4 if word else 2), ((0x8000 if word else 0x80) if xs else 0), addr, []
        while True:
            x, y = u(a, word), u(a + step // 2, word)
            pairs.append('[%d, %d]' % (x, y))
            if x == xmin or len(pairs) > 40:
                break
            a += step
        body = re.sub(r'^(reference\s*=\s*).*$', lambda mm: mm.group(1) + '[' + ', '.join(pairs) + ']', body, count=1, flags=re.M)
    body = re.sub(r'^(src\s*=\s*")', r'\1Placed by hand (tools/port_fix.py: the aligned read site names another BABY address). ', body, count=1, flags=re.M)
    s = s[:m.start(1)] + body + s[m.end(1):]
open(p, 'w').write(s)
print('fixed', len(FIX))
