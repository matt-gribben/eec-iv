# trace-2: ANTI (GHAJ0) census batch "fuel-and-transient", 46 lookups

Entries: `def-2.toml` (37 functions, 9 tables, 13 axes). Image ANTI.bin, calibration 9023af6ce0b5d16e.
Scripts and output: `b2/` (fdis.py: listing that skips and decodes the 4 inline bytes after the lookup
stubs 0x77E6/0x7773/0x7768/0x77DB/0x7770; L1-L3.txt listings; ab_gen.py / ab.jsonl / ab.out / ab_sum.py
A/B pokes; ab2.jsonl / ab2.out HSI2 sweep at boost and the 0xCF04 part poke; mk.py writes def-2.toml). The fragment loads in eec-bench (`--ledgers`, request `ledger`).

Labels: FACT (code, ROM bytes, run), INFERENCE (reason given). Names follow VET1 (50a1cbf8 ledger,
vet1-definition/trace-2.md) where the call site has the same shape; most of this batch is VET1's layout.

## 0. Shared facts

- Inline stub word `0xRooo`: table = [0xF0 + R] + 0x0ooo (R = 0..F, so 2 -> Rf2, 6 -> Rf6, 8 -> Rf8), then
  the input's word address. FACT (decodes match every census return address). Census inputs 0x0014,
  0x0018, 0x0030, 0x003C, 0x003E, 0x0042 are scratch registers, not RAM variables: per site
  R42 = RPM x 4 >> 7 (0x6C23), Ra7 ECT (0x80C5, 0x8125, 0x9965), Ra8 ACT (0x8692); R18/R30 = Ra8 (0x35A7,
  0x85FC); R14 = Ra7 (0x8E48); R3E = Ra8 (0x9948) or the 0x7855 ECT/ACT blend (0x90B9); R3C = 0x02F8 or
  0x041C (0x7D1A-0x7D78), byte 0x030F (0x993A); R30 = Rc7 (0x79A0).
- Short-indexed bases (signed offsets): R6a 0x0180, R6c 0x0280, R6e 0x0380, R70 0x0480, R72 0x0580
  (as VET1; FACT by the A/B stores below).
- ab.out words (part 2500 rpm / boost 4500 rpm MAF 850 / crank 200 rpm / cold 1200 rpm):
  0x02E4 26992 / 52220 / 0 / 3056; 0x02E0 16712 / 16712 / 0 / 0; 0x02F0 3294 every run; 0x02F8 2570;
  0x031C 10594 / 53451; 0x0544 23296 / 43776; 0x0382 721.

## B. HSO 6 PWM controller, 0x7915-0x7E2E (boost control, INFERENCE)

- B1 Target 0x02E4 (0x7996-0x7A33): row 0xC294(TP 0x0090), column 0x0530 (written at 0x2485 from 0xD6CC on
  RPM x 4, spark batch) -> 0xC5E0 cell << 8 (R40); x 0xC504(ECT) << 8, x 0xC512(ACT) << 8, x 0xC52A(0x0757)
  << 8, x [0x02EA] >> 10, x ramp 0x7BE7 >> 15 -> 0x02E4. FACT listing. Poke 0xC5E0 +40: 0x02E4
  26992 -> 36992 (part), 52220 -> 63157 (boost). FACT.
- B2 Measured 0x02F0: HSI2 period -> R30 = 0x065B9AAB / period (0x7EA2-0x7EAA) -> 0xD2D2 -> 0x02F8
  (0x7EB4); 0x7D1A may replace it with the filtered 0x041C; -> 0xC5C4 -> 0x02F0 (0x7935). 100 Hz gives
  X 25604 (FACT run). HSI2 sweep at boost (ab2.out): 100/140/180/220 Hz -> 0x02F8 2570/11024/22305/30980,
  0x02F0 3294/18114/37890/53098; the curve values at X = Hz x 256 are 2570/11028/22289/30.9k: X = Hz x 256, FACT. 0xD2D2 Y halved: 0x02F8 2570 -> 1285,
  0x02F0 3294 -> 1644. FACT. The curve starts at X 29412 (115 Hz) and tops at 65280 (255 Hz): the bench's
  100 Hz sits on the floor.
