"""lsi.py NAME: every walked read of LSI A (ldb Rx,R15 / any op with R15 as source) with the 10 walked
instructions before and 8 after, to classify each LSI A check."""
import sys, os, re
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..')
L=[l.rstrip() for l in open(os.path.join(R,'out',sys.argv[1]+'.walked.txt'))]
for i,l in enumerate(L):
    p=l.split(None,2)
    if len(p)<3: continue
    t=p[2]
    if re.search(r'\bR15\b',t) and not t.startswith('stb   R') or re.search(r'(ldb|an3b|cmpb|ldzbw)\s+R[0-9a-f]+,R15\b',t):
        if re.search(r'stb\s+R[0-9a-f]+,R15$',t.rsplit(' ',1)[0]): continue
        print('=====',p[0])
        for x in L[max(0,i-10):i+9]: print('   ',x[:90])
