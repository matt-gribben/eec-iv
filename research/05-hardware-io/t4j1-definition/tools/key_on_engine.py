"""The key left at On on the engine plant, engine stopped: the stored-code bytes 0x07E7-0x07F1,
ad4 (0x0116) and the pump (R46.7) at 3 s, 6 s and 15 s after the key cycle."""
import tb
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "routine", "text": "ambient 20\nengine-temp 88\nstop\nwait 2\nkey cycle\n", "max_seconds": 10}]
for s in (3, 3, 9):
    cmds += [{"cmd": "run", "seconds": s}, tb.rws(0x07E7, 11), tb.rw(0x0116), tb.rb(0x46)]
r = tb.run(cmds, log=R + "key_on_engine.log")
t = 0
for i, s in enumerate((3, 3, 9)):
    t += s
    codes, a4, r46 = r[3 + 4 * i], r[4 + 4 * i], r[5 + 4 * i]
    print(f"{t} s: stored {codes['bytes']} ad4 {a4['value'] >> 6} counts R46 {r46['bytes'][0]:#04x}")
