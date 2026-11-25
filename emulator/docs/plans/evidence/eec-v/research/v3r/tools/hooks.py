"""Table- and function-lookup hook patterns on every bank of every image (out/hooks.tsv).

Patterns (byte offsets as in emulator/src/tables.rs find_hooks):
  T61  ml3b Rt,Rn,Rr | ad2b Rt,Rc | jnc +2 | incb Rt+1 | ad2w Rb,Rt
       5c r n t  74 c t  d3 02  17 t+1  64 t b                     (the 8061 2-D lookup)
  T65  ml3b Rt,Rn,Rr | ad2b Rt,Rc | adcb Rt+1,R0 | ad2w Rb,Rt
       5c r n t  74 c t  b4 00 t+1  64 t b                         (the carry folded into adcb)
  F61b/F61w  cmp Rin,[Rp+step] | jb Bx,flags,+4 | jc +10 | sjmp +2 | jge +6 | ad2w Rp,step | sjmp entry
       (tables.rs funcs(), byte step 2 / word step 4)
For each hit: bank:addr, the registers, whether the hit is walked code (instruction start in
out/walks/<member>.pkl), and the number of walked call/scall sites whose target is the routine
entry (the PUSHP before the hit when there is one, else the hit).
Usage: python3 -I hooks.py
"""
import glob
import os
import pickle
import sys
from collections import Counter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import Image, short  # noqa: E402

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'out')


def scan(buf):
    hits = []
    for i in range(0x2000, 0xFFF0):
        b = buf[i:i + 20]
        if len(b) < 20:
            break
        if b[0] == 0x5C and b[4] == 0x74 and b[6] == b[3]:
            if b[7] == 0xD3 and b[8] == 0x02 and b[9] == 0x17 and b[10] == (b[3] + 1) & 0xFF and b[11] == 0x64 and b[12] == b[3]:
                hits.append(('T61', i, dict(row=b[1], ncols=b[2], tmp=b[3], col=b[5], base=b[13])))
            if b[7] == 0xB4 and b[8] == 0x00 and b[9] == (b[3] + 1) & 0xFF and b[10] == 0x64 and b[11] == b[3]:
                hits.append(('T65', i, dict(row=b[1], ncols=b[2], tmp=b[3], col=b[5], base=b[12])))
        for op, step, name in ((0x9B, 2, 'F61b'), (0x8B, 4, 'F61w')):
            if b[0] == op and b[2] == step and b[4] & 0xF8 == 0x38 and b[6] == 0x04 and list(b[7:13]) == [0xDB, 0x0A, 0x20, 0x02, 0xD6, 0x06] \
                    and b[13] == 0x65 and b[14] == step and b[15] == 0x00 and b[16] == b[1] and list(b[17:19]) == [0x27, 0xED]:
                hits.append((name, i, dict(ptr=b[1], input=b[3], flags=b[5])))
    return hits


def main():
    rows = []
    for p in sorted(glob.glob(os.path.join(OUT, 'walks', '*.pkl'))):
        with open(p, 'rb') as f:
            r = pickle.load(f)
        img = Image(r['group'], r['member'], r['path'])
        targets = Counter()
        for (b, a), v in r['ins'].items():
            ln, kind, rb, tgt = v
            if kind in ('call', 'scall') and tgt is not None:
                targets[(rb if rb is not None else b, tgt)] += 1
        for bk in sorted(img.banks):
            for kind, a, regs in scan(img.banks[bk]):
                entry = a - 1 if img.banks[bk][a - 1] == 0xF2 else a
                rows.append((r['group'], short(r['member']), kind, '%x:%04x' % (bk, a), '%x:%04x' % (bk, entry),
                             ' '.join('%s=R%02x' % kv for kv in regs.items()),
                             (bk, a) in r['ins'], targets[(bk, entry)]))
    with open(os.path.join(OUT, 'hooks.tsv'), 'w') as f:
        f.write('group\timage\tpattern\thit\tentry\tregisters\twalked\twalked_call_sites\n')
        for row in rows:
            f.write('\t'.join(str(x) for x in row) + '\n')
    per = Counter((r[0], r[1], r[2]) for r in rows)
    imgs = sorted({(r[0], r[1]) for r in rows} | {(pickle.load(open(p, 'rb'))['group'], short(pickle.load(open(p, 'rb'))['member'])) for p in glob.glob(os.path.join(OUT, 'walks', '*.pkl'))})
    for g, m in imgs:
        print('%-6s %-20s %s' % (g, m[:20], ' '.join('%s=%d' % (k, per[(g, m, k)]) for k in ('T61', 'T65', 'F61b', 'F61w'))))


if __name__ == '__main__':
    main()
