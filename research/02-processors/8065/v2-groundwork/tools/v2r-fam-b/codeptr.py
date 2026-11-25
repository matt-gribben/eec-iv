"""codeptr.py NAME: leads for code pointers the walk missed. Lists walked 'ldw Rx,IMM' (a1) and 'push IMM' (c9)
whose IMM (same bank) lies in an unwalked gap and is not inside a walked instruction, with the next
walked instruction. Leads only."""
import sys, os, re
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..')
name=sys.argv[1]
L=[]; cov=set()
for l in open(os.path.join(R,'out',name+'.walked.txt')):
    p=l.split()
    if len(p)<3: continue
    b,a=p[0].split(':'); b=int(b,16); a=int(a,16); by=p[1].split(',')
    L.append((b,a,by,' '.join(p[2:-1])))
    for j in range(len(by)): cov.add((b,(a+j)&0xffff))
gaps=[]
for l in open(os.path.join(R,'out',name+'.gaps.tsv')):
    if l.strip():
        s,e,n=l.split('\t'); gaps.append((int(s[0],16),int(s[2:],16),int(e[2:],16)))
def ingap(b,a): return any(gb==b and s<=a<=e for gb,s,e in gaps)
for i,(b,a,by,t) in enumerate(L):
    if by[0] in ('a1','c9') and len(by)>=3:
        v=int(by[1],16)|int(by[2],16)<<8
        if v>=0x2000 and ingap(b,v) and (b,v) not in cov:
            nx=L[i+1][3] if i+1<len(L) else ''
            print('%x:%04x\t%s\t-> %x:%04x\tnext: %s'%(b,a,t,b,v,nx))
