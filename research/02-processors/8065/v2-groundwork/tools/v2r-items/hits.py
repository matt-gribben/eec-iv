import re,sys
P=sys.argv[1]; T=[int(x,16) for x in sys.argv[2].split(',')]
rows=[l.rstrip('\n').split('\t') for l in open(P) if not l.startswith('#')]
h=rows[0]; rows=rows[1:]
def hit(t,size):
    out=[]
    for part in t.split(','):
        part=part.strip()
        m=re.match(r'0x(-?[0-9a-f]+)\.\.0x([0-9a-f]+)',part)
        if m:
            lo=int(m.group(1),16); hi=int(m.group(2),16)
            if any(lo<=x<=hi+size-1 for x in T): out.append(part)
        elif re.match(r'0x[0-9a-f]+$',part):
            v=int(part,16)
            if any(v<=x<v+size for x in T): out.append(part)
    return out
for r in rows:
    if len(r)<12: continue
    try: size=int(r[6])
    except: size=1
    hh=hit(r[11],size)
    if hh or (r[9]=='unresolved' and len(sys.argv)>3):
        print('\t'.join([r[0],'rb'+r[1],r[3],r[4],r[9],r[11][:70],r[12][:80] if len(r)>12 else '', r[14][:40] if len(r)>14 else '']))
