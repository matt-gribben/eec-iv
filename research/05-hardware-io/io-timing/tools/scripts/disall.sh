#!/bin/bash
# disall.sh <image> <out>: linear 8065 disassembly of every bank present (0x2000-0xFFFF), one file.
# EECDIS = path of the eec-dis binary (emulator/src/bin/eec-dis.rs, built into a scratch CARGO_TARGET_DIR).
f=$1; out=$2; : > "$out"
n=$(stat -f %z "$f" 2>/dev/null || stat -c %s "$f")
case $n in 57344) banks="8";; 114688) banks="1 8";; *) banks="0 1 8 9";; esac
for b in $banks; do
  "$EECDIS" "$f" $b:2000 30000 2>/dev/null | python3 -I -c "
import sys
prev = 0
for l in sys.stdin:
    if l.startswith('#'): continue
    a = int(l.split(':')[1], 16)
    if a < prev: break
    prev = a; sys.stdout.write(l)
" >> "$out"
done
