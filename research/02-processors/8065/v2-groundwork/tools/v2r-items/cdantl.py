import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from imgs import bank
k=sys.argv[1]; base=int(sys.argv[2],16); want=[int(x,16) for x in sys.argv[3].split(",")]; c0=int(sys.argv[4],16) if len(sys.argv)>4 else 0x1600
m=bank(k,1); p=base; cell=c0
while True:
    f=m[p]; p+=1
    if f==0: break
    n=m[p]; p+=1
    if n==0: continue
    f0=f
    for i in range(n):
        f=f0
        if f&2: cell=(cell+1)&~1
        unit='183t' if f&0x20 else ('23437t' if f&0x40 else '187500t')
        conds=[]
        if f&1:
            while True:
                f=m[p]; msk=m[p+1]; ad=m[p+2]|m[p+3]<<8; p+=4
                conds.append('[%04x]&%02x %s'%(ad,msk,'!=0 skips' if f&8 else '==0 skips'))
                if not f&0x10: break
        sz=2 if f&2 else 1
        if cell in want or cell+sz-1 in want: print('cell %04x %s %s unit=%s rec-flags=%02x %s'%(cell,'word' if sz==2 else 'byte','down' if f&4 else 'up',unit,f0,'; '.join(conds)))
        cell+=sz
print('end table',hex(p),'cells to',hex(cell))
