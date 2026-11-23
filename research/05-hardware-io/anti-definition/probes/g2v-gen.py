import json,sys
D='research/05-hardware-io/anti-definition/probes/'
BASE=[dict(cmd="set_hsi_wave",pin=2,hz=100),dict(cmd="set_ad",channel=1,counts=512),dict(cmd="set_ad",channel=2,counts=700),
 dict(cmd="set_ad",channel=8,counts=130),dict(cmd="set_ad",channel=9,counts=560),dict(cmd="set_ad",channel=7,counts=180),
 dict(cmd="set_ad",channel=6,counts=130),dict(cmd="set_ad",channel=11,counts=200),dict(cmd="set_pip_rpm",rpm=900,pips_per_rev=2),
 dict(cmd="run",seconds=10)]
PART=[dict(cmd="set_pip_rpm",rpm=2500,pips_per_rev=2),dict(cmd="set_hsi_wave",pin=5,hz=110),dict(cmd="set_ad",channel=7,counts=380),dict(cmd="set_ad",channel=6,counts=300),dict(cmd="run",seconds=15)]
def rb(a,tag): return dict(cmd="read",addr=hex(a),id="%s:b%x"%(tag,a))
def rw(a,tag): return dict(cmd="read_word",addr=hex(a),id="%s:w%x"%(tag,a))
def W(name,cmds):
    open(D+name+'.jsonl','w').write('\n'.join(json.dumps(c) for c in cmds)+'\n')
