#!/usr/bin/env python3
"""Drive RUTH through eec-bench for r13-sensor-faults.md and print what a datalogger reads.

usage: python3 -I r13_run.py EEC_BENCH RUTH.bin SCRIPT [--ledgers DIR]

SCRIPT, one step per line ('#' comments):
  json <one eec-bench request>     print the reply (cut to 1500 characters)
  q <one eec-bench request>        send it, print only failures
  routine <text with ';' for newlines> [| max seconds]
  run <seconds>
  w <hex addr> ...                 print words
  b <hex addr> ...                 print bytes
  recs                             print the sensor fault records (0x0900-0x0913, 0x09FE-0x0A03,
                                   0x0A76) and the R7C, R74, R89, R77, R76, R60 bytes
  watch <seconds> <step> <hex>...  run in steps, printing the bytes/words named each step
                                   (a name ending in w is read as a word)
  label <text>                     print a heading
Every input change is a line of the script; nothing writes the module's memory unless a
`json` line does it (none of the r13 scripts do).
"""
import json
import subprocess
import sys

bench, rom, script = sys.argv[1:4]
args = [bench]
if len(sys.argv) > 5 and sys.argv[4] == "--ledgers":
    args += ["--ledgers", sys.argv[5]]
args.append(rom)
p = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
first = p.stdout.readline()
if "--ledgers" in args:
    print("ledgers:", first.strip()[:300])
    p.stdout.readline()
t = 0.0


def ask(req):
    p.stdin.write(json.dumps(req) + "\n")
    p.stdin.flush()
    return json.loads(p.stdout.readline())


def need(r):
    if not r.get("ok"):
        print("FAILED", json.dumps(r)[:600])
    return r


def rd(a, n):
    r = need(ask({"cmd": "read", "addr": a, "len": n}))
    d = r.get("bytes") or []
    if isinstance(d, str):
        d = list(bytes.fromhex(d.replace(" ", "")))
    return d


def word(a):
    d = rd(a, 2)
    return d[0] | d[1] << 8


def byte(a):
    return rd(a, 1)[0]


RECS = [(0x0900, "P0112"), (0x0902, "P0113"), (0x0904, "P0117"), (0x0906, "P0118"), (0x090A, "P0102"),
        (0x090C, "P0103"), (0x090E, "P1120"), (0x0910, "P0122"), (0x0912, "P0123"), (0x09FE, "P1101"),
        (0x0A00, "P1116"), (0x0A02, "P1124"), (0x0A76, "P0121")]


def recs():
    out = []
    for a, n in RECS:
        v = word(a)
        if v not in (0x2800,):
            out.append(f"{n}@{a:04X}={v:#06x}")
    regs = " ".join(f"R{r:02X}={byte(r):#04x}" for r in (0x7C, 0x74, 0x89, 0x77, 0x76, 0x60, 0x5F))
    cnt = f"0x0872={byte(0x0872)} 0x086C={byte(0x086C)} 0x086D={byte(0x086D)}"
    print(f"  t={t:.2f} recs: {' '.join(out) or 'all at rest (0x2800)'} | {regs} | {cnt}")


def show(names):
    out = []
    for n in names:
        if n.endswith("w"):
            a = int(n[:-1], 16)
            out.append(f"{a:04X}={word(a):#06x}")
        else:
            a = int(n, 16)
            out.append(f"{a:04X}={byte(a):#04x}")
    return " ".join(out)


for line in open(script):
    line = line.strip()
    if not line or line.startswith("#"):
        continue
    op, _, rest = line.partition(" ")
    if op == "json":
        r = need(ask(json.loads(rest)))
        print(rest[:120], "->", json.dumps(r)[:1500])
    elif op == "q":
        need(ask(json.loads(rest)))
    elif op == "routine":
        text, _, mx = rest.partition("|")
        r = need(ask({"cmd": "routine", "text": text.replace(";", "\n") + "\n", "max_seconds": float(mx or 120)}))
        print("routine", text.strip(), "->", r.get("value", {}).get("status") if isinstance(r.get("value"), dict) else r.get("status"))
    elif op == "run":
        need(ask({"cmd": "run", "seconds": float(rest)}))
        t += float(rest)
    elif op in ("w", "b"):
        print("  " + show([a + ("w" if op == "w" else "") for a in rest.split()]))
    elif op == "recs":
        recs()
    elif op == "watch":
        parts = rest.split()
        total, step, names = float(parts[0]), float(parts[1]), parts[2:]
        n = int(round(total / step))
        for _ in range(n):
            need(ask({"cmd": "run", "seconds": step}))
            t += step
            print(f"  t={t:.2f} {show(names)}")
    elif op == "label":
        print("==", rest)
    else:
        print("unknown step", line)
p.stdin.close()
