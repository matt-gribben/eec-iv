import json,sys,re,csv
S=sys.argv[1]
d=json.load(open(S+'/details_union.json'))
rows=[r for r in csv.DictReader(open(S+'/census.tsv'),delimiter='\t') if r['batch']=='fuel-and-transient']
lines=open(S+'/dis.txt').read().splitlines()
idx={}
for i,l in enumerate(lines):
    m=re.match(r'([0-9a-f]{4}):',l)
    if m: idx[int(m.group(1),16)]=i
def ctx(a,b=22,f=14):
    # nearest index
    for k in range(6):
        if a-k in idx: i=idx[a-k];break
    else: return '  (no listing)'
    return '\n'.join(lines[max(0,i-b):i+f])
for r in rows:
    a=r['address']; key=[k for k in d if k.endswith(a)]
    print('='*20,a,r['kind'],r['dims'],r['conditions'],'stores',r['stores_after'],r['lookup_stub'])
    if key:
        v=d[key[0]]
        print('input',v.get('input'),'xs',v.get('x_signed'),'ys',v.get('y_signed'),'count',v.get('count'))
        if v.get('points'): print('points',v['points'])
        if v.get('cells'): print('cells',v['cells'],'row',v.get('row'),'col',v.get('col'))
    for ret in r['returns'].split(','):
        m=re.match(r'0x([0-9A-F]+)',ret.strip())
        if m: print('--- ret',ret); print(ctx(int(m.group(1),16)))
