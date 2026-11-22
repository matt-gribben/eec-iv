import sys; sys.path.insert(0,'.'); from g4vlib import *
rd=[R(0xAD),W(0x2F8),W(0x41C),W(0x756)]
for h in (60,100,140,160,200):
    res=go("bpmap2-%d"%h,BASE(hz2=h)+run(5)+rd+pip(900)+hz(5,10)+run(10)+rd)
    print(h,reads(res))
