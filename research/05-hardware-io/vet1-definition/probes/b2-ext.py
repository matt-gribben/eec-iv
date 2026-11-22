import json,csv,sys
S=sys.argv[1]
d=json.load(open(S+'/details_union.json'))
by={v['addr'].upper().replace('0X','0x'):v for v in d.values()}
rows=[r for r in csv.DictReader(open(S+'/census.tsv'),delimiter='\t') if r['batch']=='fuel-and-transient']
for r in rows:
    a=r['address']; v=by.get(a)
    print('=====',a,r['kind'],r['dims'],r['conditions'],'n=',r['count'],'stores',r['stores_after'])
    if not v: print('  no details'); continue
    print('  w',v.get('word'),'xs',v.get('x_signed'),'ys',v.get('y_signed'),'input',v.get('input'),'row',v.get('row'),'col',v.get('col'))
    if v.get('points'): print('  pts',v['points'])
    if v.get('cells'): 
        for c in v['cells']: print('  ',c)
    for c in v['calls']:
        print('  call',c['call'],'->',c['target'],'ret',c['ret'])
        for i in c['before'][-6:]: print('    b',i['addr'],i['text'])
        for i in c['after'][:7]: print('    a',i['addr'],i['text'])
        for g in c.get('args',[]): print('    arg',g['what'],g['reg'],g.get('writer'),g['source'],g.get('via'))
        for s in c.get('stores',[]): print('    st',s['at'],s['addr'],'w' if s['word'] else 'b',s['value'],s.get('reads_total'))
