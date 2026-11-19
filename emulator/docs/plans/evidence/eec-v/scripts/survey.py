import sys, os, hashlib, struct, re
root = sys.argv[1]
files = []
for dp, dn, fn in os.walk(root):
    for f in fn:
        files.append(os.path.join(dp, f))
files.sort()
def chunks(d):
    if len(d) == 114688:
        return [(i*0xE000, 0x2000, d[i*0xE000:(i+1)*0xE000]) for i in range(2)]  # (file_off, base, bytes)
    if len(d) == 262144:
        return [(i*0x10000, 0x0, d[i*0x10000:(i+1)*0x10000]) for i in range(4)]
    return []
for p in files:
    d = open(p,'rb').read()
    rel = os.path.relpath(p, root)
    print("==", rel, len(d), hashlib.sha256(d).hexdigest()[:12])
    cs = chunks(d)
    hs = [hashlib.sha256(c[2]).hexdigest()[:8] for c in cs]
    print("   chunk sha:", hs)
    for i,(fo, base, c) in enumerate(cs):
        def at(a, n=1):
            o = a - base
            return c[o:o+n]
        stub = at(0x2000, 8).hex()
        vec = [struct.unpack('<H', at(0x2010+2*k,2))[0] for k in range(40)]
        # word sum of 0x2000..0xFFFF
        o0 = 0x2000 - base
        body = c[o0:]
        s = sum(struct.unpack('<%dH' % (len(body)//2), body)) & 0xFFFF
        ff = body.count(b'\xff')
        lo = c[:o0] if base == 0 else b''
        lo_ff = (lo.count(b'\xff') == len(lo)) if lo else None
        print(f"   chunk{i} off={fo:#07x} @2000={stub} sum2000-FFFF={s:04x} FF%={100*ff/len(body):.0f} low0-1FFF_allFF={lo_ff}")
        print("      vec:", ' '.join(f'{v:04x}' for v in vec))
    strs = re.findall(rb'[ -~]{6,}', d)
    print("   strings:", [s.decode() for s in strs[:15]])
