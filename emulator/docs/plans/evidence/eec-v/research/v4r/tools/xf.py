"""xf.py NAME...: mechanised V4-R survey per image (linear listings + byte reads).
  fire : firing-order tables (Ford V6/V8/I6/I4 permutations) in the calibration bank(s)
  hlos : the HLOS block (ldw Rx,0f64 with keys) -> table words; HLOS count writes (stw Rx,[R0+0f61])
  dco  : ldw Rx,0f40 then a table load nearby
  p035 : coil-primary code words 0x0350-0x0360 found as a run in bank 1
  hsim : immediate/register writes to 0x0C (HSI mask)"""
import sys, os, re, glob
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rom import data, off, b, w, hexs
L = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'lin')
LN = re.compile(r'^([0-9a-f]):([0-9a-f]{4}): ([0-9a-f,]+)\s+(\S+)\s*(.*)$')
FIRE = {'V6 1-4-2-5-3-6': [1,4,2,5,3,6], 'V8 1-5-4-2-6-3-7-8': [1,5,4,2,6,3,7,8],
        'V8 1-3-7-2-6-5-4-8': [1,3,7,2,6,5,4,8], 'I6 1-5-3-6-2-4': [1,5,3,6,2,4],
        'I4 1-3-4-2': [1,3,4,2], 'V10 1-6-5-10-2-7-3-8-4-9': [1,6,5,10,2,7,3,8,4,9],
        'V6 1-2-3-4-5-6': [1,2,3,4,5,6]}
def lines(n):
    for p in sorted(glob.glob(os.path.join(L, n + '.*.txt'))):
        for ln in open(p):
            m = LN.match(ln.rstrip())
            if m: yield m.groups()
for n in sys.argv[1:]:
    d = data(n); big = len(d) == 262144
    cal = [1] if big else [1, 8]
    print('==', n)
    for nm, seq in FIRE.items():
        pat = bytes(seq)
        for bk in cal:
            base = off(n, bk, 0x2000); end = base + 0xE000
            i = d.find(pat, base, end); k = 0
            while i >= 0 and k < 3:
                print('  fire %-28s %x:%04X' % (nm, bk, i - base + 0x2000)); k += 1
                i = d.find(pat, i + 1, end)
    L_ = list(lines(n))
    for idx, (bk, a, by, mn, ops) in enumerate(L_):
        bs = by.split(',')
        if mn == 'ldw' and bs[0] == 'a1' and bs[1:3] == ['64', '0f']:
            win = L_[max(0, idx - 3): idx + 10]
            tab = [x for x in win if x[3] == 'ldw' and x[2].startswith('a1,') and x[2].split(',')[1:3] != ['64', '0f'] and x[2].split(',')[1:3] != ['ed', 'cb']]
            cnt = [x for x in win if x[3] == 'ldb' and x[2].startswith('b1,')]
            for t in tab[:1]:
                ta = int(t[2].split(',')[2] + t[2].split(',')[1], 16)
                tb = int(bk, 16)
                try: tv = hexs(n, tb, ta, 10)
                except Exception: tv = '?'
                print('  hlos %s:%s table %x:%04X = %s  count-byte %s' % (bk, a.upper(), tb, ta, tv, cnt[0][4] if cnt else '?'))
        if mn == 'stw' and bs[0] == 'c3' and bs[1:4] == ['01', '61', '0f']:
            prev = L_[max(0, idx - 8): idx]
            src = [x for x in prev if x[3] in ('ldw',) and x[4].startswith('R' + bs[4] + ',') or x[4].endswith(',R' + bs[4])]
            print('  hcnt %s:%s %s  src %s' % (bk, a.upper(), ops, '; '.join('%s:%s %s %s' % (x[0], x[1], x[3], x[4]) for x in src[-1:])))
        if mn == 'ldw' and bs[0] == 'a1' and bs[1:3] == ['40', '0f']:
            win = L_[idx: idx + 4]
            for t in win[1:]:
                if t[3] == 'ldw' and t[2].startswith('a1,'):
                    ta = int(t[2].split(',')[2] + t[2].split(',')[1], 16)
                    try: tv = hexs(n, int(bk, 16), ta, 16)
                    except Exception: tv = '?'
                    print('  dco  %s:%s table %s:%04X = %s' % (bk, a.upper(), bk, ta, tv)); break
        if bs[-1] == '0c' and mn in ('ldb', 'orb', 'an2b') and ops.startswith('Rc,'):
            print('  hsim %s:%s %s %s' % (bk, a.upper(), mn, ops))
    # coil-primary codes as words in bank 1
    bk1 = off(n, 1, 0x2000)
    for code in (0x0351, 0x0352, 0x0353, 0x0354, 0x0355, 0x0356, 0x0357, 0x0358):
        hits = []
        j = d.find(bytes([code & 0xff, code >> 8]), bk1, bk1 + 0xE000)
        while j >= 0 and len(hits) < 4:
            hits.append('1:%04X' % (j - bk1 + 0x2000)); j = d.find(bytes([code & 0xff, code >> 8]), j + 1, bk1 + 0xE000)
        print('  p%04X %s' % (code, ' '.join(hits)))
