# trace-2: T4J1 (CZAW0) census batch "fuel-and-transient", 51 lookups

Entries: `def-2.toml` (38 functions, 13 tables, 19 axes). Image T4J1.BIN, calibration 0893be30f0d58805.
Scripts and raw output: `b2/` (ext.py call-site extractor, ext.txt, rd_*.jsonl RAM reads, ab_part.jsonl A/B).

Labels: FACT (code, ROM bytes, run), INFERENCE (reason given).

## 0. Method and shared facts

- Function stubs 0x74AF-0x74BA (byte) and 0x7525-0x7530 (word) take 4 inline bytes: word `0xRooo`
  (table = [0xF0 + R] + 0x0ooo) and word input address. Result in R38. FACT (listing 74ba-751c).
- Base pointers (FACT, read in a run): R72 0x180, R74 0x280, R76 0x380, R78 0x480, R7A 0x580,
  R7C 0x856, R7E 0x1130; short indexed offsets are signed (store addresses agree with the bench's
  store records, e.g. [R76+AB] = 0x032B).
- RAM (FACT: values in runs; meaning INFERENCE):
  - 0x00AA word = RPM x 4 (800 rpm -> 3196, 2500 -> 10000, 4500 -> 17984).
  - 0x009A word = TP above closed x 64 (part 12800; TP 380 -> 480 counts gives 19200, +100 x 64, FACT run).
  - 0x00AD / 0x00AE signed bytes = ECT / ACT, 2 °F per count (warm 97/41, cold 13/18; A9L scale).
  - 0x0320 / 0x031E word = Load, 1/32768 (breakpoints 1638/4915/34406 = 0.05/0.15/1.05, as A9L).
  - 0x00C7 (copy 0x04F9) byte = seconds since start (24 after 25 s idle, 19 after 23 s cold run).
  - 0x0473 byte = vehicle speed (99 at 110 Hz, 135 at 150 Hz; ratio 1.36 both). Unit not traced.
  - 0x07E3 byte = 239 in every run; BP (only BP input is 159 Hz) INFERENCE, not varied.
  - 0x0015 at 0x8535 = high byte of RPMx4 x 2 = RPM / 32 (listing 852f-8535).

## A. Normalisers and axes (index outputs, Y/256 or Y/16 = row/column)

- A1 0xDC18 (ret 0x7F20, 0x83EF; input 0x00AA RPM) -> column; 0xDBDC (ret 0x7F2D; input 0x009A) -> row.
  Both feed 0xDCC0 (call 7F3B) and 0xDC5C (7F59). FACT listing 7f20-7f59.
- A2 0xDC48 (input 0x00BE) -> column, 0xDC34 (input 0x034E) -> row of 0xDD24 (call 7F85, 11 columns). FACT.
  0x00BE and 0x034E are not named (0x034E rises with MAF: idle 9272, part 17931, WOT 32579).
- A3 0xE7D8 called twice: input 0x00AE (ACT) -> column, 0x00AD (ECT) -> row of 0xE7E6 (call 83C4). FACT.
- A4 0xDB0E (input byte 0x0030 from scall 8C6D; signed, -15..120 = -30..240 °F, the A9L ect_fuel axis)
  -> column of 0xE174 and 0xE124. 0xDB52 (Load 0x0320) -> row of 0xE174 (call 89E7; 0xE282 instead when
  R2E.1). 0xDAE0 (0x00C7 seconds) -> row of 0xE124 (call 8A24). Rows 8: table spacing E124/E174/E1C4 = 80 bytes.
  The ECT meaning of the 0xDB0E input is INFERENCE (axis shape), not traced through 8C6D.
- A5 0xDFDE (RPM) -> column, 0xDFF6 (Load) -> row of 0xE0D4 (call 8A6D).
- A6 0xE1C4 (RPM) writes Ra4, 0xDAEE (Load 0x031E) writes Ra6 (FACT, 8ED7/8EE1); 8EE5 looks up 4-column
  tables with them: 0xE230 (8CF0), 0xE210 (8D30), 0xE1F0 (8D3E). 0xDB6E input = bias x 32 / amplitude (8D43-8D59).
- A7 0xE61A: input R3E = call 75A2(ECT, ACT) blend -> column; input [0x05D6] (ACT copy) -> row of 0xE6B3.
  0xE64E (0x04F9 seconds) -> column, 0xE636 (0x00A0) -> row of 0xE69A. Product -> 0x0528 (87BF-87C2).
