"""gaplin.py NAME [minlen]: linear-decode (eec-dis) every unwalked gap of banks 0/8/9 from its start and print
decoded instructions that name an SFR (R2-R23) as a direct operand, plus EI/DI/retei. Leads only (linear decode)."""
import sys, os, subprocess, re
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..')
DIS=__import__('os').environ.get('EEC_DIS', 'eec-dis')
name=sys.argv[1]; mn=int(sys.argv[2]) if len(sys.argv)>2 else 12
rom=os.path.join(R,'roms',name+'.bin')
for l in open(os.path.join(R,'out',name+'.gaps.tsv')):
    if not l.strip(): continue
    s,e,n=l.split('\t'); b=s[0]
    if b not in '089' or int(n)<mn: continue
    st=int(s[2:],16); en=int(e[2:],16)
    out=subprocess.run([DIS,rom,'%s:%x'%(b,st),str(en-st+1)],capture_output=True,text=True).stdout.splitlines()[1:]
    for x in out:
        m=re.match(r'(\w):(\w{4}): ([0-9a-f,]+)\s+(\S+)\s*(.*)',x)
        if not m: continue
        a=int(m.group(2),16)
        if a>en: break
        mnem,op=m.group(4),m.group(5)
        direct=[int(r,16) for r in re.findall(r'(?<![\[+])\bR([0-9a-f]{1,2})\b(?![+\]])',op)]
        if mnem in ('ei','di','retei') or any(2<=r<=0x23 for r in direct):
            print('%s\t%s-%s\t%s'%(x.strip()[:70],s,e.strip(),''))
