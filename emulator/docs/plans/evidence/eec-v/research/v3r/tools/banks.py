"""Step 1 of the key census: byte compare of every bank of every image (FACT).

Writes out/banks.tsv: one row per image with its bank map, sha256 and a short hash of each bank's
0x2000-0xFFFF, plus bank 9 below 0xFF00 (the VID block 9:FF00-FFFF excluded), and the cluster
label of each bank content. Prints the clusters.
"""
import hashlib
import os
import sys
from collections import defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import load_all  # noqa: E402

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'out')


def h(bs):
    return hashlib.sha256(bytes(bs)).hexdigest()[:12]


def main():
    ims = load_all()
    rows = []
    clusters = defaultdict(lambda: defaultdict(list))
    for im in ims:
        hs = {}
        for b in sorted(im.banks):
            hs[b] = h(im.banks[b][0x2000:0x10000])
            clusters[b][hs[b]].append(im.name)
        if 9 in im.banks:
            hs['9lo'] = h(im.banks[9][0x2000:0xFF00])
            clusters['9lo'][hs['9lo']].append(im.name)
        rows.append((im, hs))
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, 'banks.tsv'), 'w') as f:
        f.write('group\tmember\tfile\tsize\tsha256\tsha_matches_group\tfile_order\tbank0\tbank1\tbank8\tbank9\tbank9_below_FF00\n')
        for im, hs in rows:
            f.write('\t'.join([im.group, im.member, os.path.relpath(im.path, MAIN),
                               str(im.size), im.sha256, str(im.sha_ok), ','.join(map(str, im.order))] +
                              [hs.get(b, '') for b in (0, 1, 8, 9, '9lo')]) + '\n')
    for b in (0, 1, 8, 9, '9lo'):
        print('== bank', b)
        for k, v in sorted(clusters[b].items(), key=lambda kv: -len(kv[1])):
            print('  %s x%d: %s' % (k, len(v), ' '.join(v)))


if __name__ == '__main__':
    main()