- A8 0xE666 (byte 0x030D) -> row, 0xE67E (ACT) -> column of 0xE6CC (8F4C), result into 0x05D4 (8F65).

## F. Curves

- F1 0xD9A6 MAF: CZAW0.md s5 (code 0x20E3). Not in details_union (not hooked).
- F2 0xE548 injector offset: inline 0x47C0, input 0x032E; x 0x0D06 -> 0x0304 (7C0E-7C1B). CZAW0.md s5.
- F3 0xDF6E: ECT (0x00AD), Y 4..14; then `sjmp 7a2f`, use not traced.
- F4 0xEFE2: 0x07E3 -> 0x032B (7C26). Y 0 or 128.
- F5 0xDA1E: input 0x0118 (32768 in every run), signed Y; result returned from 0x7C91. Use not traced.
- F6 0xDAC8: input R30 = 0x9AA9065B / R18 (813C-8144); Y + 0x80, high byte -> 0x033D (814E-8152).
  0x0030 moved with the 0xDC5C and TP pokes. Y/2 poke (low byte only) showed no change: not a valid test.
- F7 0xDEF6: ACT (R42 <- 0x00AE); Y 32768 at 50 (100 °F); x 0xE7E6 x BP / 0x7780 (83DC-83E3). Density-like.
- F8 0xDEC2: ECT; x [0x07E2] / 0x7780 x [Rf4+22] -> 0x036A and 0x037E (843F-8458). 0x036A koeo 2906, idle 937.
- F9 0xDEB2 (RPM/32) -> 0x02DD; 0xDEE6 (RPM/32) x 0xDEDA (0x07E3) >> 5 -> 0x037A (8547-8557).
- F10 0xDF52: ECT, flat 164; compared after 88C4, use not traced.
- F11 0xE00E: ACT, flat 64, multiplies the λ cell (89F4). Same role as GUFB ol_fuel_act 0x9B48.
- F12 0xE08A: ECT, flat 128, multiplies the 0xE0D4 cell (8A84). As GUFB wot_fuel.
- F13 0xE01A (8BCF), 0xE032 (8C22): RPM, flat 128. 0xE032 result -> R3C, 0xFF if R39 != 0.
- F14 0xDF1A: ECT (R42 <- 0x00AD) -> R30 word; 0xDF46: 0x07E3; both into call 974E/9750 product -> 0x05D4
  (koeo 1008, cold 639, warm idle 157). 0xE536: ECT, flat 64 (8FA7). Crank-fuel meaning INFERENCE (koeo/crank/cold only).

## T. Tables

- T1 0xDC5C 10x10: poke all +20 at part -> 0x0352 21248 -> 26368 (83 -> 103 x 256). FACT. Also row 9 (0x900)
  read at 7FCE -> 0x0350 and at 83FE. 0xDCC0 (all zeros) x [0x051C]/40 subtracted (7F3E-7F5C).
- T2 0xDD24 11x9: poke +20 -> 0x0340 20224 -> 25344. FACT. Every row the same in this calibration.
- T3 0xE7E6 8x7: x BP, x fnDEF6 / 0x7780 (83C7-83E3). Higher cells when cold.
- T4 0xE174 open-loop λ (93..134 /128), 0xE124 startup Δλ subtracted (`sb2b R3f,R3b` at 8A27), decreasing with
  time since start. Shapes as GUFB ol_lambda 0x9BF0 / startup_enrichment 0x9C40.
- T5 0xE0D4: x fnE08A, x [0x015A] (8A70-8A91). Corrected in the T4J1 profile review: not all 128; the
  high-load, high-speed cells are below it (last row 102 x 7, 96, 83, 83), and the full-load λ is this
  table's cell (profile-trace.md section 8, test `t4j1_full_load_mixture_is_its_wot_table`).
- T6 0xE230 -> x fnE1E4 >> 7 -> 0x0306 (signed); 0xE210 -> 0x02F4: poke +20 moved 0x02F4 23 -> 43 (FACT);
  0xE1F0 divides it (8D43-8D49). Names follow GUFB hego_bias/hego_delay/hego_amplitude: INFERENCE (4 RPM
  columns, load rows, same order of use).
- T7 0xE6B3 (all zero) x 0xE69A -> 0x0528 (0 in every run).
- T8 0xE6CC -> 0x05D4 via 9750.

A/B script: `b2/ab_part.jsonl` (part condition, snapshot, 2 s per variant). Spark word not watched.
