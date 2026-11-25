import sys,os,re,glob
L=os.path.join(os.path.dirname(os.path.abspath(__file__)),'lin')
rx=re.compile(r'^([0-9a-f]):([0-9a-f]{4}): ((?:[0-9a-f]{2},)*[0-9a-f]{2})\s*(\S+)\s*(.*)$')
walk=set(l.split('\t')[0] for l in open(sys.argv[2])) if len(sys.argv)>2 else None
for k in sys.argv[1].split(','):
    for fn in sorted(glob.glob(L+'/%s.*.lin'%k)):
        ls=[m for m in (rx.match(l) for l in open(fn)) if m]
        for i,m in enumerate(ls):
            ops=m.group(5); mn=m.group(4)
            if mn.startswith(('st','j')) : 
                if not re.match(r'j[n]?b',mn): continue
            if not re.search(r'(^|,)R(15|17|19|1d)(,|$)',ops): continue
            if re.match(r'(ldb|stb)\s*$',mn) and re.match(r'R(15|17|19|1d),',ops) and mn=='ldb': pass
            a=int(m.group(2),16)
            for j in range(i,min(i+8,len(ls))):
                t=ls[j]; tg=re.search(r'([0-9a-f]{4})$',t.group(5))
                if (t.group(4).startswith('j') or t.group(4)=='djnz') and tg and j>=i:
                    ta=int(tg.group(1),16)
                    if a-0x30<=ta<=a:
                        print('%s %s:%04x %s %s  -> %s:%s %s %s'%(k,m.group(1),a,mn,ops,t.group(1),t.group(2),t.group(4),t.group(5)))
                        break
