"""Turn `hwscan` reports into per-image hardware facts (rules below; every output names its rule).

usage: python3 classify.py <reports dir> <static.txt> <list.tsv> <out.json>

Rules (applied to the base run unless stated):
- HSO pin channel, engine-synchronous: sets per PIP in idle, mid and high within 20 % of each other.
  Rate per PIP r; per cycle = r x cylinders (cylinders = 2 x PIPs per rev).
  - r = 1 and idle duty 0.4-0.6: SPOUT-type (50 % duty, one pulse per PIP).
  - r = 1 and idle high time below 4 ms: SAW-type (narrow pulse per PIP, width carries advance).
  - one per cycle (0.8-1.25), width 0.5-60 ms: sequential injector.
  - one per revolution, width 0.5-60 ms: bank injector.
- HSO pin channel, time-based: sets per second in idle, mid and high within 20 %: a fixed-frequency
  output (PWM); frequency = sets per second, duty = high fraction.
- HSO pin channel that pulses in some windows and is held in others: also fixed frequency when it
  runs at 10 or more sets a second, its rate is steady (within 20 %) in every base-run window where
  it pulses, and that same rate is seen, in the base run or a variant run, in at least two window
  classes with different PIP rates (key-on, crank, idle, mid, high). The windows where it is held
  are kept in `note`.
- LSO/BIDI bit: toggles above 10 per second in a running window = PWM (frequency = toggles/2/s).
  Otherwise its level per window is reported, and named by pattern only (labelled INFERENCE later).
- Sensitivity: a variant run changes an output when an injector width moves > 5 %, an ignition
  pulse phase moves > 0.01 PIP or its width > 3 %, a PWM duty > 0.05, a port bit's high fraction
  > 0.25 (idle or mid), or a value written to the 0x0900-0x0FFF window differs at the end of idle or mid.
"""
import json, os, sys, statistics
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from parse import parse_report, parse_static, RUNNING, WINDOWS


def near(a, b, tol):
    return a > 0 and b > 0 and max(a, b) / min(a, b) <= 1 + tol


