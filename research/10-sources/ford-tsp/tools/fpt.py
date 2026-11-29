import struct
class FPT:
    def __init__(s,path):
        s.d=open(path,'rb').read(); s.bs=struct.unpack('>H',s.d[6:8])[0]
    def get(s,blk):
        o=blk*s.bs; t,l=struct.unpack('>II',s.d[o:o+8]); return s.d[o+8:o+8+l]
def memo_ptr(hexval):
    v=bytes.fromhex(hexval).decode('latin1').strip()
    return int(v) if v else 0
