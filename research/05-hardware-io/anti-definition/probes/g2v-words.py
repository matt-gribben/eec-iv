import sys
R=open('research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin','rb').read()
a=int(sys.argv[1],16); n=int(sys.argv[2])
for i in range(n):
    x=a+2*i; w=R[x-0x2000]|R[x-0x2000+1]<<8
    print('%04x: %04x'%(x,w))
