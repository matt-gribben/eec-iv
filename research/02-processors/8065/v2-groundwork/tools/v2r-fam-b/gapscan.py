"""gapscan.py NAME: byte-search the unwalked non-FF ranges (out/NAME.gaps.tsv) of banks 0, 8, 9 for the write
encodings of the interrupt mask/pending registers, HSO command register and watchdog register, at every offset.
Leads only: each hit is a byte pattern, not a decoded instruction."""
import sys, re, os
SLOT={0:0,1:1,8:2,9:3}
name=sys.argv[1]; R=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..')
rom=open(os.path.join(R,'roms',name+'.bin'),'rb').read()
def B(b): return rom[SLOT[b]*0x10000:(SLOT[b]+1)*0x10000]
P=[]  # (label, regex over hex string)
for r,lab in ((0x08,'IOmask'),(0x09,'pend0'),(0x10,'pend1'),(0x14,'pend2'),(0x12,'HSOmask1'),(0x16,'HSOmask2')):
    h='%02x'%r
    P += [(lab+' ldb imm','b1..'+h),(lab+' ldb reg','b0..'+h),(lab+' stb','c4'+h+'..'),(lab+' clrb','11'+h),(lab+' orb','91..'+h),
          (lab+' ldw imm','a1....'+h),(lab+' ldw reg','a0..'+h),(lab+' stw','c0'+h+'..'),(lab+' clrw','01'+h)]
P += [('HSO cmd T imm','b1[89a-f].0d'),('watchdog incb','1705'),('watchdog clrb','1105'),('watchdog ld','b005..'),('ei','fb')]
hits=[]
for l in open(os.path.join(R,'out',name+'.gaps.tsv')):
    if not l.strip(): continue
    s,e,n=l.split('\t'); b=int(s.split(':')[0],16); a0=int(s.split(':')[1],16); a1=int(e.split(':')[1],16)
    if b not in (0,8,9): continue
    seg=B(b)[a0:a1+1].hex()
    for lab,rx in P:
        if lab=='ei': continue
        for m in re.finditer('(?=(%s))'%rx, seg):
            if m.start()%2: continue
            hits.append(('%x:%04x'%(b,a0+m.start()//2), lab, m.group(1), '%s-%s'%(s,e)))
for h in hits: print('\t'.join(h))
print('# %d hits'%len(hits), file=sys.stderr)
