"""sfrscan.py LST... : linear-sweep leads. Print every instruction that names an SFR register
(R2-R1f) as an operand, plus bank/alt opcodes. Output: addr bytes mnem ops [SFRs]."""
import re, sys
SFR=set(range(0x02,0x20))
pat=re.compile(r'\bR([0-9a-f]{1,2})\b')
for f in sys.argv[1:]:
    for l in open(f):
        m=re.match(r'(\w:\w{4}): ([0-9a-f,]+)\s+(\S+)\s*(.*)',l.rstrip())
        if not m: continue
        a,by,mn,op=m.groups()
        if mn.startswith('bank') or mn in ('alt',):
            print(a,by,mn,op,'[BANK]'); continue
        regs=[int(x,16) for x in pat.findall(op)]
        # skip indirect bases [Rx]
        direct=[int(x,16) for x in re.findall(r'(?<!\[)\bR([0-9a-f]{1,2})\b(?![+\]])',op)]
        s=[r for r in direct if r in SFR]
        if s: print(a,by,mn,op,'[%s]'%','.join('%02x'%r for r in s))