def hso_channels(img, run):
    cyl = img['pips_per_rev'] * 2
    out = {}
    chans = set()
    for w in WINDOWS:
        chans |= set(run['windows'][w]['hso'].keys())
    for ch in sorted(chans):
        rw = {w: run['windows'][w]['hso'].get(ch) for w in WINDOWS}
        run_stats = [rw[w] for w in RUNNING if rw[w] and not rw[w].get('hold')]
        d = {'windows': {w: rw[w] for w in WINDOWS if rw[w]}}
        core_ok = all(rw[w] and not rw[w].get('hold') for w in ('idle', 'mid'))
        if all(rw[w] and rw[w].get('hold') for w in RUNNING):
            d['kind'] = 'held high'
        elif not core_ok:
            present = [w for w in WINDOWS if rw[w] and not rw[w].get('hold')]
            held = [w for w in WINDOWS if rw[w] and rw[w].get('hold')]
            parts = []
            if present:
                parts.append('pulses only in ' + ','.join(present))
            if held:
                parts.append('held high in ' + ','.join(held))
            d['kind'] = '; '.join(parts)
        else:
            core = [rw[w] for w in ('idle', 'mid')]
            pp = [s['per_pip'] for s in core]
            ps = [s['per_s'] for s in core]
            idle = rw['idle']
            wmed = idle['width'][1] if idle['width'] else None
            canon = [1.0, 2.0, 1.0 / cyl, 1.0 / img['pips_per_rev']]
            hs = rw['high'] if rw['high'] and not rw['high'].get('hold') else None
            fixed = near(ps[0], ps[1], 0.2) and hs is not None and near(ps[0], hs['per_s'], 0.2)
            if (any(near(pp[0], c, 0.1) for c in canon) and not fixed) or (near(pp[0], pp[1], 0.2) and not fixed):
                # rate from idle (mid can show a cylinder cut or limiter; noted below)
                r = pp[0]
                d['rate_per_pip'] = round(r, 3)
                d['per_cycle'] = round(r * cyl, 2)
                if not near(pp[0], pp[1], 0.2):
                    d['mid_note'] = 'at 2500 rpm: %.3f per PIP' % pp[1]
                if (near(r, 1.0, 0.05) or near(r, 2.0, 0.05)) and not near(pp[0], pp[1], 0.1):
                    d['kind'] = 'engine-synchronous at idle (%.2f per PIP), %.2f per PIP at 2500 rpm' % (pp[0], pp[1])
                elif near(r, 1.0, 0.05) and idle['duty'] >= 0.9 and rw['mid'].get('duty', 0) >= 0.9:
                    d['kind'] = 'narrow low pulse per PIP'
                elif near(r, 1.0, 0.05) and idle['duty'] >= 0.45:
                    d['kind'] = 'wide pulse per PIP (SPOUT-type)'
                elif near(r, 1.0, 0.05) and wmed is not None and wmed < 2000:
                    d['kind'] = 'narrow pulse per PIP'
                elif near(r, 1.0, 0.05) and wmed is not None and idle['duty'] < 0.45:
                    d['kind'] = 'injector-type pulse per PIP'
                elif near(r * cyl, 1.0, 0.25) and wmed and 500 <= wmed <= 150000:
                    d['kind'] = 'injector, once per cycle'
                elif near(r * img['pips_per_rev'], 1.0, 0.25) and wmed and 500 <= wmed <= 150000:
                    d['kind'] = 'injector, once per revolution'
                else:
                    d['kind'] = 'engine-synchronous, %.2f per PIP' % r
            elif fixed or near(ps[0], ps[1], 0.2):
                d['kind'] = 'fixed frequency'
                d['freq_hz'] = round(statistics.median(ps), 1)
                d['duty'] = [round(s['duty'], 3) for s in core]
            else:
                d['kind'] = 'irregular'
            h = rw['high']
            if h and not h.get('hold'):
                d['high'] = {'per_pip': h['per_pip'], 'per_s': h['per_s'], 'duty': h['duty']}
                if d.get('rate_per_pip') and not near(h['per_pip'], d['rate_per_pip'], 0.2):
                    d['high_note'] = 'at 4500 rpm: %.1f per s, duty %.2f (rate changes)' % (h['per_s'], h['duty'])
            elif h and h.get('hold'):
                d['high_note'] = 'at 4500 rpm: held high'
            else:
                d['high_note'] = 'at 4500 rpm: no pulses'
        out[ch] = d
    return out


WCLASS = {'keyon_early': 'key-on', 'keyon_late': 'key-on', 'crank': 'crank', 'idle': 'idle', 'mid': 'mid', 'high': 'high'}


def partial_fixed(img, chans):
    """Reclassify channels that pulse in only some base-run windows as fixed frequency when the
    rate is steady and does not follow the PIP rate (rule in the module docstring)."""
    base = img['runs']['base']
    for ch, d in chans.items():
        if not d['kind'].startswith('pulses only in'):
            continue
        bw = [(w, base['windows'][w]['hso'][ch]) for w in WINDOWS
              if base['windows'][w]['hso'].get(ch) and not base['windows'][w]['hso'][ch].get('hold')]
        rates = [s['per_s'] for _, s in bw]
        f = statistics.median(rates)
        if f < 10 or not all(near(r, f, 0.2) for r in rates):
            continue
        classes = set()
        for r in img['runs'].values():
            for w in WINDOWS:
                s = r['windows'][w]['hso'].get(ch)
                if s and not s.get('hold') and near(s['per_s'], f, 0.2):
                    classes.add(WCLASS[w])
        if len(classes) < 2:
            continue
        d['note'] = d['kind']
        d['kind'] = 'fixed frequency'
        d['freq_hz'] = round(f, 1)
        d['duty_by_window'] = {w: round(s['duty'], 3) for w, s in bw}
        d['duty'] = [round(s['duty'], 3) for _, s in bw]
        d['rate_seen_in'] = sorted(classes)


