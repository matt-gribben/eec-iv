"""Hot start on the engine plant, then every 5 s the closed-loop flags: R69 (R69.5 open-loop),
Re9 (.1 HEGO fault, .2 Wrmego), Rdb (.4 open-loop fuel), 0x024A-0x024C, Rd8, Rc1, Re2, R24, R25,
Rae, Re3, R87, Ra9, 0x0138, 0x013A, 0x0140, 0x015B, Ra7, KAM 0x0744, R2A, R2E and the stored codes."""
import tb, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
name = sys.argv[1] if len(sys.argv) > 1 else "cl_probe"; secs = int(sys.argv[2]) if len(sys.argv) > 2 else 60
temp = sys.argv[3] if len(sys.argv) > 3 else "88"
cmds = [{"cmd": "plant", "plant": "engine"}, {"cmd": "routine", "text": f"ambient 20\nwarmup 1\nengine-temp {temp}\nhold 700\nstart\nwait 3\nhold off\n", "max_seconds": 60}]
regs = [0x69, 0xE9, 0xDB, 0xD8, 0xC1, 0xE2, 0x24, 0x25, 0xAE, 0xE3, 0x87, 0xA9, 0xA7, 0x2A, 0x2E, 0xDF, 0xDE]
for i in range(secs // 5):
    cmds += [{"cmd": "run", "seconds": 5}] + [tb.rb(a) for a in regs] + [tb.rws(0x024A, 3), tb.rws(0x0138, 3), tb.rws(0x0140, 1), tb.rb(0x015B), tb.rb(0x0744), tb.rws(0x0758, 11), {"cmd": "phase"}]
r = tb.run(cmds, log=R + name + ".log")
i = 2; t = 0
while i < len(r):
    blk = r[i + 1:i + 1 + len(regs) + 7]; i += 1 + len(regs) + 7; t += 5
    v = {hex(a): "%02x" % blk[k]['bytes'][0] for k, a in enumerate(regs)}
    rest = blk[len(regs):]
    print(t, ' '.join(f"{k[2:]}={x}" for k, x in v.items()), "24a", rest[0]['bytes'], "138", rest[1]['bytes'], "140", rest[2]['bytes'], "15b", rest[3]['bytes'], "744", rest[4]['bytes'], "codes", rest[5]['bytes'], rest[6].get('phase'), rest[6].get('open_reason'))
