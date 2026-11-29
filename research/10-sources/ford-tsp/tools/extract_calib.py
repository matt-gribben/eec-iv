"""Build a calibration table from a Ford TSP DVD's CALIB book.

usage: python3 -I extract_calib.py <dvd root> <out.tsv>
Reads data/CALIB/{v,s}_USEN.dbf/.fpt and the CALIB pages in content/useni4/*.arc.
One row per PCM part row (base part 12A650) on each calibration page; a page with no
12A650 row gives one row with the PCM columns empty.
"""
import sys,os,re,html
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import dbf,fpt,baypod,idicomp
root,outp=sys.argv[1],sys.argv[2]
m=fpt.FPT(os.path.join(root,'data/CALIB/s_USEN.fpt'))
_,srows=dbf.read(os.path.join(root,'data/CALIB/s_USEN.dbf'))
sect={r['SECTCODE']:(m.get(fpt.memo_ptr(r['DESC'])).decode('latin1').strip(),m.get(fpt.memo_ptr(r['DEST'])).decode('latin1').strip()) for r in srows}
_,vrows=dbf.read(os.path.join(root,'data/CALIB/v_USEN.dbf'))
arcs={}
def page(dest):
    base=dest.rsplit('.',1)[0]
    for stem,e in [(base[:-k],e) for k in (2,3) for e in ('.arc','.ARC')]:
        p=os.path.join(root,'content/useni4',stem+e)
        if os.path.exists(p):
            if p not in arcs: arcs[p]={n.lower():d for n,d in baypod.entries(p)}
            d=arcs[p].get(dest.lower())
            return (stem+e, idicomp.decode(d).decode('latin1')) if d else (stem+e,None)
    return (None,None)
def clean(s): return re.sub(r'\s+',' ',html.unescape(re.sub(r'<[^>]+>',' ',s))).strip()
seen=set(); out=[]
for r in vrows:
    cal,dest=sect[r['SECTCODE']]
    key=(r['YEAR'],r['MODEL'],r['QUALIFIER'],cal,dest)
    if key in seen: continue
    seen.add(key)
    arc,t=page(dest)
    head_l=head_r=''
    if t:
        h=re.findall(r'<TD CLASS="HEAD"[^>]*>(.*?)</TD>',t,re.S|re.I)
        if len(h)>=2: head_l,head_r=clean(h[0]),clean(h[1])
        trs=re.findall(r'<TR>\s*<TD>(.*?)</TD>\s*<TD>(.*?)</TD>\s*<TD>(.*?)</TD>',t,re.S|re.I)
        pcm=[(clean(a),clean(b),clean(c)) for a,b,c in trs if re.search(r'12A?650',b+c) or re.search(r'PROCESSOR|Powertrain Control Module|EEC-I|EEC-V',a,re.I)]
    else: pcm=[]
    parts=cal.split('-'); catch=parts[-1] if len(parts)>=4 and re.fullmatch(r'[A-Z0-9]{4}',parts[-1]) else ''
    base=[r['YEAR'],r['MODEL'],r['QUALIFIER'],head_r,cal,catch,arc or '',dest,'' if t else 'PAGE MISSING']
    if not pcm: out.append(base+['','','',''])
    for desc,eng,svc in pcm:
        ty=re.search(r'TYPE:\s*([A-Z0-9]{2,4}-?[A-Z0-9]{2,4})',desc)
        out.append(base+[desc,ty.group(1) if ty else '',eng,svc])
cols=['year','model_index','engine_index','vehicle_page_header','calibration_id','catch_code_inferred','archive','page','note','pcm_description','pcm_hw_type','pcm_engineering_no','pcm_service_no']
with open(outp,'w') as f:
    f.write('\t'.join(cols)+'\n')
    for x in out: f.write('\t'.join(c.replace('\t',' ') for c in x)+'\n')
print(len(out),'rows')
