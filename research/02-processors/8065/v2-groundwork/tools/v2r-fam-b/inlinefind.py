"""inlinefind.py LST...: find routines that read their caller's inline bytes: a load of a stack word
([R20], [R20+k] or pop Rx) into Rx, then reads [Rx++], then Rx written back (stw Rx,[R20+k] or push Rx).
Prints site, k, the bytes read, and the 40 bytes before for finding the entry. Leads only."""
import re, sys
for f in sys.argv[1:]:
    L=[]
    for l in open(f):
        m=re.match(r'(\w):(\w{4}): ([0-9a-f,]+)\s+(\S+)\s*(.*)',l.rstrip())
        if m: L.append((m.group(1),int(m.group(2),16),m.group(4),m.group(5).strip()))
    for i,(b,a,mn,op) in enumerate(L):
        m=re.match(r'R([0-9a-f]+),\[R20(?:\+([0-9a-f]+))?\]$',op) if mn=='ldw' else None
        p=re.match(r'R([0-9a-f]+)$',op) if mn=='pop' else None
        if not (m or p): continue
        rx=int((m or p).group(1),16); k=int(m.group(2),16) if m and m.group(2) else 0
        n=0; ok=False
        for j in range(i+1,min(i+30,len(L))):
            b2,a2,mn2,op2=L[j]
            if re.search(r'\[R%x\+\+\]'%rx,op2):
                n+= 2 if mn2 in('ldw',) else 1
            if (mn2=='stw' and re.match(r'R%x,\[R20(\+%x)?\]$'%(rx,k) if k else r'R%x,\[R20\]$'%rx,op2)) or (mn2=='push' and op2=='R%x'%rx):
                ok=True; break
            if mn2 in ('ret','retei','sjmp','jump'): break
        if ok and n: print('%s:%04x k=%x reads=%d %s %s'%(b,a,k,n,mn,op))
