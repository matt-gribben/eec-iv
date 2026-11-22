import sys; sys.path.insert(0,'research/05-hardware-io/anti-definition/probes')
exec(open(sys.path[0]+'/g2v-gen.py').read())
P=lambda a,b: dict(cmd="poke_cal",addr=hex(a),bytes=b)
run=lambda s: dict(cmd="run",seconds=s)
# overboost: curve to 40000 vs 60000 (control)
def wo(t): return [rb(0x2a,t),rb(0x92,t),rb(0x186,t),rw(0x2e0,t),rw(0x31c,t)]
WOT=[dict(cmd="set_pip_rpm",rpm=2500,pips_per_rev=2),dict(cmd="set_hsi_wave",pin=5,hz=80),dict(cmd="set_ad",channel=7,counts=920),dict(cmd="set_ad",channel=6,counts=450),run(2),
     dict(cmd="set_pip_rpm",rpm=4500,pips_per_rev=2),dict(cmd="set_hsi_wave",pin=5,hz=150),dict(cmd="set_ad",channel=6,counts=850),run(5)]
for lim,tag in ((60000,'ctl'),(40000,'ob')):
    c=BASE+WOT+wo('pre')+[dict(cmd="snapshot",name="w")]
    c+=[P(0xd304+4*i,[lim&255,lim>>8]) for i in range(7)]+[run(4)]+wo(tag)
    W('g2v-ob-%s'%tag,c)
# weight mid (128) on 0xD46E, +16 on 0xD4DB
R=open('research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin','rb').read()
cells=list(R[0xD4DB-0x2000:0xD4DB-0x2000+99]); plus=[min(255,x+16) for x in cells]
def ws(t): return [rb(0x2a,t),rw(0x504,t),rw(0x506,t),rw(0x238,t)]
c=BASE+PART+ws('base')+[dict(cmd="snapshot",name="p"),P(0xD46F,[128]),P(0xD471,[128]),run(2)]+ws('w128')+[P(0xD4DB,plus),run(2)]+ws('w128p16')
c+=[dict(cmd="undo_edits"),dict(cmd="restore",name="p"),P(0xD46F,[255]),P(0xD471,[255]),run(2)]+ws('w255')+[P(0xD4DB,plus),run(2)]+ws('w255p16')
# 0xD5B8 gate: Y=+512, bit 3 vs bit 2
c+=[dict(cmd="undo_edits"),dict(cmd="restore",name="p"),P(0xD362,[1]),P(0xD5BA,[0,2]),P(0xD5BE,[0,2]),dict(cmd="write_ram",addr="0x930",bytes=[4]),run(2)]+ws('b2')+[rb(0xc9,'b2')]
c+=[dict(cmd="write_ram",addr="0x930",bytes=[8]),run(2)]+ws('b3')+[rb(0xc9,'b3')]
W('g2v-spk',c)
# EGR chain
def we(t): return [rb(0x2a,t),rb(0xbe,t),rb(0x28,t),rb(0x217,t),rb(0x216,t),rw(0x224,t),rw(0x212,t),rw(0x504,t),rw(0x238,t)]
c=BASE+PART[:-1]+[run(40)]+we('stock')+[dict(cmd="snapshot",name="e"),P(0xD894,[128]),P(0xDA1E,[0,32]),run(20)]+we('poke')+[dict(cmd="undo_edits"),dict(cmd="restore",name="e"),P(0xDA1E,[0,32]),run(20)]+we('d9f8only')
W('g2v-egr',c)
