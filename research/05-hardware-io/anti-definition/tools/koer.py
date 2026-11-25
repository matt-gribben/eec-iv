"""KOER on the engine plant: hot start from the key, 30 s of idle, then STI grounded for 60 s;
R2A, RPM and the code blocks.
python3 koer.py [NAME [KEY=VALUE ...]]  (KEY=VALUE replaces a [bench] value, as koeo_var.py)"""
import tb, sys, os, re, shutil, tempfile, json
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
SRC = tb.WT + "/research/09-calibrations/GHAJ0"
name = sys.argv[1] if len(sys.argv) > 1 else "koer_engine"
edits = dict(a.split("=", 1) for a in sys.argv[2:])
rom = tb.ROM
if edits:
    d = tempfile.mkdtemp(prefix="antivar-")
    dst = os.path.join(d, "GHAJ0"); os.makedirs(dst + "/roms")
    shutil.copy(SRC + "/code.sig", dst); shutil.copy(SRC + "/roms/ANTI.bin", dst + "/roms")
    lines = open(SRC + "/ledger.toml").read().split("\n")
    for k, v in edits.items():
        hit = [i for i, l in enumerate(lines) if l.split("=")[0].strip() == k]
        assert hit, k
        lines[hit[-1]] = re.sub(r"v = .*?, label", "v = " + v + ", label", lines[hit[-1]], count=1)
    open(dst + "/ledger.toml", "w").write("\n".join(lines))
    rom = dst + "/roms/ANTI.bin"
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\n", "max_seconds": 60}, tb.rb(0x2A), tb.rws(0x0758, 11),
        {"cmd": "routine", "text": "sti ground\nwait 60\n", "max_seconds": 80}, tb.rb(0x2A), {"cmd": "engine"}, {"cmd": "codes"}]
r = tb.run(cmds, rom=rom, log=R + name + ".log")
if edits:
    txt = open(R + name + ".log").read()
    open(R + name + ".log", "w").write("# ledger [bench] changed: " + json.dumps(edits) + "\n" + txt)
print("before: R2A %02x codes %s" % (r[2]["bytes"][0], r[3]["bytes"]))
print("after: R2A %02x rpm %.0f" % (r[5]["bytes"][0], r[6]["rpm"]))
for b in r[7]["blocks"]: print("  block", b['class'], round(b['start_s'], 1), b['codes'])
