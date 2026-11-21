"""Dump selected SFR columns of the sfr-0x100 module logs (.xls) as {value: samples}. Needs xlrd (2.0.1 used)."""
import sys, xlrd, collections
for p in sys.argv[1:]:
    b = xlrd.open_workbook(p)
    print("##", p.rsplit('/',1)[-1], [s.name for s in b.sheets()])
    for s in b.sheets():
        if s.nrows < 3: continue
        hdr = [str(s.cell_value(0, c)) for c in range(s.ncols)]
        want = [c for c, h in enumerate(hdr) if any(k in h for k in ("SFR0A", "SFR1E", "SFR1C", "SFR18", "Seq", "0A_", "1E_"))]
        if not want: continue
        print(" sheet", s.name, "rows", s.nrows)
        for c in want:
            vals = [s.cell_value(r, c) for r in range(1, s.nrows)]
            cnt = collections.Counter(vals)
            print("  ", hdr[c], dict(cnt.most_common(6)))
