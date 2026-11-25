"""Drive eec-bench on VET1: vb.run(cmds) -> list of responses."""
import json, subprocess, os
WT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../.."))
BENCH = WT + "/emulator/target/release/eec-bench"
ROM = WT + "/research/09-calibrations/50a1cbf8/roms/VET1.BIN"
KAD = {1: 0x200, 2: 0x200, 3: 0x100, 4: 0x20, 6: 0x10, 7: 0xB0, 8: 0x8C, 9: 0x268, 10: 0x100, 11: 0x20, 12: 0x60}

def run(cmds, rom=ROM, log=None):
    lines = "\n".join(json.dumps(c) for c in cmds) + "\n"
    p = subprocess.run([BENCH, rom], input=lines, capture_output=True, text=True)
    out = [json.loads(l) for l in p.stdout.splitlines() if l.strip()]
    if log:
        with open(log, "w") as f:
            f.write("# eec-bench VET1.BIN, requests then responses\n")
            for c in cmds: f.write("> " + json.dumps(c) + "\n")
            for r in out: f.write("< " + json.dumps(r) + "\n")
    return out[1:]  # drop the load response

def ad(d=KAD):
    return [{"cmd": "set_ad", "channel": ch, "counts": v} for ch, v in sorted(d.items())]

def rb(addr):
    return {"cmd": "read", "addr": hex(addr), "len": 1}
def rw(addr):
    return {"cmd": "read_word", "addr": hex(addr)}
