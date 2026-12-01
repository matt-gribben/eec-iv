#!/usr/bin/env python3
"""The [features] dcl line of the two BOA ledgers, now the link is traced and declared.

usage: dcl_feature.py REPO_ROOT
"""
import re
import sys

P = sys.argv[1].rstrip('/') + '/research/09-calibrations/'
V = {
    'GTAS4': "on, 19200 design (X1L's DCL code at moved addresses): start-up CCR 0x98 at 0x2158 (UART, 2400), Go CART CCR 0x93 at 0x4D1C; command table 0x51B1",
    '7af4e252': "on, 19200 design (1GAA's DCL code at moved addresses): start-up CCR store at 0x217E, Go CART at 0x4DFA; command table 0x528F",
}
SRC = None

for d, v in V.items():
    p = P + d + '/ledger.toml'
    s = open(p).read()
    s, n = re.subn(r'^dcl = \{ v = .*$', lambda m: 'dcl = { v = "%s", label = "FACT", src = "S-DCL", note = "Traced and declared 2026-12-01: research/05-hardware-io/boa-definition/fragments/p7-dcl.notes.md (runs/dcl/: handshake, frames at 19200, PIDs, codes, KOEO and KOER over DCL); the [dcl] profile; emulator/tests/dcl_boa.rs" }' % v, s, count=1, flags=re.M)
    open(p, 'w').write(s)
    print(d, n)
