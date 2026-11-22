import sys; sys.path.insert(0,'research/05-hardware-io/anti-definition/probes')
exec(open(sys.path[0]+'/g2v-gen.py').read())
c=BASE[:-2]
for ch,vals in ((10,(0,100,300,512,800,1023)),(11,(0,200,500,800,900,1023))):
    for v in vals:
        c+=[dict(cmd="set_ad",channel=ch,counts=v),dict(cmd="reset"),dict(cmd="run",seconds=0.5),rb(0xe8,'a%d_%d'%(ch,v))]
    c+=[dict(cmd="set_ad",channel=ch,counts=512 if ch==10 else 200)]
W('g2v-re8b',c)
