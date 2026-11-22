import sys,json; sys.path.insert(0,'.'); from g4lib import *
n=sys.argv[1]; ch=int(sys.argv[2]); v=int(sys.argv[3])
cmds=BASE()+pip(900)+hz(5,10)+run(5)+pip(2500)+hz(5,110)+ad(tp=380,maf=300)+[{"cmd":"set_ad","channel":ch,"counts":v}]+run(15)+[{"cmd":"read","addr":0xDC},{"cmd":"read","addr":0xD8},{"cmd":"read_word","addr":0x118},{"cmd":"read_word","addr":0x98},{"cmd":"lookups"}]
res=go(n,cmds); s=readset(res)
print(n,"hit:",[hex(a) for a in MINE if a in s],[(x["addr"],x.get("value",x.get("bytes"))) for x in res if x.get("cmd") in("read","read_word")])
