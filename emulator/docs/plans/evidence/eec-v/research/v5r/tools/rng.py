import sys
p,s,e=sys.argv[1],int(sys.argv[2],16),int(sys.argv[3],16)
for l in open(p):
    try: a=int(l.split(':')[1],16)
    except: continue
    if s<=a<e: print(l.rstrip())
