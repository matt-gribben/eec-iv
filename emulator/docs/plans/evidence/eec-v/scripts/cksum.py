import sys, struct
def banks_of(d):
    if len(d)==114688:
        return [b'\xff'*0x2000 + d[i*0xE000:(i+1)*0xE000] for i in range(2)]
    return [d[i*0x10000:(i+1)*0x10000] for i in range(4)]
for p in sys.argv[1:]:
    d=open(p,'rb').read(); B=banks_of(d)
    W=[struct.unpack('<32768H', b) for b in B]
    P=[]
    for w in W:
        acc=[0]
        for x in w: acc.append((acc[-1]+x)&0xFFFF)
        P.append(acc)
    def ws(bi,s,e): # inclusive word addr s..e (byte addrs even)
        return (P[bi][e//2+1]-P[bi][s//2])&0xFFFF
    hits=set()
    for ti,w in enumerate(W):
        for k in range(0x1000, 0x7FFF):
            s=w[k]; e=w[k+1]
            if s>=0x2000 and e>s+0x400 and not (s&1) and e<=0xFFFF:
                ee = e if not (e&1) else e-1
                for bi in range(len(W)):
                    for (a,b) in ((s,ee),(s,ee-2)):
                        if ws(bi,a,b)==0:
                            hits.add((ti,2*k,bi,a,b))
    # 2-bank combined whole sums
    tot=[ws(bi,0x2000,0xFFFE) for bi in range(len(W))]
    print(p, 'banksums2000-FFFF', [f'{t:04x}' for t in tot], 'all', f'{sum(tot)&0xFFFF:04x}')
    for h in sorted(hits)[:10]:
        print('   table in chunk%d @%04x -> range %04x-%04x in chunk%d sums 0'%(h[0],h[1],h[3],h[4],h[2]))
