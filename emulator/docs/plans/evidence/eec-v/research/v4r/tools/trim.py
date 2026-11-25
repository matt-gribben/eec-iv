import sys,re
for f in sys.argv[1:]:
    out=[];last=-1
    for ln in open(f):
        m=re.match(r'^[0-9a-f]:([0-9a-f]{4}):',ln)
        if m:
            a=int(m.group(1),16)
            if a<last: break
            last=a
        out.append(ln)
    open(f,'w').writelines(out)
