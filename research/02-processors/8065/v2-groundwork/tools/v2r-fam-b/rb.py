"""rb.py ROM bank:addr[,n] ...: print n bytes (default 16) at each bank address of a [0,1,8,9] image."""
import sys
SLOT={0:0,1:1,8:2,9:3}
rom=open(sys.argv[1],'rb').read()
for s in sys.argv[2:]:
    ba,_,n=s.partition(','); b,a=ba.split(':'); b=int(b); a=int(a,16); n=int(n,0) if n else 16
    o=SLOT[b]*0x10000+a
    d=rom[o:o+n]
    print('%x:%04x'%(b,a), ' '.join('%02x'%x for x in d), ' words:', ' '.join('%04x'%(d[i]|d[i+1]<<8) for i in range(0,len(d)-1,2)))
