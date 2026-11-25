import glob,os
R=__import__('os').environ.get('EEC_CALIBRATIONS', 'research/09-calibrations')
fams=['ATAFF','CCAQA','CDAN4','CDAN6','CQAB1','CVAF1','JCOL','MPAL6','N9XJ6','N9XL1','NGIC9','NGICA','RZASA','RZAU1','PYAF2']
tot=0;match=[]
for f in fams:
    for p in sorted(glob.glob(R+'/'+f+'/roms/*')):
        d=open(p,'rb').read()
        if len(d)==0x40000: b1=d[0x10000:0x20000]
        elif len(d)==0x1C000:
            b1=bytearray(b'\xff'*0x2000)+(d[0xE000:] if 'XDT2' in p else d[:0xE000])
        else: continue
        ok=all(x==0xff for x in b1[0xF000:0xF500])
        nonff=sum(1 for x in b1[0xF000:0xF500] if x!=0xff)
        tot+=1
        if ok: match.append(f+'/'+os.path.basename(p))
        print('%-6s %-55s rule=%s nonFF=%d'%(f,os.path.basename(p)[:55],ok,nonff))
print('images',tot,'match',len(match))
