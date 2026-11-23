# trace-1: ANTI census batch "spark-and-ignition", traced and probed

ROM `eecanalyzer/GHAJ0/ANTI.bin` (key v3-39262206ff495d80). Listing: `eec-dis` (inline arguments
decoded by hand: offset low, base nibble << 4 | offset high, input word). Run: `b1/ab1.jsonl`
(part-load setup from `probes/part.jsonl`: 2500 rpm, TP 380, MAF 300, VSS 110 Hz, HSI2 100 Hz;
snapshot, then 1 s per poke, 3-5 s per input change). Raw responses `b1/ab1.out`. Generator
`b1/gen.py`, entries `b1/mkdef.py` → `def-1.toml`. Lookup bytes: `b1/data.txt` (from
`details_union.json`). A/B pokes add +16 to every cell. Positive signed cells clip at 127.
Negative signed cells were left unchanged.

Labels: **FACT** (code, ROM bytes or a run), **INFERENCE** (reason given).

## 0. Structure (FACT, listing)

- The spark code is VET1's (50a1cbf8 `trace-1.md`) routine for routine, about 0x10 lower; the RAM
  map is the same (0x0500-0x053B). Names follow the VET1 ledger.
- Stubs: byte 0x7768 (X signed), 0x776D (X, Y signed), 0x7770 (Y signed), 0x7773 (unsigned); word
  0x77E3 (Y signed), 0x77E6 (unsigned). Tables: 0x78AD/0x78B0 signed/unsigned 8.8 coordinates,
  0x789E/0x78A1 signed/unsigned 4.4. Base nibbles: 6 = Rf6 0xCF34, 8 = Rf8 0xD31E, 0xC = Rfc 0xDADA,
  4 = Rf4 0xC79E, 0 = Rf0 0xC000.
- Wrappers: 0x263C/0x263E signed/unsigned 11 columns (column word 0x0530, row 0x0532);
  0x2652/0x2654 signed/unsigned 6 columns (column byte 0x0534, row 0x0535); 0x2668 signed (column
  0x0534, row 0x0536, cell x 32 added to R14); 0x2680 (column 0xD44A of ECT 0x00A7, row 0x0535,
  signed, table in R42).
- RAM bases: R6a 0x0180, R6c 0x0280, R6e 0x0380, R70 0x0480, R72 0x0580 (signed short
  displacements: [R72+84] = 0x0504, [R6c+96] = 0x0216, [R6c+b8] = 0x0238, [R6e+af] = 0x032F,
  [R70+6f] = 0x04EF, [R6a+c1] = 0x0141).
- Inputs: 0x00A4 = RPM x 4 (10000 at 2500 rpm), 0x00A5 its high byte; load word 0x031C (10594 part,
  53451 boost), 0x031D its high byte; 0x00A7 ECT (97 at ad8 130, 127 at 40, 4 at 860); 0x00A8 ACT
  (41 at ad9 560, 90 at 150).
- Main 0x24AA: 0x25FE (§5 adders), 0x235F (§1 base), 0x23D9 (§2 limit), 0x2591 (§3 MBT), 0x28C5
  (§5 0x0516), 0x2507 (§4 ceiling); then 0x24C3-0x2506: 0x0502 = min(0x0506, 0x0516, 0x0504) with
  reason 0x053A; 0x0508 = min(0x0502 + 0x0514, 0x050C), reason 0x053B. Normalisers 0x247E (§6)
  run first (0x22B9).
- 0x22BF-0x22F6: spark = 0x0508 (or 0x050A when byte 0x042E is not 0) + 0x0512, capped at 0x0502 (0x22D8-0x22E2),
  x 0xD376 (2048) / 65536 + 0xD36E (0) → Rba (quarter degrees). 0x0238 = 126 at part load = 0x0508
  4032 / 32 (31.5 °).

Bench values, part load (ab1 base): 0x0504 4032, 0x0506 7129, 0x050C 8064, 0x0508 4032 (31.5 °,
base spark sets it, 0x053A = 1), 0x0510 MBT 3712, 0x0516 7040, 0x0514 0, 0x0512 0, 0x0537 128.
Boost (4500 rpm, MAF 850, TP 920): load 53451, 0x0504 2464, 0x0506 980, 0x0508 980 (7.7 °, the
limit sets it, 0x053A = 2), 0x0510 2400, 0x0537 122.

## 1. Base spark → 0x0504 (0x235F-0x23D8)

