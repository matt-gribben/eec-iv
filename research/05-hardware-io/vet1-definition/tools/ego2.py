import vb, json, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
lo = int(sys.argv[1]); which = int(sys.argv[2])
d = dict(vb.KAD); d[11]=1000; d[4]=1000; d[6]=0x100
snap=[vb.rb(0x69), vb.rw(0x324), vb.rw(0x326), vb.rb(0xEB), vb.rb(0x2B), vb.rb(0xE6)]
cmds = vb.ad(d) + [{"cmd":"set_pip_rpm","rpm":1500,"pips_per_rev":3},{"cmd":"run","seconds":60}] + snap
n=1
for i in range(8):
    v = lo if i%2==0 else 1000
    cmds += [{"cmd":"set_ad","channel":which,"counts":v},{"cmd":"run","seconds":0.5}] + snap; n+=1
r = [x for x in vb.run(cmds, log=R+f"ego_{which}_{lo}.log") if x['cmd'] in('read','read_word')]
for i in range(n):
    v=[x.get('bytes',[x.get('value')])[0] for x in r[i*6:(i+1)*6]]
    print(f"R69={v[0]:02x} L1={v[1]/32768:.3f} L2={v[2]/32768:.3f} Reb={v[3]:02x} R2B={v[4]:02x} Re6={v[5]:02x}")
