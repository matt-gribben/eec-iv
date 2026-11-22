R=open('research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin','rb').read()
import re
pats={'stw [R72+b0]':b'\xc3\x72\xb0','stb [R72+b0]':b'\xc7\x72\xb0','stb [R72+b1]':b'\xc7\x72\xb1','ldw [R72+b0]':b'\xa3\x72\xb0','direct 0530':b'\x30\x05'}
for k,p in pats.items():
    hits=[hex(m.start()+0x2000) for m in re.finditer(re.escape(p),R) if m.start()+0x2000<0xC000]
    print(k,hits[:40])
