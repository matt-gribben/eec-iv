import sys; sys.path.insert(0, __import__('os').path.dirname(__file__))
from rom import *
n=sys.argv[1]; tbl=int(sys.argv[2],16); args=[int(x,16) for x in sys.argv[3:]]
d=data(n)
def code(arg): return w(n,1,tbl+(arg-0x900))
for bk in (0,8,9):
    for a in range(0x2002,0xFFF0):
        o=off(n,bk,a)
        v=d[o]|d[o+1]<<8
        if v in args:
            # preceding call?
            k=None
            if d[o-3]==0xef: k='call %04x'%((a+((d[o-2]|d[o-1]<<8)))&0xffff)
            elif 0x28<=d[o-2]<=0x2f: 
                disp=((d[o-2]&7)<<8)|d[o-1]
                if disp&0x400: disp-=0x800
                k='scall %04x'%((a+disp)&0xffff)
            if k: print('%x:%04x %s arg %04X P%04X'%(bk,a-3 if k.startswith('call') else a-2,k,v,code(v)))
