# Find the function-lookup stubs and their inline-argument length from the seen return addresses.
import json, sys, collections
rom = open(sys.argv[1],"rb").read(); base=0x2000
b = lambda a: rom[a-base]
d = json.load(open(sys.argv[2])); c = collections.Counter(); ex={}
BASES = {0xf0:0xD992,0xf2:0xDBBA,0xf4:0xDD88,0xf6:0xE6E6,0xf8:0xEA42,0xfa:0xEF44,0xfc:0xF1DA,0xfe:0xFD2C}
for k,v in d.items():
    if not k.startswith("function"): continue
    addr=int(k.split()[1],16)
    for cl in v["calls"]:
        r=int(cl["ret"],16)
        for n in range(0,6):
            p=r-3-n
            if b(p)==0xEF:
                t=(p+3+(b(p+1)|b(p+2)<<8))&0xFFFF
                inl=rom[p+3-base:r-base]
                c[(hex(t),n)]+=1; ex.setdefault((hex(t),n),[]).append((k,cl["ret"],inl.hex()))
for k,n in c.most_common(): print(k,n,ex[k][:3])
