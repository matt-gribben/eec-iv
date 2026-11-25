"""EGO direction: warm at 1500 rpm (3 PIPs per revolution) with both sensors at 1000 counts, then
channel CH alternates between LO and 1000 counts every 0.5 s; prints Re2.4 (open loop), Lambse1
0x02D8, Lambse2 0x02DA, Rea, Reb (bank HEGO bits) and Ree (STI bit 7). python3 ego.py LO CH"""
import tb, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
lo = int(sys.argv[1]); ch = int(sys.argv[2])
d = dict(tb.KAD); d[11] = 1000; d[4] = 1000; d[6] = 0x100; d[8] = 130; d[9] = 560
snap = [tb.rb(0xE2), tb.rw(0x2D8), tb.rw(0x2DA), tb.rb(0xEA), tb.rb(0xEB), tb.rb(0xEE)]
cmds = tb.ad(d) + [{"cmd": "set_pip_rpm", "rpm": 1500, "pips_per_rev": 3}, {"cmd": "run", "seconds": 60}] + snap
n = 1
for i in range(8):
    v = lo if i % 2 == 0 else 1000
    cmds += [{"cmd": "set_ad", "channel": ch, "counts": v}, {"cmd": "run", "seconds": 0.5}] + snap; n += 1
r = [x for x in tb.run(cmds, log=R + f"ego_{ch}_{lo}.log") if x['cmd'] in ('read', 'read_word')]
for i in range(n):
    v = [x.get('bytes', [x.get('value')])[0] for x in r[i * 6:(i + 1) * 6]]
    print(f"Re2={v[0]:02x} L1={v[1]/32768:.3f} L2={v[2]/32768:.3f} Rea={v[3]:02x} Reb={v[4]:02x} Ree={v[5]:02x}")
