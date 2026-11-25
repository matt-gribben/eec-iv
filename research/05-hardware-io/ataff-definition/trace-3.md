# ATAFF (RUTH) batch 3 "spark-and-ignition": static trace

Draft entries: `definitions-draft.toml` (same folder). Static only: no 8065 run. Short index offsets of 0x80 and above are negative
(`[Re4+94]` = 0x1314, `[Rea+D6]` = 0x1656); the RAM addresses below are resolved that way. Labels: FACT = bytes or a
traced code path with addresses; INFERENCE = a reason is given.

## §0 Shared findings

- **Spark chain (FACT, code).** 8:6121 runs every part: normalisers, then 8:62BF ([Rd2+24]), 8:5F7D (base sum
  [Rd2+10]), 8:6013 (borderline sum [Rd2+14]), 8:6257 (MBT [Rd2+1E]), 8:6612 (torque-limit spark [Rd2+26]) and 8:61CA
  (cap [Rd2+1C]). 8:6183-61A9: [Rd2+E] = lowest of [Rd2+14], [Rd2+26], [Rd2+10], with the winner code in [Rd2+38]
  (1 base, 2 borderline, 3 torque limit). 8:61AD-61C5: [Rd2+18] = min([Rd2+E] + [Rd2+24], [Rd2+1C]). 8:5F19-5F75
  (task head 8:5F00, run mode set): spark = [Rd2+18], or [Rd2+1A] (idle-spark path of 8:63E4) when [Rd2+3A] != 0,
  capped at [Rd2+E]; R81 (0x180) = (spark x 1:3F28 + 0x8000) / 65536 + 1:3F20 = spark / 32 (1:3F28 = 2048, 1:3F20 = 0),
  passed through the inline-argument hook 0:43CB (7 inline bytes, resumes at 8:5F58). With R76 bit 4 clear and
  R5F bit 2 (the underspeed flag of trace-2.md, set below 1:2AF4; the crank flag is R5F bit 7, trace-1.md) R81 = 0x28
  (INFERENCE: cranking or underspeed). 0:2F56-2FB6 adds the signed bytes 0x110F/0x1110 to R81 into R4C; 0:2FD0-3022
  takes [Rd2+16] >> 5, clips it to +-0xDC into 0x1356 and caps R4C there.
- **Units (INFERENCE for degrees, FACT relative).** Spark sums are 1/128 deg, R81 is 0.25 deg: crank R81 = 0x28 = 10 deg
  (the usual Ford crank spark), the 0:3002-3014 clip 0xDC = 55 deg, the [Rd2+16] clip at 8:6108-6118 F600..2300 =
  -20..70 deg. Each table scale below follows its own shifts at its call site.
- **Load (FACT, code).** 0x1314 has three writers: 8:2EC9, 8:5952 and 8:616E (0x19A x 32768 / 1:3004 = 4803). Scale
  1/32768 per count (1.0 = 32768) is INFERENCE from that divide.
- **RPM.** R77 (0x176) is RPMx4 (census label, INFERENCE; 8:4C88).
- **Barometric pressure (INFERENCE).** 0x89B = high byte of 0x89A, a filter (8:32E5-330B) of byte 0x256; 8:3351-33AA
  sets 0x256 from load x 0x77AE / (fn 1:2410(ACT) x [Rd2+E0]) only at high relative throttle (R7B), RPM and load (an
  inferred-BP update); default 1:3785 = 216; 8:6F76 computes 239 x R34 / 0x89B (239 = 29.9 inHg in 1/8 inHg).
- **Lambda (INFERENCE).** 0x2B6 = high byte of the mean of words 0x120C/0x120E (9:71E2-7201; default 1:3484 = 128).
  9:7934 stores 9:7A72 results into 0x120C (9:794F) per bank. fn 1:6C6A (131/128 at 0.85-0.9, 125/128 at 1.05) reads as
  torque vs lambda with 128 = 1.0.
- **Timers.** 0x1785, 0x17A2 and 0x17DE have no incrementing store; 0x17xx bytes are background timers (INFERENCE: the
  descriptor loop at 0:72A7-7323 that writes through [R36++], whose list was not decoded). A word-constant search of the
  image for 0x17DE, 0x17A2 and 0x1785 found no address table (only opcode bytes and the inline arguments).
- **Run mode [Rd2+6] (0x286)**: written 8:672B, 8:6B16, 8:6B76 (values 0, 1, 2, FF); not traced further.
- **Disabled paths (FACT).** 1:3F04 = 0 fails `cmpb R24,1` at 8:E138, so knock retard (Raf bit 6) is off and 0x1110 = 0.
  1:4D32 = 0 skips task 59 (0:8D36), 71 (8:E4FE) and 73 (8:E78B). 1:234A = 1 lets task 60 run.
- **9:37BC** is the table call for 1:6ADA (10 columns, when 1:64EB != 0: RUTH, 1:64EB = 1) and for 1:6DAC (6 columns,
  via 9:37B4 when 1:64EB = 0): each path sets its own R38, so both census rows are right.
- **Fault codes (FACT, rom-scout/dtc-sites-all.txt).** P0325 is set at 8:E3D0 and P0326 at 8:E3D9 (task 64 sensor check,
  so that check is the knock-sensor test); P0300 is set at 9:3B0F, 9:3C2F and 9:3D31 (task 97, so 9:3453 is the misfire
  monitor).
- **0:43CB takes 7 inline bytes** after each call (it reads them through the return address and resumes after them);
  the census listings do not model this, so the code after each of its 22 call sites (4 in bank 0, 12 in bank 8, 6 in
  bank 9) is misdecoded for 7 bytes.
- **Misdecode.** 8:5F51 `scall 5D53` is inline data of 0:43CB (bytes 2E 00 8C 10 FF FF 11; 8:5F58 decodes cleanly).
  1:4986 and 1:4ACC are therefore not reached from task 61; their code is the Rfa block around 8:5C0E (other batch).

## §1 Task 61 normalisers (8:6121-8:6154; task 64 repeats two at 8:E0E5)

- **1:45AC `function.f_45ac`** (7 word pairs): RPM to column (11-column spark tables).
  - Code: 8:6121 call 8:271D (Rf8+6C8, in 0x176 RPMx4) -> stw [Rd2+A] = 0x28A, read by the wrapper 8:634B/634F (11 columns) for 1:426A, 1:42CD, 1:442B, 1:438A, 1:45D6, 1:46F8, 1:4D8A, 1:4EA8 and by 8:60BB for 1:4524; also 8:E59F (task 71) as the column of 1:4DED.
  - Same role as GUFB function.rpm_scale (0x8CDE, RPM to spark column); not the same breakpoints.
- **1:4588 `function.f_4588`** (5 word pairs): Load to row (11x9 spark tables).
  - Code: 8:6142 call 8:271D (Rf8+6A4, in 0x1314 load) -> stw [Rd2+C] = 0x28C, the row of every 8:634B table and of 1:4524.
  - Same role as GUFB function.load_scale (0x8CFA). Load = 0x19A x 32768 / 1:3004 (4803) at 8:6158-616E, a second writer besides 8:2EC9.
- **1:45C8 `function.f_45c8`** (4 byte pairs): RPM to 4.4 column (6-column spark tables).
  - Code: 8:612C (task 61) and 8:E0F1 (task 64) call 8:26BA (in 0x177, RPMx4 high byte) -> stb [Rd2+34] = 0x2B4, column of 8:636C/6368/638D tables and of 1:3FD0, 1:406E.
- **1:480A `function.f_480a`** (4 byte pairs): RPM to 4.4 column (task 60 adders).
  - Code: 8:6137 call 8:26BA (in 0x177) -> stb [Rd2+35] = 0x2B5, column of wrapper 8:6374 (1:47B0, 1:47CE, 1:47EC).
- **1:45A0 `function.f_45a0`** (4 byte pairs): Load to 4.4 row (6x5 spark tables).
  - Code: 8:614D (task 61) and 8:E0E6 (task 64) call 8:26BA (in 0x1315, load high byte) -> stb [Rd2+32] = 0x2B2, row of the 4.4 wrappers 8:6368/636C/6374/63A7/63B1 and 1:3FD0, 1:4050, 1:406E.
- **1:424A `function.f_424a`** (6 byte pairs): Lambda to 4.4 row (spark lambda adders).
  - Code: 8:5FDD call 8:26BA (in 0x2B6) -> stb [Rd2+33] = 0x2B3, row of wrapper 8:638D (1:436C, 1:44CA).
