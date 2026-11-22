# trace-1: CZAW0 (T4J1) census batch "spark-and-ignition", traced and probed

ROM `CZAW0/T4J1.BIN` (key v3-e708e5b1cf7b8d36). Listing: `eec-dis` plus the inline-argument decoder
`b1/dis.py` (scratch). Runs: `b1/p1.jsonl` (RAM reads: idle, part, part with ECT cold, part with ACT
cold) and `b1/ab1.jsonl` (A/B pokes from a part-load snapshot: 2500 rpm, TP 380, MAF 230, then a
1 s run; one idle pair). Raw responses `b1/p1.out`, `b1/ab1.out`. Ledger entries: `def-1.toml`.

Labels: **FACT** (code, ROM bytes or a run), **INFERENCE** (reason given).

## 1. Structure (FACT, listing)

- Function-lookup stubs 0x74AF/0x74B4/0x74B7/0x74BA (byte) and 0x7525/0x752A/0x752D/0x7530 (word)
  take 4 inline bytes: offset low, (base nibble << 4 | offset high), input address (word). Base
  register = 0xF0 + nibble (Rf8 = 0xEA42, Rfc = 0xF1DA, Rf6 = 0xE6E6, Rf4 = 0xDD88, Rfa = 0xEF44).
  The entry point sets Ree.5 (X signed) and Ree.4 (Y signed).
- Table entries 0x75FA/0x75EB set R2D.7 (signed cells); 0x75FD/0x75EE do not. 0x75FD/0x75FA take
  8.8 word indexes, 0x75EE/0x75EB 4.4 byte indexes.
- R7A = 0x0580, R72 = 0x0180, R74 = 0x0280, R76 = 0x0380, R78 = 0x0480 (run p1); short
  displacements are signed, so [R7A+0xDE] = 0x055E.
- 0x2593-0x2638 is the spark-angle routine: normalisers (§7), then 0x2733 (§6), 0x247A (§2),
  0x24F4 (§3), 0x26C6 (§4), 0x2A03 (0x056E, not in this batch), 0x2639 (§5), then
  `spark = min(0x055E, 0x056E, 0x055C)` → 0x055A, `+ 0x056C`, `min(…, 0x0564)` → 0x0560, with
  a reason code in byte 0x058E.
- Spark words are 1/128 °: at part load 0x0560 = 4479 and 0x0554 = 140 quarter-degrees (35 °)
  (run p1). Cell scales follow from the shifts: × 64 = 0.5 °, × 32 = 0.25 °, × 16 = 0.125 °.
