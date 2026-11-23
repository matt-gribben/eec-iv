import json, subprocess, sys, os
B="emulator/target/release/eec-bench"
ROM="research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin"
HERE=os.path.dirname(os.path.abspath(__file__))
OTHER={0xC20A,0xD3E8,0xD3DC,0xC560,0xC5A8,0xC584,0xC71F,0xD5B8,0xD802}
GATED=[int(l.split('\t')[0],16) for l in open('research/05-hardware-io/anti-definition/census.tsv') if '\tgated\t' in l]
MINE=[a for a in GATED if a not in OTHER]
def ad(**k):
    m=dict(vcal=1,vpwr=2,maf=6,tp=7,ect=8,act=9,ego=11)
    return [{"cmd":"set_ad","channel":m[n],"counts":v} for n,v in k.items()]
def BASE(hz2=100, **over):
    d=dict(vcal=512,vpwr=700,ect=130,act=560,tp=180,maf=130,ego=200); d.update(over)
    return [{"cmd":"set_hsi_wave","pin":2,"hz":hz2}]+ad(**d)
pip=lambda r:[{"cmd":"set_pip_rpm","rpm":r,"pips_per_rev":2}]
hz=lambda p,f:[{"cmd":"set_hsi_wave","pin":p,"hz":f}]
run=lambda s:[{"cmd":"run","seconds":s}]
def go(name, cmds, out=True):
    p=os.path.join(HERE,"g4-"+name+".jsonl")
    with open(p,"w") as f:
        for c in cmds: f.write(json.dumps(c)+"\n")
    r=subprocess.run([B,ROM,"--script",p],capture_output=True,text=True)
    res=[json.loads(l) for l in r.stdout.splitlines() if l.startswith("{")]
    if out:
        with open(os.path.join(HERE,"g4-"+name+".out"),"w") as f: f.write(r.stdout)
    return res
def readset(res):
    s={}
    for x in res:
        if x.get("cmd")=="lookups":
            for t in x.get("tables",[])+x.get("functions",[]):
                s[int(t["addr"],16)]=t["count"]
    return s
