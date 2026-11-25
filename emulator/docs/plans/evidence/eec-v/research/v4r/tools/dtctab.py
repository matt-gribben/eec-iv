import sys; sys.path.insert(0, __import__('os').path.dirname(__file__))
from rom import *
TABLES={'PYAF2':0x955C,'RUTH':0x79DA,'CBR2':0x8CE4,'MPON':None,'BBS4':0x5942,'NGIC9A5':0x80AC,'DNL0':0x8E16,'MPAL6':0x91C4,'N9XJ6':0x7D4E}
def find(n):
    for a in range(0x2000,0xFFF0):
        if w(n,1,a)==0x0112 and w(n,1,a+2)==0x0113: return a
def table(n, N=400):
    t=TABLES.get(n) or find(n)
    out=[]
    for i in range(N):
        v=w(n,1,t+2*i)
        out.append(v)
    return t,out
if __name__=='__main__':
    for n in sys.argv[1:]:
        t,codes=table(n)
        ign=[(i,c) for i,c in enumerate(codes) if 0x0350<=c<=0x0362 or 0x1351<=c<=0x1364 or c in (0x0320,0x0335,0x0340,0x0341,0x0344)]
        print(n,'table 1:%04X'%t,' '.join('P%04X@%d(arg %04X)'%(c,i,0x900+2*i) for i,c in ign))
