# ANTI: copied from vet1-definition/probes/merge.py unchanged.
# Union of the 'undefined' lookups per condition; reads in a condition = count delta between its two 'undefined' calls.
# Also writes details_union.json (first details seen per lookup, return addresses unioned over all conditions).
import json, sys, os
d = sys.argv[1]
conds = ["koeo","crank","idle","part","wot","decel","cold"]
U = {}; DET = {}
for c in conds:
    us = [json.loads(l) for l in open(os.path.join(d,"out",c+".out")) if '"cmd":"undefined"' in l]
    before = {(x["kind"],x["addr"]): x["count"] for x in us[0]["lookups"]}
    for x in us[1]["lookups"]:
        k = (x["kind"], x["addr"])
        delta = x["count"] - before.get(k, 0)
        e = U.setdefault(k, dict(kind=x["kind"], addr=x["addr"], cols=x.get("cols"), rows=0, word=None, x_signed=None, y_signed=None, count=0, ret=set(), conds=[], seen_setup=[]))
        e["rows"] = max(e["rows"], x.get("rows_seen") or 0)
        e["ret"].update(x["returns"]); e["count"] += max(delta,0)
        dt = x.get("details") or {}
        for kk in ("word","x_signed","y_signed"):
            if dt.get(kk) is not None: e[kk]=dt[kk]
        if dt:
            D = DET.setdefault(f'{k[0]} {k[1]}', dict(dt, calls=[]))
            have = {cl["ret"] for cl in D["calls"]}
            D["calls"] += [cl for cl in dt.get("calls",[]) if cl["ret"] not in have]
            if k[0]=="table": D["rows_seen"]=max(D.get("rows_seen") or 0, dt.get("rows_seen") or 0); D["cells"]=dt["cells"] if len(dt.get("cells") or [])>=len(D.get("cells") or []) else D["cells"]
        if delta > 0: e["conds"].append(c)
        elif k in before: e["seen_setup"].append(c)
json.dump([dict(v, ret=sorted(v["ret"])) for v in U.values()], open(os.path.join(d,"union.json"),"w"), indent=0)
json.dump(DET, open(os.path.join(d,"details_union.json"),"w"))
print(len(U))
