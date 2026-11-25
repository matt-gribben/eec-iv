"""Cold start at -7 C from the key, warm-up at 10x (the cold-start routine's settings), the idle and
its idle-air terms every 5 s for 130 s (VET1 profile review). Writes runs/cold_warmup.log."""
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import vb
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "engine", "ambient": -7, "temperature": -7},
        {"cmd": "routine", "text": "start\n", "max_seconds": 20}, {"cmd": "engine", "warmup_rate": 10}]
for i in range(26):
    cmds += [{"cmd": "run", "seconds": 5}, vb.rw(0x438), vb.rw(0x7BA), vb.rw(0x316), vb.rw(0x14C), {"cmd": "engine"}]
out = vb.run(cmds, log=os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "runs", "cold_warmup.log"))
s16 = lambda v: v - 65536 if v > 32767 else v
k = 4
for i in range(26):
    r = out[k:k + 6]; k += 6; e = r[5]
    print(f"{r[0]['time_s']:6.1f} s {e['rpm']:5.0f} rpm  ECT {e['ect_c']:5.1f} C  air {e['airflow_kgh']:5.1f} kg/h  ISC {e['isc_duty']:5.1f} %  0x0438 {s16(r[1]['value']):5}  0x07BA {s16(r[2]['value']):5}  0x0316 {r[3]['value']:5}  0x014C {s16(r[4]['value']):5}")
