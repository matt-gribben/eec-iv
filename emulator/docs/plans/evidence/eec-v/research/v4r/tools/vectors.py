import sys, re
sys.path.insert(0, '.')
from rom import *
def resolve(name, bank, addr, depth=0):
    ins = dis(name, bank, addr, 3)
    if not ins: return '?'
    bk,a,by,t = ins[0]
    if t.startswith('retei') or by=='f1': return '-'
    if t.startswith('pushp') and len(ins)>2 and ins[1][3].startswith('popp') and ins[2][3].startswith('retei'): return 'd'
    m = re.match(r'rombank (\d); (?:jump|ljmp|sjmp)\s+([0-9a-f]+)', t)
    if m and depth<4: return resolve(name, int(m.group(1)), int(m.group(2),16), depth+1)
    m = re.match(r'(?:jump|ljmp|sjmp)\s+([0-9a-f]+)', t)
    if m and depth<4: return resolve(name, bank, int(m.group(1),16), depth+1)
    m = re.match(r'(jb|jnb)\s+B(\d),R([0-9a-f]+),', t)
    if m: return '%x:%04x[gate %s]' % (bank, addr, t)
    return '%x:%04x %s' % (bank, addr, t)
name = sys.argv[1]
banks = [0,1,8,9] if len(data(name))==262144 else ORDER112[name]
for p in range(40):
    cells = []
    for bk in banks:
        v = w(name, bk, 0x2010+2*p)
        cells.append(resolve(name, bk, v))
    print(p, ' | '.join(cells))
