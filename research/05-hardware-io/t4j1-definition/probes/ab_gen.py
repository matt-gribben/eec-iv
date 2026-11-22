# A/B: poke the rows each representative table was read at (+0x20 per cell) at part load; watch spark word 0x0554.
import json, sys, os
rom=open(sys.argv[1],"rb").read(); d=sys.argv[2]; det=json.load(open(os.path.join(d,"details_union.json")))
L=[json.loads(l) for l in open(os.path.join(d,"probes","part.jsonl"))]
L=[c for c in L if c["cmd"]!="undefined"]
L+=[{"cmd":"snapshot","name":"p"},{"cmd":"run","seconds":1},{"cmd":"read_word","addr":"0x0554","id":"base"}]
for t in ["0xEB9D","0xEE22","0xE174","0xE42E","0xDC5C","0xE9CC","0xDD24","0xE124"]:
    x=det["table "+t]; a=int(t,16); c=x["cols"]; r=int(x["row"] or 0)
    start=a+r*c; n=2*c
    bs=[min(255,v+0x20) for v in rom[start-0x2000:start-0x2000+n]]
    L+=[{"cmd":"restore","name":"p"},{"cmd":"poke_cal","addr":hex(start),"bytes":bs},{"cmd":"run","seconds":1},{"cmd":"read_word","addr":"0x0554","id":t},{"cmd":"undo_edits"}]
L+=[{"cmd":"plant","plant":"engine","id":"engine"}]
with open(os.path.join(d,"probes","ab.jsonl"),"w") as f:
    for c in L: f.write(json.dumps(c)+"\n")
