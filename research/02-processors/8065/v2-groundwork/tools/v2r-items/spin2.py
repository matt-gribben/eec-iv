"""Accesses to a RAM/device window through [R0+abs] or a base register loaded with an immediate
(ldw Rx,imm within 64 instructions), long/short index decided from the operand byte; spin loops =
a read followed within 4 instructions by a conditional branch back to it (<= 0x20 bytes)."""
import sys,os,re,glob
L=os.path.join(os.path.dirname(os.path.abspath(__file__)),'lin')
rx=re.compile(r'^([0-9a-f]):([0-9a-f]{4}): ((?:[0-9a-f]{2},)*[0-9a-f]{2})\s*(\S+)\s*(.*)$')
lo,hi=int(sys.argv[1],16),int(sys.argv[2],16)
for k in sys.argv[3].split(','):
    reads=[];writes=[];spins=[]
    for fn in sorted(glob.glob(L+'/%s.*.lin'%k)):
        ls=[m for m in (rx.match(l) for l in open(fn)) if m]
        base={}
        for i,m in enumerate(ls):
            mn=m.group(4); ops=m.group(5); by=[int(x,16) for x in m.group(3).split(',')]
            if by and by[0]==0x10 and len(by)>2: by=by[2:]
            mm=re.match(r'(R[0-9a-f]+),([0-9a-f]+)$',ops)
            if mn=='ldw' and mm and by[0]==0xa1:
                base[mm.group(1)]=(int(mm.group(2),16),i)
            mi=re.search(r'\[(R[0-9a-f]+)\+([0-9a-f]+)\]',ops)
            ea=None
            if mi:
                r=mi.group(1); d=int(mi.group(2),16)
                longf=(len(by)>1 and by[1]&1==1)
                if not longf and d>=0x80: d-=0x100
                if r=='R0': ea=d&0xffff
                elif r in base and i-base[r][1]<64: ea=(base[r][0]+d)&0xffff
            if ea is not None and lo<=ea<=hi:
                tag='%s:%s %s %s =%04x'%(m.group(1),m.group(2),mn,ops,ea)
                if mn.startswith('st') or mn=='pop': writes.append(tag); continue
                reads.append(tag); a=int(m.group(2),16)
                for j in range(i+1,min(i+5,len(ls))):
                    t=ls[j]; tm=t.group(4); tg=re.search(r'([0-9a-f]{4})$',t.group(5))
                    if (tm.startswith('j') or tm=='djnz') and tg:
                        ta=int(tg.group(1),16)
                        if a-0x20<=ta<=a: spins.append(tag+' -> %s:%s %s %s'%(t.group(1),t.group(2),tm,t.group(5)))
                        break
            # kill base if redefined
            md=re.match(r'(R[0-9a-f]+),',ops)
            if md and md.group(1) in base and not (mn=='ldw' and by[0]==0xa1) and not mn.startswith(('st','cmp','j','push')):
                del base[md.group(1)]
    print('%-8s reads=%d writes=%d spins=%d'%(k,len(reads),len(writes),len(spins)))
    for s in spins: print('    ',s)
    if len(sys.argv)>4: 
        for r in reads: print('      R',r)
