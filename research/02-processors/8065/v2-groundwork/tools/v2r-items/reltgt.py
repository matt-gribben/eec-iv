import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from imgs import bank,IM
k=sys.argv[1]; T=[int(x,16) for x in sys.argv[2].split(',')]
for b in IM[k][1]:
    m=bank(k,b)
    for a in range(0x2000,0xfffc):
        o=m[a]; t=None
        if o in (0xef,0xe7): t=(a+3+(m[a+1]|m[a+2]<<8))&0xffff; kind='call' if o==0xef else 'jump'
        elif 0x28<=o<=0x2f or 0x20<=o<=0x27:
            d=((o&7)<<8)|m[a+1]
            if d&0x400: d-=0x800
            t=(a+2+d)&0xffff; kind='scall' if o>=0x28 else 'sjmp'
        elif o==0xc9: t=m[a+1]|m[a+2]<<8; kind='push'
        if t in T:
            pre=' rombank %d'%m[a-1] if m[a-2]==0x10 and m[a-1]<=15 else ''
            print('%x:%04x %s %04x%s  bytes %s'%(b,a,kind,t,pre,m[a:a+3].hex(' ')))
