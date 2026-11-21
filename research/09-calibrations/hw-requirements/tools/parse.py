"""Parse `hwscan run` reports and `hwstatic` output into per-image facts.

Library used by classify.py. Every number here is read from the run reports; nothing is guessed.
"""
import re
from collections import defaultdict

WINDOWS = ['keyon_early', 'keyon_late', 'crank', 'idle', 'mid', 'high']
RUNNING = ['idle', 'mid', 'high']


def _mmm(s):
    if s == '-':
        return None
    return [float(x) for x in s.split('/')]


def parse_report(path):
    img = {'runs': {}}
    run = None
    win = None
    for line in open(path, encoding='utf-8'):
        line = line.rstrip('\n')
        f = line.split('\t')
        if f[0] == 'image':
            img['key'], img['path'] = f[1], f[2]
            for kv in f[3:]:
                k, v = kv.split('=', 1)
                img[k] = v
            img['pips_per_rev'] = float(img['pips_per_rev'])
            img['tick'] = float(img['tick'])
        elif f[0] == '## run base' or line.startswith('## run '):
            name = line[len('## run '):]
            run = {'name': name, 'hso_cmd': {}, 'masks': {}, 'bit_tests': [], 'win': {}, 'ext_pages': {},
                   'windows': {}, 'cov_new': 0, 'cov_lost': 0}
            img['runs'][name] = run
            win = None
        elif f[0] == 'events':
            run['events'] = {kv.split('=')[0]: kv.split('=')[1] for kv in f[1:]}
            m = re.search(r'ints=\[([^\]]*)\]', line)
            run['ints'] = [int(x) for x in m.group(1).split(',')]
        elif f[0] in ('cov_new', 'cov_lost'):
            run[f[0]] = int(f[1])
            run[f[0] + '_pcs'] = f[2] if len(f) > 2 else ''
        elif f[0] == 'cov':
            run['cov'] = int(f[1])
        elif f[0] == 'hso_cmd':
            run['hso_cmd'][int(f[1], 16)] = (int(f[2]), f[3])
        elif f[0] == 'hsi_mask':
            run['masks'][int(f[1], 16)] = f[2]
        elif f[0] == 'hsi_sample_reads':
            run['sample_reads'] = f[1] if len(f) > 1 else ''
        elif f[0] == 'hsi_bit_test':
            run['bit_tests'].append((f[1], int(f[2]), f[3]))
        elif f[0] in ('lso_writers', 'bidi_writers'):
            run[f[0]] = {'pcs': f[1], 'or': int(f[2][3:], 2), 'and': int(f[3][4:], 2), 'n': int(f[4][2:])}
        elif f[0] == 'ext_page':
            d = {kv.split('=')[0]: kv.split('=')[1] for kv in f[2:]}
            run['ext_pages'][int(f[1], 16)] = d
        elif f[0] == 'win':
            d = {kv.split('=')[0]: kv.split('=', 1)[1] for kv in f[2:]}
            run['win'][int(f[1], 16)] = d
        elif line.startswith('# window'):
            name = f[0].split()[-1]
            win = {'pips': int(f[1].split('=')[1]), 'secs': float(f[2].split('=')[1]), 'hso': {},
                   'seq': [], 'phase': [], 'lso': None, 'bidi': None, 'ad': {}, 'winw': {}}
            run['windows'][name] = win
        elif f[0] == 'hso':
            ch = int(f[1])
            d = {}
            for kv in f[2:]:
                if '=' in kv:
                    k, v = kv.split('=')
                    d[k] = v
                else:
                    d[kv] = True
            e = {'sets': int(d['sets'])}
            if 'high_hold' in d:
                e['hold'] = True
            else:
                e.update(per_s=float(d['per_s']), per_pip=float(d['per_pip']), duty=float(d['duty']),
                         width=_mmm(d['width_us']), period=_mmm(d['period_us']))
            win['hso'][ch] = e
        elif f[0] == 'hso_seq':
            win['seq'] = [int(x) for x in f[1].split()] if len(f) > 1 and f[1] else []
        elif f[0] == 'hso_phase':
            win['phase'] = [(int(x.split('@')[0]), float(x.split('@')[1])) for x in f[1].split()] if len(f) > 1 and f[1] else []
        elif f[0] in ('lso', 'bidi'):
            end = int(f[1][4:], 2)
            bits = []
            for x in f[2].split():
                b, t, fr = x.split(':')
                bits.append((int(t), float(fr)))
            win[f[0]] = {'end': end, 'bits': bits}
        elif f[0] == 'ad':
            if len(f) > 1 and f[1]:
                for x in f[1].split():
                    c, r = x.split(':')
                    win['ad'][int(c)] = float(r)
        elif f[0] == 'winw':
            if len(f) > 1 and f[1]:
                for x in f[1].split():
                    a, n, last, vals = x.split(':')
                    win['winw'][int(a, 16)] = (int(n), int(last, 16), vals)
    return img


def parse_static(path):
    out = {}
    cur = None
    for line in open(path, encoding='utf-8'):
        f = line.rstrip('\n').split('\t')
        if f[0] == 'image':
            cur = {'ports': {}}
            out[f[2]] = cur
        elif f[0] == 'port':
            d = {kv.split('=')[0]: kv.split('=', 1)[1] for kv in f[2:]}
            cur['ports'][f[1]] = d
        elif f[0] == 'hsi_sample':
            d = {kv.split('=')[0]: kv.split('=', 1)[1] for kv in f[1:]}
            cur['hsi_sample'] = d
    return out
