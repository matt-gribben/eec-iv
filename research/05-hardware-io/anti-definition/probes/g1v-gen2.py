# g1v: second-round probes (BP capture repeatability, 0x02DC accumulator, C584/C902 Y pokes)
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "g1v-gen.py")).read().split("# v1:")[0])
c = []
for h in (152, 155, 157, 158):
    for d in (0.012, 0.02):
        c += [{"cmd": "set_ad", "channel": 1, "counts": 512}, {"cmd": "set_pip_rpm", "rpm": 0, "pips_per_rev": 2},
              {"cmd": "set_hsi_wave", "pin": 2, "hz": 0}, {"cmd": "reset"}, run(d), hz2(h)]
        for t in (1, 2, 4, 6):
            c += [run(1 if t == 1 else t - prev)] if False else []
        c += [run(1.0)] + rd("h%d_%g_1s" % (h, d), (0x02F8, 0x041C, 0x02FC, 0x0066), (0x00AD, 0x0757))
        c += [run(5.5)] + rd("h%d_%g_6s" % (h, d), (0x02F8, 0x041C, 0x02FC, 0x0756), (0x00AD, 0x0757, 0x0744))
W("g1v-bp2.jsonl", c)
# 0x02DC accumulator at WOT 200 Hz, then 0xC71F poke effect before and after saturation
c = base() + idle() + wot() + [hz2(200)]
for i in range(14):
    c += [run(1.0)] + rd("acc%02d" % (i + 1), (0x02DC, 0x02E0, 0x02EA, 0x02E4, 0x02F0), (0x0024,))
c += [hz2(140), run(3)] + rd("acc_140_3s", (0x02DC, 0x02E0, 0x02F0), (0x0024,))
c += [hz2(140), run(5)] + rd("acc_140_8s", (0x02DC, 0x02E0, 0x02F0), (0x0024,))
W("g1v-acc.jsonl", c)
# C584 Y-only poke at 250 Hz; C90E Y poke after restore
c = base() + idle() + wot() + [hz2(225), run(8), {"cmd": "snapshot", "name": "o"}]
c += [{"cmd": "restore", "name": "o"}, {"cmd": "poke_cal", "addr": "0xC586", "bytes": [255, 255]},
      {"cmd": "poke_cal", "addr": "0xC58A", "bytes": [255, 255]}, hz2(250), run(3)]
c += rd("o250_yff", (0x02F0, 0x02E6), (0x00EB, 0x002C)) + [outp("o250_yff")]
c += [{"cmd": "restore", "name": "o"}, hz2(250), run(3)] + rd("o250_plain", (0x02F0, 0x02E6), (0x00EB, 0x002C)) + [outp("o250_plain")]
c += base() + [{"cmd": "set_pip_rpm", "rpm": 200, "pips_per_rev": 2}, run(1), {"cmd": "snapshot", "name": "c"}]
for bp in (140, 200):
    c += [{"cmd": "restore", "name": "c"}, {"cmd": "poke_cal", "addr": "0xC90F", "bytes": [80]}, {"cmd": "poke_cal", "addr": "0xC911", "bytes": [80]},
          {"cmd": "write_ram", "addr": "0x0757", "bytes": [bp]}, run(0.3)] + rd("cY80_%d" % bp, (0x0382,), (0x0757,))
W("g1v-pk.jsonl", c)
