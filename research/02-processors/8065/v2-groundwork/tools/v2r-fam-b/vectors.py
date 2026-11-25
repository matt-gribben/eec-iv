"""vectors.py ROM [ROM...]: resolve the 40 vector words of every bank of an 8065 image.
Prints prio, bank, vector word, chain of stubs, and the final cell (handler bank:addr, '-' lone RETEI, 'd' pushp;popp;retei)."""
import subprocess, sys, re
DIS=__import__('os').environ.get('EEC_DIS', 'eec-dis')
SLOT={0:0,1:1,8:2,9:3}
def rd(rom,b,a,n=1): o=SLOT[b]*0x10000+a; return rom[o:o+n]
def dis(path,b,a,n=4):
    out=subprocess.run([DIS,path,'%x:%x'%(b,a),str(n)],capture_output=True,text=True).stdout.splitlines()[1:]
    r=[]
    for l in out:
        m=re.match(r'(\w):(\w+): ([0-9a-f,]+)\s+(\S+)\s*(.*)',l)
        if m: r.append((int(m.group(2),16),m.group(3),m.group(4),m.group(5).strip()))
    return r
def follow(path,rom,b,a,depth=0):
    chain=['%x:%04x'%(b,a)]
    ins=dis(path,b,a,4)
    if not ins: return chain,'?'
    a0,by,mn,op=ins[0]
    if by=='f1': return chain,'-'
    if mn=='pushp' and len(ins)>2 and ins[1][2]=='popp' and ins[2][2]=='retei': return chain,'d'
    nb=b
    if mn=='rombank':
        m=re.match(r'(\d);\s*(\S+)\s*(.*)',op); nb=int(m.group(1)); mn=m.group(2); op=m.group(3)
    if mn in ('jump','sjmp','ljmp','ljump') and depth<4:
        t=int(op.split()[-1],16)
        c,cell=follow(path,rom,nb,t,depth+1)
        return chain+c,cell
    return chain,'%x:%04x'%(b,a)
for path in sys.argv[1:]:
    rom=open(path,'rb').read()
    print('#',path)
    cells={}
    for b in (0,1,8,9):
        for p in range(40):
            w=int.from_bytes(rd(rom,b,0x2010+2*p,2),'little')
            chain,cell=follow(path,rom,b,w)
            cells.setdefault(p,[]).append((b,w,cell,'>'.join(chain)))
    for p in range(40):
        s=set(c[2] for c in cells[p])
        print('p%02d'%p,'|'.join('%x:%04x->%s'%(b,w,cell) for b,w,cell,ch in cells[p]),'SAME' if len(s)==1 else 'DIFF')
