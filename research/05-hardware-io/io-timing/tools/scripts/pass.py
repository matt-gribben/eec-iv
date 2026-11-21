import sys, re
# Background pass: measured emu wall (min/med/max), base-level ford time (med), total ISR ford load,
# and the corrected estimate T = B_ford / (1 - L_ford).
print(f"{'run':24} {'emu wall ms min/med/max':>26} {'B_ford ms':>9} {'L_ford %':>8} {'T_est ms':>9}")
for f in sys.argv[1:]:
    t = open(f).read()
    m = re.search(r'^mark \S+: hits \d+\s+emu-wall (\d+)/(\d+)/(\d+)\s+ford-bg-only \d+/(\d+)/\d+', t, re.M)
    loads = [float(x) for x in re.findall(r'^\S+ 0x20\S+\s+\d+.*\s([\d.]+)\s*$', t, re.M)]
    L = sum(loads)
    if not m: continue
    a, md, x, b = (int(v)/1000 for v in m.groups())
    T = b / (1 - L/100) if L < 100 else float('inf')
    print(f"{f.split('/')[-1][:-4]:24} {a:8.1f}/{md:7.1f}/{x:7.1f}   {b:9.1f} {L:8.1f} {T:9.1f}")
