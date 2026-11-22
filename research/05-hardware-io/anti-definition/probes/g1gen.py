# g1: script generator helpers
import json,sys
BASE=[("set_ad",1,512),("set_ad",2,700),("set_ad",8,130),("set_ad",9,560),("set_ad",7,180),("set_ad",6,130),("set_ad",11,200)]
def base(hz):
    L=[{"cmd":"set_hsi_wave","pin":2,"hz":hz}]
    for c,ch,v in BASE: L.append({"cmd":c,"channel":ch,"counts":v})
    return L
def rd(tag, words=(), bytes_=()):
    L=[]
    for w in words: L.append({"cmd":"read_word","addr":"0x%04X"%w,"id":"%s:w%04X"%(tag,w)})
    for b in bytes_: L.append({"cmd":"read","addr":"0x%04X"%b,"id":"%s:b%04X"%(tag,b)})
    return L
def write(name,L):
    open(name,"w").write("\n".join(json.dumps(x) for x in L)+"\n")
