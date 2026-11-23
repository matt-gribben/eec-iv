"""Build the hardware-requirements tables from classify.py output.

usage (from the repo root):
  python3 research/09-calibrations/hw-requirements/tools/report.py <cls.json> <out65 dir> <out dir>
Writes <out dir>/hw-requirements.tsv (one row per strategy), <out dir>/images.tsv (one row per
image) and <out dir>/strategies.md (the per-strategy detail). The readable summary is written by
hand in README.md from these.
"""
import json, os, re, sys
from collections import OrderedDict

CAL = 'research/09-calibrations'
AD_NAMES = {0: 'TAR', 1: 'VCAL', 2: 'VPWR', 3: 'OCC', 4: 'SCCS', 5: 'EGO2', 6: 'MAF', 7: 'TP', 8: 'ECT',
            9: 'ACT', 10: 'NDS', 11: 'EGO1', 12: 'EVP'}
LSO_A9L = {0: 'SCVAC', 1: 'DOL', 2: 'EVR', 3: 'ISC', 4: 'SCVNT', 5: 'STO/MIL', 6: 'ACC/WD', 7: 'FP'}
HSI_A9L = {0: 'PIP', 1: 'KI', 2: 'BP', 3: 'STI', 5: 'CID', 6: 'VSS', 7: 'IDM'}

# Facts established by hand in this survey (method note, section "Traced by hand"). Each is FACT
# with the evidence given.
MANUAL = {
    'v3-775a72c473e8b2c1': {
        'start_gate': 'HSI7 code receiver: PIP is ignored (handler 0x289A returns while Rc5 bit 6 is set). The routine at 0x2EC8 sets that bit only when all five hold: Ra0 bit 4 (code received) clear; the enable byte [Rf0+0x15] (0x01) non-zero; engine speed Rac below [Rf0+0xE] (0x07D0); [Ra2+0x2E] below [Rf0+0xC] (0x0618); the start-up timer [Ra2+0x54] above [Rf0+0x14] (0x5A). When any of the first four fails it takes the path at 0x2EF3, which sets Ra0 bit 4, so the gate then stays open. The HSI7 handler (0x2FE7) sets the same bit when an 11-bit pulse-interval code equal to [Rf0+0x10] = 0x09B arrives (a 0 bit is 775-864 ticks between rising edges, a 1 bit twice that). With the code on HSI7 the image fuels and fires (run `train7=09b:11:820`).',
        'extra': 'train7=09b:11:820',
        'corrections': ['ignition: catalogue UNKNOWN ("no PIP processing on the bench"); runs with the HSI7 code: a SPOUT-type output on HSO5, injectors on HSO 2, 6, 7. FACT from the runs, superseding the catalogue cell']},
    'v3-e4b612dc7e7c56d2': {
        'start_gate': 'HSI7 code receiver, the same code as 93DA/3DAC (same routine at 0x3133-0x3187; [Rf0+0x10] = 0x09B with Rf0 = 0x8790). With the code on HSI7 all three images fuel and fire (run `train7=09b:11:820`).',
        'extra': 'train7=09b:11:820',
        'corrections': ['ignition: catalogue UNKNOWN ("HSI0 is enabled but there is no PIP processing"); runs with the HSI7 code: a SPOUT-type output on HSO5, injectors on HSO 2, 6, 7. FACT from the runs, superseding the catalogue cell']},
    'v3-39262206ff495d80': {
        'corrections': ['fuel metering: catalogue UNKNOWN ("scaling [the MAF curve] moved only 16 RAM bytes and no output"); runs with BP on HSI2: A/D 6 low and high move injector width and spark, as edis-native found (MAF). FACT from the runs, superseding the catalogue cell'],
        'conflicts': ['ignition: catalogue CONFLICT (EDIS-4 SAW on HSO8 against "single coil per cylinder"); runs: a narrow once-per-PIP pulse on HSO8 whose width falls with speed (1181 us at 800 rpm, 950 us at 2500), the EDIS SAW form; the SAW side is supported (code: 0x5FFE-0x6007 selects SAW when the type byte [0xCF36] is 4)']},
    'v3-b35a69675b64be0f': {
        'conflicts': ['fuel metering: catalogue CONFLICT ("Alpha-N Strategy" [OE-X1L] against a MAF-shaped curve); runs: A/D 6 is converted about 1,070 times a second, the rate of the MAF keys (README item 9), and A/D 6 low or high moves fuel, HSO2 and spark (`ad_effects`). INFERENCE: the strategy meters air with a MAF on A/D 6; the Alpha-N label is not supported by the runs']},
    'v3-2c550ab8f545f046': {
        'conflicts': ['GUFB ledger CONFLICT on AM1/AM2 (BIDI bits 3/4 against 0x092F bits 1/2): resolved by the code. A9L writes one image byte to BIDI and, shifted right by two, to 0x092F (0x2601-0x2607), and the 8061 BIDI port has pins for bits 0 and 1 only, so AM1/AM2 leave on 0x092F bits 1/2 (FACT; README section 2)']},
    'v3-9b7813e54acc8c1d': {'drivers_injector': '2 (HSO6 and HSO7. The runs pulse HSO6 only, and HSO7 only while cranking; the code holds a ch6 and a ch7 bank descriptor, and in C3P1 the fire-pattern word 0x5555, picked while RAM 0x0430 is 0, skips every bank-1 slot; with 0xFFFF both banks fire. Boards catalogue, eec-iv/rom-demand.md section 2)'},
    'v3-cac645bb8152953a': {'drivers_injector': '2 (HSO6 and HSO7. The runs pulse HSO6 only, and HSO7 only while cranking; the code holds a ch6 and a ch7 bank descriptor, and in C3P1 the fire-pattern word 0x5555, picked while RAM 0x0430 is 0, skips every bank-1 slot; with 0xFFFF both banks fire. Boards catalogue, eec-iv/rom-demand.md section 2)'},
    'v3-2604f6ff6d7d381a': {
        'cylinders': ('4 (INFERENCE: the LA3 family match: same 12 MHz tick, same speed-word scale at 2 PIPs/rev, HSO6 alone once per revolution, i.e. every 2nd PIP, as in every 4-cylinder bank-fire key; catalogue: UNKNOWN)', 'INFERENCE')},
    'v3-961446d3e547ee7a': {
        'cylinders': ('8 (INFERENCE: its two injector channels each fire once per 8 PIPs, the A1C pattern, i.e. once per cycle of an 8-cylinder engine at 4 PIPs/rev; catalogue: UNKNOWN)', 'INFERENCE')},
    'v3-f2952ea2fa7fa1cd': {
        'cylinders': ('not extracted (the 8065 core does not run the interrupt code); catalogue: UNKNOWN (not run). INFERENCE: 8, from the vehicle "Thunderbird 5.0"', 'ROM-NOT-EXTRACTED')},
}


