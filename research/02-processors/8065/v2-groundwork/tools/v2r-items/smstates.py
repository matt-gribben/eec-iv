"""Transcribe 'Execution States' per (mnemonic, address mode) from the pdftotext of SM ch. 3
(research/10-sources/EEC-IV_Software_Manual.pdf). n/m = operand internal / operand external;
'if stack internal/external' rows give the stack columns. OCR noise is kept as found."""
import re,sys,collections
T=open(sys.argv[1],errors='replace').read().splitlines()
mn=None; mode=None; rows=[]
modes=['INDIRECT AUTO-INC','INDIRECT','SHORT INDEXED','LONG INDEXED','IMMEDIATE','DIRECT','RELATIVE']
for i,l in enumerate(T):
    m=re.search(r'Assembler Format:\s*([A-Z][A-Z0-9]{1,7})\b',l)
    if m: mn=m.group(1)
    s=l.strip().lstrip('-•').strip().upper()
    for md in modes:
        if s.startswith(md) and len(s)<len(md)+12: mode=md; break
    m=re.search(r'Exec\w*\s+Sta\w*:\s*(.*)$',l)
    if m:
        v=m.group(1).strip()
        if not v:
            # value sometimes on the next non-empty line
            for j in range(i+1,min(i+4,len(T))):
                t=T[j].strip()
                if re.match(r'^\d',t): v=t; break
        st=''
        if 'stack' in v.lower():
            st='stack-int'
            nxt=T[i+1].strip() if i+1<len(T) else ''
            mm=re.search(r'([\d/ ]+)\s*if\s+(?:stack\s+external|external\s+stack)',nxt,re.I)
            ext=mm.group(1).replace(' ','') if mm else ''
            v=re.sub(r'\s*if.*$','',v).replace(' ','')+' | stack-ext '+ext
        rows.append((i+1,mn,mode,v))
for r in rows: print('%d\t%s\t%s\t%s'%r)
