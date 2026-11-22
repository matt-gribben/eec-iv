import subprocess,re
ROM="research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin"
D="emulator/target/release/eec-dis"
rom=open(ROM,"rb").read(); B=lambda a: rom[a-0x2000]
BASES=[0xC000,0xC1C4,0xC79E,0xCF34,0xD31E,0xD872,0xDADA,0xDB54]
STUB={"7768","7773","77e6","77db","7770","776d","77e0","77e3"}
a=0x2000; out=[]
while a<0xC000:
    L=subprocess.run([D,ROM,"%x"%a,"400"],capture_output=True,text=True).stdout.splitlines()
    nxt=None
    for l in L:
        m=re.match(r"^([0-9a-f]{4}):",l)
        if not m: continue
        ad=int(m.group(1),16)
        if ad<a: continue
        if ad>=0xC000: nxt=0xC000; break
        out.append(l)
        t=l.split()[-1] if l.split() else ""
        if "call" in l and t in STUB:
            w1=B(ad+3)|B(ad+4)<<8; w2=B(ad+5)|B(ad+6)<<8
            out.append("      inline: curve 0x%04X input 0x%04X  -> ret %04x"%(BASES[w1>>13]+(w1&0x1FFF),w2,ad+7))
            nxt=ad+7; break
        last=ad
    if nxt is None:
        nxt=last+1 if L else a+1
        # resume at last line's address: re-run from last (dup removed by ad<a check)
        nxt=last; 
        if nxt<=a: nxt=a+1
        # drop the last line (will be re-listed)
        out.pop()
    a=nxt
open("g4-full.lst","w").write("\n".join(out)+"\n")
print(len(out))
