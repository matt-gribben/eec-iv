import vb, json
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
for name, extra in [("cid_none", []), ("cid_wave", [{"cmd":"set_hsi_wave","pin":6,"hz":12.5}])]:
    d = dict(vb.KAD); d[11]=1000; d[4]=1000; d[6]=0x100
    cmds = vb.ad(d)+[{"cmd":"set_pip_rpm","rpm":1500,"pips_per_rev":3}]+extra+[{"cmd":"run","seconds":20}, vb.rb(0x2E), vb.rb(0x69), vb.rb(0xD1), {"cmd":"outputs","last":200}]
    r = vb.run(cmds, log=R+name+".log")
    order=[c['cmd']&0xF for c in r[-1]['hso_commands'] if c['cmd'] in range(0x10,0x16)]
    print(name, "R2E=%02x R69=%02x Rd1=%02x"%(r[-4]['bytes'][0], r[-3]['bytes'][0], r[-2]['bytes'][0]), "inj set order", order[-12:])
