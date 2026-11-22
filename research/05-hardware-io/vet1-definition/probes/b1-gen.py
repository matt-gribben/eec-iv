import json, sys, os
rom=open(sys.argv[1],"rb").read(); d=sys.argv[2]
L=[json.loads(l) for l in open(os.path.join(d,"probes","part.jsonl"))]
L=[c for c in L if c["cmd"]!="undefined"]
W=["0x006A","0x006C","0x006E","0x0070","0x0072","0x003C","0x0528","0x00A4","0x0312","0x00BC","0x0030"]+["0x%04X"%a for a in range(0x0500,0x0520,2)]
B=["0x0757","0x0135","0x0328","0x052F","0x0026","0x00A7","0x00A8","0x0020"]+["0x%04X"%a for a in range(0x0530,0x053C)]
def reads(tag):
    return [{"cmd":"read_word","addr":a,"id":f"{tag} w{a}"} for a in W]+[{"cmd":"read","addr":a,"id":f"{tag} b{a}"} for a in B]
def short(tag): return [{"cmd":"read_word","addr":a,"id":f"{tag} w{a}"} for a in ["0x0502","0x0504","0x0506","0x0508","0x050A","0x050C","0x0510","0x0514","0x0516","0x00BC"]]
L+=[{"cmd":"snapshot","name":"p"},{"cmd":"run","seconds":1}]+reads("base")
T={"0xD14A":(11,9,1),"0xD1AD":(11,9,1),"0xD28A":(11,9,1),"0xD210":(6,5,1),"0xD22E":(6,5,1),"0xD329":(6,5,1),"0xD347":(6,5,0),"0xD3D0":(7,6,0),"0xD3FA":(6,5,0),"0xCF26":(6,6,0),"0xD430":(6,5,1),"0xD470":(6,5,1),"0xD4EE":(6,5,0),"0xD2ED":(6,5,0),"0xD30B":(6,5,0)}
for t,(c,r,s) in T.items():
    a=int(t,16); n=c*r; bs=[]
    for v in rom[a-0x2000:a-0x2000+n]:
        if s: bs.append(min(v+16,127) if v<128 else v+16)
        else: bs.append(min(v+16,255))
    L+=[{"cmd":"restore","name":"p"},{"cmd":"poke_cal","addr":t,"bytes":bs},{"cmd":"run","seconds":1}]+short("ab "+t)+[{"cmd":"undo_edits"}]
# ACT hot: D30B weight path
L+=[{"cmd":"restore","name":"p"},{"cmd":"set_ad","channel":9,"counts":150},{"cmd":"run","seconds":3}]+reads("acthot")
L+=[{"cmd":"restore","name":"p"},{"cmd":"set_ad","channel":8,"counts":40},{"cmd":"run","seconds":3}]+reads("ecthot")
with open(os.path.join(d,"b1","ab1.jsonl"),"w") as f:
    for c in L: f.write(json.dumps(c)+"\n")
