import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); from rom import Rom
# usage: pyaf_dtc.py ROM target_bank:addr[,..] lo hi   -> call sites whose inline word is in [lo,hi]
r=Rom(sys.argv[1]); SL={0:0,1:1,8:2,9:3}
tg=set(); 
for t in sys.argv[2].split(','):
    b,a=t.split(':'); tg.add((int(b),int(a,16)))
lo=int(sys.argv[3],16); hi=int(sys.argv[4],16)
d=r.d
for b in (0,8,9):
    base=SL[b]*0x10000
    for a in range(0x2000,0xFFF0):
        o=base+a; hit=None
        if d[o]==0x10 and d[o+1] in (0,8,9) and d[o+2]==0xEF:
            t=(a+5+(d[o+3]|d[o+4]<<8))&0xFFFF; hit=((d[o+1],t),5)
        elif d[o]==0xEF:
            t=(a+3+(d[o+1]|d[o+2]<<8))&0xFFFF; hit=((b,t),3)
        if hit and hit[0] in tg:
            ln=hit[1]; w=d[o+ln]|d[o+ln+1]<<8
            if lo<=w<=hi:
                code=r.w(1,0x955C+(w-0x900))
                print('%d:%04X -> %d:%04X word 0x%04X code %s%04X'%(b,a,hit[0][0],hit[0][1],w,'PCBU'[code>>14],code&0x3FFF))
