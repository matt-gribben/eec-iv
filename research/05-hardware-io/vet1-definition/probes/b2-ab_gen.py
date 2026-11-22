import json,sys
rom=open(sys.argv[1],'rb').read()
def cells(a,n): return list(rom[a-0x2000:a-0x2000+n])
def ad(**k):
    m=dict(vcal=1,vpwr=2,maf=6,tp=7,ect=8,act=9,ego=11); return [{"cmd":"set_ad","channel":m[n],"counts":v} for n,v in k.items()]
s=[{"cmd":"plant","plant":"bench"}]+ad(vcal=512,vpwr=700,ect=130,act=560,tp=180,maf=110,ego=200)+[{"cmd":"set_pip_rpm","rpm":900,"pips_per_rev":3},{"cmd":"run","seconds":10},{"cmd":"set_pip_rpm","rpm":2500,"pips_per_rev":3},{"cmd":"set_hsi_wave","pin":5,"hz":110}]+ad(tp=380,maf=230)+[{"cmd":"run","seconds":10},{"cmd":"snapshot","name":"p"}]
W=[0x0544,0x0548,0x054A,0x0554,0x03C8]
V={"base":[], "C1A4p20":[(0xC1A4,100,20)], "C26Cp20":[(0xC26C,99,20)], "C208p20":[(0xC208,100,20)], "C6D4m20":[(0xC6D4,70,-20)]}
for n,ed in V.items():
    s.append({"cmd":"restore","name":"p"})
    for a,c,dv in ed: s.append({"cmd":"poke_cal","addr":a,"bytes":[max(0,min(255,x+dv)) for x in cells(a,c)]})
    s.append({"cmd":"run","seconds":2})
    s+= [{"cmd":"read_word","addr":a,"id":f"{n} {a:04X}"} for a in W]
    if ed: s.append({"cmd":"undo_edits"})
open("ab.jsonl","w").write("\n".join(json.dumps(c) for c in s)+"\n")
