import json,sys
S=sys.argv[1]
rom=open('research/09-calibrations/roms/public/eec-iv/eecanalyzer/VET1/VET1.BIN','rb').read()
B=lambda a: rom[a-0x2000]
base={0:0xBE00,2:0xC0F4,4:0xC368,6:0xC9FC,8:0xCF62,0xa:0xD50C,0xc:0xD766,0xe:0xD7E2}
rows=json.loads(open(S+'/b3/rows.json').read())
for r in rows:
    out=[]
    for ret in r['returns'].split(','):
        ret=int(ret,16); s='?'
        if B(ret-7)==0xEF:
            tgt=(ret-4+(B(ret-6)|B(ret-5)<<8))&0xffff
            w=B(ret-4)|B(ret-3)<<8; inp=B(ret-2)|B(ret-1)<<8
            s=f'call{tgt:04X} fn={base.get(w>>12,0)+(w&0xfff):04X} in={inp:04X}'
        elif (B(ret-6)&0xf8)==0x28:
            off=((B(ret-6)&7)<<8|B(ret-5)); off= off-0x800 if off&0x400 else off
            tgt=(ret-4+off)&0xffff
            w=B(ret-4)|B(ret-3)<<8; inp=B(ret-2)|B(ret-1)<<8
            s=f'scall{tgt:04X} fn={base.get(w>>12,0)+(w&0xfff):04X} in={inp:04X}'
        out.append(f'{ret:04X}:{s}')
    print(r['addr'],r['kind'],r['dims'],'|',' '.join(out))
