import sys; sys.path.insert(0,'research/05-hardware-io/anti-definition/probes')
exec(open(sys.path[0]+'/g2v-gen.py').read())
def w(t): return [rb(0x2a,t),rb(0x95,t),rb(0xbe,t),rb(0xda,t),rw(0x12a,t),rb(0xe8,t)]
c=BASE+w('idle10')+PART[:-1]
for k in range(6): c+=[dict(cmd="run",seconds=0.1)]+w('p%d'%k)
c+=[dict(cmd="run",seconds=5)]+w('p5s')
W('g2v-exitC',c)
