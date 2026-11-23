import sys,struct
R=open('research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin','rb').read()
def b(a): return R[a-0x2000]
def w(a): return struct.unpack('<H',R[a-0x2000:a-0x1ffe])[0]
def sw(a): return struct.unpack('<h',R[a-0x2000:a-0x1ffe])[0]
def fw(a,n=12,xs=False,ys=False):
    out=[]
    for i in range(n):
        x=sw(a+4*i) if xs else w(a+4*i); y=sw(a+4*i+2) if ys else w(a+4*i+2); out.append((x,y))
        if (x==(-32768 if xs else 0)): break
    return out
def fb(a,n=16,xs=False,ys=False):
    out=[]
    for i in range(n):
        x=b(a+2*i); y=b(a+2*i+1)
        if xs and x>127: x-=256
        if ys and y>127: y-=256
        out.append((x,y))
        if x==(-128 if xs else 0): break
    return out
exec(sys.argv[1])
