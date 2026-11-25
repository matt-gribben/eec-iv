"""Check every 'b:addr xx,yy,...' byte quote in the claim TSVs against the ROM images (imgs.py map)."""
import sys,os,re,glob; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from imgs import bank
O=sys.argv[1]
# default image per family for quotes
FIMG={'NGIC9':'NGIC9A5','NGICA2Z':'NGICA2Z','CDAN4':'BBS4','CDAN6':'JJE1','CQAB1':'XDT2','CCAQA':'A4X2','RZASA':'CBR2','ATAFF':'RUTH','PYAF2':'PYAF2','CVAF1':'DNL0','MPAL6':'ROGER','N9XL1':'N9XL1','P3M':'P3M','8065':None}
bad=0;ok=0
for fn in glob.glob(O+'/*.tsv'):
    if fn.endswith('oracle.tsv'): continue
    fam=os.path.basename(fn)[:-4]; img=FIMG.get(fam)
    if not img: continue
    for l in open(fn).read().splitlines()[1:]:
        c=l.split('\t'); text=c[2]
        for m in re.finditer(r'\b([0189]):([0-9a-f]{4}) ((?:[0-9a-f]{2},)+[0-9a-f]{2})\b',text):
            b=int(m.group(1)); a=int(m.group(2),16); bs=bytes(int(x,16) for x in m.group(3).split(','))
            # allow a named member in the same row
            imgs=[img]+[k for k in ('MPON','NGICA2Z','N9XJ6','N9XL1','VML0','JJE1','XDT2','A4X2','RUTH','PYAF2','CBR2','BBS4','NGIC9A5','DNL0','ROGER','P3M') if k!=img]
            hit=None
            for k in imgs:
                try: mm=bank(k,b)
                except Exception: continue
                if mm[a:a+len(bs)]==bs: hit=k; break
            if hit==img: ok+=1
            elif hit: ok+=1; print('other-member',c[0],m.group(0),'->',hit)
            else: bad+=1; print('MISMATCH',c[0],m.group(0),'rom',bank(img,b)[a:a+len(bs)].hex(','))
print('ok',ok,'bad',bad)
