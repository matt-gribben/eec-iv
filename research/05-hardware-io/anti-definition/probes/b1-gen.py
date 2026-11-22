import json, sys, os
rom=open(sys.argv[1],"rb").read(); d=sys.argv[2]
L=[json.loads(l) for l in open(os.path.join(d,"probes","part.jsonl"))]
L=[c for c in L if c["cmd"] not in ("undefined","outputs")]
W=["0x00A4","0x031C","0x0238","0x0528","0x0260"]+["0x%04X"%a for a in range(0x0500,0x0520,2)]
B=["0x0757","0x0139","0x0336","0x0337","0x052F","0x00A7","0x00A8","0x0216","0x0141","0x04EF","0x032F","0x0020"]+["0x%04X"%a for a in range(0x0530,0x053C)]
def reads(tag):
    return [{"cmd":"read_word","addr":a,"id":f"{tag} w{a}"} for a in W]+[{"cmd":"read","addr":a,"id":f"{tag} b{a}"} for a in B]
def short(tag): return [{"cmd":"read_word","addr":a,"id":f"{tag} w{a}"} for a in ["0x0502","0x0504","0x0506","0x0508","0x050A","0x050C","0x0510","0x0514","0x0516","0x0238"]]
L+=[{"cmd":"snapshot","name":"p"},{"cmd":"run","seconds":1}]+reads("base")
T={"0xD478":(11,9,1),"0xD4DB":(11,9,1),"0xD5CC":(11,9,1),"0xD53E":(6,5,1),"0xD55C":(6,5,1),"0xD66B":(6,5,1),"0xD689":(6,5,0),"0xD712":(7,6,0),"0xD73C":(6,5,0),"0xD772":(6,6,0),"0xD796":(6,5,1),"0xD7D6":(6,5,1),"0xD62F":(6,5,0),"0xD64D":(6,5,0),"0xCB82":(4,8,0)}
for t,(c,r,s) in T.items():
    a=int(t,16); n=c*r; bs=[]
    for v in rom[a-0x2000:a-0x2000+n]:
        if s: bs.append(min(v+16,127) if v<128 else (v+16)&0xFF if v+16<256 else v)
        else: bs.append(min(v+16,255))
    L+=[{"cmd":"restore","name":"p"},{"cmd":"poke_cal","addr":t,"bytes":bs},{"cmd":"run","seconds":1}]+short("ab "+t)+[{"cmd":"read_word","addr":"0x04B8","id":f"ab {t} w0x04B8"},{"cmd":"undo_edits"}]
L+=[{"cmd":"restore","name":"p"},{"cmd":"set_ad","channel":9,"counts":150},{"cmd":"run","seconds":3}]+reads("acthot")
L+=[{"cmd":"restore","name":"p"},{"cmd":"set_ad","channel":8,"counts":40},{"cmd":"run","seconds":3}]+reads("ecthot")
L+=[{"cmd":"restore","name":"p"},{"cmd":"set_ad","channel":2,"counts":400},{"cmd":"run","seconds":3}]+reads("vpwr400")
L+=[{"cmd":"restore","name":"p"},{"cmd":"set_pip_rpm","rpm":4500,"pips_per_rev":2},{"cmd":"set_ad","channel":7,"counts":920},{"cmd":"set_ad","channel":6,"counts":850},{"cmd":"set_hsi_wave","pin":5,"hz":150},{"cmd":"run","seconds":5}]+reads("boost")
L+=[{"cmd":"restore","name":"p"},{"cmd":"set_ad","channel":8,"counts":860},{"cmd":"set_ad","channel":9,"counts":800},{"cmd":"run","seconds":5}]+reads("cold")
with open(os.path.join(d,"b1","ab1.jsonl"),"w") as f:
    for c in L: f.write(json.dumps(c)+"\n")
