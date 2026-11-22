# ANTI: decode the inline argument of each hooked function call (word 1: base index<<13 | offset = curve; word 2: input address).
import json, sys, collections
rom=open(sys.argv[1],"rb").read(); base=0x2000; b=lambda a: rom[a-base]
u=json.load(open(sys.argv[2])); inp={}
for e in u:
    if e["kind"]!="function": continue
    for r in e["ret"]:
        r=int(r,16)
        if b(r-7)==0xEF: inp.setdefault(e["addr"],set()).add("0x%04X"%(b(r-2)|b(r-1)<<8))
        else: inp.setdefault(e["addr"],set()).add("wrapper")
json.dump({k:sorted(v) for k,v in inp.items()}, open("inputs.json","w"))
print(collections.Counter(x for v in inp.values() for x in v).most_common())
