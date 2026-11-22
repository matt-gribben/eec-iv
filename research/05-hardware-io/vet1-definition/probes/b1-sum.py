import json,sys,csv
d=json.load(open(sys.argv[1]))
rows=[r for r in csv.DictReader(open(sys.argv[2]),delimiter='\t') if r['batch'].startswith('spark')]
for r in rows:
    k=[k for k in d if k.split()[1]==r['address']][0]; v=d[k]
    print('==',k,'n',v['count'],'in',v.get('input'),'xs',v.get('x_signed'),'ys',v.get('y_signed'),'word',v.get('word'),'row',v.get('row'),'col',v.get('col'),'stores_after',r['stores_after'])
    if v.get('cells'): print('  cells',v['cells'])
    if v.get('points'): print('  pts',v['points'])
    for c in v['calls']: print('  call',c['call'],'tgt',c['target'],'ret',c['ret'],'args',c.get('args'),'stores',c.get('stores'))
