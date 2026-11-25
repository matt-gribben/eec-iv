import tb as vb, json, sys
R = __file__.rsplit("/tools/", 1)[0] + "/runs/"
name=sys.argv[1]; secs=int(sys.argv[2]) if len(sys.argv)>2 else 60
cmds=[{"cmd":"plant","plant":"engine"},{"cmd":"routine","text":"ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\n","max_seconds":60}]
for i in range(secs//5):
    cmds+=[{"cmd":"run","seconds":5},{"cmd":"engine"},{"cmd":"a9l_readings"},{"cmd":"phase"}]
r=vb.run(cmds,log=R+name+".log")
print(r[0].get('ok'), r[0].get('error'))
rt=r[1]; print('routine',rt.get('status'),rt.get('reason'), rt.get('error'))
i=2
while i+3<=len(r):
    e,a,p=r[i+1],r[i+2],r[i+3]; i+=4
    if not e.get('ok'): print(e); break
    print(f"t={e.get('time_s',0):.0f} rpm={e.get('rpm'):.0f} mode={e.get('mode')} isc={e.get('isc_duty')} lam={e.get('lambda')} | mod rpm={a.get('rpm')} cl={a.get('closed_loop')} pw={a.get('pw_ms')} spk={a.get('spark_adv')} | phase={p.get('phase')} open={p.get('open_reason')}")
