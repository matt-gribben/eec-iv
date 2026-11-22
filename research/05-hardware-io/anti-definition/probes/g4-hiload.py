import sys,json; sys.path.insert(0,'.'); from g4lib import *
cmds=BASE()+pip(900)+run(10)+pip(3000)+hz(5,100)+ad(tp=1000,maf=1000)+run(3)+pip(6000)+hz(5,200)+ad(maf=1023)+run(15)+[{"cmd":"read_word","addr":0x31E},{"cmd":"read","addr":0xE2},{"cmd":"lookups"}]
res=go("hiload",cmds); s=readset(res)
print("hiload gated-hit:",[hex(a) for a in MINE if a in s], [ (x["addr"],x.get("value",x.get("bytes"))) for x in res if x.get("cmd") in ("read","read_word")])
