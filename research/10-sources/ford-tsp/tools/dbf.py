import struct,sys
def read(path):
    f=open(path,'rb').read()
    ver,y,m,d,n,hl,rl=struct.unpack('<BBBBIHH',f[:12])
    fields=[];o=32
    while f[o]!=0x0D:
        name=f[o:o+11].split(b'\0')[0].decode('latin1');t=chr(f[o+11]);ln=f[o+16];dc=f[o+17]
        fields.append((name,t,ln,dc));o+=32
    rows=[]
    for i in range(n):
        r=f[hl+i*rl:hl+(i+1)*rl]
        if not r or r[0:1]==b'*': continue
        p=1;row={}
        for name,t,ln,dc in fields:
            v=r[p:p+ln];p+=ln
            if t in 'CND L': row[name]=v.decode('latin1').strip()
            elif t in 'MG' and ln==4: row[name]=struct.unpack('<I',v)[0]
            elif t=='I': row[name]=struct.unpack('<i',v)[0]
            else: row[name]=v.hex()
        rows.append(row)
    return fields,rows
if __name__=='__main__':
    fl,rows=read(sys.argv[1])
    print(fl); print(len(rows))
    lim=int(sys.argv[2]) if len(sys.argv)>2 else 10
    for r in rows[:lim]: print(r)
