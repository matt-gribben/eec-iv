# g1v: skeptic verification scripts for group g1 (boost loop and HSI2)
import json, os
D = os.path.dirname(os.path.abspath(__file__))
def W(name, cmds):
    with open(os.path.join(D, name), "w") as f:
        for c in cmds: f.write(json.dumps(c) + "\n")

def base(keyon_hz=153, keyon_s=6.0):
    return [
        {"cmd": "set_ad", "channel": 1, "counts": 512},
        {"cmd": "set_ad", "channel": 2, "counts": 700},
        {"cmd": "set_ad", "channel": 8, "counts": 130},
        {"cmd": "set_ad", "channel": 9, "counts": 560},
        {"cmd": "set_ad", "channel": 7, "counts": 180},
        {"cmd": "set_ad", "channel": 6, "counts": 130},
        {"cmd": "set_ad", "channel": 11, "counts": 200},
        {"cmd": "set_hsi_wave", "pin": 5, "hz": 0},
        {"cmd": "set_pip_rpm", "rpm": 0, "pips_per_rev": 2},
        {"cmd": "set_hsi_wave", "pin": 2, "hz": 0},
        {"cmd": "reset"},
        {"cmd": "run", "seconds": 0.012},
        {"cmd": "set_hsi_wave", "pin": 2, "hz": keyon_hz},
        {"cmd": "run", "seconds": keyon_s},
    ]

def rd(tag, words=(), bytes_=()):
    out = []
    for a in words: out.append({"cmd": "read_word", "addr": "0x%04X" % a, "id": "%s:w%04X" % (tag, a)})
    for a in bytes_: out.append({"cmd": "read", "addr": "0x%04X" % a, "id": "%s:b%04X" % (tag, a)})
    return out

def idle(): return [{"cmd": "set_pip_rpm", "rpm": 900, "pips_per_rev": 2}, {"cmd": "run", "seconds": 5}]
def part(): return [{"cmd": "set_pip_rpm", "rpm": 2500, "pips_per_rev": 2}, {"cmd": "set_hsi_wave", "pin": 5, "hz": 110},
                    {"cmd": "set_ad", "channel": 7, "counts": 380}, {"cmd": "set_ad", "channel": 6, "counts": 300}]
def wot(): return [{"cmd": "set_pip_rpm", "rpm": 4500, "pips_per_rev": 2}, {"cmd": "set_hsi_wave", "pin": 5, "hz": 150},
                   {"cmd": "set_ad", "channel": 7, "counts": 920}, {"cmd": "set_ad", "channel": 6, "counts": 850}]
def hz2(h): return {"cmd": "set_hsi_wave", "pin": 2, "hz": h}
def run(s): return {"cmd": "run", "seconds": s}
def outp(tag): return {"cmd": "outputs", "last": 3000, "id": tag}
BOOST = (0x02E0, 0x02E4, 0x02E8, 0x02E2, 0x02E6, 0x02F0, 0x02DC)

# v1: key-on BP capture; independent frequencies (150, 155, 162) and early/late start
c = []
for h in (150, 155, 162):
    c += base(h, 7.0) + rd("k%d" % h, (0x0756, 0x02F8, 0x041C), (0x0757, 0x00AD, 0x0744))
    c += [hz2(200)] + idle() + [hz2(225), run(3)] + rd("k%d_run225" % h, (0x0756, 0x02F8), (0x0757,))
for st in (2.0, 6.0):
    c += base(150, st) + [{"cmd": "set_pip_rpm", "rpm": 900, "pips_per_rev": 2}, run(8)]
    c += rd("st%.0f" % st, (0x0756, 0x0066), (0x0757, 0x00AD, 0x0744))
# BP-sensor mode: 0xC4D8 = 0, does 0x0757 then follow running HSI2?
c += [{"cmd": "poke_cal", "addr": "0xC4D8", "bytes": [0]}] + base(150, 7.0) + rd("m0_k150", (0x0756,), (0x0757,))
c += [hz2(200)] + idle() + rd("m0_run200", (0x0756, 0x02F0, 0x031C), (0x0757,))
c += [{"cmd": "undo_edits", "last": 1}]
W("g1v-bp.jsonl", c)

# v2: WOT boost tables and gains
c = base() + idle() + wot() + [hz2(200), run(8), {"cmd": "snapshot", "name": "w"}, run(3)]
c += rd("w_base", BOOST, (0x0024, 0x00EB)) + [outp("w_base"), {"cmd": "lookups", "id": "w_lookups"}]
for tag, pk in (("w_c71f0", [("0xC71F", [0] * 99)]), ("w_c64e0", [("0xC64E", [0] * 110)]),
                ("w_c782ff", [("0xC782", [255] * 4)]), ("w_pgain2", [("0xC4FC", [0x66, 0x06])]),
                ("w_imax4000", [("0xC4F6", [0xA0, 0x0F])])):
    c += [{"cmd": "restore", "name": "w"}]
    c += [{"cmd": "poke_cal", "addr": a, "bytes": b} for a, b in pk]
    c += [run(3)] + rd(tag, BOOST, (0x0024, 0x00EB)) + [outp(tag), {"cmd": "undo_edits", "last": len(pk)}]
