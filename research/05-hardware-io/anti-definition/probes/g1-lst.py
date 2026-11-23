# g1: full listing with inline-arg decode for ANTI lookup stubs
import subprocess,sys,re
ROM="research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin"
D="emulator/target/release/eec-dis"
rom=open(ROM,"rb").read(); B=lambda a: rom[a-0x2000]
BASES=[0xC000,0xC1C4,0xC79E,0xCF34,0xD31E,0xD872,0xDADA,0xDB54]
STUB={0x7768,0x7773,0x77e6,0x77db,0x7770,0x776d,0x77e0,0x77e3}
a=int(sys.argv[1],16); end=int(sys.argv[2],16)
out=[]
while a<end:
    L=subprocess.run([D,ROM,"%x"%a,"400"],capture_output=True,text=True).stdout.splitlines()
    nxt=None
    for l in L:
        m=re.match(r"^([0-9a-f]{4}):",l)
        if not m: continue
        ad=int(m.group(1),16)
        if ad>=end: nxt=end; break
        out.append(l)
        m2=re.search(r"call\s+([0-9a-f]+)\s*$",l)
        if m2 and int(m2.group(1),16) in STUB:
            w1=B(ad+3)|B(ad+4)<<8; w2=B(ad+5)|B(ad+6)<<8
            out.append("      ;; inline: curve 0x%04X input 0x%04X  -> ret %04x"%(BASES[w1>>13]+(w1&0x1FFF),w2,ad+7))
            nxt=ad+7; break
        lastad=ad; lastl=l
    if nxt is None:
        # next after last line
        bytes_=lastl.split()[1].split(",")
        nxt=lastad+len(bytes_)
    a=nxt
print("\n".join(out))
