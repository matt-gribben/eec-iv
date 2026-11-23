# ANTI: writes census.tsv from union.json + details_union.json + inputs.json + probes/gated.tsv (adapted from vet1-definition/probes/census.py).
# Batches by calling-code cluster (INFERENCE). Inputs of the function lookups from their inline argument (probes/inl.py) and named from probes/vars.py runs.
import json, sys, os, collections
d=sys.argv[1]; u=json.load(open(os.path.join(d,"union.json"))); det=json.load(open(os.path.join(d,"details_union.json"))); inp=json.load(open(os.path.join(d,"inputs.json")))
BASES=[(0xC000,"Rf0"),(0xC1C4,"Rf2"),(0xC79E,"Rf4"),(0xCF34,"Rf6"),(0xD31E,"Rf8"),(0xD872,"Rfa"),(0xDADA,"Rfc"),(0xDB54,"Rfe")]
def region(a):
    r=None
    for b,n in BASES:
        if a>=b: r=f"{n}+0x{a-b:X}"
    return r
# FACT (probes/vars.py runs, reads of 2 bytes): Ra4 word = RPM x 4; 0xA6 and 0xA7 follow ad8 (ECT); 0xA8 follows ad9 (ACT); 0x031C/0x031D follow ad6 and RPM (load);
# 0x0098 follows ad6 (airflow); 0x0090 follows ad7 (TP, weakly); 0x0336/0x0337 follow ad2 (VPWR); 0x0757 = 239 in every run (BP, INFERENCE: VET1's BP byte, HSI2 period).
IN={"0x00A4":"RPM (Ra4 = RPM x 4, FACT run)","0x00A6":"ECT (0x00A6 follows ad8, FACT run)","0x00A7":"ECT-side byte 0x00A7 (follows ad8 like 0x00A6, FACT run; how it differs from 0x00A6 not traced)",
    "0x031C":"load (0x031C follows MAF ad6 and RPM, FACT run)","0x031D":"load high byte 0x031D","0x0098":"airflow (0x0098 follows ad6, FACT run)",
    "0x0090":"TP (0x0090 follows ad7, FACT run)","0x0336":"word 0x0336 (high byte 0x0337 = VPWR, FACT run)","0x0337":"VPWR byte 0x0337 (FACT, GHAJ0-ANTI.md s6)",
    "0x0757":"0x0757 (239 in all runs; BP, INFERENCE: HSI2 is the BP sensor)","0x00A8":"ACT (0x00A8 follows ad9, FACT run)"}
def batch(r0):
    if 0x2300<=r0<0x2A00: return "spark-and-ignition"
    if 0x30E0<=r0<0x3100: return "spark-and-ignition"
    if 0x3500<=r0<0x3600 or 0x6C00<=r0<0x6D00 or 0x7900<=r0<0x9110 or 0x98F0<=r0<0x9990: return "fuel-and-transient"
    return "idle-boost-and-other"
