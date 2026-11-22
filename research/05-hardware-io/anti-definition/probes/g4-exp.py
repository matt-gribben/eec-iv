import sys,json; sys.path.insert(0,'.'); from g4lib import *
R=lambda a,n=1:{"cmd":"read","addr":a,"len":n}
Wd=lambda a:{"cmd":"read_word","addr":a}
pk=lambda a,b:{"cmd":"poke_cal","addr":a,"bytes":b}
L=[{"cmd":"lookups"}]
n=sys.argv[1]
WOT=pip(2500)+hz(5,80)+ad(tp=920,maf=450)+run(2)+pip(4500)+hz(5,150)+ad(maf=850)+run(20)
E={
 "c4d8_100": [pk(0xC4D8,"00")]+BASE(hz2=100)+pip(900)+run(15)+[R(0x126),Wd(0x756)]+L,
 "c4d8_140": [pk(0xC4D8,"00")]+BASE(hz2=140)+pip(900)+run(15)+[R(0x126),Wd(0x756)]+L,
 "c4d8_60":  [pk(0xC4D8,"00")]+BASE(hz2=60)+pip(900)+run(15)+[R(0x126),Wd(0x756)]+L,
 "re3": [pk(0xC7CE,"7f"),pk(0xC7CF,"80")]+BASE()+pip(900)+run(10)+WOT+[R(0xE3),Wd(0x31E),R(0x139),R(0xE9),R(0xCE)]+L,
 "wotplain": BASE()+pip(900)+run(10)+WOT+[R(0xE3),Wd(0x31E),R(0x139),R(0xE9),R(0xCE)]+L,
 "crank": BASE()+pip(200)+run(30)+[R(0xDC),Wd(0x98)]+L,
 "crankcold": BASE(ect=950,act=950)+pip(150)+run(30)+[R(0xDC),Wd(0x98)]+L,
 "vss": BASE()+pip(900)+run(10)+pip(2500)+ad(tp=380,maf=300)+sum([hz(5,f)+run(8)+[R(0x87),R(0x39B),R(0x25)] for f in [20,40,60,200,300,400]],[])+pip(1500)+sum([hz(5,f)+run(8)+[R(0x87),R(0x39B)] for f in [20,200,400]],[])+L,
}
res=go(n,E[n]); s=readset(res)
print(n,"gated-hit:",[hex(a) for a in MINE if a in s])
for x in res:
    if x.get("cmd") in("read","read_word"): print(" ",x.get("addr"), x.get("value", x.get("bytes")), end="")
print()
