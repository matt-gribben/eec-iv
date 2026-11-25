"""rng.py NAME bank:start bank:end : print the eec-dis listing lines from start to end (decoded from start)."""
import sys, subprocess
DIS=__import__('os').environ.get('EEC_DIS', 'eec-dis')
rom=sys.argv[1]; b,s=sys.argv[2].split(':'); e=int(sys.argv[3].split(':')[1],16); s=int(s,16)
out=subprocess.run([DIS,rom,'%s:%x'%(b,s),str(e-s+1)],capture_output=True,text=True).stdout.splitlines()[1:]
for l in out:
    a=int(l.split(':')[1],16)
    if a>e or a<s: break
    print(l[:78].rstrip())
