import sys,json; sys.path.insert(0,'.'); from g4lib import *
name=sys.argv[1]; pokes=json.loads(sys.argv[2]); extra=json.loads(sys.argv[3]) if len(sys.argv)>3 else []
P=[{"cmd":"poke_cal","addr":a,"bytes":b} for a,b in pokes]
DRIVE=BASE()+pip(900)+run(30)+pip(2500)+hz(5,110)+ad(tp=380,maf=300)+run(60)+pip(3000)+ad(tp=150,maf=40)+run(15)+pip(900)+hz(5,0)+ad(tp=180,maf=130)+run(30)
res=go(name,P+extra+DRIVE+[{"cmd":"lookups"}])
s=readset(res)
print(name, "gated-hit:", [hex(a) for a in MINE if a in s], "all:",len(s))
