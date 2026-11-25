"""Per-family table of inline-argument callees, from the walks (out/walks/*.pkl).

One row per (family representative, callee) whose call sites skip k > 0 bytes, or that never
return to the call ('up'), or that the sandbox left unresolved. Columns: family, image, callee,
call sites in the walk, k per site (count), how the sandbox decided (ret = a RET came back through
the slot; slot = the slot held ret + k when a device wait stopped the run), and the first two
instructions of the callee (pinned eec-dis).

Writes out/inline-callees.tsv. Usage: python3 -I inline_table.py
"""
import os
import subprocess
import sys
from collections import Counter, defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import DIS, short  # noqa: E402
from diffclass import load  # noqa: E402

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'out')
REPS = ['eecforum-ruth', 'eecanalyzer-a4x2', 'eecanalyzer-bbs4', 'eecanalyzer-jje1', 'eecanalyzer-xdt2',
        'pcmhacking-dnl0-256k', 'pcmhacking-jcol-170919c2-nw', 'pcmhacking-roger-stock',
        'pcmhacking-wadc-updated-to-wade-n9xj6d7', 'pcmhacking-wana-au1-n9xl1n6', 'dantob-12af-ngic9a5-256k',
        'dantob-22va-ngica2z-256k', 'efidynotuning-2l2aac-pyaf246', 'mercury64-mpon-200601b3b2',
        'mercury64-cbr2', 'p3m']


def first(path, b, a, n=2):
    out = subprocess.run([DIS, path, '%x:%x' % (b, a), str(n)], capture_output=True, text=True).stdout.splitlines()[1:]
    return ' ; '.join(' '.join(l.split()[2:]) if len(l.split()) > 2 else l for l in out)


def main():
    recs = load()
    rows = []
    for m in REPS:
        r = recs[m]
        for (cb, c), dist in sorted(r['callees'].items()):
            ks = {k: v for k, v in dist.items() if k not in (0,)}
            if not ks:
                continue
            n = sum(dist.values())
            # how per callee
            hw = Counter()
            for (b, site), how in r['inline_how'].items():
                ins = r['ins'].get((b, site))
                if ins and ins[3] == c:
                    tb = ins[2] if ins[2] is not None else b
                    if tb == cb:
                        hw[how.split(':')[0]] += 1
            rows.append((r['group'], short(m), '%x:%04x' % (cb, c), n,
                         ' '.join('%s x%d' % (k, v) for k, v in sorted(ks.items(), key=lambda kv: str(kv[0]))),
                         ' '.join('%s x%d' % kv for kv in sorted(hw.items())), first(r['path'], cb, c)))
    with open(os.path.join(OUT, 'inline-callees.tsv'), 'w') as f:
        f.write('family\timage\tcallee\tsites\tskip_per_site\tdecided_by\tfirst_instructions\n')
        for row in rows:
            f.write('\t'.join(str(x) for x in row) + '\n')
    fam = Counter(r[0] for r in rows)
    print(dict(fam))


if __name__ == '__main__':
    main()
