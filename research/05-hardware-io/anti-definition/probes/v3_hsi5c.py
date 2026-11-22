import sys; sys.path.insert(0,sys.argv[1]); from v3_mk import *
V=sys.argv[1]
def rb(t,a): return {"cmd":"read","addr":a,"id":f"{t}:{a}"}
L=[l for l in PRE if not (l.get("cmd")=="set_hsi_wave" and l["pin"]==5)][:-1]
L+=[{"cmd":"run","seconds":3}]+[rb("pre",a) for a in ("0x002A","0x000C","0x00E8","0x009A","0x04EF")]
L+=[{"cmd":"set_hsi_wave","pin":5,"hz":110},{"cmd":"run","seconds":0.1}]+[rb("t100",a) for a in ("0x002A","0x000C","0x04EF")]
L+=[{"cmd":"run","seconds":1}]+[rb("post",a) for a in ("0x002A","0x000C","0x04EF","0x00DA")]
# second start: stop and restart HSI5 -> does it restart again?
L+=[{"cmd":"set_hsi_wave","pin":5,"hz":0},{"cmd":"run","seconds":3},rb("stop","0x04EF"),{"cmd":"set_hsi_wave","pin":5,"hz":110}]
for i in range(30): L+=[{"cmd":"run","seconds":0.01},rb(f"r{i}","0x00DA")]
w(V+"/g3v-hsi5c.jsonl",L)
