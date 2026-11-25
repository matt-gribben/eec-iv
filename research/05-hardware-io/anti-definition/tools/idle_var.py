"""Hot start and 60 s of idle on the engine plant with one change to the ledger (as koeo_var.py):
the stored-code bytes and the fault counters 0x017C-0x01CB. python3 idle_var.py NAME KEY=VALUE..."""
import tb, sys, os, re, shutil, tempfile, json
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
SRC = tb.WT + "/research/09-calibrations/GHAJ0"
name = sys.argv[1]; edits = dict(a.split("=", 1) for a in sys.argv[2:])
d = tempfile.mkdtemp(prefix="antivar-"); dst = os.path.join(d, "GHAJ0"); os.makedirs(dst + "/roms")
shutil.copy(SRC + "/code.sig", dst); shutil.copy(SRC + "/roms/ANTI.bin", dst + "/roms")
lines = open(SRC + "/ledger.toml").read().split("\n")
for k, v in edits.items():
    hit = [i for i, l in enumerate(lines) if l.split("=")[0].strip() == k]
    lines[hit[-1]] = re.sub(r"v = .*?, label", "v = " + v + ", label", lines[hit[-1]], count=1)
open(dst + "/ledger.toml", "w").write("\n".join(lines))
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\nwait 60\n", "max_seconds": 90}, tb.rws(0x0758, 11), tb.rws(0x017C, 0x50)]
r = tb.run(cmds, rom=dst + "/roms/ANTI.bin", log=R + name + ".log")
txt = open(R + name + ".log").read(); open(R + name + ".log", "w").write("# ledger changed: " + json.dumps(edits) + "\n" + txt)
print(name, r[1].get('status'), "stored", r[2]['bytes'], "counters", {hex(0x17C + i): v for i, v in enumerate(r[3]['bytes']) if v})
