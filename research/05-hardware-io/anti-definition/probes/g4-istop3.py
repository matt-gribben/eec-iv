import sys,json,collections; sys.path.insert(0,'.'); from g4lib import *
v=float(sys.argv[1]); extra=json.loads(sys.argv[2]) if len(sys.argv)>2 else []
cmds=extra+BASE()+pip(900)+hz(5,v)+run(12)+[{"cmd":"outputs","last":6000},{"cmd":"read","addr":0x4EF},{"cmd":"read","addr":0xDA},{"cmd":"read","addr":0xDF},{"cmd":"read","addr":0x24},{"cmd":"read","addr":0x28}]
res=go("istop3-%g"%v,cmds)
for x in res:
    if x.get("cmd")=="outputs":
        for lo,hi in [(3,5),(5,6.3),(6.5,8),(10,12)]:
            c=collections.Counter("0x%02x"%h["cmd"] for h in x["hso_commands"] if lo<=h["t"]<hi)
            print(v,(lo,hi),dict(sorted(c.items())))
    if x.get("cmd")=="read": print(x["addr"],x["bytes"],end=" ")
print()
