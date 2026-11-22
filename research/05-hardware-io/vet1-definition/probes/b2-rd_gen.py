import json
W=[0x00A4,0x0090,0x00B2,0x054E,0x0312,0x0314,0x0098,0x0420,0x0544,0x0546,0x0548,0x054A,0x0554,0x03C8,0x0374,0x0376,0x03DA,0x0304,0x015A,0x0418,0x0302,0x009E,0x00A0]
B=[0x00A7,0x00A8,0x00C0,0x0257,0x0757,0x0329,0x031F,0x0146,0x00C3,0x00C4,0x041D]
def ad(**k):
    m=dict(vcal=1,vpwr=2,maf=6,tp=7,ect=8,act=9,ego=11); return [{"cmd":"set_ad","channel":m[n],"counts":v} for n,v in k.items()]
WARM=ad(vcal=512,vpwr=700,ect=130,act=560,tp=180,maf=110,ego=200)
COLD=ad(vcal=512,vpwr=700,ect=820,act=780,tp=180,maf=130,ego=200)
pip=lambda r:[{"cmd":"set_pip_rpm","rpm":r,"pips_per_rev":3}]
run=lambda s:[{"cmd":"run","seconds":s}]
vss=lambda h:[{"cmd":"set_hsi_wave","pin":5,"hz":h}]
def rd(tag): return [{"cmd":"read_word","addr":a,"id":f"{tag} w{a:04X}"} for a in W]+[{"cmd":"read","addr":a,"id":f"{tag} b{a:04X}"} for a in B]
s=[{"cmd":"plant","plant":"bench"}]+WARM+run(5)+rd("koeo")+pip(900)+run(25)+rd("idle")+pip(2500)+vss(110)+ad(tp=380,maf=230)+run(15)+rd("part")+ad(tp=920,maf=320)+run(2)+pip(4500)+vss(150)+ad(maf=600)+run(10)+rd("wot")
s+=[{"cmd":"reset"}]+COLD+pip(200)+run(3)+rd("crank")+pip(1200)+run(20)+rd("cold")
open("rd.jsonl","w").write("\n".join(json.dumps(c) for c in s)+"\n")
