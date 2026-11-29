import sys,os,re,zlib,html
sys.path.insert(0,os.path.dirname(__file__))
import baypod,idicomp
M=b'\x01IDICOMP\x01'
def peek_binary(d):
    # first literal bytes after header: stored chunk -> d[11:], compressed -> d[13:]
    h=d[9:40]
    return b'GIF8' in h[:12] or b'\xff\xd8\xff' in h[:12]
def streams(path):
    d=open(path,'rb').read()
    if d[:7]==b'BAY POD':
        for n,x in baypod.entries(path): yield n,x
    else:
        p=0;k=0
        while True:
            p=d.find(M,p)
            if p<0: break
            q=d.find(M,p+9); yield '#%d'%k, d[p:q if q>0 else len(d)]; p+=9; k+=1
def pdf_text(b):
    out=[]
    for m in re.finditer(rb'stream\r?\n(.*?)endstream',b,re.S):
        s=m.group(1)
        try: s=zlib.decompress(s)
        except Exception:
            try: s=zlib.decompressobj().decompress(s)
            except Exception: continue
        for t in re.findall(rb'\((.*?)(?<!\\)\)\s*T[jJ]|\[(.*?)\]\s*TJ',s,re.S):
            seg=t[0] or b''.join(re.findall(rb'\((.*?)(?<!\\)\)',t[1]))
            out.append(seg.decode('latin1'))
        out.append('\n')
    return ' '.join(out)
def text_of(path):
    parts=[]
    for n,x in streams(path):
        if peek_binary(x): continue
        try: o=idicomp.decode(x)
        except Exception as e: parts.append('[[ERR %s %s]]'%(n,e)); continue
        if o[:4]==b'%PDF': parts.append('[[PDF %s]]\n'%n+pdf_text(o))
        elif o[:6] in (b'GIF89a',b'GIF87a'): continue
        else:
            s=o.decode('latin1')
            s=re.sub(r'(?is)<(script|style).*?</\1>',' ',s); s=re.sub(r'<[^>]+>',' ',s); s=html.unescape(s)
            parts.append('[[%s]]\n'%n+re.sub(r'[ \t]+',' ',s))
    return '\n'.join(parts)
if __name__=='__main__':
    src,dst=sys.argv[1],sys.argv[2]; files=sys.argv[3:]
    os.makedirs(dst,exist_ok=True)
    for f in files:
        try: t=text_of(os.path.join(src,f))
        except Exception as e: t='[[FAIL %s]]'%e
        open(os.path.join(dst,f+'.txt'),'w').write(t)
