"""Print an sfr-0x100 module log (.xls) as runs of consecutive equal rows for the SFR and result columns. Needs xlrd."""
import sys, xlrd
p = sys.argv[1]
s = xlrd.open_workbook(p).sheets()[0]
hdr = [str(s.cell_value(0, c)) for c in range(s.ncols)]
print(hdr)
cols = [c for c, h in enumerate(hdr) if h.startswith(("SFR0A", "SFR1E", "SFR18", "R10C", "R10A", "R11E", "R10E", "R102", "R118", "R11C", "R110", "R11A", "R114"))]
prev = None; n = 0; first = 1
def show(r0, n, v):
    print(f"rows {r0}-{r0+n-1}: " + "  ".join(f"{hdr[c]}={int(x):04X}" if isinstance(x, float) else f"{hdr[c]}={x}" for c, x in zip(cols, v)))
for r in range(1, s.nrows):
    v = tuple(s.cell_value(r, c) for c in cols)
    if v != prev:
        if prev is not None: show(first, n, prev)
        prev, n, first = v, 0, r
    n += 1
show(first, n, prev)
