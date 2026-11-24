import vb, json
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
for rpm in (1500, 2500):
    d = dict(vb.KAD); d[11]=1000; d[4]=1000; d[6]=0x100
    cmds = vb.ad(d)+[{"cmd":"set_pip_rpm","rpm":rpm,"pips_per_rev":3},{"cmd":"run","seconds":10}, vb.rw(0x320), vb.rw(0x322), vb.rw(0x302), {"cmd":"outputs","last":400}]
    r = vb.run(cmds, log=R+f"pw_{rpm}.log")
    pw1,pw2,off = [x['value'] for x in r[-4:-1]]
    hc = r[-1]['hso_commands']
    # pair set (0x1n) and clear (0x0n) per channel
    res={}
    for ch in range(6):
        sets=[c for c in hc if c['cmd']==0x10|ch]; clr=[c for c in hc if c['cmd']==ch]
        if sets and clr:
            s=sets[-2]; c=[x for x in clr if x['t']>=s['t']][0]
            res[ch]=(c['time']-s['time'])%65536
    print(rpm, "0x0320",pw1,"0x0322",pw2,"0x0302",off,"predicted",2*pw1+off, 2*pw2+off, "HSO high ticks",res)
