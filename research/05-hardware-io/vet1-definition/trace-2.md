# trace-2: VET1 (50a1cbf8) census batch "fuel-and-transient", 56 lookups

Entries: `def-2.toml` (39 functions, 17 tables, 17 axes). Image VET1.BIN, calibration c3b5207f2db9a993.
Scripts and raw output: `b2/` (ext.py call-site extractor, ext.txt; inl.py inline-argument dump; rd_gen.py /
rd.jsonl / rd.out RAM reads per condition; ab_gen.py / ab.jsonl / ab.out A/B pokes at part load).

Labels: FACT (code, ROM bytes, run), INFERENCE (reason given). Names follow T4J1 (CZAW0-e708e5b1 ledger,
t4j1-definition/trace-2.md) where the call site has the same shape; the code layout of this batch is the
T4J1 one almost routine for routine.

## 0. Method and shared facts

- Function stubs (0x76E0-0x76EB byte, 0x7753-0x775E word) take 4 inline bytes after the call: word `0xRooo`
  (table = [0xF0 + R] + 0x0ooo) and the word address of the input. Result in R38. FACT (inl.py: e.g. 0x3132
  `bc 43 a4 00` = Rf4+0x3BC = 0xC724, input 0x00A4).
- Base pointers (short indexed offsets are signed): R6a 0x0180, R6c 0x0280, R6e 0x0380, R70 0x0480,
  R72 0x0580. FACT: stores at [R72+c4] = 0x0544, [R6a+da] = 0x015A, [R70+98] = 0x0418, [R6e+48] = 0x03C8
  match the bench store records.
