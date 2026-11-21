import sys, re
# Find the A9L-style background dispatcher: ldzbw R30,Rx ; ad2w R30,LIST ; push RET ; push [R30]
for path in sys.argv[1:]:
    b = open(path,'rb').read()
    base = 0x2000
    for m in re.finditer(rb'\xac(.)\x30\x65(..)\x30\xc9(..)\xca\x30', b, re.S):
        off = m.start()
        reg = m.group(1)[0]; lst = int.from_bytes(m.group(2),'little'); ret = int.from_bytes(m.group(3),'little')
        # cmpb Rx,limit before it
        pre = b[off-5:off]
        lim = pre[1] if pre[0]==0x99 else None
        print(f"{path.split('/')[-1]}: dispatcher at {base+off:04x} reg R{reg:02x} list {lst:04x} ret {ret:04x} limit {lim if lim is None else hex(lim)}")
        n = (lim//2+1) if lim else 40
        ents = [int.from_bytes(b[lst-base+2*i:lst-base+2*i+2],'little') for i in range(n+1)]
        print('   entries:', ' '.join(f'{e:04x}' for e in ents))
