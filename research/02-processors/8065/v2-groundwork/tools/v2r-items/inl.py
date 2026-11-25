import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from imgs import bank,IM
k=sys.argv[1]; helpers={int(x.split('=')[0],16):int(x.split('=')[1]) for x in sys.argv[2].split(',')}
for b in IM[k][1]:
    m=bank(k,b)
    for a in range(0x2000,0xfffc):
        o=m[a]; t=None
        if o==0xef: t=(a+3+(m[a+1]|m[a+2]<<8))&0xffff; L=3
        elif 0x28<=o<=0x2f:
            d=((o&7)<<8)|m[a+1]
            if d&0x400: d-=0x800
            t=(a+2+d)&0xffff; L=2
        if t is None: continue
        tb=m[a-1] if (m[a-2]==0x10 and m[a-1]<=15) else b
        if tb==0 and t in helpers:
            n=helpers[t]; args=m[a+L:a+L+n]
            print('%x:%04x -> 0:%04x inline %s'%(b,a,t,args.hex(' ')))
