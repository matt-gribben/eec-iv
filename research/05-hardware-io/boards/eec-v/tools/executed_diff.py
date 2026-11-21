"""Compare the code two images actually execute in eec-run traces.
usage: executed_diff.py <imgA.bin> <traceA> <imgB.bin> <traceB>
Reports executed PCs per bank, and the executed PCs whose next 4 bytes differ between the images.
Two-bank 112 KB images: file slot 0 = bank 1, slot 1 = bank 8."""
import re, sys, collections
ia, ta, ib, tb = sys.argv[1:5]
A = open(ia, 'rb').read(); B = open(ib, 'rb').read()
def off(b, a): return (0 if b == 1 else 0xE000) + a - 0x2000
def pcs(p):
    t = {}
    for l in open(p):
        m = re.match(r'\s*\d+ ([18]):([0-9a-f]{4}): (.*?)\s{2,}SP=', l)
        if m: t.setdefault((int(m.group(1)), int(m.group(2), 16)), m.group(3).strip())
    return t
a = pcs(ta); b = pcs(tb); allpc = set(a) | set(b)
print(f'executed PCs: A {len(a)}, B {len(b)}, union {len(allpc)}, per bank {dict(collections.Counter(k for k, _ in allpc))}')
d = [k for k in sorted(allpc) if A[off(*k):off(*k) + 4] != B[off(*k):off(*k) + 4]]
print(f'executed PCs whose next 4 bytes differ: {len(d)}')
for k in d: print(f'  {k[0]}:{k[1]:04x}  A: {a.get(k, "(not executed)")}  |  B: {b.get(k, "(not executed)")}')
