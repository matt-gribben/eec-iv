import sys; sys.path.insert(0,sys.argv[1]); from v3_mk import *
V=sys.argv[1]
def rb(tag,a): return {"cmd":"read","addr":a,"id":f"{tag}:{a}"}
L=list(PRE)+[rb("t0","0x0141"),rb("t0","0x0139"),{"cmd":"run","seconds":5},rb("t5","0x0141")]
ed=[{"cmd":"poke_cal","addr":hex(0xD384+4*k),"bytes":[255,255]} for k in range(4)]
L+=ed+[{"cmd":"run","seconds":0.5},rb("hi","0x0139"),rb("hi","0x00E7"),{"cmd":"undo_edits","last":4},{"cmd":"run","seconds":1.0},rb("lo1","0x0139"),{"cmd":"run","seconds":1.5},rb("lo2","0x0139"),rb("lo2","0x00E7")]
L+=[{"cmd":"set_pip_rpm","rpm":0,"pips_per_rev":2},{"cmd":"run","seconds":2},{"cmd":"read_word","addr":"0x012E","id":"pipoff2s:0x012E"}]
w(V+"/g3v-timers.jsonl",L)
