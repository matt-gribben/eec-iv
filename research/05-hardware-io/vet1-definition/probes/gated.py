# VET1 (stubs 0x76E0-0x76EB byte, 0x7753-0x775E word, tables 0x7816-0x7828 and spark-block wrappers). Static scan: lookup calls in the code whose return address no run recorded (gated candidates).
import json, sys
rom=open(sys.argv[1],"rb").read(); base=0x2000; end=base+len(rom)
b=lambda a: rom[a-base]
u=json.load(open(sys.argv[2])); seen_ret=set(int(r,16) for e in u for r in e["ret"]); seen_addr=set(int(e["addr"],16) for e in u)
BASES=[0xBE00,0xC0F4,0xC368,0xC9FC,0xCF62,0xD50C,0xD766,0xD7E2]
FSTUB=lambda t: 0x76E0<=t<=0x76EB or 0x7753<=t<=0x775E
TSTUB=lambda t: 0x7810<=t<=0x7828 or t in (0x2646,0x265C,0x265E,0x268A,0x2735)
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
