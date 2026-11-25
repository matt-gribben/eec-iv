import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); from rom import Rom
r=Rom(sys.argv[1]); p=int(sys.argv[2],16); ram=int(sys.argv[3],16)
while True:
    fl=r.b(1,p); p+=1
    if fl==0: print('end 1:%04X'%(p-1)); break
    n=r.b(1,p); p+=1
    if n==0: continue
    word=fl&2
    if word and ram&1: ram+=1
    src='R3C' if fl&0x20 else ('R28' if fl&0x40 else 'R2A')
    for i in range(n):
        cond=''
        if fl&1:
            # chain of [flags][mask][addr lo][addr hi]
            while True:
                f2,m,a=r.b(1,p),r.b(1,p+1),r.w(1,p+2); p+=4
                cond+=' [%s 0x%04X&%02X %s]'%('nz' if f2&8 else 'z',a,m,'more' if f2&0x10 else '')
                if not f2&0x10: break
        print('0x%04X %s %s %s%s'%(ram,'w' if word else 'b',src,'down' if fl&4 else 'up',cond))
        ram+= 2 if word else 1
