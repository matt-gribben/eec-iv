# g1: per tagged "outputs" response: HSO6/HSO7 duty (state 0x1n share of time) and HSO0 pulse (0x1n->0x0n ticks, 2.4 us)
import json,sys
def ana(cmds,ch,tmin):
    c=[x for x in cmds if (x["cmd"]&0x0F)==ch and x["t"]>=tmin]
    if len(c)<3: return None
    hi=tot=0; pulses=[]
    for a,b in zip(c,c[1:]):
        d=(b["time"]-a["time"])%65536
        tot+=d
        if a["cmd"]&0x10: hi+=d; pulses.append(d)
    return (round(100.0*hi/tot,1) if tot else None, round(sum(pulses)/len(pulses)) if pulses else None, len(c))
out={}
for line in open(sys.argv[1]):
    try: j=json.loads(line)
    except: continue
    if j.get("cmd")=="outputs" and "id" in j:
        cm=j["hso_commands"]; tl=cm[-1]["t"] if cm else 0
        r={}
        for ch in (0,4,6,7):
            r["ch%d"%ch]=ana(cm,ch,tl-1.0)
        out[j["id"]]=r
        print(j["id"],r)
