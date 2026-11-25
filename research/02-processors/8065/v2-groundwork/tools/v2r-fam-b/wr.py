"""wr.py NAME bank:start bank:end: print walked instructions in the range (from out/NAME.walked.txt)."""
import sys, os
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..')
n=sys.argv[1]; b,s=sys.argv[2].split(':'); e=int(sys.argv[3].split(':')[1],16); s=int(s,16)
for l in open(os.path.join(R,'out',n+'.walked.txt')):
    k=l.split(' ',1)[0]; bb,aa=k.split(':')
    if bb==b and s<=int(aa,16)<=e: print(l.rstrip()[:96])
