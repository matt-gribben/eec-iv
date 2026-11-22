# Writes census.tsv from union.json + details_union.json; batches by calling-code cluster (INFERENCE).
import json, sys, os
d=sys.argv[1]; u=json.load(open(os.path.join(d,"union.json"))); det=json.load(open(os.path.join(d,"details_union.json")))
BASES=[(0xD992,"Rf0"),(0xDBBA,"Rf2"),(0xDD88,"Rf4"),(0xE6E6,"Rf6"),(0xEA42,"Rf8"),(0xEF44,"Rfa"),(0xF1DA,"Rfc"),(0xFD2C,"Rfe")]
def region(a):
    r=None
    for b,n in BASES:
        if a>=b: r=f"{n}+0x{a-b:X}"
    return r
def batch(r0):
    if 0x2400<=r0<0x2830 or 0x7690<=r0<0x7710 or 0xD200<=r0<0xD300: return "spark-and-ignition"
    if 0x7A00<=r0<0x9000: return "fuel-and-transient"
    return "idle-air-and-other"
H={
 "0xDBA6":"FACT: thermistor curve shared by ECT (ad8) and ACT (ad9) (CZAW0.md s5; returns 0x7775/0x77AA)",
 "0xE548":"FACT: injector dead time vs VPWR byte 0x032E (CZAW0.md s5; inline 0x47C0 at 0x7C07)",
 "0xF140":"INFERENCE: in the cranking/underspeed gate code 0x7690-0x7705 that sets Re1.2 (fixed 10 deg) and Re1.7 (CZAW0.md s1)",
 "0xF158":"INFERENCE: as 0xF140, same gate code",
 "0xE916":"INFERENCE: decel-only read; closed-throttle decel term",
 "0xEF20":"INFERENCE: Rfa word curve shared by the spark block (0x281D) and 0xCE63",
 "0xE886":"INFERENCE: shared by spark block (0x2682) and 0xA20F (idle/air block)",
 "0xE872":"INFERENCE: shared by spark block (0x2690) and 0xA220 (idle/air block)",
 "0xDC5C":"INFERENCE: 10x10 main table, row and column from the scaled RPM/load registers R22/R20; three call sites; stores 0x0352/0x0350",
 "0xDEC2":"INFERENCE: read only at key-on and crank/cold start (koeo, crank, cold)",
 "0xE01A":"INFERENCE: read in koeo/crank/idle/cold but not part/wot/decel: closed-throttle or low-speed fuel term",
 "0xE9CC":"INFERENCE: 2-D table in the Rf6 block, alternate table 0xE9F6/Rf6+0x2E6 chosen by R3e.1 at 0xA22B",
}
rows=[]
for e in u:
    a=int(e["addr"],16); r0=int(e["ret"][0],16); k=e["kind"]; x=e.get("extra",{}); dt=det.get(f'{k} {e["addr"]}',{})
    if k=="table": dims=f'{e["cols"]} cols x >={e["rows"]} rows seen, byte'
    else: dims=("word" if x.get("word") else "byte")+" pairs"+(" x signed" if x.get("x_signed") else "")+(" y signed" if x.get("y_signed") else "")
    stub=",".join(sorted(set(str(c.get("target")) for c in dt.get("calls",[]) if c.get("target"))))
    stores=",".join(sorted(set(s["addr"] for c in dt.get("calls",[]) for s in c.get("stores",[]))))[:60]
    h=H.get(e["addr"],"")
    if not h:
        if 0x2400<=r0<0x2830: h="INFERENCE: spark computation block 0x2482-0x281D (Rf8 spark calibration block; stores 0x0548-0x0588 beside spark word 0x0554)"
        elif 0xD200<=r0<0xD300: h="INFERENCE: run-mode/RPM gate code that clears Re1.2 against Raa (0xD1CF-0xD1E4)"
        elif 0x8F00<=r0<0x8FB0: h="INFERENCE: read only koeo/crank/cold: cranking fuel"
        elif set(e["conds"])=={"wot"}: h="INFERENCE: WOT-only read: power enrichment / WOT term"
        elif set(e["conds"])=={"part"}: h="INFERENCE: part-load-only read"
    rows.append([e["addr"],k,dims,"n","y",",".join(e["conds"]),",".join(e["ret"]),stub,region(a) or "",str(e["count"]),stores,h,batch(r0)])
rows.sort(key=lambda r:(r[12],int(r[6].split(",")[0],16)))
hdr=["address","kind","dims","ledger","read","conditions","returns","lookup_stub","region","count","stores_after","hint","batch"]
with open(os.path.join(d,"census.tsv"),"w") as f:
    f.write("\t".join(hdr)+"\n")
    for r in rows: f.write("\t".join(r)+"\n")
import collections; print(collections.Counter(r[12] for r in rows), len(rows))
