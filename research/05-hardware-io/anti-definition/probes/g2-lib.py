import json
BASE=[dict(cmd="set_hsi_wave",pin=2,hz=100),dict(cmd="set_ad",channel=1,counts=512),dict(cmd="set_ad",channel=2,counts=700),
 dict(cmd="set_ad",channel=8,counts=130),dict(cmd="set_ad",channel=9,counts=560),dict(cmd="set_ad",channel=7,counts=180),
 dict(cmd="set_ad",channel=6,counts=130),dict(cmd="set_ad",channel=11,counts=200),dict(cmd="set_pip_rpm",rpm=900,pips_per_rev=2),
 dict(cmd="run",seconds=10)]
PART=[dict(cmd="set_pip_rpm",rpm=2500,pips_per_rev=2),dict(cmd="set_hsi_wave",pin=5,hz=110),dict(cmd="set_ad",channel=7,counts=380),dict(cmd="set_ad",channel=6,counts=300),dict(cmd="run",seconds=15)]
def rd(a,n=1,tag=None): return dict(cmd="read",addr=hex(a),len=n,id=tag or hex(a))
def rw(a,tag=None): return dict(cmd="read_word",addr=hex(a),id=tag or hex(a))
def write(name,cmds):
    open('research/05-hardware-io/anti-definition/probes/%s.jsonl'%name,'w').write('\n'.join(json.dumps(c) for c in cmds)+'\n')
WATCH_B=[0x24,0x26,0x27,0x28,0x60,0x87,0xbe,0xbf,0xce,0xda,0xdb,0xdf,0xe4,0x216,0x217,0x32f,0x42e,0x52f,0x538,0x15b,0x24a,0x24b,0x24c,0x336,0x4ef]
WATCH_W=[0xa4,0x31c,0x31e,0x260,0x528,0x52e,0x32e,0x114,0x116,0x224,0x212,0x238,0x508,0x50c,0x506,0x504,0x4b0,0x04b8]
def watch(tag):
    return [dict(cmd="read",addr=hex(a),id="%s:b%x"%(tag,a)) for a in WATCH_B]+[dict(cmd="read_word",addr=hex(a),id="%s:w%x"%(tag,a)) for a in WATCH_W]
