"""DUCE channels at idle and part load on the bare bench (ad11 at 700: no self-test request):
the period and high-time words 0x0940-0x095F, and the strategy bytes that gate them."""
import tb, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
d = dict(tb.KAD); d[11] = 700; d[6] = 200
cmds = tb.ad(d) + [{"cmd": "set_hsi", "pins": 0}, {"cmd": "set_hsi_wave", "pin": 2, "hz": 154.0}, {"cmd": "run", "seconds": 6},
       {"cmd": "set_hsi_wave", "pin": 0, "hz": 30.0}, {"cmd": "run", "seconds": 20}, tb.rws(0x0940, 32), tb.rws(0x00DF, 1), tb.rws(0x00DE, 1), tb.rws(0x002A, 1)]
r = tb.run(cmds, log=R + "duce_idle.log")
w = tb.words(r[-4]); print("duce", [(hex(0x940 + 4 * i), w[2 * i], w[2 * i + 1]) for i in range(8)], "Rdf", hex(r[-3]['bytes'][0]), "Rde", hex(r[-2]['bytes'][0]), "R2a", hex(r[-1]['bytes'][0]))
