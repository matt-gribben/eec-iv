"""gapcheck.py NAME: for each gapscan hit, linear-decode its gap from the gap start with eec-dis and report
whether the hit is an instruction boundary there (ALIGNED + the decoded line) or inside another instruction."""
import sys, os, subprocess
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..')
DIS=__import__('os').environ.get('EEC_DIS', 'eec-dis')
name=sys.argv[1]; rom=os.path.join(R,'roms',name+'.bin')
for l in open(os.path.join(R,'out',name+'.gapscan.tsv')):
    if l.startswith('#') or not l.strip(): continue
    at,lab,by,rg=l.rstrip('\n').split('\t')
    b=at.split(':')[0]; s=rg.split('-')[0]; a=int(at.split(':')[1],16)
    st=int(s.split(':')[1],16)
    out=subprocess.run([DIS,rom,'%s:%x'%(b,st),str(a-st+8)],capture_output=True,text=True).stdout.splitlines()[1:]
    hit=None; cover=None
    for x in out:
        try: xa=int(x.split(':')[1],16); xb=x.split()[1].split(',')
        except Exception: continue
        if xa==a: hit=x
        if xa<a<xa+len(xb): cover=x
    print('%s\t%s\t%s'%(at,lab,('ALIGNED  '+hit.strip()) if hit else ('inside   '+(cover or '?').strip())))
