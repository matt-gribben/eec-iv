import sys
rom=open(sys.argv[1],'rb').read(); B=0x2000; b=lambda a: rom[a-B]
BASES={0xf0:0xBE00,0xf2:0xC0F4,0xf4:0xC368,0xf6:0xC9FC,0xf8:0xCF62,0xfa:0xD50C,0xfc:0xD766,0xfe:0xD7E2}
ST={0x76e0:'byte xs',0x76e5:'byte xs ys',0x76e8:'byte ys',0x76eb:'byte',0x7753:'word xs',0x7758:'word xs ys',0x775b:'word ys',0x775e:'word'}
lo,hi=int(sys.argv[2],16),int(sys.argv[3],16)
for p in range(lo,hi):
    if b(p)==0xEF:
        t=(p+3+(b(p+1)|b(p+2)<<8))&0xFFFF
        if t in ST:
            o=b(p+3)|((b(p+4)&0xf)<<8); base=BASES[0xf0+(b(p+4)>>4)]
            inp=b(p+5)|b(p+6)<<8
            print(hex(p),ST[t],'fn',hex(base+o),'input',hex(inp),'ret',hex(p+7))
