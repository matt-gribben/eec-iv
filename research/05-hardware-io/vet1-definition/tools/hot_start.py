"""Hot start from the key alone with the UI's Hot settings (coolant 90 C, intake air 35 C), the
idle-air terms every 2 s for 80 s (VET1 profile review). Writes runs/<name>.log.
Usage: python3 tools/hot_start.py hot_start_valve   (the ledger as it is)
The log hot_start_linear was taken the same way with the ledger's [plant] isc_flow line removed
(the plant's valve then flows in proportion to its duty)."""
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import vb
name = sys.argv[1] if len(sys.argv) > 1 else "hot_start_valve"
W = [0x014E, 0x014C, 0x0438, 0x00B2, 0x0316, 0x07BA]
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "engine", "temperature": 90, "intake_air": 35},
        {"cmd": "routine", "text": "start\n", "max_seconds": 10}]
for i in range(40):
    cmds.append({"cmd": "run", "seconds": 2})
    cmds += [vb.rw(a) for a in W]
    cmds += [vb.rb(0x2E), vb.rb(0x69), {"cmd": "engine"}]
out = vb.run(cmds, log=os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "runs", name + ".log"))
k = 3
print("t      rpm   mode  Rdes(014E) err(014C) int(0438) Rb2(00B2) dem(0316) KAM(07BA) R2E R69")
for i in range(40):
    blk = out[k:k + 1 + len(W) + 3]; k += 1 + len(W) + 3
    ws = [b["value"] for b in blk[1:1 + len(W)]]
    s16 = lambda v: v - 65536 if v > 32767 else v
    e = blk[-1]
    print(f"{blk[0]['time_s']:6.1f} {e.get('rpm', 0):5.0f} {e.get('mode'):5} {ws[0]:6} {s16(ws[1]):6} {s16(ws[2]):6} {ws[3]:6} {ws[4]:6} {s16(ws[5]):6} {blk[-3]['bytes'][0]:02X} {blk[-2]['bytes'][0]:02X}")
