"""Pulse width: HSO 0-5 high time against 0x02D4/0x02D6 and the dead-time word 0x0304 at 1500 and
2500 rpm (3 PIPs per revolution), STI open (ad11 900), pump monitor high (ad4 900), MAF 256 counts."""
import tb
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
for rpm in (1500, 2500):
    d = dict(tb.KAD); d[11] = 900; d[4] = 900; d[6] = 0x100
    cmds = tb.ad(d) + [{"cmd": "set_pip_rpm", "rpm": rpm, "pips_per_rev": 3}, {"cmd": "run", "seconds": 10}, tb.rw(0x2D4), tb.rw(0x2D6), tb.rw(0x304), tb.rw(0x31E), tb.rw(0x31C), tb.rw(0xAA), {"cmd": "outputs", "last": 400}]
    r = tb.run(cmds, log=R + f"pw_{rpm}.log")
    pw1, pw2, off, load, maf, raa = [x['value'] for x in r[-7:-1]]
    hc = r[-1]['hso_commands']
    res = {}
    for ch in range(6):
        sets = [c for c in hc if c['cmd'] == 0x10 | ch]; clr = [c for c in hc if c['cmd'] == ch]
        if len(sets) >= 2 and clr:
            s = sets[-2]; c = [x for x in clr if x['t'] >= s['t']][0]
            res[ch] = (c['time'] - s['time']) % 65536
    print(rpm, "Raa", raa, "0x02D4", pw1, "0x02D6", pw2, "0x0304", off, "load 0x031E", load, "maf 0x031C", maf, "2*pw+off", 2 * pw1 + off, "pw+off", pw1 + off, "HSO high ticks", res)
