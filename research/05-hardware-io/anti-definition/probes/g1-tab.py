# g1: tabulate id-tagged reads as rows by tag prefix
import json,sys,collections
rows=collections.OrderedDict()
for line in open(sys.argv[1]):
    try: j=json.loads(line)
    except: continue
    if not j.get("ok",True): print("ERR",line[:200]); continue
    if "id" not in j or ":" not in j["id"]: continue
    t,k=j["id"].split(":")
    v=j.get("value")
    if v is None:
        b=j.get("bytes") or j.get("hex")
        v=b[0] if isinstance(b,list) else b
    rows.setdefault(t,collections.OrderedDict())[k]=v
keys=[]
for r in rows.values():
    for k in r:
        if k not in keys: keys.append(k)
print("tag\t"+"\t".join(keys))
for t,r in rows.items(): print(t+"\t"+"\t".join(str(r.get(k,"")) for k in keys))
