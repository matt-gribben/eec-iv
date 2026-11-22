import json,sys
W=["0x02DC","0x02DE","0x02E0","0x02E2","0x02E4","0x02E6","0x02E8","0x02EA","0x02F0","0x02F8","0x0312","0x0314","0x031C","0x0329","0x0382","0x0384","0x0386","0x03C8","0x03D0","0x03DA","0x03F6","0x0414","0x0544","0x0548","0x054A"]
mem={};tag=None;rows=[]
for l in open(sys.argv[1]):
    j=json.loads(l)
    if j.get("cmd")!="read": continue
    if j.get("id"): 
        if tag: rows.append((tag,dict(mem)))
        tag=j["id"]; mem={}; continue
    a=int(j["addr"],16)
    for i,x in enumerate(j["bytes"]): mem[a+i]=x
rows.append((tag,dict(mem)))
base={}
print("tag      "+" ".join(w[2:] for w in W))
for t,m in rows:
    v=[m.get(int(w,16),0)|m.get(int(w,16)+1,0)<<8 for w in W]
    print("%-8s "%t+" ".join("%5d"%x for x in v))
