import sys; sys.path.insert(0,'.'); from g4vlib import *
rd=[R(0xAD),W(0x2F8),W(0x2FA),W(0x2FC),W(0x41C),W(0x756),W(0x66),R(0xDC)]
for n,pre in {"keyon":[],"keyon_ad0_300":[{"cmd":"set_ad","channel":0,"counts":300}],"keyon_ad4_300":[{"cmd":"set_ad","channel":4,"counts":300}],"keyon_ad3_300":[{"cmd":"set_ad","channel":3,"counts":300}],"keyon_ad5_300":[{"cmd":"set_ad","channel":5,"counts":300}]}.items():
    res=go("bpmap-"+n,pre+BASE()+run(5)+rd+pip(900)+hz(5,10)+run(10)+rd)
    print(n,reads(res))
