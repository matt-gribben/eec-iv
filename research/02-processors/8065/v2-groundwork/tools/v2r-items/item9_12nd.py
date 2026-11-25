import sys,hashlib,itertools,os,glob
R=__import__('os').environ.get('EEC_CALIBRATIONS', 'research/09-calibrations')
f=glob.glob(R+'/roms/public/unknown-layout/pcmhacking/12ND*')[0]
d=open(f,'rb').read()
print('file',os.path.basename(f),len(d),hashlib.sha256(d).hexdigest())
S=[d[i*0x10000:(i+1)*0x10000] for i in range(4)]
def h(b): return ' '.join('%02x'%x for x in b)
for i,s in enumerate(S):
    nff=sum(1 for x in s[0x2000:] if x!=0xff)
    vid=s[0xff06:0xff30]
    print(f'slot{i}: non-FF bytes in 0x2000-FFFF={nff}; 0x2000: {h(s[0x2000:0x2008])}; FF06: {vid!r}; sha {hashlib.sha256(s).hexdigest()[:16]}')
    print('   below 0x2000 non-FF:',sum(1 for x in s[:0x2000] if x!=0xff))
# rule checks
def boot(m): return m[0x2000]==0xff and m[0x2001]==0xfa
def b1(m): return m[0x2000:0x2004]==bytes([0x27,0xfe,0x0c,0x20])
def vid(m):
    w=m[0xff06:0xff30]
    return any(w[i:i+4]==b'.HEX' and all(chr(c).isalnum() for c in w[i-4:i]) for i in range(4,len(w)-4))
print('rule1 boot stub slots',[i for i in range(4) if boot(S[i])])
print('rule2 bank1 header slots',[i for i in range(4) if b1(S[i])])
print('rule3 VID slots',[i for i in range(4) if vid(S[i])])
# compare to NGIC9 members' banks
ng=sorted(glob.glob(R+'/NGIC9/roms/*.bin'))+sorted(glob.glob(R+'/NGICA/roms/*.bin'))
for g in ng:
    e=open(g,'rb').read()
    E=[e[i*0x10000:(i+1)*0x10000] for i in range(4)]
    diffs=[sum(1 for a,b in zip(S[i],E[i]) if a!=b) for i in range(4)]
    print('%-60s diff per slot (0,1,8,9 order) %s'%(os.path.basename(g)[:60],diffs))
# checksum: NGIC ranges 8:2000-FFFF + 1:2000-9FFF + 0:2000-FFFF + 9:2000-FEFF (from pats.md 1.10 and the code); find loops in bank 8 of NGIC9A5
def s16(m,a0,a1):
    t=0
    for a in range(a0,a1+1,2): t=(t+m[a]+(m[a+1]<<8))&0xffff
    return t
A5=open(R+'/NGIC9/roms/12AF_NGIC9A5.256k.bin','rb').read(); A=[A5[i*0x10000:(i+1)*0x10000] for i in range(4)]
print('12ND bank1 sum 2000-9FFF %04x, bank9 2000-FEFF %04x'%(s16(S[1],0x2000,0x9ffe),s16(S[3],0x2000,0xfefe)))
print('NGIC9A5 bank0 %04x bank1 %04x bank8 %04x bank9 %04x'%(s16(A[0],0x2000,0xfffe),s16(A[1],0x2000,0x9ffe),s16(A[2],0x2000,0xfffe),s16(A[3],0x2000,0xfefe)))
print('12ND with NGIC9A5 banks 0,8: %04x'%((s16(A[0],0x2000,0xfffe)+s16(S[1],0x2000,0x9ffe)+s16(A[2],0x2000,0xfffe)+s16(S[3],0x2000,0xfefe))&0xffff))
# all 24 orders of 12ND alone
for p in itertools.permutations(range(4)):
    m={b:S[p[j]] for j,b in enumerate([0,1,8,9])}
    t=(s16(m[8],0x2000,0xfffe)+s16(m[1],0x2000,0x9ffe)+s16(m[0],0x2000,0xfffe)+s16(m[9],0x2000,0xfefe))&0xffff
    if t==0: print('order passes',p)
print('bank-1 vectors 1:2010..:',h(S[1][0x2010:0x2030]))
print('bank9 2000-2010:',h(S[3][0x2000:0x2010]),' bank9 stub span non-FF from 0x2000:',[hex(a) for a in range(0x2000,0x2200) if S[3][a]!=0xff][:3],hex(max(a for a in range(0x2000,0xff00) if S[3][a]!=0xff)))
print('9:FF00-FFFF:',S[3][0xff00:0xffb0])
