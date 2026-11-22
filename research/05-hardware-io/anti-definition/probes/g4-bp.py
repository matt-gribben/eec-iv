import sys,json; sys.path.insert(0,'.'); from g4lib import *
R=lambda a,n=1:{"cmd":"read","addr":a,"len":n}
W=lambda a:{"cmd":"read_word","addr":a}
f=float(sys.argv[1]) if len(sys.argv)>1 else 100
probe=[R(0xDC),R(0xAB),R(0x137),W(0x53C),W(0x53E),R(0x542),R(0x126),W(0x756)]
cmds=BASE(hz2=f)+pip(900)+run(10)+probe+run(0.0137)+probe+run(0.0137)+probe+[{"cmd":"lookups"}]
res=go("bp%g"%f,cmds)
for x in res:
    if x.get("cmd") in("read","read_word"): print(x.get("addr"), x.get("value", x.get("bytes")), end="; ")
    if x.get("cmd")=="read" and x.get("addr")=="0x0126": print()
print({hex(a):c for a,c in readset(res).items() if a in (0xC0D2,0xC2B4)})
