import sys,os,re; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); from rom import Rom
r=Rom(sys.argv[1]); SL={0:0,1:1,8:2,9:3}
def code(w):
    v=r.w(1,0x79DA+(w-0x900))
    s='PCBU'[v>>14]+'%04X'%(v&0x3FFF)
    return s
# scan banks 0,8,9 for "10 00 ef lo hi" -> 0:8525 and "ef lo hi" in bank 0 -> 8525
out=[]
for b in (0,8,9):
    base=SL[b]*0x10000
    for a in range(0x2000,0xFFF0):
        o=base+a; d=r.d
        tgt=None; ln=0
        if d[o]==0x10 and d[o+1] in (0x00,0x08) and d[o+2]==0xEF:
            t=(a+5+(d[o+3]|d[o+4]<<8))&0xFFFF; tgt=(d[o+1],t); ln=5
        elif d[o]==0xEF:
            t=(a+3+(d[o+1]|d[o+2]<<8))&0xFFFF; tgt=(b,t); ln=3
        if tgt and tgt in ((0,0x8525),(8,0x7C08)):
            w=d[o+ln]|d[o+ln+1]<<8
            if 0x900<=w<0xB00 and w%2==0:
                out.append((b,a,w,code(w)))
want=sys.argv[2:] 
for b,a,w,c in out:
    if not want or c in want: print('%d:%04X 0x%04X %s'%(b,a,w,c))
