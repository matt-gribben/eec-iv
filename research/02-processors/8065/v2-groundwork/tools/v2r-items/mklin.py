import sys,subprocess,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from imgs import *
out=sys.argv[1]
for k,(p,banks) in IM.items():
    for b in banks:
        fn=os.path.join(out,f'{k}.{b}.lin')
        if os.path.exists(fn): continue
        r=subprocess.run([DIS,path(k),f'{b:x}:2000','70000'],capture_output=True,text=True).stdout.splitlines()
        lines=[];prev=0
        for l in r[1:]:
            a=int(l.split(':')[1],16)
            if a<prev: break
            prev=a; lines.append(l)
        open(fn,'w').write('\n'.join(lines)+'\n')
        print(k,b,len(lines))
