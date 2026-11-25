"""Fmem at hot idle on the engine plant: Rdc (the failure-mode flags) and Re0 after a hot start and
30 s of idle."""
import tb
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "routine", "text": "ambient 20\nengine-temp 88\nstart\nwait 30\n", "max_seconds": 40}, tb.rb(0xDC), tb.rb(0xE0), {"cmd": "engine"}]
r = tb.run(cmds, log=R + "fmem_idle.log")
print("fmem_idle: Rdc %#04x Re0 %#04x rpm %.0f" % (r[2]["bytes"][0], r[3]["bytes"][0], r[4]["rpm"]))
