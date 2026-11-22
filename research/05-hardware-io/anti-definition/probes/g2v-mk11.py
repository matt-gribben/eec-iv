import sys; sys.path.insert(0,'research/05-hardware-io/anti-definition/probes')
exec(open(sys.path[0]+'/g2v-gen.py').read())
P=lambda a,b: dict(cmd="poke_cal",addr=hex(a),bytes=b)
run=lambda s: dict(cmd="run",seconds=s)
R=open('research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin','rb').read()
cells=list(R[0xD4DB-0x2000:0xD4DB-0x2000+99]); plus=[min(255,x+16) for x in cells]
def ws(t): return [rw(0x504,t),rw(0x506,t),rw(0x238,t)]
c=BASE+PART+ws('base')+[dict(cmd="snapshot",name="p"),run(2)]+ws('np2')+[run(2)]+ws('np4')
c+=[dict(cmd="restore",name="p"),P(0xD46F,[128]),P(0xD471,[128]),run(2)]+ws('w128')+[P(0xD4DB,plus),run(2)]+ws('w128p16')
c+=[dict(cmd="undo_edits"),dict(cmd="restore",name="p"),P(0xD46F,[255]),P(0xD471,[255]),run(2)]+ws('w255')+[P(0xD4DB,plus),run(2)]+ws('w255p16')
c+=[dict(cmd="undo_edits"),dict(cmd="restore",name="p"),P(0xD362,[1]),dict(cmd="write_ram",addr="0x930",bytes=[8]),run(2)]+ws('sw0')+[P(0xD5BA,[0,2]),P(0xD5BE,[0,2]),run(2)]+ws('sw512')
W('g2v-spk2',c)
def wr(t): return [rb(0x2a,t),rb(0xbe,t),rw(0x12a,t),rb(0xda,t)]
c=BASE+wr('idle10')+[dict(cmd="set_hsi_wave",pin=5,hz=110),run(0.3)]+wr('vssonly')+[run(3)]+wr('vss3s')
W('g2v-exitC2',c)
c=BASE+wr('idle10')+[dict(cmd="set_pip_rpm",rpm=2500,pips_per_rev=2),dict(cmd="set_ad",channel=7,counts=380),dict(cmd="set_ad",channel=6,counts=300),run(0.3)]+wr('rpmonly')+[run(3)]+wr('rpm3s')
W('g2v-exitC3',c)
