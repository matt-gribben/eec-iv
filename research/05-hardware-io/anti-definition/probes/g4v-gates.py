import sys; sys.path.insert(0,'.'); from g4vlib import *
DRIVE=pip(900)+hz(5,10)+run(20)+pip(2500)+hz(5,110)+ad(tp=380,maf=300)+run(60)+pip(3000)+ad(tp=150,maf=40)+run(15)+pip(900)+hz(5,10)+ad(tp=180,maf=130)+run(30)
G=[0xC098,0xC0A6,0xC91C,0xCA38,0xD13A,0xD1CA,0xD1E6,0xDA92,0xDA62,0xDA6E,0xC0D2,0xD076,0xCD96,0xCA58]
CASES={
 "c4d8_base100": ([],BASE(hz2=100)+pip(900)+hz(5,10)+run(15)),
 "c4d8_0_100": ([pk(0xC4D8,"00")],BASE(hz2=100)+pip(900)+hz(5,10)+run(15)),
 "c4d8_0_140": ([pk(0xC4D8,"00")],BASE(hz2=140)+pip(900)+hz(5,10)+run(15)),
 "cf43_0": ([],BASE()+DRIVE),
 "cf43_3": ([pk(0xCF43,"03")],BASE()+DRIVE),
 "cf43_4": ([pk(0xCF43,"04")],BASE()+DRIVE),
 "cf43_5": ([pk(0xCF43,"05")],BASE()+DRIVE),
 "tp1023": ([],BASE()+pip(900)+hz(5,10)+run(5)+pip(2500)+hz(5,110)+ad(tp=1023,maf=300)+run(20)),
 "tp0": ([],BASE()+pip(900)+hz(5,10)+run(5)+pip(2500)+hz(5,110)+ad(tp=0,maf=300)+run(20)),
 "tp_ok": ([],BASE()+pip(900)+hz(5,10)+run(5)+pip(2500)+hz(5,110)+ad(tp=380,maf=300)+run(20)),
}
for n,(p,c) in CASES.items():
    res=go("gates-"+n,p+c+[R(0x126),W(0x756),R(0xDC),W(0xA2),W(0x98),W(0x118)]+[LK,{"cmd":"lookup_details","addr":"0xD076","kind":"function"}]); s=lk(res)
    d=[x for x in res if x.get("cmd")=="lookup_details" and x.get("ok")]
    extra=("D076 in",d[0]["input"],"pts",d[0]["points"]) if d else ""
    print(n, reads(res), "gated:",[hex(a) for a in G if a in s], extra)
