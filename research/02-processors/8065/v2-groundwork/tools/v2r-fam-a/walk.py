"""Recursive-descent walk of the CVAF1 / JCOL / MPAL6 images with the groundwork walker
(v2-groundwork/tools/ptrstores.py Image.walk, imported, not changed). Writes
out/<name>.walk.tsv: bank:addr, bytes, text, register-bank states, seed tag of the routine owner."""
import sys, os, types
HERE = os.path.dirname(os.path.abspath(__file__))
GW = __import__('os').environ.get('EEC_GW_TOOLS', 'research/02-processors/8065/v2-groundwork/tools')
sys.path.insert(0, GW)
import ptrstores as P
CV_INLINE = {'8:7827': [1], '8:782d': [1], '0:e9be': [9], '0:ea4a': [4], '0:ea5d': [4], '0:eaef': [9], '0:eafb': [9],
             '0:f8d4': [4], '0:f94c': [7], '0:fa8f': [2], '0:fc46': [2], '0:fd01': [2], '9:606c': [7]}
CV = dict(order=[0, 1, 8, 9], data_bank=1,
          tasks=(0xa69a, 0xa8b0, {0xa89a, 0xa89c, 0xa89e}),
          word_tables=[(1, 0xab18, 15, 0), (1, 0x98dc, 10, 0)], svc_tables=[(1, 0x963e, 19, 0)],
          inline=CV_INLINE, ram=[(0x0024, 0x1fff)])
MP = dict(order=[0, 1, 8, 9], data_bank=1,
          tasks=(0xaafa, 0xad1c, {0xad0a, 0xad0c, 0xad0e}),
          word_tables=[(1, 0xb04e, 12, 0), (1, 0x9b60, 10, 0)], svc_tables=[(1, 0x9bb5, 19, 0)],
          inline={'0:f8dc': [1], '0:f8e2': [1], '0:e584': [9], '0:e60c': [4], '0:e61d': [4], '0:f72c': [4],
                  '0:f7b1': [7], '0:f809': [7], '0:f97f': [2], '0:fb4a': [2], '0:fc0f': [2], '8:af3c': [7]},
          ram=[(0x0024, 0x1fff)])
CFG = {
    'DNL0': dict(CV, file='CVAF1/roms/DNL0_256k.bin'),
    'BNQ0': dict(CV, file='CVAF1/roms/Drosos_Stock.bin'),
    'MEZ0': dict(CV, file='CVAF1/roms/Stock_Read_Cesar.bin'),
    'JCOL': dict(CV, file='JCOL/roms/JCOL_170919c2_NW.bin'),
    'HIA0': dict(MP, file='MPAL6/roms/Roger_Stock.bin'),
}
def run(name, extra=()):
    cfg = dict(CFG[name]); cfg['extra'] = list(cfg.get('extra', [])) + list(extra)
    args = types.SimpleNamespace(rom_root=__import__('os').environ.get('EEC_CALIBRATIONS', 'research/09-calibrations'),
                                 dis=__import__('os').environ.get('EEC_DIS', 'eec-dis'),
                                 cache=os.path.join(HERE, '..', 'cache'))
    im = P.Image(name, cfg, args)
    im.walk()
    return im
if __name__ == '__main__':
    for name in sys.argv[1:]:
        extra = []
        if ':' in name:
            name, *extra = name.split('+')
        im = run(name)
        keys = sorted(k for k in im.states)
        with open(os.path.join(HERE, '..', 'out', name + '.walk.tsv'), 'w') as f:
            for k in keys:
                i = im.ins[k]
                f.write('%s\t%s\t%s\t%s\n' % (P.kstr(k), ','.join('%02x' % x for x in i.bys), i.text, ''.join(sorted(str(s) for s in im.states[k]))))
        import json
        g = {'seedtag': {P.kstr(k): v for k, v in im.seedtag.items()},
             'callers': {P.kstr(k): sorted(P.kstr(x) for x in v) for k, v in im.callers.items()},
             'owner': {P.kstr(k): sorted(P.kstr(x) for x in v) for k, v in im.owner.items()}}
        json.dump(g, open(os.path.join(HERE, '..', 'out', name + '.graph.json'), 'w'))
        per = {}
        for k in keys: per[k[0]] = per.get(k[0], 0) + 1
        print(name, 'instructions', len(keys), 'per bank', per, 'stops', len(im.stops))
        for k, why in sorted(set(im.stops))[:60]:
            print('  stop %s %s  (owner %s)' % (P.kstr(k), why, ','.join(sorted(P.kstr(e) for e in im.owner.get(k, ())))[:80]))
