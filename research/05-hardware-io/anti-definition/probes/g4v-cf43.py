import sys; sys.path.insert(0,'.'); from g4vlib import *
THEIR=pip(900)+run(30)+pip(2500)+hz(5,110)+ad(tp=380,maf=300)+run(60)+pip(3000)+ad(tp=150,maf=40)+run(15)+pip(900)+hz(5,0)+ad(tp=180,maf=130)+run(30)
G=[0xC098,0xC0A6,0xC91C,0xCA38,0xD13A,0xD1CA,0xD1E6,0xDA92,0xDA62,0xDA6E,0xC223]
for v in ["00","03","04"]:
    res=go("cf43t-"+v,[pk(0xCF43,v)]+BASE()+THEIR+[LK]); s=lk(res)
    print("their drive cf43",v,{hex(a):s[a] for a in G if a in s})
# my drive with standstill (no VSS) at the start only
MINE=pip(900)+run(30)+[LK]
for v in ["03","04"]:
    res=go("cf43s-"+v,[pk(0xCF43,v)]+BASE()+MINE); s=lk(res)
    print("standstill idle cf43",v,{hex(a):s[a] for a in G if a in s})
