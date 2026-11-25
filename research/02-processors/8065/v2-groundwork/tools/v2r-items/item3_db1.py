import sys,os,re,glob
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from imgs import IM
L=os.path.join(os.path.dirname(os.path.abspath(__file__)),'lin')
rx=re.compile(r'^([0-9a-f]):([0-9a-f]{4}): (\S+)\s+(\S+)\s*(.*)$')
for k in IM:
    st=[];imm=[];rd=0
    for fn in sorted(glob.glob(L+'/%s.*.lin'%k)):
        for l in open(fn):
            m=rx.match(l)
            if not m: continue
            mn,ops=m.group(4),m.group(5)
            for d in re.findall(r'\[R0\+([0-9a-f]{3,4})\]',ops):
                ea=int(d,16)
                if 0xf000<=ea<=0xf4ff:
                    if mn in ('stb','stw','pop'): st.append('%s:%s %s'%(m.group(1),m.group(2),ea and hex(ea)))
                    else: rd+=1
            mm=re.match(r'(R[0-9a-f]+),([0-9a-f]{4})$',ops)
            if mn in ('ldw','ad3w','ad2w') and mm and 0xf000<=int(mm.group(2),16)<=0xf4ff:
                imm.append('%s:%s %s %s'%(m.group(1),m.group(2),mn,ops))
    print('%-8s abs-stores=%d abs-reads=%d imm-bases=%d  stores:%s  imm:%s'%(k,len(st),rd,len(imm),' '.join(st[:6]),' | '.join(imm[:8])))
