import sys; sys.path.insert(0, __import__('os').path.dirname(__file__))
from rom import *
def bases(n):
    cnt=b(n,8,0x2060); return {0xf0+2*i: w(n,8,0x2062+2*i) for i in range(cnt)}
if __name__=='__main__':
    for n in sys.argv[1:]:
        print(n, ' '.join('R%02x=%04X'%(k,v) for k,v in bases(n).items()))
