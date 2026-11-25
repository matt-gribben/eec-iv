"""Linear disassembly of one bank 0x2000-0xFFFF to a file (leads only)."""
import sys, subprocess; sys.path.insert(0, sys.argv[1])
from common import *
name, b, outp = sys.argv[2], int(sys.argv[3], 16), sys.argv[4]
out = subprocess.run([DIS, IMGS[name], '%x:2000' % b, '40000'], capture_output=True, text=True).stdout
with open(outp, 'w') as f:
    last = 0
    for l in out.splitlines():
        m = LINE.match(l)
        if not m: continue
        a = int(m.group(2), 16)
        if a < last: break
        last = a
        f.write(l + '\n')
