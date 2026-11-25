import vb, json, sys, dec
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
name = sys.argv[1]; secs = float(sys.argv[2]); kv = [a.split('=') for a in sys.argv[3:]]
d = dict(vb.KAD); d[11] = 480
extra=[]
for k,v in kv:
    if k.startswith('ad'): d[int(k[2:])] = int(v,0)
    elif k=='hsi': extra.append({"cmd":"set_hsi","pins":int(v,0)})
    elif k.startswith('wave'): extra.append({"cmd":"set_hsi_wave","pin":int(k[4:]),"hz":float(v)})
    elif k=='poke': a,b=v.split(':'); extra.append({"cmd":"poke_cal","addr":a,"bytes":[int(b,0)]})
cmds = vb.ad(d) + extra + [{"cmd":"run","seconds":secs}, vb.rb(0x2A), {"cmd":"outputs","last":4000}]
r = vb.run(cmds, log=R+name+".log")
ch = r[-1]["lso_changes"]
print(name, "R2A=%02x"%r[-2]['bytes'][0], dec.slow_codes(ch))
