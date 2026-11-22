# Injector pulses from 'outputs': cmd 0x1n = on? 0x0n = off? for n in 0..3; print widths and on-times.
import json,sys
f=sys.argv[1]
for l in open(f):
    d=json.loads(l); i=d.get("id","")
    if not i.endswith("out"): continue
    h=d["hso_commands"]
    cnt={}
    for e in h: cnt[e["cmd"]]=cnt.get(e["cmd"],0)+1
    print(i,"cmd counts",dict(sorted(cnt.items())))
    for ch in range(4):
        on=None; ws=[]; ons=[]
        for e in h:
            if e["cmd"]==0x10+ch: on=e
            elif e["cmd"]==ch and on:
                ws.append(round((e["time"]-on["time"])%65536*2.4/1000,3)); ons.append(round(on["t"],5)); on=None
        print("  ch",ch,"widths ms",ws[-4:],"on t",ons[-4:])
