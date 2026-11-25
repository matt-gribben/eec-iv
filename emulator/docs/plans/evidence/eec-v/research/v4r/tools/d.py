import sys; sys.path.insert(0, __import__('os').path.dirname(__file__))
from rom import show
n=sys.argv[1]
for spec in sys.argv[2:]:
    a,c=(spec.split('/')+['30'])[:2]
    bk,ad=a.split(':')
    show(n,int(bk,16),int(ad,16),int(c)); print('----')
