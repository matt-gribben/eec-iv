import re,sys
BASE={'R6a':0x180,'R6c':0x280,'R6e':0x380,'R70':0x480,'R72':0x580,'R74':0x7C0,'R76':0xDC53,'Rf0':0xC000,'Rf2':0xC1C4,'Rf4':0xC79E,'Rf6':0xCF34,'Rf8':0xD31E,'Rfa':0xD872,'Rfc':0xDADA,'Rfe':0xDB54}
for l in open(sys.argv[1]):
    l=l.rstrip()
    m=re.match(r"^([0-9a-f]{4}):\s+(\S+)",l)
    long=False
    if m:
        b=m.group(2).split(',')
        i=2 if b[0]=='fe' else 1
        if len(b)>i: long=int(b[i],16)&1==1
    def f(mm):
        r,d=mm.group(1),mm.group(2)
        v=int(d,16)
        if r in BASE:
            if not long and v>=0x80: v-=0x100
            return "[%s+%s]{%04x}"%(r,d,(BASE[r]+v)&0xFFFF)
        if r=='R0': return "[R0+%s]{%04x}"%(d,v)
        return mm.group(0)
    print(re.sub(r"\[(R[0-9a-f]+)\+([0-9a-f]+)\]",f,l))
