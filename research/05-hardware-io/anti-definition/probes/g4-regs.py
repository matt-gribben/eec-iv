import sys,json; sys.path.insert(0,'.'); from g4lib import *
def regs(v,t):
    res=go("regs-%g-%g"%(v,t),BASE()+pip(900)+hz(5,v)+run(t)+[{"cmd":"read","addr":0x10,"len":0xF0}],False)
    return [x for x in res if x.get("cmd")=="read"][0]["bytes"]
a0=regs(0,6.0); a1=regs(0,7.5); b0=regs(10,6.0); b1=regs(10,7.5)
for i in range(0xF0):
    r=0x10+i
    # flag-like: changes across 6.3 in no-VSS but not in VSS
    if (a0[i]^a1[i]) and not (b0[i]^b1[i]) or (a1[i]!=b1[i] and a0[i]==b0[i]):
        print("R%02x"%r, "noVSS 6.0:%3d 7.5:%3d | VSS 6.0:%3d 7.5:%3d"%(a0[i],a1[i],b0[i],b1[i]), "xor7.5=%s"%bin(a1[i]^b1[i]))