def load_catalog():
    rows = [l.rstrip('\n').split('\t') for l in open(f'{CAL}/strategy-catalog.tsv') if not l.startswith('#')]
    h = rows[0]
    return OrderedDict((r[0], dict(zip(h, r))) for r in rows[1:])


# Image paths in runs made before the images moved beside their ledgers are catalogue paths under
# roms/public/; roms/MOVED.tsv maps them to today's path under research/09-calibrations/.
MOVED = {}
for _l in open(f'{CAL}/roms/MOVED.tsv').read().splitlines()[1:]:
    _f = _l.split('\t')
    MOVED[_f[0][len('public/'):]] = _f[1]


def image_file(path):
    """The file of a run's image path, either form."""
    return os.path.join(CAL, MOVED.get(path, path))


def out65_file(out65, img):
    """The hwscan65 output for image path img, named by the path with '/' as '_' (runs made
    before the move are named by the old catalogue path)."""
    p = os.path.join(out65, img.replace('/', '_') + '.txt')
    if not os.path.exists(p):
        old = {v: k for k, v in MOVED.items()}.get(img)
        if old:
            p = os.path.join(out65, old.replace('/', '_') + '.txt')
    return p


def load_sizes():
    out = {}
    for l in open(f'{CAL}/roms/public/catalog.tsv'):
        f = l.rstrip('\n').split('\t')
        if f[0] in ('eec-iv', 'eec-v'):
            out[f[1]] = int(f[2])
    for old, new in MOVED.items():
        if new in out:
            out[old] = out[new]
    return out


def chs(lst):
    return ','.join(str(c) for c in lst)


def tags_by_variant(x, prefix):
    """{output tag: [variants that moved it]}"""
    out = {}
    for v, d in x['variants'].items():
        for t in d['changes']:
            if t.startswith(prefix):
                out.setdefault(t, []).append(v)
    return out


def ad_effects(x):
    eff = {}
    for v, d in x['variants'].items():
        m = re.match(r'ad(\d+)=', v)
        if m and d['changes']:
            eff.setdefault(int(m.group(1)), set()).update(d['changes'])
    return eff


def hsi_reactions(x):
    out = {}
    for v, d in x['variants'].items():
        m = re.match(r'(sq|low)(\d)$', v)
        line = None
        if m:
            line = int(m.group(2))
        elif v == 'nobp':
            line = 2
        if line is None:
            continue
        if d['cov_new'] >= 5 or d['changes']:
            out.setdefault(line, []).append('%s: %d new PCs%s' % (v, d['cov_new'], ('; moves ' + ' '.join(d['changes'])) if d['changes'] else ''))
    return out


def ign_from_catalog(cell):
    m = re.search(r'SAW on HSO ch(\d)', cell)
    saw = int(m.group(1)) if m and 'EDIS' in cell.split(':')[0] + cell[:12] else None
    m2 = re.search(r'SPOUT on HSO ch(\d)', cell)
    sp = int(m2.group(1)) if m2 else None
    return saw, sp


def port_role(port, b, pat, x):
    if port == 'lso' and b == 7 and pat.startswith('on at key-on, off after'):
        return 'fuel pump relay (A9L: LSO7 = FP, same bit and pattern)'
    if port == 'lso' and b == 5 and pat == 'on at key-on, off when running':
        return 'MIL/STO (A9L: LSO5 = STO/MIL, same bit and pattern)'
    if pat.startswith('on at key-on, off after'):
        return 'fuel pump relay (pattern)'
    return ''


def shr2_092f(x):
    """FACT test: is every 092F write of the port routine `ldb R3,Rn; shrb Rn,2; stb Rn,[R0+92f]`,
    so that BIDI image bits 2-7 leave on 092F bits 0-5?"""
    st = x.get('static') or {}
    w = st.get('ports', {}).get('p092f', {}).get('writers', '')
    if not w:
        return False
    rom = open(image_file(x['path']), 'rb').read()
    for pc in w.split(','):
        a = int(pc, 16) - 0x2000
        if rom[a - 6] == 0xB0 and rom[a - 4] == 0x03 and rom[a - 3] == 0x18 and rom[a - 2] == 0x02 and rom[a - 1] == rom[a - 5] and rom[a + 4] == rom[a - 5]:
            return True
    return False


def watchdog_like(bitinfo):
    pwm = bitinfo['pwm'] or {}
    if not pwm:
        return False
    # Fast toggles with almost no high or low time, above 150 Hz in every running window. A line whose
    # resting level changes inside one window shows a middling high fraction there, so two extreme
    # windows are enough.
    if not all(f > 150 for f, d in pwm.values()):
        return False
    return sum(1 for f, d in pwm.values() if d < 0.05 or d > 0.95) >= min(2, len(pwm))


