import sys; sys.path.insert(0,sys.argv[1]); from v3_mk import *
L=list(PRE)
cells=[i+1 for i in range(80)]
def ywords(fn_addr,npairs,y):
    out=[]
    for k in range(npairs):
        out.append({"cmd":"poke_cal","addr":hex(fn_addr+2+4*k),"bytes":le(y)})
    return out
cases=[(5,3),(9,7),(0,1),(7,2),(2,6)]
L.append({"cmd":"read_word","addr":"0x0304","id":"base:0304"})
for col,row in cases:
    L.append({"cmd":"restore","name":"p"})
    edits=[{"cmd":"poke_cal","addr":"0xC223","bytes":cells}]
    edits+=ywords(0xC124,7,col*256)
    edits+=ywords(0xCD42,4,row*16)
    L+=edits
    L.append({"cmd":"run","seconds":5})
    L.append({"cmd":"read_word","addr":"0x0304","id":f"c{col}r{row}:0304 expect_rowmajor={(row*10+col+1)*256} transposed={(col*8+row+1)*256}"})
    L.append({"cmd":"undo_edits","last":len(edits)})
w(sys.argv[2],L)