| Addr | Call | Evidence |
|---|---|---|
| 0xD478 | 0x2364 via 0x263C (signed) → R1a | ab1 +16: 0x0504 4032 to 5047 |
| 0xD4DB | 0x236F, same axes → R1b | ab1 +16: 4032 to 4040 |
| 0xD46E | 0x2375, input 0x0757 (239) | weight 253 → R36:R37, blend 0x7855, >> 2 (cell x 64); +1015/+8 match 253/255 |
| 0xD53E | 0x239A via 0x2680, x 32 | ab1 +16: +512 |
| 0xD464 | 0x23A5, input 0x031D, x byte 0x0216 | 0x0216 = 0 in all runs |
| 0xD458 | 0x23C1, input 0x0538 (0x80, or byte 0x032F when Rdb.4) → 0x0536 | ab1: 0x0538 125, 0x0536 44 |
| 0xD55C | 0x23D1 via 0x2668, x 32 | ab1 +16: +416 |

## 2. Spark limit → 0x0506 (0x23D9-0x247D)

| Addr | Call | Evidence |
|---|---|---|
| 0xD5CC | 0x23DE via 0x263C (signed), << 6 | ab1 +16: 7129 to 7961 (cells 114 clip at 127) |
| 0xD689 | 0x23EC via 0x2654, x 0xD58E / 2 | weight 0: no change |
| 0xD58E | 0x23F2 (Y signed), input 0x0139 (16) | flat 0 |
| 0xD66B | 0x240A via 0x2668, x 32 | ab1 +16: +416 |
| 0xD57A | 0x240D, input 0x031D, x byte 0x0216 | 0x0216 = 0 |
| 0xD62F | 0x2420 via 0x2654, x 0xD59C / 2 | ab1 +16: -16 (weight -2 at ECT 97); ECT 127 run: 7129 to 6036 |
| 0xD59C | 0x2426 (X, Y signed), input 0x00A7 | 0 at 95, -27 at 122, +120 at -20 |
| 0xD64D | 0x243E via 0x2654, x 0xD5AA / 2 | ab1 +16: +40 (weight 5); ACT 90 run: 7129 to 5966 |
| 0xD5AA | 0x2444 (X, Y signed), input 0x00A8 | 0 at 50, -75 at 125, +35 at -20 |
| 0xD586 | 0x2457 (Y signed), input 0x0757, x 32 | -8 (-2 °) below 208 |

Then 0x2466-0x2476: + 0xD5B8(0x00A4) when Rc9.7 and byte 0xD362 is not 0 (0xD362 = 0: skipped,
not in the census). Stored 0x0506 at 0x2479.

## 3. MBT → 0x0510 (0x2591-0x25FD), torque spark → 0x050A (0x26AE-0x26FF)

| Addr | Call | Evidence |
|---|---|---|
| 0xD81E | 0x26A6 in 0x2697: R20 = (0x050E old MBT - 0x0238 x 32) / 32, 0-255 | ab1: 0x0537 = 128; boost 122. Second caller 0x2918 (x 0x051C >> 7 → 0x0500) |
| 0xDB2A | 0x25A9, input 0x00A4 → column | |
| 0xDB0E | 0x25B3, input 0x031C → row | |
| 0xD772 | 0x25C5 (0x78B0, 6 x 6), cell x 32 | ab1 +16: 0x0510 3712 to 4224 |
| 0xD796 | 0x25D1 via 0x2680, x 16 | ab1 +16: +256 |
| 0xD768 | 0x25DC, input 0x031D, x byte 0x0216 | 0x0216 = 0 |
| 0xD75A | 0x25EA (Y signed), input 0x0538, x 32 | |
| 0xD830 | 0x26E1 (Y signed word), input R30 = 2 x (0x0524/2 + 0x0520/2 - 0x0522/2), clamp 0x8000; + 0x0510, floor 0xD372 (0) → 0x050A | ab1: 0x050A = 0x0510 (no retard) |

## 4. Spark ceiling → 0x050C (0x2507-0x2590)

Cap R1a = byte 0xD32D (220), or 0xD6F6(word 0x0528) when R26.6 is clear (0x2528; on the bench
0x0528 = 0, cap 255). If byte 0xD364 = 0 and Rce ≠ 0xFF the sum is the cap alone (0xD364 = 1).
Otherwise: 0xD0A6 (ECT, X signed, 0x2546) → column; 0xD092 (input R3c = byte 0x0141, 0x2550; call
0x2554) >> 4 → row; 0xD712 (0x78A1, 7 columns, unsigned, 0x2569) + 0xD73C (0x2654, 0x2574); min
with the cap (reason 7/6), x 32 → 0x050C.
ab1: 0xD712 +16 and 0xD73C +16 each move 0x050C 8064 to 8160 (sum 252 + 16 capped at 255).
Cold run (ECT 4): 0x050C = 5440 (170 = 42.5 °). The ceiling never set the final spark in these runs.
0xD0A6 and 0xD092 are also read from 0xAAE6/0xAAF7 (other batch).

## 5. Adders 0x0514/0x0512 (0x25FE-0x263B) and 0x0516 (0x28C5-0x29BC)

