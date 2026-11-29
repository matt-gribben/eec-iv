"""IDICOMP decompressor for files inside Ford TSP 'BAY POD' archives.

Format (worked out 2026-11-29 from the 2007/08 US TSP DVD; every GIF decoded ends with its ';'
trailer and every PDF with %%EOF, which is the check that the rules below are complete):

  "IDICOMP", then chunks: int16 LE n.
    n == 0  end.
    n <  0  -n bytes stored as they are.
    n >  0  n bytes of LZ data, decoded into the same output (window = all output so far).
  LZ data: a uint16 LE flag word, read MSB first, covers the next 16 items.
    flag 0: one literal byte.
    flag 1: two bytes b0 b1; hi = b0 >> 4, lo = b0 & 0xF.
      hi == 0: run of (lo + 3) copies of byte b1.
      hi == 1: one more byte c; run of (((lo << 8) | b1) + 19) copies of c.
      hi == 2: one more byte c; copy (c + 16) bytes from ((b1 << 4) | lo) + 3 back.
      hi >= 3: copy hi bytes from ((b1 << 4) | lo) + 3 back.
"""
import struct
class Bad(Exception): pass
def lz(block, out, log=None):
    i=0; n=len(block)
    while i < n:
        if i+2>n: break
        flags=struct.unpack('<H',block[i:i+2])[0]; i+=2
        for bit in range(15,-1,-1):
            if i>=n: break
            if flags>>bit & 1:
                b0,b1=block[i],block[i+1]; i+=2
                hi=b0>>4; lo=b0&0xF
                if hi==0:
                    cnt=lo+3; out.extend(bytes([b1])*cnt)
                    if log is not None: log.append(('RLE',cnt,b1))
                    continue
                if hi==1:
                    cnt=((lo<<8)|b1)+19; out.extend(bytes([block[i]])*cnt); i+=1
                    if log is not None: log.append(('RLEL',cnt))
                    continue
                dist=((b1<<4)|lo)+3
                if hi==2:
                    ln=block[i]+16; i+=1
                else: ln=hi
                if dist>len(out): raise Bad('dist %d > out %d at %d'%(dist,len(out),i))
                s=len(out)-dist
                for k in range(ln): out.append(out[s+k])
                if log is not None: log.append(('REF',ln,dist))
            else:
                out.append(block[i]); i+=1
def decode(d, trace=False):
    if d[:9]!=b'\x01IDICOMP\x01': return d
    p=9; out=bytearray()
    while p+2<=len(d):
        l=struct.unpack('<h',d[p:p+2])[0]; p+=2
        if l==0: break
        if l<0:
            out+=d[p:p-l]; p+=-l
        else:
            lz(d[p:p+l], out); p+=l
        if trace: print('chunk',l,'->',len(out))
    return bytes(out)
