"""Rev limit in neutral: hot start, 25 s free, then full throttle for 8 s; samples RPM, the limit
periods 0x04E6/0x04E8, Re7 (bit 0 above the second period), R4D (bit 3 injection cut), R9D (bit 4)."""
import tb, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
name = sys.argv[1] if len(sys.argv) > 1 else "revlimit_neutral"
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\nwait 25\nthrottle 100\nwait 2\n", "max_seconds": 60}]
for i in range(40):
    cmds += [{"cmd": "run", "seconds": 0.2}, {"cmd": "engine"}, tb.rw(0x4E6), tb.rw(0x4E8), tb.rb(0xE7), tb.rb(0x4D), tb.rb(0x9D)]
r = tb.run(cmds, log=R + name + ".log")
print(r[1].get('status'), r[1].get('reason'))
i = 2; lo = 1e9; hi = 0
while i + 6 <= len(r):
    e, a, b, re7, r4d, r9d = r[i + 1:i + 7]; i += 7
    rpm = e.get('rpm'); lo = min(lo, rpm); hi = max(hi, rpm)
    print(f"rpm={rpm:.0f} 0x04E6={a['value']} 0x04E8={b['value']} Re7={re7['bytes'][0]:02x} R4D={r4d['bytes'][0]:02x} R9D={r9d['bytes'][0]:02x}")
print("range", round(lo), round(hi))
