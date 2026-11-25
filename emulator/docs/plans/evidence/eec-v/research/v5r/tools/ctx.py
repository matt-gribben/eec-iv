import sys,os
L=os.path.join(os.path.dirname(os.path.abspath(__file__)),'lst')
for spec in sys.argv[1:]:
    f,s,e=spec.split(':'); s=int(s,16); e=int(e,16)
    print('==',spec)
    for l in open(os.path.join(L,f+'.txt')):
        try: a=int(l.split(':')[1],16)
        except: continue
        if s<=a<e: print(l.rstrip())
