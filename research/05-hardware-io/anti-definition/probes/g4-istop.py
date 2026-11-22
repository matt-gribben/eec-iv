import sys,json; sys.path.insert(0,'.'); from g4lib import *
n=sys.argv[1]; v=float(sys.argv[2]); extra=json.loads(sys.argv[3]) if len(sys.argv)>3 else []
Rd=lambda a,k=1:{"cmd":"read","addr":a,"len":k}
cmds=extra+BASE()+pip(900)+hz(5,v)+run(30)+[Rd(0x4EF),Rd(0x336),Rd(0xDC),Rd(0xDA),Rd(0xE0)]+[{"cmd":"lookups"}]
res=go(n,cmds)
for x in res:
    if x.get("cmd")=="read": print(x["addr"],x["bytes"],end=" ")
print()
for x in res:
    if x.get("cmd")=="lookups":
        for t in x.get("tables",[])+x.get("functions",[]):
            if t["last_s"]<29: print(n, t["addr"], "count",t["count"],"last_s",round(t["last_s"],2))
