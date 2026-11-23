import sys; sys.path.insert(0,'research/05-hardware-io/anti-definition/probes')
exec(open(sys.path[0]+'/g2v-gen.py').read())
def w(t): return [rb(0x2a,t),rb(0x95,t),rb(0xda,t),rw(0xa4,t),rb(0x2c,t)]
for vss in (0,110):
  c=BASE[:-1]+[dict(cmd="set_hsi_wave",pin=5,hz=vss),dict(cmd="run",seconds=12)]+w('idle')
  c+=[dict(cmd="set_pip_rpm",rpm=2500,pips_per_rev=2),dict(cmd="set_ad",channel=7,counts=380),dict(cmd="set_ad",channel=6,counts=300),dict(cmd="run",seconds=5)]+w('part')
  for rpm in (400,320,280,250,200,120):
    c+=[dict(cmd="set_ad",channel=7,counts=180),dict(cmd="set_ad",channel=6,counts=130),dict(cmd="set_pip_rpm",rpm=rpm,pips_per_rev=2)]
    for k in range(2): c+=[dict(cmd="run",seconds=0.4)]+w('r%d_%d'%(rpm,k))
  W('g2v-rda-vss%d'%vss,c)
