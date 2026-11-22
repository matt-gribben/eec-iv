import json, subprocess, os
B="emulator/target/release/eec-bench"
ROM="research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin"
HERE=os.path.dirname(os.path.abspath(__file__))
def ad(**k):
    m=dict(vcal=1,vpwr=2,maf=6,tp=7,ect=8,act=9,ego=11)
    return [{"cmd":"set_ad","channel":m[n],"counts":v} for n,v in k.items()]
def BASE(hz2=100, **over):
    d=dict(vcal=512,vpwr=700,ect=130,act=560,tp=180,maf=130,ego=200); d.update(over)
    return [{"cmd":"set_hsi_wave","pin":2,"hz":hz2}]+ad(**d)
pip=lambda r:[{"cmd":"set_pip_rpm","rpm":r,"pips_per_rev":2}]
hz=lambda p,f:[{"cmd":"set_hsi_wave","pin":p,"hz":f}]
run=lambda s:[{"cmd":"run","seconds":s}]
R=lambda a,n=1:{"cmd":"read","addr":a,"len":n}
W=lambda a:{"cmd":"read_word","addr":a}
pk=lambda a,b:{"cmd":"poke_cal","addr":a,"bytes":b}
LK={"cmd":"lookups"}
def go(name, cmds):
    p=os.path.join(HERE,"g4v-"+name+".jsonl")
    with open(p,"w") as f:
        for c in cmds: f.write(json.dumps(c)+"\n")
    r=subprocess.run([B,ROM,"--script",p],capture_output=True,text=True)
    open(os.path.join(HERE,"g4v-"+name+".out"),"w").write(r.stdout+r.stderr)
    return [json.loads(l) for l in r.stdout.splitlines() if l.startswith("{")]
def lk(res):
    s={}
    for x in res:
        if x.get("cmd")=="lookups":
            for t in x.get("tables",[])+x.get("functions",[]):
                s[int(t["addr"],16)]=(t["count"],round(t["last_s"],2))
    return s
def reads(res):
    return [(x.get("addr"),x.get("value",x.get("bytes"))) for x in res if x.get("cmd") in ("read","read_word")]
