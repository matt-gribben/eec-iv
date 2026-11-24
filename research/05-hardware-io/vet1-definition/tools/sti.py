import vb, json, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
def case(name, extra, secs=20):
    cmds = vb.ad() + extra + [{"cmd":"run","seconds":secs}, vb.rb(0x2A), vb.rb(0xEA), vb.rb(0xCA), vb.rb(0xCB), {"cmd":"outputs","last":2000}, {"cmd":"codes"}]
    r = vb.run(cmds, log=R+name+".log")
    o = r[-2]; c = r[-1]
    ch = o["lso_changes"]
    m5 = sum(1 for i in range(1,len(ch)) if (ch[i]["value"]^ch[i-1]["value"])&0x20)
    print(f"{name:14} R2A={r[-6]['bytes'][0]:02x} Rea={r[-5]['bytes'][0]:02x} Rca={r[-4]['bytes'][0]:02x} Rcb={r[-3]['bytes'][0]:02x} lso5 toggles={m5} lso={o['lso']:02x} codes={json.dumps(c)[:200]}")
case("koeo_none", [])
for b in range(8):
    case(f"koeo_hsi{b}_low", [{"cmd":"set_hsi","pins":0xFF & ~(1<<b)}])
