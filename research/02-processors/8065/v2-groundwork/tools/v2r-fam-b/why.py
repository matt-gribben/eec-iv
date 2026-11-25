"""why.py NAME bank:addr ...: walk, then print the predecessor chain (up to 12 back) for each address."""
import sys, os
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,HERE)
import famwalk, ptrstores as P
import io, contextlib
with contextlib.redirect_stdout(io.StringIO()): im=famwalk.run(sys.argv[1])
for s in sys.argv[2:]:
    k=P.pk(s); print('####',s, 'seed:',im.seedtag.get(k))
    cur=[k]; seen=set()
    for d in range(14):
        nxt=[]
        for x in cur:
            for p,kind in sorted(im.preds.get(x,())):
                if p in seen: continue
                seen.add(p); i=im.ins.get(p)
                print('  '*d+'<-%s %s %s %s'%(kind,P.kstr(p),','.join('%02x'%b for b in i.bys) if i else '', i.text if i else ''), im.seedtag.get(p,''))
                nxt.append(p)
        cur=nxt[:3]
        if not cur: break
