import json,sys,collections
rows=collections.OrderedDict()
for l in open(sys.argv[1]):
    try: j=json.loads(l)
    except: continue
    i=j.get('id')
    if not i or ':' not in str(i): continue
    tag,k=i.split(':')
    v=j.get('value', j.get('bytes', j.get('data')))
    if isinstance(v,list): v=v[0] if len(v)==1 else v
    rows.setdefault(k,collections.OrderedDict())[tag]=v
tags=[]
for k in rows:
    for t in rows[k]:
        if t not in tags: tags.append(t)
print('addr\t'+'\t'.join(tags))
for k,d in rows.items(): print(k+'\t'+'\t'.join(str(d.get(t,'')) for t in tags))
