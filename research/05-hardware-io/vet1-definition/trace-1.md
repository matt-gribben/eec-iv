# trace-1: VET1 census batch "spark-and-ignition", traced and probed

ROM `eecanalyzer/VET1/VET1.BIN` (key v3-50a1cbf89b0f2180). Listing: `eec-dis` plus the inline-argument
decoder `b1/inl.py` (scratch). Runs: `b1/ab1.jsonl` and `b1/ab2.jsonl` (part-load setup from
`probes/part.jsonl`: 2500 rpm, TP 380, MAF 230, VSS 110 Hz; snapshot, then 1 s per poke, 3 s per
sensor change). Raw responses `b1/ab1.out`, `b1/ab2.out`. Ledger entries: `def-1.toml`.
A/B pokes add +16 to every cell of the table (signed tables keep their sign).

Labels: **FACT** (code, ROM bytes or a run), **INFERENCE** (reason given).

## 0. Structure (FACT, listing and run ab1)

- Function stubs: byte 0x76E0 (X signed), 0x76E5 (X and Y signed), 0x76E8 (Y signed), 0x76EB
  (unsigned); word 0x7753/0x7758/0x775B/0x775E the same. Four inline bytes: offset low,
  (base nibble << 4 | offset high), input address (word). Bases: Rf6 0xC9FC, Rf8 0xCF62, Rfe 0xD7E2.
- Table entries: 0x7816 signed 4.4, 0x7819 unsigned 4.4, 0x7825 signed 8.8, 0x7828 unsigned 8.8.
  Wrappers: 0x2646/0x2648 (signed/unsigned 11 columns, column word 0x0530, row word 0x0532);
  0x265C/0x265E (signed/unsigned 6 columns, column byte 0x0534, row byte 0x0535); 0x2672 (signed,
  column 0x0534, row 0x0536, cell x 32 added to R14); 0x268A (column from 0xD11C of ECT, row 0x0535,
  signed, table in R42).
- RAM bases (run ab1): R6a 0x0180, R6c 0x0280, R6e 0x0380, R70 0x0480, R72 0x0580; short
  displacements are signed, so [R72+84] = 0x0504, [R6c+94] = 0x0214, [R6e+92] = 0x0312.
- Inputs: 0x00A4 = RPM x 4 (10001 at 2500 rpm), 0x00A5 its high byte; 0x0312 load word (3652 at
  part load), 0x0313 its high byte; 0x00A7 ECT (ad8 130/60/820 counts give 97/123/13); 0x00A8 ACT
  (ad9 560/150 give 41/90). Units of 0x00A7/0x00A8 and the load scale are not traced.
- Spark words are 1/128 °. 0x22CF-0x2303: spark = 0x0508 (or torque-reduced 0x050A when byte 0x0442
  is not 0) + 0x0512, min 0x0502, x 0xCFCC (2048) / 65536 + 0xCFC4 (0) → Rbc (quarter degrees:
  0x0508 = 3200 gives Rbc = 100, 25 °; ab1 D3D0+16 gives 3712 and 116).
- 0x24B4 main order: 0x2608 (§5), 0x236F (§1), 0x23E9 (§2), 0x259B (§3), 0x28CF (§5), 0x2511 (§4),
  then 0x24CD-0x250C: 0x0502 = min(0x0506, 0x0516, 0x0504) with reason byte 0x053A;
  0x0508 = min(0x0502 + 0x0514, 0x050C) with reason 0x053B. Normalisers 0x2488 (§6) run first
  (0x22C9).
- Same layout as T4J1 (CZAW0-e708e5b1 ledger, t4j1-definition/trace-1.md); names follow it.

Bench values at part load (ab1 base): 0x0504 base 4352 (34 °), 0x0506 limit 4352, 0x050C ceiling
3200, 0x0508 final 3200 (25 °, the ceiling), 0x0510 MBT 4800, 0x0516 6400, 0x0514 0, 0x0512 0.

## 1. Base spark → 0x0504 (0x236F-0x23E8)

| Addr | Call | Evidence |
|---|---|---|
| 0xD14A | 0x2374 via 0x2646 (signed 8.8) | ab1 +16: 0x0504 4352 to 5375 |
| 0xD1AD | 0x237F, same axes | ab1 +16: no change (weight 255) |
| 0xD140 | 0x2385, input 0x0757 (224) | Y to R36:R37, blend 0x77CD: B + (A − B) x w; result >> 2 (cell x 64) |
| 0xD210 | 0x23AA via 0x268A, x 32 | ab1 +16: +512 |
| 0xD136 | 0x23B5, input 0x0313, x byte 0x0214 at 0x23BC | 0x0214 = 0 (ab2) |
| 0xD12A | 0x23D1, input 0x0538 (0x80, or byte 0x0325 when Rdd.4) → 0x0536 | ab2: 0x0536 = 32 |
| 0xD22E | 0x23E1 via 0x2672, x 32 | ab1 +16: +512 |

## 2. Spark limit → 0x0506 (0x23E9-0x2487)

