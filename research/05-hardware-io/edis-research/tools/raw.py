R='/Users/matthew/Development/Personal/EEC-IV-Stuff/research/09-calibrations/'
# catalog column 2 is relative to R; the output names each image by its catalogue path before the
# move beside its ledger (roms/MOVED.tsv), as the other edis-research outputs do.
OLD={l.split('\t')[1]:l.split('\t')[0][len('public/'):] for l in open(R+'roms/MOVED.tsv').read().splitlines()[1:]}
P={'ad2w604':bytes.fromhex('650406'),'cmpw704':bytes.fromhex('890407'),'x6aab':bytes.fromhex('ab6a'),'sml2wffc0':bytes.fromhex('fe6dc0ff'),'sml2wf999':bytes.fromhex('fe6d99f9'),'ldw504':bytes.fromhex('a10405')}
for line in open(R+'roms/public/catalog.tsv'):
    f=line.split('\t')
    if f[0]!='eec-iv': continue
    d=open(R+f[1],'rb').read()[:0xE000]
    o=[]
    for n,b in P.items():
        c=[f"{i+0x2000:04x}" for i in range(len(d)) if d.startswith(b,i)]
        if c: o.append(n+':'+','.join(c[:4]))
    print(OLD[f[1]].replace('eec-iv/',''),' '.join(o))
