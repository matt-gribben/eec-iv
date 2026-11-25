"""WOT on the dyno at 3500 rpm after a hot start: every second for 8 s, R24 (bit 0 WOT), R69
(bit 5 open loop), Lambse1, the plant λ, the TP word R90, Rca and the stored codes."""
import tb
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nwait 25\nhold 3500\nthrottle 100\n", "max_seconds": 60}]
for i in range(8):
    cmds += [{"cmd": "run", "seconds": 1}, {"cmd": "engine"}, tb.rb(0x24), tb.rb(0x69), tb.rw(0x032E), tb.rw(0x90), tb.rw(0xCA), tb.rws(0x0758, 11), tb.rb(0xDB)]
r = tb.run(cmds, log=R + "wot_dyno.log")
i = 2
for k in range(8):
    e, r24, r69, lam, r90, rca, codes, rdb = r[i + 1:i + 9]; i += 9
    print(k + 1, "s: R24 %02x R69 %02x Rdb %02x Lambse %.3f λ %.3f R90 %d Rca %d stored %s" % (r24['bytes'][0], r69['bytes'][0], rdb['bytes'][0], lam['value'] / 32768, e['lambda'][0], r90['value'], rca['value'], codes['bytes']))
