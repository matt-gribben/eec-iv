"""Find 32-bit dividends loaded as two immediates shortly before a divw/divuw, in a linear disassembly."""
import sys, re
L = open(sys.argv[1]).read().splitlines()
imm = re.compile(r"\sldw\s+R([0-9a-f]+),([0-9a-f]+)$")
div = re.compile(r"\sdivw\s+R([0-9a-f]+),")
for i, l in enumerate(L):
    m = div.search(l)
    if not m: continue
    r = int(m.group(1), 16)
    lo = hi = None
    for j in range(max(0, i - 8), i):
        mm = imm.search(L[j])
        if mm:
            rr, v = int(mm.group(1), 16), int(mm.group(2), 16)
            if rr == r: lo = v
            if rr == r + 2: hi = v
    if lo is not None and hi is not None:
        k = hi << 16 | lo
        print(f"{l.split()[0]} K={k} ({k:#x})")
