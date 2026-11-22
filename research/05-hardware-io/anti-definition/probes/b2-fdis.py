# Listing that skips the 4 inline bytes after the lookup stubs and decodes them (table = [0xF0+R]+0x0ooo, input addr).
import subprocess,sys,re
DIS='emulator/target/release/eec-dis'
R=sys.argv[1]; rom=open(R,'rb').read()
STUB={0x77e6,0x7773,0x7768,0x77db,0x7770,0x776d,0x77e0,0x77e3}
BASES={0xf0:0xC000,0xf2:0xC1C4,0xf4:0xC79E,0xf6:0xCF34,0xf8:0xD31E,0xfa:0xD872,0xfc:0xDADA,0xfe:0xDB54}
def seg(a,end):
    out=[]
    while a<end:
        txt=subprocess.run([DIS,R,'%x'%a,'60'],capture_output=True,text=True).stdout.splitlines()
        nxt=None
        for l in txt:
            m=re.match(r'\s*([0-9a-f]{4}):',l)
            if not m: continue
            ad=int(m.group(1),16)
            if ad>=end: nxt=end;break
            out.append(l)
            m2=re.search(r'call\s+([0-9a-f]+)',l)
            if m2 and int(m2.group(1),16) in STUB:
                p=ad+3; w=rom[p-0x2000]|rom[p-0x2000+1]<<8; inp=rom[p+2-0x2000]|rom[p+3-0x2000]<<8
                reg=0xf0+(w>>12); t=BASES.get(reg,0)+(w&0xfff)
                out.append('        ;; inline: lookup 0x%04X (R%x+%x), input 0x%04X; ret %04x'%(t,reg,w&0xfff,inp,ad+7))
                nxt=ad+7;break
        else:
            nxt=ad+1 if txt else end
            # continue after last line
            last=[l for l in txt if re.match(r'\s*[0-9a-f]{4}:',l)]
            if last:
                la=int(last[-1].split(':')[0],16); nxt=la+ (len(last[-1].split(':')[1].split()[0].split(','))) 
        a=nxt
    return out
for rng in sys.argv[2:]:
    s,e=[int(x,16) for x in rng.split('-')]
    print('#### %04x-%04x'%(s,e)); print('\n'.join(seg(s,e)))
