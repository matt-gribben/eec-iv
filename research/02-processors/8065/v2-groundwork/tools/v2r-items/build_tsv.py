"""Assemble per-family claim TSVs from rows/*.txt (one row per line: id || claim | evidence | label; exactly two ' | ' after the id)."""
import sys,os,glob,collections
O=sys.argv[1]
fam=collections.OrderedDict()
seen=set()
for fn in sorted(glob.glob(os.path.join(O,'rows','*.txt'))):
    for ln in open(fn):
        ln=ln.rstrip('\n')
        if not ln.strip() or ln.startswith('#'): continue
        i,rest=ln.split(' || ',1)
        p=[x.strip() for x in rest.split(' | ')]
        if len(p)!=3: sys.exit('bad row in %s: %s'%(fn,ln[:80]))
        i=i.strip(); c,e,l=p
        if i in seen: sys.exit('dup id '+i)
        seen.add(i)
        if l not in ('FACT','INFERENCE','UNKNOWN'): sys.exit('bad label '+i)
        f=i.split('-r')[0]
        fam.setdefault(f,[]).append((i,c,e,l))
for f,rows in fam.items():
    with open(os.path.join(O,f+'.tsv'),'w') as w:
        w.write('id\tclaim\tevidence\tlabel\tverified\n')
        for r in rows: w.write('\t'.join(r)+'\tfollow-up\n')
    print(f,len(rows))
