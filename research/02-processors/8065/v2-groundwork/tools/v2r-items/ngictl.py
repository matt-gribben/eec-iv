import sys; sys.path.insert(0,__import__('os').path.dirname(__file__))
from imgs import bank
k=sys.argv[1]; want=[int(x,16) for x in sys.argv[2].split(',')]
m=bank(k,1); a=0x87b6; n=0
while m[a]:
    f=m[a]; ad=m[a+1]|m[a+2]<<8; ext=''
    L=3
    if f&1: ext=' cond [0x%02x]&0x%02x %s'%(m[a+4],m[a+3],'!=0' if f&8 else '==0'); L=5
    unit='244t' if f&0x20 else ('31250t' if f&0x40 else '250000t')
    if ad in want or not want: print('1:%04x %s f=%02x %s %s %s%s'%(a,m[a:a+L].hex(' '),f,hex(ad),'word' if f&2 else 'byte','down' if f&4 else 'up',' unit='+unit+ext))
    a+=L; n+=1
print('records',n,'end',hex(a))