def summarise(x, cat_row):
    s = OrderedDict()
    hso = {int(k): v for k, v in x['hso'].items()}
    saw_cat, sp_cat = ign_from_catalog(cat_row.get('ignition', '')) if cat_row else (None, None)
    ign = []
    narrow = []
    # SAW, decided from the run alone: in an image with no SPOUT-type pin, the widest high pulse that
    # comes once per PIP (narrow, injector-type) is the ignition output, if it is under 4 ms at idle.
    # The catalogue channel is compared afterwards (conflicts column).
    spout = [c for c, d in hso.items() if d['kind'].startswith('wide pulse per PIP')]
    saw = None
    if not spout:
        cand = []
        for c, d in hso.items():
            w = d['windows'].get('idle', {}).get('width')
            if d['kind'] in ('narrow pulse per PIP', 'injector-type pulse per PIP') and d.get('rate_per_pip') \
                    and abs(d['rate_per_pip'] - 1) < 0.05 and w and w[1] < 4000:
                cand.append((w[1], c))
        if cand:
            saw = max(cand)[1]
    inj = [c for c, d in hso.items() if d['kind'].startswith('injector') and c != saw]
    for c, d in hso.items():
        if c == saw:
            ign.append((c, 'SAW'))
        elif c in spout:
            ign.append((c, 'SPOUT'))
        elif d['kind'] in ('narrow pulse per PIP', 'narrow low pulse per PIP'):
            narrow.append(c)
    # ignition pulse by speed (high time and duty at 800 and 2500 rpm)
    byspeed = []
    for c, k in ign:
        ws = hso[c]['windows']
        parts = []
        for w, rpm in (('idle', 800), ('mid', 2500)):
            pw = ws.get(w)
            if pw and pw.get('width'):
                parts.append('%d us, duty %.2f at %d rpm' % (pw['width'][1], pw['duty'], rpm))
        byspeed.append('HSO%d %s: %s' % (c, k, '; '.join(parts)))
    s['ign_by_speed'] = byspeed
    s['ign'] = ign
    s['narrow'] = narrow
    ignch = {c for c, _ in ign}

    def retag(t):
        m = re.match(r'pipout ch(\d+)(.*)', t)
        if not m:
            return t
        return ('spark' if int(m.group(1)) in ignch else 'hso%s pulse' % m.group(1)) + m.group(2)
    x = dict(x)
    x['variants'] = {v: dict(d, changes=sorted({retag(t) for t in d['changes']})) for v, d in x['variants'].items()}
    s['saw_cat'], s['sp_cat'] = saw_cat, sp_cat
    s['inj'] = inj
    s['hso'] = hso
    # injector mode
    kinds = {hso[c]['kind'] for c in inj}
    cyl = int(round(x['pips_per_rev'] * 2))
    groups = x['injectors'].get('set_groups') or []
    if not inj:
        mode = 'none seen'
    elif kinds == {'injector, once per cycle'} and len(inj) == cyl:
        mode = 'sequential: %d channels, one per cylinder, each once per cycle' % len(inj)
    elif kinds == {'injector, once per cycle'}:
        mode = 'grouped: %d channels for %d cylinders, each once per cycle, set at different times' % (len(inj), cyl)
    elif kinds == {'injector, once per revolution'}:
        together = any(len(g) > 1 for g in groups)
        mode = '%d channel%s once per revolution%s' % (len(inj), 's' if len(inj) > 1 else '', ', set together' if together else (', alternating' if len(inj) > 1 else ''))
    elif kinds == {'injector-type pulse per PIP'}:
        mode = '%d channels, a pulse every PIP' % len(inj)
    else:
        mode = 'mixed: ' + '; '.join('ch%d %s' % (c, hso[c]['kind']) for c in inj)
    s['inj_mode'] = mode
    o = []
    for c in x.get('seq_idle') or []:  # order of first sets in the idle window (all channels fuel there)
        if c not in inj:
            continue
        if c in o:
            break
        o.append(c)
    if o:  # cyclic order, written from the lowest channel
        i = o.index(min(o))
        o = o[i:] + o[:i]
    s['inj_order'] = o
    # cranking
    cr = []
    for c in inj:
        w = hso[c]['windows'].get('crank')
        if w and not w.get('hold'):
            cr.append(w['per_pip'])
    if cr:
        if all(abs(r - 1) < 0.1 for r in cr):
            s['crank'] = 'all injector channels every PIP'
        else:
            s['crank'] = 'per PIP: ' + ' '.join('%.2f' % r for r in cr)
    else:
        s['crank'] = 'no injector pulses while cranking'
    # other HSO
    hmoves = tags_by_variant(x, 'hso')
    other = []
    for c, d in hso.items():
        if c in inj or c in [i for i, _ in ign]:
            continue
        desc = 'ch%d %s' % (c, d['kind'])
        if d.get('freq_hz') and d.get('duty_by_window'):
            desc += ' %.0f Hz, duty %s (%s)' % (d['freq_hz'], ' '.join('%s %.2f' % (w, v) for w, v in d['duty_by_window'].items()), d['note'])
        elif d.get('freq_hz'):
            desc += ' %.0f Hz duty %s' % (d['freq_hz'], '/'.join('%.2f' % v for v in d['duty']))
        if d['kind'] == 'narrow pulse per PIP':
            w = d['windows'].get('idle', {}).get('width')
            w2 = d['windows'].get('mid', {}).get('width')
            if w and w2:
                desc += ' (%d us at 800, %d us at 2500 rpm)' % (w[1], w2[1])
        mv = hmoves.get('hso%d' % c)
        if mv:
            desc += '; moved by ' + ','.join(sorted(set(mv)))[:120]
        other.append(desc)
    s['other_hso'] = other
    timers = sorted({int(k, 16) & 0xF for k in x['hso_cmds'] if int(k, 16) & 0xF >= 0xA})
    s['hso_timers'] = ['%X' % t for t in timers]
    # ports
    shr2 = shr2_092f(x)
    s['shr2'] = shr2
    for port in ('lso', 'bidi'):
        lst = []
        mv = tags_by_variant(x, port)
        driven = x['%s_bits_driven_all_runs' % port]
        for b in range(8):
            if port == 'bidi' and b > 1 and not shr2:
                continue
            bi = x[port][str(b)]
            pat = bi['pattern']
            dr = bool(driven & (1 << b))
            moved = mv.get('%s%d' % (port, b))
            if pat == 'off' and not dr and not moved:
                continue
            role = port_role(port, b, pat, x)
            e = {'bit': b, 'pattern': pat, 'driven': dr, 'moved_by': sorted(set(moved or [])), 'role': role,
                 'pwm': bi['pwm'], 'watchdog': port == 'lso' and watchdog_like(bi)}
            lst.append(e)
        s[port] = lst
    s['bidi_latch_only'] = 0 if shr2 else x['bidi_bits_set_all_runs'] & 0xFC
    vals = set()
    for v in x['p092f_all_runs']:
        vals |= {int(t, 16) for t in v.split(',') if t}
    orv = 0
    andv = 0xFF
    for v in vals:
        orv |= v
        andv &= v
    s['p092f_driven'] = (orv & ~andv) & 0xFF if vals else 0
    s['p092f_set'] = orv if vals else 0
    s['p092f_vals'] = sorted(vals)
    s['p092f_moved'] = sorted({v for t, vs in tags_by_variant(x, 'w092f').items() for v in vs})
    # DUCE
    duce = []
    dmv = tags_by_variant(x, 'w09')
    for n, per in x['duce'].items():
        n = int(n)
        widths = {w: v[1] for w, v in per.items() if v[1] is not None}
        periods = {w: v[0] for w, v in per.items() if v[0] is not None}
        moved = set()
        for a in (0x0942 + 4 * n, 0x0943 + 4 * n):
            moved |= set(dmv.get('w%04x' % a, []))
        wv = sorted(set(widths.values()))
        duce.append({'dco': n, 'periods': sorted(set(periods.values())), 'widths': wv, 'moved_by': sorted(moved)})
    s['duce'] = duce
    # Other DUCE registers (byte rows of HWREF Table 17-2 read from the scan; the two HLOS key
    # values the code writes, 0xED at 0962 and 0xCB at 096E, match the table's key values).
    names = {0x0961: 'HLOS count', 0x0962: 'HLOS first key', 0x0963: 'VPS (VFS) output hold 1',
             0x0964: 'HLOS ISC period', 0x0966: 'HLOS ISC width', 0x0968: 'HLOS injector width',
             0x096A: 'HLOS/DUCE control', 0x096C: 'default output', 0x096E: 'HLOS second key',
             0x096F: 'VPS (VFS) output hold 0', 0x0960: 'spare hold'}
    other = []
    written = {int(a, 16) for a in x['win_written']}
    for a, n in sorted(names.items()):
        if a in written:
            other.append('%04X %s' % (a, n))
    s['duce_other'] = other
    s['vfs_moved'] = sorted({v for t, vs in tags_by_variant(x, 'w096').items() if t in ('w0963', 'w096f') for v in vs})
    # HSI
    masks = 0
    for m in x['hsi_masks']:
        masks |= int(m, 16)
    s['hsi_mask'] = masks
    s['hsi_react'] = hsi_reactions(x)
    st = x.get('static') or {}
    s['hsi_tests'] = sorted({(t[1]) for t in x['hsi_bit_tests']} | {int(b.split('@')[0]) for b in (st.get('hsi_sample', {}).get('bits', '') or '').split() if b})
    # A/D
    ad = set()
    for w in ('ad_idle', 'ad_keyon', 'ad_mid'):
        ad |= {int(c) for c in x[w]}
    s['ad'] = sorted(ad)
    s['ad_rate'] = {int(c): r for c, r in x['ad_idle'].items()}
    s['ad_eff'] = ad_effects(x)
    # windows
    s['windows'] = x['windows_used']
    s['pages'] = {p: d for p, d in x['ext_pages'].items()}
    # Outputs moved by a 50 Hz square on HSI5 or HSI6 (line roles differ by family: README section 2)
    s['vss_moves'] = {v: x['variants'][v]['changes'] for v in ('sq5', 'sq6') if v in x['variants'] and x['variants'][v]['changes']}
    return s


