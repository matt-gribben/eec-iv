import re,sys,glob,os
L=os.path.join(os.path.dirname(os.path.abspath(__file__)),'lin')
lo,hi=int(sys.argv[1],16),int(sys.argv[2],16)
imgs=sys.argv[3].split(',') if len(sys.argv)>3 else None
rx=re.compile(r'^([0-9a-f]):([0-9a-f]{4}): (\S+)\s+(\S+)\s*(.*)$')
for fn in sorted(glob.glob(L+'/*.lin')):
    k,b,_=os.path.basename(fn).split('.')
    if imgs and k not in imgs: continue
    lines=[rx.match(l) for l in open(fn)]
    base={}  # reg -> (value, line idx)
    out=[]
    for i,m in enumerate(lines):
        if not m: continue
        a=int(m.group(2),16); mn=m.group(4); ops=m.group(5)
        # immediate loads
        mm=re.match(r'ldw\s*$',mn) and re.match(r'(R[0-9a-f]+),([0-9a-f]+)$',ops)
        if mn=='ldw':
            mm=re.match(r'(R[0-9a-f]+),([0-9a-f]+)$',ops)
            if mm:
                v=int(mm.group(2),16)
                if 0x0b00<=v<=0x0cff: base[mm.group(1)]=(v,i)
                elif mm.group(1) in base: del base[mm.group(1)]
        for r,d in re.findall(r'\[(R[0-9a-f]+)\+([0-9a-f]+)\]',ops):
            dv=int(d,16)
            if r=='R0':
                ea=dv
            elif r in base and i-base[r][1]<80:
                v=base[r][0]; dd=dv if len(d)>2 else (dv-256 if dv>=128 else dv)
                ea=(v+dd)&0xffff
            else: continue
            if lo<=ea<=hi: out.append('%s %s:%04x %-6s %-28s ea=%04x'%(k,b,a,mn,ops,ea))
        for r in re.findall(r'\[(R[0-9a-f]+)\]',ops):
            if r in base and i-base[r][1]<80 and lo<=base[r][0]<=hi: out.append('%s %s:%04x %-6s %-28s ea=%04x(ind)'%(k,b,a,mn,ops,base[r][0]))
    print('\n'.join(out))
