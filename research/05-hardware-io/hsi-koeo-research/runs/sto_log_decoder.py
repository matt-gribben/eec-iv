import sys
ev=[]
for l in open(sys.argv[1]):
    if l.startswith('STO5'):
        _,t,v=l.split(); ev.append((float(t)/1000.0,int(v)))
pulses=[]; ton=None
for t,v in ev:
    if v==1: ton=t
    elif ton is not None: pulses.append((ton,t-ton)); ton=None
def decode(ps,u):
    codes=[];digits=[];n=0;last=None
    for s,w in ps:
        if last is not None:
            g=s-last
            if g<2.5*u: pass
            elif g<6*u: digits.append(n); n=0
            else: digits.append(n); codes.append(digits); digits=[]; n=0
        n+=1; last=s+w
    digits.append(n); codes.append(digits); return codes
for name,lo,hi,u in (('hyper',0.001,0.0035,0.002),('fast',0.0035,0.04,0.005),('slow',0.25,1.2,0.5)):
    ps=[p for p in pulses if lo<=p[1]<hi]
    if not ps: continue
    print(name,'first %.3f last %.3f n=%d'%(ps[0][0],ps[-1][0],len(ps)))
    print('  ',' '.join(''.join(str(d) for d in c) for c in decode(ps,u)))
