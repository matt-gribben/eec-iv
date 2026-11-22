import sys,copy; sys.path.insert(0,sys.argv[1]); from v3_mk import *
V=sys.argv[1]
def rd(tag,addrs,words=True):
    out=[]
    for a in addrs:
        out.append({"cmd":"read_word" if words else "read","addr":a,"id":f"{tag}:{a}"})
    return out
# HSO9: base, D35F=1, D35F=1 + 0xD3AE Y=200 (expect width 252)
L=list(PRE)
L+=[{"cmd":"run","seconds":1}]+rd("h0",["0x0312","0x0314"])
L+=[{"cmd":"poke_cal","addr":"0xD35F","bytes":[1]},{"cmd":"run","seconds":2}]+rd("h1",["0x0312","0x0314"])+[{"cmd":"outputs","last":150,"id":"h1:out"}]
L+=[{"cmd":"poke_cal","addr":"0xD3B0","bytes":le(200)},{"cmd":"poke_cal","addr":"0xD3B4","bytes":le(200)},{"cmd":"poke_cal","addr":"0xD3B8","bytes":le(200)},{"cmd":"run","seconds":2}]+rd("h2",["0x0312","0x0314"])+[{"cmd":"outputs","last":150,"id":"h2:out"}]
w(V+"/g3v-hso9.jsonl",L)
# Re2.7 direction at part: read 0x031E, Re2, Rdb, R69; C92A Y=0 -> expect Re2.7 set; then Y back flat 62259
L=list(PRE)
L+=[{"cmd":"run","seconds":1}]+rd("r0",["0x031E","0x031C"])+rd("r0",["0x00E2","0x00DB","0x0069","0x0140"],False)
ys=[]
for k in range(3): ys.append({"cmd":"poke_cal","addr":hex(0xC92A+2+4*k),"bytes":le(0)})
L+=ys+[{"cmd":"run","seconds":0.3}]+rd("r1",["0x00E2","0x00DB","0x0069","0x0140"],False)
L+=[{"cmd":"run","seconds":3}]+rd("r2",["0x00E2","0x00DB","0x0069","0x0140"],False)+rd("r2",["0x032E","0x04C6"])
L+=[{"cmd":"undo_edits","last":3}]
# Y just above 0x031E -> expect clear; Y just below -> set
w(V+"/g3v-re27.jsonl",L)
# C9D2 at WOT, Y=64 (0.5)
W=copy.deepcopy(PRE)
for l in W:
    if l.get("cmd")=="set_pip_rpm" and l["rpm"]==2500: l["rpm"]=4500
    if l.get("cmd")=="set_ad" and l["channel"]==7 and l["counts"]==380: l["counts"]=920
    if l.get("cmd")=="set_ad" and l["channel"]==6 and l["counts"]==300: l["counts"]=850
L=W+[{"cmd":"run","seconds":2}]+rd("w0",["0x032E","0x0330","0x04EA"])+rd("w0",["0x00CE"],False)
L+=[{"cmd":"poke_cal","addr":"0xC9D4","bytes":le(64)},{"cmd":"poke_cal","addr":"0xC9D8","bytes":le(64)},{"cmd":"run","seconds":2}]+rd("w1",["0x032E","0x0330","0x04EA"])
L+=[{"cmd":"undo_edits","last":2},{"cmd":"restore","name":"p"},{"cmd":"run","seconds":2}]+rd("w2",["0x032E","0x04EA"])
w(V+"/g3v-c9d2.jsonl",L)
# EGO: toggle ad11 700/500 every 0.5 s for 12 s
L=list(PRE)
for i in range(24):
    L+=[{"cmd":"set_ad","channel":11,"counts":700 if i%2==0 else 500},{"cmd":"run","seconds":0.5}]
L+=rd("e1",["0x03C2","0x04B0","0x04B2","0x0114"])
L+=[{"cmd":"set_pip_rpm","rpm":5000,"pips_per_rev":2}]
for i in range(24):
    L+=[{"cmd":"set_ad","channel":11,"counts":700 if i%2==0 else 500},{"cmd":"run","seconds":0.5}]
L+=rd("e2",["0x03C2","0x04B0","0x04B2"])
w(V+"/g3v-ego.jsonl",L)
# CD5A: crank 200 rpm 3 s then 290 rpm 1 s; Y=32 (half) vs base; then same poke at part 2500
C=[{"cmd":"reset"}]+PRE[:8]+[{"cmd":"set_pip_rpm","rpm":200,"pips_per_rev":2},{"cmd":"run","seconds":3},{"cmd":"set_pip_rpm","rpm":290,"pips_per_rev":2},{"cmd":"run","seconds":1}]
L=C+rd("c0",["0x04EA","0x04EC"])+rd("c0",["0x00DA"],False)
pk={"cmd":"poke_cal","addr":"0xCD5A","bytes":[127,32,60,32,45,32,30,32,0,32,246,32,128,32]}
L+=[{"cmd":"reset"},pk]+C[1:]+rd("c1",["0x04EA","0x04EC"])+rd("c1",["0x00DA"],False)+[{"cmd":"undo_edits","last":1}]
L+=PRE[8:]+[{"cmd":"run","seconds":1}]+rd("c2",["0x04EA"])+rd("c2",["0x00DA"],False)+[pk,{"cmd":"run","seconds":2}]+rd("c3",["0x04EA"])
w(V+"/g3v-cd5a.jsonl",L)
