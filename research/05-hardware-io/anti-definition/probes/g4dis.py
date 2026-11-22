# linear listing that steps over the 4-byte inline args of the function stubs and decodes them
import subprocess,sys,re
ROM="research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin"
D="emulator/target/release/eec-dis"
rom=open(ROM,"rb").read(); B=lambda a: rom[a-0x2000]
BASES=[0xC000,0xC1C4,0xC79E,0xCF34,0xD31E,0xD872,0xDADA,0xDB54]
STUB={"7768","7773","77e6","77db","7770","776d","77e0","77e3"}
def lst(a,n):
    out=[]
    while len(out)<n:
        L=subprocess.run([D,ROM,"%x"%a,"40"],capture_output=True,text=True).stdout.splitlines()
        last=None; jumped=False
        for l in L:
            m=re.match(r"^([0-9a-f]{4}):",l)
            if not m: continue
            ad=int(m.group(1),16); out.append(l); last=ad
            t=l.split()[-1] if l.split() else ""
            if "call" in l and t in STUB:
                w1=B(ad+3)|B(ad+4)<<8; w2=B(ad+5)|B(ad+6)<<8
                out.append("      inline: curve 0x%04X input 0x%04X  -> ret %04x"%(BASES[w1>>13]+(w1&0x1FFF),w2,ad+7))
                a=ad+7; jumped=True; break
            if len(out)>=n: break
        if not jumped:
            if last is None: break
            a=last+1  # approximate; re-sync
            # find next address by re-listing from last and skipping first line
            L2=[l for l in subprocess.run([D,ROM,"%x"%last,"2"],capture_output=True,text=True).stdout.splitlines() if re.match(r"^[0-9a-f]{4}:",l)]
            if len(L2)<2: break
            a=int(L2[1][:4],16)
    return out
a=int(sys.argv[1],16); n=int(sys.argv[2]) if len(sys.argv)>2 else 30
print("\n".join(lst(a,n)))
