import sys; sys.path.insert(0, __import__('os').path.dirname(__file__))
from rom import *
pat=bytes([0xfb,0x56,0x34,0x00,0x04])
for n in sys.argv[1:]:
    d=data(n)
    banks=[0,1,8,9] if len(d)==262144 else ORDER112[n]
    for bk in banks:
        for a in range(0x2000,0xFFF0):
            o=off(n,bk,a)
            if d[o:o+5]==pat:
                # previous ldw R34,imm
                pre=d[o-4:o]
                lst = pre[1]|pre[2]<<8 if pre[0]==0xa1 and pre[3]==0x34 else None
                print(n,'%x:%04x'%(bk,a),'list', '1:%04X'%lst if lst else pre.hex())
                if lst:
                    a2=lst; part=0; out=[]
                    while part<2 and a2<0xFFF0:
                        ch=b(n,1,a2)
                        if ch>=0x80: out.append('|'); part+=1; a2+=1; continue
                        out.append('%X>%04X'%(ch,w(n,1,a2+1))); a2+=3
                    print('   ',' '.join(out))
