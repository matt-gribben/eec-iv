import sys,os,re,glob
L=os.path.join(os.path.dirname(os.path.abspath(__file__)),'lin')
rx=re.compile(r'^([0-9a-f]):([0-9a-f]{4}): ((?:[0-9a-f]{2},)*[0-9a-f]{2})\s*(\S+)\s*(.*)$')
for k in sys.argv[1].split(','):
    for fn in sorted(glob.glob(L+'/%s.*.lin'%k)):
        ls=[m for m in (rx.match(l) for l in open(fn)) if m]
        for i,m in enumerate(ls):
            if m.group(4)=='ldb' and re.search(r',aa$',m.group(5)):
                win=ls[i:i+8]; txt=[w.group(4)+' '+w.group(5) for w in win]
                if any(re.search(r'ldb.*,c6$',t) for t in txt):
                    print('==',k,'%s:%s'%(m.group(1),m.group(2)))
                    for w in ls[i:i+22]: print('    %s:%s %-22s %s %s'%(w.group(1),w.group(2),w.group(3),w.group(4),w.group(5)))
