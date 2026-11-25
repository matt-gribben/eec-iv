"""Drive eec-bench on T4J1: vb.run(cmds) -> list of responses."""
import json, subprocess, os
WT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../.."))
BENCH = WT + "/emulator/target/release/eec-bench"
ROM = WT + "/research/09-calibrations/CZAW0-e708e5b1/roms/T4J1.BIN"
KAD = {0: 512, 1: 512, 2: 512, 3: 256, 4: 480, 5: 512, 6: 16, 7: 180, 8: 512, 9: 512, 10: 256, 11: 500, 12: 96}

def run(cmds, rom=ROM, log=None):
    lines = "\n".join(json.dumps(c) for c in cmds) + "\n"
    p = subprocess.run([BENCH, rom], input=lines, capture_output=True, text=True)
    out = [json.loads(l) for l in p.stdout.splitlines() if l.strip()]
    if log:
        with open(log, "w") as f:
            f.write("# eec-bench T4J1.BIN, requests then responses\n")
            for c in cmds: f.write("> " + json.dumps(c) + "\n")
            for r in out: f.write("< " + json.dumps(r) + "\n")
    return out[1:]  # drop the load response

def ad(d=KAD):
    return [{"cmd": "set_ad", "channel": ch, "counts": v} for ch, v in sorted(d.items())]

def rb(addr):
    return {"cmd": "read", "addr": hex(addr), "len": 1}
def rw(addr):
    return {"cmd": "read_word", "addr": hex(addr)}

def rws(addr, n):
    return {"cmd": "read", "addr": hex(addr), "len": n}

def words(resp):
    b = resp["bytes"]
    return [b[i] | b[i + 1] << 8 for i in range(0, len(b) - 1, 2)]
