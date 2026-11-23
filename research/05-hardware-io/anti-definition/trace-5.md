# ANTI (GHAJ0) open items, group 2: spark and load inputs (trace-5)

ROM `eecanalyzer/GHAJ0/ANTI.bin`. Listing: `eec-dis` (full linear listing `g2-full.lst`, not kept; inline stub
arguments decoded by hand: offset low, base nibble << 4 | offset high, input word). Runs: `eec-bench`
with the part-load setup of `probes/part.jsonl` (HSI2 100 Hz in every run, 2 PIPs/rev). Scripts
`probes/g2-*.jsonl` (built by `g2-lib.py`), raw responses `g2-*.out` (not kept), summaries by `g2-sum.py`. Units: 0x0504-0x0516 are 1/128 °
(0x0238 = /32, quarter degrees). Labels: FACT (code, bytes, run), INFERENCE (reason given), UNKNOWN
(hardware only).

A second pass re-ran seven claims (`probes/g2v-*.jsonl`, built by `g2v-mk*.py` and `g2v-gen.py`). §9 lists the
verdicts; corrections are marked **Checked:** in the text. §8 describes the background lists, which matter for every
idle reading in this folder.

## 1. Input variables

### 0x0216: measured EGR fraction (multiplier on the three load adders)

- FACT (code 0xA2AC-0xA41E): `0x0216 = filter(0x0216, hi(R30))`, filter word 0xD8A4 (102) via 0x784C.
  R30 = 0 unless R28.0; with R28.0, R30 = 0x0224 x 100 / 0x0212 (0xA3EB-0xA400, helpers 0xA013/0xA038)
  + 0x80. 0x0212 = (0x0224 >> 5) + R98 (R98 = airflow word, stored 0x8E33). With Rdf.3 clear the
  block clears R28.0, 0x0224, 0x0216 (0xA2AC-0xA2BC). (Rdf = 24, bits 3 and 4, in every run.)
- R28.0 (EGR on) is set at 0xA2E2 when: Rd8.7, Rce.0 (WOT or closed throttle), Rda.7 (crank) all clear,
  Rdc & 0xFC = 0, Rdf.4 set, and 0x8099 (R30 = 0xD88E) returns carry: time since start Rbe >= byte
  0xD88E (35 s) when Ra6 >= 0xCF38 (75); 35 s and Rbf >= 0 for Ra6 in 34..74; Rbe >= 160 and Rbf >= 1 for
  Ra6 <= 33.
- Desired EGR 0x0217 (0xA312-0xA3AB): column 0xC124(RPM x 4)/256, row 0xC140(0x031C)/256; tables
  **0xD926** x 0x0329 (= 0xD8FA(0x0757)) and **0xD976** x **0xD910(0x0757)** (the same cells twice, 10 x 8,
  blended by the 0x0757 byte: 0xD8FA 128 above 216, 0 below 212; 0xD910 the complement); x
  **0xD904(ECT)** (flat 125) x **0xD91C(ACT)** (flat 128); then x byte **0xD894 = 0** (0xA381) + byte
  0xD893 (0). So 0x0217 = 0 on ANTI. 0x0214 (0xA3C9) from 0x0217 and R98; R69.3 when 0x0214 >> 5 >=
  [0xD8B6]; R69.2 = R69.3 && R28.0 && R69.4 (0xA5C9-0xA5D5).
- 0x0224 (0xA639-0xA674, the measured flow) = 0xDDD2(word 0x0756 x 256 / 0x3BC) x 0xD9F8(0x0228) (R74 = 0x07C0 at run time, so [R74+96] = 0x0756 and [R74+97] = 0x0757, the BP byte) when R69.2,
  Rdc & 0xE8 = 0, byte 0x015B >= 0. 0x0228 = filtered valve feedback (0x022C, word 0x0742 = [R74+82]); 0 on the bench.
- Runs:
  - `g2-b` (part load 90 s, stock): R28.0 set from Rbe 35 s; 0x0217 = 0, 0x0224 = 0, 0x0216 = 0.
  - `g2-e` (poke 0xD894 = 0x80): 0x0217 = 11, 0x0214 = 2009, R69 = 0x1C (R69.2 set); 0x0224 still 0
    (0x0228 = 0).
  - `g2-f` (0xD894 = 0x80 and 0xD9F8 Y at X=0 = 0x2000): 0x0224 = 8085, 0x0212 = 2473, **0x0216 = 41**;
    0x0504 4096 -> 5408 (+1312 = 41 x 32), 0x0506 7225 -> 8291, 0x0510 3776 -> 5006, spark 0x0238
    128 -> 169 (+10.25 °).
