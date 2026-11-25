import sys,re
d=open(sys.argv[1],'rb').read(); names={0:0,1:1,2:8,3:9}
# SET shape: pushp; ldb r,[base+disp]; orb r,80; stb r,[base+disp]
for m in re.finditer(rb'\xF2\xB3(.)(.)(.)\x91\x80\3\xC7\1\2\3',d,re.S):
    o=m.start(); print('SET %d:%04X'%(names[o>>16],o&0xFFFF), d[o:o+22].hex(' '))
for m in re.finditer(rb'\xF2\xB3(.)(.)(.)\x71\x7F\3\xC7\1\2\3',d,re.S):
    o=m.start(); print('CLR %d:%04X'%(names[o>>16],o&0xFFFF), d[o:o+22].hex(' '))
