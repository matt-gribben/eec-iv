import sys; sys.path.insert(0,'research/05-hardware-io/anti-definition/probes')
exec(open(sys.path[0]+'/g2v-gen.py').read())
def w(t): return [rb(0xda,t),rw(0xa4,t),rb(0xa7,t),rw(0xfa,t),rb(0x2a,t),rb(0x95,t),rb(0xc1,t),rb(0x2f,t)]
c=BASE+w('idle')+[dict(cmd="set_ad",channel=6,counts=100),dict(cmd="set_pip_rpm",rpm=3000,pips_per_rev=2),dict(cmd="run",seconds=3)]+w('r3000')
for rpm in (400,320,280,250,200,150,100):
    c+= [dict(cmd="set_pip_rpm",rpm=rpm,pips_per_rev=2)]
    for k in range(4): c+=[dict(cmd="run",seconds=0.25)]+w('r%d_%d'%(rpm,k))
W('g2v-rda',c)