- **1:423C `function.f_423c`** (5 byte pairs, x signed): ECT to 4.4 column (alternate spark ECT adder).
  - Code: 8:63A8 (wrapper 8:63A7) call 8:26AA (in Rc5) -> R34 column for the table in R46 (1:434E via 8:5FB9).
- **1:422E `function.f_422e`** (5 byte pairs, x signed): ECT to column (spark and torque-model ECT tables).
  - Code: 8:63B2 (wrapper 8:63B1) call 8:26AA (in Rc5) -> 4.4 column for R46 = 1:4330 (8:5FB1) or 1:46DA (8:6282); 9:2251 and 9:27F4 shift it << 4 into the 8.8 row of 1:6E10.

## §2 Base-spark sum [Rd2+10] = 0x290 (8:5F7D-8:6012)

- **1:426A `table.t_426a`** (11 cols x 9 rows (from the y source [Rd2+c]), byte, 8.8 index, signed): Base spark, high barometric pressure.
  - Code: 8:5F7D ad3w R3C,Rf8,386; scall 8:634B (signed, 11 cols, [Rd2+A] x [Rd2+C]) -> R2A; blended with 1:42CD at 8:5FA8 (8:27B2: 42CD + (426A - 42CD) x w, w = fn 1:4260 byte x 257/65536), asrw 2 -> byte x 64 in 1/128 deg into the base sum R24 -> [Rd2+10] (8:600E).
  - Name INFERENCE: weight 0.99 when the inferred barometric pressure byte 0x89B >= 224 (28 inHg), else blends to 1:42CD; the sea-level / altitude reading follows GUFB table.spark_lom_sea/spark_lom_alt, which split the same way. Values fall with load and rise with RPM.
- **1:42CD `table.t_42cd`** (11 cols x 9 rows (from the y source [Rd2+c]), byte, 8.8 index, signed): Base spark, low barometric pressure.
  - Code: 8:5F87 ad3w R3C,Rf8,3E9; scall 8:634B -> R2B; the 8:27B2 blend base (weight 0 when 0x89B <= 208, 26 inHg).
- **1:4260 `function.f_4260`** (4 byte pairs): Base-spark blend weight vs barometric pressure.
  - Code: 8:5F91 call 8:26BA (in 0x89B) -> R3A = R3B = y, the 8:27B2 weight of 1:426A against 1:42CD.
  - 0x89B is the high byte of word 0x89A, filtered at 8:32E5-330B towards 0x256, which 8:3351-33AA sets from load x 0x77AE / (fn 1:2410(ACT) x [Rd2+E0]) at high throttle and RPM (inferred barometric pressure); 8:6F76 divides 239 x value by it (239 = 29.9 inHg in 1/8 inHg). Default 1:3785 = 216.
- **1:4330 `table.t_4330`** (6 cols x 5 rows (from the y source [Rd2+32]), byte, 4.4 index, signed): Base-spark adder vs ECT and load.
  - Code: 8:5FB1 R46 = Rf8+44C; jnb B2,R72 -> scall 8:63B1 (col fn 1:422E(Rc5), row [Rd2+32], 6 cols, 8:27FD signed 4.4) -> clrb R3E; asrw R3E,3 -> byte x 32 (1/128 deg) added to R24 (8:5FC9).
- **1:434E `table.t_434e`** (6 cols x 5 rows (from the y source [Rd2+32]), byte, 4.4 index, signed): Base-spark adder vs ECT and load, alternate.
  - Code: 8:5FB9 (R72 bit 2 set) R46 = Rf8+46A; scall 8:63A7 (col fn 1:423C(Rc5)) -> byte x 32 added to R24.
  - R72 bit 2 selects it; that flag also selects the clip at 8:6422 in the idle-spark path. Its meaning is not traced. Same bytes as 1:4330 in RUTH.
- **1:4256 `function.f_4256`** (5 byte pairs): Base-spark adder vs load, times byte 0x133C.
  - Code: 8:5FCC call 8:26BA (in 0x1315) -> ml2b R3C,[Re4+BC] (0x133C) -> product added to R24 (1/128 deg).
  - y x 0x133C is added in 1/128 deg (FACT, relative). 0x133C is written at 0:737C (routine 0:732F, a filter of 0x1332 and R71); its meaning is not traced. Its shape (29 at light load, 0 from load 0.5) matches an EGR spark adder, unverified.
- **1:436C `table.t_436c`** (6 cols x 5 rows (from the y source [Rd2+33]), byte, 4.4 index, signed): Base-spark adder vs lambda and RPM.
  - Code: 8:5FE8 ad3w R3C,Rf8,488; scall 8:638D (col [Rd2+34], row [Rd2+33] = fn 1:424A(0x2B6), 8:27FD signed 4.4) -> ldsbw; shlw 5 -> byte x 32 added to R24.
- **1:319E `function.f_319e`** (2 word pairs): Spark multiplier vs 0x026E (run mode FF).
  - Code: 8:6000 and 8:60EA call 8:271D (in 0x26E word) when [Rd2+6] (0x286) = FF -> sml2w R24,R3C; asrdw 7: scales the base sum (-> [Rd2+10]) and the borderline sum (-> [Rd2+14]).
  - 127 everywhere in RUTH (x 0.99).
  - Role not traced yet: input 0x26E ([Rd2+EE], written 8:6A7C from fn 1:38D6 and a filter) and run mode FF (8:6B73) not traced.
- **1:3F28 `scalar.s_3f28`** Spark output gain = 2048 (raw): 8:5F3C sml2w R34,[Rf8+44]: R81 = (spark x value + 0x8000) / 65536 + 1:3F20; 8:60FC uses it for [Rd2+16] (>> 11).
- **1:3F20 `scalar.s_3f20`** Spark output offset = 0 (raw): 8:5F45 adcw R36,[Rf8+3C] (added to R81); 8:6101 for [Rd2+16].
- **1:3785 `scalar.s_3785`** Barometric pressure default = 216 (raw): 8:2297 and 8:33E4: written to 0x89B / 0x256 when the stored word 0x89A is out of 1:2382..1:2384 or the update is not allowed.

## §3 Borderline (knock-limited) sum [Rd2+14] = 0x294 (8:6013-8:60F8)

- **1:442B `table.t_442b`** (11 cols x 9 rows (from the y source [Rd2+c]), byte, 8.8 index, signed): Borderline (knock-limited) spark.
  - Code: 8:6013 ad3w R3C,Rf8,547; scall 8:634B (signed, 11 cols) -> ldsbw R24,R3F; shlw 6 -> byte x 64 (1/128 deg) starts the borderline sum R24 -> [Rd2+14] (8:60F8); 8:6183-61A9 keeps the lowest of [Rd2+14], [Rd2+26] and [Rd2+10].
  - Name INFERENCE: a sum that caps base spark through a minimum; 126 (63 deg, no limit) at loads 0.1-0.2, falling with load; the EEC-V borderline-spark pattern. GUFB has no counterpart.
- **1:44E8 `table.t_44e8`** (6 cols x 5 rows (from the y source [Rd2+32]), byte, 4.4 index): Borderline adder vs RPM and load, timer-weighted.
  - Code: 8:6020 ad3w R3C,Rf8,604; scall 8:636C (unsigned 4.4) -> ldzbw R34 x fn 1:4401(0x1785) signed; asrdw 1 -> added to R24 (byte x w/2, 1/128 deg).
  - Scale is per unit weight (w = 128); fn 1:4401 is 0 or -64 in RUTH, so the table subtracts byte x 0.25 deg once the timer reaches 80.
- **1:4401 `function.f_4401`** (4 byte pairs, y signed): Weight vs timer 0x1785 (borderline adder 1:44E8).
  - Code: 8:602A call 8:26B5 (y signed, in 0x1785) -> sexb; multiplies 1:44E8.
  - 0x1785 has no direct incrementer: 0:7214 caps it at [Rf8+2] = 16 when the 0:71F2 RPM/load test passes; the 0x17xx bytes are background timers, most likely advanced by the descriptor loop at 0:72A7-7323 (INFERENCE).
- **1:44CA `table.t_44ca`** (6 cols x 5 rows (from the y source [Rd2+33]), byte, 4.4 index, signed): Borderline adder vs lambda and RPM.
  - Code: 8:603D ad3w R3C,Rf8,5E6; scall 8:638D (row [Rd2+33] lambda) -> byte x 32 added to R24.
- **1:43ED `function.f_43ed`** (6 byte pairs): Borderline adder vs load, times byte 0x133C.
  - Code: 8:6044 call 8:26BA (in 0x1315) -> ml2b R3C,[Re4+BC] (0x133C) -> added to R24 (1/128 deg).
  - As 1:4256, for the borderline sum.
