"""KOEO on the bench with one change to the ledger's [bench] (a copy of the strategy folder in a
scratch directory, the ROM beside it), or with A/D or HSI changes before the routine.
python3 koeo_var.py NAME [KEY=VALUE ...] [adN=counts] [hsi=levels]
KEY=VALUE replaces the [bench] line that starts with KEY (VALUE is the TOML after '=')."""
import tb, sys, os, re, shutil, tempfile, json
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
SRC = tb.WT + "/research/09-calibrations/CZAW0-e708e5b1"
name = sys.argv[1]; edits = {}; pre = []
for a in sys.argv[2:]:
    k, v = a.split("=", 1)
    if k.startswith("ad") and k[2:].isdigit(): pre.append({"cmd": "set_ad", "channel": int(k[2:]), "counts": int(v, 0)})
    elif k == "hsi": pre.append({"cmd": "set_hsi", "pins": int(v, 0)})
    else: edits[k] = v
rom = tb.ROM
if edits:
    d = tempfile.mkdtemp(prefix="t4j1var-")
    dst = os.path.join(d, "CZAW0-e708e5b1"); os.makedirs(dst + "/roms")
    shutil.copy(SRC + "/code.sig", dst); shutil.copy(SRC + "/roms/T4J1.BIN", dst + "/roms")
    lines = open(SRC + "/ledger.toml").read().split("\n")
    for k, v in edits.items():
        hit = [i for i, l in enumerate(lines) if l.split("=")[0].strip() == k]
        assert hit, k
        lines[hit[-1]] = re.sub(r"v = .*?, label", "v = " + v + ", label", lines[hit[-1]], count=1)
    open(dst + "/ledger.toml", "w").write("\n".join(lines))
    rom = dst + "/roms/T4J1.BIN"
cmds = [{"cmd": "plant", "plant": "bench"}] + pre + [{"cmd": "routine", "max_seconds": 600, "builtin": "koeo"}, {"cmd": "codes"}]
r = tb.run(cmds, rom=rom, log=R + name + ".log")
if edits:
    txt = open(R + name + ".log").read()
    open(R + name + ".log", "w").write("# ledger [bench] changed: " + json.dumps(edits) + "\n" + txt)
for x in r:
    if x['cmd'] == 'codes': print(name, [b['codes'] for b in x['blocks'] if b['class'] == 'fast'][:1])
    elif not x.get('ok'): print(name, x)
