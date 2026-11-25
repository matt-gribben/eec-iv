"""Held on the dyno with the throttle half open, 10 s at one speed per fresh start: the stored-code
bytes 0x0758-0x0762, the IDM words 0x02D0-0x02D2 and Rd8. python3 highrpm.py RPM..."""
import tb, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
for rpm in [int(a) for a in sys.argv[1:]]:
    cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "routine", "text": f"ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nwait 25\nhold {rpm}\nthrottle 50\nwait 10\n", "max_seconds": 60}, tb.rws(0x0758, 11), tb.rb(0xD8), tb.rws(0x017C, 0x50)]
    r = tb.run(cmds, log=R + f"hold_{rpm}.log")
    cnt = r[4]['bytes']; nz = {hex(0x17C + i): v for i, v in enumerate(cnt) if v}
    print(rpm, "stored", r[2]['bytes'], "Rd8 %02x" % r[3]['bytes'][0], "fault counters", nz)
