"""Cold start on the engine plant from the starter: ambient and engine at TEMP, the starter held
until the engine runs, sampled every 0.25 s for SECS: plant RPM, mode, λ, the module's pulse and
flags. python3 cold.py NAME TEMP SECS"""
import tb, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
name, temp, secs = sys.argv[1], sys.argv[2], float(sys.argv[3])
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "routine", "text": f"ambient {temp}\nengine-temp {temp}\nwarmup 1\nstart\n", "max_seconds": 15}]
n = int(secs / 0.25)
for i in range(n):
    cmds += [{"cmd": "run", "seconds": 0.25}, {"cmd": "engine"}, {"cmd": "a9l_readings"}, tb.rb(0xDA), tb.rw(0x032E)]
r = tb.run(cmds, log=R + name + ".log")
print(r[1].get('status'), [l['text'] for l in r[1].get('log', [])][-3:])
i = 2; t = 0
while i + 4 < len(r) + 1 and i + 4 <= len(r):
    e, a, da, lam = r[i + 1], r[i + 2], r[i + 3], r[i + 4]; i += 5; t += 0.25
    print(f"{t:5.2f} rpm {e['rpm']:6.0f} {e['mode']:5} stalled {e.get('stalled')} λ {[round(x, 2) for x in e['lambda']]} pw {a.get('pw_ms'):.2f} Rda {da['bytes'][0]:02x} lambse {lam['value']/32768:.3f} spk {a.get('spark_adv')}")