- **1:448E `table.t_448e`** (6 cols x 5 rows (from the y source [Rd2+32]), byte, 4.4 index): Borderline adder vs RPM and load, ECT-weighted.
  - Code: 8:6055 ad3w R3C,Rf8,5AA; scall 8:636C -> ldzbw R34 x fn 1:440F(Rc5); asrdw 1 -> added to R24.
  - Scale per unit weight (w = 128).
- **1:440F `function.f_440f`** (7 byte pairs, x and y signed): ECT weight for borderline adder 1:448E.
  - Code: 8:605F call 8:26B0 (x and y signed, in Rc5) -> sexb; multiplies 1:448E.
- **1:44AC `table.t_44ac`** (6 cols x 5 rows (from the y source [Rd2+32]), byte, 4.4 index): Borderline adder vs RPM and load, ACT-weighted.
  - Code: 8:6072 ad3w R3C,Rf8,5C8; scall 8:636C -> x fn 1:441D(Rc6); asrdw 1 -> added to R24.
  - Scale per unit weight (w = 128).
- **1:441D `function.f_441d`** (7 byte pairs, x and y signed): ACT weight for borderline adder 1:44AC.
  - Code: 8:607C call 8:26B0 (in Rc6) -> sexb; multiplies 1:44AC.
- **1:43F9 `function.f_43f9`** (2 byte pairs, y signed): Borderline adder vs barometric pressure.
  - Code: 8:608F call 8:26B5 (y signed, in 0x89B) -> sexb; shlw 5 -> added to R24 (y x 32, 1/128 deg).
  - 0 in RUTH.
- **1:4506 `table.t_4506`** (6 cols x 5 rows (from the y source [Rd2+32]), byte, 4.4 index, signed): Borderline adder, start-up option bit 5.
  - Code: 8:609E: if 0x3AC bit 5: ad3w R3C,Rf8,622; scall 8:6368 (signed 4.4) -> clrb R3E; asrw R3E,3 -> byte x 32 added to R24.
  - 0x3AC bits 4 and 5 are set by the start-up configuration read at 8:39F7-3B42 (reads of an external device through 8:3AC5); what the option is is not traced.
- **1:4524 `table.t_4524`** (11 cols x 9 rows, byte, 8.8 index, signed (rows: y = [Rd2+c] = fn 1:4588 output (8:6149); spacing allows <=9)): Borderline adder 11x9, start-up option bit 4.
  - Code: 8:60B4: if 0x3AC bit 4: R34 = [Rd2+A], R36 = [Rd2+C], R38 = 11, call 8:280F (signed) -> clrb R3E; asrw R3E,3 -> byte x 32 added to R24.

## §4 MBT reference [Rd2+1E] = 0x29E (8:6257-8:62BE) and the torque-ratio curves (8:63CB, 8:63E4, 8:6612, 0:AC6D)

- **1:46B6 `table.t_46b6`** (6 cols x 6 rows, byte, 8.8 index): MBT spark (torque-model reference).
  - Code: 8:625F fn 1:5ED4(0x176) col, 8:6269 fn 1:5EB8(0x1314) row, R38 = 6, call 8:2814 -> ml3b R24,R3F,20 -> byte x 32 (1/128 deg) starts R24 -> [Rd2+1E] (8:62BA).
  - Name INFERENCE: [Rd2+1E] minus actual spark is the input of fn 1:3F32 (torque ratio vs retard) at 8:6532-6578, 9:2BD6 and 9:2E84, and fn 1:3F44 (its inverse) adds to [Rd2+1E] at 8:641B, 8:6626, 0:ACC4.
- **1:46DA `table.t_46da`** (6 cols x 5 rows (from the y source [Rd2+32]), byte, 4.4 index, signed): MBT adder vs ECT and load.
  - Code: 8:6282 R46 = Rf8+7F6; scall 8:63B1 (col fn 1:422E(Rc5), row [Rd2+32], signed 4.4) -> ldsbw; shlw 4 -> byte x 16 (1/128 deg) added to R24 -> [Rd2+1E].
- **1:46AC `function.f_46ac`** (5 byte pairs): MBT adder vs load, times byte 0x133C.
  - Code: 8:6292 call 8:26BA (in 0x1315) -> ml2b R3C,[Re4+BC] -> added to R24 -> [Rd2+1E].
  - As 1:4256, for the MBT sum.
- **1:469E `function.f_469e`** (6 byte pairs, y signed): MBT adder vs lambda.
  - Code: 8:62A3 call 8:26B5 (y signed, in 0x2B6) -> sexb; shlw 5 -> y x 32 (1/128 deg) added to R24 -> [Rd2+1E].
- **1:3F32 `function.f_3f32`** (9 byte pairs): Torque ratio vs spark retard from MBT.
  - Code: wrapper 8:63CB: R30 = (MBT [Rd2+1E] - spark) asrw 5, clipped 0-255, call 8:26BA (8:63DB). Callers: 8:653D/8:6552 (spark [Rd2+E], [Rd2+18]), 8:6578 (R81), 9:2BDD (task 58: min of [Rd2+10]/[Rd2+14]/[Rd2+1C] -> filtered 0x78A), 9:2E92 (-> [Rd2+3B]).
  - 128 at 0 retard, 60 at 40 deg: falls as retard grows. fn 1:3F44 is its inverse (1:3F44 x 0.989 -> -5 deg where this gives 127/128 at 5 deg).
- **1:3F44 `function.f_3f44`** (9 word pairs, y signed): Spark change from MBT vs torque ratio.
  - Code: 8:6414 (idle spark: in R34 from [Rd2+2C]/[Rd2+28]/[Rd2+2A]) + [Rd2+1E] -> [Rd2+1A] (8:6440); 8:661F (in 0x79B << 8, task 58 spark torque ratio) + [Rd2+1E] -> [Rd2+26] (8:6639, a term of the spark minimum at 8:618A); 0:ACBB (task 92, in (([0x13FF] << 6) + 0x79E) / 0x7A8) + [Rd2+1E].
  - y signed, 0 at ratio >= 1.0 down to -64 deg at 0.

## §5 After-start spark cap [Rd2+1C] = 0x29C (8:61CA-8:6256)

- **1:4656 `table.t_4656`** (7 cols x 6 rows, byte, 8.8 index): Spark cap vs ECT and time since start.
  - Code: 8:620C fn 1:3A12(Rc5) << 4 col, 8:621A fn 1:39FE(0x17DE) row, R38 = 7, call 8:2814 -> R2C; + 1:4680 -> capped by R2A, << 5 -> [Rd2+1C] (8:6252); 8:61B4 caps the spark [Rd2+18] at [Rd2+1C].
  - Used when 1:3F1D != 0 (it is 1) or Rca = FF; else the cap is 1:3EF2 (220 = 55 deg). Rows 2-4 (timer 10-50) hold 0 at 30-40 degC, row 5 (80) is 240 (60 deg, no cap): a warm-up retard (catalyst heating is INFERENCE).
- **1:4680 `table.t_4680`** (6 cols x 5 rows (from the y source [Rd2+32]), byte, 4.4 index): Spark-cap adder vs RPM and load.
  - Code: 8:6235 ad3w R3C,Rf8,79C; scall 8:636C (unsigned 4.4) -> ldzbw; added to R2C (0.25 deg units, before << 5).
  - 240 (60 deg) from about 4000 rpm: no cap at high RPM.
- **1:463A `function.f_463a`** (6 word pairs): Spark cap vs timer 0x17A2.
  - Code: 8:61F1 call 8:271D (in 0x17A2 word) unless R56 bit 6 (then 1:3EF2 = 220) -> R2A; [Rd2+1C] = min(1:4656 + 1:4680, R2A) << 5.
  - 0x17A2 is cleared at 8:61E6 while the run mode [Rd2+6] <= 0; no incrementing store was found (a background timer, INFERENCE).
- **1:39FE `function.f_39fe`** (5 word pairs): Timer 0x17DE to row (spark cap and idle tables).
  - Code: 8:621A and 0:7EB9 call 8:271D (in R40 = byte 0x17DE) -> R36 row: 1:4656 (8:622F) and the idle tables 1:3A6C/1:3A96 (0:7EE0).
  - 0x17DE has ten readers and no direct store; a background timer (INFERENCE). Shared with task 77 (fuel-and-transient batch).
- **1:3A12 `function.f_3a12`** (7 byte pairs, x signed): ECT to column (spark cap and idle tables).
  - Code: 8:620C and 0:7EA6 call 8:26AA (in Rc5) -> ldzbw; shlw 4 -> 8.8 column of 1:4656 and of the 0:7EE0 idle table.
