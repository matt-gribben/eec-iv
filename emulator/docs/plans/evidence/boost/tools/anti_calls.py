import sys
ROM="research/09-calibrations/GHAJ0/roms/ANTI.bin"
rom=open(ROM,"rb").read(); B=lambda a: rom[a-0x2000]
tgt=int(sys.argv[1],16); n=int(sys.argv[2])
for a in range(0x2000,0xBFF0):
    op=B(a); t=None; L=0
    if op==0xEF:
        r=B(a+1)|B(a+2)<<8; r=r-0x10000 if r&0x8000 else r; t=(a+3+r)&0xFFFF; L=3
    elif 0x28<=op<=0x2F:
        r=((op&7)<<8)|B(a+1); r=r-0x800 if r&0x400 else r; t=(a+2+r)&0xFFFF; L=2
    if t==tgt:
        print("%04x %s inline %s"%(a,"call" if L==3 else "scall"," ".join("%02x"%B(a+L+i) for i in range(n))))
