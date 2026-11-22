# ANTI (GHAJ0): writes one JSONL script per condition. Plant "none" with set_ad/set_pip_rpm/set_hsi_wave
# (the bench plant refuses ANTI: no bench profile). Pin map: edis-native/GHAJ0-ANTI.md s5.
# A/D: ad1 VCAL, ad2 VPWR, ad6 MAF, ad7 TP, ad8 ECT, ad9 ACT, ad11 EGO1. HSI: hsi0 PIP (2/rev), hsi2 BP (100 Hz, every run), hsi5 VSS.
import json, sys, os
d = sys.argv[1]
def ad(**k):
    m = dict(vcal=1, vpwr=2, maf=6, tp=7, ect=8, act=9, ego=11)
    return [{"cmd":"set_ad","channel":m[n],"counts":v} for n,v in k.items()]
BP = [{"cmd":"set_hsi_wave","pin":2,"hz":100}]
WARM = BP+ad(vcal=512, vpwr=700, ect=130, act=560, tp=180, maf=130, ego=200)
COLD = BP+ad(vcal=512, vpwr=700, ect=860, act=800, tp=180, maf=150, ego=200)
pip = lambda r: [{"cmd":"set_pip_rpm","rpm":r,"pips_per_rev":2}]
vss = lambda hz: [{"cmd":"set_hsi_wave","pin":5,"hz":hz}]
run = lambda s: [{"cmd":"run","seconds":s}]
U = [{"cmd":"undefined"}]; UD = [{"cmd":"undefined","details":True}]; O=[{"cmd":"outputs","last":40}]
C = {
 "koeo":   ([], WARM+run(5)),
 "crank":  ([], WARM+pip(200)+run(4)),
 "idle":   (WARM+pip(900)+run(10), run(15)),
 "part":   (WARM+pip(900)+run(10), pip(2500)+vss(110)+ad(tp=380, maf=300)+run(15)),
 "wot":    (WARM+pip(900)+run(10), pip(2500)+vss(80)+ad(tp=920, maf=450)+run(2)+pip(4500)+vss(150)+ad(maf=850)+run(10)),
 "decel":  (WARM+pip(900)+run(10), pip(2500)+vss(110)+ad(tp=380, maf=300)+run(8)+ad(tp=180, maf=60)+run(8)),
 "cold":   ([], COLD+pip(200)+run(3)+pip(1200)+run(20)),
}
for n,(a,b) in C.items():
    with open(os.path.join(d, n+".jsonl"), "w") as f:
        for c in a+U+b+O+UD: f.write(json.dumps(c)+"\n")
