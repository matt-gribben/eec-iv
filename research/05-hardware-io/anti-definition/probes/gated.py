# ANTI: adapted from vet1-definition/probes/gated.py. Static scan of lookup calls whose return address no census run recorded.
# Function stubs (4-byte inline argument): byte 0x7768/0x776D/0x7770/0x7773, word 0x77DB/0x77E0/0x77E3/0x77E6 (from stubs.py).
# Table stubs: 0x789E, 0x78A1, 0x78B0 and wrappers 0x2652, 0x2654, 0x263C, 0x2680, 0x9FF3; address from 'ad3w Rx,Rfy,off' before the call.
import json, sys
rom=open(sys.argv[1],"rb").read(); base=0x2000; end=base+len(rom)
b=lambda a: rom[a-base]
u=json.load(open(sys.argv[2])); seen_ret=set(int(r,16) for e in u for r in e["ret"]); seen_addr=set(int(e["addr"],16) for e in u)
BASES=[0xC000,0xC1C4,0xC79E,0xCF34,0xD31E,0xD872,0xDADA,0xDB54]
FSTUB=lambda t: 0x7768<=t<=0x7773 or 0x77DB<=t<=0x77E6
TST={0x789E,0x78A1,0x78B0,0x2652,0x2654,0x263C,0x2680,0x9FF3}
def call_at(q):
    if b(q)==0xEF: return (q+3+(b(q+1)|b(q+2)<<8))&0xFFFF, q+3
    if 0x28<=b(q)<=0x2F:
        off=((b(q)&7)<<8)|b(q+1)
        if off&0x400: off-=0x800
        return (q+2+off)&0xFFFF, q+2
    return None, None
out=[]
for p in range(base, end-6):
    if b(p)!=0xEF: continue
    t=(p+3+(b(p+1)|b(p+2)<<8))&0xFFFF
    if FSTUB(t):
        w=b(p+3)|b(p+4)<<8; a=BASES[w>>13]+(w&0x1FFF); r=p+7
        if r not in seen_ret and a<=0xFFFF: out.append(("function",a,p,r,hex(t),rom[p+3-base:p+7-base].hex()))
for p in range(base, end-5):
    if b(p)==0x45 and b(p+3) in (0xf0,0xf2,0xf4,0xf6,0xf8,0xfa,0xfc,0xfe):
        a=BASES[(b(p+3)-0xf0)//2]+(b(p+1)|b(p+2)<<8)
        for q in range(p+5, min(p+26,end-3)):
            t,r=call_at(q)
            if t in TST:
                if r not in seen_ret: out.append(("table",a,q,r,hex(t),"ad3w@"+hex(p)))
                break
for o in sorted(set(out), key=lambda o:o[2]):
    print(o[0], hex(o[1]), "call@"+hex(o[2]), "ret@"+hex(o[3]), o[4], o[5], "ADDR-SEEN" if o[1] in seen_addr else "")