H={
 "0xC020":"",
 "0xC1B0":"FACT: thermistor curve shared by ECT (ad8) and ACT (ad9), A9L's bytes (edis-native/GHAJ0-ANTI.md s6)",
 "0xCD6C":"FACT: injector dead time vs VPWR byte 0x0337 (inline 0x45CE at 0x889F, x 0x0D06 at 0x88AF; GHAJ0-ANTI.md s6)",
 "0xC314":"INFERENCE: 10x10 table read at three sites (0x81F7, 0x826C, 0x867B), row/col from R22/R20 (VET1's 0xC1A4 shape); stores 0x0544/0x054A",
 "0xC6BC":"INFERENCE: WOT-only read (0x7CB7), 11 cols; gated by R24.0, default 0x4000 (1.0) when the gate is off (0x7C9E); stores [R6c+6a] = 0x02EA: WOT / boost fuel multiplier",
 "0xC9D2":"INFERENCE: WOT-only read (0x961C), vs RPM; gated by Rce.0 and [Rf4+46] against [R70+76] (0x9608-0x9613)",
 "0xD854":"INFERENCE: cold-only read in the spark block (0x2905): cold spark term; stores 0x0500",
 "0xD25E":"FACT: stores Rb0 (0x00B0) after 0xB063. INFERENCE: Rb0 is the duty word of the 40 Hz HSO 6 PWM (0x46FA-0x470D sets Rb0 = 0x8000 in the routine that toggles Rde.6; 0x57CF-0x5806 commands ch6 from Rde.6); ISC or wastegate not traced; read at idle too, so ISC is likelier",
 "0xD17A":"FACT: stores 0x00B0 (Rb0) and 0x014E. INFERENCE: a term of the HSO 6 PWM duty (see 0xD25E); ISC or wastegate not traced",
 "0xD9C6":"INFERENCE: vs 0x0757 (BP); stores R40/R41: BP correction factor",
 "0xD9D0":"INFERENCE: BP group (0xA5EE) after 0xD9C6; stores R40",
 "0xC2D0":"INFERENCE: shared by the load code 0x81BE and 0x866C",
 "0xC2B4":"INFERENCE: shared by 0x35B1, 0x8606, 0x869C; stores 0x04FF",
 "0xD0A6":"INFERENCE: shared by the spark block (0x254D) and 0xAAE6",
 "0xD092":"INFERENCE: shared by the spark block (0x255B) and 0xAAF7",
 "0xD830":"INFERENCE: two calls in the spark block (0x26E8, 0x2992); stores 0x050A",
 "0xC9BA":"INFERENCE: read only in decel and cold (0x95C9); RPM input",
 "0xCDCA":"INFERENCE: read only in part and decel (0xAD1A)",
}
SPARK="INFERENCE: spark block 0x2364-0x2936 (stores RAM 0x0500-0x053B, VET1's spark layout); not read at stationary warm idle after ~7 s (probes/idle-var.py: with VSS 40 Hz it keeps running)"
rows=[]
for e in u:
    a=int(e["addr"],16); r0=int(e["ret"][0],16); k=e["kind"]; dt=det.get(f'{k} {e["addr"]}',{})
    if k=="table": dims=f'{e["cols"]} cols x >={e["rows"]} rows seen, byte'
    else: dims=("word" if e.get("word") else "byte")+" pairs"+(" x signed" if e.get("x_signed") else "")+(" y signed" if e.get("y_signed") else "")
    stub=",".join(sorted(set(str(c.get("target")) for c in dt.get("calls",[]) if c.get("target"))))
    if k=="function" and not stub:
        stub=",".join(sorted(set("inline@0x%X"%(int(r,16)-7) for r in e["ret"])))
    stores=",".join(sorted(set(s["addr"] for c in dt.get("calls",[]) for s in c.get("stores",[]))))[:60]
    h=H.get(e["addr"],"")
    if not h:
        ins=[x for x in inp.get(e["addr"],[]) if x!="wrapper"]
        named=[IN.get(x,"RAM "+x) for x in ins]
        h=("INFERENCE: vs "+"; ".join(named)) if named else ""
        if 0x2300<=r0<0x2A00: h=(SPARK+(". "+h if h else ""))
        elif 0x98F0<=r0<0x9990: h="INFERENCE: read in koeo/crank/part/decel/cold, not at WOT (0x98FA-0x997F; stores 0x0382): start/crank or transient fuel"+(". "+h if h else "")
        elif 0x90C0<=r0<0x9110: h="INFERENCE: 0x90C3-0x9105 group (stores 0x0014, 0x0414)"+(". "+h if h else "")
        elif 0x6C00<=r0<0x6D00: h="INFERENCE: load code (stores 0x0312/0x0314)"+(". "+h if h else "")
    if "idle" in e["seen_setup"] and "idle" not in e["conds"] and not (0x2300<=r0<0x2A00):
        h=(h+". " if h else "")+"FACT: read in the first 10 s at 900 rpm, then not at stationary warm idle (idle-stop.jsonl, idle-var.py)"
    rows.append([e["addr"],k,dims,"","y",",".join(e["conds"]),",".join(e["ret"]),stub,region(a) or "",str(e["count"]),stores,h,batch(r0),""])
rows.sort(key=lambda r:(r[12],int(r[6].split(",")[0],16)))
seen={int(e["addr"],16) for e in u}; g=collections.OrderedDict()
for l in open(os.path.join(d,"probes","gated.tsv")):
    f=l.split()
    if not f or "ADDR-SEEN" in l: continue
    a=int(f[1],16); g.setdefault((f[0],a),[]).append(f[2].split("@")[1])
for (k,a),cs in g.items():
    gh={0xC20A:"INFERENCE: in the HSO 6/7 output routine 0xBE04 (commands 0x06/0x16, 0x07/0x17 via 0xBF1E); column from Ra5 (RPM high byte); 0xC1CC = 1 and 0xC1CD = 2 (FACT bytes) pass the tests at 0xBE75-0xBE86, so the gate left is Re9.2 (0xBE88), not traced; boost/wastegate or ISC candidate. "}.get(a,"")
    rows.append([f"0x{a:X}",k,"","","n","","","",region(a) or "","",'',gh+"call sites "+",".join(cs),"gated","gated: not read by any census run (static scan, lower bound); gate not traced"])
rows.append(["0xC020","function","word pairs","","y(not hooked)","","0x8B8B (inline search)","","Rf0+0x20","","","FACT: MAF transfer curve (edis-native/GHAJ0-ANTI.md s6); read at 0x8B8B, not a hooked stub, so 'undefined' never lists it","fuel-and-transient","not recorded by the lookup hooks"])
hdr=["address","kind","dims","entry","read","conditions","returns","lookup_stub","region","count","stores_after","hint","batch","undefined_reason"]
with open(os.path.join(d,"census.tsv"),"w") as f:
    f.write("\t".join(hdr)+"\n")
    for r in rows: f.write("\t".join(r)+"\n")
print(collections.Counter((r[4],r[12]) for r in rows), len(rows))
