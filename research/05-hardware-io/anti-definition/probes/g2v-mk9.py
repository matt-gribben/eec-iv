import sys; sys.path.insert(0,'research/05-hardware-io/anti-definition/probes')
exec(open(sys.path[0]+'/g2v-gen.py').read())
c=BASE[:-2]+[dict(cmd="run",seconds=0.5),rb(0xe8,'def'),dict(cmd="inputs",id="inp")]
for ch in range(16):
    for v in (0,1023):
        c+=[dict(cmd="set_ad",channel=ch,counts=v),dict(cmd="reset"),dict(cmd="run",seconds=0.5),rb(0xe8,'a%d_%d'%(ch,v))]
    c+=BASE[1:8]
for p in (0,255,0x80,0x40,0x08):
    c+=[dict(cmd="set_hsi",pins=p),dict(cmd="reset"),dict(cmd="run",seconds=0.5),rb(0xe8,'h%x'%p)]
W('g2v-re8',c)
