# ANTI: which RAM inputs of the lookups follow which A/D channel. Baseline warm idle 2500 rpm (VSS 60 Hz), then one channel changed at a time.
import json, subprocess, sys
B,R=sys.argv[1],sys.argv[2]
A=["0x00A4","0x00A5","0x00A6","0x00A7","0x00A8","0x031C","0x031D","0x031E","0x0320","0x0757","0x0336","0x0337","0x0090","0x0098","0x00B0","0x00BE","0x0138","0x0139","0x014A","0x0150","0x0042","0x0030","0x003C","0x0312","0x0314"]
base={1:512,2:700,6:300,7:380,8:130,9:560,11:200}
def go(ch=None,v=None,rpm=2500):
    ad=dict(base); 
    if ch: ad[ch]=v
    L=[{'cmd':'set_hsi_wave','pin':2,'hz':100},{'cmd':'set_hsi_wave','pin':5,'hz':60}]+[{'cmd':'set_ad','channel':c,'counts':x} for c,x in ad.items()]+[{'cmd':'set_pip_rpm','rpm':rpm,'pips_per_rev':2},{'cmd':'run','seconds':8}]
    L+=[{'cmd':'read','addr':a,'len':2} for a in A]
    out=subprocess.run([B,R],input="\n".join(json.dumps(c) for c in L),capture_output=True,text=True).stdout
    vals=[json.loads(l) for l in out.splitlines() if '"cmd":"read"' in l]
    return [v.get("bytes", v.get("hex")) for v in vals]
b0=go(); print("base", list(zip(A,b0)))
for name,ch,v in [("ect600",8,600),("act200",9,200),("tp800",7,800),("maf600",6,600),("vpwr500",2,500),("rpm4000",None,None)]:
    r=go(ch,v) if ch else go(rpm=4000)
    print(name, [(a,x) for a,x,y in zip(A,r,b0) if x!=y])
