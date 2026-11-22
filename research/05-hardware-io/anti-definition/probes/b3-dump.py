# ANTI batch 3: ROM pairs/cells + call-site listing per row
import json,sys,re
S=sys.argv[1]; rom=open("research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin","rb").read()
B=lambda a: rom[a-0x2000]
W=lambda a: B(a)|B(a+1)<<8
det=json.load(open(S+"/details_union.json")); inp=json.load(open(S+"/inputs.json"))
rows=[l.rstrip("\n").split("\t") for l in open(S+"/census.tsv")][1:]
rows=[r for r in rows if r[12]=="idle-boost-and-other"]
dis=[l.rstrip() for l in open(S+"/dis.txt")]
idx={l.split(":")[0]:i for i,l in enumerate(dis) if re.match(r"^[0-9a-f]{4}:",l)}
def s8(v): return v-256 if v>127 else v
def s16(v): return v-65536 if v>32767 else v
for r in rows:
    a=int(r[0],16); k=r[1]; dims=r[2]; e=det.get(f"{k} {r[0]}",{})
    print("=====",r[0],k,dims,"ret",r[6],"in",inp.get(r[0]),"cnt",r[9],"stores",r[10])
    if k=="function":
        wd="word" in dims; xs="x signed" in dims; ys="y signed" in dims
        p=[];x=a
        for i in range(24):
            if wd: xv,yv=W(x),W(x+2); x+=4; xv=s16(xv) if xs else xv; yv=s16(yv) if ys else yv
            else: xv,yv=B(x),B(x+1); x+=2; xv=s8(xv) if xs else xv; yv=s8(yv) if ys else yv
            p.append((xv,yv))
            if xv==(-32768 if wd else -128) or (xv==0 and not xs) : break
        print("pairs",p)
    else:
        print("cells seen", e.get("cells"), "cols",e.get("cols"),"rows_seen",e.get("rows_seen"))
    for ret in r[6].split(","):
        i=idx.get(ret[2:].lower())
        if i is None: continue
        print("\n".join(dis[i-14:i+14])); print("--")