def window_text(s):
    parts = []
    ram = []
    for w in s['windows']:
        lo, hi = int(w['lo'], 16), int(w['hi'], 16)
        if lo >= 0x0940 and hi <= 0x097F:
            name = 'DUCE'
        elif lo == 0x092F and hi == 0x092F:
            name = 'off-chip port 092F'
        elif lo == 0x0930 and hi == 0x0930:
            name = 'port 0930'
        elif lo == 0x092F and hi == 0x0930:
            name = 'ports 092F/0930'
        elif 0x0900 <= lo <= 0x093F:
            name = 'CART/ports'
        elif lo >= 0x0D00 and hi <= 0x0D01:
            name = 'console test 0D00'
        else:
            name = 'RAM-like'
        rw = ('R' if w['reads'] else '') + ('W' if w['writes'] else '')
        if name == 'RAM-like':
            ram.append((lo, hi, rw))
            continue
        parts.append('%s-%s %s %s' % (w['lo'], w['hi'], name, rw) if lo != hi else '%s %s %s' % (w['lo'], name, rw))
    if ram:
        rws = ''.join(sorted(set(''.join(r[2] for r in ram))))
        parts.append('%04x-%04x RAM-like (%d ranges) %s' % (ram[0][0], ram[-1][1], len(ram), rws))
    return '; '.join(parts)


def demand(s):
    ign = len(s['ign'])
    pwm = []
    onoff = []
    for c, d in s['hso'].items():
        if c in s['inj'] or c in [i for i, _ in s['ign']]:
            continue
        if d['kind'] == 'fixed frequency':
            pwm.append('HSO%d' % c)
        elif d['kind'] in ('narrow pulse per PIP', 'narrow low pulse per PIP') or d['kind'].startswith('engine-synchronous') or d['kind'] == 'irregular':
            pwm.append('HSO%d' % c)
        elif d['kind'] == 'held high' or d['kind'].startswith('pulses only in') or d['kind'].startswith('held high in'):
            onoff.append('HSO%d' % c)
    wd = []
    for port, P in (('lso', 'LSO'), ('bidi', 'BIDI')):
        for e in s[port]:
            nm = '%s%d' % (P, e['bit']) if not (P == 'BIDI' and e['bit'] > 1) else '092F.%d' % (e['bit'] - 2)
            if e['watchdog']:
                wd.append(nm)
            elif e['pattern'] == 'PWM':
                pwm.append(nm)
            elif e['driven'] or e['moved_by']:
                onoff.append(nm)
    if not s['shr2']:
        for b in range(8):
            if s['p092f_driven'] & (1 << b):
                onoff.append('092F.%d' % b)
    for d in s['duce']:
        nz = [w for w in d['widths'] if w not in (0, 0xFFFF)]
        if nz:
            pwm.append('DCO%d' % d['dco'])
        elif 0xFFFF in d['widths'] or d['moved_by']:
            onoff.append('DCO%d' % d['dco'])
    if s['vfs_moved']:
        pwm.append('VFS1')
    return {'inj': len(s['inj']), 'ign': ign, 'pwm': pwm, 'onoff': onoff, 'wd': wd}


def sig(s):
    return (tuple(s['ign']), tuple(s['inj']), s['inj_mode'], tuple(s['inj_order']),
            tuple(sorted(c for c in s['hso'] if c not in s['inj'])),
            tuple((e['bit'], e['pattern'][:20]) for e in s['lso']), tuple((e['bit'], e['pattern'][:20]) for e in s['bidi']),
            s['p092f_driven'], tuple(d['dco'] for d in s['duce'] if d['widths'] and d['widths'] != [0]), tuple(s['ad']), s['hsi_mask'])


def diff(a, b):
    names = ['ignition', 'injector channels', 'injector mode', 'injector order', 'other HSO channels', 'LSO', 'BIDI',
             '092F bits', 'DUCE outputs', 'A/D channels', 'HSI mask']
    return [n for n, x, y in zip(names, sig(a), sig(b)) if x != y]


def port_text(lst, P):
    out = []
    for e in lst:
        pat = e['pattern']
        if pat in ('off', 'on') and e['driven']:
            pat = '%s in the base run, switched in another run' % pat
        name = '%s%d' % (P, e['bit']) if not (P == 'BIDI' and e['bit'] > 1) else '092F.%d (BIDI image bit %d)' % (e['bit'] - 2, e['bit'])
        t = '%s: %s' % (name, 'fast toggles (watchdog-type)' if e['watchdog'] else pat)
        if e['pwm'] and not e['watchdog']:
            f = e['pwm'].get('idle') or list(e['pwm'].values())[0]
            t += ' %.0f Hz duty %.2f' % tuple(f)
        if e['role']:
            t += ' [%s]' % e['role']
        if e['moved_by']:
            t += ' (moved by %s)' % ','.join(e['moved_by'][:8])
        out.append(t)
    return '; '.join(out) if out else 'none'