- Inputs: Raa = RPM × 4 (CZAW0.md §2); Rad = ECT, Rae = ACT (FACT: ad8 moves Rad 97 to 13, ad9 moves
  Rae 41 to 18, run p1; 2 °F per count is the thermistor draft's INFERENCE); 0x031E = load word
  (scale not traced; bench values 3889 to 4273, so every load index sits at row 0).

## 2. Base spark → 0x055C (0x247A-0x24F3)

| Addr | Call | Evidence |
|---|---|---|
| 0xEB9D | 0x247F via 0x2771 (signed, 11 cols, col 0x054A, row 0x0548) | census ab: +0x20 moved 0x0554 from 140 to 200; p1: 0x055C = 70 × 64 |
| 0xEC00 | 0x248A, same axes | ab1 EB93_w0: 0x055C = 4224 = 66 × 64 (EC00 alone) |
| 0xEB93 | 0x2490, input 0x07E3 (239) | Y → R36:R37 for the blend 0x75A2: B + (A − B) × w; ab1 EB93_w0 |
| 0xEC63 | 0x24B5 via 0x27B5: col 0xEB6F(Rad), row 0x0586, signed, × 32 | p1 ECT cold: +1600 (49.6 × 32) |
| 0xEB89 | 0x24C0, input 0x031F; × byte 0x041C (0x24C7) | 0x041C = 0 on the bench: ab1 no change |
| 0xEB7D | 0x24DC, input 0x058A (0x80, or byte 0x02D9 when Re2.4) → 0x0587 | ab1 EB7D_y0: 0x0587 = 0 |
| 0xEC81 | 0x24EC via 0x279D (row 0x0587, col 0x0588, signed, × 32) | ab1 row 2 +8: 0x055C +256, 0x0554 +8 |

## 3. Spark limit → 0x055E (0x24F4-0x2592)

| Addr | Call | Evidence |
|---|---|---|
| 0xECDD | 0x24F9 via 0x2771 (signed), × 64 | ab1 ECDD_60: 0x055E = 3840, 0x0554 = 120 (min-select takes it) |
| 0xED9A × 0xECB3 | 0x2507 (0x2789) × 0x250D (input 0x0131, Y signed) / 2 | 0xECB3(16) = 0 here; ab1 ED9A_40 no change |
| 0xED7C | 0x2525 via 0x279D, × 32 | ab1 row 2 +8: 0x055E +256 |
| 0xEC9F | 0x2528, input 0x031F, × byte 0x041C | 0x041C = 0: no change |
| 0xED40 × 0xECC1 | 0x253B × 0x2541 (input Rad, X/Y signed) / 2 | p1 ECT cold: weight 50, +1600 |
| 0xED5E × 0xECCF | 0x2559 × 0x255F (input Rae) / 2 | weight 0 at ACT 41 and 18: no change |
| 0xECAB | 0x2572, input 0x07E3, Y × 32 | ab1 Y = 8: 0x055E +256 |

Byte 0x0131 is a counter written at 0xD27F/0xD28C next to the load-vs-RPM flag Red.7 (§8).
That 0x055E is a borderline (knock) limit is INFERENCE from the min-select.

## 4. MBT and torque → 0x0568, 0x0590, 0x0562 (0x26C6-0x2732, 0x27CC, 0x27E3-0x2840)

| Addr | Call | Evidence |
|---|---|---|
| 0xFB34, 0xFAB0 | 0x26DE (Raa), 0x26E8 (0x031E): col and row of 0xEE82 | ab1: each moves 0x0568 |
| 0xEE82 | 0x26FA (0x75FD, 6 cols), × 32 | ab1 all 100: 0x0568 = 3200 |
| 0xEEA6 | 0x2706 via 0x27B5 (ECT col), signed, × 16 | p1 ECT cold: +1600 |
| 0xEE78 | 0x2711, input 0x031F, × byte 0x041C | 0x041C = 0: no change |
| 0xEE6A | 0x271F, input 0x058A, Y signed × 32 | ab1 Y = 16: 0x0568 +512 |
| 0xEF0E | 0x27DB, input R20 = (old 0x0568 − 0x0554 × 32) / 32, clamp 0-255 → byte 0x0590 | ab1 Y = 64: 0x0590 = 64 |
| 0xEF20 | 0x2816, input R30 from 0x057A/0x057C/0x057E (clamp 0x8000), + 0x0568 → 0x0562; also 0xCE5C | ab1 Y = 0: 0x0562 = 0x0568 |

INFERENCE: 0x0568 is MBT, because its difference from the spark in use (quarter degrees) indexes
0xEF0E, whose Y falls from 128 at 0 to 74 at 160 (40 °), the shape of a torque ratio; 0xEF20 is
its inverse (ratio × 32768 → negative degrees).

## 5. Spark ceiling → 0x0564 (0x2639-0x26C5)

0x267B 0xE886(Rad) → column, 0x2689 0xE872(byte 0x0139) >> 4 → row, 0x269E table 0xEE22 (7 cols,
0x75EE), plus 0x26A9 0xEE4C (0x2789); capped by byte 0xEA52 (200; or 0xEE06 of 0x0570 when R26.6 is
clear, not in this batch), × 32 → 0x0564. When byte 0xEA70 is 0 and Rd6 ≠ 0xFF, 0xEA52 alone is used.
ab1 EE4C all 100: 0x0564 = 3200, 0x0554 = 100. 0xEE22 cells are all 0 (no effect in census ab).
0xE886/0xE872 also index 0xE9A2/0xE9CC at 0xA208-0xA233 (not this batch).

## 6. Spark adder → 0x056C, 0x056A (0x2733-0x2770)

0xEEE6 (0x2787, signed) × 0xEED4(byte 0x032D) / 4 → 0x056C (added to spark); × 0xEEC4(byte 0x054F,
X/Y signed) / 128 → 0x056A, zeroed while R2C.2 and byte 0xFEC5 = 0. Cells and weights are 0 here:
ab1 pokes did not move 0x056C. 0x032D is written at 0x7EEF (Raa / 2 / byte 0x0473). Reader of
0x056A not traced.

## 7. Normalisers (all inline function calls; FACT by ab1 unless noted)

| Addr | Input | Output | Breakpoints |
|---|---|---|---|
| 0xEDDC | Raa | 0x054A col 8.8 | 500-2000 rpm by 250, 2500, 3000, 4000, 5000 |
| 0xEDF8 | 0x00AB (RPM / 64) | 0x0588 col 4.4 | 1024, 1504, 1984, 2987, 3989, 4992 rpm |
| 0xEDB8 | 0x031E | 0x0548 row 8.8 | 4915 + 4915 k (k = 0-7), 45875 |
| 0xEDD0 | 0x031F | 0x0586 row 4.4 | 51-205 (× 256) in 4 steps |
| 0xEB7D | 0x058A | 0x0587 row 4.4 | 82, 105, 128, 141, 160 |
| 0xEB6F | Rad | col 4.4 for 0xEC63/0xEEA6 | Rad 0-125 by 25 (p1 ECT run) |
| 0xE886 | Rad | col 4.4 (× 16 at 0xA212) | Rad −10, 0-100 by 20 (not poked) |
| 0xE872 | 0x0139 | row 8.8 (>> 4 at 0x2690) | 0, 2.5, 5, 10, 20, 30 (not poked) |
| 0xFB34 | Raa | col 8.8 for 0xEE82 | 500, 1000, 2000-5000 by 1000 rpm |
| 0xFAB0 | 0x031E | row 8.8 for 0xEE82 | 3277-52429 in 5 steps |

## 8. Gates

| Addr | Code | Evidence |
|---|---|---|
| 0xF140 | 0x768E, input 0x0042 = Rad sign-extended → 0x05D2 (450 rpm); Re1.7 cleared when Raa above it | listing only |
| 0xF158 | 0x76E7: Re1.2 (fixed 10 °) set when Raa is below it (300 rpm), cleared above it + word 0xEF84 | ab1 Y = 4000 at idle 800: Re1 0x41 → 0x44, 0x0554 = 40 |
| 0xEAB6 | 0xD1FA, input 0x0130: Y × 32 + word 0xE706 vs Raa → R24.1 (hysteresis 0xE708) | listing only |
| 0xEA96 | 0xD25F, input Raa: vs load 0x031E → Red.7 and the 0x0131 counter | listing only |
| 0xDF8A | 0xD298, input Rad: vs word 0x0320 → Rec.6 (hysteresis 0xDDE0) | listing only |
| 0xDFA6 | 0xD2B7, input Raa: vs 0x0320 → Reb.2 | listing only |
| 0xDFC2 | 0xD2E2, input Raa: vs 0x031E → R29.0 | listing only |

Word 0x0320 is written at 0x8583 (0xDE76 of Raa × [R7C+0x8C] × 0x7799 / R3A); its meaning is not traced.