- Answer: 0x0216 is the filtered measured-EGR percentage term. It becomes nonzero only with EGR on
  (R28.0: part throttle, not cranking, Rbe >= 35 s), desired EGR > 0 (needs byte 0xD894 != 0) and a
  valve-feedback flow (0x0228 > 0). ANTI's calibration (0xD894 = 0) keeps it 0: EGR is calibrated out.
  FACT (code, bytes, runs). "EGR" as the name: INFERENCE (desired/measured flow structure, % of air
  flow, A9L-style spark adders scaled by it; a turbo YB with no EGR valve fits the 0 multiplier).

### 0x032F and Rdb.4: source of spark modifier 0x0538

- FACT (code 0x23B3-0x23BD): 0x0538 = 0x80 or, when Rdb.4, byte 0x032F.
- 0x032F is the high byte of word 0x032E, the commanded equivalence ratio (32768 = 1.0); written at
  0x9494/0x9498 (open loop) and 0x94E2-0x94F5 (ramp), 0x47EF (start value word 0xDB70).
- Rdb.4 = open-loop fuel: set at 0x934B when R69.5, or Re9.1, or byte 0x024C >= byte 0xC7C9 (1);
  set at 0x47E8 (start); cleared at 0x94C7 (closed-loop branch, sets Re5.0 on the edge) and 0x4C53.
  R69.5 set at 0x9318 (byte 0x0138 > 0xCFC9, or byte 0x013A > 0xC7DB, or 0x015B = 1 with ECT < 0xC7CB).
- Run `g2-a`: Rdb.4 set at idle, part, WOT, decel: 0x0538 = 0x032F (122/121, 125/125, 102/102,
  128/128); at 400 and 200 rpm Rdb.4 clear: 0x0538 = 128 while 0x032F = 131/136. FACT.
- Answer: 0x0538 = commanded λ (high byte, 128 = 1.0) in open loop, fixed 1.0 in closed loop. Table
  0xD55C (via normaliser 0xD458) and 0xD75A are spark terms vs commanded λ. FACT; "λ" naming as in the
  ledger's open-loop λ entry (INFERENCE there).

### word 0x031E: load selected by byte 0xCF3E

- FACT (code 0x8E44-0x8E97): 0x031C = load (from R98, /[0xC7BA]); then by byte 0xCF3E: = 1 ->
  0x031E = 0x031C; = 0 -> 0x031E = word 0x054E (the TP-based load of 0x8297); >= 2 -> 0xC846(RPM x 4)
  x word 0x0756 ([R74+96], R74 = 0x07C0; high byte 0x0757 is the BP byte) x 0x7799 / R3a, a pressure-based (speed-density) load. ANTI: 0xCF3E = 1.
- Run `g2-a`: 0x031E = 0x031C at all six points (9558, 10594, 53451, 2293, 17172, 33594). FACT.
- Readers: 0x7BD6 (boost), 0x9213/0x921C, 0x943A (fuel), 0xB732-0xB7E9 (flags Re2.7, Rdb.6). Answer:
  0x031E is the load the fuel/flag code uses; on ANTI it is the MAF load 0x031C.

### word 0x0260: background-loop time

- FACT (code 0xB999-0xB9B9, routine in the background list at 0x2200/0x224C/0x227C): 0x0260 = (24-bit
  timer R84:R86 - last stamp 0x0130/0x0278) << 7 / 0xCB73. With 2.4 µs ticks (0x6AAB at 0x66F6) one
  unit = 52083 / 128 x 2.4 µs = 0.977 ms (1/1024 s). It then drives the software timers (0xB9D3-0xBA70,
  table 0xBA73): 0x0260 accumulates into 1/8 s (byte 0x0135) and 1 s (byte 0x0136) ticks.
