import sys; sys.path.insert(0,'research/05-hardware-io/anti-definition/probes')
exec(open(sys.path[0]+'/g2v-gen.py').read())
def w(t): return [rb(0x2a,t),rb(0x9a,t),rb(0xe9,t),rb(0x15b,t),rw(0x528,t),rw(0x50c,t),rw(0x238,t),rb(0x42e,t),rw(0x98,t),rw(0x508,t)]
for mode in ('C','A'):
  c=BASE[:-1]
  if mode=='A': c+=[dict(cmd="set_hsi_wave",pin=5,hz=110),dict(cmd="run",seconds=3),dict(cmd="set_hsi_wave",pin=5,hz=0)]
  c+=[dict(cmd="set_ad",channel=6,counts=40),dict(cmd="run",seconds=10)]+w('t10')
  c+=[dict(cmd="run",seconds=20)]+w('t30')
  W('g2v-idle%s'%mode,c)