TSV_HEAD = '''# Hardware use of the public strategies: one row per strategy (52 EEC-IV keys from their reference
# image, then P3M and the 8 EEC-V groups from a foreground-only 8065 run). Generated by
# research/09-calibrations/hw-requirements/tools/report.py; method and rules in README.md there.
# Every column <c> has <c>_label: FACT (a run, the code or the cited catalogue), INFERENCE, UNKNOWN,
# CONFLICT, or ROM-NOT-EXTRACTED (decided by the ROM in code this survey could not run: the 8065
# interrupt-driven outputs of P3M and the EEC-V groups; not a wiring unknown). Catalogue columns copy the strategy catalogue's cell and label. Role names in square
# brackets inside FACT cells are INFERENCE. '-' = nothing seen.
# Columns:
#   ignition_run            ignition output seen: SPOUT-type (pulse per PIP, idle duty >= 0.45) or SAW (in an image with no SPOUT-type pin, the widest once-per-PIP pulse under 4 ms at idle); the catalogue is compared afterwards
#   ignition_pulse_by_speed high time and duty of the ignition pulse at 800 and 2500 rpm
#   pip_sync_narrow_outputs other HSO pins pulsed once per PIP with a narrow pulse (not ignition)
#   injector_*              injector-type HSO channels, their pattern, and the order they are set in (cyclic, from the lowest channel)
#   other_hso               every other HSO pin: kind, frequency and duty, and the variant runs that move it
#   hso_timer_channels      HSO channels A-F (no pin) the code commands: software timers
#   lso, bidi_pins          per bit: pattern over the drive, PWM frequency and duty, variant runs that move it
#   port_092f_*             off-chip port 0x092F: how the code fills it and what it switches
#   duce, duce_other_*      DUCE (0x0940-0x096F) duty-cycle outputs and other registers written; vfs_* the VFS port
#   hsi_*                   lines in the transition mask, lines whose stimulus changes the code reached or an output, pin bits tested as levels
#   ad_*                    A/D channels converted (conversions per second at idle) and the outputs each moves (low/high runs)
#   windows_0900_0fff       data accesses in 0x0900-0x0FFF in the base run; ram_pages: reads/writes per 256-byte page
#   hsi5_hsi6_effects       outputs moved by a 50 Hz square on HSI5 (sq5) or HSI6 (sq6); the line roles differ by family (README section 2)
#   drivers_*               driver demand (README.md section 4), from the reference image; member images that need more are named; watchdog_line: fast-toggle lines not counted
#   member_differences      member images whose outputs differ from the reference image, and in what
#   conflicts               sources that disagree, with what the runs and code say; corrections: catalogue cells the runs supersede (FACT)
'''


STRAT_HEAD = '''# Hardware use per strategy: detail

Generated by `tools/report.py` from the runs and scans in this folder; method, labels and the
summary are in [README.md](./README.md). One section per public EEC-IV strategy key, from its
reference image (the ledger's `reference` member). Every field carries its label in brackets:
FACT (read from the runs, the code or the catalogue as cited), INFERENCE, UNKNOWN or CONFLICT.
Names in square brackets inside a FACT field are role names and are INFERENCE: the ROM decides
what a pin does, not what is wired to it.

Variant names (see README.md, "Stimuli"): `sqL` 50 Hz square on HSI line L, `lowL` line L held
low, `nobp` no 159 Hz square on HSI2, `adC=040`/`adC=3c0` A/D channel C low or high. Output tags:
`fuel` (injector pulse width), `spark` (phase or width of the ignition pulse), `hsoN pulse`
(phase or width of another once-per-PIP pulse on HSO N), `hsoN` (duty of another HSO pin), `lsoN`,
`bidiN` (duty or level; BIDI bits 2-7 are 092F bits 0-5 where README.md says so), `wXXXX` (value
written to that window address), `inj_w` (an injector channel stopped or started).
'''