- Run `g2-a`: 8 (idle), 29 (2500 rpm), 31 (WOT), 27, 24, 17. FACT.
- Readers: 0x289A (rate of 0x052A / dt), 0x7881, 0xAEFA; 0x051A (trace-1 §5) is x 0x0260 / 16.
- Answer: background-pass period in 1/1024 s. FACT (code); the unit rests on the 2.4 µs tick (FACT,
  the SAW conversion).

### 0x0528 and R26.6 (spark ceiling cap)

- 0x0528: timer table 0xBA73 entries at 0xBB9C `83 28 05 80 e9` (word, 1 s, +1 while Re9.7) and
  0xBBA1 `87 28 05 10 e9` (word, 1 s, -1 while Re9.4). 0x2507-0x2520: if byte 0x015B <= 0 (signed)
  0x0528 = 0; else Re9.7 when R98 <= word 0xD378 (461), Re9.4 otherwise. FACT.
- Run `g2-p`: idle, ad6 = 40 (R98 375): Re9 = 0x80, 0x0528 2 -> 22 in 20 s; VSS 10 Hz (0x015B = 255):
  0x0528 = 0. FACT.
- **Checked:** `g2-p` does not show the ceiling: 0x050C read 8128 at both 0x0528 = 2 and 22, because `g2-p`
  had no HSI5 and ran in the 0x226A list, which skips the spark block (§8). Run `g2v-d6f6` drove HSI5 for 10 s,
  then idled with ad6 = 40 and HSI5 off, staying in the 0x21E6 list: 0x0528 9/29/89 gave 0x050C 7936/7424/5920
  (expected about 7421 at 29 and 5891 at 89); `write_ram` 0x0528 = 255 gave 1664 = 52 x 32. FACT.
- Answer: 0x0528 = seconds at idle (0x015B > 0) with low air flow (R98 <= 461), counting down above it,
  0 off idle. 0xD6F6 lowers the ceiling from 255 (63.75 °) to 52 (13 °) over 255 s of it.
- R26.6: cleared at 0x8774, set at 0x8798/0x87C3 only when Re1.7. Re1.7 at 0x86E5-0x8727: byte 0xCF43
  = 0 -> Re1.7 cleared every pass (and Rc1.4 set). With Re1.7 clear and 0xCF43 <= 3, R26.6 is cleared.
  So R26.6 = 0 always on ANTI (FACT, byte 0xCF43 = 0; runs `g2-a`, `g2-n`: R26 bit 6 never set). With
  0xCF43 in 4..5 the code sets it from byte 0x0343 (1/8 s timer since Re1.7 changed, table entry
  `40 43 03`) against 0xC0A6/0xC098(ECT) (flat 0) or a load/RPM test (0xDB05, 0xDB06, 0xDB08,
  filtered load 0x015E). **Checked:** the Re1.7 selector by 0xCF43 is traced in §8 (FACT, code).
- Ledger fix: `function.ceil_cap_0528` note.

### 0x052F: signed RPM rate (high byte of 0x052E)

- FACT (code 0x8CAA-0x8D35, run when R60.3, set by the PIP handler): R34 = (RPM x 4 new - old) << 10 /
  dt (dt = timer delta / 0x197, stored 0x052C), signed, clipped to 0x7FFF; 0x052E = filtered (0x7853,
  word 0xD380) R34. 0x052F = high byte (signed).
- Run `g2-a`: 0 at steady states; 3000 rpm decel and the falls to 400/200 rpm: 0x052E = 65510, 65375,
  65475 (negative), 0x052F = 255. FACT.
- Answer: 0x052F = signed engine acceleration; 0xD7B4 (flat 0) gives the share of adder 0x0514 that
  is added after the cap (0x0512). Ledger: `function.spark_adder_split` x_name fix.

### 0x042E: idle-spark state (0..3)

- FACT (code 0x2700-0x27A9): state machine on R14 flags: bit0 = idle mode (byte 0x015B >= 1 and the
  0x015A x 2 - [0xCFCE] (or [0xCFCC] when !R26.6) test against [0xC840]); bit1 = off closed throttle
  (Rce >= 0) or road speed 0x04EF > byte 0xCFB8; bit2/3 = |0x0526 - 0x0522| >= [0xD37E], or timer byte
  0x042C x 64 > [0xD36C]. Transitions: 0 -> 1 on bit0 (clears 0x042C); 1 -> 3 on bit1, 1 -> 2 on bit2;
  2 -> 3 on bit1 (not with R9a.4); 3 -> 1 on bit0, 3 -> 0 on bit3.
