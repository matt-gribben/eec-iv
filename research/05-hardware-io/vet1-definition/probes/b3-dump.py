import json,sys,subprocess
S=sys.argv[1]; d=json.load(open(S+'/details_union.json'))
ROM='research/09-calibrations/roms/public/eec-iv/eecanalyzer/VET1/VET1.BIN'
DIS='emulator/target/release/eec-dis'
addrs=sys.argv[2].split(',')
byaddr={v['addr']:v for v in d.values()}
for a in addrs:
    r=byaddr.get(a)
    if not r: print('##',a,'MISSING');continue
    print('##',a,r['kind'],'count',r['count'],'word',r['word'],'xs',r['x_signed'],'ys',r['y_signed'],'input',r['input'],'cols',r['cols'],'rows',r['rows_seen'],'row',r['row'],'col',r['col'])
    if r.get('points'): print('  pts',r['points'])
    if r.get('cells'): print('  cells',r['cells'])
    for c in r['calls']:
        print('  -- call',c['call'],'tgt',c['target'],'ret',c['ret'])
        for i in c['before'][-7:]: print('    ',i['addr'],i['text'])
        out=subprocess.run([DIS,ROM,c['ret'][2:],'12'],capture_output=True,text=True).stdout
        for l in out.splitlines(): print('   >',l)
        if c['args']: print('    args',json.dumps(c['args'])[:400])
        if c['stores']: print('    stores',json.dumps(c['stores'])[:300])
