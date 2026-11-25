# trace-1: ATAFF (RUTH) census batch "fuel-and-transient", static trace

Image `research/09-calibrations/ATAFF/roms/RUTH.bin` (8065, banks 0/1/8/9). Static only: `eec-dis` listings with the
inline arguments decoded (`census/dis/smart{0,8,9}.txt`), annotated with resolved RAM and bank-1 addresses
(`define/b1/ann{0,8,9}.txt`, script `define/b1/ann.py`). Nothing was run. Entries: `definitions-draft.toml` (all 183 rows of this batch).

Labels: **FACT** = bytes or a code path with addresses; **INFERENCE** = reason given. Every layout (address, width,
signs, pair count, columns, row-major cells) is FACT from the census and the lookup routines; names, scales and
units are INFERENCE unless the text says otherwise.

## 0. Common facts

- Short indexed displacements are signed: `[Re4+94]` = 0x1380 - 0x6C = 0x1314 (FACT, the long bit of the operand
  byte; the census inputs agree). Odd word registers address RAM 0x100+ (R77 = 0x0176, R7B = 0x017A, RBD = 0x01BC).
- **ECT and ACT (FACT by fault code).** Rc5 is written by the path that raises P0117/P0118 (8:3808, 8:3827, 8:3878,
  8:387D) and Rc6 by the P0112/P0113 path (8:3616, 8:3635, 8:369A, 8:369F) (`rom-scout/dtc-sites-all.txt`; the fault
  words 0x0900-0x0906 map to P0112, P0113, P0117, P0118 in the code table at 1:79DA). So Rc5 = ECT and Rc6 = ACT,
  signed bytes, both = (thermistor curve 1:20C6 of the A/D word) / 16 (asrw 3 at 8:35F4/8:37C6, asrw 1 at 8:365A),
  clamped to -63..127. Unit **°C, 1 per count: INFERENCE (strong)**: 1:20C6 / 16 runs from -85 (open circuit) and
  -13 at the cold end to 152 at the short-circuit end, and a warm engine (90-110 °C, 194-230 °F) would not fit the
  127 clamp in °F; the ECT failure value moves toward 90 (1:7849).
- **Fault flags (FACT).** R7C bit 3 = a MAF circuit fault word 0x090A/0x090C (P0102/P0103) is set (8:3256-8:3267);
  R7C bit 2 = a TP fault word 0x090E/0x0910/0x0912 (P1120/P0122/P0123) is set (8:47BD-8:47D5); R68 bit 4 = MAF A/D
  out of range (0:3371-0:3386).
- RPM: R77 (0x0176), written 8:4C88, RPM x 4 (INFERENCE, as in A9L; 2880 = 720 rpm idle breakpoints fit).
- Load: 0x1314 = air per event / 1:3004 (8:2EC9, 8:5952), 32768 = 1.0 (INFERENCE, as A9L).
- Crank flag: R5F bit 7, set when RPM x 4 < 1:4838 = 1200 (300 rpm) at 8:28DD-8:28E3, cleared above the run RPM
  (8:28B0-8:28CB) (FACT). Rc8 is cleared while it is set (0:7113) and is a timer (INFERENCE: time since start).
- Vehicle speed: 0x1019 = high byte of the filtered word 0x1018 (8:3CDC-8:3CEC) in the speed routine reset at
  8:3C41 (INFERENCE from the P0500 code nearby).
- Gates read from the calibration (FACT): 1:3E1C = 01, 1:36F4 = 02, 1:36F0 = 01, 1:36F1 = 00, 1:373D = 00,
  1:263C = 00, 1:273A = 00, 1:2602 = 01, 1:3717 = 02, 1:4D32 = 00.

GUFB names are used only where the RUTH code path has the same structure as the A9L entry cited (GUFB ledger
`research/09-calibrations/GUFB/ledger.toml`); the entry says "Same role as GUFB ..." in its note.


## A. Task 14 (8:2BA2): MAF, air charge, TP air

### A1

MAF transfer. 8:3294 reads the A/D word into R46/R47 (8:32BF-8:32D4, also stored 0x0376) and looks up 1:22A8 -> 0x1312. The interrupt code keeps a pointer into the same pairs (0x131C, reset to Rf0+248 = 1:22A8 at 8:248B-8:24AB) and walks it at 0:3320-0:3369, then integrates 0x1312 x elapsed time into R93 (0:33A8-0:33BB). P1101 is raised at 8:322A. MAF out of range sets R68 bit 4 at 0:3371-0:3386 (A/D < 1:7832 = 4800, or above 1:7830 below 1:783A rpm x 4).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:22A8 | fn `maf` | 8:32d8 | MAF signal = 0x0046 = the word read from the A/D at 8:32BF-8:32D4 (also stored 0x0376); the same word feeds the interrupt-level walk of this curve at 0:331C | Output 0x1312 (8:32DF). The interrupt code walks the same pairs from a cached pointer (0:3320-0:3369, pointer reset to Rf0+248 = 1:22A8 at 8:248B-8:24AB) and integrates 0x1312 x elapsed time into R93 (0:33A8-0:33BB), the MAF air charge. Y unit not traced (raw air-flow counts). |

### A2

TP air (8:2ECF). Column fn 1:244E(RPM) -> R30, row fn 1:242E(TP above closed) -> R32. Table 1:41CA (Rf8+2E6) if bit 3 of 0x1140 is set, else 1:249A (Rf2+152) (8:2EED-8:2EFE). Cell -> 0x0358; row 9 (8:2F10 ldw R36,0x900) -> 0x0359. TP air 0x0258 = cell x 256 - cell(1:24FE) x 0x133C / 10 x 64 - fn 1:315A(0x1454) x signed cell(1:4166), clamped at 0 (8:2F08-8:2F87). 0x025A/0x0260 filter and clip it (8:2FD3-8:3004).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:242E | fn `tpair_tp_scale` | 8:2edd | TP above closed = 0x017A (R7B word) = R79 - R7D clamped at 0 | Row index of 1:249A, 1:41CA, 1:24FE and 1:4166 (R32, 8:2EE7). |
| 1:244E | fn `tpair_rpm_scale` | 8:2ed0 | RPM = 0x0176 (R77 word) | Column index of 1:249A, 1:41CA, 1:24FE and 1:4166 (R30, 8:2ED7). |
| 1:249A | table `tp_air` | 8:2f01 | rows fn 1:242E, cols fn 1:244E | Cell (high byte) -> 0x0358 and x 256 into the TP air 0x0258 (8:2F01-8:2F87), less 1:24FE and 1:4166 terms; filtered into 0x0260. 0x0260 x temperature terms -> 0x0352, which replaces the MAF air in 0x019A when R58 bit 1 is set (MAF out of range R68 bit 4 at 0:3386, MAF circuit fault R7C bit 3 (P0102/P0103 words 0x090A/0x090C, 8:3256-8:3267), R61 bit 0 or R61 bit 2; 8:3094-8:30A5, 0:3570-0:3595). Row 9 is read again (8:2F0D-8:2F1D) into 0x0359, the full-throttle value. Chosen when bit 3 of 0x1140 is clear (8:2EED-8:2EFE). Same role as GUFB table.maf_fail_air (failed-MAF air charge, TP x RPM). |
| 1:24FE | table `tp_air_sub` | 8:2f34 | rows fn 1:242E, cols fn 1:244E | Cell x byte 0x133C / 10, x 64, subtracted from the TP air (8:2F26-8:2F4E). 0x133C is a filtered value written 0:7368-0:737C. Role of 0x133C not traced. |
| 1:315A | fn `tpair_corr_weight` | 8:2f51 | 0x1454, written only at 8:E796 when 1:4D32 is non-zero (it is 00 here) | Signed product with the cell of 1:4166 is subtracted from the TP air (8:2F51-8:2F76). Input 0x1454 is written only when 1:4D32 is non-zero (00 in RUTH), so the input stays at its start value. |
| 1:4166 | table `tp_air_corr` | 8:2f69 | rows fn 1:242E, cols fn 1:244E | Signed cell x Y of 1:315A (signed multiply) subtracted from the TP air, result clamped at 0 (8:2F58-8:2F87). |
| 1:41CA | table `tp_air_alt` | 8:2f01 | rows fn 1:242E, cols fn 1:244E | Chosen instead of 1:249A when bit 3 of 0x1140 is set (8:2EED-8:2EFE). 0x1140 is written by the code around the P1512-P1538 intake-runner monitor (8:EA71-8:F02C), so the selector reads as the runner state (INFERENCE). Use as 1:249A. |

### A3

Bypass air. fn 1:247E(0x0172) column, fn 1:246A(0x0264) row, table 1:2562 (11 columns) -> 0x025E; 0x025C = cell << 7 / (cylinders x RPM / 8 x 1:3004) (8:2F8B-8:2FCF).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:246A | fn `f_246a` | 8:2f95 | TP air relative to full throttle = 0x0264 = 0x0260 / (row-9 cell of the TP air table) | Row index of 1:2562. |
| 1:247E | fn `f_247e` | 8:2f8b | Idle-air valve duty = 0x0172 (R73 word): the idle-air output written 8:6F70 (and 8:66CE-8:6713 while cranking) | Column index of 1:2562. |
| 1:2562 | table `t_2562` | 8:2fa7 | rows fn 1:246A, cols fn 1:247E | Cell -> 0x025E (8:2FA7-8:2FAC); 0x025C = cell << 7 / (cylinders x RPM / 8 x 1:3004) (8:2FB0-8:2FCF). Consumers of 0x025C/0x025E not traced. Column input is the idle-air output R73. |

