import sys; sys.path.insert(0,'.'); from g4vlib import *
T=[0xCB12,0xCAC2,0xCC52,0xC223,0xD20A,0xD25E]
F=[0xC118,0xC15C,0xC0EA,0xCBE2,0xC140,0xC124,0xCD42,0xD0A6,0xD092,0xD0D4,0xD0B4]
def interp(pts,x,signed):
    # pts are (x,y) descending x
    if signed: x = x-256 if x>127 and not isinstance(x,float) and x<256 else x
    pp=[(p[0]-(256 if signed and p[0]>127 else 0),p[1]) for p in pts]
    for (x1,y1),(x0,y0) in zip(pp,pp[1:]):
        if x0<=x<=x1:
            return y0+(y1-y0)*(x-x0)/(x1-x0) if x1!=x0 else y0
    return None
for name,drv in [("idle",pip(900)+hz(5,10)+run(5)),("part",pip(2500)+hz(5,110)+ad(tp=380,maf=300)+run(20))]:
    cmds=BASE()+pip(900)+hz(5,10)+run(5)+drv+[{"cmd":"lookup_details","addr":"0x%X"%a,"kind":"table"} for a in T]+[{"cmd":"lookup_details","addr":"0x%X"%a,"kind":"function"} for a in F]
    res=go("axes-"+name,cmds)
    print("==",name)
    for x in res:
        if x.get("cmd")=="lookup_details" and x.get("ok"):
            if x["kind"]=="table": print(x["addr"],"row",x["row"],"col",x["col"],"cols",x["cols"])
            else:
                y=interp(x["points"],x["input"],x["x_signed"])
                print(x["addr"],"in",x["input"],"y",y,"y/16",None if y is None else round(y/16,4),"y/256",None if y is None else round(y/256,4))
        elif x.get("cmd")=="lookup_details": print(x)