| Addr | Call | Evidence |
|---|---|---|
| 0xD28A | 0x23EE via 0x2646 (signed), << 6 | ab1 +16: 4352 to 5376 |
| 0xD347 | 0x23FC via 0x265E, x 0xD260 / 2 | weight 0: ab1 no change |
| 0xD260 | 0x2402 (Y signed), input 0x0135 (6) | flat 0 |
| 0xD329 | 0x241A via 0x2672, x 32 | ab2 +16: +512 |
| 0xD24C | 0x241D, input 0x0313, x byte 0x0214 | 0x0214 = 0 |
| 0xD2ED | 0x2430 via 0x265E, x 0xD26E / 2 | cells 0; ab2 ECT 123 no change |
| 0xD26E | 0x2436 (X, Y signed), input 0x00A7 | − at hot ECT |
| 0xD30B | 0x244E via 0x265E, x 0xD27C / 2 | ab1 ACT 90: 0x0506 −809 = 77 x (−21) / 2 |
| 0xD27C | 0x2454 (X, Y signed), input 0x00A8 | at 90: −21 (interpolated 65→−5, 127→−45) |
| 0xD258 | 0x2467 (Y signed), input 0x0757, x 32 | 0 at 224 |

Then + 0xCFCE (−384) when Rcb.5 and byte 0xCFB9 is not 0; stored 0x0506 at 0x2483.

## 3. MBT → 0x0510 (0x259B-0x2607), torque spark → 0x050A (0x26B8-0x2709)

| Addr | Call | Evidence |
|---|---|---|
| 0xD4B8 | 0x26B0 in 0x26A1: R20 = (0x050E old MBT − Rbc x 32) / 32, 0-255 | ab2: R20 = 50, 0x0537 = 116; 4 reads per pass, callers besides 0x25AD/0x2922 not traced |
| 0xD7B8 | 0x25B3, input 0x00A4 → column | |
| 0xD79C | 0x25BD, input 0x0312 → row | |
| 0xCF26 | 0x25CF (0x7828, 6 x 6), cell x 32 | ab1 +16: 0x0510 4800 to 5312 |
| 0xD430 | 0x25DB via 0x268A, x 16 | ab1 +16: +256 |
| 0xD426 | 0x25E6, input 0x0313, x byte 0x0214 | 0x0214 = 0 |
| 0xD418 | 0x25F4 (Y signed), input 0x0538, x 32 | 0 at 128 |
| 0xD4CA | 0x26EB (Y signed word), input R30 = 2 x (0x0524/2 + 0x0520/2 − 0x0522/2), clamp 0x8000; + 0x0510, floor 0xCFC8 | ab2: R30 = 29696, 0x050A = 3211 |

## 4. Spark ceiling → 0x050C (0x2511-0x259A)

Cap R1a = byte 0xCF67 (200), or 0xD3B4(word 0x0528) when R26.6 is clear (0x2532). If byte 0xCFBB = 0
and Rd0 ≠ 0xFF the sum is the cap alone. Otherwise: 0xCD16 (ECT, X signed, 0x2550) → column;
0xCD02 (input R3c = byte 0x013D, loaded at 0x255A by ldzbw R3c,[R6a+bd]; call 0x255E) >> 4 → row; 0xD3D0 (0x7819, 7 columns, unsigned, 0x2573) + 0xD3FA
(0x265E, 0x257E); min with the cap (reason 7/6), x 32 → 0x050C.
ab1: 0xD3D0 +16 and 0xD3FA +16 each move 0x050C and 0x0508 3200 to 3712 and Rbc 100 to 116.
0x013D = 25 at part load (row 2.6); the ceiling (25 °) sets the final spark there. ECT 13 run: 0x050C = 1920 = 60 x 32 (row 2-3, column 2).
0xCD16 and 0xCD02 are also read from 0xA2C7/0xA2D8 (other batch).

## 5. Adders 0x0514/0x0512 (0x2608-0x2645) and the 0x0516 term (0x28CF-0x29C6)

- 0xD470 (0x260D via 0x265C, signed) x 0xD45E(0x0328) >> 2 → 0x0514 (added after the min);
  0x0514 x 0xD44E(0x052F) >> 7 → 0x0512 (added at 0x22E4). Weights 0 here; ab1 0xD470 +16 no change.
- 0x0516 = min(byte 0xCF67 x 32, 0xD4EE x 32 when RPM x 4 is above 0xCFBA (255) x byte 0x0257
  (99) clamped 0x1FFF then x 8, MBT + 0xD4CA(0x051E) floored 0xCFD2). The 0xD4CA call at 0x2995 is
  skipped because R34 is never below 0xCFD4 = 0, and the threshold saturates at 0xFFF8; 0x0516 = 6400
  (ab1). 0xD4EE cells equal the cap (200), so its +16 poke cannot show; the census reads it each pass at idle, so 0x0257 is small there (not traced). 0xD49C (0x28D9, gated by R87.0) is not in the census.
- 0x051A = 0xD4A6(0x0328) x 0xD48E(RPM/64) x word 0x0268 / 16 (ml2w at 0x2943; 0x292F-0x2950); feeds 0x0518 and
  0x051E (0x2954-0x2984). 0xD4A6 is 0 everywhere.

## 6. Normalisers (0x2488-0x24B3)

| Addr | Input | Stored | Run ab2 (2500 rpm, part) |
|---|---|---|---|
| 0xD38A | 0x00A4 word | 0x0530 | 0x0500 (column 5 = 2500 rpm) |
| 0xD3A6 | 0x00A5 | 0x0534 | 32 (column 2 = 2496 rpm) |
| 0xD366 | 0x0312 word | 0x0532 | 0 |
| 0xD37E | 0x0313 | 0x0535 | 0 |
| 0xD11C | 0x00A7 (X signed) | column in 0x268A | |
| 0xD12A | 0x0538 | 0x0536 | 32 |

Axis values are breakpoints, with interpolated rows/columns between them (INFERENCE where noted).
