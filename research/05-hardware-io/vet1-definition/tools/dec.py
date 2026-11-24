def slow_codes(changes, bit=5, t0=0.0):
    ev=[]; prev=None
    for c in changes:
        b=(c['value']>>bit)&1
        if b!=prev: ev.append((c['t'],b)); prev=b
    seq=[]
    for i in range(len(ev)-1):
        if ev[i][0] < t0: continue
        seq.append((ev[i][1], ev[i+1][0]-ev[i][0]))
    codes=[]; cur=[]; n=0; out=[]
    for lvl,dur in seq:
        if lvl==1:
            if dur>0.2: n+=1
            else: out.append('f')
        else:
            if dur>=2.8:
                if n: cur.append(n); n=0
                if cur: codes.append(''.join(map(str,cur))); cur=[]
            elif dur>=1.2:
                if n: cur.append(n); n=0
    if n: cur.append(n)
    if cur: codes.append(''.join(map(str,cur)))
    return codes
