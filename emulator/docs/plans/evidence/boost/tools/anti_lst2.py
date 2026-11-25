# linear listing with inline-argument skipping for ANTI helper calls
import subprocess,sys,re
W="."
ROM=W+"/research/09-calibrations/GHAJ0/roms/ANTI.bin"; D=W+"/emulator/target/release/eec-dis"
rom=open(ROM,"rb").read(); B=lambda a: rom[a-0x2000]
BASES=[0xC000,0xC1C4,0xC79E,0xCF34,0xD31E,0xD872,0xDADA,0xDB54]
STUB={0x7768,0x7773,0x77e6,0x77db,0x7770,0x776d,0x77e0,0x77e3}
def enc(w): return "0x%04X"%(BASES[(w>>12)&7]+(w&0xFFF)) if w&0x8000 else "0x%04X"%w
INL={0x4456:4,0x4459:6,0x40f8:2,0x41fe:4,0x4495:2}
a=int(sys.argv[1],16); end=int(sys.argv[2],16); out=[]
while a<end:
    L=subprocess.run([D,ROM,"%x"%a,"200"],capture_output=True,text=True).stdout.splitlines()
    nxt=None
    for l in L:
        m=re.match(r"^([0-9a-f]{4}):",l)
        if not m: continue
        ad=int(m.group(1),16)
        if ad>=end: nxt=end; break
        out.append(l)
        m2=re.search(r"call\s+([0-9a-f]+)\s*$",l)
        if m2:
            t=int(m2.group(1),16); ln=len(l.split()[1].split(","))
            if t in STUB:
                w1=B(ad+3)|B(ad+4)<<8; w2=B(ad+5)|B(ad+6)<<8
                out.append("      ;; curve 0x%04X input 0x%04X"%(BASES[w1>>13]+(w1&0x1FFF),w2)); nxt=ad+7; break
            if t in INL:
                p=ad+ln; n=INL[t]; bs=[B(p+i) for i in range(n)]
                if t in (0x4456,0x4459):
                    v=bs[0]|bs[1]<<8; lim=bs[2]|bs[3]<<8
                    s="test [%s] > [%s]"%(enc(v),enc(lim)) + ("; fault 0x%02X flag 0x%02X"%(bs[4],bs[5]) if n==6 else "")
                elif t==0x40f8: s="fault 0x%02X flag 0x%02X"%(bs[0],bs[1])
                elif t==0x41fe: s="R%02x |= 0x%02x if [0x%04X] & 0x%02x"%(bs[3],bs[2],0x1d4+bs[1],bs[0])
                else: s=" ".join("%02x"%x for x in bs)
                out.append("      ;; "+s); nxt=p+n; break
        lastad=ad; lastl=l
    if nxt is None: nxt=lastad+len(lastl.split()[1].split(","))
    a=nxt
print("\n".join(out))
