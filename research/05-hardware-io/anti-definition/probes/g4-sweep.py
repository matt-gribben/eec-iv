import sys; sys.path.insert(0,'.'); from g4lib import *
L=[{"cmd":"lookups"}]
C={
 "idle600": BASE()+pip(900)+run(300)+L,
 "cruise": BASE()+pip(900)+run(10)+pip(2500)+hz(5,110)+ad(tp=380,maf=300)+run(120)+L,
 "cid": BASE()+pip(900)+hz(6,7.5)+run(10)+pip(2500)+hz(6,2500/120)+hz(5,110)+ad(tp=380,maf=300)+run(30)+L,
 "hot": BASE(ect=20,act=60)+pip(900)+run(30)+pip(2500)+hz(5,110)+ad(tp=380,maf=300)+run(30)+L,
 "cold": BASE(ect=950,act=950)+pip(200)+run(3)+pip(1200)+run(60)+L,
 "lowv": BASE(vpwr=250)+pip(900)+run(20)+pip(2500)+hz(5,110)+ad(tp=380,maf=300)+run(20)+L,
 "boost": BASE(hz2=200)+pip(900)+run(10)+pip(4500)+hz(5,150)+ad(tp=920,maf=850)+run(30)+L,
 "ego": BASE()+pip(900)+run(10)+pip(2500)+hz(5,110)+ad(tp=380,maf=300)+sum([run(0.5)+ad(ego=e) for e in [100,800]*40],[])+L,
 "decel": BASE()+pip(900)+run(10)+pip(4000)+hz(5,150)+ad(tp=500,maf=500)+run(10)+pip(3000)+ad(tp=150,maf=40)+run(20)+pip(1500)+hz(5,40)+run(10)+pip(900)+hz(5,0)+run(20)+L,
}
allr={}
for n,c in C.items():
    s=readset(go(n,c,False))
    hit=[hex(a) for a in MINE if a in s]
    print(n, len(s), "gated-hit:", hit)
    for a in MINE:
        if a in s: allr.setdefault(a,[]).append(n)
print("still unread:", [hex(a) for a in MINE if a not in allr])
