"""mklin.py NAME...: write lin/NAME.<bank>.txt, a linear eec-dis sweep of each code bank (0x2000-0xFFFF)."""
import sys, os, subprocess
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rom import IMAGES, DIS, data
L = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'lin')
for n in sys.argv[1:]:
    banks = [0, 1, 8, 9] if len(data(n)) == 262144 else [1, 8]
    for bk in banks:
        p = os.path.join(L, '%s.%x.txt' % (n, bk))
        if os.path.exists(p): continue
        out = subprocess.run([DIS, IMAGES[n], '%x:2000' % bk, '60000'], capture_output=True, text=True).stdout
        lines, last = [], -1
        for ln in out.splitlines(True):
            if len(ln) > 6 and ln[1] == ':' and ln[6] == ':':
                a = int(ln[2:6], 16)
                if a < last: break
                last = a
            lines.append(ln)
        open(p, 'w').writelines(lines)
        print(n, bk, len(lines))
