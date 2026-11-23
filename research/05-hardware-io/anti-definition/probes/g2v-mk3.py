import sys; sys.path.insert(0,'research/05-hardware-io/anti-definition/probes')
exec(open(sys.path[0]+'/g2v-gen.py').read())
def w(t): return [rb(0x2a,t),rb(0x95,t),rb(0xda,t),rb(0xe8,t),rw(0xa4,t),rw(0x6a,t),rw(0x6c,t),rw(0xf6,t),rb(0xe1,t),rb(0xbe,t),rw(0x12a,t),rw(0x20c,t),rw(0x72,t)]
c=BASE[:-1]
for k in range(14): c+=[dict(cmd="run",seconds=0.5)]+w('i%d'%k)
W('g2v-sched2',c)