- **1:3EF2 `scalar.s_3ef2`** After-start spark cap, default = 220 (raw): 8:61EA ldzbw R2A,[Rf8+E]; also 8:6206 when 1:3F1D = 0 and Rca != FF.
- **1:3F1D `scalar.s_3f1d`** After-start spark cap tables enable = 1 (raw): 8:61FB cmpb R0,[Rf8+39]: 0 with Rca != FF uses the default 1:3EF2 instead of 1:4656 + 1:4680.

## §6 Adder [Rd2+24] = 0x2A4 and [Rd2+22] (8:62BF-8:62ED)

- **1:478E `table.t_478e`** (6 cols x 5 rows (from the y source [Rd2+32]), byte, 4.4 index, signed): Spark adder vs RPM and load, weighted by RPM/speed ratio.
  - Code: 8:62BF ad3w R3C,Rf8,8AA; scall 8:6368 (signed 4.4) -> ldsbw R24 x fn 1:477C(0x100F); asrdw 2 -> [Rd2+24] (8:62D7); 8:61B0 adds [Rd2+24] to the spark minimum before the cap.
  - Scale per unit weight (w = 128). All 0 in RUTH.
- **1:477C `function.f_477c`** (2 byte pairs): Weight vs RPM/speed ratio (adder 1:478E).
  - Code: 8:62C9 call 8:26BA (in 0x100F) -> sml2w with 1:478E; asrdw 2.
  - 0x100F = (RPMx4 / 2) / byte 0x1019 at 8:3D22-3D30; 0x1019 is compared with a speed threshold at 8:646F (vehicle speed, INFERENCE). 0 in RUTH.
- **1:475C `function.f_475c`** (2 word pairs, x and y signed): Weight vs RPM rate (stored [Rd2+22]).
  - Code: 8:62DB call 8:2713 (x and y signed, in 0x690) -> [Rd2+24] x y asrdw 7 -> [Rd2+22] (8:62E9).
  - 0x690 is a filter (8:4CBE-4CC9) of the RPMx4 change [Rd6+E] (8:4C9E-4CBA). 0 in RUTH.
  - Role not traced yet: [Rd2+22] (0x2A2) has no reader in banks 0, 8, 9.

## §7 Task 60 adders (0:8C9F, from 8:F0EC)

- **1:47B0 `table.t_47b0`** (6 cols x 5 rows (from the y source [Rd2+32]), byte, 4.4 index): Spark adder vs RPM and load, weighted (to base-spark sum).
  - Code: 0:8CB1/8CD0/8CEF (task 60, runs when 1:234A != 0; it is 1): rombank-8 call 8:6374 (col [Rd2+35] = fn 1:480A, row [Rd2+32], unsigned 4.4) -> ml3b x byte 0x1654; shrw 2; capped 0xF00 -> 0x1656, added to the base-spark sum (8:5FEF).
  - Scale per unit weight (128 = 1.0: 8:EA21 sets both weights to 0x80). 0x1653/0x1654 are written at 8:EA69/EA6D by task 54 (8:E98F), from fns 1:239C/23B0/23E0/23F8; their meaning is not traced (transmission-idle-and-other batch).
- **1:47CE `table.t_47ce`** (6 cols x 5 rows (from the y source [Rd2+32]), byte, 4.4 index): Spark adder vs RPM and load, weighted (to borderline sum).
  - Code: 0:8CB1/8CD0/8CEF (task 60, runs when 1:234A != 0; it is 1): rombank-8 call 8:6374 (col [Rd2+35] = fn 1:480A, row [Rd2+32], unsigned 4.4) -> ml3b x byte 0x1653; shrw 2; capped 0xF00 -> 0x1658, added to the borderline sum (8:60D9).
  - Scale per unit weight (128 = 1.0: 8:EA21 sets both weights to 0x80). 0x1653/0x1654 are written at 8:EA69/EA6D by task 54 (8:E98F), from fns 1:239C/23B0/23E0/23F8; their meaning is not traced (transmission-idle-and-other batch).
- **1:47EC `table.t_47ec`** (6 cols x 5 rows (from the y source [Rd2+32]), byte, 4.4 index): Spark adder vs RPM and load, weighted (to MBT sum).
  - Code: 0:8CB1/8CD0/8CEF (task 60, runs when 1:234A != 0; it is 1): rombank-8 call 8:6374 (col [Rd2+35] = fn 1:480A, row [Rd2+32], unsigned 4.4) -> ml3b x byte 0x1654; shrw 2; capped 0xF00 -> 0x165A, added to the MBT sum (8:62B2).
  - Scale per unit weight (128 = 1.0: 8:EA21 sets both weights to 0x80). 0x1653/0x1654 are written at 8:EA69/EA6D by task 54 (8:E98F), from fns 1:239C/23B0/23E0/23F8; their meaning is not traced (transmission-idle-and-other batch).
- **1:234A `scalar.s_234a`** Task 60 spark adders enable = 1 (raw): 0:8CAB cmpb R0,[Rf2+2]: zero leaves 0x1656/0x1658/0x165A at 0.

## §8 Task 59 (0:8D2C) and tasks 71/73 (8:E4FD, 8:E78A): switched off by 1:4D32 = 0

- **1:438A `table.t_438a`** (11 cols x 9 rows (from the y source [Rd2+c]), byte, 8.8 index, signed): Spark adder 11x9 times 0x1454 (to base spark sum).
  - Code: 0:8D3D/8D55/8D6D (task 59): only if R72 bit 4 and 1:4D32 != 0 (it is 0, so skipped and 0x165E = 0): rombank-8 scall 8:634B (signed, 11 cols) -> ldsbw x word 0x1454; asrdw 4 -> 0x165E, added to the base-spark sum (8:5FF3).
  - Scale at weight 0x1454 = 512 (not traced). 0x1454 is set at 8:E796 by task 73, also gated by 1:4D32. All 0 in RUTH.
  - Role not traced yet: feature switched off by 1:4D32 = 0; the meaning of 0x1454 is not traced.
- **1:45D6 `table.t_45d6`** (11 cols x 9 rows (from the y source [Rd2+c]), byte, 8.8 index, signed): Spark adder 11x9 times 0x1454 (to borderline sum).
  - Code: 0:8D3D/8D55/8D6D (task 59): only if R72 bit 4 and 1:4D32 != 0 (it is 0, so skipped and 0x1660 = 0): rombank-8 scall 8:634B (signed, 11 cols) -> ldsbw x word 0x1454; asrdw 4 -> 0x1660, added to the borderline sum (8:60DD).
  - Scale at weight 0x1454 = 512 (not traced). 0x1454 is set at 8:E796 by task 73, also gated by 1:4D32. All 0 in RUTH.
  - Role not traced yet: feature switched off by 1:4D32 = 0; the meaning of 0x1454 is not traced.
- **1:46F8 `table.t_46f8`** (11 cols x 9 rows (from the y source [Rd2+c]), byte, 8.8 index, signed): Spark adder 11x9 times 0x1454 (to MBT sum).
  - Code: 0:8D3D/8D55/8D6D (task 59): only if R72 bit 4 and 1:4D32 != 0 (it is 0, so skipped and 0x1662 = 0): rombank-8 scall 8:634B (signed, 11 cols) -> ldsbw x word 0x1454; asrdw 4 -> 0x1662, added to the MBT sum (8:62B6).
  - Scale at weight 0x1454 = 512 (not traced). 0x1454 is set at 8:E796 by task 73, also gated by 1:4D32. All 0 in RUTH.
  - Role not traced yet: feature switched off by 1:4D32 = 0; the meaning of 0x1454 is not traced.
- **1:4D6E `function.f_4d6e`** (2 byte pairs, x signed): ACT factor (feature switched off by 1:4D32).
  - Code: 8:E507 (task 71; skipped when 1:4D32 = 0) call 8:26AA (in Rc6) -> R26 x fn 1:4D7C; shrw 4 -> [Re6+4] 0x1484.
  - Role not traced yet: task 71 is off (1:4D32 = 0); output 0x1484 not traced.
- **1:4D7C `function.f_4d7c`** (2 byte pairs, x signed): ECT factor (feature switched off by 1:4D32).
  - Code: 8:E511 (task 71) call 8:26AA (in Rc5) -> ml2b with fn 1:4D6E -> 0x1484.
  - Role not traced yet: as 1:4D6E.
- **1:4D36 `function.f_4d36`** (2 word pairs, x and y signed): ECT term of 0x1486 (feature switched off).
  - Code: 8:E55A (task 71, when [Re6+D] bit 0 and Rca bit 7) call 8:2713 (in R46 = Rc5 sign-extended) + fn 1:4D52 -> clip +-0x500 -> [Re6+6] 0x1486.
  - Role not traced yet: task 71 is off; 0x1486 not traced.
