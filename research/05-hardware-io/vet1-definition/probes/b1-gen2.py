import json, sys, os
rom=open(sys.argv[1],"rb").read(); d=sys.argv[2]
L=[json.loads(l) for l in open(os.path.join(d,"probes","part.jsonl"))]
L=[c for c in L if c["cmd"]!="undefined"]
B=["0x0757","0x0135","0x0328","0x052F","0x0026","0x00A7","0x00A8","0x0020","0x0214","0x0257","0x0268","0x0325","0x013D","0x0442","0x00DD","0x00CB","0x009A"]+["0x%04X"%a for a in range(0x0530,0x053C)]
def reads(tag): return [{"cmd":"read","addr":a,"id":f"{tag} b{a}"} for a in B]+[{"cmd":"read_word","addr":a,"id":f"{tag} w{a}"} for a in ["0x0506","0x0504","0x0510","0x050C","0x0508","0x0030","0x0520","0x0522","0x0524"]]
L+=[{"cmd":"snapshot","name":"p"},{"cmd":"run","seconds":1}]+reads("base")
a=0xD329; bs=[(min(v+16,127) if v<128 else (v+16)&0xFF) for v in rom[a-0x2000:a-0x2000+30]]
L+=[{"cmd":"restore","name":"p"},{"cmd":"poke_cal","addr":"0xD329","bytes":bs},{"cmd":"run","seconds":1},{"cmd":"read_word","addr":"0x0506","id":"ab D329 w0x0506"},{"cmd":"undo_edits"}]
for ad8 in [60,20]:
    L+=[{"cmd":"restore","name":"p"},{"cmd":"set_ad","channel":8,"counts":ad8},{"cmd":"run","seconds":3}]+[{"cmd":"read","addr":"0x00A7","id":f"ect{ad8} b0x00A7"},{"cmd":"read_word","addr":"0x0506","id":f"ect{ad8} w0x0506"},{"cmd":"read","addr":"0x0534","id":f"ect{ad8} b0x0534"}]
L+=[{"cmd":"restore","name":"p"},{"cmd":"set_ad","channel":8,"counts":820},{"cmd":"run","seconds":3},{"cmd":"read","addr":"0x00A7","id":"ect820 b0x00A7"},{"cmd":"read_word","addr":"0x0504","id":"ect820 w0x0504"},{"cmd":"read_word","addr":"0x050C","id":"ect820 w0x050C"}]
L+=[{"cmd":"restore","name":"p"},{"cmd":"set_ad","channel":9,"counts":150},{"cmd":"run","seconds":3},{"cmd":"read","addr":"0x00A8","id":"act150 b0x00A8"}]
with open(os.path.join(d,"b1","ab2.jsonl"),"w") as f:
    for c in L: f.write(json.dumps(c)+"\n")
