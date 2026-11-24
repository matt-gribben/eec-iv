import vb, json, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
d = dict(vb.KAD); d[11] = 1000; d[4]=1000; d[6]=0x100
def snap(tag):
    return [vb.rb(0x69), vb.rw(0x324), vb.rw(0x326), vb.rw(0x320), vb.rw(0x322), vb.rb(0x2E), vb.rb(0xEB), vb.rw(0xA4), vb.rw(0x23C)]
def show(tag, r):
    v=[x.get('bytes',[x.get('value')])[0] for x in r]
    print(f"{tag:10} R69={v[0]:02x} L1={v[1]} L2={v[2]} PW1={v[3]} PW2={v[4]} R2E={v[5]:02x} Reb={v[6]:02x} rpm={v[7]/4} spk={v[8]}")
cmds = vb.ad(d) + [{"cmd":"set_pip_rpm","rpm":1500,"pips_per_rev":3},{"cmd":"run","seconds":60}] + snap('a')
seq=[('60s',None)]
for t,(a11,a4) in [('e1lo',(300,1000)),('e1hi',(1000,1000)),('e2lo',(1000,300)),('e2hi',(1000,1000))]:
    cmds += [{"cmd":"set_ad","channel":11,"counts":a11},{"cmd":"set_ad","channel":4,"counts":a4},{"cmd":"run","seconds":3}] + snap(t)
    seq.append((t,None))
r = vb.run(cmds, log=R+"ego_pairing.log")
r = [x for x in r if x['cmd'] in ('read','read_word')]
for i,(t,_) in enumerate(seq):
    show(t, r[i*9:(i+1)*9])