- RAM (rd.out; values FACT, meaning INFERENCE unless said):
  - 0x00A4 word = RPM x 4 (900 rpm 3600, 2500 10001, 4500 17998). FACT.
  - 0x00A7 / 0x00A8 signed bytes = ECT / ACT, 2 °F per count (warm 97/41, cold 13/18; the A9L thermistor
    curve 0xC0E0, edis-native/VET1.md s5). ECT/ACT split INFERENCE (A9L layout).
  - 0x0090 word = TP above closed x 64: TP 380 -> 12800, TP 920 -> 47360 (closed 180). FACT run.
  - 0x0312 and 0x0314 (= 0x0420) words rise with load (idle 3643/5189, part 3652/4990, WOT 13220/20172);
    1/32768 Load scale as T4J1 0x0320/0x031E: INFERENCE. Which one is the fuel Load is not traced.
  - 0x00C0 byte = seconds since start (24 after 25 s idle, 20 after 23 s cold run). FACT.
  - 0x0257 byte = vehicle speed (99 at 110 Hz, 135 at 150 Hz; same ratio as T4J1 0x0473). Unit not traced.
  - 0x0757 byte = 224, 210 at WOT (T4J1's 0x07E3 BP analogue is 239 in every run). VET1 has no BP input,
    so this may be an inferred barometer: INFERENCE, not traced.
  - 0x00B2 (16640/24320/32384) and 0x054E (17711/24397/32768) idle/part/WOT: the T4J1 0x00BE / 0x034E pair.
  - 0x041D byte = ACT copy (41 warm, 18 cold). 0x0098 word rises with load (547/1523/9932).

## A. Normalisers and axes (Y/256 or Y/16 = row/column)

- A1 0xC160 (input 0x00A4 RPM) -> R20/R30 column; 0xC124 (input 0x0090 TP) -> R22/R32 row of 0xC208 (call
  79D2) and 0xC1A4 (79F0). 0xC160 also gives the column at 7EF5 (0xC1A4 row 9 read, 7F04). FACT listing
  79b0-79f0, 7ef5-7f04. Axis tpl_rpm = 800..5000 rpm, tpl_row = 0..750 A/D counts (breakpoints x 0.25, /64).
- A2 0xC190 (input 0x00B2) -> column, 0xC17C (input 0x054E) -> row of 0xC26C (call 7A1C, 11 columns). FACT.
- A3 0xC724 (RPM) -> R9e column, 0xC028 (input 0x0312) -> Ra0 row of the three 4-column tables 0xC784
  (8DA8), 0xC764 (8DEE), 0xC744 (8E06). FACT 8d8d-8e06. Same three lookups at 0x3136-0x314E (spark-side code:
  0xC744 cell x 0xF000 / Ra4 at 314E-3155; use not traced).
- A4 0xC048 (input byte 0x0030, ECT-shaped -20..254 °F) -> column of 0xC6D4 (8A71) and 0xC684 (8AAE).
  0xC08C (input 0x0314) -> row of 0xC6D4 (call 7819, byte row). 0xC01A (input 0x00C0 seconds) -> row of 0xC684.
  0xC01A is also read at 0x9779 (x16 -> 0x0032, a table call at 9788; other batch).
- A5 0xC930 called twice: input R3E (= call 77CD(ECT, ACT, [Rf4+5C6]) blend, 8844-884F) -> column; input
  byte 0x041D (ACT copy) -> row of 0xC9C9 (8872), result R14. FACT 8844-8875.
- A6 0xC964 (input byte 0x013D, R42 at 8878) -> column, 0xC94C (input 0x0098) -> row of 0xC9B0 (8898);
  R14 (0xC9C9 cell) x cell -> 0x0418 (889B-889E). FACT.
- A7 0xC97C (input byte 0x030B via R3C, 9004) -> column, 0xC994 (input R3E, signed, not traced) -> row of
  0xC9E2 (9027). FACT 9004-9027. Note: column/row order is the reverse of T4J1's 0xE6CC.
- A8 0xCFFA (input 0x0090 TP) -> R1e column, 0xD0EE (input 0x0420) -> R1a row of the 0xB835/0xB853 calls
  (B82C-B853). Table address set by the caller (not in the 10 instructions); cells go to 0x0706 via [R40++].

## F. Curves

- F1 0xBE22 MAF: edis-native/VET1.md s5 (Rf0+0x22 at 0x830C, inline search). Units as T4J1 0xD9A6 (INFERENCE).
  Top pair [20480, 2983] (T4J1 3556, A9L 2637).
- F2 0xC892 injector offset: input VPWR byte 0x0329 (255 in every run), Y x 0x0D06 (80EF) -> 0x0302 (208 for
  Y 16, FACT run). Same constant as T4J1 (0x0D06), so T4J1's 0.03125 ms scale is reused: INFERENCE.
- F3 0xC144 ACT (Ra8 into R18/R30/R42), Y 29491..37354 /32768: x [0x054A] (7AEC; [0x0312] x 0x77AE / it ->
  0x0554), x (0xC1A4 row-9 cell x [R74+95] x [Rf4+E] / 0xEF00) -> 0x03C8 (7F07-7F58), x [0x054A] at 3619
  (-> 0x04BE). Air-charge multiplier vs ACT as T4J1 0xDEF6: INFERENCE (shape and use).
- F4 0xD74E ECT (R42 <- Ra7 at 790C), Y 320..1200 compared with RPM x 4 (7916), plus [Rfa+16] hysteresis,
  sets/clears Rdc bit 2. Y/4 = 80..300 rpm: crank-to-run speed vs ECT, INFERENCE.
- F5 0xCB36 RPM, Y 0 (flat), compared with byte Rc3 at 7986; read only at WOT. Use not traced.
- F6 0xC48E (ACT) and 0xC49A (ECT), signed byte Y 0, summed into R3C (7E87-7E93), then x ([0x03C2]/2 -
  [0x03C4]/2) >> 8 (7E96-7EB5). Zero in this calibration.
- F7 0xCB28 ECT, flat 128: x R14 >> 7 -> 0x03C8 (7F4A-7F58).
- F8 0xBE9A ECT, Y 3..28 compared with Rc4 (7FCE), sets R26 bit 6.
- F9 0xD59E input byte 0x0757, Y 128 above 216, 0 below 212 -> 0x031F (80FE). 0x031F = 0 at WOT (0x0757 210),
  128 otherwise (FACT run). Same shape as T4J1 fn_efe2 (0x07E3 -> 0x032B).
- F10 0xCB0C ECT, flat 2048 (85AC); 0xC46E (0x0312) and 0xC47E (0x0312) each go through scall 8620 with it,
  -> 0x0374 and 0x0376 (85BD-85CC); 0xC432 (RPM) x [R74+95] / 0xEF (85D7-85DE), and again at A7B4 (-> 0x03DA).
- F11 0xC570 ACT, flat 64, multiplies the 0xC6D4 cell (8A93). As T4J1 ol_fuel_act 0xE00E / GUFB 0x9B48.
- F12 0xC5FA ECT -> 0x015A word (8958), read once (cold, at start); 0x015A x the startup Δλ (8ACD-8AD7).
  0xC4DE ECT compared with byte 0x0138 (8963); when passed, 0x015A steps +1 towards 256 (8969-8975).
  So 0xC5FA = start value, 0xC4DE = step interval of the startup-enrichment multiplier: INFERENCE (code shape).
- F13 0xC57C (RPM, flat 128) -> 8C8D `sjmp 8ce0`; 0xC594 (RPM, Y 102..148, WOT only) -> R3C, 0xFF if R39 != 0
  (8CE0-8CE8). As T4J1 0xE01A / 0xE032.
- F14 0xC628 vehicle speed (0x0257), flat 128: x 0xC784 cell (signed) >> 7 -> 0x0304 (8DAB-8DBC).
  0xC0A8 input R1C = [R1E] << 5 / amplitude cell, clamped 0xE6 (8E0C-8E22); as T4J1 hego_ramp_mult 0xDB6E.
- F15 0xC880 ECT, flat 96: `ml3b R1c,R40,R38` (8FC4). 0xC4B2 ECT (R42 <- Ra7 at 902F), Y 1180..37356, x the
  0xC9E2 cell (9039) -> 0x0372. Read only koeo/crank/cold. Cranking fuel names as T4J1 F14: INFERENCE.

## T. Tables

- T1 0xC1A4 10x10: poke all +20 at part -> 0x0544 15616 -> 20736 (61 -> 81 x 256), 0x054A 18867 -> 23573,
  0x03C8 8255 -> 9923. FACT (ab.out). Row 9 (0x900) read at 7A65 and 7F04. 0xC208 cell x [0x0214] / 40
  subtracted (79D5-79F6); poke +20 at part moved nothing (FACT; multiplier byte not read).
- T2 0xC26C 11x9: poke +20 at part -> 0x0548 21760 -> 25088, 0x054A 18867 -> 19372. FACT.
- T3 0xC6D4 8x10 open-loop λ (105..128 /128); 0xC684 8x10 startup Δλ subtracted (`sb2b R3f,R3b` at 8AC6),
  falling with time since start. Poke -20 on 0xC6D4 at part moved nothing (closed loop): FACT. Shapes as T4J1
  0xE174 / 0xE124 and GUFB ol_lambda / startup_enrichment. Row count 8: tables 80 bytes apart (0xC684, 0xC6D4,
  0xC724).
- T4 0xC784 (signed, call 7825) x 0xC628 >> 7 -> 0x0304; 0xC764 -> 0x0146 (8DF4, idle 55, part 77);
  0xC744 divides (8E12). 8 rows of 4 (32 bytes apart). Names as T4J1 hego_bias / hego_delay /
  hego_amplitude: INFERENCE (same order of use, RPM x load axes).
- T5 0xC9C9 5x5 x 0xC9B0 5x5 -> 0x0418 (0 in every run; 0xC9B0 row 0 col 0 in all runs). As T4J1
  afterstart_temp / afterstart_time.
- T6 0xC9E2 5x5 all 64 -> x 0xC4B2 (902A-9039). As T4J1 crank_act (1/64 x).
- T7 0xD026, 0xD058, 0xD08A, 0xD0BC (50 bytes apart), 0xBEE0, 0xBF44: 10 TP columns (CFFA), rows by 0x0420
  (D0EE); cells rise with TP (60..240). 0xD026/0xD058/0xD0BC/0xBEE0/0xBF44 via B835 (-> R3B x R14, compared
  with R1C at B846) and B853 (stored to 0x0706 via [R40++]); 0xD08A only in part/decel. Read back by the
  0x94B8 routine. Role not traced. INFERENCE candidate: TP-scheduled transmission (shift/TCC) speeds, as cells
  rise with throttle and 0x94B8 is outside the fuel code; not tested.

A/B script: `b2/ab.jsonl` (part condition, snapshot, 2 s per variant).
