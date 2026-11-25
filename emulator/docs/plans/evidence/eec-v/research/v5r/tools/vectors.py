import sys; sys.path.insert(0,sys.argv[2]); from rom import Rom
r=Rom(sys.argv[1])
for bank in (0,1,8,9):
    row=[]
    for p in range(40):
        row.append('%04X'%r.w(bank,0x2010+2*p))
    print(bank, ' '.join(row))
