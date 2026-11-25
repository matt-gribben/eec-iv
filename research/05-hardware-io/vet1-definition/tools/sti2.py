import vb, json, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
def case(name, adv, extra=[], secs=20):
    cmds = vb.ad(adv) + extra + [{"cmd":"run","seconds":secs}, vb.rb(0x2A), vb.rb(0xEA), vb.rb(0xDF), {"cmd":"outputs","last":2000}]
    r = vb.run(cmds, log=R+name+".log")
    o = r[-1]
    ch = o["lso_changes"]
    m5 = sum(1 for i in range(1,len(ch)) if (ch[i]["value"]^ch[i-1]["value"])&0x20)
    print(f"{name:16} R2A={r[-4]['bytes'][0]:02x} Rea={r[-3]['bytes'][0]:02x} Rdf={r[-2]['bytes'][0]:02x} lso5 toggles={m5} last={[ (round(c['t'],2),c['value']) for c in ch[-3:]]}")
for v in [0x20, 300, 427, 429, 500, 600, 800, 900, 1000]:
    d = dict(vb.KAD); d[11] = v
    case(f"koeo_ad11_{v}", d)
case("koeo_all512", {i:512 for i in range(16)})