- **1:4D52 `function.f_4d52`** (2 word pairs, x and y signed): ACT term of 0x1486 (feature switched off).
  - Code: 8:E567 (task 71) call 8:2713 (in Rc6) -> added to fn 1:4D36 -> 0x1486.
  - Role not traced yet: as 1:4D36.
- **1:4D8A `table.t_4d8a`** (11 cols x 9 rows (from the y source [Rd2+c]), byte, 8.8 index, signed): Table 11x9 of task 71 (feature switched off).
  - Code: 8:E594 (task 71, when RPMx4 is below 1:4D2C: 8:E58D jc skips at >=) ad3w R3C,Rfa,566; call 8:634B (signed) -> R2A; the lower of R2A and 1:4DED, x 0x1484 asrdw 6 -> 0x1486.
  - Role not traced yet: task 71 is off (1:4D32 = 0); output 0x1486 not traced. All 0 in RUTH.
- **1:4DED `table.t_4ded`** (11 cols x 9 rows, byte, 8.8 index, signed): Table 11x9 vs RPM and throttle of task 71 (feature switched off).
  - Code: 8:E59F fn 1:45AC col, 8:E5A9 fn 1:4E50(0x17A) row, R38 = 11, call 8:280F (signed) -> R30; min with 1:4D8A.
  - Role not traced yet: as 1:4D8A.
- **1:4E50 `function.f_4e50`** (3 word pairs): Relative throttle to row (table 1:4DED).
  - Code: 8:E5A9 call 8:271D (in 0x17A = R79 - R7D, written 8:4868) -> R36 row of 1:4DED.
- **1:4E8C `function.f_4e8c`** (2 word pairs, x and y signed): ECT term of task 73 (feature switched off).
  - Code: 8:E7AB (task 73; skipped when 1:4D32 = 0) call 8:2713 (in Rc5) -> [Re6+FC] 0x147C.
  - Role not traced yet: task 73 is off; 0x147C not traced.
- **1:4EA8 `table.t_4ea8`** (11 cols x 9 rows (from the y source [Rd2+c]), byte, 8.8 index, signed): Table 11x9 of task 73 (feature switched off).
  - Code: 8:E7B6 ad3w R3C,Rfa,684; call 8:634B (signed) -> ldsbw -> [Re6+FE] 0x147E.
  - Role not traced yet: task 73 is off; 0x147E not traced. All 0 in RUTH.
- **1:4D32 `scalar.s_4d32`** Feature switch of tasks 59, 71 and 73 = 0 (raw): 0:8D36, 8:E4FE, 8:E78B, 8:E7C8, 8:E436: zero skips the whole feature.

## §9 Knock (task 64, 8:E0DC)

- **1:3FC4 `function.f_3fc4`** (2 byte pairs, x signed): ACT to column (knock adder 1:4050).
  - Code: 8:E0FC call 8:26AA (in Rc6) -> stb [Re0+8A] 0x110A, column byte of 1:4050 (8:E27E).
  - 0 for every ACT in RUTH.
- **1:4144 `function.f_4144`** (3 word pairs): RPM to column (knock table 1:412C).
  - Code: 8:E107 call 8:271D (in 0x176) -> stw [Re0+A4] 0x1124, column of 1:412C (8:E1FE).
- **1:3F7C `function.f_3f7c`** (5 word pairs): RPM to column (knock tables 1:408C/1:40DC).
  - Code: 8:E112 call 8:271D (in 0x176) -> stw [Re0+A6] 0x1126.
- **1:3FA4 `function.f_3fa4`** (5 word pairs): Load to row (knock tables 1:408C/1:40DC).
  - Code: 8:E11D call 8:271D (in 0x1314) -> stw [Re0+A8] 0x1128.
- **1:408C `table.t_408c`** (10 cols x <=8 rows (spacing to the next known structure), byte, 8.8 index): Knock advance limit vs RPM and load.
  - Code: 8:E18B ad3w R3C,Rf8,1A8; R38 = 10; call 8:2814 -> R3F: when Raf bit 6, 8:E1A9-E1B8 steps the retard byte [Re0+90] 0x1110 up by 1 while it is <= R3F and the count [Rec+98] 0x1718 reaches fn 1:403C << 4.
  - Raf bit 6 needs 1:3F04 = 1 (8:E134-E13B) and is cleared otherwise; 1:3F04 = 0 in RUTH, so the stepping is off and 0x1110 = 0 (8:E179). 0:2F98-2FB6 adds the signed byte 0x1110 to R81 (0.25 deg) when it is negative, and when positive only if the borderline sum won ([Rd2+37] = 2): a knock adder that recovers upwards, one count per period, to this limit (INFERENCE). All 0 in RUTH.
- **1:403C `function.f_403c`** (2 byte pairs): Knock advance recovery period vs RPM.
  - Code: 8:E199 call 8:26BA (in R46 = RPMx4 >> 7) -> shlw 4; compared with [Rec+98] 0x1718 (8:E1A3).
  - 0x1718 is in the 0x17xx timer block: each time it reaches y x 16 the knock byte 0x1110 steps up by 1 and y x 16 is taken off (8:E1BD-E1C4). Same role as GUFB function.knock_advance_rate (Knock advance recovery period vs RPM), INFERENCE.
- **1:4032 `function.f_4032`** (2 byte pairs): Knock term vs RPM (to 0x111E).
  - Code: 8:E1C9 call 8:26BA (in R46 = RPMx4 >> 7) -> shlw 7 + 1:3EFA -> [Re0+9E] 0x111E.
  - Role not traced yet: consumer of 0x111E not traced.
- **1:3FEE `function.f_3fee`** (3 word pairs): MBT margin to row (knock table 1:412C).
  - Code: 8:E202 call 8:271D (in R30 = 0x110B = MBT/32 - [0x121E], clipped 0-255, 8:E1E0-E1FA) -> row of 1:412C.
- **1:412C `table.t_412c`** (6 cols x 4 rows, byte, 8.8 index): Knock term vs RPM and MBT margin.
  - Code: 8:E20C ad3w R3C,Rf8,248; R38 = 6; call 8:2814 -> shrw 1 -> R42, subtracted from the 1:40DC term (8:E239).
  - Role not traced yet: output chain to 0x1120 not traced. All 0 in RUTH.
- **1:40DC `table.t_40dc`** (10 cols x <=8 rows (spacing to the next known structure), byte, 8.8 index): Knock term vs RPM and load (to 0x1120).
  - Code: 8:E225 ad3w R3C,Rf8,1F8; R38 = 10; call 8:2814 -> (byte << 8) >> 4 + 1:3EFC - 1:412C term, x fn 1:401A(Rc6) >> 6, x R67 -> [Re0+A0] 0x1120.
  - Role not traced yet: 0x1120 consumer not traced; rises with RPM (20..102, 254 at 7000 rpm), same in every row.
- **1:401A `function.f_401a`** (2 byte pairs, x signed): ACT factor of knock term 0x1120.
  - Code: 8:E241 call 8:26AA (in Rc6) -> ml2w with the 1:40DC term; shrdw 6.
- **1:4026 `function.f_4026`** (4 byte pairs): Knock byte vs RPM (to 0x14B9).
  - Code: 8:E25D call 8:26BA (in R46 = RPMx4 >> 7) -> stb [Re6+39] 0x14B9.
  - Role not traced yet: consumer of 0x14B9 not traced.
- **1:406E `table.t_406e`** (6 cols x 5 rows, byte, 4.4 index, signed (rows: y = [Rd2+32]; spacing allows <=5)): Knock adder vs RPM and load (to 0x110C).
  - Code: 8:E270 ad3w R3C,Rf8,18A; call 8:27FD (signed 4.4, col [Rd2+34], row [Rd2+32]) -> R44 + 1:4050 (signed saturating) -> [Re0+8C] 0x110C.
  - Role not traced yet: 0x110C consumer not traced. All 0 in RUTH.
- **1:4050 `table.t_4050`** (6 cols x 5 rows, byte, 4.4 index, signed (rows: y = [Rd2+32]; spacing allows <=5)): Knock adder vs ACT and load (to 0x110C).
  - Code: 8:E286 ad3w R3C,Rf8,16C; call 8:27FD (signed 4.4, col byte 0x110A = fn 1:3FC4(Rc6), row [Rd2+32]) -> added to 1:406E -> 0x110C.
  - Role not traced yet: as 1:406E. All 0 in RUTH.
