import glob,os,sys
R=__import__('os').environ.get('EEC_CALIBRATIONS', 'research/09-calibrations')
def banks(p):
    d=open(p,'rb').read(); xdt='XDT2' in p
    sl=[8,1] if xdt else [1,8]
    m={}
    for i,b in enumerate(sl):
        x=bytearray(b'\xff'*0x10000); x[0x2000:]=d[i*0xE000:(i+1)*0xE000]; m[b]=x
    return m
ref=banks(R+'/CDAN4/roms/BBS4.BIN')
# signature sequences from BBS4
sigs={'gate 8:9286':(8,0x9286,0x9292-0x9286+0x30),'checksum 8:945b':(8,0x945b,0x948c-0x945b),
      'state 1:b9ab':(1,0xb9ab,0xba7a-0xb9ab),'svc31 1:9421':(1,0x9421,0x9460-0x9421)}
files=sorted(glob.glob(R+'/CDAN4/roms/*'))+glob.glob(R+'/CDAN6/roms/*')+glob.glob(R+'/CQAB1/roms/*')+glob.glob(R+'/CCAQA/roms/*')
for name,(b,a,n) in sigs.items():
    pat=bytes(ref[b][a:a+n])
    print('==',name,len(pat),'bytes')
    for f in files:
        m=banks(f)
        hit=[hex(i) for i in range(0x2000,0x10000-n) if m[b][i:i+n]==pat]
        print('  %-10s %s'%(os.path.basename(f),hit))
