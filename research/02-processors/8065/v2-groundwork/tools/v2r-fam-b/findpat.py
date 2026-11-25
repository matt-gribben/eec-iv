"""findpat.py REF_ROM bank:addr[,len] ... -- TARGET_ROM...: find where the bytes at a reference site occur in each target (all banks)."""
import sys
SLOT={0:0,1:1,8:2,9:3}
args=sys.argv[1:]; i=args.index('--'); ref=open(args[0],'rb').read(); sites=args[1:i]; tg=args[i+1:]
def bank(rom,b): return rom[SLOT[b]*0x10000:(SLOT[b]+1)*0x10000]
for s in sites:
    ba,_,ln=s.partition(','); b,a=ba.split(':'); b=int(b); a=int(a,16); ln=int(ln) if ln else 12
    pat=bank(ref,b)[a:a+ln]
    out=[]
    for t in tg:
        rom=open(t,'rb').read(); hits=[]
        for tb in (0,1,8,9):
            d=bank(rom,tb); j=d.find(pat,0x2000)
            while j!=-1 and len(hits)<4:
                hits.append('%x:%04x'%(tb,j)); j=d.find(pat,j+1)
        out.append('%s=%s'%(t.split('/')[-1].split('.')[0],' '.join(hits) or '-'))
    print(s,pat.hex(),' | '.join(out))
