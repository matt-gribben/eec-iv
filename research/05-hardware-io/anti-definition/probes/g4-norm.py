import sys,json; sys.path.insert(0,'.'); from g4lib import *
A=[0xC118,0xC15C,0xC0EA,0xCBE2,0xC140,0xC124,0xCD42,0xD0A6,0xD092,0xD0D4,0xD0B4,0xC0F8,0xD13A,0xD14C,0xC90E,0xC91C,0xCA2A,0xCBEE,0xCC32,0xCC12]
cmds=BASE()+pip(900)+run(3)+[{"cmd":"lookup_details","addr":"0x%X"%a,"kind":"function"} for a in A]
res=go("norm",cmds)
for x in res:
    if x.get("cmd")=="lookup_details":
        t=x.get("text","")
        print(t[:1400]); print("=====")
