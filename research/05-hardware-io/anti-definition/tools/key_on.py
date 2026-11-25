"""The key cycle on the engine plant: key on (engine stopped) 8 s, then start from the key, idle
30 s, stop the engine with the key left on, 15 s. At each stage BP 0x0757, KAM 0x0744, Rad, the
stored-code bytes 0x0758-0x0762, ad4, R46 and the MAP word 0x02F8."""
import tb
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
def look(): return [tb.rb(0x0757), tb.rb(0x0744), tb.rb(0xAD), tb.rws(0x0758, 11), tb.rw(0x0116), tb.rb(0x46), tb.rw(0x02F8), tb.rb(0x2A)]
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "routine", "text": "ambient 20\nengine-temp 88\nstop\nwait 2\nkey cycle\nwait 8\n", "max_seconds": 20}] + look()
cmds += [{"cmd": "routine", "text": "start\nwait 30\n", "max_seconds": 40}] + look()
cmds += [{"cmd": "routine", "text": "stop\nwait 15\n", "max_seconds": 20}] + look()
r = tb.run(cmds, log=R + "key_on_engine.log")
for i, stage in enumerate(("key on 8 s", "30 s after the start", "stopped, key on 15 s")):
    v = r[2 + 9 * i:2 + 9 * i + 8]
    print(f"{stage}: BP {v[0]['bytes'][0]} KAM 0744 {v[1]['bytes'][0]:#04x} Rad {v[2]['bytes'][0]:#04x} stored {v[3]['bytes']} ad4 {v[4]['value'] >> 6} R46 {v[5]['bytes'][0]:#04x} MAP 0x02F8 {v[6]['value']} R2A {v[7]['bytes'][0]:#04x}")
