#!/usr/bin/env python3
"""Drive RUTH on the engine plant through eec-bench and print RAM (r2-io-monitors.md, runs).

usage: python3 -I ruth_run.py EEC_BENCH RUTH.bin SCRIPT

SCRIPT is a text file, one step per line:
  routine <routine text with ';' for newlines> [| max seconds]
  run <seconds>
  w <hex addr> ...      print words
  b <hex addr> ...      print bytes
  json <one eec-bench request>      print the reply (cut to 2000 characters)
  # comment
The session starts with the engine plant selected. Nothing is written to the module's memory
unless the script's `json` lines do it; such lines are experiments (AGENTS.md simulation rule).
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


def need(r):
    if not r.get("ok"):
        print("FAILED", r)
    return r


need(ask({"cmd": "plant", "plant": "engine"}))
for line in open(script):
    line = line.strip()
    if not line or line.startswith("#"):
        continue
    op, _, rest = line.partition(" ")
    if op == "routine":
        text, _, mx = rest.partition("|")
        r = need(ask({"cmd": "routine", "text": text.replace(";", "\n") + "\n", "max_seconds": float(mx or 120)}))
        print("routine", text.strip(), "->", r.get("status"))
    elif op == "run":
        need(ask({"cmd": "run", "seconds": float(rest)}))
    elif op in ("w", "b"):
        out = []
        for a in rest.split():
            r = need(ask({"cmd": "read", "addr": int(a, 16), "len": 2 if op == "w" else 1}))
            d = r.get("bytes") or r.get("data") or []
            if isinstance(d, str):
                d = list(bytes.fromhex(d.replace(" ", "")))
            v = d[0] | (d[1] << 8 if op == "w" else 0)
            out.append(f"{a}={v:#x}({v})")
        print(" ".join(out))
    elif op == "json":
        print(json.dumps(need(ask(json.loads(rest))))[:2000])
    else:
        print("unknown step", line)
p.stdin.close()
