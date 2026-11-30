#!/usr/bin/env python3
"""Walked listing of one 8061 image from eec-bench's program database.

usage: listing.py EEC_BENCH IMAGE > X.lst

Every block of every function the program database walks (`functions`, `function`), each
disassembled by the session's `disassemble`, sorted by address, one instruction per line:

    6267: 5c,33,34,36       ml3b  R36,R34,R33

The same line format as the edis-native listings (`../../edis-native/tools/lst1.rs`), so the
aligner beside this file reads either.
"""
import json
import subprocess
import sys


def bench(exe, image, cmds):
    inp = '\n'.join(json.dumps(c) for c in cmds) + '\n'
    out = subprocess.run([exe, image], input=inp, capture_output=True, text=True, check=True).stdout
    res = [json.loads(l) for l in out.splitlines() if l.startswith('{')]
    return res[1:]  # the first line is the load


def main():
    exe, image = sys.argv[1], sys.argv[2]
    funcs = bench(exe, image, [{"cmd": "functions"}])[0]["functions"]
    entries = [f["entry"] for f in funcs]
    infos = bench(exe, image, [{"cmd": "function", "addr": e} for e in entries])
    blocks = {}
    for fi in infos:
        for b in fi.get("block_list", []):
            blocks[int(b["start"], 16)] = b["instructions"]
    cmds = []
    order = sorted(blocks)
    for s in order:
        n = blocks[s]
        while n > 0:
            c = min(n, 1000)
            cmds.append({"cmd": "disassemble", "addr": "0x%04X" % s, "count": c})
            n -= c
            break  # blocks are short; a block longer than 1000 is cut (none on 8061 images)
    seen = {}
    for r in bench(exe, image, cmds):
        for ins in r["instructions"]:
            a = int(ins["addr"], 16)
            seen[a] = (ins["bytes"].replace(' ', ','), ins["text"])
    for a in sorted(seen):
        bys, text = seen[a]
        parts = text.split(None, 1)
        mn = parts[0]
        ops = parts[1] if len(parts) > 1 else ''
        print('%04x: %-18s %-6s %s' % (a, bys, mn, ops))


main()
