"""Hot start on the dyno (88 C, 700 rpm, 3 s), then free in neutral for 40 s: the module's desired
idle 0x015C (RPM / 16), the engine RPM, the stored-code bits 0x07E7-0x07F1, R2E (sync), LSO, the
HEGO-fault KAM byte 0x07E4 and R2C; then in gear (NDS 512 counts by gear 1 with the roller held at 0)."""
import tb, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
name = sys.argv[1] if len(sys.argv) > 1 else "idle_neutral"
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\n", "max_seconds": 60}]
snap = lambda: [{"cmd": "engine"}, tb.rb(0x15C), tb.rws(0x07E7, 11), tb.rb(0x2E), tb.rb(0x07E4), tb.rb(0x2C), {"cmd": "outputs", "last": 1}]
for i in range(8):
    cmds += [{"cmd": "run", "seconds": 5}] + snap()
r = tb.run(cmds, log=R + name + ".log")
i = 2
while i + 7 <= len(r):
    e, des, kam, r2e, hf, r2c, o = r[i + 1:i + 8]; i += 8
    print(f"t={e.get('time_s',0):.0f} rpm={e.get('rpm'):.0f} 0x015C={des['bytes'][0]} ({des['bytes'][0]*16} rpm) codes={kam['bytes']} R2E={r2e['bytes'][0]:02x} 07E4={hf['bytes'][0]:02x} R2C={r2c['bytes'][0]:02x} lso={o['lso']:02x}")