### A4

Fallback air selection. 0:3569-0:3595 writes 0x019A (then 0x0198 at 8:2D6A-8:2D6D, the input of the air-per-event calculation 8:2E9F): 0x0354 while the crank flag R5F bit 7 is set; else 0x0352 when R58 bit 1 is set; else 0x0302 or R8B by cal switches 1:3E46/1:31BE; else the MAF value R87. R58 bit 1 = R68 bit 4 (MAF out of range) or R7C bit 3 or R61 bit 2 or R61 bit 0 (8:3094-8:30A5). 0x0352 = 0x0350 x 1:3004 x 0x0260 (8:30AF-8:30DC), or fn 1:317E(RPM) when R7C bit 2 is set (8:30AC, 8:30C9).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:317E | fn `maf_tp_fail_air` | 8:30c9 | RPM = 0x0176 (R77 word) | Written to 0x0352 when R7C bit 2 is set (8:30AC, 8:30C9); otherwise 0x0352 = TP air x temperature terms. 0x0352 replaces the MAF air charge in 0x019A when R58 bit 1 is set (0:3570-0:3595). R7C bit 2 is set when a TP fault word 0x090E/0x0910/0x0912 (P1120/P0122/P0123 by 1:79E8-1:79EC) is set (8:47BD-8:47D5, FACT). Same role as GUFB function.maf_tp_fail_air. |
| 1:3E1E | fn `tpair_tp_threshold` | 8:3057 | RPM = 0x0176 (R77 word) | Sets R61 bit 0 (use the TP air) when TP above closed (0x017A) reaches Y, with hysteresis 1:317C (8:3057-8:3074). Y is 65535 at every RPM here, so the TP path is never chosen this way. R61 bit 0 feeds R58 bit 1 at 8:3094-8:30A5. |

### A5

0x1316 and 0x1342. 8:3005: 0x0264 = 0x0260 / 0x0359 (relative TP air). 0x1316 = load, because 1:3E1C = 01 takes the first branch (8:3025-8:302A); the fn 1:2ACC branch is not used for 0x1316 here. 8:6DA3: 0x1342 = load / fn 1:2ACC(RPM).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2ACC | fn `air_rpm_ref` | 8:303a,8:6da3 | RPM = 0x0176 (R77 word) | Divides load: 0x1342 = load / Y (8:6DA3-8:6DBD, idle-air code); and 0x1316 = load x 0x7799 / (Y x 0x089A) at 8:3036-8:304D, a path that 1:3E1C = 01 skips (0x1316 = load). |

### A6

Temperature terms of the TP air. 8:2BCF: crank air 0x0354 = fn 1:3068(ECT) x 0x089A / 0x7780 x 1:3004, latched by R6C bit 0. fn 1:304E(ACT) column, fn 1:304E(ECT) row, 1:3098 (8 columns, 4.4 indexes via 8:2802) -> R2A; x 0x089B; x fn 1:3080(ACT) / 0x7780 -> 0x0350.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:304E | fn `tpair_temp_scale` | 8:2c08,8:2c12 | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | Called twice: ACT (Rc6) gives the column and ECT (Rc5) the row of 1:3098 (8:2C08-8:2C19). |
| 1:3068 | fn `crank_air_ect` | 8:2be7 | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | 0x0354 = Y x 0x089A / 0x7780 x 1:3004 (8:2BE4-8:2C01), latched once (R6C bit 0) until the timer 0x16C6 passes 0x333. 0x0354 is the air charge in 0x019A while the crank flag R5F bit 7 is set (0:3569-0:356D). Input is ECT sign-extended to a word. |
| 1:3080 | fn `tpair_act_mult` | 8:2c35 | ACT = Rc6 (signed byte): written by the P0112/P0113 path 8:35C4-8:36E5 (fault words 0x0900/0x0902 = P0112/P0113 by 1:79DA); = 1:20C6(A/D) / 16 | 0x0350 = cell(1:3098) x 0x089B x Y / 0x7780 (8:2C27-8:2C48); 0x0352 = 0x0350 x 1:3004 x 0x0260 normalised (8:30A8-8:30DC). |
| 1:3098 | table `tpair_temp_table` | 8:2c24 | rows fn 1:304E, cols fn 1:304E | 4.4 indexes (8:2802). Cell x 0x089B x Y(1:3080) / 0x7780 -> 0x0350, which scales the TP air into 0x0352 (8:2C27-8:2C48, 8:30A8-8:30DC). |

### A7

8:2CA0-8:2CEF: fn 1:3006(RPM) column, fn 1:302E(0x1474) row; 1:3108 -> 0x1513 and R24; 1:30D8 x fn 1:305C(0x089B) >> 5 -> 0x0340. fn 1:302E is flat 0, so only row 0 of the two tables is ever read; the row count is not fixed by this calibration (spacing allows 6).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:3006 | fn `f_3006` | 8:2ca0 | RPM = 0x0176 (R77 word) | Column index of 1:3108 and 1:30D8 (8:2CA0-8:2CDA). |
| 1:302E | fn `f_302e` | 8:2cad | 0x1474 = copy of 0x1454 (8:2C7D-8:2C81) | Flat 0 in this calibration, so only row 0 of 1:3108 and 1:30D8 is read. |
| 1:305C | fn `f_305c` | 8:2cdd | TP-air ratio = 0x089B | 0x0340 = Y x cell(1:30D8) >> 5 (8:2CDD-8:2CEB). Consumer of 0x0340 not traced. |
| 1:30D8 | table `t_30d8` | 8:2cda | rows index, cols fn 1:3006 | Cell x Y(1:305C) >> 5 -> 0x0340 (8:2CCC-8:2CEB). Row normaliser 1:302E is flat 0 here, so only row 0 is read. Consumer of 0x0340 not traced. |
| 1:3108 | table `t_3108` | 8:2cc2 | rows index, cols fn 1:3006 | Cell -> 0x1513 and R24 (8:2CC2-8:2CC9). Row normaliser 1:302E is flat 0 here, so only row 0 is read. Consumers of 0x1513 not traced. |

### A8

TP-air learning (8:3311-8:33F6): with RPM, TP above closed and load in the 1:2390-1:2396 windows and the timer 0x1790 > 1:238A, 0x0256 = load x 0x77AE / (fn 1:2410(ACT) x 0x0260) (high byte); 8:32E5 filters it into 0x089A with factor 1:2386, clamped to 1:2384..1:2382. 0x089A/0x089B is therefore the learned ratio of MAF load to TP air.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2410 | fn `act_density` | 8:2d11,8:338f | ACT = Rc6 (signed byte): written by the P0112/P0113 path 8:35C4-8:36E5 (fault words 0x0900/0x0902 = P0112/P0113 by 1:79DA); = 1:20C6(A/D) / 16 | Divisor in the TP-air learning (0x0256 = load x 0x77AE / (Y x 0x0260), 8:338C-8:33AA) and in 0x139B (8:2D0E-8:2D32). Y falls from 37837 at -20 to 29020 at 127 (and above). |

### A9

8:2D72: 0x0356 = 0x200 + fn 1:3138(ACT) + fn 1:3144(ECT), signed bytes.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:3138 | fn `f_3138` | 8:2d73 | ACT = Rc6 (signed byte): written by the P0112/P0113 path 8:35C4-8:36E5 (fault words 0x0900/0x0902 = P0112/P0113 by 1:79DA); = 1:20C6(A/D) / 16 | 0x0356 = 0x200 + Y(ACT) + Y(1:3144, ECT) (8:2D72-8:2D8D). Consumer of 0x0356 not traced. |
| 1:3144 | fn `f_3144` | 8:2d7d | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | Added with 1:3138 into 0x0356 (8:2D7D-8:2D8D); flat 0 here. |

### A10

TP processing 8:45B6-8:478B: when the TP fault flags (0x090E/0x0910/0x0912) set R74 bit 3 and R7C bit 2 is set, R79 = TP closed + fn 1:38A2(air per event 0x0170) (8:4673-8:4698).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:38A2 | fn `tp_from_air` | 8:4689 | Air per intake event = 0x0170 (R71 word) | When R7C bit 2 (TP circuit fault, 8:47BD-8:47D5) is set: R79 (processed TP) = TP closed + Y (8:4673-8:4698). |


## B. Tasks 28 and 6: HEGO limit cycle (8:53A3-8:58D9, 0:663D) and the closed-loop test (task 27, 8:4F02)

### B1

Normalisers for the HEGO tables (8:5744): RBD = fn 1:2B44(RPM), RBF = fn 1:21E8(load); 8:575B reads a 4-column table at RBD x RBF.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:21E8 | fn `hego_load_scale` | 8:5006,8:5237,8:574f | Load = 0x1314 | Written to RBF (0x01BE) at 8:574F-8:5756 (rows of 1:2B70, 1:2B90, 1:2E9C, 1:2EEC) and used for the rows of 1:2F3C (8:5006, 8:5237). Same role as GUFB function.load_scale for the HEGO tables. |
| 1:2B44 | fn `hego_rpm_scale` | 8:5745 | RPM = 0x0176 (R77 word) | Written to RBD (0x01BC) at 8:5745-8:574C; columns of 1:2B70 and 1:2B90 through 8:575B. Same role as GUFB function.hego_rpm_scale. |

