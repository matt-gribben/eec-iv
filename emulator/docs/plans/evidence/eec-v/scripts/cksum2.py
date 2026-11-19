import sys, struct, re, itertools
def chunks(d):
    if len(d)==114688:
        return [b'\xff'*0x2000 + d[i*0xE000:(i+1)*0xE000] for i in range(2)]
    return [d[i*0x10000:(i+1)*0x10000] for i in range(4)]
pat = re.compile(rb'\xa1\x00\x20(.)\xb1\xff.(\x10[\x00-\x0f])?\x66(.)(.)\x89(..)(.)([\xd1\xd3])', re.S)
for p in sys.argv[1:]:
    d=open(p,'rb').read(); C=chunks(d)
    loops=None
    for ci,c in enumerate(C):
        ms=[m for m in pat.finditer(c) if m.group(3)[0]==m.group(1)[0]+1]
        if len(ms)>=2:
            # take the first cluster of consecutive loops
            first=ms[0].start(); cl=[m for m in ms if m.start()-first < 0x80]
            loops=(ci, first, [((m.group(2)[1]&0xF) if m.group(2) else None, struct.unpack('<H',m.group(5))[0]) for m in cl])
            break
    if not loops:
        print(p,'NO LOOP FOUND'); continue
    ci, at, L = loops
    def wsum(c,end):
        return sum(struct.unpack('<%dH'%((end+2-0x2000)//2), c[0x2000:end+2]))&0xFFFF
    nb=len(C)
    cand = [1,8] if nb==2 else [0,1,8,9]
    ok=[]
    for perm in itertools.permutations(cand):
        bank_of_chunk=dict(zip(range(nb),perm)); chunk_of_bank={b:i for i,b in bank_of_chunk.items()}
        used={b for b,_ in L if b is not None}
        rest=[b for b in cand if b not in used]
        for dflt in rest:
            s=0
            for b,end in L:
                bb = b if b is not None else dflt
                s += wsum(C[chunk_of_bank[bb]], end)
            if s & 0xFFFF == 0:
                ok.append((perm, dflt))
    print(f"{p}: loop in chunk{ci}@{at:04x} ranges={[(('bank%d'%b) if b is not None else 'dflt', '2000-%04x'%(e+1)) for b,e in L]} PASS-orders={ok}")
