import sys; sys.path.insert(0,'.'); from g4vlib import *
rd=[R(0xAD),W(0x41C),W(0x756)]
for h in (90,110,120,130,140,150):
    res=go("bpmap3-ko-%d"%h,BASE(hz2=h)+run(5)+rd+pip(900)+hz(5,10)+run(10)+rd)
    r2=go("bpmap3-pip0-%d"%h,BASE(hz2=h)+pip(900)+hz(5,10)+run(15)+rd)
    print(h,"keyon5s:",[v for a,v in reads(res)],"| pip at t0:",[v for a,v in reads(r2)])
