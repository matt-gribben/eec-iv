"""Reader for Ford TSP archive files (content/<lang>/*.arc on the TSP DVD).

'BAY POD' archives: magic "BAY POD", one byte (0x02), uint32 LE count n, uint32 LE name-table size,
then n entries of four uint32 LE (name offset, name length, data offset, data size), then the name
table, then the data. Each member is IDICOMP-compressed (see idicomp.py).
'POD BAY' archives (the recall book): the same data, but the entry table is scrambled; scan() finds
each IDICOMP stream instead, without names.
"""
import struct,sys,os
def entries(path):
    d=open(path,'rb').read()
    assert d[:7]==b'BAY POD', d[:8]
    n,ns=struct.unpack('<II',d[9:17])
    names=d[17+16*n:17+16*n+ns]
    out=[]
    for i in range(n):
        no,nl,off,sz=struct.unpack('<IIII',d[17+16*i:33+16*i])
        out.append((names[no:no+nl].decode('latin1'),d[off:off+sz]))
    return out
if __name__=='__main__':
    for name,data in entries(sys.argv[1]):
        print(len(data),name,data[:16])

def scan(path):
    """For 'POD BAY' (obfuscated directory) archives: decode every IDICOMP stream found."""
    import idicomp  # noqa: same directory
    d=open(path,'rb').read(); out=[]; p=0; M=b'\x01IDICOMP\x01'
    while True:
        p=d.find(M,p)
        if p<0: break
        q=d.find(M,p+9); seg=d[p: q if q>0 else len(d)]
        try: out.append(idicomp.decode(seg))
        except Exception as x: out.append(('ERR',str(x)))
        p=p+9
    return out
