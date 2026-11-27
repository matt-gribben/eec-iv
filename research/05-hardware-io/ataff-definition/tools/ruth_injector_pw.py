#!/usr/bin/env python3
"""RUTH on the engine plant: injector pulse lengths from the HSO commands, against RAM words
(r2-io-monitors.md section 6, run 5).

usage: python3 -I ruth_injector_pw.py EEC_BENCH RUTH.bin SCRIPT

SCRIPT lines: `routine <text with ';' for newlines> [| max seconds]`, `w <hex addr> ...` (print
words) and `json {"cmd":"outputs","last":N}`, whose HSO commands are paired per injector channel
(open 0x20 + n or 0xA0 + n, close n) and printed as timer ticks. Nothing is written to the module.
"""
import json
import subprocess
import sys

bench, rom, script = sys.argv[1:4]
p = subprocess.Popen([bench, rom], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
p.stdout.readline()


def ask(req):
    p.stdin.write(json.dumps(req) + "\n")
    p.stdin.flush()
    return json.loads(p.stdout.readline())


ask({"cmd": "plant", "plant": "engine"})
for line in open(script):
    line = line.strip()
    op, _, rest = line.partition(" ")
    if op == "routine":
        text, _, mx = rest.partition("|")
        print(ask({"cmd": "routine", "text": text.replace(";", "\n") + "\n", "max_seconds": float(mx or 120)}).get("status"))
    elif op == "w":
        for a in rest.split():
            d = ask({"cmd": "read", "addr": int(a, 16), "len": 2})["bytes"]
            print(a, d[0] | d[1] << 8)
    elif op == "json":
        r = ask(json.loads(rest))
        opened = {}
        for c in r["hso_commands"]:
            cmd, ch = c["cmd"], c["cmd"] & 0x0F
            if ch > 5 or cmd & 0x40:
                continue
            if cmd & 0x20:
                opened[ch] = c
            elif ch in opened:
                o = opened.pop(ch)
                print(f"inj ch{ch}: open cmd {o['cmd']:#x} at {o['time']} close at {c['time']} -> {(c['time'] - o['time']) & 0xFFFF} ticks; issued {c['t'] - o['t']:.6f} s apart")
p.stdin.close()
