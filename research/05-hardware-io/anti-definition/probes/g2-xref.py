import sys,re
lst=open(sys.argv[1]).read().splitlines()
bases={'R6a':0x180,'R6c':0x280,'R6e':0x380,'R70':0x480,'R72':0x580,'R0':0}
for a in sys.argv[2:]:
    A=int(a,16); pats=[]
    for r,v in bases.items():
        d=A-v
        if r=='R0':
            pats.append(r'\[R0\+%x\]'%A)
        elif -128<=d<=127:
            pats.append(r'\[%s\+%x\]'%(r,d&0xff))
        elif 0<=d<0x10000:
            pass
    if A<0x100: pats.append(r'\bR%x\b'%A)
    pats.append(r'\b%x\b'%A)
    rx=re.compile('|'.join(pats),re.I)
    print('==',a,pats)
    for l in lst:
        if rx.search(l): print(l)
