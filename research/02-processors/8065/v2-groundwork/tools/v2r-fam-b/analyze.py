"""analyze.py NAME entry[=label] ... : after the famwalk walk, list per entry (call closure) the
SFR-relevant instructions: EI/DI, 0x05 refs, writes to 0x08/0x09/0x0C/0x0D/0x0E/0x10/0x12/0x14/0x16/0x1A/0x1B/0x1F,
reads of 0x15/0x17/0x19/0x1D (LSI), writes to 0x02/0x15/0x17/0x19/0x1D (LSO), PUSHP/POPP/RET/RETEI ends, and
calls/jumps to RAM."""
import os, sys
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import famwalk, ptrstores as P
name = sys.argv[1]
im = famwalk.run(name)
def closure(e):
    seen = set(); work = [e]; out = set()
    while work:
        x = work.pop()
        if x in seen: continue
        seen.add(x)
        b = im.body.get(x)
        if b is None:
            b = set([x]); st = [x]
            while st:
                y = st.pop()
                nx = set(im.succ.get(y, ()))
                if y in im.retpoint: nx |= set(im.retpoint[y])
                for z in nx:
                    if z not in b and z in im.ins: b.add(z); st.append(z)
            im.body[x] = b
        out |= b
        for k in b:
            t = im.calltarget.get(k)
            if t: work.append(t)
    return out
WR = {0x08, 0x09, 0x0c, 0x0d, 0x0e, 0x10, 0x12, 0x14, 0x16, 0x1a, 0x1b, 0x1f, 0x02, 0x15, 0x17, 0x19, 0x1d, 0x05, 0x04}
def interesting(i):
    if i.op in (0xfa, 0xfb) or i.kind in ('retei',) or i.alt: return True
    regs = []
    if i.aop and i.aop[0] == 'dir': regs.append(i.aop[1])
    for r in (i.b, i.d, i.reg): 
        if r is not None: regs.append(r)
    return any(r in WR or r in (0x0a, 0x13, 0x06, 0x0b, 0x18) for r in regs)
for arg in sys.argv[2:]:
    e, _, lab = arg.partition('=')
    k = P.pk(e)
    c = closure(k)
    print('#### %s %s: %d instructions' % (e, lab, len(c)))
    for x in sorted(c):
        i = im.ins[x]
        if interesting(i):
            print('  %s %-22s %s' % (P.kstr(x), ','.join('%02x' % v for v in i.bys), i.text))
