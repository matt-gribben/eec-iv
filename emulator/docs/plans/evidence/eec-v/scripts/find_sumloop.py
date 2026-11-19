import sys,re
def banks_of(d):
    if len(d)==114688:
        return [b'\xff'*0x2000 + d[i*0xE000:(i+1)*0xE000] for i in range(2)]
    return [d[i*0x10000:(i+1)*0x10000] for i in range(4)]
for p in sys.argv[1:]:
    d=open(p,'rb').read()
    for ci,b in enumerate(banks_of(d)):
        for m in re.finditer(rb'\x10[\x00-\x0f]\x66[\x01-\xff:2]', b, re.S):
            a=m.start()
            if b[a+3]&1:
                print(p,'chunk',ci,'%04x'%a, b[a-12:a+12].hex())
