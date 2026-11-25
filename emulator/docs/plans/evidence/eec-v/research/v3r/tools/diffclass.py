"""Step 2 of the key census: classify every differing byte between images.

For each pair it reports differing byte ranges per bank, each classed as
  walked  inside a walked instruction, inline argument or vector word of either image: the
          program differs, so a key that hashes reached code (identity.rs scheme) splits;
  near    not walked, but within 8 bytes of walked program bytes in the same bank in either
          image: depends on how far V3b's walk reaches;
  data    elsewhere (calibration, tables, VID, fill).
The program fingerprint of an image is sha256 over every (bank, addr, byte) of its walk; images
with equal fingerprints have identical walked program (a model of the V3b key, not the key).

Never prints byte values in 9:FF80-9:FF90 (VIN field).

Usage: python3 -I diffclass.py   (reads out/walks/*.pkl, writes out/fingerprints.tsv, out/diffs.tsv,
       out/walked-diffs.txt)
"""
import glob
import hashlib
import os
import pickle
import subprocess
import sys
from collections import defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import Image, DIS, short  # noqa: E402

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'out')

PAIRS_EXTRA = [  # cross-group pairs worth comparing (layout look-alikes)
    ('pcmhacking-jcol-170919c2-nw', 'pcmhacking-dnl0-256k'),
    ('pcmhacking-jcol-170919c2-nw', 'pcmhacking-drosos-stock'),
    ('pcmhacking-jcol-170919c2-nw', 'pcmhacking-stock-read-cesar'),
    ('dantob-22va-ngica2z-256k', 'dantob-12af-ngic9a5-256k'),
    ('pcmhacking-wadc-updated-to-wade-n9xj6d7', 'dantob-12af-ngic9a5-256k'),
    ('pcmhacking-wana-au1-n9xl1n6', 'dantob-12af-ngic9a5-256k'),
    ('pcmhacking-wana-au1-n9xl1n6', 'pcmhacking-wadc-updated-to-wade-n9xj6d7'),
    ('eecanalyzer-jje1', 'eecanalyzer-bbs4'),
    ('eecanalyzer-xdt2', 'eecanalyzer-bbs4'),
    ('mercury64-mpon-200601b3b2', 'mercury64-cbr2'),
    ('pcmhacking-roger-stock', 'pcmhacking-dnl0-256k'),
    ('efidynotuning-2l2aac-pyaf246', 'pcmhacking-dnl0-256k'),
    ('efidynotuning-2l2aac-pyaf246', 'pcmhacking-jcol-170919c2-nw'),
    ('eecforum-ruth', 'pcmhacking-dnl0-256k'),
]


def load():
    recs = {}
    for p in sorted(glob.glob(os.path.join(OUT, 'walks', '*.pkl'))):
        with open(p, 'rb') as f:
            r = pickle.load(f)
        recs[r['member']] = r
    return recs


def fingerprint(r):
    h = hashlib.sha256()
    for (b, a), v in sorted(r['prog'].items()):
        h.update(bytes([b, a & 0xFF, a >> 8, v]))
    return h.hexdigest()


def ranges(addrs):
    out = []
    for a in sorted(addrs):
        if out and a == out[-1][1] + 1:
            out[-1][1] = a
        else:
            out.append([a, a])
    return out


def dis_line(path, b, a):
    out = subprocess.run([DIS, path, '%x:%x' % (b, a), '1'], capture_output=True, text=True).stdout.splitlines()
    return out[-1].split(':', 2)[-1].strip() if out else ''


def compare(ra, rb, ims):
    A, B = ims[ra['member']], ims[rb['member']]
    pa, pb = ra['prog'], rb['prog']
    walked_bytes = defaultdict(set)
    for (b, a) in list(pa) + list(pb):
        walked_bytes[b].add(a)
    res = {'walked': defaultdict(list), 'near': defaultdict(list), 'data': defaultdict(list)}
    counts = defaultdict(int)
    for b in sorted(set(A.banks) | set(B.banks)):
        if b not in A.banks or b not in B.banks:
            counts['bank-missing'] += 1
            continue
        ba, bb = A.banks[b], B.banks[b]
        diff = [x for x in range(0x2000, 0x10000) if ba[x] != bb[x]]
        wb = walked_bytes[b]
        for x in diff:
            if x in wb:
                c = 'walked'
            elif any((x + d) in wb for d in range(-8, 9)):
                c = 'near'
            else:
                c = 'data'
            res[c][b].append(x)
            counts[c] += 1
    return res, counts


