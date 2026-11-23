# patsscan

**Status:** 2026-11-22. A research tool for [`../../pats.md`](../../pats.md).

It reads the public EEC-V images beside their group files (`research/09-calibrations/<group>/roms/`), choosing them by their earlier catalogue path through `research/09-calibrations/roms/MOVED.tsv`. It does not disassemble them. For each family it prints the PATS values that pats.md tabulates:

- **NGIC9 / NGICA:** the VID byte 9:FF13, the enable byte 1:20C3 and the other PATS calibration bytes, the addresses of the two `cmpb R0,[Rf0+63]` readers of 1:20C3, and the code checksum of Sub_0:450C. 0000 means the image is consistent. Patching 1:20C3 to 00 gives FF00.
- **RZASA / RZAU1:** 9:FF13, the bytes of the fuel-cut test at 0:577C, the SET and CLEAR helpers (found by their byte pattern), and the B-code DTC config bytes 1:5430-5437.
- **CDAN4 / CDAN6 / CQAB1 / CCAQA:** 1:FF13, the three PATS switch bytes (found by the byte pattern around each `cmpb R0,#SW`, so XDT2's moved sites are found too), and the number of P1260 (`60 12`) and U1451 (`51 d4`) words.

Run from the repo root (Python 3, standard library only):

```
python3 research/06-diagnostics/pats/tools/patsscan.py
```

An optional argument gives another image directory with the same layout.

Bank layout: 256 KB images are four 64 KB slots in bank order [0, 1, 8, 9]. 112 KB images are two 0xE000 slots holding 2000-FFFF, in order [1, 8], except XDT2, which is [8, 1].
