# Decode the ANTI timer table walked by 0xBA09-0xBA70 (entry: ctrl, addr word, [mask, reg] when ctrl.0).
rom=open("research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin","rb").read()
B=lambda a: rom[a-0x2000]
import sys
a=int(sys.argv[1],16)
while True:
    c=B(a)
    if c==0: print("%04x: end"%a); break
    ad=B(a+1)|B(a+2)<<8; s="%04x: ctrl %02x addr 0x%04X"%(a,c,ad); a+=3
    if c&1: s+=" when %s R%02x&0x%02x"%("clear" if c&8 else "set",B(a+1),B(a)); a+=2
    rate="1/1024 s" if c&0x20 else ("1/8 s" if c&0x40 else ("1 s" if c&0x80 else "?"))
    s+=" | %s %s %s"%("word" if c&2 else "byte","down" if c&4 else "up",rate)
    print(s)
