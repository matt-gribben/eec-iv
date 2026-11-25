"""Compare the static walk of NGIC9A5 (out/walks/dantob-12af-ngic9a5-256k.pkl) with dantob's
SAD 4.0.5 listing (web/dl-dantob/NGIC9_lst.txt): which instruction starts each one has.

Listing lines are 'BAAAA: bytes  mnemonic ...' with B the bank digit. Data kinds (func, table,
word, byte, vect, #args, ???, timer, fill, text, struct) are not instructions; 'bank' is the
ROMBANK prefix that SAD shows as its own line (10 nn), so the instruction after it starts 2 bytes
earlier in the walk's terms (the walk keeps prefix + instruction as one).

Prints per-bank counts: both, listing only, walk only; and the first ranges of each kind.
Usage: python3 -I listcmp.py LISTING WALK.pkl
"""
import pickle
import re
import sys
from collections import defaultdict

DATA = {'func', 'table', 'word', 'byte', 'vect', '#args', '???', 'timer', 'fill', 'text', 'struct', 'long'}
LINE = re.compile(r'^([0-9a-f])([0-9a-f]{4}): ([0-9a-f,]+)\s+(\S+)')


def listing(path):
    ins, data, args = {}, set(), set()
    prev_bank = None
    with open(path, encoding='latin-1') as f:
        for ln in f:
            m = LINE.match(ln)
            if not m:
                continue
            b, a, bys, mn = int(m.group(1), 16), int(m.group(2), 16), m.group(3), m.group(4)
            n = len(bys.split(','))
            if mn == 'bank':
                prev_bank = (b, a)
                continue
            if mn in DATA:
                for i in range(n):
                    (args if mn == '#args' else data).add((b, a + i))
                prev_bank = None
                continue
            start = a
            if prev_bank and prev_bank == (b, a - 2):
                start = a - 2
            ins[(b, start)] = (mn, bys)
            prev_bank = None
    return ins, data, args


def ranges(xs):
    out = []
    for a in sorted(xs):
        if out and a - out[-1][1] <= 16:
            out[-1][1] = a
        else:
            out.append([a, a])
    return out


def main():
    lst, data, args = listing(sys.argv[1])
    with open(sys.argv[2], 'rb') as f:
        r = pickle.load(f)
    walk = set(r['ins'])
    inl = set()
    for (b, site), k in r['inline'].items():
        ln = r['ins'][(b, site)][0]
        for i in range(k):
            inl.add((b, site + ln + i))
    L = set(lst)
    for b in sorted({k[0] for k in L | walk}):
        lb = {a for (bb, a) in L if bb == b}
        wb = {a for (bb, a) in walk if bb == b}
        both = lb & wb
        lo = lb - wb
        wo = wb - lb
        print('bank %x: listing %d, walk %d, both %d, listing only %d, walk only %d' % (b, len(lb), len(wb), len(both), len(lo), len(wo)))
        for tag, s in (('listing only', lo), ('walk only', wo)):
            rr = ranges(s)
            print('   %s: %d ranges; first: %s' % (tag, len(rr), ' '.join('%x:%04x-%04x' % (b, x, y) for x, y in rr[:12])))
    # walk-only starts that the listing calls data or #args
    wd = sorted(k for k in walk - L if k in data or k in args)
    print('walk starts the listing marks as data/#args: %d; first %s' % (len(wd), ' '.join('%x:%04x' % k for k in wd[:20])))
    # inline argument bytes of the walk that the listing decodes as instructions
    li = sorted(k for k in L if k in inl)
    print('listing instruction starts on walk inline-argument bytes: %d; first %s' % (len(li), ' '.join('%x:%04x' % k for k in li[:20])))
    la = sorted(k for k in args if k not in inl)
    print('listing #args bytes the walk does not hold as inline bytes: %d; first %s' % (len(la), ' '.join('%x:%04x' % k for k in la[:20])))


if __name__ == '__main__':
    main()