- 0x22C7: 0x042E != 0 -> spark word from 0x050A (MBT + 0xD830 torque term) instead of 0x0508.
- Run `g2-a`: 1 at idle, 0 at part, WOT, decel, 400, 200 rpm. FACT.
- **Checked:** the idle value 1 was read in the 0x226A list, where the state machine does not run (§8). In the
  0x21E6 list (`g2v-d6f6`) 0x042E reads 0 and then 2 at idle, and spark 0x0238 is 68, not 120.
- Answer: nonzero = idle (torque-based) spark mode. Name INFERENCE (entered on the idle flag, left
  off throttle or with speed).

### byte Rbe: seconds since start

- FACT: timer table entry 0xBA76 `89 be 00 80 da`: byte, 1 s, +1 while Rda.7 (crank mode) is clear,
  saturating at 255 (0xBA57-0xBA6D). Cleared at 0xB655 while Rda.7. Rbf: entry `81 bf 00 40 24`, 1 s
  while R24.6 (warm: ECT > byte 0xCF42 = 40, 0xB698-0xB6A4 clears Rbf when it sets R24.6).
- Runs `g2-b`, `g2-d`: Rbe +10 per 10 s. It restarted once after the 900 -> 2500 rpm step (9 -> 4 in 5 s
  in `g2-d`). FACT.
- **Checked:** the restart is not a PIP gap. `probes/part.jsonl` turns HSI5 on at that step, and HSI5 alone ends
  the R2a.5 list with the software restart 0x5149 (§8; `g2v-exitC2`: R2a 0x34 -> 0x18, Rbe 9 -> 0). An RPM step
  alone does not (`g2v-exitC3`).
- Readers: 0x8099 (EGR enable), 0x95DD (fuel 0xC0EA column), 0xA93F/0xA950, 0xB1EC/0xB214, 0xB403,
  0x9E52, 0x3287, 0x3E60.

## 2. Gates

| Gate | What sets it | Label, evidence |
|---|---|---|
| R24.0 | WOT: 0x8156-0x81A7 classifies TP word R90: <= word 0xD87A (448) -> Rce = 0xFF, R24.0 clear; <= 0xD880 (40000) -> Rce = 0, clear; > 40000 + 0xD87C (320) -> Rce = 1, **R24.0 set**; between, kept unless coming from closed throttle | FACT (code); run `g2-a`: R24 bit 0 only at WOT (ad7 920), Rce = 1 there, 0 at part, 0xFF at idle/decel |
| R60.7 | PIP accepted: set at 0x605C in the PIP handler (after the period check at 0x603B); cleared at 0xBC89 by the background (0x012E zeroed with it). R60.4, R60.6 are the same for other HSI handlers | FACT (code); run `g2-a`: set while running |
| Rda.2 | Low-RPM / starting flag: set at 0x8151 in crank mode (Rda.7) and when RPM x 4 < 0xDAC2(ECT) (1200 = 300 rpm, 0x8125-0x8134); cleared at 0x8147 above 0xDAC2 + word 0xD888 (1900 = 475 rpm) unless Rc1.3; crank re-entry at 0x8101 (RPM x 4 < word 0xD88A = 200, 50 rpm) sets Rda.7 and then Rda.2. **Checked:** 0xB6AF/0xB6BB set and clear Rda.1, not Rda.2 (`orb Rda,2`, `an2b Rda,fd`: below 0xCF5E = 200, 50 rpm; above 0xCF5E + 0xCF60, 150 rpm); bit 2 changes only at 0x8151 and 0x8147. Users: SAW fixed 10 ° (0x6683), boost loop off (0x7939), crank fuel (0x88CB, 0x98F0), 0x0382 term | FACT (code). Runs: `g2-q` 200 rpm crank: Rda = 0xA4 (Rda.7 and Rda.2); after crank exit at 280 rpm Rda.2 clear; `g2-a` 200 rpm after WOT/decel: set (0x6C). Not reproduced in `g2-r`, `g2-s`, `g2-t` (200-350 rpm after running). **Checked:** 0x80BF is in two of the three background lists (0x21E6 and 0x223E), not in 0x226A; those three runs had no HSI5 and sat in the 0x226A list (§8). `g2v-rda-vss110` (R2a = 0x1C): Rda = 0x69 at 320 rpm, 0x6C (bit 2) at 280, 250, 200 and 120 rpm. `g2v-rda-vss0` (R2a = 0x34) never sets it down to 120 rpm |
| R27.3 | EGO1 switch event: 0x87D5 clears it; 0x88F5 classifies word 0x0114 (= ad11 x 64) into states (< 0x6B00, 0x6B00-0x8BBF, 0x8BC0-0xD5FF, >= 0xD600); when the state bit Re4.7 changes, 0x87FC sets R27.3 and 0x88E3 increments bytes 0x024A-0x024C (saturating). It closes the 0xCB82 sample window (0x3105: average 0x04B8/0x04BE -> 0x04B0, filtered 0x04B2) | FACT (code); run `g2-n`: ad11 200/500 toggles, 0x024A 1 -> 2 -> 3 -> 4 -> 5 |
| R27.0 | Same for EGO2 (word 0x0116, Re4.6) at 0x8832, only when byte 0xCF4B = 2. ANTI 0xCF4B = 1: never set | FACT (code, byte) |

