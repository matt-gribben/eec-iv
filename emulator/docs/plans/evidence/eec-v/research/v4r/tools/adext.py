import sys; sys.path.insert(0, __import__('os').path.dirname(__file__))
from rom import *
sites={'RUTH':(8,0x25d5),'PYAF2':(8,0x2600),'CBR2':(8,0x31b0),'MPON':(8,0x31b0),'DNL0':(8,0x2f50),'JCOL':(8,0x2f50),'MPAL6':(8,0x2620),'BBS4':(8,0x302c),'JJE1':(8,0x302c),'XDT2':(8,0x2e4a),'A4X2':(8,0x35fe)}
for n,(bk,a) in sites.items():
    ins=dis(n,bk,a,60)
    j=[x for x in ins if x[3].startswith('jlt')][0]
    tgt=int(j[3].split()[-1],16)
    body=dis(n,bk,tgt,40)
    reads=[(x[1],x[3]) for x in body if re.search(r'R1[579]\b',x[3])]
    ret=[x[1] for x in body if x[3].startswith('ret')]
    print(n,'%x:%04x jlt->%04x'%(bk,a,tgt), 'first:',body[0][3],'|',body[1][3], '| expander refs:',['%04x %s'%r for r in reads[:6]], 'ret at', ['%04x'%r for r in ret[:1]])
