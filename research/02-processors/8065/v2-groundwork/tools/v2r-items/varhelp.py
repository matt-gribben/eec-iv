import sys,os,re,glob
L=os.path.join(os.path.dirname(os.path.abspath(__file__)),'lin')
rx=re.compile(r'^([0-9a-f]):([0-9a-f]{4}): (\S+)\s+(\S+)\s*(.*)$')
for k in sys.argv[1:]:
    for fn in sorted(glob.glob(L+'/%s.*.lin'%k)):
        ls=[rx.match(l) for l in open(fn)]
        ls=[m for m in ls if m]
        for i,m in enumerate(ls):
            if m.group(4)=='pop' and re.match(r'R[0-9a-f]+$',m.group(5)):
                r=m.group(5); n=0; cond=None; j=i+1
                while j<len(ls) and j<i+30:
                    t=ls[j].group(4)+' '+ls[j].group(5)
                    if re.search(r'\[%s\+\+\]'%r,t): n+=1
                    elif ls[j].group(4) in ('push',) and ls[j].group(5)==r: break
                    elif ls[j].group(4).startswith('j') or ls[j].group(4) in ('sjmp','djnz','ret'):
                        if n>0 and cond is None: cond='%s:%s %s'%(ls[j].group(1),ls[j].group(2),t)
                    j+=1
                if n>=2 and cond and j<i+30 and ls[j].group(4)=='push':
                    print('%s %s:%s pop %s; %d [%s++] reads; branch before push: %s'%(k,m.group(1),m.group(2),r,n,r,cond))
