import sys; sys.path.insert(0,'.'); from g4vlib import *
CASES={
 "vss_0to5": BASE()+pip(900)+hz(5,10)+run(5)+hz(5,0)+run(25),
 "vss_0to8": BASE()+pip(900)+hz(5,10)+run(8)+hz(5,0)+run(22),
 "vss_from8": BASE()+pip(900)+run(5.5)+hz(5,10)+run(24.5),
 "nopip_then": BASE()+pip(0)+run(10)+pip(900)+run(20),
}
for n,c in CASES.items():
    res=go("istop4-"+n,c+[R(0x4EF),R(0x2A),W(0x238)]+[LK]); s=lk(res)
    print(n, reads(res), "C223",s.get(0xC223),"D712",s.get(0xD712))
