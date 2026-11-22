# Compact per-lookup argument sources and stores from the 'undefined details' dumps.
import json, sys, os, re
d=sys.argv[1]; A={}
for c in ["part","wot","decel","cold"]:
    for x in json.load(open(os.path.join(d,"out",c+"_details.json")))["lookups"]:
        A.setdefault((x["kind"],x["addr"]), x["details"])
json.dump({f"{k[0]} {k[1]}":v for k,v in A.items()}, open(os.path.join(d,"details_union.json"),"w"))
def short(s):
    s = re.sub(r" now","",s or ""); return s[:70]
for (k,a),v in sorted(A.items(), key=lambda kv: kv[1]["calls"][0]["ret"]):
    out=[]
    for cl in v["calls"][:2]:
        args=";".join(f'{g["what"][:3]}={short(g["source"])}'+(f'<{short(g["via"])}' if g.get("via") else "") for g in cl["args"] if g["what"] not in ("table address","columns","function address"))
        st=",".join(s["addr"] for s in cl.get("stores",[])[:3])
        out.append(f'{cl["ret"]}[{args}]->{st}')
    print(k[:3],a," | ".join(out))
