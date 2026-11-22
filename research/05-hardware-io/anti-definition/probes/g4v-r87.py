import sys; sys.path.insert(0,'.'); from g4vlib import *
DR=pip(900)+hz(5,10)+run(10)+pip(2500)+ad(tp=380,maf=300)+hz(5,200)+run(40)+[R(0x87),R(0x25),R(0x39B)]+[LK]
for n,p in {"stock":[],"d884":[pk(0xD884,"20"),pk(0xD885,"10")]}.items():
    res=go("r87-"+n,p+BASE()+DR); s=lk(res)
    print(n,reads(res),"CA58",s.get(0xCA58),"D802",s.get(0xD802),"C8B2",s.get(0xC8B2))
