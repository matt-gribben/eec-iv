import sys,json; sys.path.insert(0,'.'); from g4lib import *
v=float(sys.argv[1])
Wd=lambda a:{"cmd":"read_word","addr":a}
P=[Wd(0x238),Wd(0x32E),Wd(0x31C),Wd(0xB0),{"cmd":"lookups"}]
cmds=BASE()+pip(900)+hz(5,v)+run(8)+P+ad(maf=400,tp=380)+pip(1500)+run(2)+P
res=go("frz-%g"%v,cmds,False)
for x in res:
    if x.get("cmd")=="read_word": print(x["addr"],x["value"],end=" ")
    if x.get("cmd")=="lookups":
        d={t["addr"]:(t["count"],round(t["last_s"],2)) for t in x["tables"]+x["functions"]}; print(" D478",d.get("0xD478"))
