import sys; sys.path.insert(0,'.'); from g4vlib import *
# Warm-idle stop: VSS frequency and the 0xCFB8 threshold
CASES={
 "none":   ([],0),
 "v3":     ([],3),
 "v6":     ([],6),
 "v10":    ([],10),
 "v10_cfb8_07": ([pk(0xCFB8,"07")],10),
 "v10_cfb8_08": ([pk(0xCFB8,"08")],10),
 "v10_cfb8_ff": ([pk(0xCFB8,"ff")],10),
 "none_cfb8_00":([pk(0xCFB8,"00")],0),
}
for n,(p,v) in CASES.items():
    cmds=p+BASE()+pip(900)+(hz(5,v) if v else [])+run(4)+[R(0x4EF)]+run(26)+[R(0x4EF),W(0x238),W(0x32E),R(0x0C),R(0x2A)]+[LK]
    res=go("istop-"+n,cmds); s=lk(res)
    stopped=[hex(a) for a,(c,t) in s.items() if 5<t<8]
    print(n, reads(res), "C223",s.get(0xC223), "CB12",s.get(0xCB12),"D712",s.get(0xD712), "n_stop_5-8s",len(stopped))