### B2

Delay and amplitude (8:5839, 8:57E0). Delay cell R28 (1:2B70, or 1:2FAC when bit 7 of 0x1577 is set) x fn 1:2290(0x1152) >> 6; 0x10D0 = R28 x 0xF000 / RPM x 4; 0x10D2 = 0x10D0 x 1:27AB >> 7; 0x10CC = R28 x cylinders x 32; 0x10CE = 0x10CC x 1:27AB >> 7. Amplitude 0x14A2 per bank = max(table 1:2B90 or 1:37F3, 16 x |bias| / 1:4916), limited to 1:48F0. This is the A9L design (GUFB table.hego_delay, table.hego_amplitude).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2290 | fn `hego_delay_mult2` | 8:586e | 0x1152 (signed word), writer not traced | R28 = delay cell x Y >> 6 (8:586E-8:5880); flat 64 (x 1.0) here. |
| 1:2B70 | table `hego_delay` | 0:6648,8:5869 | rows fn 1:21E8, cols fn 1:2B44 | R28 = cell x Y(1:2290)/64; 0x10D0 = R28 x 0xF000 / RPM x 4 (the ramp divisor, 8:5883-8:5890) and 0x10CC = R28 x cylinders x 32 (the expected switch time, 8:58AE-8:58C0), as A9L Enpip and ramp divisor. Read also by task 6 at 0:6648 (0:663D-0:6699). When bit 7 of 0x1577 is set, 1:2FAC is used instead. Same role as GUFB table.hego_delay. |
| 1:2B90 | table `hego_amplitude` | 8:57f7 | rows fn 1:21E8, cols fn 1:2B44 | Cell is the amplitude R42 (8:57F2-8:57F9) when the byte 0x0286 is 0 or negative or 1:37F2 is 0; otherwise the constant 1:37F3 (21) is used (8:57E0-8:57F0); 0x14A2 = max(amplitude, 16 x /bias/ / 1:4916) limited to 1:48F0 (8:57FC-8:5833). The ramp and jumpback scale with it (8:5508-8:56BB). Same role as GUFB table.hego_amplitude. |

### B3

Bias (8:576A-8:57DF): column fn 1:2E74(RPM), row RBF; signed tables 1:2E9C (bank 1) and 1:2EEC (bank 2) x fn 1:2B64(vehicle speed) >> 7 + 0x08C2/0x08C4 -> 0x1498/0x149A, limited to 1:4926..1:4928. Skipped when bit 7 of 0x1577 is set (8:5794-8:5798). Two banks run because 1:3717 = 2 (8:53B2-8:53DB).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2B64 | fn `hego_bias_vss` | 8:5774 | Vehicle speed = 0x1019 | Bias = (signed cell x Y) >> 7 + 0x08C2/0x08C4 (8:5774-8:57B1). |
| 1:2E74 | fn `hego_bias_rpm_scale` | 8:4ffc,8:522d,8:576a | RPM = 0x0176 (R77 word) | Columns of 1:2E9C and 1:2EEC (R26, 8:576A-8:5771) and of 1:2F3C (8:4FFC, 8:522D). |
| 1:2E9C | table `hego_bias_b1` | 8:5785 | rows fn 1:21E8, cols fn 1:2E74 | Signed cell x Y(1:2B64) >> 7 + 0x08C2 -> 0x1498, limited to 1:4926/1:4928 (8:5792-8:57DA, R2A = 0). Its magnitude sets the input of the ramp and jump multipliers; its sign picks the jump multiplier (8:5420-8:5459). Same role as GUFB table.hego_bias; scale not traced here (A9L: 1/2048 λ). |
| 1:2EEC | table `hego_bias_b2` | 8:578f | rows fn 1:21E8, cols fn 1:2E74 | As 1:2E9C for the second bank: R2A = 2, adder 0x08C4, output 0x149A (8:5787-8:578F). The two-bank loop runs because 1:3717 = 2 (8:53B2). |

### B4

