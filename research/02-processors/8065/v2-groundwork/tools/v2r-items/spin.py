import sys,os,re,glob
L=os.path.join(os.path.dirname(os.path.abspath(__file__)),'lin')
rx=re.compile(r'^([0-9a-f]):([0-9a-f]{4}): (\S+)\s+(\S+)\s*(.*)$')
lo,hi=int(sys.argv[1],16),int(sys.argv[2],16)
imgs=sys.argv[3].split(',')
for k in imgs:
    nread=0;nwrite=0;spins=[]
    for fn in sorted(glob.glob(L+'/%s.*.lin'%k)):
        ls=[m for m in (rx.match(l) for l in open(fn)) if m]
        for i,m in enumerate(ls):
            ops=m.group(5); mn=m.group(4)
            mm=re.search(r'\[R0\+([0-9a-f]{3,4})\]',ops)
            if not mm: continue
            ea=int(mm.group(1),16)
            if not lo<=ea<=hi: continue
            if mn.startswith('st'): nwrite+=1; continue
            nread+=1
            a=int(m.group(2),16)
            for j in range(i+1,min(i+5,len(ls))):
                t=ls[j]; tm=t.group(4)
                tg=re.search(r'([0-9a-f]{4})$',t.group(5))
                if (tm.startswith('j') or tm=='djnz') and tg:
                    ta=int(tg.group(1),16)
                    if a-0x20<=ta<=a:
                        spins.append('%s:%04x %s %s -> %s %s'%(m.group(1),a,mn,ops,tm,t.group(5)))
                    break
    print('%-8s reads=%d writes=%d spins=%d'%(k,nread,nwrite,len(spins)))
    for s in spins: print('    ',s)
