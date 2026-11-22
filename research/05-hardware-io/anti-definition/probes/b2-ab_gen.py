# Batch 2 A/B pokes (ANTI). Part load (2500 rpm), boost (4500 rpm MAF 850), crank (200 rpm) and cold snapshots.
import json,sys
R=sys.argv[1]; rom=open(R,'rb').read(); b=lambda a:rom[a-0x2000]
def cells(a,n): return [b(a+i) for i in range(n)]
ad=lambda **k:[{"cmd":"set_ad","channel":dict(vcal=1,vpwr=2,maf=6,tp=7,ect=8,act=9,ego=11)[n],"counts":v} for n,v in k.items()]
pip=lambda r:[{"cmd":"set_pip_rpm","rpm":r,"pips_per_rev":2}]
run=lambda s:[{"cmd":"run","seconds":s}]
vss=lambda hz:[{"cmd":"set_hsi_wave","pin":5,"hz":hz}]
BP=[{"cmd":"set_hsi_wave","pin":2,"hz":100}]
RD=[{"cmd":"read","addr":"0x02D8","len":40},{"cmd":"read","addr":"0x0300","len":288},{"cmd":"read","addr":"0x0540","len":16},{"cmd":"outputs","last":60}]
L=[]
def var(tag,snap,pokes,secs=3):
    L.append({"cmd":"restore","name":snap})
    for a,bs in pokes: L.append({"cmd":"poke_cal","addr":a,"bytes":bs})
    L.extend(run(secs)); L.append({"cmd":"read","addr":"0x0010","len":1,"id":tag}); L.extend(RD)
    if pokes: L.append({"cmd":"undo_edits"})
WARM=BP+ad(vcal=512,vpwr=700,ect=130,act=560,tp=180,maf=130,ego=200)
L+=WARM+pip(900)+run(10)+pip(2500)+vss(110)+ad(tp=380,maf=300)+run(6)+[{"cmd":"snapshot","name":"p"}]
L+=pip(4500)+vss(150)+ad(tp=920,maf=850)+run(4)+[{"cmd":"snapshot","name":"w"}]
up=lambda a,n,d:(a,[min(255,max(0,x+d)) for x in cells(a,n)])
var("p_base","p",[]); var("p_c314",'p',[up(0xC314,100,20)]); var("p_c378",'p',[up(0xC378,100,20)]); var("p_c3dc",'p',[up(0xC3DC,99,20)])
var("p_c5e0",'p',[up(0xC5E0,110,40)]); var("p_c2b4",'p',[(0xC2B4+2*i+1,[0x40]) if False else (0,[]) for i in []])
var("w_base","w",[]); var("w_c5e0","w",[up(0xC5E0,110,40)]); var("w_c6bc","w",[(0xC6BC,[128]*11)])
# D2D2 word pairs: halve every Y (pairs at +0,+2 X,Y ...): Y at odd word index
d=[];a=0xD2D2
for i in range(12):
    y=b(a+4*i+2)|b(a+4*i+3)<<8; y//=2; d.append((a+4*i+2,[y&255,y>>8]))
var("w_d2d2","w",d); var("p_d2d2","p",d)
var("w_c53c","w",[(0xC53C+2,[64,0]),(0xC53C+6,[64,0])])
L+=[{"cmd":"reset"}]+WARM+pip(200)+run(2)+[{"cmd":"snapshot","name":"c"}]
var("c_base","c",[],2); var("c_cf04","c",[(0xCF04,[128]*24)],2); var("c_cd5a","c",[up(0xCD5A+1,1,64)],2)
COLD=BP+ad(vcal=512,vpwr=700,ect=860,act=800,tp=180,maf=150,ego=200)
L+=[{"cmd":"reset"}]+COLD+pip(200)+run(3)+pip(1200)+run(3)+[{"cmd":"snapshot","name":"k"}]
var("k_base","k",[],3); var("k_ceeb","k",[(0xCEEB,[64]*25),(0xCED2,[64]*25)],3)
L=[x for x in L if not (x.get("cmd")=="poke_cal" and x["addr"]==0)]
for x in L:
    if x.get("cmd")=="poke_cal": x["addr"]=hex(x["addr"])
print("\n".join(json.dumps(x) for x in L))
