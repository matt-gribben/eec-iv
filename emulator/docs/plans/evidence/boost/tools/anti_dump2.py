ROM="research/09-calibrations/GHAJ0/roms/ANTI.bin"
rom=open(ROM,"rb").read(); B=lambda a: rom[a-0x2000]
W=lambda a: B(a)|B(a+1)<<8
sw=lambda v: v-0x10000 if v&0x8000 else v
sb=lambda v: v-0x100 if v&0x80 else v
def fw(a,xs=False,ys=False,name=""):
    out=[]; p=a
    while True:
        x=W(p); y=W(p+2); X=sw(x) if xs else x; Y=sw(y) if ys else y
        out.append((X,Y)); p+=4
        if (xs and x==0x8000) or (not xs and x==0) or p-a>80: break
    print("%s 0x%04X word fn (%d pairs, %d bytes, ends 0x%04X): %s"%(name,a,len(out),p-a,p-1,out))
    print("   bytes:"," ".join("%02x"%B(a+i) for i in range(p-a)))
def fb(a,xs=False,ys=False,name=""):
    out=[]; p=a
    while True:
        x=B(p); y=B(p+1); X=sb(x) if xs else x; Y=sb(y) if ys else y
        out.append((X,Y)); p+=2
        if (xs and x==0x80) or (not xs and x==0) or p-a>40: break
    print("%s 0x%04X byte fn (%d pairs, ends 0x%04X): %s"%(name,a,len(out),p-1,out))
    print("   bytes:"," ".join("%02x"%B(a+i) for i in range(p-a)))
def tb(a,r,c,name=""):
    print("%s 0x%04X table %dx%d (ends 0x%04X)"%(name,a,r,c,a+r*c-1))
    for i in range(r): print("   r%d: "%i+" ".join("%3d"%B(a+i*c+j) for j in range(c)))
fw(0xD2D2,name="MAP transfer Hz*256->0x02F8")
fw(0xC5C4,name="boost_meas 0x02F8->0x02F0")
fw(0xC294,name="TP->row")
fw(0xD6CC,name="RPMx4->col (0x0530)")
fb(0xC504,xs=True,name="ECT mult")
fb(0xC512,xs=True,name="ACT mult")
fb(0xC51E,xs=True,name="ACT duty mult")
fb(0xC52A,name="BP mult")
fw(0xC53C,name="acc decay div")
fw(0xC560,xs=True,name="knock mult")
fw(0xC584,name="overboost limit / fallback target")
fw(0xC5A8,name="RPM switch mult")
fw(0xC782,name="TP thr for I limits")
fw(0xD302,name="load limit vs RPM")
tb(0xC5E0,10,11,"boost target")
tb(0xC64E,10,11,"base duty")
tb(0xC6BC,9,11,"WOT target mult")
tb(0xC71F,9,11,"WOT duty")
