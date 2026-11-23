# Full linear listing of ANTI 0x2000-0xBFFF, stepping over the 4 inline bytes after the lookup stubs.
import subprocess,sys,re
ROM="research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin"
D="emulator/target/release/eec-dis"
rom=open(ROM,"rb").read(); B=lambda a: rom[a-0x2000]
BASES=[0xC000,0xC1C4,0xC79E,0xCF34,0xD31E,0xD872,0xDADA,0xDB54]
STUB={0x7768,0x7773,0x77e6,0x77db,0x7770,0x776d,0x77e0,0x77e3}
a=int(sys.argv[1],16); end=int(sys.argv[2],16)
out=[]
r38=0
while a<end:
    L=subprocess.run([D,ROM,"%x"%a,"400"],capture_output=True,text=True).stdout.splitlines()
    nxt=None; last=None
    for l in L:
        m=re.match(r"^([0-9a-f]{4}):\s+(\S+)",l)
        if not m: continue
        ad=int(m.group(1),16)
        if ad>=end: nxt=end; break
        out.append(l); last=(ad,len(m.group(2).split(',')))
        m2=re.search(r"\bcall\s+([0-9a-f]+)",l)
        if m2 and int(m2.group(1),16) in STUB:
            w1=B(ad+3)|B(ad+4)<<8; w2=B(ad+5)|B(ad+6)<<8
            out.append("      ;; inline: lookup 0x%04X input 0x%04X ret %04x"%(BASES[w1>>13]+(w1&0x1FFF),w2,ad+7))
            nxt=ad+7; break
        if m2 and int(m2.group(1),16)==0x40f8:
            out.append("      ;; inline40f8: idx %02x flag %02x"%(B(ad+3),B(ad+4))); nxt=ad+5; break
        m3=re.search(r"ldb\s+R38,([0-9a-f]+)$",l)
        if m3: r38=int(m3.group(1),16)
        if m2 and int(m2.group(1),16)==0x40df:
            n=r38 if r38 else 1
            out.append("      ;; inline40df x%d: "%n+" ".join("(%02x,%02x)"%(B(ad+3+2*k),B(ad+4+2*k)) for k in range(n))); nxt=ad+3+2*n; break
    if nxt is None:
        nxt=last[0]+last[1] if last else a+1
    a=nxt
print("\n".join(out))