Limit cycle per bank (8:5420): R2C = 32 x |bias| / amplitude; jump path 8:5508 (when the HEGO switched) with fn 1:224A or 1:2258 and the delay multiplier fn 1:20B0 into 0x1236; ramp path 8:55E9 with fn 1:2240. Lambse words 0x120C/0x120E (reset to 0x8000, read as 1.0, at 8:53FE-8:540C), limited by 0x06AC/0x06B0 (8:5729). Task 6 (0:663D) recomputes the expected delay with 1:2B70 and 1:20B0.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:20B0 | fn `hego_delay_mult` | 0:667e,8:55ce | Bias / amplitude = R2C = 32 x /bias 0x1498/ / amplitude 0x14A2 (8:5422-8:5442 | 0x1236 (per bank) = high byte of 0x10CC x Y >> 4 after a plain jump; after the bias-side jump the multiplier is skipped (8:55C6-8:55E3), as in A9L. Task 6 uses it on the same input at 0:667E. Same role as GUFB function.hego_delay_mult. |
| 1:2240 | fn `hego_ramp_mult` | 8:564d | Bias / amplitude = R2C = 32 x /bias 0x1498/ / amplitude 0x14A2 (8:5422-8:5442 | Ramp path 8:55E9-8:56BB: Y multiplies the ramp term. Same role as GUFB function.hego_ramp_mult; Y scale taken from A9L (INFERENCE). |
| 1:224A | fn `hego_jump_mult` | 8:5596 | Bias / amplitude = R2C = 32 x /bias 0x1498/ / amplitude 0x14A2 (8:5422-8:5442 | Switch path 8:5508: used when the bias sign does not match the HEGO state byte 0x156E (8:5570-8:5596), with the jump base 16 x amplitude. Same role as GUFB function.hego_jump_mult. |
| 1:2258 | fn `hego_jump_mult_bias` | 8:558a | Bias / amplitude = R2C = 32 x /bias 0x1498/ / amplitude 0x14A2 (8:5422-8:5442 | Switch path: used when the bias is negative and 0x156E = FF, or positive and 0x156E = 01; the jump base adds /bias/ (8:5575-8:5594). Same role as GUFB function.hego_jump_mult_bias. |

### B5

Alternate mode (bit 7 of 0x1577): delay from 1:2FAC (fn 1:2F9C RPM, fn 1:2F8C load, 2 x 2) and the bias from 8:CF5A: signed 2 x 2 table 1:2FF8 (fn 1:2FE8, fn 1:2FD8) plus a +/- modulation fn 1:2FB0(0x1598) x R28 >> 6, into 0x159A/0x159C and 0x14B2. What sets 0x1577 bit 7 is not traced.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2F8C | fn `f_2f8c` | 8:584a | Load = 0x1314 | Rows of 1:2FAC (8:584A-8:5851). |
| 1:2F9C | fn `f_2f9c` | 8:5840 | RPM = 0x0176 (R77 word) | Columns of 1:2FAC (8:5840-8:5847). |
| 1:2FAC | table `hego_delay_alt` | 8:585c | rows fn 1:2F8C, cols fn 1:2F9C | Used in place of 1:2B70 when bit 7 of 0x1577 is set (8:5839-8:5862). What sets 0x1577 bit 7 is not traced. |
| 1:2FB0 | fn `f_2fb0` | 8:cfe5 | 0x1598, the stepped value written 8:CFB6 | Y x R28 >> 6 is the +/- modulation around the alternate bias (8:CFE5-8:CFFF). |
| 1:2FD8 | fn `f_2fd8` | 8:cfcd | Load = 0x1314 | Rows of 1:2FF8 (8:CFCD). |
| 1:2FE8 | fn `f_2fe8` | 8:cfc3 | RPM = 0x0176 (R77 word) | Columns of 1:2FF8 (8:CFC3). |
| 1:2FF8 | table `hego_bias_alt` | 8:cfdf | rows fn 1:2FD8, cols fn 1:2FE8 | Signed cell -> R44; 0x159A/0x159C = (+/- (Y(1:2FB0) x R28 >> 6) + R44) x 2, limited to 1:48F4/1:48F6, and R44 -> 0x14B2 (8:CFC0-8:D03C), when bit 7 of 0x1577 is set. While that bit is set the normal bias tables are skipped (8:5794-8:5798). |

### B6

Task 27 (8:4F02): 0x149C/0x149E filter RA7/RAF (0x01A6/0x01AE) with 1:4914; 0:60B5-0:60CF sets RA7 = 0 when 1:273A = 0 (it is 00); RAF is still converted from RAD at 0:60D4-0:60F2, which needs 1:273A != 3 and bit 1 of the group count 1:3717 = 02, so RAF is live here. 1:273A = 00 also forces the downstream HO2S tests P1137/P1138/P1157/P1158 clear (README, Conflicts and open points). In the RPM/load/ECT/speed window (1:48FC.., 1:48F8.., 1:48ED..), 0x149C - cell(1:2F3C) >> 6 -> fn 1:2E58 -> 0x14AE, or -> fn 1:2E3C at 8:5260. Purpose not traced.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2E3C | fn `f_2e3c` | 8:5260 | R42 = 0x149C - cell(1:2F3C) >> 6 (signed, saturated) | Y x 0x0266 / 2 / 60 (8:5260-8:527C). Flat 0 here. |
| 1:2E58 | fn `f_2e58` | 8:502f | R42 = 0x149C - cell(1:2F3C) >> 6 (signed, saturated) | Y -> 0x14AE (per bank) (8:502F-8:5036). Flat 0 here. |
| 1:2F3C | table `t_2f3c` | 8:5018,8:5249 | rows fn 1:21E8, cols fn 1:2E74 | Cell >> 6 is subtracted from the filtered word 0x149C (bank index R28) and the difference goes to 1:2E58 (8:4FFC-8:502F) or 1:2E3C (8:522D-8:5260). 0x149C filters R A7 (0x01A6), which 0:60B5-0:60CF holds at 0 when 1:273A = 0 (as here). Role of the test not traced. |


## C. Task 46 (8:58DA): surface fuel and transient fuel

### C1

Base surface fuel (8:5AC5): RBD = fn 1:27B8(ECT) << 4, RBF = fn 1:27C4(load); cell(1:2840) x 1:27AF x cell(1:29D0) x fn 1:2828(RPM) -> R24:R26. 8:5928: load 0x1314 = 0x019A / 1:3004; while R58 bit 3 is clear the puddle 0x1204/0x1206 and the target 0x13B2/0x13B4 are set from it (8:5959-8:5987).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:27B8 | fn `tf_ect_scale` | 8:5ac5 | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | Y << 4 -> RBD (0x01BC) (8:5AC5-8:5ACF): columns of 1:2840, 1:2890, 1:28E0, 1:2930, 1:2980. Same role as GUFB function.ect_fuel_scale. |
| 1:27C4 | fn `tf_load_scale` | 8:5ad2 | Load = 0x1314 | -> RBF (0x01BE) (8:5AD2-8:5AD9): rows of 1:2840, 1:2890, 1:28E0. |
| 1:2840 | table `tf_surface_fuel` | 8:5aea | rows fn 1:27C4, cols fn 1:27B8 | Cell x 1:27AF x multipliers of 1:29D0 and 1:2828 -> R24:R26 (8:5AEA-8:5B3D), stored as the equilibrium puddle 0x13B2/0x13B4 (8:5A1E-8:5A22). The interrupt code moves the puddle 0x1204/0x1206 toward it at a rate set by 1:2890/1:28E0 and adds the rate x 1:2930/1:2980 to the fuel (0:35F7-0:3711), as A9L Aisf. Same role as GUFB table.tf_surface_fuel. |

### C2

Multipliers: 1:29D0 (columns fn 1:21BE(Rc8) << 4, rows fn 1:27E4(0x06B6) << 4); 0x06B6 is 1:34C4 or 1:34C2 (9:7673-9:7687).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:21BE | fn `tf_time_scale` | 8:5a91,8:5afb | Time since start = Rc8 (byte timer) | Y << 4: rows of 1:2930 and 1:2980 (8:5A91-8:5A9B) and columns of 1:29D0 (8:5AFB-8:5B05). |
| 1:27E4 | fn `tf_row_6b6` | 8:5b08 | 0x06B6 = 1:34C4, or 1:34C2 when 0x034F = 1 (9:7673-9:7687) | Y << 4: rows of 1:29D0 (8:5B08-8:5B12). Its input is one of two calibration words, so one row position is used at a time. |
| 1:2828 | fn `tf_rpm_mult` | 8:5b2a | RPM = 0x0176 (R77 word) | R24:R26 = product x Y (8:5B2A-8:5B3D); flat 16384 here. |
| 1:29D0 | table `tf_surface_mult` | 8:5b1d | rows fn 1:27E4, cols fn 1:21BE | Cell multiplies the surface-fuel cell (8:5B1D-8:5B27). |

### C3

Transient fuel (8:59EE and interrupt 0:35F7-0:3711, enabled by R61 bit 5 at 8:59E9): 0x13C2 = fn 1:2800(ECT) x R28; target += (change in 0x019A) x 0x13C2. When target >= puddle: divisor 0x13C6 = cell(1:2890) x 1:27AE / 4, gain 0x13BE = cell(1:2930) x period ([Ree+8] x R67); else 0x13C8/0x13C0 from 1:28E0 and 1:2980. Rate = (target - puddle) x 256 / divisor -> 0x02CC; fuel adder 0x033A/0x033C = rate x gain when above 1:2A00; puddle += rate x period. Same structure as A9L Aisf/Eftr (GUFB table.tf_surface_fuel, table.tf_time_constant, scalars Meftra/Meftrd).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2800 | fn `tf_air_gain` | 8:5a42 | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | 0x13C2 = Y x R28 (8:5A3F-8:5A4C). The interrupt code adds (change in air 0x019A) x 0x13C2 to the equilibrium puddle (0:35FD-0:3637). Input is ECT sign-extended. |
| 1:2890 | table `tf_tc_fill` | 8:5a6e | rows fn 1:27C4, cols fn 1:27B8 | Cell x 1:27AE >> 2 -> 0x13C6 (8:5A64-8:5A70, 8:5A79-8:5A8E), the divisor of the puddle rate when the equilibrium is at or above the puddle (0:3642-0:3673). Same role as GUFB table.tf_time_constant. |
| 1:28E0 | table `tf_tc_empty` | 8:5a5a | rows fn 1:27C4, cols fn 1:27B8 | As 1:2890, into 0x13C8, used when the equilibrium is below the puddle (8:5A50-8:5A5C, 0:3642-0:3656). |
| 1:2930 | table `tf_gain_fill` | 8:5aa7 | rows fn 1:21BE, cols fn 1:27B8 | Cell x period term ([Ree+8] x R67) -> 0x13BE (8:5A79-8:5AC4); 0x13BE multiplies the puddle rate into the fuel adder 0x033A/0x033C (0:3660-0:36D0), as A9L Meftra. |
| 1:2980 | table `tf_gain_empty` | 8:5aa7 | rows fn 1:21BE, cols fn 1:27B8 | As 1:2930, into 0x13C0 (8:5A50-8:5A60), used when the equilibrium is below the puddle, as A9L Meftrd. |

### C4

9:80AB (task 46 tail): fn 1:2AE8(ECT) -> R46; 1:2602 = 01 sends the code to 9:80D9-9:80ED, so fn 1:2BCC and table 1:2BE4 (columns 0x1344 >> 4) are not reached.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2AE8 | fn `f_2ae8` | 9:80ac | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | Y -> R46 (9:80AC-9:80B5); flat 0. Consumer 9:806D/9:81F7 not traced. |
| 1:2BCC | fn `f_2bcc` | 9:80ef | Load = 0x1314 | Low byte as a 4.4 row (9:80EF-9:80F8). Reached only when 1:2602 = 0; it is 01 here. |
| 1:2BE4 | table `t_2be4` | 9:810a | rows fn 1:2BCC, cols index | 4.4 indexes: column = 0x1344 >> 4, row = low byte of 1:2BCC(load) (9:80EF-9:810A); cell -> R42 -> 9:81F7. The path needs 1:2602 = 0; it is 01, so 9:80D9-9:80ED runs instead. Role not traced. |


## D. Idle air (task 77 8:6674-8:6F74 and bank-0 idle code 0:7E7E-0:92D4)

### D1

Desired idle RPM adders (0:8139, called from task 77): R44 = fn 1:2262(ECT) or fn 1:2272(ECT) by R72 bit 2, + fn 1:2282(ACT), + fn 1:4158(0x17DC) when R68 bit 2, + fn 1:4B82(0x17E2), limited to 1:48CA = 63; start adders fn 1:3A20(ECT at start 0x02DF) and fn 1:3A2E(ACT) while Rc8 is below the start limits. Same layout as A9L idle_rpm_* (GUFB).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2262 | fn `idle_rpm_ect` | 0:81aa | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | Summed with 1:2282 (ACT), 1:4158 and 1:4B82 into R44, limited to 1:48CA = 63 (0:81AA-0:8207). Used when R72 bit 2 is clear; 1:2272 otherwise. Same role as GUFB function.idle_rpm_ect; Y scale not traced. |
| 1:2272 | fn `idle_rpm_ect_b` | 0:81c0 | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | Replaces 1:2262 when R72 bit 2 is set (0:81B3-0:81C9). R72 bit 2 is set from the counter word 0x08A4 at 8:BA83-8:BA9F (role not traced). |
| 1:2282 | fn `idle_rpm_act` | 0:81cc | ACT = Rc6 (signed byte): written by the P0112/P0113 path 8:35C4-8:36E5 (fault words 0x0900/0x0902 = P0112/P0113 by 1:79DA); = 1:20C6(A/D) / 16 | Added to the ECT adder (0:81CC-0:81D5); flat 0 here. Same role as GUFB function.idle_rpm_act. |
| 1:39BA | fn `f_39ba` | 0:822a | 0x122C (signed byte, writer not traced) | Compared with the timer 0x1786; when the timer exceeds Y the start adder 1:3A20 is skipped and R57 bit 1 set (0:8226-0:8261). |
| 1:3A20 | fn `idle_rpm_start` | 0:8250 | ECT at start = 0x02DF (signed byte) | Added to R44 while the start conditions hold (0:820C-0:8259). Same role as GUFB function.idle_rpm_start. |
| 1:3A2E | fn `f_3a2e` | 0:8275 | ACT = Rc6 (signed byte): written by the P0112/P0113 path 8:35C4-8:36E5 (fault words 0x0900/0x0902 = P0112/P0113 by 1:79DA); = 1:20C6(A/D) / 16 | Added while Rc8 (time since start) < 1:37C6 (0:826B-0:827E); flat 0. |
| 1:4158 | fn `f_4158` | 0:81dd | 0x17DC (byte, writer not traced) | Added when R68 bit 2 is set (0:81DA-0:81F3). |
| 1:4B82 | fn `f_4b82` | 0:81f6 | 0x17E2 (byte, loaded from 1:5204 at 0:8191-0:819C) | Added to R44 before the limit 1:48CA (0:81F6-0:8207). |

### D2

Idle air vs desired RPM (0:7E7E): R40 = 0x118C; fn 1:3A3C (neutral) or 1:39D6 (drive, when 1:36F4 > 3 and R56 bit 6); x cell of 1:3A96 (or 1:3A6C in drive) at columns fn 1:3A12(ECT) << 4 and rows fn 1:39FE(0x17DE), >> 6. 1:36F4 = 02 (manual, per the engine stage) selects the neutral curve and 1:3A96.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:39D6 | fn `isc_air_drive` | 0:7e9a | Desired idle RPM = R40 = 0x118C; 8:67F4-8:67FB subtracts 0x118C / 4 from RPM x 4 | Used when 1:36F4 > 3 and R56 bit 6 is set (0:7E8A-0:7E9A). With 1:36F4 = 02 (RUTH) the neutral curve is always used. Same role as GUFB function.isc_air_drive. |
| 1:3A3C | fn `isc_air_neutral` | 0:7e8f | Desired idle RPM = R40 = 0x118C; 8:67F4-8:67FB subtracts 0x118C / 4 from RPM x 4 | Used when the transmission type 1:36F4 is 3 or less or R56 bit 6 is clear (0:7E7E-0:7EA3); Y x cell of 1:3A6C/1:3A96 >> 6 follows (0:7EE0-0:7EF3). Same role as GUFB function.isc_air_neutral. |
| 1:3A6C | table `isc_multiplier_drive` | 0:7ee0 | rows fn 1:39FE, cols fn 1:3A12 | Selected (0:7EC8-0:7EE0) when 1:36F4 > 3 and R56 bit 6 is set; never here (1:36F4 = 02). Cell x idle air >> 6 (0:7EE5-0:7EF3). Rows from 1:39FE of timer 0x17DE, columns 1:3A12(ECT) << 4 (both normalisers outside this batch). Same role as GUFB table.isc_multiplier. |
| 1:3A96 | table `isc_multiplier` | 0:7ee0 | rows fn 1:39FE, cols fn 1:3A12 | Selected at 0:7ED4 when 1:36F4 is 3 or less or R56 bit 6 is clear, so it is the table used here (1:36F4 = 02). Cell x idle air >> 6 (0:7EE5-0:7EF3). Rows from 1:39FE of timer 0x17DE, columns 1:3A12(ECT) << 4 (both normalisers outside this batch). Same role as GUFB table.isc_multiplier. |
| 1:4B76 | fn `f_4b76` | 0:7f34 | Vehicle speed = 0x1019 | R30 = R30 x Y >> 7 when 1:239B is non-zero and the byte 0x12CB is 6 or 8 (0:7F20-0:7F48); 1:239B = 00 here. |

### D3

0:7F89: 0x109A = fn 1:3AF4(RPM) x fn 1:3B0C(0x174E) >> 11 + fn 1:3B1C(ACT) x fn 1:3B34(0x174E) >> 11 (1:373D = 0 selects the ACT pair over fn 1:3AC0/1:3ADC).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:3AC0 | fn `f_3ac0` | 0:7fc3,0:8004 | 0x1320 (byte written 8:3589) | Used only when 1:373D is non-zero (0:7FB9, 0:7FFA); it is 00 here, so 1:3B1C is used. |
| 1:3ADC | fn `f_3adc` | 0:7fcf | R42 = 0x174E | Used only with 1:3AC0 (1:373D non-zero); flat 0. |
| 1:3AF4 | fn `f_3af4` | 0:7f97 | RPM = 0x0176 (R77 word) | 0x109A = Y x Y(1:3B0C, timer 0x174E) >> 11 + temperature term (0:7F97-0:801E), when R64 bit 6 is set. |
| 1:3B0C | fn `f_3b0c` | 0:7fa7 | 0x174E (byte timer) | Multiplies 1:3AF4 (0:7FA3-0:7FB3). |
| 1:3B1C | fn `f_3b1c` | 0:7fdd,0:8012 | ACT = Rc6 (signed byte): written by the P0112/P0113 path 8:35C4-8:36E5 (fault words 0x0900/0x0902 = P0112/P0113 by 1:79DA); = 1:20C6(A/D) / 16 | Input ACT sign-extended; x Y(1:3B34) >> 11 added into 0x109A (0:7FDA-0:801E). |
| 1:3B34 | fn `f_3b34` | 0:7fe9 | R42 = 0x174E | Multiplies 1:3B1C (0:7FE9-0:7FF5). |

### D4

Power steering (0:8024, 8:42A4): 1:36F0 = 01 and 1:36F1 = 00 select the switch routine 8:445F over the pressure-sensor routine 8:42C2 (P1550 at 8:42CC); 0x1306 = fn 1:2D3C(0x16D2) + 1:37FE; fn 1:3B70 -> 0x1532; 1:3BAC and its normalisers, and fn 1:3B90, sit on the 1:36F1 paths that are off here.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2D3C | fn `f_2d3c` | 0:803a,0:80ce | 0x16D2, cleared at 8:42B9 in the power-steering code beside P1550 (8:42A4-8:445D) | 0x1306 = Y + 1:37FE (0:802F-0:804F) when R57 bit 4 is set and speed below 1:48CE; also >> 4 into 0x1532 on a path that 1:36F1 = 00 skips (0:80CE). |
| 1:3B4C | fn `f_3b4c` | 0:8098 | RPM = 0x0176 (R77 word) | Reached only when 1:36F1 is non-zero (0:808B-0:808F); it is 00. |
| 1:3B5C | fn `f_3b5c` | 0:80a4 | 0x152C (writer not traced) | Reached only when 1:36F1 is non-zero; it is 00. |
| 1:3B70 | fn `f_3b70` | 0:807e | R24/R26 compared with 0x1370 (0:806B-0:807E) | -> 0x1532 (0:807E-0:8087); flat 0. |
| 1:3B90 | fn `f_3b90` | 8:42d6 | 0x02DC (writer not traced) | -> 0x02DA (8:42D6-8:42DD) in routine 8:42C2, which runs only when 1:36F1 is non-zero (8:42A5); it is 00 here. |
| 1:3BAC | table `t_3bac` | 0:80b8 | rows fn 1:3B5C, cols fn 1:3B4C | Cell + 0x1532 (0:80B8-0:80C4), on the path that needs 1:36F1 non-zero (00 here); the same switch selects the pressure-sensor routine 8:42C2 (P1550) over the switch routine 8:445F (8:42A4-8:42B7). INFERENCE: pressure-sensor variant. |

### D5

Cranking idle duty (8:66D2-8:6716): R73 = fn 1:3A60(0x02DF) x 256 while cranking.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:3A60 | fn `isc_crank_duty` | 8:66fb | ECT at start = 0x02DF (signed byte) | R73 (idle-air output) = Y x 256 while cranking (8:66F4-8:6713). Same role as GUFB function.isc_crank_duty. |

### D6

Dashpot (8:67D6-8:6A80): R24 = RPM x 4 - 0x118C / 4; R28 = min(fn 1:38F2(R24) x fn 1:390E(speed) >> 7, 0x1FD7); with Rca bit 7: R2C = throttle-closing term + fn 1:38BE(R24), limited to R28; otherwise 0x026E decays by fn 1:38D6(0x026E). 0x026E -> 0x0272 (desired idle air, 8:6DC1-8:6DEF). Gear-indexed branches (fn 1:4B24, 1:4B50, 1:4B38) use calibration words that are 0 here.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:38BE | fn `dashpot_rpm` | 8:6a31 | RPM above desired idle = R24 = RPM x 4 - 0x118C / 4 | R2C = throttle-closing term + Y, limited by 1:38F2 (8:6A0E-8:6A44), when Rca bit 7 is set. |
| 1:38D6 | fn `dashpot_decay` | 8:6a66 | 0x026E itself (written 8:6A7C) | 0x026E = 0x026E - Y each pass, clamped at 0 (8:6A66-8:6A7C), when Rca bit 7 is clear and 0x16F0 = 0. Same role as GUFB function.dashpot_decay. |
| 1:38F2 | fn `dashpot_clip` | 8:697b | RPM above desired idle = R24 = RPM x 4 - 0x118C / 4 | R28 = Y x Y(1:390E) >> 7, limited to 0x1FD7: the upper limit of the dashpot air 0x026E (8:697B-8:6998, 8:6A3C-8:6A7C). Same role as GUFB function.dashpot_clip. |
| 1:390E | fn `dashpot_clip_vss` | 8:6985 | Vehicle speed = 0x1019 | Multiplies 1:38F2 (8:6985-8:698F). |
| 1:4B24 | fn `f_4b24` | 8:6852 | RPM above desired idle = R24 = RPM x 4 - 0x118C / 4 | -> 0x1323 via R2A (8:6852-8:6859, 8:6952); flat 0, and its gear branch needs 1:48AC.. words that are 0. |
| 1:4B38 | fn `f_4b38` | 8:69d9 | R40 = 0x1340 - R44, clamped at 0 (8:69CE-8:69D7) | Flat 0 (8:69D9-8:69FD). |
| 1:4B50 | fn `f_4b50` | 8:6903,8:6931 | 0x118F (byte, writer not traced) | -> 0x1323 (8:6903-8:6943); flat 0. |

### D7

Idle valve (8:6DC1-8:6F74): 0x0272 = 2 x 0x109E + 0x026E +/- 0x1300; 0x1318 = 0x0272 - (fn 1:3976(0x089B) << 4) - (fn 1:4B5E(0x1342) + 1:37AC + 2 x 0x1004), limited to 1:37AE; cell(1:397E) at columns fn 1:394E(0x1318), rows fn 1:392E(0x1342), + R6D (the integral), x 1:2630 + 1:2632 -> R73 (0x0172), limited to 0x8000.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:392E | fn `isc_load_scale` | 8:6f0c | Load relative to the RPM curve = 0x1342 = load / curve 1:2ACC(RPM) | Rows of 1:397E (8:6F0C-8:6F13). |
| 1:394E | fn `isc_valve_air_scale` | 8:6f02 | 0x1318 = desired idle air - leak terms, limited to 1:37AE (8:6EB8-8:6EFE) | Columns of 1:397E (8:6F02-8:6F09). |
| 1:3976 | fn `f_3976` | 8:6eb8 | TP-air ratio = 0x089B | Y << 4 is subtracted from the desired idle air 0x0272 to give the valve air 0x1318 (8:6EB8-8:6EFE). |
| 1:397E | table `isc_duty` | 8:6f1e | rows fn 1:392E, cols fn 1:394E | Cell (high byte) + R6D, x 1:2630, + 1:2632 -> R73 (0x0172), limited to 0x8000 (8:6F1E-8:6F70): the idle-air output. The inverse use of GUFB function.isc_flow (valve flow vs duty). |
| 1:4B5E | fn `f_4b5e` | 8:6e2a,8:6ece | Load relative to the RPM curve = 0x1342 = load / curve 1:2ACC(RPM) | Added at 8:6E2A and 8:6ECE; flat 0 here. |

### D8

Idle controller 0:8EAA (task 67, 17 call sites; 1:3C9A and 1:3CB6 also from task 38 at 9:7B87) and 9:7B87: table 1:3D72 (RPM x load, 6 x 6) and gains vs air per event (0x0170) feed 0x1160-0x1188 and the filters 0x08CC-0x08D2 (0:934C). The individual terms were not traced.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:3BC0 | fn `f_3bc0` | 0:8f86,9:7c3f | 0x02B6 (0:8F86) or R45 (9:7C3F) | Signed product -> 0x1160 (0:8F86-0:8FAC); at 9:7C3F x 0x1184 >> 7. Role not traced. |
| 1:3BD4 | fn `f_3bd4` | 0:8ef5 | R30 = 0x118B-derived byte (0:8EBD-0:8EC7) | Multiplies the 1:3D72 cell (0:8EF5-0:8F01). Role not traced. |
| 1:3BE8 | fn `f_3be8` | 0:8f09 | 0x133C, filtered byte written 0:737C | Multiplies the 1:3D72 term (0:8F09-0:8F15). Role not traced. |
| 1:3BF6 | fn `f_3bf6` | 0:8f1f | Air per intake event = 0x0170 (R71 word) | Called in the idle routine 0:8EAA (0:8F1F-0:9231; 1:3C9A also at 9:7C21); its product or filter (0:934C) feeds 0x1170-0x1188, 0x08CC-0x08D2. Role not traced. |
| 1:3C12 | fn `f_3c12` | 0:8fb0 | Air per intake event = 0x0170 (R71 word) | Called in the idle routine 0:8EAA (0:8F1F-0:9231; 1:3C9A also at 9:7C21); its product or filter (0:934C) feeds 0x1170-0x1188, 0x08CC-0x08D2. Role not traced. |
| 1:3C3A | fn `f_3c3a` | 0:9019 | Air per intake event = 0x0170 (R71 word) | Called in the idle routine 0:8EAA (0:8F1F-0:9231; 1:3C9A also at 9:7C21); its product or filter (0:934C) feeds 0x1170-0x1188, 0x08CC-0x08D2. Role not traced. |
| 1:3C62 | fn `f_3c62` | 0:8fef | Air per intake event = 0x0170 (R71 word) | Called in the idle routine 0:8EAA (0:8F1F-0:9231; 1:3C9A also at 9:7C21); its product or filter (0:934C) feeds 0x1170-0x1188, 0x08CC-0x08D2. Role not traced. |
| 1:3C7E | fn `f_3c7e` | 0:90bd | Air per intake event = 0x0170 (R71 word) | Called in the idle routine 0:8EAA (0:8F1F-0:9231; 1:3C9A also at 9:7C21); its product or filter (0:934C) feeds 0x1170-0x1188, 0x08CC-0x08D2. Role not traced. |
| 1:3C9A | fn `f_3c9a` | 0:90fb,9:7c21 | Air per intake event = 0x0170 (R71 word) | Called in the idle routine 0:8EAA (0:8F1F-0:9231; 1:3C9A also at 9:7C21); its product or filter (0:934C) feeds 0x1170-0x1188, 0x08CC-0x08D2. Role not traced. |
| 1:3CB6 | fn `f_3cb6` | 0:912b,0:916a,0:917a,0:92bd,9:7c30 | R42 = 0x80 (0:9127, 0:9176) or 0x02B6 (0:9166, 0:92B9), R46 = R45 (9:7C2D) | Five calls in 0:8EAA and 9:7B87; products with 0x1156 -> 0x1168, 0x1182. Role not traced. |
| 1:3CDE | fn `f_3cde` | 0:9153 | Air per intake event = 0x0170 (R71 word) | Called in the idle routine 0:8EAA (0:8F1F-0:9231; 1:3C9A also at 9:7C21); its product or filter (0:934C) feeds 0x1170-0x1188, 0x08CC-0x08D2. Role not traced. |
| 1:3D06 | fn `f_3d06` | 0:91ac | Air per intake event = 0x0170 (R71 word) | Called in the idle routine 0:8EAA (0:8F1F-0:9231; 1:3C9A also at 9:7C21); its product or filter (0:934C) feeds 0x1170-0x1188, 0x08CC-0x08D2. Role not traced. |
| 1:3D2E | fn `f_3d2e` | 0:9228 | Air per intake event = 0x0170 (R71 word) | Called in the idle routine 0:8EAA (0:8F1F-0:9231; 1:3C9A also at 9:7C21); its product or filter (0:934C) feeds 0x1170-0x1188, 0x08CC-0x08D2. Role not traced. |
| 1:3D56 | fn `f_3d56` | 0:91e9 | Air per intake event = 0x0170 (R71 word) | Called in the idle routine 0:8EAA (0:8F1F-0:9231; 1:3C9A also at 9:7C21); its product or filter (0:934C) feeds 0x1170-0x1188, 0x08CC-0x08D2. Role not traced. |
| 1:3D72 | table `t_3d72` | 0:8eeb | rows fn 1:638C, cols fn 1:6370 | Cell high byte -> R34, multiplied by 1:3BD4 and 1:3BE8 terms (8:5B64/5B68/5B54), plus 1:3BF6 x (ECT - 100) / 4 (0:8EEB-0:8F36), into 0x1184. Role of 0x1184 not traced. |
| 1:3D96 | fn `f_3d96` | 0:8e5a | R34 = -(R30:R32 / divisor) (0:8E47-0:8E58) | Signed x input (0:8E5A). Role not traced. |
| 1:6370 | fn `f_6370` | 0:8ecb | RPM = 0x0176 (R77 word) | Columns of 1:3D72 (0:8ECB). |
| 1:638C | fn `f_638c` | 0:8ed7 | Load = 0x1314 | Rows of 1:3D72 (0:8ED7). |


## E. Task 44 (9:673F): temperature model

### E1

9:673F: ACT and ECT at start are kept in 0x0898/0x0899 (while R58 bit 7, and while 0x1220 <= 1:31C0). Blends of ACT, ECT and the start values (weights 1:31C2-1:31C5, limited -40..255 by 9:687B) index 1:325E, 1:3290 (timer 0x17DE x air per event) and 1:3277; product >> 6 -> 0x1220, read only at 9:7DD4. Purpose not traced (INFERENCE: a temperature model).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:31C6 | fn `f_31c6` | 9:679d | R34 = ACT - ACT at start and ECT terms weighted by 1:31C2/1:31C3, limited -40..255 (9:6765-9:679B) | Columns of 1:325E. Task 44 product -> 0x1220 (9:6866), read only at 9:7DD4; role not traced. |
| 1:31DE | fn `f_31de` | 9:67c0 | R34 = ACT x 1:31C4/128 + ECT, limited -40..255 (9:67A9-9:67BE) | Rows of 1:325E. Task 44 product -> 0x1220 (9:6866), read only at 9:7DD4; role not traced. |
| 1:31F6 | fn `f_31f6` | 9:6829 | R34 = 0x0898 x 1:31C5/128 + 0x0899, limited -40..255 (9:6818-9:6827) | Rows of 1:3277. Task 44 product -> 0x1220 (9:6866), read only at 9:7DD4; role not traced. |
| 1:320E | fn `f_320e` | 9:67f9 | Air per intake event = 0x0170 (R71 word) | Rows of 1:3290 (9:67F6-9:6802). Task 44 product -> 0x1220 (9:6866), read only at 9:7DD4; role not traced. |
| 1:3226 | fn `f_3226` | 9:67ea | 0x17DE (byte timer) | Columns of 1:3290 (9:67E6-9:67F3). Task 44 product -> 0x1220 (9:6866), read only at 9:7DD4; role not traced. |
| 1:323E | fn `f_323e` | 9:6839 | 0x08EA, copy of 0x08EC (9:674E-9:6752) | Columns of 1:3277 (9:6835-9:6842). Task 44 product -> 0x1220 (9:6866), read only at 9:7DD4; role not traced. |
| 1:325E | table `t_325e` | 9:67d7 | rows fn 1:31DE, cols fn 1:31C6 | Cell -> 0x12F2 and R24 (9:67D7-9:67E3). Role not traced. |
| 1:3277 | table `t_3277` | 9:6850 | rows fn 1:31F6, cols fn 1:323E | Product x cell >> 6 -> 0x1220 (9:6850-9:6866); 0x1220 > 1:31C0 keeps the start temperatures 0x0898/0x0899. Role not traced. |
| 1:3290 | table `t_3290` | 9:6810 | rows fn 1:320E, cols fn 1:3226 | R24 x cell (9:6810-9:6815). Role not traced. |


## F. Tasks 36 and 38 (bank 9, 9:7030-9:7AFC)

### F1

9:7030 (task 36): fn 1:3362 or 1:3382 (by R72 bit 2) of ECT -> 0x06BC (-> 0x027A at 9:70BD); 4.4 table 1:33C6 or 1:3416 at columns fn 1:233C(ECT, 8:4EA1 blend with 1:25EA = 0) and rows fn 1:2320(0x1316) -> 0x06D5; fn 1:33A2 or 1:33B4(ECT) -> 0x06DA. 9:70A8: fn 1:3466/1:3474(ECT) vs timer 0x1722.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2320 | fn `f_2320` | 9:7064 | Load = 0x1316 | Rows of 1:33C6/1:3416 (9:7064). |
| 1:233C | fn `f_233c` | 9:7058,9:799e | R34 from 8:4EA1: ACT and ECT weighted by 1:25EA (9:7053) or 1:25EB (9:7999); both are 0, so R34 = ECT | Columns of 1:33C6/1:3416 (9:7058) and 1:363E (9:799E). |
| 1:3362 | fn `f_3362` | 9:7037 | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | -> 0x06BC when R72 bit 2 is clear (9:7031-9:704B); 0x06BC is copied to 0x027A (9:70BD-9:70C1), a multiplier in 9:7970. Role not traced. |
| 1:3382 | fn `f_3382` | 9:7042 | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | As 1:3362 when R72 bit 2 is set. |
| 1:33A2 | fn `f_33a2` | 9:708e | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | -> 0x06DA (9:708E-9:70A2), read at 9:76AB. Role not traced. |
| 1:33B4 | fn `f_33b4` | 9:7099 | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | As 1:33A2 when R72 bit 2 is set. |
| 1:33C6 | table `t_33c6` | 9:7082 | rows fn 1:2320, cols fn 1:233C | 4.4 indexes; cell -> 0x06D5 (9:7076-9:7087), x 1:35A4(ACT) in 9:797A-9:7992. Set A when R72 bit 2 clear. Role not traced. |
| 1:3416 | table `t_3416` | 9:7082 | rows fn 1:2320, cols fn 1:233C | As 1:33C6 when R72 bit 2 is set (9:707D). |
| 1:3466 | fn `f_3466` | 9:70cb | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | Compared with the timer 0x1722 (9:70CB-9:70E3). Role not traced. |
| 1:3474 | fn `f_3474` | 9:70d6 | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | As 1:3466 when R6D bit 1 is set. |

### F2

9:780E: fn 1:34C8(ECT) -> 0x06C0. 9:7821: table 1:34F5 at fn 1:3E4A(0x02D0) x fn 1:3E6A(blend 0x06D7) -> 0x06D6; 9:6C24: fn 1:32CA(0x089B) x 0x06D6.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:32CA | fn `f_32ca` | 9:6c24 | TP-air ratio = 0x089B | x 0x06D6 (9:6C24-9:6C31), when TP above closed < 1:3E48 and R5F bit 7 set. Role not traced. |
| 1:34C8 | fn `f_34c8` | 9:7812 | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | -> 0x06C0 (9:780E-9:781B), used at 9:6C3D. Role not traced. |
| 1:34F5 | table `t_34f5` | 9:7854 | rows fn 1:3E6A, cols fn 1:3E4A | Cell -> 0x06D6 (9:7854-9:7859), read at 9:6C2D (x 1:32CA). Role not traced. |
| 1:3E4A | fn `f_3e4a` | 9:7830 | 0x02D0 (writer not traced) | Columns of 1:34F5 (9:7830). |
| 1:3E6A | fn `f_3e6a` | 9:7840 | 0x06D7 = 8:4EA1 blend with weight 1:34F4 | Rows of 1:34F5 (9:7840). |

### F3

8:3426-8:3445: fn 1:4942(0x089B) -> 0x123B. 9:785F: 0x06D4 = fn 1:3564(RPM) x fn 1:4942 + fn 1:3580(RPM) x fn 1:4818(0x089B), or fn 1:352C / fn 1:3544 by the throttle and speed branches.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:352C | fn `f_352c` | 9:78bb | RPM = 0x0176 (R77 word) | R40 when the throttle-closed branch holds (9:78BB). Result -> 0x06D4 (9:792F), x 0x06D5 in 9:7970. Role not traced. |
| 1:3544 | fn `f_3544` | 9:791b | RPM = 0x0176 (R77 word) | When 0x1020 >= 1:352A (9:791B). Result -> 0x06D4 (9:792F), x 0x06D5 in 9:7970. Role not traced. |
| 1:3564 | fn `f_3564` | 9:7865 | RPM = 0x0176 (R77 word) | x 1:4942 (9:7865-9:787A). Result -> 0x06D4 (9:792F), x 0x06D5 in 9:7970. Role not traced. |
| 1:3580 | fn `f_3580` | 9:7882 | RPM = 0x0176 (R77 word) | x 1:4818 (9:7882-9:789F). Result -> 0x06D4 (9:792F), x 0x06D5 in 9:7970. Role not traced. |
| 1:4818 | fn `f_4818` | 9:788e | TP-air ratio = 0x089B | x 1:3580 (9:7882-9:789F) into 0x06D4. Role not traced. |
| 1:4942 | fn `f_4942` | 8:343e,9:7871 | TP-air ratio = 0x089B | -> 0x123B (8:343E-8:3445); also x 1:3564 at 9:7871. Role not traced. |

### F4

9:7970 (task 38): branch A: ACT fn 1:35A4 x 0x06D5 - 4.4 table 1:363E (fn 1:233C, fn 1:21CC(0x173A)) x 0x027A -> 0x15CC, reason 4; branch B (R69 bit 5 and R56 bit 2): cell(1:35EE: fn 1:35BE RPM, fn 1:35D6 load) x fn 1:35B0(ECT) x fn 1:35A4(ACT) x 0x027A -> 0x15CC, reason 5. 9:7A72 then limits 0x15CC with other tables (F5). Purpose not traced; the reason code in R2A resembles a min-select.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:21CC | fn `f_21cc` | 9:79aa | 0x173A (timer word) | Low byte as the 4.4 row of 1:363E (9:79AA-9:79B3). |
| 1:35A4 | fn `f_35a4` | 9:797a,9:7a2b | ACT = Rc6 (signed byte): written by the P0112/P0113 path 8:35C4-8:36E5 (fault words 0x0900/0x0902 = P0112/P0113 by 1:79DA); = 1:20C6(A/D) / 16 | Two calls (9:797A, 9:7A2B). Role not traced. |
| 1:35B0 | fn `f_35b0` | 9:7a1f | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | x 1:35A4 (9:7A1F-9:7A34). Role not traced. |
| 1:35BE | fn `f_35be` | 9:79f7 | RPM = 0x0176 (R77 word) | Columns of 1:35EE (9:79F7). |
| 1:35D6 | fn `f_35d6` | 9:7a03 | Load = 0x1316 | Rows of 1:35EE (9:7A03). |
| 1:35EE | table `t_35ee` | 9:7a17 | rows fn 1:35D6, cols fn 1:35BE | Cell x 1:35B0 x 1:35A4 x 0x027A -> 0x15CC with reason 5 (9:79F7-9:7A6D), when R69 bit 5 and R56 bit 2 are set. Role not traced. |
| 1:363E | table `t_363e` | 9:79be | rows fn 1:21CC, cols fn 1:233C | 4.4 indexes; subtracted from the ACT x 0x06D5 product, x 0x027A -> 0x15CC with reason 4 (9:79BE-9:79F5, 9:7A66-9:7A6D). Role not traced. |

### F5

9:7A72: 1:3EB4 at fn 1:63C2(ECT) x fn 1:63DA(0x1164).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:3EB4 | table `t_3eb4` | 9:7aed | rows fn 1:63DA, cols fn 1:63C2 | Cell high byte, limited by the previous result, then subtracted from 0x15CC (9:7AED-9:7AFC). Role not traced. |
| 1:63C2 | fn `f_63c2` | 9:7acd | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | Columns of 1:3EB4 (9:7ACA-9:7AD6). |
| 1:63DA | fn `f_63da` | 9:7ad9 | 0x1164 (signed word, idle routine 0:91F2) | Rows of 1:3EB4 (9:7AD9). |


## G. Other tasks

### G1

0:9A09 (task 43): 0x1234/0x1235 from fn 1:2182(RPM) and fn 1:2162(load) (1:263C = 0 selects load over fn 1:219E(air)).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2162 | fn `f_2162` | 0:9a6e | Load = 0x1314 | Used when 1:263C = 0 (it is): (Y + 0x80 + R24) high byte -> 0x1235 (0:9A68-0:9A8F). Role not traced. |
| 1:2182 | fn `f_2182` | 0:9a4e | RPM = 0x0176 (R77 word) | (Y + 0x80 + R25) high byte -> 0x1234, Y -> 0x0360 (0:9A4E-0:9A93). Role not traced. |
| 1:219E | fn `f_219e` | 0:9a79 | Air per intake event = 0x0170 (R71 word) | Used instead of 1:2162 when 1:263C is non-zero (00 here) (0:9A79). Role not traced. |

### G2

9:6892 (task 51): fn 1:2088(0x089A ratio), fn 1:4A6C, fn 1:4A9C (inverse pair).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2088 | fn `f_2088` | 9:6a26 | R34 = 0x089A x 256 / 0x3BC (9:6A12-9:6A22) | Y x Y(1:4A6C) -> 0x1332 (9:6A26-9:6A49), which feeds the filter 0x133C (0:7330-0:737C). Role not traced. |
| 1:4A6C | fn `f_4a6c` | 9:6a35 | R42 doubled at 9:6A32 | Multiplies 1:2088 into 0x1332 (9:6A35-9:6A49). 1:4A9C holds the same pairs with X and Y swapped (the inverse). Role not traced. |
| 1:4A9C | fn `f_4a9c` | 9:6a52 | 0x1326 (writer not traced) | Y x 0x7780 / 0x089A, halved and negated (9:6A52-9:6A6D), when R64 bit 1 is set. Role not traced. |

### G3

0:7553: fn 1:4A3A(0x089B), fn 1:4A44(air); 0:7863: fn 1:2C4F(0x139D) -> 0x139A.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2C4F | fn `f_2c4f` | 0:7863 | 0x139D (writer not traced) | -> 0x139A (0:7863-0:786C); flat 12. Role not traced. |
| 1:4A3A | fn `f_4a3a` | 0:76be | TP-air ratio = 0x089B | Y -> high byte of R44, divisor of 1:4A44 x 0xEF00 (0:76BE-0:76DC). Role not traced. |
| 1:4A44 | fn `f_4a44` | 0:76cf | Air per intake event = 0x0170 (R71 word) | Y x 0xEF00 / R44 (0:76CF-0:76E4). Role not traced. |

### G4

9:65FD: fn 1:2B0C / 1:2B28 of 0x12B0 against the timer 0x175F (R66 bit 2). 0x12B0 is read by the transmission code and replaces ECT when the ECT sensor fails (8:3897-8:38B6).

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2B0C | fn `f_2b0c` | 9:66c6 | 0x12B0 (signed word; it replaces ECT when the ECT sensor fails, 8:3897-8:38B3; read widely by the transmission code) | Compared with the timer 0x175F; sets R66 bit 2 (9:66C3-9:66E0). Role not traced. |
| 1:2B28 | fn `f_2b28` | 9:66d1 | 0x12B0 (signed word) | As 1:2B0C when R6D bit 1 is set (9:66D1). |

### G5

9:6D5D: load thresholds fn 1:32FA(ECT), fn 1:3316(RPM) against 0x1316 (R68 bit 7, R60 bit 7) and fn 1:3346(RPM) against 0x1314 (R60 bit 6), hysteresis 1:32F6/1:32F8.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:32FA | fn `load_thr_ect` | 9:6d61 | ECT = Rc5 (signed byte): written by the P0117/P0118 path 8:37BA-8:38F6 (fault words 0x0904/0x0906 = P0117/P0118 by the code table at 1:79DE); = 1:20C6(A/D) / 16 | Load 0x1316 at or above Y sets R68 bit 7, cleared below Y - 1:32F6 (9:6D5D-9:6D82). Compare GUFB function.hl_perload; the consumer of R68 bit 7 is not traced. |
| 1:3316 | fn `load_thr_rpm_r60` | 9:6d85 | RPM = 0x0176 (R77 word) | Load 0x1316 at or above Y sets R60 bit 7, cleared below Y - 1:32F6 (9:6D85-9:6DA6). Consumer not traced. |
| 1:3346 | fn `f_3346` | 9:6db5 | RPM = 0x0176 (R77 word) | Load 0x1314 above Y sets R60 bit 6, with hysteresis 1:32F8 (9:6DB5-9:6DD9); Y = 0 here. Consumer not traced. |

### G6

9:7E81: fn 1:36C0(RPM) against TP above closed -> bit 7 of 0x03AB.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:36C0 | fn `f_36c0` | 9:7e81 | RPM = 0x0176 (R77 word) | TP above closed (0x017A) at or above Y sets bit 7 of 0x03AB (9:7E81-9:7E92). Consumer not traced. |

### G7

8:6B7C: fn 1:2CFC(0x1370 - 0x0284) -> 0x1374, fn 1:2D1C(0x0284) -> 0x1372.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2CFC | fn `f_2cfc` | 8:6c5b | R34 = 0x1370 - 0x0284 (8:6C53-8:6C57) | -> 0x1374 (8:6C5B-8:6C62). Role not traced. |
| 1:2D1C | fn `f_2d1c` | 8:6c66 | 0x0284 (signed word) | -> 0x1372 (8:6C66-8:6C6D). Role not traced. |

### G8

EVAP (8:7F23-8:8870, beside P0442-P0455): fn 1:2D5C(0x0366) -> 0x1404; fn 1:2D74(0x1408) -> 0x1406; signed table 1:2DC8 at fn 1:2D98(0x143C) x fn 1:2DB0(0x1442) -> 0x1438 and 0x0880.

| Addr | Entry | Call sites | Input | Use (FACT unless marked) |
|---|---|---|---|---|
| 1:2D5C | fn `f_2d5c` | 8:7f24 | 0x0366 (writer not traced) | -> 0x1404 (8:7F24-8:7F2B) at the head of the EVAP routines (P0442-P0455 sites 8:7F62-8:8A00). Flat 0. Role not traced. |
| 1:2D74 | fn `f_2d74` | 8:804f | 0x1408, limited 0x0F00-0xA000 (8:8031-8:804B) | -> 0x1406 (8:804F-8:8056). Role not traced. |
| 1:2D98 | fn `f_2d98` | 8:883a | 0x143C (written 8:8661) | Columns of 1:2DC8 (8:883A). |
| 1:2DB0 | fn `f_2db0` | 8:8844 | 0x1442 (writer not traced) | Rows of 1:2DC8 (8:8844). |
| 1:2DC8 | table `t_2dc8` | 8:8856 | rows fn 1:2DB0, cols fn 1:2D98 | Signed cell (high byte) / 4 -> 0x1438 and 0x0880 (8:8856-8:8862), in the routine beside the P0455 site 8:8757 (INFERENCE: EVAP code). Role not traced. |


## H. Rows left undefined

None. 1:3108 and 1:30D8 have a row normaliser (fn 1:302E) that is flat 0 in this calibration, so only row 0 is ever
read; they are defined with 6 rows from the spacing (0x30D8 + 48 = 0x3108, 0x3108 + 48 = 0x3138, the next structure)
and an index row axis labelled INFERENCE.

## I. Unresolved

- Physical units of the MAF flow (0x1312), the air per event (0x0170), the TP above closed (0x017A) and every cell
  scale: not traced; written as raw counts (scale 1) unless the entry says otherwise.
- R61 bit 2, R56 bit 6 (read as automatic in drive), bit 3 of 0x1140 (TP air table select; written in the intake-runner code 8:EA71-8:F02C), R72 bit 2 (set from 0x08A4, 8:BA83), 0x1577 bit 7 (HEGO
  alternate mode), Rca bit 7 (dashpot branch), R69 bit 5 / R56 bit 2 (9:7970 branch B): writers not traced.
- The role of tasks 27 (8:4F02), 36/38 (0x15CC, 0x06D4-0x06DA), 43 (0x1234/0x1235), 44 (0x1220), 51 (0x1332), the
  bank-0 idle controller terms (0:8EAA) and the EVAP terms: not traced; their entries carry neutral names.
- The units of Rc8, 0x17DE, 0x173A, 0x174E, 0x1722 and the other timers (the timer table at 8:8394 was not decoded).
- Whether 0x0286 (the HEGO amplitude switch) and 0x0898/0x0899 (start temperatures) mean what the names say.
