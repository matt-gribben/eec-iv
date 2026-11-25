import re,sys
W=sys.argv[1]; tgt=sys.argv[2]
L=[l.rstrip('\n').split('\t') for l in open(W)]
addrs=[l[0] for l in L]
idx={a:i for i,a in enumerate(addrs)}
def callers(bank,addr):
    out=[]
    for a,t in L:
        m=re.search(r'(?:rombank (\w); )?(?:call|scall|jump|sjmp|ljmp)\s+([0-9a-f]+)$',t)
        if m and int(m.group(2),16)==addr:
            tb=m.group(1) if m.group(1) else a.split(':')[0]
            if tb==bank: out.append((a,t))
        m2=re.search(r'push\s+([0-9a-f]{4})$',t)
        if m2 and int(m2.group(1),16)==addr and a.split(':')[0]==bank: out.append((a,t))
    return out
def func_start(a):
    # walk back in listing until an instruction that is a call target
    i=idx[a]
    b=a.split(':')[0]
    while i>0:
        cur=addrs[i]; ad=int(cur.split(':')[1],16)
        if callers(b,ad): return cur
        prev=L[i-1][1]
        if re.match(r'(ret|retei|ljmp|jump|sjmp)\b',prev) or addrs[i-1].split(':')[0]!=b: return cur
        i-=1
    return a
a=tgt
for depth in range(8):
    s=func_start(a)
    cs=callers(s.split(':')[0],int(s.split(':')[1],16))
    print('func',s,'callers',cs[:6])
    if not cs: break
    a=cs[0][0]
