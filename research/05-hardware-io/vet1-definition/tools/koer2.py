import vb, json, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
name=sys.argv[1]; open_after=float(sys.argv[2]) if len(sys.argv)>2 else 0
cmds=[{"cmd":"plant","plant":"engine"},{"cmd":"routine","text":"ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nsti ground\n","max_seconds":60}]
t=0
for i in range(70):
    if open_after and abs(t-open_after)<0.01: cmds.append({"cmd":"routine","text":"sti open\n"})
    cmds+=[{"cmd":"run","seconds":2},{"cmd":"engine"},vb.rb(0x2A),vb.rb(0xEA),vb.rb(0x9A),{"cmd":"phase"}]; t+=2
    if i==35: cmds.append({"cmd":"engine","throttle":60})
    if i==36: cmds.append({"cmd":"engine","throttle":0})
cmds.append({"cmd":"codes"})
r=vb.run(cmds,log=R+name+".log")
k=[x for x in r if x['cmd'] in ('engine','read','phase') and ('rpm' in x or 'bytes' in x or 'phase' in x)]
i=0
while i+5<=len(k):
    e,a,b,c,p=k[i:i+5]; i+=5
    print(f"rpm={e['rpm']:.0f} isc={e['isc_duty']:.0f} stall={e.get('stalled')} R2A={a['bytes'][0]:02x} Rea={b['bytes'][0]:02x} R9a={c['bytes'][0]:02x} {p.get('phase')}")
print([ (b['class'],b['codes']) for b in r[-1]['blocks']])