- **1:3FFE `function.f_3ffe`** (2 word pairs): Knock word vs RPM (to 0x112C).
  - Code: 8:E2A1 call 8:271D (in 0x176) -> stw [Re0+AC] 0x112C.
  - Role not traced yet: consumer of 0x112C not traced.
- **1:3FD0 `table.t_3fd0`** (6 cols x 5 rows, byte, 4.4 index (rows: y = [Rd2+32] = fn 1:45a0 output (8:6154); spacing allows <=5)): Knock sensor minimum signal vs RPM and load.
  - Code: 8:E2AE (runs when 1:2062 = 2, RPM, load, ECT in window): A/D channel 6 read at 8:E315-E370, >> 6 -> 0x1122; 8:E383 call 8:2802 (unsigned 4.4) -> if the table byte > reading, fault count [Re0+AF] 0x112F += 1:3F05, else -= 1:3F06; count > 1:3F07 sets 0x13AF bit 0 and sets fault P0326 (8:E3D9) or P0325 (8:E3D0) by 1:3F08 (rom-scout/dtc-sites-all.txt).
  - Compared with the knock A/D value after >> 6, so table byte = reading >> 6. All 0 in RUTH: the low-signal test never counts up.
- **1:3F04 `scalar.s_3f04`** Knock advance stepping enable = 0 (raw): 8:E134-E13B: Raf bit 6 (stepping of the knock byte 0x1110) needs this byte = 1; else 0x1110 and 0x1718 are cleared (8:E172-E179).
- **1:2062 `scalar.s_2062`** Knock sensor check mode = 2 (raw): 8:E2AF: the sensor check at 8:E2AE runs only when this byte = 2; 8:3295 also indexes a descriptor table at 0x7B62 with value/2.

## §10 Torque model and torque limits (task 58: 8:F176 -> 9:30BC; routines 9:2149-9:2ED0)

- **1:5ED4 `function.f_5ed4`** (6 word pairs): RPM to column (torque-model tables).
  - Code: 8:625F, 9:219C, 9:27E8, 9:2B96, 9:379C, 9:7A94 call 8:271D (in 0x176) -> column of 1:46B6, 1:6DAC, 1:6DD0, 1:6E10, 1:3E8A.
- **1:5EB8 `function.f_5eb8`** (6 word pairs): Load to row (torque-model tables).
  - Code: 8:6269, 9:2BA2, 9:37A8, 9:7AA0 (in 0x1314) and 9:21A8 (in 0x7B6 = load, or 0x18A x 32768 / 1:3004 when 1:641E != 0, 9:214A-2166) -> row of 1:46B6, 1:6DAC, 1:6DD0, 1:3E8A.
- **1:6DAC `table.t_6dac`** (6 cols x 6 rows, byte, 8.8 index (rows: fn 1:5eb8; spacing allows <=6)): Indicated torque at MBT vs RPM and load.
  - Code: 9:21BD ad3w R3C,Rfe,9B8; R38 = 6; call 8:2814 -> ldzbw; shlw 6 -> 0x7AC, filtered (9:220C, coefficient fn 1:6DF4) into 0x7A8; also 9:37B7 (task 97, used when 1:64EB = 0; it is 1).
  - Name INFERENCE: 0x7A8 is the torque that torque-ratio limits multiply (9:2444, 9:2504, 9:25DA, 9:27D8: ratio x 0x7A8 >> 7 - 0x79E). Torque unit not traced (byte x 64 in 0x7AC).
- **1:6DD0 `table.t_6dd0`** (6 cols x 6 rows, byte, 8.8 index (rows: R26 = fn 1:5eb8 output (9:21b1); spacing allows <=6)): Torque loss vs RPM and load.
  - Code: 9:221F ad3w R3C,Rfe,9DC; call 8:2814 -> shlw 6 -> R2C, + fn 1:6D74 >> 2 + R32 (fn 1:6D90 >> 2 when R6A bit 6) + 1:6E10 << 4 -> 0x7A0, filtered into 0x79E (9:22BC); 0x774 = 0x7A8 - 0x79E.
  - Name INFERENCE: subtracted from indicated torque to give 0x774, the cap of the final torque limit at 9:2AAD.
- **1:6D74 `function.f_6d74`** (4 word pairs): Torque loss vs RPM.
  - Code: 9:222F call 8:271D (in 0x176) -> shrw 2; added to the loss sum 0x7A0.
- **1:6D90 `function.f_6d90`** (4 word pairs): Torque loss vs RPM, switched by a load flag.
  - Code: 9:218D (only when R6A bit 6) call 8:271D (in 0x176) -> shrw 2 -> R32, added to the loss sum 0x7A0 (9:2246).
  - R6A bit 6 is not traced (an accessory load such as A/C is INFERENCE only).
- **1:6E10 `table.t_6e10`** (6 cols x 6 rows, byte, 8.8 index): Torque loss vs RPM and ECT.
  - Code: 9:2266 ad3w R3C,Rfe,A1C; row fn 1:422E(Rc5) << 4, call 8:2814 -> shlw 4 -> added to the loss sum 0x7A0; 9:2806 again for 0x768.
  - Falls to 0 from 90 degC: a cold-friction term (INFERENCE).
- **1:6DF4 `function.f_6df4`** (7 word pairs): Torque filter constant vs RPM.
  - Code: 9:21F3 call 8:271D (in 0x176) -> R3A of the filters 8:27A4 at 9:220C (0x7A8) and 9:22BC (0x79E).
- **1:6E34 `function.f_6e34`** (5 word pairs): Torque ratio limit vs RPM (engine-speed limit).
  - Code: 9:24FB call 8:271D (in 0x176) -> x 0x7A8 >> 7 - 0x79E -> 0x76E, one input of the minimum at 9:2A17.
  - 128 below 6790 rpm, 54 above 6900 rpm.
- **1:6E50 `function.f_6e50`** (4 byte pairs): Torque ratio limit vs speed byte, default.
  - Code: 9:25C0 (when 0x7B9 bit 4, not R6D bit 1, gear byte 0x12CB != 6) call 8:26BA (in R32 = 0x101B, or 0x12E8 when R7D bit 6), capped at 1:6418 -> 0x788 -> x 0x7A8 >> 7 - 0x79E -> 0x764.
  - 128 up to 138, 0 from 140. 0x101B is the high byte of word 0x101A filtered at 8:3D0E-3D1A; a vehicle speed limiter is INFERENCE.
- **1:6E5E `function.f_6e5e`** (4 byte pairs): Torque ratio limit vs speed byte, gear byte 6.
  - Code: 9:259D (gear byte 0x12CB = 6) call 8:26BA (in 0x101B) -> 0x788 -> 0x764.
- **1:6E6C `function.f_6e6c`** (2 byte pairs): Torque ratio limit vs speed byte, R6D bit 1.
  - Code: 9:25B5 (R6D bit 1) call 8:26BA (in 0x101B) -> 0x788 -> 0x764.
- **1:6D66 `function.f_6d66`** (5 byte pairs): Torque ratio floor vs RPM/speed ratio.
  - Code: 9:2644 call 8:26BA (in 0x100F) -> 0x798 = the larger of it and the ratio from 0x7AA/0x7A8 (9:264D-2655 jc keeps the larger); 0x798 is a floor at 9:2744 and 9:27A8.
- **1:6CA0 `function.f_6ca0`** (8 byte pairs): Torque ratio vs limiter index.
  - Code: 9:242F (in R26 = 6), 9:28CF (in R2C = 5) and 9:2D42 (in 0x79A, the source index written at 9:2AC1) call 8:26BA -> torque-ratio floors (+1:6412) and 0x79C.
  - Role not traced yet: what each index 0-7 means is not traced.
- **1:6C94 `function.f_6c94`** (2 byte pairs, x signed): Torque ratio floor vs ECT.
  - Code: 9:2D4E and 9:2D95 call 8:26AA (in Rc5) -> the larger of it and fn 1:6CA0 (9:2D57) or 1:206A (9:2D9E) -> 0x79C.
  - 0 for every ECT in RUTH.
- **1:6C78 `function.f_6c78`** (4 word pairs): Torque term vs ratio (0x778 cap).
  - Code: 9:2C3F (in 0x2C = 0x78B) and 9:2DE7 (in 0x2C = 0x80) call 8:271D -> min with 1:3E8A byte << 8 -> 0x778 (9:2C58).
  - Role not traced yet: meaning of 0x778 not traced (it caps the mixture value at 9:7ABB).
