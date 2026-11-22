# VET1: writes census.tsv from union.json + details_union.json + probes/gated.tsv; batches by calling-code cluster (INFERENCE).
import json, sys, os, collections
d=sys.argv[1]; u=json.load(open(os.path.join(d,"union.json"))); det=json.load(open(os.path.join(d,"details_union.json")))
BASES=[(0xBE00,"Rf0"),(0xC0F4,"Rf2"),(0xC368,"Rf4"),(0xC9FC,"Rf6"),(0xCF62,"Rf8"),(0xD50C,"Rfa"),(0xD766,"Rfc"),(0xD7E2,"Rfe")]
def region(a):
    r=None
    for b,n in BASES:
        if a>=b: r=f"{n}+0x{a-b:X}"
    return r
FUEL_OVR={"0xC724","0xC028","0xC744","0xC144"}
def batch(r0, a=None):
    if a in FUEL_OVR: return "fuel-and-transient"
    if 0x2300<=r0<0x3200: return "spark-and-ignition"
    if 0x7900<=r0<0x7A30 or 0x7E00<=r0<0x9100 or 0xB800<=r0<0xB880: return "fuel-and-transient"
    return "idle-air-and-other"
SPARK="INFERENCE: spark block 0x2300-0x2940: Rbc is stored at 0x2303 and added to the spark word at 0x65B8; stores RAM 0x0500-0x053B"
H={
 "0xC0E0":"FACT: thermistor curve shared by ECT (ad8) and ACT (ad9), A9L's bytes (edis-native/VET1.md s5)",
 "0xC892":"FACT: injector dead time vs VPWR byte 0x0329 (inline 0x452A at 0x80DF; edis-native/VET1.md s5); injector slope/size not traced yet",
 "0xC1A4":"INFERENCE: 10x10 table read at three sites (0x79F0, 0x7A65, 0x7F04), row/col from R22/R20; stores 0x0544/0x054A",
 "0xC144":"INFERENCE: word curve shared by 0x3619 and the fuel code 0x7AEC/0x7E34/0x7F25",
 "0xCD16":"INFERENCE: shared by the spark block (0x2557) and 0xA2C7",
 "0xCD02":"INFERENCE: shared by the spark block (0x2565) and 0xA2D8",
 "0xC724":"INFERENCE: shared by 0x3136 and 0x8D8D (batched with its 0x8D8D neighbours)",
 "0xC028":"INFERENCE: shared by 0x3140 and 0x8D97",
 "0xC744":"INFERENCE: shared by 0x314E and 0x8E09; consecutive with 0xC764/0xC784 (4-col tables)",
 "0xCB36":"INFERENCE: WOT-only read: power enrichment / WOT term",
 "0xC594":"INFERENCE: WOT-only read: power enrichment / WOT term",
 "0xD3B4":"INFERENCE: cold-only read in the spark block: cold spark term",
 "0xC5FA":"INFERENCE: cold-only read (once)",
 "0xCDEA":"INFERENCE: koeo/crank/cold only",
 "0xCE6E":"INFERENCE: crank-mode partner of 0xCE98 (koeo/crank/cold vs run), 0xA2E9",
 "0xCDBC":"INFERENCE: crank-mode partner of 0xCDAA, 0xA2F0",
 "0xCE98":"INFERENCE: run-mode partner of 0xCE6E, 0xA2FA",
 "0xCDAA":"INFERENCE: run-mode partner of 0xCDBC, 0xA301",
 "0xCBE6":"INFERENCE: alternate of 0xCB96 at the same call 0x9763, read off idle (part/wot/decel)",
 "0xCC86":"INFERENCE: alternate of 0xCC36 at the same call 0x9788, read off idle (part/wot/decel)",
 "0xD08A":"INFERENCE: alternate of the 0xB835 tables, read in part/decel",
 "0xBEA8":"INFERENCE: input Ra6, stores [R6c+0xAE] = 0x022E beside the spark word 0x023C; gated by [Rfa+6] bit 0 (0x9AAC); a spark modifier, not traced",
}
rows=[]
for e in u:
    a=int(e["addr"],16); r0=int(e["ret"][0],16); k=e["kind"]; dt=det.get(f'{k} {e["addr"]}',{})
    if k=="table": dims=f'{e["cols"]} cols x >={e["rows"]} rows seen, byte'
    else: dims=("word" if e.get("word") else "byte")+" pairs"+(" x signed" if e.get("x_signed") else "")+(" y signed" if e.get("y_signed") else "")
    stub=",".join(sorted(set(str(c.get("target")) for c in dt.get("calls",[]) if c.get("target"))))
    stores=",".join(sorted(set(s["addr"] for c in dt.get("calls",[]) for s in c.get("stores",[]))))[:60]
    h=H.get(e["addr"],""); cs=set(e["conds"])
    if not h:
        if 0x2300<=r0<0x2950: h=SPARK
        elif 0x8F00<=r0<0x9040: h="INFERENCE: read only koeo/crank/cold: cranking fuel (0x8FC4-0x9039; stores 0x0372)"
        elif 0xB830<=r0<0xB880: h="FACT: the 0xB835-0xB87C loop stores the result via [R40++] (0x0706), read back at 0x9505 and 0x9547 by the 0x94B8 routine; role not traced yet"
        elif 0xA490<=r0<0xA530: h="INFERENCE: read only off idle (part/wot/decel)"
        elif cs=={"idle","part","decel"}: h="INFERENCE: not read at WOT (idle/part/decel)"
    rows.append([e["addr"],k,dims,"","y",",".join(e["conds"]),",".join(e["ret"]),stub,region(a) or "",str(e["count"]),stores,h,batch(r0,e["addr"]),""])
rows.sort(key=lambda r:(r[12],int(r[6].split(",")[0],16)))
seen={int(e["addr"],16) for e in u}; g=collections.OrderedDict()
for l in open(os.path.join(d,"probes","gated.tsv")):
    f=l.split()
    if not f or "ADDR-SEEN" in l: continue
    a=int(f[1],16); g.setdefault((f[0],a),[]).append(f[2].split("@")[1])
for (k,a),cs in g.items():
    rows.append([f"0x{a:X}",k,"","","n","","","",region(a) or "","","","call sites "+",".join(cs),"gated","gated: not read by any census run (static scan, lower bound); gate not traced"])
rows.append(["0xBE22","function","word pairs","","y(not hooked)","","0x830C (inline search)","","Rf0+0x22","","","FACT: MAF transfer curve (edis-native/VET1.md s5); read by an inline search at 0x830C, not a hooked stub, so 'undefined' never lists it; units and the airflow bound not traced yet","fuel-and-transient","not recorded by the lookup hooks"])
hdr=["address","kind","dims","entry","read","conditions","returns","lookup_stub","region","count","stores_after","hint","batch","undefined_reason"]
with open(os.path.join(d,"census.tsv"),"w") as f:
    f.write("\t".join(hdr)+"\n")
    for r in rows: f.write("\t".join(r)+"\n")
print(collections.Counter((r[4],r[12]) for r in rows), len(rows))