def injector_pattern(img, run, chans):
    inj = [c for c, d in chans.items() if d['kind'].startswith('injector')]
    res = {'channels': inj}
    if not inj:
        return res
    mid = run['windows']['mid']
    seq = [c for c in mid['seq'] if c in inj]
    # groups: channels set at the same PIP phase
    ph = [(c, p) for c, p in mid['phase'] if c in inj]
    groups = []
    for c, p in ph:
        for g in groups:
            if abs(g['p'] - p) < 0.04:
                g['ch'].add(c)
                break
        else:
            groups.append({'p': p, 'ch': {c}})
    gl = []
    for g in groups:
        s = tuple(sorted(g['ch']))
        if s not in gl:
            gl.append(s)
    res['set_groups'] = [list(g) for g in gl]
    # firing order: first occurrence order in the mid window
    order = []
    for c in seq:
        if c in order:
            break
        order.append(c)
    res['order'] = order
    return res


def port_bits(run, port):
    res = {}
    for b in range(8):
        lv = {}
        pwm = None
        for w in WINDOWS:
            x = run['windows'][w][port]
            t, fr = x['bits'][b]
            secs = run['windows'][w]['secs']
            lv[w] = round(fr, 2)
            if w in RUNNING and t / secs > 10:
                pwm = pwm or {}
                pwm[w] = (round(t / 2 / secs, 1), round(fr, 2))
        res[b] = {'levels': lv, 'pwm': pwm}
    return res


def bit_pattern(lv, pwm):
    if pwm:
        return 'PWM'
    ke, kl, cr = lv['keyon_early'], lv['keyon_late'], lv['crank']
    rn = [lv[w] for w in RUNNING]
    if all(x == 0 for x in [ke, kl, cr] + rn):
        return 'off'
    if all(x >= 0.99 for x in [ke, kl, cr] + rn):
        return 'on'
    if ke > 0.5 and kl < 0.1 and cr > 0.5 and min(rn) > 0.9:
        return 'on at key-on, off after a timeout without PIP, on with PIP'
    if ke > 0.5 and max(rn) < 0.1:
        return 'on at key-on, off when running'
    if ke < 0.1 and kl < 0.1 and min(rn) > 0.9:
        return 'off at key-on, on when running'
    return 'levels ' + ' '.join('%s=%.2f' % (w, lv[w]) for w in WINDOWS)


def features(img, run, chans, inj):
    f = {}
    for w in ('idle', 'mid'):
        W = run['windows'][w]
        ws = [W['hso'][c]['width'][1] for c in inj if c in W['hso'] and W['hso'][c].get('width')]
        if ws:
            f['inj_w_' + w] = statistics.median(ws)
        for c, d in chans.items():
            if d['kind'].endswith('pulse per PIP') or d['kind'].startswith('wide pulse per PIP'):
                ph = [p % 1 for cc, p in W['phase'] if cc == c]
                if ph:
                    f['ign%d_phase_%s' % (c, w)] = statistics.median(ph)
                h = W['hso'].get(c)
                if h and h.get('width'):
                    f['ign%d_w_%s' % (c, w)] = h['width'][1]
            elif d['kind'] in ('fixed frequency',) or d['kind'].startswith('engine-synchronous') or d['kind'] == 'irregular':
                h = W['hso'].get(c)
                f['hso%d_duty_%s' % (c, w)] = h['duty'] if h and 'duty' in h else (1.0 if h and h.get('hold') else 0.0)
            elif d['kind'] == 'held high' or d['kind'].startswith('pulses only') or d['kind'].startswith('held high in'):
                h = W['hso'].get(c)
                f['hso%d_duty_%s' % (c, w)] = h['duty'] if h and 'duty' in h else (1.0 if h and h.get('hold') else 0.0)
        for port in ('lso', 'bidi'):
            for b in range(8):
                f['%s%d_%s' % (port, b, w)] = W[port]['bits'][b][1]
        for a, (n, last, vals) in W['winw'].items():
            if 0x0900 <= a < 0x0A00 or 0x0F00 <= a < 0x1000:
                f['w%04x_%s' % (a, w)] = last
    return f


