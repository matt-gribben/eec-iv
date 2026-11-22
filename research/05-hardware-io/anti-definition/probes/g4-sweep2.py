import sys; sys.path.insert(0,'.'); from g4lib import *
n=sys.argv[1]
L=[{"cmd":"lookups"},{"cmd":"undefined","details":True}]
C={
 "idle600": BASE()+pip(900)+run(300)+L,
 "cruise": BASE()+pip(900)+run(10)+pip(2500)+hz(5,110)+ad(tp=380,maf=300)+run(120)+L,
 "decel": BASE()+pip(900)+run(10)+pip(4000)+hz(5,150)+ad(tp=500,maf=500)+run(10)+pip(3000)+ad(tp=150,maf=40)+run(20)+pip(1500)+hz(5,40)+run(10)+pip(900)+hz(5,0)+run(20)+L,
 "ego": BASE()+pip(900)+run(10)+pip(2500)+hz(5,110)+ad(tp=380,maf=300)+sum([run(0.5)+ad(ego=e) for e in [100,800]*40],[])+L,
}
go(n,C[n])
