import sys
b=open(sys.argv[1],'rb').read()
def r(a,n): return b[a-0x2000:a-0x2000+n]
for t in sys.argv[2:]:
    ret=int(t,16)
    s=r(ret-7,7)
    print(t, s.hex(' '))
