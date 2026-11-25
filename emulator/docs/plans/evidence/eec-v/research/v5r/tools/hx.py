import sys; sys.path.insert(0,__import__('os').path.dirname(__file__)); from rom import Rom
r=Rom(sys.argv[1])
for spec in sys.argv[2:]:
    a,n=spec.split('/') if '/' in spec else (spec,'16')
    b,ad=a.split(':'); b=int(b); ad=int(ad,16); n=int(n)
    print('%d:%04X: %s'%(b,ad,r.hx(b,ad,n)))
