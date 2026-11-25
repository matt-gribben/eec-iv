"""xref.py ROM bank:addr ...: leads for references to a code address: the address as a little-endian
word anywhere in banks 0/1/8/9, and long call/jump (ef/e7 rel16), scall/sjmp (28-2f/20-27 rel11), and
conditional short jumps (d0-df, rel8) at every byte offset of the target's bank that land on it."""
import sys
SLOT={0:0,1:1,8:2,9:3}
rom=open(sys.argv[1],'rb').read()
def bank(b): return rom[SLOT[b]*0x10000:(SLOT[b]+1)*0x10000]
for s in sys.argv[2:]:
    b,a=s.split(':'); b=int(b); a=int(a,16)
    lo,hi=a&0xff,a>>8; out=[]
    for tb in (0,1,8,9):
        d=bank(tb); j=d.find(bytes([lo,hi]))
        while j!=-1:
            out.append('word@%x:%04x'%(tb,j)); j=d.find(bytes([lo,hi]),j+1)
    d=bank(b)
    for i in range(0x2000,0xfffd):
        op=d[i]
        if op in (0xef,0xe7):
            t=(i+3+((d[i+1]|d[i+2]<<8)))&0xffff
            if t==a: out.append('%s@%x:%04x'%('call' if op==0xef else 'jump',b,i))
        elif 0x20<=op<=0x2f:
            r=((op&7)<<8)|d[i+1]
            if r&0x400: r-=0x800
            t=(i+2+r)&0xffff
            if t==a: out.append('%s@%x:%04x'%('scall' if op>=0x28 else 'sjmp',b,i))
        elif 0xd0<=op<=0xdf:
            r=d[i+1]-256 if d[i+1]>127 else d[i+1]
            if (i+2+r)&0xffff==a: out.append('jcc@%x:%04x'%(b,i))
        elif 0x30<=op<=0x3f:
            r=d[i+2]-256 if d[i+2]>127 else d[i+2]
            if (i+3+r)&0xffff==a: out.append('jbit@%x:%04x'%(b,i))
    print(s,' '.join(out))
