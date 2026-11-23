# ANTI: which warm-idle input keeps the spark block (0xD478, ret 0x2367) running after ~7 s? Prints D478 count at 10 s and 16 s, and word 0x0238 (spark word).
import json, subprocess, sys
B,R=sys.argv[1],sys.argv[2]
for rpm,tp,maf,vss,ect in [(900,180,130,0,130),(1300,180,160,0,130),(900,260,130,0,130),(900,180,130,40,130),(900,180,200,0,130),(900,180,130,0,400)]:
    L=[{'cmd':'set_hsi_wave','pin':2,'hz':100},{'cmd':'set_hsi_wave','pin':5,'hz':vss}]+[{'cmd':'set_ad','channel':c,'counts':v} for c,v in [(1,512),(2,700),(8,ect),(9,560),(7,tp),(6,maf),(11,200)]]+[{'cmd':'set_pip_rpm','rpm':rpm,'pips_per_rev':2}]
    L+=[{'cmd':'run','seconds':10},{'cmd':'undefined'},{'cmd':'run','seconds':6},{'cmd':'undefined'},{'cmd':'read_word','addr':'0x0238'}]
    out=subprocess.run([B,R],input="\n".join(json.dumps(c) for c in L),capture_output=True,text=True).stdout
    r=[]
    for l in out.splitlines():
        o=json.loads(l)
        if o.get("cmd")=="undefined": r.append({x["addr"]:x["count"] for x in o["lookups"]}.get("0xD478"))
        if o.get("cmd")=="read_word": r.append(o.get("value"))
    print(rpm,tp,maf,vss,ect,r)
