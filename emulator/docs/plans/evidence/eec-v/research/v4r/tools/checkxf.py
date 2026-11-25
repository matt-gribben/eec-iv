"""checkxf.py FILE: check 'IMG b:ADDR xx,xx' and 'IMG b:ADDR = XX XX' quotes against the named image."""
import sys, re, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rom import IMAGES, b
RX = re.compile(r'\b(%s) ([0-9a-fA-F]):([0-9a-fA-F]{4})(?: = ((?:[0-9A-F]{2} )*[0-9A-F]{2})| ((?:[0-9a-f]{2},)*[0-9a-f]{2}))\b' % '|'.join(IMAGES))
ok = bad = 0
for ln in open(sys.argv[1]):
    for m in RX.finditer(ln):
        n, bk, a = m.group(1), int(m.group(2), 16), int(m.group(3), 16)
        q = [int(x, 16) for x in re.split('[ ,]', m.group(4) or m.group(5))]
        real = [b(n, bk, a + i) for i in range(len(q))]
        if real == q: ok += 1
        else: bad += 1; print('MISMATCH', m.group(0), 'real', ' '.join('%02x' % x for x in real))
print('ok', ok, 'bad', bad)
