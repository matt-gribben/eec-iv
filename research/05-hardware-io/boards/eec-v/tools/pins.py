# Parse troubleshootmyvehicle/easyautodiagnostics 104-pin PCM tables (table or run-on text) -> pin\tdescription
import sys,re,html
def text(path):
    s=open(path,encoding='utf-8',errors='ignore').read()
    s=re.sub(r'(?is)<(script|style)[^>]*>.*?</\1>',' ',s)
    s=re.sub(r'(?i)</t[dh]>',' ',s); s=re.sub(r'(?i)</tr>|<br\s*/?>',' ',s)
    s=re.sub(r'<[^>]+>','',s); s=html.unescape(s)
    return re.sub(r'\s+',' ',s)
COL=r'(?:-{2,3}|–|(?:LT |DK )?[A-Z]{3}(?:/(?:LT |DK )?[A-Z]{3})?)'
out={}
for p in sys.argv[1:]:
    t=text(p)
    for m in re.finditer(r'Pin ?Wire ?Color ?Description',t):
        blk=t[m.end():m.end()+6000]
        # find starting pin number
        m0=re.match(r'\s*(\d{1,3})(?=\s*'+COL+')',blk)
        if not m0: continue
        n=int(m0.group(1)); pos=m0.start(1)
        while n<=104:
            mm=re.compile(r'(?<!\d)'+str(n)+r'(?=\s*'+COL+r')').search(blk,pos)
            if not mm: break
            nx=re.compile(str(n+1)+r'(?=\s*'+COL+r')').search(blk,mm.end())
            seg=blk[mm.end(): nx.start() if nx else mm.end()+120]
            if not nx:
                seg=re.split(r'WIRE COLOR|NOTE|Safety|PCM CONNECTOR|E-Series|Disclaimer',seg)[0]
            seg=re.sub(r'^\s*'+COL+r'\s*','',seg).strip()
            out.setdefault(n,seg)
            if not nx: break
            pos=nx.start(); n+=1
for n in sorted(out): print(f"{n}\t{out[n]}")
