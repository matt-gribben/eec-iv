import sys,os,re,glob; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from imgs import bank,IM
k=sys.argv[1]; S=int(sys.argv[2],16)
L=os.path.join(os.path.dirname(os.path.abspath(__file__)),'lin')
lin={}
for fn in glob.glob(L+'/%s.*.lin'%k):
    for l in open(fn):
        p=l.split(':')
        try: lin[(int(p[0],16),int(p[1],16))]=l.rstrip()
        except: pass
keys=sorted(lin)
for E in range(S-16,S+1):
  for b in IM[k][1]:
    m=bank(k,b)
    for a in range(0x2000,0xfffc):
        o=m[a]; t=None
        if o==0xef: t=(a+3+(m[a+1]|m[a+2]<<8))&0xffff
        elif 0x28<=o<=0x2f:
            d=((o&7)<<8)|m[a+1]
            if d&0x400: d-=0x800
            t=(a+2+d)&0xffff
        if t==E and (b==8 or (m[a-2]==0x10 and m[a-1]==8)) and (b,a) in lin:
            i=keys.index((b,a))
            print('entry %04x call at %x:%04x |'%(E,b,a),' | '.join(lin[keys[j]].split(None,2)[-1] if False else re.sub(r'^\S+\s+\S+\s+','',lin[keys[j]]) for j in range(i-3,i)))
