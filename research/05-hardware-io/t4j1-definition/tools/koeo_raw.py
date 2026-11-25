"""KOEO on the bare bench (no ledger profile): T4J1's section 11 inputs, then the code buffer 0x06B2,
R2A and the LSO 5 pulse train. python3 koeo_raw.py NAME SECONDS [adN=counts] [waveN=hz] [hsi=levels]"""
import tb, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
name = sys.argv[1]; secs = float(sys.argv[2]); kv = dict(a.split('=') for a in sys.argv[3:])
d = dict(tb.KAD); extra = []; waves = {2: 159.0, 7: 5000.0}
for k, v in kv.items():
    if k.startswith('ad'): d[int(k[2:])] = int(v, 0)
    elif k == 'hsi': extra.append({"cmd": "set_hsi", "pins": int(v, 0)})
    elif k.startswith('wave'): waves[int(k[4:])] = float(v)
    elif k.startswith('ram'): a, b = v.split(':'); extra.append({"cmd": "write_ram", "addr": a, "bytes": [int(b, 0)]})
cmds = tb.ad(d) + [{"cmd": "set_hsi", "pins": 0}] + [{"cmd": "set_hsi_wave", "pin": p, "hz": hz} for p, hz in waves.items() if hz > 0] + extra
cmds += [{"cmd": "run", "seconds": secs}, tb.rb(0x2A), tb.rws(0x06B2, 20), tb.rws(0x07E7, 11), {"cmd": "outputs", "last": 4000}]
r = tb.run(cmds, log=R + name + ".log")
bad = [x for x in r if not x.get("ok")]
if bad: print(bad[:3])
o = r[-1]; ch = o["lso_changes"]
ev = []; prev = None
for c in ch:
    b = (c['value'] >> 5) & 1
    if b != prev: ev.append((c['t'], b)); prev = b
s = [f"{'H' if ev[i][1] else 'L'}{ev[i+1][0]-ev[i][0]:.2f}" for i in range(len(ev) - 1)]
print(name, "R2A=%02x" % r[-4]['bytes'][0], "buf", [hex(w) for w in tb.words(r[-3])], "kam", r[-2]['bytes'])
print(' '.join(s))
