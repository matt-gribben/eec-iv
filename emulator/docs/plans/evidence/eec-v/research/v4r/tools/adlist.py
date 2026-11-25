import sys; sys.path.insert(0, __import__('os').path.dirname(__file__))
from rom import *
n=sys.argv[1]; a=int(sys.argv[2],16); part=0
while part<2:
    ch=b(n,1,a)
    if ch>=0x80:
        print('1:%04X term %02X'%(a,ch)); part+=1; a+=1; continue
    print('1:%04X %s ch %02X -> %04X  bytes %s'%(a,'int' if part==0 else 'ext',ch,w(n,1,a+1),hexs(n,1,a,3))); a+=3