- **1:6C6A `function.f_6c6a`** (7 byte pairs): Torque ratio vs lambda.
  - Code: in 0x2B6 (9:2CAC, 9:2EA5, 9:37C1) and scratch 0x26/0x2C (9:2C60, 9:2DFB) call 8:26BA -> divides or multiplies torque estimates (9:2CB7, 9:2E09, 9:37CA).
  - 131/128 at lambda 0.85-0.9, 125/128 at 1.05: the rich-mixture torque peak.
- **1:3E8A `table.t_3e8a`** (7 cols x 6 rows, byte, 8.8 index): Lambda limit vs RPM and load.
  - Code: 9:2BB1 (task 58) R38 = 7, call 8:2814 -> R25 -> min with fn 1:6C78 -> 0x778; 9:7AAF (task 38) min(byte << 8, 0x778) -> per-bank value stored at 9:794F into 0x120C (lambda pair whose mean is 0x2B6).
  - 128 (1.0) at low RPM and load, 141 (1.10) elsewhere. Shared with the fuel-and-transient batch (task 38).
- **1:6D04 `table.t_6d04`** (7 cols x 7 rows, byte, 8.8 index): Torque ratio limit vs 0x12BE and RPM/speed ratio, A.
  - Code: 9:2848 col fn 1:6CB4(0x12BE), row fn 1:6CDC(0x100F), R38 = 7, call 8:2814 -> x [Rd2+E6] >> 5, capped 0x80 -> R24 (9:2727 path, when 1:6425 != 0 and 0x799 != 0x80).
  - Role not traced yet: 0x12BE (written 0:ADB6) and [Rd2+E6] are not traced; the limiter it serves is not named.
- **1:6D35 `table.t_6d35`** (7 cols x 7 rows, byte, 8.8 index): Torque ratio limit vs 0x12BE and RPM/speed ratio, B.
  - Code: 9:288A same axes, call 8:2814 -> x [Rd2+E6] >> 5 -> R24 (9:2791 path).
  - Role not traced yet: as 1:6D04.
- **1:6CB4 `function.f_6cb4`** (7 word pairs, x signed): 0x12BE to column (limits 1:6D04/1:6D35).
  - Code: 9:2848, 9:288A call 8:270D (x signed, in 0x12BE) -> R34 column.
- **1:6CDC `function.f_6cdc`** (9 word pairs): RPM/speed ratio to row (limits 1:6D04/1:6D35).
  - Code: 9:2858, 9:289A call 8:271D (in R26 = 0x100F) -> R36 row.
- **1:6E76 `function.f_6e76`** (2 byte pairs, x signed): Torque ratio vs ECT (0x770 limit).
  - Code: 9:29D3 (R6E bit 6, load > 1:6456, 0x17A > 1:6460, RPM > 1:645E) call 8:26AA (in Rc5) -> R34; min with fn 1:6E82 -> x 0x7A8 - 0x79E -> 0x770.
  - 128 everywhere in RUTH.
- **1:6E82 `function.f_6e82`** (2 word pairs): Torque ratio vs RPM (0x770 limit).
  - Code: 9:2A05 call 8:271D (in 0x176) -> min with R34 -> 0x770.
  - 128 everywhere in RUTH.
- **1:6E9E `function.f_6e9e`** (2 byte pairs, x signed): Torque ratio vs byte 0x148B (0x770 limit).
  - Code: 9:294D (RPM > 1:6468) call 8:26AA (in R34 = [Re6+B] 0x148B) -> R3C -> 0x770.
  - Role not traced yet: 0x148B not traced; 128 everywhere in RUTH.
- **1:6EAC `function.f_6eac`** (5 word pairs, y signed): Torque floor vs RPM.
  - Code: 9:2A98 call 8:2718 (y signed, in 0x176) -> raises the final limit 0x76A to at least y (source index 10), 9:2AA1-2AA9.
  - -32768 (no floor) above 1100 rpm.

## §11 Misfire monitor (task 97: 8:F182 -> 9:3163; routines 9:3453, 9:5658)

- **1:69C2 `function.f_69c2`** (8 word pairs): RPM to column (misfire monitor tables).
  - Code: 9:3583, 9:39C9, 9:5801, 9:58F3, 9:59FD call 8:271D (in 0x176) -> R26/R34 column.
- **1:69A2 `function.f_69a2`** (5 word pairs): Load to row (misfire monitor tables).
  - Code: 9:3592, 9:39D5, 9:580D, 9:58FF, 9:5A09 call 8:271D (in 0x1314) -> R28/R36 row.
- **1:69EA `table.t_69ea`** (10 cols x 8 rows, byte, 8.8 index): Misfire-monitor table 1:69EA vs RPM and load.
  - Code: 9:39E4 ad3w R3C,Rfe,..; R38 = 10; call 8:2814 (cols fn 1:69C2, rows fn 1:69A2) -> R42 = byte << 8; filtered into 0xDCE (9:3A05-3A1A, filter 1:64BF) unless 1:64C1 bits.
  - Role not traced yet: the monitor's thresholds and flags are not traced to a named quantity.
- **1:6A3A `table.t_6a3a`** (10 cols x 8 rows, byte, 8.8 index): Misfire-monitor table 1:6A3A vs RPM and load.
  - Code: 9:35A4 ad3w R3C,Rfe,..; R38 = 10; call 8:2814 (cols fn 1:69C2, rows fn 1:69A2) -> byte -> 0xDF5; byte below 1:64D5 (64) sets 0xE0F bit 4 (9:35BB jc skips at >=).
  - Role not traced yet: the monitor's thresholds and flags are not traced to a named quantity.
- **1:6A8A `table.t_6a8a`** (10 cols x 8 rows, byte, 8.8 index (rows: R26/R28 hold fn 1:69c2/1:69a2 outputs (9:358f, 9:359e); spacing allows <=8)): Misfire-monitor table 1:6A8A vs RPM and load.
  - Code: 9:35D3 ad3w R3C,Rfe,..; R38 = 10; call 8:2814 (cols fn 1:69C2, rows fn 1:69A2) -> byte -> 0xDF6; byte <= 1:64D6 (64) sets 0xE0E bits 7 and 6.
  - Role not traced yet: the monitor's thresholds and flags are not traced to a named quantity.
- **1:6B7A `table.t_6b7a`** (10 cols x 8 rows, byte, 8.8 index): Misfire-monitor table 1:6B7A vs RPM and load.
  - Code: 9:581C ad3w R3C,Rfe,..; R38 = 10; call 8:2814 (cols fn 1:69C2, rows fn 1:69A2) -> word R3C compared with 1:6570 (9:582A); gate for 0x11B7 tests.
  - Role not traced yet: the monitor's thresholds and flags are not traced to a named quantity.
- **1:6BCA `table.t_6bca`** (10 cols x 8 rows, byte, 8.8 index): Misfire-monitor table 1:6BCA vs RPM and load.
  - Code: 9:590E ad3w R3C,Rfe,..; R38 = 10; call 8:2814 (cols fn 1:69C2, rows fn 1:69A2) -> compared with 1:6572 / 1:6574 (9:5918-5936) -> 0xE0D bit 7.
  - Role not traced yet: the monitor's thresholds and flags are not traced to a named quantity.
- **1:6C1A `table.t_6c1a`** (10 cols x 8 rows, byte, 8.8 index): Misfire-monitor table 1:6C1A vs RPM and load.
  - Code: 9:5A18 ad3w R3C,Rfe,..; R38 = 10; call 8:2814 (cols fn 1:69C2, rows fn 1:69A2) -> byte -> [Re0+3F] 0x11BF (9:5A22).
  - Role not traced yet: the monitor's thresholds and flags are not traced to a named quantity.
- **1:6ADA `table.t_6ada`** (10 cols x <=8 rows (spacing to the next known structure), byte, 8.8 index): Indicated torque for misfire normalisation vs RPM and load.
  - Code: 9:3790 (when 1:64EB != 0; it is 1) R38 = 10, call 8:2814 (R26/R28 = fns 1:69C2/1:69A2) -> x fn 1:6C6A(0x2B6) >> 2 x [Rd2+3B] >> 5 -> R46, x 1:6B2A >> 14 -> 0xDBE.
  - Name INFERENCE: its rows repeat 1:6DAC on a finer grid (13 13 15 ..., 22 25 26 ..., 32 35 37 ...); with 1:64EB = 0 the code reads 1:6DAC instead.
- **1:6B2A `table.t_6b2a`** (10 cols x 8 rows, byte, 8.8 index (rows: R26/R28 hold fn 1:69c2/1:69a2 outputs; spacing allows <=8)): Misfire normalisation multiplier vs RPM and load.
  - Code: 9:37F3 (when 1:64EB != 0) R38 = 10, call 8:2814 -> ml3w R3C,R46,byte<<8; shrdw 14 -> 0xDBE.
  - Role not traced yet: 0xDBE consumer not traced.
