import sys,json; sys.path.insert(0,'.'); from g4lib import *
cmds=BASE()+pip(900)+run(6)+[{"cmd":"lookups"}]+run(4)+[{"cmd":"lookups"},{"cmd":"info"}]
res=go("lk",cmds,False)
for x in res:
    if x.get("cmd")=="lookups":
        d={t["addr"]:(t["count"],round(t["last_s"],2)) for t in x["tables"]+x["functions"]}
        print({k:d[k] for k in ["0xD478","0xC118","0xCB12","0xD9C6"] if k in d})
    if x.get("cmd")=="info": print(x.get("time_s"), x.get("instructions"), x.get("states"))
