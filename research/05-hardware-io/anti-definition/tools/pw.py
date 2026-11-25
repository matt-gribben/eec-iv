"""Pulse width: HSO 0-3 high time against Fuelpw 0x032A at 1500 and 2500 rpm (2 PIPs per
revolution), STI open (ad11 700), pump monitor high (ad4 1000), MAF 256 counts, MAP 154 Hz on HSI 2.
Also reads the words 0x0328-0x0336 around it, to find the dead-time term."""
import tb
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
for rpm in (1500, 2500):
    d = dict(tb.KAD); d[11] = 700; d[4] = 1000; d[6] = 0x100
    cmds = tb.ad(d) + [{"cmd": "set_hsi_wave", "pin": 2, "hz": 154.0}, {"cmd": "set_pip_rpm", "rpm": rpm, "pips_per_rev": 2}, {"cmd": "run", "seconds": 10}, tb.rws(0x0300, 64), tb.rw(0xA4), {"cmd": "outputs", "last": 400}]
    r = tb.run(cmds, log=R + f"pw_{rpm}.log")
    w = tb.words(r[-3]); words = {0x300 + 2 * i: w[i] for i in range(len(w))}
    hc = r[-1]['hso_commands']
    res = {}; order = []
    for ch in range(4):
        sets = [c for c in hc if c['cmd'] == 0x10 | ch]; clr = [c for c in hc if c['cmd'] == ch]
        if len(sets) >= 2 and clr:
            s = sets[-2]; c = [x for x in clr if x['t'] >= s['t']][0]
            res[ch] = (c['time'] - s['time']) % 65536
    seq = [c['cmd'] & 0xF for c in hc if c['cmd'] in (0x10, 0x11, 0x12, 0x13)][-8:]
    print(rpm, "Ra4", r[-2]['value'], "0x032A", words[0x32A], "0x0302", words[0x302], "0x0304", words[0x304], "HSO high ticks", res, "set order", seq)
    print("   words", {hex(k): v for k, v in words.items() if k >= 0x320})