- B3 PI (0x7A37-0x7ABD): error 0x02E6 = target/2 - measured/2 (0x7C2E); P = error x [Rf2+32E]; integral
  0x02E2 clamped by [Rf2+336]/[Rf2+334], or [Rf2+332]/[Rf2+330] when TP > 0xC782(RPM) (0x7A70-0x7A84).
  FACT listing.
- B4 Duty 0x02E0 (0x7AD5-0x7B37): 0xC64E cell (row 0xC294 TP, column 0x0530), or 0xC71F (row
  0x02DC >> 5) when R24.0 and !Reb.1 and 0x02DC != 0xFFFF; x 0xC512-like ACT term 0xC51E << 8, + PI;
  min 0x8000. When error > [Rf2+31A] (5734) the duty is fixed at [Rf2+31E] = 16712 (51 %) and Reb.7 set
  (0x7B91, 0x7BD6): every census run sits here because 100 Hz puts the measured boost on the floor. FACT (0x02E0
  16712 = 0xC4E2). At 220 Hz (measured 53098 above target 52220) the loop closes: error 0x02E6 -439, integral
  0x02E2 64465 (negative), duty 0x02E0 16712 -> 15524, accumulator 0x02DC 0 -> 24276 (ab2.out). FACT.
- B5 Output: 0x7DA8/0x7DFA schedule set/clear through HSO table 0x5422 (cmd 0x56 set ch6, 0xC6 clear ch6)
  or 0x5432 (ch7) when Re6.4; period [Rf2+33E] x 0xCB73 -> 0x02EC, on time x 0x02E0 -> 0x02EE
  (0x7B3B-0x7B51). FACT ROM bytes. This is the 40 Hz 51 % HSO 6 output of the census.
- B5 Accumulator 0x02DC (0x7C5D-0x7CBC): when R24.0 and 0x02F0 > [Rf2+33C], 0x02DC += [0x02DA] / [Rf2+33A];
  else 0x02DC -= that / 0xC53C(0x02F0). Then with R24.0: 0xC6BC (row 0x02DC >> 5, column 0x0530) cell -> 0x02EA,
  else 0x4000. Poke 0xC6BC all 128 at boost: 0x02EA 17920 -> 32768, 0x02E4 -> 65535. FACT. 0xC53C poke
  (32 -> 64) moved nothing.
- Role INFERENCE: a closed-loop pressure controller whose input is the HSI2 frequency sensor and whose
  output is a 40 Hz PWM on HSO 6 is boost control (wastegate solenoid) on this turbo car; HSI2 is then the
  boost (MAP) sensor rather than BP (this contradicts the BP INFERENCE of GHAJ0-ANTI.md s4/s5). 0x0757 stayed
  239 through the HSI2 sweep (FACT, 3 s per point): BP is not derived from HSI2 in that time; its source is not
  traced. 0x0757 still enters as a BP-shaped multiplier (0xC52A flat).
- 0xC6BC has 9 rows of 11 (0xC71F - 0xC6BC = 99, and 0xC71F starts with different bytes); row = 0x02DC/8192
  reaches 7.99, so rows 7-8 are interpolated.

## A. Axes and normalisers

- A1 0xC2D0 (RPM x 4) -> R20/R30 column, 0xC274 (TP 0x0090) -> R22/R32 row of 0xC314 (0x81F7) and 0xC378
  (0x81D9); 0xC2D0 also gives the column of 0xC314 row 9 (R32 = 0x900) at 0x8665. VET1 A1 shape. FACT.
- A2 0xC300 (0x00B0) column, 0xC2EC (0x054E) row of 0xC3DC (0x8223, 11 columns). FACT.
- A3 0xCE3E twice: R3E = 0x7855(ECT, ACT, [Rf4+69E]) -> column, byte 0x0417 -> row of 0xCEEB (0x90DC) -> R14;
  0xCE72 (byte 0x0141) column, 0xCE5A (0x0098) row of 0xCED2 (0x9102); R14 x cell -> 0x0414. FACT.
