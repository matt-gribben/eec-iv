"""KOER on the engine plant: hot start from the key, 30 s of idle, then STI grounded for 60 s;
R2A, RPM and the code blocks."""
import tb, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\n", "max_seconds": 60}, tb.rb(0x2A), tb.rws(0x0758, 11),
        {"cmd": "routine", "text": "sti ground\nwait 60\n", "max_seconds": 80}, tb.rb(0x2A), {"cmd": "engine"}, {"cmd": "codes"}]
r = tb.run(cmds, log=R + "koer_engine.log")
print("before: R2A %02x codes %s" % (r[2]["bytes"][0], r[3]["bytes"]))
print("after: R2A %02x rpm %.0f" % (r[5]["bytes"][0], r[6]["rpm"]))
for b in r[7]["blocks"]: print("  block", b['class'], round(b['start_s'], 1), b['codes'])
