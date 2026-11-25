"""famwalk.py NAME [--dump]: recursive-descent walk of a v2r-fam-b image with ptrstores.Image.walk
(copied from v2-groundwork/tools), then list every walked instruction that addresses an SFR at
register bank 0 (direct operand 0x02-0x23), every EI/DI/BANK/ALT site, walk stops and coverage.
Outputs go to ../out/NAME.*.  Static only: decoding is the prebuilt eec-dis."""
import os, sys, types
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import ptrstores as P
ROOT = os.path.normpath(os.path.join(HERE, '..'))
DIS = __import__('os').environ.get('EEC_DIS', 'eec-dis')

def ruth_copy_stubs():
    return {'0:8525': [3], '0:87d5': [7], '0:8857': [4], '0:8961': [6], '0:8994': [9], '0:89c7': [9], '0:8a7b': [9]}

CFG = {
  'RUTH': dict(file='RUTH.bin', order=[0, 1, 8, 9], data_bank=1,
       task_table=(0x84b2, 0x66),
       inline=dict({'8:26ba': [4], '8:26aa': [4], '8:26b5': [4], '8:26b0': [4],
                    '8:271d': [4], '8:270d': [4], '8:2718': [4], '8:2713': [4],
                    '8:7a23': [2], '8:7a88': [2], '8:7c08': [2]}, **ruth_copy_stubs()),
       extra=[], ram=[(0x24, 0x1fff)]),
}

def load_extra():
    p = os.path.join(HERE, 'famcfg.py')
    if os.path.exists(p):
        ns = {}
        exec(open(p).read(), ns)
        CFG.update(ns.get('CFG', {}))

def run(name):
    load_extra()
    cfg = CFG[name]
    args = types.SimpleNamespace(rom_root=os.path.join(ROOT, 'roms'), dis=DIS, cache=os.path.join(ROOT, 'cache'))
    im = P.Image(name, cfg, args)
    im.walk()
    out = os.path.join(ROOT, 'out'); os.makedirs(out, exist_ok=True)
    walked = {k: i for k, i in im.ins.items() if k in im.states}
    SFR = set(range(0x02, 0x24))
    rows = []
    for k in sorted(walked):
        i = walked[k]
        rbs = sorted(str(x) for x in im.states[k])
        regs = []
        if i.aop and i.aop[0] == 'dir': regs.append(('a', i.aop[1]))
        if i.aop and i.aop[0] in ('ind', 'inc', 'sidx', 'lidx') and i.aop[1] < 0x24 and i.aop[1] != 0: regs.append(('base', i.aop[1]))
        if i.b is not None: regs.append(('b', i.b))
        if i.d is not None: regs.append(('d', i.d))
        if i.reg is not None: regs.append(('r', i.reg))
        if i.count and i.count[0] == 'dir': regs.append(('c', i.count[1]))
        s = [(w, r) for w, r in regs if r in SFR]
        if (s and ('0' in rbs or '?' in rbs)) or i.kind == 'bank' or i.alt or i.op in (0xFA, 0xFB):
            rows.append('%s\t%s\t%s\t%s\t%s' % (P.kstr(k), ','.join('%02x' % b for b in i.bys), i.text, '/'.join(rbs),
                         ' '.join('%s=%02x' % x for x in s)))
    open(os.path.join(out, name + '.sfr.tsv'), 'w').write('addr\tbytes\ttext\trb\tsfr\n' + '\n'.join(rows) + '\n')
    cov = {}
    for b in (0, 1, 8, 9):
        cov[b] = sum(walked[k].ln for k in walked if k[0] == b)
    covered = set()
    for k, i in walked.items():
        for j in range(i.ln): covered.add((k[0], (k[1] + j) & 0xffff))
    # gaps: unwalked non-FF bytes in code banks
    gaps = []
    for b in (0, 8, 9):
        a = 0x2000; start = None
        while a <= 0xffff:
            byte = im.B[b][a]
            inn = (b, a) in covered
            if not inn and byte != 0xff:
                if start is None: start = a
            else:
                if start is not None: gaps.append((b, start, a)); start = None
            a += 1
        if start is not None: gaps.append((b, start, 0x10000))
    open(os.path.join(out, name + '.gaps.tsv'), 'w').write('\n'.join('%x:%04x\t%x:%04x\t%d' % (b, s, b, e - 1, e - s) for b, s, e in gaps) + '\n')
    open(os.path.join(out, name + '.stops.tsv'), 'w').write('\n'.join('%s\t%s' % (P.kstr(k), w) for k, w in im.stops) + '\n')
    open(os.path.join(out, name + '.walked.txt'), 'w').write('\n'.join('%s %s %s %s' % (P.kstr(k), ','.join('%02x' % x for x in walked[k].bys), walked[k].text, '/'.join(sorted(str(x) for x in im.states[k]))) for k in sorted(walked)) + '\n')
    print(name, 'instructions', len(walked), 'bytes per bank', cov, 'stops', len(im.stops), 'gaps', len(gaps), 'gap bytes', sum(e - s for b, s, e in gaps))
    return im

if __name__ == '__main__':
    run(sys.argv[1])
