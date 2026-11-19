import re,sys,collections
files={'2/1500':('sweep_2_1500.tsv',2,1500),'3/1500':('sweep_3_1500.tsv',3,1500),'4/1500':('sweep_4_1500.tsv',4,1500),'2/3500':('sweep_2_3500.tsv',2,3500)}
res=collections.defaultdict(dict)
for k,(fn,p,rpm) in files.items():
    per=60e6/(rpm*p)
    for line in open(fn):
        sid,path,rest=(line.rstrip('\n').split('\t')+[''])[:3]
        out=[]
        for m in re.finditer(r'c(\d):([\d.]+)/pip h(\S+) l(\S+)',rest):
            ch,ev,h,l=m.groups(); ev=float(ev)
            if not(1.8<=ev<=4.2) or h=='-': continue
            h=int(h); l=int(l) if l!='-' else 0
            w=min(h,l) if l else h
            if w<=4000 and max(h,l)>per*0.5: out.append(f'ch{ch}:SAW?{w}us')
            elif 0.25*per<=h<=0.9*per: out.append(f'ch{ch}:SPOUT~{h/per*100:.0f}%')
        res[(sid,path)][k]=' '.join(out) or 'none'
for (sid,path),v in sorted(res.items()):
    print(sid,path.ljust(36),' | '.join(f'{k} {v[k]}' for k in files))
