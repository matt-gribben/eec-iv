# Writes one JSONL script per condition. A/D: ad2 VPWR, ad6 MAF, ad7 TP, ad8 ECT, ad9 ACT, ad11 EGO1 (CZAW0.md s4).
# HSI: hsi0 PIP (set_pip_rpm, 3/rev), hsi2 BP (frequency), hsi5 VSS (frequency).
import json, sys, os
d = sys.argv[1]
def ad(**k):
    m = dict(vpwr=2, maf=6, tp=7, ect=8, act=9, ego=11)
    return [{"cmd":"set_ad","channel":m[n],"counts":v} for n,v in k.items()]
WARM = ad(vpwr=700, ect=130, act=560, tp=180, maf=110, ego=200)
COLD = ad(vpwr=700, ect=820, act=780, tp=180, maf=130, ego=200)
BP = [{"cmd":"set_hsi_wave","pin":2,"hz":159}]
pip = lambda r: [{"cmd":"set_pip_rpm","rpm":r,"pips_per_rev":3}]
vss = lambda hz: [{"cmd":"set_hsi_wave","pin":5,"hz":hz}]
run = lambda s: [{"cmd":"run","seconds":s}]
U = [{"cmd":"undefined"}]
# each: setup (not counted) then condition (counted as delta between the two 'undefined' calls)
C = {
 "koeo":   ([], WARM+BP+run(5)),
 "crank":  ([], WARM+BP+pip(200)+run(4)),
 "idle":   (WARM+BP+pip(800)+run(10), run(15)),
 "part":   (WARM+BP+pip(800)+run(10), pip(2500)+vss(110)+ad(tp=380, maf=230)+run(15)),
 "wot":    (WARM+BP+pip(800)+run(10), pip(2500)+vss(80)+ad(tp=920, maf=320)+run(2)+pip(4500)+vss(150)+run(10)),
 "decel":  (WARM+BP+pip(800)+run(10), pip(2500)+vss(110)+ad(tp=380, maf=230)+run(8)+ad(tp=180, maf=60)+run(8)),
 "cold":   ([], COLD+BP+pip(200)+run(3)+pip(1200)+run(20)),
}
for n,(a,b) in C.items():
    with open(os.path.join(d, n+".jsonl"), "w") as f:
        for c in a+U+b+U: f.write(json.dumps(c)+"\n")
