import sys,os,re,glob,collections
L=os.path.join(os.path.dirname(os.path.abspath(__file__)),'lin')
rx=re.compile(r'^([0-9a-f]):([0-9a-f]{4}): ((?:[0-9a-f]{2},)*[0-9a-f]{2})\s*(\S+)\s*(.*)$')
lo,hi=int(sys.argv[1],16),int(sys.argv[2],16)
for k in sys.argv[3].split(','):
    W=[];R=0;imm=[]
    for fn in sorted(glob.glob(L+'/%s.*.lin'%k)):
        ls=[m for m in (rx.match(l) for l in open(fn)) if m]
        base={}
        for i,m in enumerate(ls):
            mn=m.group(4); ops=m.group(5); by=[int(x,16) for x in m.group(3).split(',')]
            if by[0]==0x10 and len(by)>2: by=by[2:]
            mm=re.match(r'(R[0-9a-f]+),([0-9a-f]+)$',ops)
            if mn=='ldw' and mm and by[0]==0xa1:
                v=int(mm.group(2),16); base[mm.group(1)]=(v,i)
                if lo<=v<=hi: imm.append('%s:%s ldw %s'%(m.group(1),m.group(2),ops))
            for mi in re.finditer(r'\[(R[0-9a-f]+)(?:\+([0-9a-f]+))?\]',ops):
                r=mi.group(1); d=int(mi.group(2),16) if mi.group(2) else 0
                if mi.group(2):
                    longf=(len(by)>1 and by[1]&1==1)
                    if not longf and d>=0x80: d-=0x100
                ea=None
                if r=='R0': ea=d&0xffff
                elif r in base and i-base[r][1]<64: ea=(base[r][0]+d)&0xffff
                if ea is not None and lo<=ea<=hi:
                    if mn.startswith('st') or mn=='pop': W.append('%s:%s %s %s =%04x'%(m.group(1),m.group(2),mn,ops,ea))
                    else: R+=1
    pages=collections.Counter(int(w.split('=')[1],16)>>8 for w in W)
    print('%-8s writes=%d reads=%d imm-bases=%d pages=%s'%(k,len(W),R,len(imm),dict(sorted(pages.items()))))
    if len(sys.argv)>4:
        for w in W[:int(sys.argv[4])]: print('     ',w)
        for w in imm[:8]: print('     I',w)
