"""The hot engine start of eng1.py with the plant not driving CID (hsi:6): a copy of the strategy
folder in a scratch directory whose [plant] driven_hsi leaves cid out, the ROM beside it.
python3 nocid.py NAME [SECONDS]
Logs every 5 s the plant, the module's readings, the phase, R2E (sync: 0x50 set by CID's handler
0x665F), R2C (faults) and the stored-code bytes 0x07E7..0x07F1."""
import tb, sys, os, shutil, tempfile
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
SRC = tb.WT + "/research/09-calibrations/CZAW0-e708e5b1"
name = sys.argv[1]; secs = int(sys.argv[2]) if len(sys.argv) > 2 else 60
d = tempfile.mkdtemp(prefix="t4j1nocid-")
dst = os.path.join(d, "CZAW0-e708e5b1"); os.makedirs(dst + "/roms")
shutil.copy(SRC + "/code.sig", dst); shutil.copy(SRC + "/roms/T4J1.BIN", dst + "/roms")
txt = open(SRC + "/ledger.toml").read()
old = 'driven_hsi         = { v = ["pip", "bp", "vss", "cid", "idm"], label'
assert old in txt
open(dst + "/ledger.toml", "w").write(txt.replace(old, 'driven_hsi         = { v = ["pip", "bp", "vss", "idm"], label'))
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\n", "max_seconds": 60}]
for i in range(secs // 5):
    cmds += [{"cmd": "run", "seconds": 5}, {"cmd": "engine"}, {"cmd": "a9l_readings"}, {"cmd": "phase"}, tb.rb(0x2E), tb.rb(0x2C), tb.rws(0x07E7, 11)]
r = tb.run(cmds, rom=dst + "/roms/T4J1.BIN", log=R + name + ".log")
txt = open(R + name + ".log").read()
open(R + name + ".log", "w").write("# ledger [plant] driven_hsi without cid\n" + txt)
print(r[0].get('ok'), r[0].get('error'))
rt = r[1]; print('routine', rt.get('status'), rt.get('reason'), rt.get('error'))
i = 2
while i + 7 <= len(r):
    e, a, p, s, f, c = r[i + 1], r[i + 2], r[i + 3], r[i + 4], r[i + 5], r[i + 6]; i += 7
    if not e.get('ok'): print(e); break
    print(f"t={e.get('time_s', 0):.0f} rpm={e.get('rpm'):.0f} mode={e.get('mode')} stalled={e.get('stalled')} | mod rpm={a.get('rpm')} cl={a.get('closed_loop')} synced={a.get('synced')} pw={a.get('pw_ms')} | phase={p.get('phase')} | R2E={s['bytes'][0]:#04x} R2C={f['bytes'][0]:#04x} stored={c['bytes']}")
