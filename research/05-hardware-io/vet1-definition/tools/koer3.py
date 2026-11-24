import sess, sys
name=sys.argv[1]; body=sys.argv[2].replace('\\n','\n')
text="ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\n"+body
r=sess.routine(name,"engine",text=text,maxs=400)
for x in r:
    if x['cmd']=='routine':
        print(x['status'],x.get('reason'))
        for l in x['log']:
            if l['kind'] in ('pass','fail','info'): print(' ',round(l['t'],1),l['kind'],l['text'][:120])
    elif x['cmd']=='codes': print([ (b['class'],round(b['start_s']),b['codes']) for b in x['blocks']])