def changed(fb, fv):
    tags = set()
    for k in set(fb) | set(fv):
        a, b = fb.get(k), fv.get(k)
        base = k.rsplit('_', 1)[0]
        if a is None or b is None:
            if k.startswith('w'):
                tags.add(base[:5])
            elif k.startswith('inj'):
                tags.add('inj_w')
            elif k.startswith('ign'):
                tags.add('pipout ch%s stops/starts' % k[3:].split('_')[0])
            continue
        if k.startswith('inj_w') and abs(a - b) > 0.05 * max(a, 1):
            tags.add('fuel')
        elif k.startswith('ign') and '_phase' in k and min(abs(a - b), 1 - abs(a - b)) > 0.01:
            tags.add('pipout ch%s' % k[3:].split('_')[0])
        elif k.startswith('ign') and '_w' in k and abs(a - b) > 0.03 * max(a, 1):
            tags.add('pipout ch%s' % k[3:].split('_')[0])
        elif k.startswith('hso') and abs(a - b) > 0.05:
            tags.add(base.replace('_duty', ''))
        elif (k.startswith('lso') or k.startswith('bidi')) and abs(a - b) > 0.25:
            tags.add(base)
        elif k.startswith('w') and a != b:
            tags.add(base[:5])
    return sorted(tags)


def windows_used(run):
    rng = []
    for a, d in sorted(run['win'].items()):
        r, w = int(d['r']), int(d['w'])
        if rng and a <= rng[-1]['hi'] + 2:
            rng[-1]['hi'] = a
            rng[-1]['r'] += r
            rng[-1]['w'] += w
            rng[-1]['wpcs'] |= set(x for x in d['wpcs'].split(',') if x)
            rng[-1]['rpcs'] |= set(x for x in d['rpcs'].split(',') if x)
        else:
            rng.append({'lo': a, 'hi': a, 'r': r, 'w': w, 'wpcs': set(x for x in d['wpcs'].split(',') if x),
                        'rpcs': set(x for x in d['rpcs'].split(',') if x)})
    return [{'lo': '%04x' % x['lo'], 'hi': '%04x' % x['hi'], 'reads': x['r'], 'writes': x['w'],
             'wpcs': sorted(x['wpcs'])[:6], 'rpcs': sorted(x['rpcs'])[:6]} for x in rng]


def duce(run):
    """DUCE DCO n: period word at 0x0940+4n, width word at 0x0942+4n (HWREF Table 17-2 row order,
    read from an OCR'd scan: INFERENCE for the exact addresses). Values: last written per window."""
    res = {}
    for n in range(8):
        per = {}
        for w in WINDOWS:
            ww = run['windows'][w]['winw']
            def word(a):
                lo = ww.get(a)
                hi = ww.get(a + 1)
                if lo is None and hi is None:
                    return None
                return (lo[1] if lo else 0) | ((hi[1] if hi else 0) << 8)
            p, wd = word(0x0940 + 4 * n), word(0x0942 + 4 * n)
            if p is not None or wd is not None:
                per[w] = (p, wd)
        if per:
            res[n] = per
    return res


def port092f(run):
    out = {}
    last = None
    for w in WINDOWS:
        x = run['windows'][w]['winw'].get(0x092F)
        if x:
            last = x[1]
        out[w] = last
    return out


