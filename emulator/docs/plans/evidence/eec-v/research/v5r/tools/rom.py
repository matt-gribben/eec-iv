import sys
SLOT={0:0,1:1,8:2,9:3}
class Rom:
    def __init__(s,p): s.d=open(p,'rb').read()
    def b(s,bank,a): return s.d[SLOT[bank]*0x10000+a]
    def r(s,bank,a,n): o=SLOT[bank]*0x10000+a; return s.d[o:o+n]
    def w(s,bank,a): return s.b(bank,a)|(s.b(bank,a+1)<<8)
    def hx(s,bank,a,n): return ' '.join('%02X'%x for x in s.r(bank,a,n))