- A4 0xCE8A (byte 0x030F via R3C) column, 0xCEB2 (ACT) row of 0xCF04 (8-byte rows, 0x995D); x 0xC8D6(ECT)
  at 0x996F; x 0xC902(0x0757) at 0x9981 -> 0x0382 (0x998D). 0xCD5A(ECT) only when Rda.2 (else 0x40),
  `ml3b R1C,R40,R38` at 0x98FA. VET1 A7/F15 shape. FACT.

## F. Curves

- F1 0xC2B4 ACT (word, Y 29020..37837 /32768): x 0x054A -> 0x04FF (0x35B1); x R16 -> 0x03C8/0x03DA (0x8606);
  x 0xC314 row-9 term -> 0x03D0 chain (0x869C). VET1 air_act_mult 0xC144 (INFERENCE role).
- F2 0xC892 RPM, flat 65535, compared with TP at 0x85B0 (sets R94.0): never set.
- F3 0xD068 ECT, flat 128: x R14 >> 7 -> 0x03D0 (0x86C1-0x86CF). VET1 fn_cb28.
- F4 0xD302 RPM (49152..57344) compared with load 0x031C at 0x8055 -> R2C.1. Use not traced.
- F5 0xDAAA ECT flat 1100 -> 0x03F6, compared with RPM x 4 at 0x80D3 (crank flag Rda.7 path); 0xDAC2 ECT flat
  1200 compared with RPM x 4 at 0x812F plus [Rfa+16]. VET1 crank_run_rpm shape; roles INFERENCE.
- F6 0xC020 MAF: GHAJ0-ANTI.md s6. F7 0xC1B0 thermistor: GHAJ0-ANTI.md s6 (A9L bytes).
- F8 0xCD6C dead time: GHAJ0-ANTI.md s6, -> 0x0306 (0x88B3). 0xD8FA (0x0757) -> 0x0329 (0x88BE), same points
  as VET1 fn_d59e.
- F9 0xD04C ECT (1843..6144) -> R14; 0xC862 (0x031C) and 0xC87A (0x031C, flat 13107) each through scall 0x8E9C
  (R38 x R14 >> 11) -> 0x0384, 0x0386. VET1 F10 shape (input 0x0312 there).
- F10 0x6C1E (gated R60.7): R42 = RPM x 4 >> 7; 0xD3D2(R42) << 7 + [Rf8+38] -> 0x0312 (flat 0); 0xD3AE(RPM x 4)
  + [Rf8+3A] -> 0x0314 (flat 10 above 1000 rpm); 0xD3A2(R42) -> Rc6. Rc7 (counter capped by table 0xD3E8,
  0x6C9D-0x6CAB) feeds 0xC560 in the boost target. Use of 0x0312/0x0314 here not traced.

## T. Tables (A/B pokes, ab.out)

- T1 0xC5E0 boost target: above (B1). T2 0xC64E base duty: all 0 in the seen row; no poke (the duty is
  held at the 51 % default on the bench). T3 0xC6BC: above (B5).
- T4 0xC314 +20 at part: 0x0544 23296 -> 28416, 0x054A 25816 -> 30656, 0x03D0 7625 -> 8699. 0xC378 +20: nothing.
- T5 0xC3DC +20 at part: 0x0548 8448 -> 12544.
- T6 0xCEEB and 0xCED2 all 64 at cold: 0x0414 0 -> 4096.
- T7 0xCF04 all 128 at crank: 0x0382 721 -> 1442; at 2500 rpm: no change (ab2.out p_cf04), so the cranking names
  are INFERENCE for the part/decel reads. 0xCD5A first Y +64 at crank: no watched word moved; its product goes to
  [R16+0x4EA] (0x9909-0x992F), outside the read window.

## Lookups seen in these routines that no census run read (gated.tsv rows)

0xC560 (Rc7, 0x79A3), 0xC5A8 (RPM, 0x79F5), 0xC584 (RPM, 0x796A), 0xD3DC (R42, 0x6C5D), 0xD3E8 (table, 0x6C94).
0xC71F (table, 0x7B01, alternative base-duty table, row 0x02DC >> 5) is in neither census.tsv nor gated.tsv:
its address is set by "ad3w R38,Rf2,55B" at 0x7B01, the case the static scan misses.