def main():
    cls_path, out65, outdir = sys.argv[1:4]
    imgs = json.load(open(cls_path))
    cat = load_catalog()
    sizes = load_sizes()
    by_key = OrderedDict()
    for x in imgs:
        by_key.setdefault(x['key'], []).append(x)
    rows = []
    img_rows = []
    md = []
    for key, c in cat.items():
        if c['family'] != 'EEC-IV':
            continue
        members = by_key.get(key, [])
        if not members:
            continue
        ref = next((m for m in members if m.get('reference')), members[0])
        s = summarise(ref, c)
        dm = demand(s)
        man = MANUAL.get(key, {})
        mem_diff = []
        mem_dm = []
        for m in members:
            sm = summarise(m, c)
            dd = diff(s, sm) if m is not ref else []
            dmm = demand(sm)
            if m is not ref:
                mem_dm.append((m, dmm))
            img_rows.append([key, m['path'], 'reference' if m is ref else 'member', '%g' % m['pips_per_rev'],
                             chs(sm['inj']), sm['inj_mode'], chs(sm['inj_order']),
                             ' '.join('%s ch%d' % (k, ch) for ch, k in sm['ign']), chs(sm['narrow']),
                             '%d/%d/%d/%d' % (dmm['inj'], dmm['ign'], len(dmm['pwm']), len(dmm['onoff'])),
                             '; '.join(dd) if dd else ('-' if m is not ref else 'reference')])
            if dd:
                mem_diff.append('%s: %s' % (os.path.basename(m['path']), ', '.join(dd)))
        def mem_note(k):
            other = ['%s %d' % (os.path.splitext(os.path.basename(m['path']))[0], dmm[k]) for m, dmm in mem_dm if dmm[k] != dm[k]]
            return (' (reference image; member images differ: %s; the most is %d)' % (', '.join(other), max([dm[k]] + [dmm[k] for _, dmm in mem_dm]))) if other else ''
        ign_txt = ', '.join('%s on HSO%d' % (k, ch) for ch, k in s['ign']) or 'none seen'
        conflicts = []
        if s['saw_cat'] is not None and (s['saw_cat'], 'SAW') not in s['ign']:
            conflicts.append('catalogue SAW on HSO%d, run %s' % (s['saw_cat'], ign_txt))
        if s['sp_cat'] is not None and s['saw_cat'] is None and (s['sp_cat'], 'SPOUT') not in s['ign']:
            conflicts.append('catalogue SPOUT on HSO%d, run %s' % (s['sp_cat'], ign_txt))
        conflicts += man.get('conflicts', [])
        if c.get('cylinders_label') == 'CONFLICT':
            conflicts.append('cylinders: catalogue CONFLICT (%s); run at %g PIPs/rev. INFERENCE favouring 4: the code fires its one injector channel (HSO6) on every 2nd PIP, also when driven at 4 PIPs/rev, as every 4-cylinder key does (one injection per revolution at 2 PIPs/rev), where every 8-cylinder bank-fire key fires on every 4th or 8th PIP (README section 2)' % (c['cylinders'], ref['pips_per_rev']))
        row = OrderedDict()
        row['key'] = key
        row['strategy'] = c['strategy_name'].split(' [')[0].split(' (')[0]
        if row['strategy'].startswith('UNKNOWN'):
            row['strategy'] = 'UNKNOWN (%s)' % os.path.splitext(os.path.basename(ref['path']))[0].split('.')[0]
        row['reference_image'] = ref['path']
        row['images'] = str(len(members))
        row['processor'] = c['processor']
        row['image_bytes'] = str(sizes.get(ref['path'], ''))
        row['banks'] = c['banks']
        row['cylinders'] = man['cylinders'][0] if 'cylinders' in man else c['cylinders']
        row['pips_per_rev_run'] = '%g' % ref['pips_per_rev']
        row['ignition_run'] = ign_txt
        row['ignition_pulse_by_speed'] = ' | '.join(s['ign_by_speed']) or '-'
        row['ignition_catalogue'] = c['ignition']
        row['pip_sync_narrow_outputs'] = ','.join('HSO%d' % n for n in s['narrow']) or '-'
        row['injector_channels'] = chs(s['inj']) or '-'
        row['injector_mode'] = s['inj_mode']
        row['injector_set_order'] = ' '.join('HSO%d' % i for i in s['inj_order']) or '-'
        row['crank_fuel'] = s['crank']
        row['other_hso'] = '; '.join(s['other_hso']) or '-'
        row['hso_timer_channels'] = ','.join(s['hso_timers']) or '-'
        row['lso'] = port_text(s['lso'], 'LSO')
        row['bidi_pins'] = port_text(s['bidi'], 'BIDI')
        row['port_092f_from_bidi_image'] = 'yes: ldb R3,Rn / shrb Rn,2 / stb Rn,[R0+92f]' if s['shr2'] else 'no'
        row['bidi_latch_bits_2_7_written'] = '{:08b}'.format(s['bidi_latch_only']) if s['bidi_latch_only'] else '-'
        if s['shr2']:
            row['port_092f_bits_switched'] = 'BIDI image bits 2-7 shifted right 2 (see bidi_pins); values seen ' + ','.join('%02x' % v for v in s['p092f_vals'])
        else:
            row['port_092f_bits_switched'] = ','.join(str(b) for b in range(8) if s['p092f_driven'] & (1 << b)) or ('written, constant' if s['p092f_vals'] else '-')
        row['duce'] = '; '.join('DCO%d period %s width %s%s' % (d['dco'], '/'.join('%04x' % p for p in d['periods']) or '-',
                                                              '/'.join('%04x' % w for w in d['widths']) or '-',
                                                              (' moved by ' + ','.join(d['moved_by'][:8])) if d['moved_by'] else '')
                                for d in s['duce']) or '-'
        row['duce_other_registers'] = ', '.join(s['duce_other']) or '-'
        row['vfs_output_moved_by'] = ','.join(s['vfs_moved'][:10]) or '-'
        row['hsi_mask_lines'] = ','.join(str(b) for b in range(8) if s['hsi_mask'] & (1 << b))
        row['hsi_lines_reacting'] = '; '.join('HSI%d (%s)' % (l, ' | '.join(v)) for l, v in sorted(s['hsi_react'].items())) or '-'
        row['hsi_level_bits_tested'] = ','.join(str(b) for b in s['hsi_tests']) or '-'
        row['start_gate'] = man.get('start_gate', '-')
        row['ad_channels'] = ' '.join('%d(%.0f/s)' % (ch, s['ad_rate'].get(ch, 0)) for ch in s['ad'])
        row['ad_effects'] = '; '.join('ad%d: %s' % (ch, ' '.join(sorted(v))) for ch, v in sorted(s['ad_eff'].items())) or '-'
        row['windows_0900_0fff'] = window_text(s) or '-'
        row['dcl_catalogue'] = c['dcl']
        row['ram_pages'] = ' '.join('%s(%s/%s)' % (p, d['reads'], d['writes']) for p, d in sorted(s['pages'].items()))
        row['air_metering_catalogue'] = c['fuel_metering']
        row['transmission_catalogue'] = c['transmission']
        row['hsi5_hsi6_effects'] = '; '.join('%s: %s' % (k, ' '.join(v)) for k, v in s['vss_moves'].items()) or '-'
        row['drivers_injector'] = man.get('drivers_injector', str(dm['inj']) + mem_note('inj'))
        row['drivers_ignition'] = str(dm['ign']) + mem_note('ign')
        row['drivers_pwm_or_pulse'] = '%d (%s)' % (len(dm['pwm']), ','.join(dm['pwm'])) if dm['pwm'] else '0'
        row['drivers_on_off'] = '%d (%s)' % (len(dm['onoff']), ','.join(dm['onoff'])) if dm['onoff'] else '0'
        row['watchdog_line'] = ','.join(dm['wd']) or '-'
        row['member_differences'] = '; '.join(mem_diff) or '-'
        row['conflicts'] = '; '.join(conflicts) or '-'
        row['corrections'] = '; '.join(man.get('corrections', [])) or '-'
        row['extra_stimulus'] = man.get('extra', '-')
        rows.append(row)
    keys = [k for k in rows[1].keys()]
    # 8065 rows: P3M (8065 code in an EEC-IV-sized image) and the EEC-V groups, foreground only.
    for g, img, win in EECV:
        ck = 'v3-f2952ea2fa7fa1cd' if g == 'P3MA' else 'eecv-' + g
        c = cat[ck]
        p = out65_file(out65, img)
        d = parse65(p)
        r = OrderedDict((k, '-') for k in keys)
        nr = 'not extracted: decided by the ROM in interrupt-driven code; the 8065 core models no interrupts, timers or HSO CAM'
        r.update({'key': ck, 'strategy': c['strategy_name'].split(' (')[0], 'reference_image': img,
                  'images': str(len(c['images'].split('; '))), 'processor': c['processor'], 'image_bytes': d['size'],
                  'banks': c['banks'], 'cylinders': MANUAL.get(ck, {}).get('cylinders', (c['cylinders'],))[0], 'pips_per_rev_run': '-',
                  'ignition_run': nr, 'ignition_catalogue': c['ignition'], 'injector_channels': nr,
                  'injector_mode': nr, 'other_hso': 'start-up HSO commands (8061 format): ' + ' '.join('%02x:%d' % (a, n) for a, n in sorted(d['hso'].items())),
                  'lso': 'I/O expander output bytes A/B/C/D changed %s times in the foreground run' % '/'.join(str(d['lso_exp'].get(k, 0)) for k in 'ABCD'),
                  'hsi_mask_lines': ','.join(str(b) for b in range(8) if int((d.get('masks', '00').split() or ['00'])[-1], 16) & (1 << b)),
                  'ad_channels': d.get('ad', ''), 'windows_0900_0fff': win, 'dcl_catalogue': c['dcl'],
                  'air_metering_catalogue': c['fuel_metering'], 'transmission_catalogue': c['transmission'],
                  'drivers_injector': nr, 'drivers_ignition': nr, 'drivers_pwm_or_pulse': nr, 'drivers_on_off': nr,
                  'extra_stimulus': 'foreground run 5 s, expander echo responder (hwscan65)'})
        r['_eecv'] = True
        rows.append(r)
    LABEL = {'key': 'FACT', 'strategy': 'FACT', 'reference_image': 'FACT', 'images': 'FACT', 'image_bytes': 'FACT',
             'pips_per_rev_run': 'FACT', 'drivers_injector': 'INFERENCE', 'drivers_ignition': 'INFERENCE',
             'drivers_pwm_or_pulse': 'INFERENCE', 'drivers_on_off': 'INFERENCE', 'watchdog_line': 'INFERENCE',
             'extra_stimulus': 'FACT'}
    CATCOL = {'processor': 'processor', 'banks': 'banks', 'cylinders': 'cylinders', 'ignition_catalogue': 'ignition',
              'dcl_catalogue': 'dcl', 'air_metering_catalogue': 'fuel_metering', 'transmission_catalogue': 'transmission'}
    for r in rows:
        c = cat[r['key']]
        for k in list(keys):
            if r.get('_eecv') and str(r.get(k, '')).startswith('not extracted'):
                r[k + '_label'] = 'ROM-NOT-EXTRACTED'
            elif k == 'cylinders' and 'cylinders' in MANUAL.get(r['key'], {}):
                r[k + '_label'] = MANUAL[r['key']]['cylinders'][1]
            elif k in CATCOL:
                r[k + '_label'] = c[CATCOL[k] + '_label']
            elif k == 'conflicts':
                r[k + '_label'] = 'CONFLICT' if r[k] != '-' else '-'
            elif k == 'corrections':
                r[k + '_label'] = 'FACT' if r.get(k, '-') != '-' else '-'
            else:
                r[k + '_label'] = LABEL.get(k, 'FACT')
    keys = [x for k in keys for x in (k, k + '_label')]
    with open(os.path.join(outdir, 'hw-requirements.tsv'), 'w') as f:
        f.write(TSV_HEAD)
        f.write('\t'.join(keys) + '\n')
        for r in rows:
            f.write('\t'.join(str(r.get(k, '-')).replace('\t', ' ') for k in keys) + '\n')
    with open(os.path.join(outdir, 'images.tsv'), 'w') as f:
        f.write('\t'.join(['key', 'image', 'role', 'pips_per_rev_run', 'injector_channels', 'injector_mode', 'injector_set_order',
                           'ignition_run', 'pip_sync_narrow', 'drivers_inj/ign/pwm/onoff', 'differs_from_reference_in']) + '\n')
        for r in img_rows:
            f.write('\t'.join(r) + '\n')
    if len(sys.argv) > 4:
        json.dump(rows, open(sys.argv[4], 'w'), indent=1)
    with open(os.path.join(outdir, 'strategies.md'), 'w') as f:
        f.write(STRAT_HEAD)
        for r in rows:
            f.write('\n## %s %s\n\n' % (r['strategy'], r['key']))
            for k in keys:
                if k.endswith('_label') or k in ('key', 'strategy'):
                    continue
                v = r.get(k, '')
                if v in ('', '-'):
                    continue
                f.write('- **%s** (%s): %s\n' % (k.replace('_', ' '), r.get(k + '_label', ''), str(v).replace('|', '\\|')))
    write_md(rows, outdir, out65)
    print(len(rows), 'strategies,', len(img_rows), 'images')



