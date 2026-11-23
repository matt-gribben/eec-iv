import sys
L=open(sys.argv[1]).read().splitlines()
args=sys.argv[2:]
for i in range(0,len(args),2):
    a,b=int(args[i],16),int(args[i+1],16)
    for l in L:
        try: x=int(l.split(':')[0],16)
        except: continue
        if a<=x<=b: print(l)
    print('---')
