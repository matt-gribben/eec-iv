import sys,os,re
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from imgs import IM,bank
# find long-indexed absolute refs [R0+addr] : opcode odd-lidx form: op, 01, lo, hi
lo,hi=int(sys.argv[1],16),int(sys.argv[2],16)
for k,(p,banks) in IM.items():
    res=[]
    for b in banks:
        m=bank(k,b)
        for a in range(0x2000,0xfffc):
            if m[a+1]==0x01:
                ea=m[a+2]|m[a+3]<<8
                if lo<=ea<=hi and m[a] in (0xa3,0xb3,0xc3,0xc7,0x8b,0x9b,0x93,0x83,0x73,0x63,0x67,0x77,0xaf,0xbf,0x57,0x47,0x53,0x43,0x4b,0x5b):
                    res.append('%x:%04x %02x[%04x]'%(b,a,m[a],ea))
    print(k,len(res),' '.join(res[:40]))