EECV = [('CCAQA', 'CCAQA/roms/A4X2.BIN', '0900-09FF and 1200-12FF used as RAM; 0F00/0F01 accessed (CART or EBC, UNKNOWN which) [DCL]'),
        ('CDAN4', 'CDAN4/roms/BBS4.BIN', '0C00-0C5D and 0C80-0C96 written and read at start-up (device UNKNOWN); DUCE/HLOS at 0F40-0F6E [DCL]; about 4,000 writes to 0F40-0F6F [EECV]'),
        ('CDAN6', 'CDAN6/roms/JJE1.BIN', 'as CDAN4 [DCL]'),
        ('CQAB1', 'CQAB1/roms/XDT2.BIN', 'as CDAN4 [DCL]'),
        ('NGIC9', 'NGIC9/roms/12AF_NGIC9A5.256k.bin', '0900-09FF and most of 0C00-0C7F used as RAM; HLOS registers at 0F62-0F6E [DCL]'),
        ('NGICA', 'NGICA/roms/22VA_NGICA2Z.256k.bin', 'as NGIC9 (not in the DCL scan, INFERENCE from the shared code)'),
        ('RZAU1', 'RZAU1/roms/CBR2.bin', 'as CDAN4 [DCL]; about 12,700 reads in 0C80-0C9F [EECV]'),
        ('RZASA', 'RZASA/roms/MPON_200601b3b2.bin', 'as CDAN4 [DCL]'),
        ('P3MA', 'P3MA/roms/P3M.bin', '0900-09FF cleared and tested as RAM; CART/DUCE at page 0F (CCR via 0F28, DUCE 0F40+) [DCL]')]


def parse65(path):
    d = {'lso_exp': {}, 'hso': {}}
    for l in open(path):
        f = l.rstrip('\n').split('\t')
        if f[0] == 'image':
            d['wd'] = f[3].split('=')[1]
        elif f[0] == 'layout':
            m = re.search(r'size: (\d+), bank_map: \[([^\]]*)\]', l)
            d['size'], d['banks'] = m.group(1), m.group(2)
        elif f[0].startswith('lso_expander_'):
            d['lso_exp'][f[0][-1]] = len(f[1].split()) if len(f) > 1 and f[1] else 0
        elif f[0] == 'hsi_masks':
            d['masks'] = f[1] if len(f) > 1 else ''
        elif f[0] == 'hso_cmd':
            d['hso'][int(f[1], 16)] = int(f[2])
        elif f[0] == 'hso_pins_changed':
            d['pins'] = f[1]
        elif f[0] == 'ad_channels_selected':
            d['ad'] = f[1] if len(f) > 1 else ''
    return d


def short_hso(text):
    if text == '-':
        return '-'
    out = []
    for item in re.split(r'; (?=ch\d)', text):
        m = re.match(r'ch(\d+) (.*)', item)
        if not m:
            continue
        k = m.group(2)
        if k.startswith('fixed frequency'):
            f = re.search(r'(\d+) Hz', k)
            t = 'PWM %s Hz' % (f.group(1) if f else '?')
        elif k.startswith('held high in') or k.startswith('pulses only in'):
            t = 'on/off'
        elif k.startswith('held high'):
            t = 'held high'
        elif k.startswith('narrow'):
            t = 'narrow pulse per PIP'
        elif k.startswith('engine-synchronous'):
            t = 'PIP-synchronous'
        elif k.startswith('injector'):
            t = 'injector-type'
        else:
            t = k.split(';')[0]
        out.append('%s %s' % (m.group(1), t))
    return ', '.join(out) or '-'