Correction to trace-1 §7: 0xCB82 is read every pass except when R27.3 and R27.0 are both set
(0x30D6-0x30D9); R27.3 does not gate the read, it ends the averaging window.

## 3. Roles

- **0xDAC2**: RPM (x 4) vs ECT that sets Rda.2 below it (300 rpm, flat) and, + 0xD888, clears it
  (0x8125-0x8147). It is the running-side counterpart of 0xDAAA (crank exit at 0x80D3: RPM x 4 >
  0xDAAA(ECT) = 275 rpm, PIP count byte 0x0416 >= 8, Raa >= byte 0xD886 (4) -> Rda.7 cleared). FACT (code).
- **0xD302**: overboost limit. 0x803F-0x8098: unless R92.7, Rdc.2 or byte 0x0185, load 0x031C below
  0xD302(RPM x 4) re-arms a deadline 0x02FE = R66 + word 0xDE12 (100); load >= the curve past the
  deadline -> 0x40F8 records fault index 0x0A, R2C.1, and byte 0x0186 counts to byte 0xD049 (5) ->
  R92.7 set. R92.7 skips the boost controller (0x794F -> 0x7976) and further checks. Run `g2-m`:
  stock curve (57344 at 4500 rpm) not reached (load caps at 53451); with the curve poked to 40000:
  R92 0x50 -> 0xD0, 0x0186 = 255, **boost duty 0x02E0 16712 -> 0**. FACT (code, run).

## 4. Axes: `axis.boost_rpm11` vs `axis.spk_rpm11`

One ROM axis. The three boost tables load column word 0x0530 (`ldw R30,[R72+b0]` at 0x79BB, 0x7ADF,
0x7CA8 before 0xC5E0, 0xC64E, 0xC6BC); 0x0530 is written once, at 0x2485, from normaliser 0xD6CC on
RPM x 4 (3000 -> 0, 9600 -> 4, 20000 -> 8, 22800 -> 9, 26800 -> 10). Column 1 = (3000 + 1650) / 4 =
1162.5 rpm: 1162 and 1163 are two roundings of the same value. Fix: merge (FACT).

## 5. Gated lookups

- **0xD5B8** (word, X RPM x 4 unsigned, Y signed, 1/128 °): spark-limit adder at 0x2466-0x2479, + to
  0x0506, when Rc9.7 and byte 0xD362 != 0. Rc9 is the high byte of Rc8, the debounced input word
  (0x58F4-0x5929): Rc9.7 = bit 3 of port byte 0x0930 (Rc9.5 its complement). Cells: (65535, 0), (0, 0),
  flat 0. Run `g2-k`: D362 = 1 and 0x0930 = 0x08 (write_ram) -> Rc9 = 0x80, read 145 times from 0x2476;
  Y poked to -1024: 0x0506 7097 -> 6073 (-8 °); switch off -> back; D362 = 0 -> no effect. FACT.
  Physical switch on port 0x0930 bit 3: UNKNOWN (hardware).
