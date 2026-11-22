import json,sys
SETUP=[{"cmd":"set_hsi_wave","pin":2,"hz":100}]+[{"cmd":"set_ad","channel":c,"counts":v} for c,v in [(1,512),(2,700),(8,130),(9,560),(7,180),(6,130),(11,200)]]
def idle(): return SETUP+[{"cmd":"set_pip_rpm","rpm":900,"pips_per_rev":2},{"cmd":"run","seconds":10}]
def part(): return idle()+[{"cmd":"set_pip_rpm","rpm":2500,"pips_per_rev":2},{"cmd":"set_hsi_wave","pin":5,"hz":110},{"cmd":"set_ad","channel":7,"counts":380},{"cmd":"set_ad","channel":6,"counts":300},{"cmd":"run","seconds":15}]
def decel(): return part()[:-1]+[{"cmd":"run","seconds":8},{"cmd":"set_ad","channel":7,"counts":180},{"cmd":"set_ad","channel":6,"counts":60},{"cmd":"run","seconds":8}]
def wot(): return idle()+[{"cmd":"set_pip_rpm","rpm":4500,"pips_per_rev":2},{"cmd":"set_hsi_wave","pin":5,"hz":110},{"cmd":"set_ad","channel":7,"counts":920},{"cmd":"set_ad","channel":6,"counts":850},{"cmd":"run","seconds":15}]
def crank(): return SETUP+[{"cmd":"set_pip_rpm","rpm":200,"pips_per_rev":2},{"cmd":"run","seconds":4}]
W=["0x0382","0x04EA","0x04EC","0x0304","0x074E","0x0750","0x012E","0x04E6","0x0236","0x04E4","0x04D0","0x0096","0x04B0","0x04B2","0x03C2","0x0312","0x0314","0x032E","0x0160"]
Bt=["0x00DA","0x0024","0x00E2","0x00E7","0x00DB","0x002C","0x0094","0x0139","0x0141","0x0417","0x030F","0x00BE","0x030A","0x0140","0x0138","0x0134","0x00E9","0x0027"]
def rd(tag): return [{"cmd":"read_word","addr":a,"id":tag+":"+a} for a in W]+[{"cmd":"read","addr":a,"id":tag+":"+a} for a in Bt]
def out(name,cmds):
    with open(name,"w") as f:
        for c in cmds: f.write(json.dumps(c)+"\n")
