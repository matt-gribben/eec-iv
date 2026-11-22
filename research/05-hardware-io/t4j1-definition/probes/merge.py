# Union of the 'undefined' lookups per condition; reads in a condition = count delta between its two 'undefined' calls.
import json, sys, os
d = sys.argv[1]
conds = ["koeo","crank","idle","part","wot","decel","cold"]
U = {}
for c in conds:
    us = [json.loads(l) for l in open(os.path.join(d,"out",c+".out")) if '"cmd":"undefined"' in l]
    before = {(x["kind"],x["addr"]): x["count"] for x in us[0]["lookups"]}
    for x in us[1]["lookups"]:
        k = (x["kind"], x["addr"])
        delta = x["count"] - before.get(k, 0)
        e = U.setdefault(k, dict(kind=x["kind"], addr=x["addr"], cols=x.get("cols"), rows=0, word=x.get("word"), count=0, ret=set(), conds=[], seen_setup=[]))
        e["rows"] = max(e["rows"], x.get("rows_seen") or 0)
        e["ret"].update(x["returns"]); e["count"] += max(delta,0)
        for kk in x:
            if kk not in ("kind","addr","cols","rows_seen","count","returns"): e.setdefault("extra",{})[kk]=x[kk]
        if delta > 0: e["conds"].append(c)
        elif k in before: e["seen_setup"].append(c)
json.dump([dict(v, ret=sorted(v["ret"])) for v in U.values()], open(os.path.join(d,"union.json"),"w"), indent=0)
print(len(U))
