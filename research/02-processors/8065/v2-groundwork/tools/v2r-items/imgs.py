import os
R=__import__('os').environ.get('EEC_CALIBRATIONS', 'research/09-calibrations')
DIS=__import__('os').environ.get('EEC_DIS', 'eec-dis')
IM={'P3M':('P3MA/roms/P3M.bin',[8]),'A4X2':('CCAQA/roms/A4X2.BIN',[1,8]),'VML0':('CCAQA/roms/VML0.BIN',[1,8]),
'BBS4':('CDAN4/roms/BBS4.BIN',[1,8]),'JJE1':('CDAN6/roms/JJE1.BIN',[1,8]),'XDT2':('CQAB1/roms/XDT2.BIN',[1,8]),
'CBR2':('RZAU1/roms/CBR2.bin',[0,1,8,9]),'MPON':('RZASA/roms/MPON_200601b3b2.bin',[0,1,8,9]),
'NGIC9A5':('NGIC9/roms/12AF_NGIC9A5.256k.bin',[0,1,8,9]),'NGICA2Z':('NGICA/roms/22VA_NGICA2Z.256k.bin',[0,1,8,9]),
'RUTH':('ATAFF/roms/RUTH.bin',[0,1,8,9]),'PYAF2':('PYAF2/roms/2L2AAC_PYAF246.256k.bin',[0,1,8,9]),
'DNL0':('CVAF1/roms/DNL0_256k.bin',[0,1,8,9]),'JCOL':('JCOL/roms/JCOL_170919c2_NW.bin',[0,1,8,9]),
'ROGER':('MPAL6/roms/Roger_Stock.bin',[0,1,8,9]),'N9XJ6':('N9XJ6/roms/WADC (updated to WADE)(N9XJ6D7).bin',[0,1,8,9]),
'N9XL1':('N9XL1/roms/WANA AU1 (N9XL1N6).bin',[0,1,8,9])}
FAM={'P3M':'P3M','A4X2':'CCAQA','VML0':'CCAQA','BBS4':'CDAN4','JJE1':'CDAN6','XDT2':'CQAB1','CBR2':'RZASA','MPON':'RZASA',
'NGIC9A5':'NGIC9','NGICA2Z':'NGICA2Z','RUTH':'ATAFF','PYAF2':'PYAF2','DNL0':'CVAF1','JCOL':'JCOL','ROGER':'MPAL6','N9XJ6':'N9XJ6','N9XL1':'N9XL1'}
def path(k): return os.path.join(R,IM[k][0])
_c={}
def bank(k,b):
    """return 64K bytearray of bank b (addresses 0x0000-0xFFFF; below 0x2000 = 0xFF)"""
    key=(k,b)
    if key in _c: return _c[key]
    d=open(path(k),'rb').read()
    n=len(d)
    out=bytearray(b'\xff'*0x10000)
    if n==57344: slots=[8]; base=0x2000; sz=0xE000
    elif n==114688:
        slots=[8,1] if k=='XDT2' else [1,8]; base=0x2000; sz=0xE000
    else: slots=[0,1,8,9]; base=0; sz=0x10000
    i=slots.index(b)
    out[base:base+sz]=d[i*sz:(i+1)*sz] if base==0 else d[i*sz:(i+1)*sz]
    _c[key]=out
    return out