def write_md(rows, outdir, out65):
    L = []
    L.append(MD_HEAD)
    L.append('\n## 1. Master table (EEC-IV, reference image of each strategy key)\n')
    L.append('| Strategy | Reference image | CPU, bytes | Cyl (PIP/rev run) | Ignition (run) | Injectors: channels, mode, set order | Other HSO pins | LSO / BIDI / 092F switched | DUCE | HSI lines enabled (reacting) | A/D channels | 0900-0FFF use |')
    L.append('|---|---|---|---|---|---|---|---|---|---|---|---|')
    for r in rows:
        if r.get('_eecv'):
            continue
        cyl = r['cylinders'].split(' (')[0].split(';')[0]
        lso_bits = re.findall(r'LSO(\d): ([^;]*)', r['lso'])
        def swd(t):
            t = t.split(' (moved')[0].split(' [')[0].strip()
            return t not in ('on', 'off') and not t.startswith('fast toggles')
        sw = [('L%s' % b) for b, t in lso_bits if swd(t)]
        sw += [('B%s' % b) for b, t in re.findall(r'BIDI(\d): ([^;]*)', r['bidi_pins']) if swd(t)]
        sw += [('P%s' % b) for b, t in re.findall(r'092F\.(\d) \(BIDI image bit \d\): ([^;]*)', r['bidi_pins']) if swd(t)]
        if r['port_092f_bits_switched'] not in ('-', 'written, constant') and not r['port_092f_bits_switched'].startswith('BIDI'):
            sw += ['P%s' % b for b in r['port_092f_bits_switched'].split(',')]
        duce = ','.join(re.findall(r'(DCO\d) period [0-9a-f/]+ width [0-9a-f/]*[1-9a-f][0-9a-f/]*', r['duce']))
        if r['vfs_output_moved_by'] != '-':
            duce += ',VFS1' if duce else 'VFS1'
        react = ','.join(re.findall(r'HSI(\d) \(', r['hsi_lines_reacting']))
        ad = ' '.join(x.split('(')[0] for x in r['ad_channels'].split())
        win = r['windows_0900_0fff']
        win = re.sub(r' (R|W|RW)(;|$)', r'\2', win)
        L.append('| %s `%s` | %s | %s, %s | %s (%s) | %s%s | %s: %s; %s | %s | %s | %s | %s (%s) | %s | %s |' % (
            r['strategy'][:24], r['key'][3:11], r['reference_image'][7:], r['processor'], r['image_bytes'], cyl, r['pips_per_rev_run'],
            r['ignition_run'], (' + narrow PIP pulse ' + r['pip_sync_narrow_outputs']) if r['pip_sync_narrow_outputs'] != '-' else '',
            r['injector_channels'], r['injector_mode'].split(':')[0].split(',')[0], r['injector_set_order'].replace('HSO', ''),
            short_hso(r['other_hso']),
            ' '.join(sw) or '-', duce or '-', r['hsi_mask_lines'], react or '-', ad, win))
    L.append('\nColumn keys: L = LSO bit, B = BIDI pin, P = off-chip port 0x092F bit; "switched" = the code drives the bit to both levels in at least one run, or it toggles. DCOn = DUCE duty-cycle output n with a non-zero width; VFS1 = DUCE variable-force-solenoid port written with values that move with the inputs. Full cells, labels and the evidence for each are in `hw-requirements.tsv` and [strategies.md](./strategies.md).\n')
    L.append('\n## 2. Driver demand per strategy\n')
    L.append('What a module must drive to run the strategy as its calibration stands (section 4 of README.md gives the rule). INFERENCE: one driver per output the code switches; the counts come from the FACT outputs in the master table.\n')
    L.append('| Strategy | Key | Injector drivers | Ignition outputs | PWM / pulse outputs | On/off (relay, lamp, solenoid) outputs | Watchdog line |')
    L.append('|---|---|---|---|---|---|---|')
    for r in rows:
        if r.get('_eecv'):
            continue
        L.append('| %s | `%s` | %s | %s%s | %s | %s | %s |' % (r['strategy'][:24], r['key'][3:11], r['drivers_injector'], r['drivers_ignition'],
                                                         (' (+%s)' % r['pip_sync_narrow_outputs']) if r['pip_sync_narrow_outputs'] != '-' else '',
                                                         r['drivers_pwm_or_pulse'], r['drivers_on_off'], r['watchdog_line']))
    L.append('\n## 3. EEC-V (8065) groups and P3M: what the 8065 core runs\n')
    L.append('FACT for what is listed (foreground run of 5 s, `tools/src/bin/hwscan65.rs`, expander test responder on); the 8065 core models no interrupts, timers or HSO CAM, so every interrupt-driven output (injectors, spark, HSI decoding) is **not run** and is in the open list of README.md. The HSO commands below are those written by start-up code; their channel is the low nibble of the 8061 command format, which is not checked for the 8065.\n')
    L.append('| Group | Image | Bytes, banks (file order) | Watchdog resets in 5 s | HSO commands written at start-up (channel: count) | HSO pins changed (bit 9..0) | HSI masks | Expander output bytes changed (A/B/C/D) | A/D channels selected | 0900-0FFF use (cited) |')
    L.append('|---|---|---|---|---|---|---|---|---|---|')
    for g, img, win in EECV:
        p = out65_file(out65, img)
        if not os.path.exists(p):
            continue
        d = parse65(p)
        hso = ' '.join('%02x:%d' % (c, n) for c, n in sorted(d['hso'].items()))
        L.append('| %s | %s | %s, [%s] | %s | %s | %s | %s | %s | %s | %s |' % (g, img, d['size'], d['banks'], d['wd'], hso, d['pins'], d.get('masks', ''),
                                                                         '/'.join(str(d['lso_exp'].get(k, 0)) for k in 'ABCD'), d.get('ad', ''), win))
    L.append('\n[DCL] = [dcl-by-strategy.md](../../06-diagnostics/dcl-research/dcl-by-strategy.md) section 4; [EECV] = [eec-v.md](../../../emulator/docs/plans/eec-v.md) section 3.5.\n')
    open(os.path.join(outdir, 'hw-requirements.md'), 'w').write('\n'.join(L))


MD_HEAD = '''# Hardware use of the public strategies: master table

Generated by `tools/report.py` (from `hw-requirements.tsv`'s source data); method, labels, the
cross-checks and the open list are in [README.md](./README.md), per-strategy detail in
[strategies.md](./strategies.md). Every cell here is FACT from a headless run or the code unless the
column says otherwise: what the ROM drives and reads, under the stimuli of README.md section 3.
What is wired to each pin is outside the ROM and is not claimed here.
'''


if __name__ == '__main__':
    main()