def main():
    recs = load()
    ims = {}
    for m, r in recs.items():
        ims[m] = Image(r['group'], m, r['path'])
    fps = {m: fingerprint(r) for m, r in recs.items()}
    # fingerprint classes
    cls = defaultdict(list)
    for m, fp in fps.items():
        cls[fp].append(m)
    with open(os.path.join(OUT, 'fingerprints.tsv'), 'w') as f:
        f.write('group\tmember\tprogram_fingerprint\tinstructions\tprogram_bytes\tclass_size\n')
        for m in sorted(recs, key=lambda m: (recs[m]['group'], m)):
            r = recs[m]
            f.write('%s\t%s\t%s\t%d\t%d\t%d\n' % (r['group'], m, fps[m][:16], r['stats']['instructions'],
                                                  len(r['prog']), len(cls[fps[m]])))
    # pairs: each group member against the group's first member, plus the extra pairs
    groups = defaultdict(list)
    for m, r in recs.items():
        groups[r['group']].append(m)
    pairs = []
    for g, ms in sorted(groups.items()):
        ms = sorted(ms)
        ref = {'CDAN4': 'eecanalyzer-bbs4', 'NGIC9': 'dantob-12af-ngic9a5-256k',
               'NGICA': 'dantob-22va-ngica2z-256k', 'CCAQA': 'eecanalyzer-a4x2',
               'CVAF1': 'pcmhacking-dnl0-256k'}.get(g, ms[0])
        for m in ms:
            if m != ref:
                pairs.append((m, ref))
    pairs += [p for p in PAIRS_EXTRA if p[0] in recs and p[1] in recs]
    lines = []
    with open(os.path.join(OUT, 'diffs.tsv'), 'w') as f:
        f.write('member\treference\tsame_fingerprint\twalked_bytes\tnear_bytes\tdata_bytes\twalked_ranges\n')
        for (m, ref) in pairs:
            res, counts = compare(recs[m], recs[ref], ims)
            wr = []
            for b in sorted(res['walked']):
                for lo, hi in ranges(res['walked'][b]):
                    wr.append('%x:%04x-%04x' % (b, lo, hi) if hi > lo else '%x:%04x' % (b, lo))
            f.write('%s\t%s\t%s\t%d\t%d\t%d\t%s\n' % (m, ref, fps[m] == fps[ref], counts['walked'], counts['near'],
                                                       counts['data'], ' '.join(wr[:60]) + (' ...(%d)' % len(wr) if len(wr) > 60 else '')))
            lines.append('== %s vs %s: walked %d, near %d, data %d bytes; fingerprints %s' % (
                short(m), short(ref), counts['walked'], counts['near'], counts['data'],
                'equal' if fps[m] == fps[ref] else 'differ'))
            shown = 0
            for b in sorted(res['walked']):
                for lo, hi in ranges(res['walked'][b]):
                    if shown >= 25:
                        break
                    shown += 1
                    # the instruction holding lo in either walk
                    def owner(r):
                        for s in range(lo, lo - 8, -1):
                            t = r['ins'].get((b, s))
                            if t and s + t[0] > lo:
                                return s
                        return None
                    sa, sb = owner(recs[m]), owner(recs[ref])
                    s = sa if sa is not None else sb
                    if s is None or not (b != 9 or s < 0xFF80 or s > 0xFF90):
                        lines.append('   %x:%04x-%04x (inline argument or vector bytes)' % (b, lo, hi))
                        continue
                    la = dis_line(ims[m].path, b, s)
                    lb = dis_line(ims[ref].path, b, s)
                    lines.append('   %x:%04x-%04x  %s: %x:%04x %s | %s: %s' % (b, lo, hi, short(m), b, s, la, short(ref), lb))
    with open(os.path.join(OUT, 'walked-diffs.txt'), 'w') as f:
        f.write('\n'.join(lines) + '\n')
    print('fingerprint classes:')
    for fp, ms in sorted(cls.items(), key=lambda kv: (recs[kv[1][0]]['group'], -len(kv[1]))):
        print('  %s %-6s x%-2d %s' % (fp[:12], recs[ms[0]]['group'], len(ms), ' '.join(short(x) for x in sorted(ms))))


if __name__ == '__main__':
    main()
