# Static scan: lookup calls in the code whose return address no run recorded (gated candidates).
import json, sys
rom=open(sys.argv[1],"rb").read(); base=0x2000; end=base+len(rom)
b=lambda a: rom[a-base]
u=json.load(open(sys.argv[2])); seen_ret=set(int(r,16) for e in u for r in e["ret"]); seen_addr=set(int(e["addr"],16) for e in u)
BASES=[0xD992,0xDBBA,0xDD88,0xE6E6,0xEA42,0xEF44,0xF1DA,0xFD2C]
FSTUB=lambda t: 0x74A0<=t<0x74DB or 0x7520<=t<0x7551
TSTUB=lambda t: 0x75E0<=t<=0x7600 or 0x2760<=t<0x27C0 or t in (0x8EE5,0x8ED0)
out=[]
for p in range(base, end-6):
    if b(p)!=0xEF: continue
    t=(p+3+(b(p+1)|b(p+2)<<8))&0xFFFF
    if FSTUB(t):
        w=b(p+3)|b(p+4)<<8; a=BASES[w>>13]+(w&0x1FFF); r=p+7
        if r not in seen_ret and a<=0xFFFF: out.append(("function",a,p,r,hex(t),rom[p+3-base:p+7-base].hex()))
for p in range(base, end-5):
    if b(p)==0x45 and b(p+4)==0x38 and b(p+3) in (0xf0,0xf2,0xf4,0xf6,0xf8,0xfa,0xfc,0xfe):
        a=BASES[(b(p+3)-0xf0)//2]+(b(p+1)|b(p+2)<<8)
        for q in range(p+5, min(p+26,end-3)):
            if b(q)==0xEF:
                t=(q+3+(b(q+1)|b(q+2)<<8))&0xFFFF
                if TSTUB(t):
                    if q+3 not in seen_ret: out.append(("table",a,q,q+3,hex(t),"ad3w@"+hex(p)))
                    break
for o in sorted(set(out), key=lambda o:o[2]):
    print(o[0], hex(o[1]), "call@"+hex(o[2]), "ret@"+hex(o[3]), o[4], o[5], "ADDR-SEEN" if o[1] in seen_addr else "")
