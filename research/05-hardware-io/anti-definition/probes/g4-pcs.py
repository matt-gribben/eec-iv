import sys,json,collections; sys.path.insert(0,'.'); from g4lib import *
v=float(sys.argv[1])
cmds=BASE()+pip(900)+hz(5,v)+run(8)+sum([[{"cmd":"run","instructions":997},{"cmd":"info"}] for i in range(400)],[])
res=go("pcs-%g"%v,cmds,False)
c=collections.Counter(x["pc"] for x in res if x.get("cmd")=="info")
print(v, c.most_common(25))
