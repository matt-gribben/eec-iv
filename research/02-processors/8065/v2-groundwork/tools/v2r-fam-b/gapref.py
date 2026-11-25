"""gapref.py NAME [minlen]: for each unwalked gap (out/NAME.gaps.tsv) of at least minlen bytes in banks 0/8/9,
list leads that reference an address inside it: an immediate operand of a walked instruction ('#imm' in the
eec-dis text, any mnemonic), and little-endian words in bank 1 or in the same bank. Leads only."""
import sys, os, re
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..')
name=sys.argv[1]; mn=int(sys.argv[2]) if len(sys.argv)>2 else 8
SLOT={0:0,1:1,8:2,9:3}
rom=open(os.path.join(R,'roms',name+'.bin'),'rb').read()
def bank(b): return rom[SLOT[b]*0x10000:(SLOT[b]+1)*0x10000]
imms={}
for l in open(os.path.join(R,'out',name+'.walked.txt')):
    p=l.split(' ',3)
    if len(p)<3: continue
    k=p[0]; by=p[1].split(','); txt=l
    # immediates: ldw/push/cmpw imm forms; take every hex token >= 0x2000 in the text
    for t in re.findall(r'\b([0-9a-f]{4})\b', ' '.join(l.split()[2:-1])):
        v=int(t,16)
        if v>=0x2000: imms.setdefault(v,[]).append(k+' '+' '.join(l.split()[2:-1]))
gaps=[]
for l in open(os.path.join(R,'out',name+'.gaps.tsv')):
    if not l.strip(): continue
    s,e,n=l.split('\t'); b=int(s[0],16)
    if b not in (0,8,9) or int(n)<mn: continue
    gaps.append((b,int(s[2:],16),int(e[2:],16)))
for b,s,e in gaps:
    hits=[]
    for a in range(s,e+1):
        for x in imms.get(a,[]):
            hits.append('imm %04x: %s'%(a,x))
    for tb in (1,b):
        d=bank(tb)
        for a in range(s,e+1):
            j=d.find(bytes([a&0xff,a>>8]),0x2000)
            n=0
            while j!=-1 and n<3:
                hits.append('word %04x @%x:%04x'%(a,tb,j)); n+=1; j=d.find(bytes([a&0xff,a>>8]),j+1)
    print('%x:%04x-%04x (%d) '%(b,s,e,e-s+1) + (' | '.join(hits[:8]) if hits else '-'))
