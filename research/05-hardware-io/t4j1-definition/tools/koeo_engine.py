"""KOEO under the engine plant: stop, key cycle, STI grounded, 57 s; prints the code blocks."""
import tb
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "routine", "text": "stop\nwait 2\nkey cycle\nsti ground\nwait 57\n", "max_seconds": 70}, {"cmd": "codes"}]
for x in tb.run(cmds, log=R + "koeo_engine.log"):
    if x['cmd'] == 'codes': print([(b['class'], b['codes']) for b in x['blocks']])
