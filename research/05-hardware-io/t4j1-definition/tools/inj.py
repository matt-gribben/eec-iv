"""Injector flow the module assumes: at steady PIP speeds and MAF counts (STI open, ACT at 20 C by
the thermistor function), fuel per injection = air per cylinder / (14.64 x Lambse), against the
pulse 2 x 0x02D4 ticks of 2.4 us. Reads 0x0384 (slope), 0x0386 (breakpoint fuel), 0x0382, 0x0388."""
import tb
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
rows = []
cmds = []
for rpm, maf in ((1000, 0x0C0), (1500, 0x100), (2500, 0x160), (3500, 0x1C0)):
    d = dict(tb.KAD); d[11] = 900; d[4] = 900; d[6] = maf; d[9] = 560; d[8] = 130; d[7] = 300
    cmds += tb.ad(d) + [{"cmd": "set_pip_rpm", "rpm": rpm, "pips_per_rev": 3}, {"cmd": "run", "seconds": 8}]
    cmds += [tb.rw(a) for a in (0x2D4, 0x2D8, 0x31C, 0x384, 0x386, 0x382, 0x388, 0xAA, 0x38A)] + [tb.rb(0xAE)]
r = tb.run(cmds, log=R + "inj_flow.log")
vals = [x for x in r if x['cmd'] in ('read_word', 'read')]
for i in range(0, len(vals), 10):
    pw, lam, maf, s, bp, s2, off, raa, fuel = [v['value'] for v in vals[i:i + 9]]
    act = vals[i + 9]['bytes'][0]
    rpm = raa / 4
    air_g = maf * 0.3168 / 3.6 / (rpm / 60 * 3)  # g per intake (kg/h -> g/s; 3 intakes per rev)
    fuel_g = air_g / (14.64 * lam / 32768)
    secs = 2 * pw * 2.4e-6
    print(f"rpm {rpm:.0f} maf {maf} lam {lam/32768:.3f} act {act*2}F 0x02D4 {pw} 0x038A {fuel} slope 0x0384 {s} bp 0x0386 {bp} 0x0382 {s2} 0x0388 {off}: air {air_g*1000:.1f} mg fuel {fuel_g*1000:.2f} mg pulse {secs*1000:.3f} ms -> {fuel_g/secs:.3f} g/s")
