import vb, json, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
name = sys.argv[1]; secs = float(sys.argv[2]); kv = dict(a.split('=') for a in sys.argv[3:])
d = dict(vb.KAD); d[11] = 480
extra=[]
for k,v in kv.items():
    if k.startswith('ad'): d[int(k[2:])] = int(v,0)
    elif k=='hsi': extra.append({"cmd":"set_hsi","pins":int(v,0)})
    elif k.startswith('wave'): extra.append({"cmd":"set_hsi_wave","pin":int(k[4:]),"hz":float(v)})
    elif k.startswith('ram'): a,b=v.split(':'); extra.append({"cmd":"write_ram","addr":a,"bytes":[int(b,0)]})
cmds = vb.ad(d) + extra + [{"cmd":"run","seconds":secs}, vb.rb(0x2A), {"cmd":"outputs","last":4000}]
r = vb.run(cmds, log=R+name+".log")
o = r[-1]; ch = o["lso_changes"]
ev=[]; prev=None
for c in ch:
    b=(c['value']>>5)&1
    if b!=prev: ev.append((c['t'],b)); prev=b
# print pulses: on durations and gaps
s=[]
for i in range(len(ev)-1):
    s.append(f"{'H' if ev[i][1] else 'L'}{ev[i+1][0]-ev[i][0]:.2f}")
print(name, "R2A=%02x"%r[-2]['bytes'][0], "lso7 changes", sum(1 for i in range(1,len(ch)) if (ch[i]['value']^ch[i-1]['value'])&0x80))
print(' '.join(s))