- **1:6920 `function.f_6920`** (2 word pairs, y signed): Barometric term of misfire threshold 0x5DA.
  - Code: 9:34CD call 8:2718 (y signed, in 0x89B) -> subtracted from 1:64D8 -> 0x5DA (RPM-change threshold, compared with 0x776 at 9:3531).
  - 0 in RUTH.
- **1:6938 `function.f_6938`** (3 byte pairs): Monitor gate vs torque-limit source 0x79A.
  - Code: 9:356F call 8:26BA (in 0x79A, written 9:2AC1) -> bit 0 decides 0xE0F bit 2.
  - 1 only for index 0 (no torque limit).
- **1:6962 `function.f_6962`** (6 word pairs, x signed): Misfire monitor ECT term.
  - Code: 9:363B call 8:270D (in Rc5) -> 0xDB2; + fn 1:6982 -> 0xDB6, compared with timer [Rec+C] 0x178C (9:368F).
- **1:6982 `function.f_6982`** (5 word pairs, x signed): Misfire monitor ACT term.
  - Code: 9:364C call 8:270D (in Rc6) -> 0xDB4; added to fn 1:6962 -> 0xDB6.
- **1:64EB `scalar.s_64eb`** Misfire torque table select = 1 (raw): 9:3795: non-zero reads 1:6ADA (10 columns) and 1:6B2A; zero reads 1:6DAC (6 columns).

## §12 Other sites: task 66, fn 1:391A, and two rows the census attached to task 61 by a misdecode

- **1:391A `function.f_391a`** (5 word pairs): Function of RPM above target idle.
  - Code: 8:69EC (task 77) and 9:2303 (task 58) call 8:271D (in R40 = word 0x280 - byte 0x118D x 64, floored at 0); at 9:2303 + 1:6432 is compared with 0x26E to set Rc3 bit 6; at 8:69EC it scales R34 into the idle-air path.
  - Role not traced yet: 0x280 and the outputs are in the idle-air code (fuel-and-transient and transmission-idle batches); role not traced.
- **1:3DFE `function.f_3dfe`** (6 byte pairs, x signed): Timer threshold vs start-up ECT, low (task 66).
  - Code: 8:2AE0 call 8:26AA (in 0x2DF, the ECT stored at start 8:398C) -> compared with Rc8 (timer copy of 0x17CE, 0:7329); fn 1:3DFE < Rc8 < fn 1:3E0A (8:2AE7 jleu, 8:2AF3 jc) leads to 8:2AF8.
  - Role not traced yet: what task 66 (8:2976) controls is not traced.
- **1:3E0A `function.f_3e0a`** (6 byte pairs, x signed): Timer threshold vs start-up ECT, high (task 66).
  - Code: 8:2AEC call 8:26AA (in 0x2DF) -> compared with Rc8 (8:2AF3).
  - Role not traced yet: as 1:3DFE.
- **1:4986 `function.f_4986`** (4 word pairs, x signed): Multiplier vs word 0x0A7E (routine at 8:5C0E).
  - Code: 8:5D57 call 8:270D (x signed, in 0x0A7E) -> ml2w with R42 (fns 1:4964(ECT) x 1:497C(ACT)), then x R40 -> R34.
  - Role not traced yet: not part of task 61: the census reached it through a misdecoded scall at 8:5F51 (inline bytes of 0:43CB); its routine is the Rfa block around 8:5C0E.
- **1:4ACC `function.f_4acc`** (2 word pairs): Cap vs word 0x0264 (routine at 8:5C0E).
  - Code: 8:5D8B call 8:271D (in 0x264, written 8:301D) -> R34 = min(R34, y) (8:5D92).
  - Role not traced yet: as 1:4986.

## Axes

- `b3_rpm11` (RPM, rpm): 750, 850, 1000, 1500, 2000, 2500, 3000, 3500, 4000, 5000, 6000. From fn 1:45AC (RPMx4 3000/3400/4000/16000/24000 -> 0/1/2/8/10 columns).
- `b3_load9` (Load, ): 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.75, 0.8. From fn 1:4588 (load 3277/22938/26214 -> rows 0/6/8).
- `b3_rpm6` (RPM, rpm): 1024, 2022, 3021, 4019, 5018, 6016. From fn 1:45C8 (RPMx4 high byte 16/94 -> 4.4 column 0/5.0; rpm = byte x 64).
- `b3_rpm6b` (RPM, rpm): 1024, 2022, 3021, 4019, 5018, 6016. From fn 1:480A (same breakpoints as 1:45C8, its own copy).
- `b3_load5` (Load, ): 0.1016, 0.3008, 0.5, 0.6992, 0.8984. From fn 1:45A0 (load high byte 13/115 -> 4.4 row 0/4.0; load = byte/128).
- `b3_lambda5` (Lambda, λ): 0.797, 0.852, 0.926, 1.0, 1.047. From fn 1:424A (0x2B6 102/109/128/134 -> 4.4 row 0/1/3/4; λ = byte/128).
- `b3_ect6a` (ECT, °C): -10, 0, 30, 60, 90, 120. From fn 1:423C (ECT -10/0/120 -> 4.4 column 0/1/5).
- `b3_ect6b` (ECT, °C): -10, 0, 30, 60, 90, 120. From fn 1:422E (ECT -10/0/120 -> 4.4 column 0/1/5; also 8.8 row after <<4 at 9:225A/9:27FD).
- `b3_ect7` (ECT, °C): -10, 10, 30, 40, 70, 100, 110. From fn 1:3A12 << 4 (ECT -10/30/40/100/110 -> 0/2/3/5/6).
- `b3_tmr6` (Timer 0x17DE, counts): 0, 5, 10, 20, 50, 80. From fn 1:39FE (timer 0/10/20/80 -> rows 0/2/3/5).
- `b3_rpm6t` (RPM, rpm): 720, 1500, 2500, 3500, 4500, 6000. From fn 1:5ED4 (RPMx4 2880/6000/18000/24000 -> 0/1/4/5).
- `b3_load6t` (Load, ): 0.15, 0.25, 0.35, 0.55, 0.75, 0.9. From fn 1:5EB8 (load 4915/11469/24576/29491 -> 0/2/4/5).
- `b3_idx7` (Column index, index): 0, 1, 2, 3, 4, 5, 6. From index axis: fn 1:5ED4 tops out at 5.0, so column 6 of 1:3E8A is never reached.
- `b3_rpm10m` (RPM, rpm): 600, 1500, 2500, 3000, 3500, 4000, 4500, 5000, 6000, 6500. From fn 1:69C2 (RPMx4 2400/6000/10000/20000/24000/26000 -> 0/1/2/7/8/9).
- `b3_load8m` (Load, ): 0.1, 0.15, 0.2, 0.25, 0.3, 0.35, 0.55, 0.75. From fn 1:69A2 (load 3277/11469/24576 -> 0/5/7).
- `b3_rpm10k` (RPM, rpm): 1000, 1500, 2000, 2500, 3000, 3500, 4000, 5000, 6000, 7000. From fn 1:3F7C (RPMx4 4000/16000/28000 -> 0/6/9).
- `b3_load8k` (Load, ): 0.1, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0. From fn 1:3FA4 (load 3277/13107/32768 -> 0/1/7).
- `b3_rpm6k` (RPM, rpm): 0, 1600, 3200, 4800, 6400, 8000. From fn 1:4144 (RPMx4 0/32000 -> 0/5).
- `b3_mbtdel4` (MBT minus spark, °): 0, 2, 4, 6. From fn 1:3FEE (0x110B in 0.25 deg: 0/24 -> rows 0/3).
- `b3_idx6` (Column index, index): 0, 1, 2, 3, 4, 5. From index axis: the column byte 0x110A comes from fn 1:3FC4, which is flat (0), so only column 0 is read in RUTH.
- `b3_tp9` (Relative throttle (0x017A), counts): 0, 8184, 16368, 24552, 32736, 40920, 49104, 57288, 65472. From fn 1:4E50 (0x17A 0/65472 -> rows 0/8).
- `b3_slip7` (Input 0x12BE, counts): 160, 240, 320, 640, 800, 960, 6400. From fn 1:6CB4 (0x12BE 160/320/640/960/6400 -> 0/2/3/5/6).
- `b3_idx7b` (Row index, index): 0, 1, 2, 3, 4, 5, 6. From index axis: fn 1:6CDC has a vertical step at 45 (rows 0 and 1 share x = 45), so breakpoints are not strictly ascending.
