#!/usr/bin/env python3
"""Write every signed scalar's `reference` as the signed value (the format's convention for
scalars; reverify accepts either, the ledger tests read them signed).

usage: signed_refs.py LEDGER.toml...
"""
import re
import sys

for p in sys.argv[1:]:
    s = open(p).read()
    n = 0

    def fix(m):
        global n
        body = m.group(2)
        if not re.search(r'^signed\s*=\s*true', body, re.M):
            return m.group(0)
        word = re.search(r'^width\s*=\s*"word"', body, re.M) is not None
        bits = 16 if word else 8

        def conv(v):
            v = int(v)
            return v - (1 << bits) if v >= (1 << (bits - 1)) else v

        def ref(mm):
            global n
            vals = mm.group(2)
            if vals.startswith('['):
                new = '[' + ', '.join(str(conv(x)) for x in re.findall(r'-?\d+', vals)) + ']'
            else:
                new = str(conv(vals))
            if new != vals:
                n += 1
            return mm.group(1) + new
        body = re.sub(r'^(reference\s*=\s*)(\[[^\]]*\]|-?\d+)', ref, body, count=1, flags=re.M)
        return m.group(1) + body
    s = re.sub(r'^(\[scalar\.\w+\]\n)(.*?)(?=^\[|\Z)', fix, s, flags=re.M | re.S)
    open(p, 'w').write(s)
    print(p, n, 'references made signed')