# part throttle: 0xC71F zero must not matter; 0xC64E zero must
c += base() + idle() + part() + [hz2(200), run(8), {"cmd": "snapshot", "name": "p"}, run(3)]
c += rd("p_base", BOOST, (0x0024, 0x00EB)) + [outp("p_base"), {"cmd": "lookups", "id": "p_lookups"}]
for tag, pk in (("p_c71f0", [("0xC71F", [0] * 99)]), ("p_c64e0", [("0xC64E", [0] * 110)])):
    c += [{"cmd": "restore", "name": "p"}] + [{"cmd": "poke_cal", "addr": a, "bytes": b} for a, b in pk]
    c += [run(3)] + rd(tag, BOOST, (0x0024, 0x00EB)) + [outp(tag), {"cmd": "undo_edits", "last": 1}]
W("g1v-boost.jsonl", c)

# v3: Re6.4 / 0xD878; v4: Rb0 -> DCO0
c = []
for v in (13, 14, 12):
    c += [{"cmd": "poke_cal", "addr": "0xD878", "bytes": [v]}] + base() + idle() + part() + [hz2(200), run(8)]
    c += rd("d%d" % v, (0x02E0, 0x00B0, 0x0940, 0x0942), (0x00E6,)) + [outp("d%d" % v), {"cmd": "undo_edits", "last": 1}]
c += base() + idle() + rd("i_idle", (0x00B0, 0x0940, 0x0942))
c += part() + [hz2(200), run(5)] + rd("i_part", (0x00B0, 0x0940, 0x0942))
c += [{"cmd": "poke_cal", "addr": "0xD25E", "bytes": [128] * 60}, run(3)] + rd("i_d25e128", (0x00B0, 0x0940, 0x0942))
c += [{"cmd": "undo_edits", "last": 1}]
W("g1v-cfg.jsonl", c)

# v5: 0xC902 decode
c = base() + [{"cmd": "set_pip_rpm", "rpm": 200, "pips_per_rev": 2}, run(1), {"cmd": "snapshot", "name": "c"}]
for bp in (255, 200, 170, 160, 159, 150, 140, 128, 127, 60):
    c += [{"cmd": "restore", "name": "c"}, {"cmd": "write_ram", "addr": "0x0757", "bytes": [bp]}, run(0.3)]
    c += rd("c%d" % bp, (0x0382,), (0x0757,))
c += [{"cmd": "poke_cal", "addr": "0xC90F", "bytes": [80]}, {"cmd": "poke_cal", "addr": "0xC911", "bytes": [80]}]
for bp in (140, 200):
    c += [{"cmd": "restore", "name": "c"}, {"cmd": "write_ram", "addr": "0x0757", "bytes": [bp]}, run(0.3)]
    c += rd("cY80_%d" % bp, (0x0382,), (0x0757,))
c += [{"cmd": "undo_edits", "last": 2}, {"cmd": "read", "addr": "0xC902", "len": 20, "id": "c902bytes"}]
W("g1v-c902.jsonl", c)

# v6: overboost cut, and whether 0xC584 governs it
c = base() + idle() + wot() + [hz2(225), run(8), {"cmd": "snapshot", "name": "o"}]
for h in (230, 240, 250):
    c += [{"cmd": "restore", "name": "o"}, hz2(h), run(3)] + rd("o%d" % h, (0x02F0, 0x02E4, 0x02E6, 0x0238), (0x00EB, 0x002C, 0x00D6)) + [outp("o%d" % h)]
c += [{"cmd": "restore", "name": "o"}, {"cmd": "poke_cal", "addr": "0xC584", "bytes": [255] * 8}, hz2(250), run(3)]
c += rd("o250_c584ff", (0x02F0, 0x02E4, 0x02E6, 0x0238), (0x00EB, 0x002C, 0x00D6)) + [outp("o250_c584ff"), {"cmd": "undo_edits", "last": 1}]
# return from overboost: 250 Hz 3 s then back to 200 Hz 3 s
c += [{"cmd": "restore", "name": "o"}, hz2(250), run(3), hz2(200), run(3)] + rd("o250to200", (0x02F0, 0x0238), (0x00EB, 0x002C, 0x00D6)) + [outp("o250to200")]
W("g1v-ob.jsonl", c)
