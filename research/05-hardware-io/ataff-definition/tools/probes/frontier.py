#!/usr/bin/env python3
"""The one-sided branches of a covered listing: where a run always went the same way.

usage: python3 -I frontier.py LISTING [CONTEXT=4]

LISTING is sdis.py's output with a cover file. For every executed conditional jump whose target
or whose fall-through was never executed, prints the lines before it and the side not taken.
These are the gates that keep the code behind them from running in that run.
"""
import re
import sys

ctx = int(sys.argv[2]) if len(sys.argv) > 2 else 4
lines = [l.rstrip("\n") for l in open(sys.argv[1])]
ins = []
for i, l in enumerate(lines):
    m = re.match(r"\s*(\d+|\.)\s+([0-9a-f]+):([0-9a-f]{4}): (\S+)\s+(.*)", l)
    if m and not m.group(4).startswith("."):
        ins.append((i, m.group(1) != ".", int(m.group(3), 16), m.group(5)))
cov = {a: c for _, c, a, _ in ins}
for k, (i, c, a, text) in enumerate(ins):
    if not c:
        continue
    op = text.split()[0]
    if not re.match(r"j(?!mp)|djnz", op) or op in ("jump",):
        continue
    try:
        tgt = int(text.replace(",", " ").split()[-1], 16)
    except ValueError:
        continue
    nxt = ins[k + 1][2] if k + 1 < len(ins) else None
    taken, fell = cov.get(tgt), cov.get(nxt)
    if taken is False or fell is False:
        side = "never jumps" if taken is False else "always jumps"
        if taken is False and fell is False:
            side = "neither side seen"
        print("\n".join(lines[max(0, i - ctx) : i + 1]))
        print(f"        -> {side} (target {tgt:04x}, next {nxt:04x})\n")
