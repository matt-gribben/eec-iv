"""Check every 'b:ADDR xx,xx' code quote and 'b:ADDR = XX XX' data quote in a TSV/MD against the image."""
import sys, re; sys.path.insert(0, __import__('os').path.dirname(__file__))
from rom import *
CODE=re.compile(r'\b([0-9a-fA-F]):([0-9a-fA-F]{4}) ((?:[0-9a-f]{2},)*[0-9a-f]{2})\b')
DATA=re.compile(r'\b([0-9a-fA-F]):([0-9a-fA-F]{4}) = ((?:[0-9A-F]{2} )*[0-9A-F]{2})\b')
def check(img, path):
    bad=ok=0
    for ln in open(path):
        for rx in (CODE,DATA):
            for m in rx.finditer(ln):
                bk=int(m.group(1),16); a=int(m.group(2),16)
                bs=[int(x,16) for x in re.split('[ ,]',m.group(3))]
                try: real=[b(img,bk,a+i) for i in range(len(bs))]
                except Exception as e: print('ERR',m.group(0),e); bad+=1; continue
                if real!=bs: bad+=1; print('MISMATCH %s: quoted %s real %s'%(m.group(0)[:40],' '.join('%02x'%x for x in bs),' '.join('%02x'%x for x in real)))
                else: ok+=1
    print(path, 'ok', ok, 'bad', bad)
check(sys.argv[1], sys.argv[2])
