import sys,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from imgs import bank
img=sys.argv[1]; tg={int(x,16):n for x,n in [a.split('=') for a in sys.argv[2].split(',')]}
want=[int(x,16) for x in sys.argv[3].split(',')]
for b in (0,1,8,9):
    m=bank(img,b)
    for a in range(0x2000,0xfffc):
        c=None
        if m[a]==0xef: # call rel16
            t=(a+3+ (m[a+1]|m[a+2]<<8))&0xffff; L=3; tb=b
            pre = m[a-2]==0x10 and m[a-1]<=0x0f
            if pre: tb=m[a-1]
            c=(t,L,tb)
        elif 0x28<=m[a]<=0x2f: # scall rel11
            d=((m[a]&7)<<8)|m[a+1]
            if d&0x400: d-=0x800
            t=(a+2+d)&0xffff; L=2; tb=b
            if m[a-2]==0x10 and m[a-1]<=0x0f: tb=m[a-1]
            c=(t,L,tb)
        if c and c[2]==0 and c[0] in tg:
            w=m[a+c[1]]|m[a+c[1]+1]<<8
            if w in want: print('%x:%04x call %s(%04x) inline %04x'%(b,a,tg[c[0]],c[0],w))