- 0xD7D6 (0x2603 via 0x2652, signed) x 0xD7C4(byte 0x0336) >> 2 → 0x0514 (added after the min);
  0x0514 x 0xD7B4(0x052F) >> 7 → 0x0512 (added at 0x22D4; cleared when R9a.4 and byte 0xDCEF = 0).
  ab1 0xD7D6 +16: 0x0514 = 512, 0x0508 4032 to 4544 (weight 128 at 0x0336 = 51), but 0x0238 stayed
  126: the cap at 0x0502 (0x22D8) stops a positive adder reaching the SAW word.
- 0x0336 is RPM over road speed (N/V), not VPWR. Run ab2 (`b1/ab2.jsonl`): 2500 rpm with HSI5 55/110/220 Hz
  gives 102/51/25; 4500 rpm at 110 Hz gives 90; no VSS gives 255. vpwr400 (ad2 400) moved 0x0337 255
  to 174 and left 0x0336 at 51.
- 0x04EF is road speed: 49/98/197 at HSI5 55/110/220 Hz, 0 with no VSS (ab2).
- 0x0516 = min(byte 0xD32D x 32 = 7040, 0xD854 x 32 when RPM x 4 is above 0xD363 (255) x byte 0x04EF
  clamped 0x1FFF then x 8, MBT + 0xD830(0x051E) floored 0xD37A (4064)). With 0xD363 = 255 the table is
  read only when road speed 0x04EF is 0-2 at 1200 rpm (13 or less at 6700): standing still or
  rolling slowly with high RPM. The census cold run had no VSS, hence the cold-only read; the hint's
  "cold spark term" is wrong. Cells 240 are above the cap 220, so no effect here. 0xD830 at 0x298B runs only
  when R34 = (0x0518 << 16) / 0x031C >> 1 (stored 0x051E, 0x2965-0x297A) is below 0xD37C (24576).
- 0x051A = 0xD80C(0x0336) x 0xD7F4(RPM/64) x word 0x0260 / 16 (0x2925-0x2946), 0xFFFF (saturated)
  in every run. 0xD802 (0x28CF, input 0x04EF, gated by R87.0) is not in the census.

## 6. Normalisers (0x247E-0x24A9)

| Addr | Input | Stored | ab1 (2500 rpm, part) |
|---|---|---|---|
| 0xD6CC | 0x00A4 word | 0x0530 | 0x0427 (column 4.15) |
| 0xD6E8 | 0x00A5 | 0x0534 | 34 (column 2.13) |
| 0xD6A8 | 0x031C word | 0x0532 | 0x013B (row 1.23); boost 0x07B9 |
| 0xD6C0 | 0x031D | 0x0535 | 0; boost 64 |
| 0xD44A | 0x00A7 (X signed) | column in 0x2680 | 4.0 at ECT 97 |
| 0xD458 | 0x0538 | 0x0536 | 44 |

Axis values are breakpoints, rows/columns between them interpolated (INFERENCE where noted).

## 7. Table 0xCB82 and the 0x04B8 accumulator (0x30D6-0x3132)

Gated by R27.3 (or R27.0 at 0x31A6). 0xCB62(0x00A4) → R30 column, 0xC0F8(0x031C) → R32 row,
0xCB82 (0x78B0, 4 columns, unsigned) → R14 = cell x 0xF000 / (RPM x 4); summed into 0x04B8 with
carry count 0x04BC and sample count 0x04BE (0x3183-0x31A2); when due, 0x04B8/0x04BE → 0x04B0, filtered
(0x784E, [R76+1b]) into 0x04B2. ab1 0xCB82 +16: 0x04B8 15186 to 18750. Use of 0x04B0/0x04B2 not
traced. 0xC0F8 is also read from 0x9D90.

## 8. Engine and turbo clues

- Spark RPM axes run to 6700 rpm (0xD6CC 26800 = RPM x 4, 0xD6E8 105 = RPM/64, 0xDB2A); VET1's
  stop at 5000. FACT (bytes).
- Spark load axes run to 55706 counts (0xD6A8) and 49152 (0xD6C0, 0xDB0E); the boost run reached
  53451. If 32768 is 1.0 (as VET1's 0xC818 axis), the top rows are about 1.7: boost (INFERENCE).
- Spark limit 0xD5CC falls to 0-16 cells (0-8 °) in its top rows; at boost it sets the final spark
  (7.7 °, reason 2). A knock or boost limit is INFERENCE.
- 0xD586 retards the limit 2 ° below 208 counts of 0x0757, the BP byte (INFERENCE).
- 0x0336 (N/V) weights the spark adder 0xD7D6 and the torque term: gear-dependent terms (0 in neutral).
- No wastegate or boost-control lookup in this batch.
