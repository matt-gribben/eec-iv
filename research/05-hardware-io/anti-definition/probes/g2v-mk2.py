import sys; sys.path.insert(0,'research/05-hardware-io/anti-definition/probes')
exec(open(sys.path[0]+'/g2v-gen.py').read())
def w(t): return [rb(0x2a,t),rb(0x95,t),rb(0xda,t),rb(0xe8,t),rw(0xa4,t),rb(0x2c,t),rb(0x2b,t),rw(0x56c,t)]
c=BASE[:-2]+w('t0')
c+=[dict(cmd="run",seconds=0.2)]+w('koeo')
c+=[dict(cmd="set_pip_rpm",rpm=200,pips_per_rev=2)]
for k in range(12): c+=[dict(cmd="run",seconds=0.25)]+w('c%d'%k)
c+=[dict(cmd="set_pip_rpm",rpm=900,pips_per_rev=2)]
for k in range(12): c+=[dict(cmd="run",seconds=0.5)]+w('i%d'%k)
W('g2v-sched',c)
