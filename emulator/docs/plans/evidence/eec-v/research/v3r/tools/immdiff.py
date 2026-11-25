"""For pairs of images whose walks differ: are the walks the same shape (same instruction starts,
lengths, kinds, inline sites and lengths), and is every differing walked byte an immediate
operand byte? Also gives the class count under three hashes of the walked program:
  full     every walked byte (the identity.rs scheme, the V3b plan)
  noimm    immediate operand bytes of walked instructions replaced by a marker
Usage: python3 -I immdiff.py   (reads out/walks/*.pkl; writes out/immdiff.tsv, out/classes.tsv)
"""
import glob
import hashlib
import os
import pickle
import sys
from collections import defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import Image, short  # noqa: E402
from dec65 import decode  # noqa: E402

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'out')


_IMM_CACHE = {}


def imm_bytes(img, b, a, ln):
    """Offsets inside the instruction at b:a that hold its immediate operand, found by a flip
    test: a byte is immediate when changing it changes only the decoded immediate value (kind,
    length, registers, target unchanged)."""
    buf = img.banks[b]
    raw = bytes(buf[a:a + ln])
    if raw in _IMM_CACHE:
        return _IMM_CACHE[raw]
    base = decode(lambda x: raw[x - a] if 0 <= x - a < ln else 0xFF, a)
    out = set()
    if isinstance(base.a, tuple) and base.a[0] == 'imm':
        sig = (base.kind, base.len, base.b, base.d, base.reg, base.alu, base.size, base.rombank)
        for o in range(ln):
            alt = bytearray(raw)
            alt[o] ^= 0x5A
            d = decode(lambda x: alt[x - a] if 0 <= x - a < ln else 0xFF, a)
            if (d.kind, d.len, d.b, d.d, d.reg, d.alu, d.size, d.rombank) == sig and \
                    isinstance(d.a, tuple) and d.a[0] == 'imm' and d.a[1] != base.a[1]:
                out.add(o)
    _IMM_CACHE[raw] = out
    return out


def load():
    recs = {}
    for p in sorted(glob.glob(os.path.join(OUT, 'walks', '*.pkl'))):
        with open(p, 'rb') as f:
            r = pickle.load(f)
        recs[r['member']] = r
    return recs


def shape(r):
    return ({k: (v[0], v[1]) for k, v in r['ins'].items()}, dict(r['inline']))


def fp(r, img, mask_imm):
    h = hashlib.sha256()
    imm = set()
    if mask_imm:
        for (b, a), v in r['ins'].items():
            for o in imm_bytes(img, b, a, v[0]):
                imm.add((b, a + o))
    for (b, a), v in sorted(r['prog'].items()):
        h.update(bytes([b, a & 0xFF, a >> 8, 0xEE if (b, a) in imm else v, 1 if (b, a) in imm else 0]))
    return h.hexdigest()[:16]


def main():
    recs = load()
    imgs = {m: Image(r['group'], m, r['path']) for m, r in recs.items()}
    full = {m: fp(r, imgs[m], False) for m, r in recs.items()}
    noimm = {m: fp(r, imgs[m], True) for m, r in recs.items()}
    with open(os.path.join(OUT, 'classes.tsv'), 'w') as f:
        f.write('group\tmember\tfull\tnoimm\tfull_class_size\tnoimm_class_size\n')
        cf = defaultdict(list)
        cn = defaultdict(list)
        for m in recs:
            cf[full[m]].append(m)
            cn[noimm[m]].append(m)
        for m in sorted(recs, key=lambda m: (recs[m]['group'], m)):
            f.write('%s\t%s\t%s\t%s\t%d\t%d\n' % (recs[m]['group'], m, full[m], noimm[m], len(cf[full[m]]), len(cn[noimm[m]])))
    groups = defaultdict(list)
    for m, r in recs.items():
        groups[r['group']].append(m)
    print('classes: full %d, noimm %d (of %d images)' % (len(set(full.values())), len(set(noimm.values())), len(recs)))
    for g, ms in sorted(groups.items()):
        print('  %-6s images %2d  full keys %2d  noimm keys %2d' % (g, len(ms), len({full[m] for m in ms}), len({noimm[m] for m in ms})))
    # pairwise detail within a group, against its first member
    refs = {'CDAN4': 'eecanalyzer-bbs4', 'CCAQA': 'eecanalyzer-a4x2', 'CVAF1': 'pcmhacking-dnl0-256k'}
    rows = []
    for g, ref in refs.items():
        R = recs[ref]
        for m in sorted(groups[g]):
            if m == ref:
                continue
            M = recs[m]
            sa, sb = shape(R), shape(M)
            same_shape = sa == sb
            diff = [k for k in set(R['prog']) | set(M['prog']) if R['prog'].get(k) != M['prog'].get(k)]
            kinds = defaultdict(int)
            for (b, a) in diff:
                # owner instruction
                own = None
                for s in range(a, a - 8, -1):
                    v = R['ins'].get((b, s))
                    if v and s + v[0] > a:
                        own = (s, v[0])
                        break
                if own is None:
                    kinds['not-in-instruction'] += 1
                    continue
                s, ln = own
                o = a - s
                if o in imm_bytes(imgs[ref], b, s, ln) and o in imm_bytes(imgs[m], b, s, ln):
                    kinds['imm'] += 1
                elif o == 0:
                    kinds['opcode'] += 1
                else:
                    kinds['other-operand'] += 1
            rows.append((g, short(m), short(ref), same_shape, len(diff), dict(kinds)))
    with open(os.path.join(OUT, 'immdiff.tsv'), 'w') as f:
        f.write('group\tmember\treference\tsame_walk_shape\twalked_bytes_differing\tby_role\n')
        for row in rows:
            f.write('\t'.join(str(x) for x in row) + '\n')
            print('   ', row)


if __name__ == '__main__':
    main()