def classify(img, st):
    base = img['runs']['base']
    chans = hso_channels(img, base)
    partial_fixed(img, chans)
    inj = injector_pattern(img, base, chans)
    fb = features(img, base, chans, inj['channels'])
    res = {'key': img['key'], 'path': img['path'], 'pips_per_rev': img['pips_per_rev'], 'tick': img['tick'],
           'events': base['events'], 'ints': base['ints'], 'cov': base.get('cov'),
           'hso': chans, 'injectors': inj,
           'seq_idle': base['windows']['idle']['seq'], 'seq_mid': base['windows']['mid']['seq'],
           'hso_cmds': {'%02x' % c: v[0] for c, v in sorted(base['hso_cmd'].items())},
           'hsi_masks': ['%02x' % m for m in sorted(base['masks'])],
           'hsi_sample_reads': base.get('sample_reads', ''),
           'hsi_bit_tests': base['bit_tests'],
           'lso': port_bits(base, 'lso'), 'bidi': port_bits(base, 'bidi'),
           'lso_written': base['lso_writers'], 'bidi_written': base['bidi_writers'],
           'ad_idle': base['windows']['idle']['ad'], 'ad_keyon': base['windows']['keyon_early']['ad'],
           'ad_mid': base['windows']['mid']['ad'],
           'ext_pages': {'%04x' % p: d for p, d in base['ext_pages'].items()},
           'windows_used': windows_used(base),
           'duce': duce(base), 'p092f': port092f(base),
           'win_written': ['%04x' % a for a, d in sorted(base['win'].items()) if int(d['w'])],
           'win_read': ['%04x' % a for a, d in sorted(base['win'].items()) if int(d['r'])],
           'p092f_all_runs': sorted({v for r in img['runs'].values() for v in [r['win'].get(0x092F, {}).get('vals', '')] if v}),
           'static': st,
           'variants': {}}
    for b in (res['lso'], res['bidi']):
        for x in b.values():
            x['pattern'] = bit_pattern(x['levels'], x['pwm'])
    # union of LSO/BIDI bits written as 1 / 0 across all runs
    lor = 0
    band = 0xFF
    bor = 0
    bband = 0xFF
    for r in img['runs'].values():
        lor |= r['lso_writers']['or']
        band &= r['lso_writers']['and']
        bor |= r['bidi_writers']['or']
        bband &= r['bidi_writers']['and']
    res['lso_bits_driven_all_runs'] = lor & ~band & 0xFF
    res['bidi_bits_driven_all_runs'] = bor & ~bband & 0xFF
    res['lso_bits_set_all_runs'] = lor
    res['bidi_bits_set_all_runs'] = bor
    for name, r in img['runs'].items():
        if name == 'base':
            continue
        try:
            fv = features(img, r, chans, inj['channels'])
        except Exception as e:  # noqa
            fv = {}
        masks = sorted(set(r['masks']) - set(base['masks']))
        ad_all = set()
        for w in WINDOWS:
            ad_all |= set(r['windows'][w]['ad'])
        res['variants'][name] = {'cov_new': r['cov_new'], 'cov_lost': r['cov_lost'],
                                 'changes': changed(fb, fv), 'new_masks': ['%02x' % m for m in masks],
                                 'wd_resets': r['events']['wd_resets']}
    return res


def main():
    rep, stat, lst, out = sys.argv[1:5]
    st = parse_static(stat)
    meta = {}
    for line in open(lst):
        f = line.rstrip('\n').split('\t')
        meta[f[1]] = {'ledger': f[5], 'member': f[6], 'reference': f[7] == '1', 'cyl_source': f[8]}
    res = []
    for fn in sorted(os.listdir(rep)):
        img = parse_report(os.path.join(rep, fn))
        r = classify(img, st.get(img['path']))
        r.update(meta.get(img['path'], {}))
        res.append(r)
    json.dump(res, open(out, 'w'), indent=1, default=lambda o: sorted(o) if isinstance(o, set) else str(o))
    print(len(res), 'images')


if __name__ == '__main__':
    main()
