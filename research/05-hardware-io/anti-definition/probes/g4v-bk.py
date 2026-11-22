import json
res=[json.loads(l) for l in open('g4v-axes-part.out') if l.startswith('{')]
# scale: how the stub index is formed from Y
SC={0xC118:16,0xC15C:256,0xC0EA:16,0xCBE2:16,0xC140:256,0xC124:256,0xCD42:16,0xD0A6:16,0xD092:256,0xD0D4:256,0xD0B4:256}
N={0xC118:10,0xC15C:8,0xC0EA:8,0xCBE2:10,0xC140:8,0xC124:10,0xCD42:8,0xD0A6:7,0xD092:6,0xD0D4:10,0xD0B4:6}
for x in res:
    if x.get("cmd")!="lookup_details" or x["kind"]!="function": continue
    a=int(x["addr"],16); s=x["x_signed"]; w=x["word"]
    pts=[((p[0]-(256 if (s and not w and p[0]>127) else 0) - (65536 if (s and w and p[0]>32767) else 0)), p[1]) for p in x["points"]]
    pts=sorted(pts)
    bk=[]
    for i in range(N[a]):
        t=i*SC[a]
        v=None
        for (x0,y0),(x1,y1) in zip(pts,pts[1:]):
            if min(y0,y1)<=t<=max(y0,y1) and y1!=y0:
                v=x0+(x1-x0)*(t-y0)/(y1-y0); break
        bk.append(None if v is None else round(v))
    print(hex(a),"pts",x["points"],"\n   bk",bk)
