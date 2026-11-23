import sys; sys.path.insert(0,'.'); from g4vlib import *
UND=[0,3,4,5,10,12,13,14,15]
def und(v): return [{"cmd":"set_ad","channel":c,"counts":v} for c in UND]
CASES={
 "und0": und(0),
 "und1023": und(1023),
 "hsi_low": [{"cmd":"set_hsi","pins":0}],
 "hsi_lowexc": [{"cmd":"set_hsi","pins":0x05}],
}
for c in UND:
    for v in (0,1023): CASES["ad%d_%d"%(c,v)]=[{"cmd":"set_ad","channel":c,"counts":v}]
for n,pre in CASES.items():
    cmds=pre+BASE()+pip(900)+run(30)+[R(0x2A),R(0xDF),R(0xDA),R(0xE8),R(0xD4),R(0x2B),{"cmd":"inputs"}]+[LK]
    res=go("istop2-"+n,cmds); s=lk(res)
    print(n, reads(res), "C223",s.get(0xC223))
