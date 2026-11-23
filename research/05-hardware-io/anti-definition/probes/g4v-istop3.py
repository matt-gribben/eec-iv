import sys; sys.path.insert(0,'.'); from g4vlib import *
CASES={
 "part_novss": BASE(tp=380,maf=300)+pip(2500)+run(30),
 "cold_novss": BASE(ect=700,act=700)+pip(900)+run(30),
 "idle_vss_then_0": BASE()+pip(900)+hz(5,10)+run(15)+hz(5,0)+run(15),
}
for n,c in CASES.items():
    res=go("istop3-"+n,c+[R(0x4EF),R(0x2A),W(0x238)]+[LK]); s=lk(res)
    print(n, reads(res), "C223",s.get(0xC223),"D712",s.get(0xD712))
