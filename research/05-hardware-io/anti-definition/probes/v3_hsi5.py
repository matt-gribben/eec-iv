import sys; sys.path.insert(0,sys.argv[1]); from v3_mk import *
V=sys.argv[1]
L=[l for l in PRE if not (l.get("cmd")=="set_hsi_wave" and l["pin"]==5)][:-1]
L+=[{"cmd":"run","seconds":3}]
L+=[{"cmd":"set_hsi_wave","pin":5,"hz":110}]
for i in range(250):
    L+=[{"cmd":"run","seconds":0.001},{"cmd":"read","addr":"0x00A4","id":f"{i}:A4"},{"cmd":"read","addr":"0x0094","id":f"{i}:94"},{"cmd":"read","addr":"0x00DA","id":f"{i}:DA"},{"cmd":"read","addr":"0x0416","id":f"{i}:416"}]
w(V+"/g3v-hsi5.jsonl",L)
