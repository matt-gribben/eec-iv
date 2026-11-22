# ANTI batch 3 A/B pokes: settle at a state, snapshot, then per poke: restore, poke, run 3 s, read words; undo.
import json,subprocess,sys
B="emulator/target/release/eec-bench"
R="research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin"
W=["0x00B0","0x032E","0x0330","0x0320","0x03A8","0x014C","0x0150","0x0156","0x0158","0x04E6","0x0464","0x0466","0x0468"]
ST={"idle40":(900,180,130,40),"part":(2500,380,300,110),"wot":(4500,920,850,150)}
P={"base":[],"D25E=0":[("0xD25E","00"*60)],"D25E=255":[("0xD25E","ff"*60)],"CB12=200":[("0xCB12","c8"*80)],"CAC2=0":[("0xCAC2","00"*60)],
   "C9AE=128":[("0xC9AE","7f 80 80 80 80 80")],"C0B4=+40":[("0xC0B4","7f 28 80 28")],"C0C4=+40":[("0xC0C4","7f 28 80 28")],
   "C124y=0":[("0xC124","ff ff 00 00 00 00 00 00")],"CBE2=0":[("0xCBE2","7f 00 80 00")],"C846y=x2":[],"D202=0":[("0xD202","ff 00 00 00")],
   "D0FC=+40":[("0xD0FC","7f 28 80 28")],"D186=+400":[("0xD186","ff ff 90 01 00 00 90 01")]}
def go(st,pk):
    rpm,tp,maf,vss=ST[st]
    L=[{'cmd':'set_hsi_wave','pin':2,'hz':100},{'cmd':'set_hsi_wave','pin':5,'hz':vss}]+[{'cmd':'set_ad','channel':c,'counts':v} for c,v in [(1,512),(2,700),(8,130),(9,560),(7,tp),(6,maf),(11,200)]]+[{'cmd':'set_pip_rpm','rpm':900,'pips_per_rev':2},{'cmd':'run','seconds':8},{'cmd':'set_pip_rpm','rpm':rpm,'pips_per_rev':2},{'cmd':'run','seconds':6}]
    L+=[{'cmd':'poke_cal','addr':a,'bytes':b} for a,b in pk]+[{'cmd':'run','seconds':3}]+[{'cmd':'read_word','addr':a} for a in W]
    out=subprocess.run([B,R],input="\n".join(json.dumps(c) for c in L),capture_output=True,text=True).stdout
    return [json.loads(l).get("value") for l in out.splitlines() if '"read_word"' in l]
for st in ST:
    b=go(st,[]); print(st,"base",dict(zip(W,b)))
    for n,pk in P.items():
        if not pk: continue
        r=go(st,pk); print(st,n,{a:(x,y) for a,x,y in zip(W,b,r) if x!=y})