- **0xD802** (byte, X road speed 0x04EF unsigned, Y signed, x 64 = 0.5 °): 0x28CC-0x28DC, when R87.0
  the 0x0516 limit is MBT 0x0510 + Y << 6 instead of byte 0xD32D x 32. Cells (255, 0), (0, 0), flat 0.
  R87.0 (0x904D-0x9097): needs Rc.5 (HSI5 enabled in the HSI mask, Rc = 0xE5) and speed byte 0x039B
  (= 0x04EF / 2) passing bytes 0xD882-0xD885, all 255 on ANTI, and not above byte 0xDADC (150: R87.3).
  So R87.0 is never set as calibrated (`g2-g`: VSS 0-300 Hz, R87 = 0). Run `g2-h` (0xD884/0xD885 = 16):
  R87 = 1 at 0x039B 24/49, 0xD802 read 750 times; spark capped at MBT (0x0238 125 -> 114/116);
  Y = -32: 0x0516 = MBT - 2048 (0x0238 53, 13.25 °). FACT. Role: road-speed spark limit (speed
  control / limiter): INFERENCE.

## 6. Weight pokes (`g2-l`, part load)

- 0xD4DB +16 (all cells): stock weight 0xD46E = 253: 0x0504 4000 -> 4008 (2/255). Weight poked 0:
  base unchanged (tables equal here), +16 -> 0x0504 5024 (+1024 = 8 °), spark 0x0238 125 -> 157. FACT.
  The weight is table A's (0xD478) share; 0xD4DB gets (255 - w)/255.
- 0xD689 = 16 (all cells): weight 0xD58E 0: no change; weight 64: 0x0506 +512 (4 ° = 16 x 0.5 ° x
  64/128); weight -128: -1024. FACT.

## 7. Not resolved

- The source of words 0x0742 and 0x022C (EGR valve feedback). trace-4 §8 has 0x022C as input word 0x0110 filtered
  at 0xA569-0xA592 (listing, not re-checked); which pin 0x0110 is was not traced.
- Which code writes Re8.6 and Re8.7 (§8): not found in the linear listing; probably an indirect store.

## 8. Background lists and the post-start standstill latch (FACT, from the check)

- The dispatcher 0x2151-0x2174 runs the word list at 0x21E6 + R95. The end-of-list entry 0x2178 sets R95
  (0x21D3-0x21E1): 0x58 when R2a.6 (list 0x223E), 0x84 when R2a.5 (list 0x226A), else 0 (list 0x21E6).
- 0x80BF (Rda.2 and crank logic) is at 0x21EC and 0x2240, so it runs in the 0x21E6 and 0x223E lists. The 0x226A
  list lacks 0x80BF and 0xA2AC (EGR), and has 0x22AA, which skips the spark block 0x22B2 unless R9a.4.
- Runs `g2v-sched`, `g2v-sched2`: R2a = 0x40 at key-on, 0x10/0x14 after crank exit, 0x34 (R2a.5) about 6 s after
  start.
- Entry to R2a.5 (0x2B56-0x2B88): 0x012A (ms since start) >= 0x1800, 0x020C (ms with Re8.7) >= 0x400, R2a.2,
  R2a.3 clear, 0xCF43 >= 3 or Re1.7 clear, and HSI5 off or speed byte <= [0xCFB8]. `g2-a` drives pin 5;
  `g2-r`, `g2-s` and `g2-t` do not.
- Exit: HSI5 alone (`g2v-exitC2`) gives R2a 0x34 -> 0x18 and Rbe 9 -> 0, with 0x012A restarting through 0x5149 ->
  0x2032 (RAM clear 0x0016-0x0691). trace-6 §2 and trace-7 §5 trace the same exit.
- Re8.7 follows A/D 11 (set while ad11 is below a threshold between 500 and 800 counts) and Re8.6 follows A/D 10
  (set at or above a threshold between 300 and 512): run `g2v-re8b`. Their writer was not found.
- Consequence for every group: about 6 s after start with no HSI5 wave the bench is in the 0x226A list, so spark
  words, 0x050C and 0x042E read at idle without HSI5 are stale. To stay in the 0x21E6 list, drive HSI5 from key-on
  (or before the 6 s mark).
