"""Search linear disassemblies for 32-bit constants near the timer ticks per second of each crystal
(8065 tick = 96/f: 15 MHz 156,250; 18 MHz 187,500; 20 MHz 208,333; 24 MHz 250,000) and x2..x16,
loaded as an immediate pair (ldw Rn,lo / ldw Rn+2,hi within 8 lines)."""
import sys, re
imm = re.compile(r"\sldw\s+R([0-9a-f]+),([0-9a-f]+)$")
base = {15: 156250, 18: 187500, 20: 208333, 24: 250000}
for p in sys.argv[1:]:
    L = open(p).read().splitlines()
    found = {}
    for i, l in enumerate(L):
        m = imm.search(l)
        if not m: continue
        r, v = int(m.group(1), 16), int(m.group(2), 16)
        for j in range(max(0, i - 8), min(len(L), i + 8)):
            mm = imm.search(L[j])
            if mm and int(mm.group(1), 16) == r + 2:
                k = int(mm.group(2), 16) << 16 | v
                for f, b in base.items():
                    for m_ in (1, 2, 4, 8, 16, 32, 64, 128, 256):
                        if abs(k - b * m_) <= 8 * m_:
                            found.setdefault((f, m_, k), []).append(l.split()[0])
    tag = p.split('/')[-1].replace('.dis', '')
    for (f, m_, k), sites in sorted(found.items()):
        print(f"{tag}: {f} MHz x{m_}: K={k} at {' '.join(sites[:4])}")
