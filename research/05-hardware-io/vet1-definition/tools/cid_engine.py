"""CID from the engine plant (VET1 profile review): hot key start (90 C, intake 35 C), then every
5 s for 60 s R2E (Synflg bit 6, Sync_up_fuel bit 4, Fuel_in_sync bit 7), Synctr Rd1, the stored
codes (KAM 0x0758, 10 bytes) and LSO 5 (STO/MIL). Writes runs/cid_engine.log."""
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import vb
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "engine", "temperature": 90, "intake_air": 35},
        {"cmd": "routine", "text": "start\n", "max_seconds": 10}]
for i in range(12):
    cmds += [{"cmd": "run", "seconds": 5}, vb.rb(0x2E), vb.rb(0xD1), {"cmd": "read", "addr": "0x758", "len": 10}, vb.rb(0x46), {"cmd": "engine"}]
out = vb.run(cmds, log=os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "runs", "cid_engine.log"))
k = 3
for i in range(12):
    r = out[k:k + 6]; k += 6
    print(f"{r[0]['time_s']:5.1f} s  R2E {r[1]['bytes'][0]:02X}  Rd1 {r[2]['bytes'][0]:3}  KAM 0x0758 {r[3]['bytes']}  MIL {r[4]['bytes'][0] >> 5 & 1}  {r[5].get('rpm', 0):.0f} rpm {r[5].get('mode')}")