- What the 0x226A list is for (a self-test or stationary schedule) is INFERENCE only, and the ledger does not name
  it.

**0xCF43 and Re1.7** (FACT, code 0x86E5-0x8747):

| 0xCF43 | Re1.7 |
|---|---|
| 0 | always clear |
| 1-4 | clear unless Re8.6 (A/D 10 high) |
| 5 | set if Re8.6 is clear or Rc9.4 is clear; clear if Rc9.4 is set and Rc9.5 is clear; otherwise the shared tail |

- Shared tail (1-5 when not already decided): set unless crank mode (Rda.7) with Rc1.4 set (Rc1.4 = "Re1.7 was
  clear last pass"). With 0xCF43 = 4 in that crank case, it is set only while RPM x 4 <= 0xDAC2(ECT).
- Re1.0 is set when 0xCF43 = 5, Rc9.4 is set and Rc9.5 is clear. It selects the R26.6 time limit from byte curve
  0xC0A6 (stub 0x7768) against timer 0x0343; with 0xCF43 > 3 the other limit 0xC098 is used.
- 0xCF43 also gates entry to the 0x226A list (byte [Rf6+f] at 0x2B27 and 0x2B6E).
- The physical meaning of Rc9.4/Rc9.5 and A/D 10 is UNKNOWN (hardware).

## 9. Check (second pass)

| Claim | Verdict | Evidence |
|---|---|---|
| §4: one axis; the three boost tables take column 0x0530, written only at 0x2485 | Confirmed | 0x79BB, 0x7ADF, 0x7CA8 `ldw R30,[R72+b0]` with R72 = 0x0580 (`g2v-sched2`), so 0x0530. Byte scan of 0x2000-0xBFFF (`g2v-scan.py`): one store, 0x2485; loads at 0x263F, 0x79BB, 0x7ADF, 0x7CA8. The `30 05` at 0xAB1F is a misaligned operand |
| §3: 0xD302 is the overboost load limit; past 0xDE12 it logs fault 0x0A, counts 0x0186 and sets R92.7, which turns the duty off | Confirmed | `g2v-ob-ctl` (all Y 60000): R92 0x50, 0x0186 0, duty 16712. `g2v-ob-ob` (curve 40000): R92 0xD0, 0x0186 255, 0x02E0 0. Bytes 0xDE12 = 100, 0xD049 = 5 |
| §1: 0x0216 is filtered measured EGR %; 0xD894 = 0 calibrates EGR out; the two pokes give 0x0216 = 41 and +1312 on 0x0504 | Confirmed | `g2v-egr`: stock R28 0x59, 0x0217 0, 0x0216 0, 0x0504 4096. Both pokes: 0x0217 11, 0x0224 8085, 0x0212 2473, 0x0216 41, 0x0504 5408, 0x0238 128 -> 169. The 0xD9F8 poke alone leaves 0x0217 and 0x0216 at 0, so the 0xD894 gate is shown. EGR name stays INFERENCE |
| §5: 0xD5B8 word spark-limit adder (signed, 1/128 °), Rc9.7 and 0xD362 != 0 | Confirmed | `g2v-spk`, `g2v-spk2`: with 0xD362 = 1 and Y = +512, 0x0930 = 0x04 gave Rc9 0x30 and no change; 0x0930 = 0x08 gave Rc9 0x80 and 0x0506 7129 -> 7673. A control drifted +32 in the same time, so the net is +512 = +4 °. Only a `write_ram` of 0x0930 was tested |
| §6: 0xD46E weight; 0xD4DB gets (255 - w)/255 | Confirmed | 0xD46E is a byte curve, flat 253. Net of a +32 control drift: w = 128 gave +510 (expected 510); w = 255 gave 0 |
| §1: 0x0528 and 0xD6F6 | Confirmed, on the check's run | `g2v-d6f6` (above) |
| §2: Rda.2 thresholds; also set below 50 rpm and cleared above 150 rpm at 0xB6A6-0xB6BB | First part confirmed; second part refuted | 0xB6AF/0xB6BB are Rda.1 (above). Bytes 0xDAC2 Y = 1200 flat, 0xD888 = 700 |
| §7: 0x80BF sits in one list, which is why Rda.2 was seen once | Refuted, then resolved | It is in two lists; the runs that missed it sat in the third (§8) |
