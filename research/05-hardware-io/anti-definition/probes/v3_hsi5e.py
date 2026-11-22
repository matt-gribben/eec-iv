import sys; sys.path.insert(0,sys.argv[1]); from v3_mk import *
V=sys.argv[1]
L=[l for l in PRE if not (l.get("cmd")=="set_hsi_wave" and l["pin"]==5)][:-1]
L+=[{"cmd":"run","seconds":3},{"cmd":"set_hsi_wave","pin":5,"hz":110},{"cmd":"run","seconds":0.1015}]
for i in range(12000):
    L.append({"cmd":"run","instructions":1})
L+=[{"cmd":"read","addr":"0x00DA","id":"DA"},{"cmd":"read","addr":"0x0094","id":"R94"}]
w(V+"/g3v-hsi5e.jsonl",L)
