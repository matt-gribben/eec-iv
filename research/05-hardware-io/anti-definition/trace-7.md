# ANTI (GHAJ0) open items, group 4: census gaps, gated rows, callers (trace-7)

Image ANTI.bin (v3-39262206ff495d80). Tools: eec-bench, eec-dis. Scripts are in `probes/` and
start with `g4` (helpers `g4lib.py`, `g4dis.py`). Listing: `g4-full.lst` (linear 0x2000-0xBFFF, steps over the
4-byte inline args; made by `g4full.py`; not kept). Run outputs (`*.out`, `*.txt`) were not kept.
Runs: `g4-sweep.py` (9 conditions), `g4-sweep2.py` (saved `g4-<cond>.out` with `undefined {details}`),
`g4-poke.py` (calibration pokes + a fixed drive: idle 30 s, 2500 rpm VSS 110 Hz 60 s, decel 15 s, idle VSS 0 30 s).

A second pass re-ran eight claims (`probes/g4v-*.py` with `g4vlib.py`; scripts `g4v-*.jsonl`). §9 lists the
verdicts; corrections are marked **Checked:** in the text.

## Sweep (FACT, runs)

44 gated rows are this group's (52 minus the 8 the other groups take).

| Condition | Gated rows read |
|---|---|
| idle 300 s (no VSS) | CA66, CBA2, C178 |
| cruise 2500 rpm VSS 110 Hz, 120 s | C97E, C996, CA72, CA2A, CA66, CBA2, C178, D926, D976, D910, D904, D91C |
| CID on hsi:6; hot (ad8 20); cold (ad8 950); VPWR 250; boost (HSI2 200 Hz, 4500 rpm) | nothing new (cid/hot: CA66, CBA2, C178 only) |
| EGO toggling 100/800 every 0.5 s at cruise | CA66, CBA2, C178, D926..D91C |
| decel 4000 → 3000 rpm closed throttle → 900 rpm VSS 0 | CA66, CBA2, C178, CBEE, CC32 |
| poke 0xCF43 = 3 (drive) | + DA92, DA62, DA6E |
| poke 0xCF43 = 4 or 5 (drive) | + C098, D13A, D1CA, DA92, DA62, DA6E |
| very high load: 6000 rpm, ad6 1023, ad7 1000, VSS 200 Hz (`g4-hiload.py`) | D076 (R98 = 26569) |
| ad7 (TP) = 0 or 1023 at 2500 rpm (`g4-oor.py`) | D076; Rdc = 16 |
| ad6 20 / ad8 0, 1023 / ad9 0, 1023 (`g4-oor.py`) | nothing new; Rdc = 8 / 128 / 32 |
| poke 0xC4D8 = 0 (`g4-exp.py c4d8_*`) | C0D2 |
| poke 0xCF3F = 1 (drive) | nothing new |
| poke 0xC7CE/0xC7CF = 0x7F/0x80 + WOT (`g4-exp.py re3`) | nothing new (0x0139 = 16 < 40) |
| crank 200 rpm / 150 rpm cold, 30 s | nothing new (Rdc = 0, R98 = 0) |
| HSI5 20-400 Hz at 2500 and 1500 rpm (`g4-exp.py vss`) | nothing new; 0x039B = 0.45 x Hz; R87 = 0 or 8 (bit 3 at 400 Hz), never bit 0 |

Read now: 22 of 44 (15 by conditions incl. the TP fault, 7 more by calibration pokes). 22 remain unread; each has a static gate below.

## 1. Table stub convention (FACT, 0x78A1-0x78C1): applies to every batch-3 table

`0x78B0`: offset = R33 (R32 high byte) x R34 + R31 (R30 high byte). So **R32 is the row (slow) index, R30 the
column (fast) index, R34 the column count**. `0x78A1` first shifts the 4.4 bytes R30, R32 to 8.8. Index = Y/16 for a
byte Y (or a byte Y << 4 into 0x78B0), Y/256 for a word Y into 0x78B0. Bench check (`g4-t`, `g4-decel.out`): CC52 col
8.44 = CBE2(ECT 97)/16; C223 col 0.3125 = (C124(3596) >> 4)/16 = 5/16, row 0.8125 = CD42(9558)/16 = 13/16.

trace-3 §0 took R30 as the row. Every batch-3 table therefore has its row and column **sources swapped** in the
ledger; the counts (8 x 10, 6 x 7, 6 x 10) are right because they come from ROM spacing.

| Table | Rows (R32) | Cols (R30, R34) | Ledger now |
|---|---|---|---|
| 0xCB12 ol_lambda | C15C(word 0x031E), 8 | C118(ECT/ACT blend), 10 | rows = C118, cols = C15C: swapped |
| 0xCAC2 ol_enrich | C0EA(Rbe), 8 | C118, 10 | swapped |
| 0xCC52, 0xCCA2, 0xCCF2 | C140(load 0x031C), 8 | CBE2(ECT) << 4, 10 | swapped |
| 0xC223 | CD42(load 0x031C), 8 | C124(Ra4) >> 4, 10 | swapped |
| 0xD20A, 0xD234 | D092(byte 0x0141), 6 | D0A6(ECT) << 4, 7 (R34 = 7, 0xAAFA) | swapped (batch-1 `ceil_ect7`/`ceil_row6` have it right) |
| 0xD25E isc_duty | D0B4(word 0x03A8), 6 | D0D4(word 0x0320), 10 | swapped |

## 2. Batch-3 axis breakpoints (FACT: curve bytes, inverted at each integer index)

| Axis (corrected role) | Normaliser | Input | Breakpoints, index 0..n-1 |
|---|---|---|---|
| CB12/CAC2 columns (10) | 0xC118 | ECT/ACT blend R30 (signed byte, °C INFERENCE) | -10, 0, 10, 20, 30, 40, 50, 63, 77, 90 |
| CB12 rows (8) | 0xC15C | word 0x031E | 3277, 9831, 16384, 22938, 29491, 36045, 42598, 49152 |
| CAC2 rows (8) | 0xC0EA | byte Rbe | 0, 2, 4, 12, 20, 28, 60, 255 |
| CC52/CCA2/CCF2 columns (10) | 0xCBE2 | ECT Ra7 (signed byte) | -10, 0, 10, 20, 30, 40, 50, 75, 90, 105 |
| CC52/CCA2/CCF2 rows (8) | 0xC140 | load 0x031C | 3277, 6554, 9830, 13107, 16384, 22938, 37684, 52429 |
| C223 columns (10) | 0xC124 >> 4 | Ra4 (rpm x 4) | 3300, 4100, 5800, 7500, 9200, 11467, 13733, 16000, 21400, 26800 = 825, 1025, 1450, 1875, 2300, 2867, 3433, 4000, 5350, 6700 rpm |
| C223 rows (8) | 0xCD42 | load 0x031C | 3277, 10767, 18257, 25747, 33236, 40726, 48216, 55706 |
| D20A/D234 columns (7) | 0xD0A6 << 4 | ECT Ra7 | -10, 10, 30, 40, 58, 75, 95 |
| D20A/D234 rows (6) | 0xD092 | byte 0x0141 | 0, 10, 25, 40, 110, 180 |
| D25E columns (10) | 0xD0D4 | word 0x0320 | 0, 205, 410, 819, 1638, 3277, 4096, 4915, 5324, 5734 |
| D25E rows (6) | 0xD0B4 | word 0x03A8 | 0, 16384, 19661, 22937, 26214, 32768 |
| KAM adaptive rows (8) | 0xC0F8 | load 0x031C | 4915, 6554, 9831, 13107, 16384, 22938, 29491, 32768 |

Script: `g4-bkpt.py` (points from `lookup_details`, `g4-norm.txt`). Linear between points; the index is the
fractional row/col the stub uses. Note C223's column truncates after `>> 4` (0xA0B4): 4.4 resolution.

## 3. Callers outside the batches (FACT, listing `g4-full.lst`)

- **0x9D90 (C0F8) and 0x9D86 (C124): KAM adaptive fuel correction.** 0x9D7F-0x9E37: column C124(Ra4) -> R9E,
  row C0F8(load 0x031C) -> Ra0; cell index = row x 10 + column (0x9D93), remapped through the signed-byte map
  0xCDE2 (Rf4+0x644; negative = use cell -n, 0x9E38-0x9E4E); 2 x 2 neighbouring cells from **RAM 0x0694 and
  0x06EA** ([R32+0x694], [R32+0x6EA]); interpolated with the table stub on R40/R3C; + 0x80; stored [R74+8E] =
  0x074E and [R74+90] = 0x0750 (R74 = 0x07C0, run `g4-bp`, signed short index). When R16.0 or byte 0xCF4B = 1
  (FACT: 1), 0x0750 = 0x074E (0x9E16-0x9E26). Gates: Rda.7 clear, Re6.3 set (0x9D4D-0x9D56); with R26.7 and
  0xC83E (= 0) or 0xC83F (= 1) the fixed cell [0x015C]+0x50 is used instead (0x9D59-0x9D7D). The learn side
  0x9D0E-0x9D42 counts per cell against 2 x [0xCDE2+cell]. Role: two KAM adaptive fuel-correction cell arrays
  (RAM), INFERENCE from the KAM addresses, the +0x80 centring and the learn counters.
- **0xAAE6 (D0A6) and 0xAAF7 (D092):** the column and row normalisers of the idle-air tables D20A/D234
  (R30 = D0A6(ECT) << 4, R32 = D092(byte 0x0141), R34 = 7, 0xAAE6-0xAB0C); the same two curves also give
  the spark ceiling 0xD712 (returns 0x254D, 0x255B). FACT.

## 4. Curves next to batch-3 lookups (FACT, listing; reads where stated)

| Curve | Call / stub | Input | Definition | Gate | Read? |
|---|---|---|---|---|---|
| 0xD13A | 0xAAD5, byte | R30 = min(filtered [0x0156]... R40 >> 1, 255) (0xAAB2-0xAAC6) | Idle-air base multiplier, alternative to 0xD14C: Y -> R20, x D20A/D234 cell >> 2 (0xAB0F) | R18.1 clear = R26.6 set and byte 0xCF43 > 3 (0xA9D0-0xA9DE). **FACT: 0xCF43 = 0**, so 0xD14C always | poke CF43 = 4/5: read |
| 0xC91C | 0x927B, byte signed | ECT Ra7 | Open-loop multiplier step interval vs ECT, Re1.0 set (alternative to 0xC90E): limit for counter 0x013C (0x9282) | Re1.0: needs Re1.7 and 0xCF43 = 5 and Rc9.4 set, Rc9.5 clear (0x8734-0x8742). Re1.7 is cleared when 0xCF43 = 0 (0x86E8-0x871C) | no (needs CF43 = 5 + Rc9 inputs) |
| 0xCA2A | 0x944E, byte signed | ECT Ra7 | ECT multiplier on the second open-loop table 0xCA72 (x C9AE(ACT), x R3c from 0x9556) | path 0x942A taken when Re9.2 and R26.2 (0x9396-0x939C), else the CB12 path | yes, cruise 120 s |
| 0xCCF2 (table) | 0x9F21 via 0x9FF3 | rows C140(load), cols CBE2(ECT) | Transient-fuel time constant, **rising** (0x04E6 >= 0x0236, 0x9EE7): cell x [Rf4+55] x CC32(RPM) >> 14 -> 0x04E4 | sign of 0x04E6 - 0x0236 | yes, decel run once (t 20.0 s, row 3.1, col 8.44); cells 80..240 |
| 0xCC32 | 0x9EFC, word | Ra4 | RPM multiplier on the rising time constant (pair of 0xCC12, falling) | as 0xCCF2 | yes, decel |
| 0xCBEE | 0x9EF2, byte signed | ECT Ra7 | ECT byte to R18 on the rising path; the falling path loads constant [Rf4+54] = 0xC7F2 into R18 (0x9F0C) | as 0xCCF2 | yes, decel |

## 5. Post-start standstill latch (first called the warm-idle stop; FACT, runs `g4-istop.py`, `g4-frz.py`, `g4-istop3.py`)

900 rpm warm, 30 s, `lookups` last_s:

| HSI5 | 0x04EF | Result |
|---|---|---|
| none, 1 Hz, 3 Hz | 0 | ~80 lookups (all spark, fuel, idle tables) stop at **6.33 s** |
| 10 Hz, 110 Hz | 8, 99 | they run to the end (CAC2/CB12 family reads continue at 40 Hz) |

- The stop is total for the scheduled calculation: with no VSS, 0x0238 (spark word) stays 120 (30°) and 0x032E
  stays 31130 after the stop while load goes 9558 -> 29799 and RPM 900 -> 1500; with VSS 10 Hz, 0x0238 goes
  121 -> 60 (`g4-frz.py`). HSO keeps running (SAW ch8 and injectors ch0-3 still fire in 10-12 s) on frozen values.
- After the stop LSO bit 5 toggles every 0.40 s (outputs, no-VSS run) and HSO ch7 is commanded low (0x07) 95/s
  instead of high (0x17) 41/s.
- **Gate (FACT, A/B poke): 0x2B33-0x2B3F**, `jnb B5,Rc; ldb R42,[0x04EF]; cmpb R42,[0xCFB8]; jgtu 2B19`: with
  Rc.5 set, road speed 0x04EF above byte **0xCFB8 = 4** jumps (through 0x2B19) to 0x5149; at or below it the code
  falls into 0x2B41 (calls 0x41E9). Poke 0xCFB8 = 0xFF with VSS 10 Hz (0x04EF = 8): the stop at 6.33 s returns.
  So the gate is "road speed <= 4", not exactly zero.
- **Checked: 0x5149 is not "the normal path"; it is the software restart** (trace-6 §2: RAM clear 0x0016-0x0691,
  re-init). The same compare is repeated at 0x2B7A-0x2B86 and followed by `orb R2a,20` at 0x2B88. With the
  single-step trace of trace-6 §2, 0x2B4B-0x2B88 is the entry (it sets R2a.5) and 0x2B1C-0x2B3F the exit test:
  road speed above 4 while R2a.5 is set restarts the strategy. R2a.5 selects the background list 0x226A, which
  skips the spark block, EGR and 0x80BF (trace-5 §8): that is the freeze seen here.
- **Checked: not specific to warm or idle** (`g4v-istop3`, `g4v-istop4`, `g4v-cf43`). Part load with no VSS
  (2500 rpm, TP 380) stops at 6.19 s, a cold engine (ECT ad8 700) at 6.33 s. Entry is a one-time decision about
  6.2 s after PIP starts: VSS for the first 8 s and then off never stops, VSS from 5.5 s never stops, VSS for the
  first 5 s only stops at 6.32 s, and no PIP for 10 s then 900 rpm stops at 16.09 s. It releases once VSS arrives
  (with 0xCF43 = 0, C223 reads run to 135 s in the poke drive). 0xCF43 >= 3 suppresses it through the 0x2B27 /
  0x2B6E branch on Re1.7: 0xCF43 = 3 or 4 at standstill idle keeps C223 reading to 29.98 s.
- **Checked: the undriven inputs are not the cause** (`g4v-istop2`). Every undriven A/D channel (0, 3, 4, 5, 10,
  12-15) at 0 or 1023, or the HSI pins low, leaves the stop at 6.19-6.35 s. Rdf = 0x18, so 0x2B41 does call
  0x41E9. A real car would see 0 km/h about 6 s after every start, so a "standstill idle state" reading is
  doubtful; the role (a self-test or KOER entry) stays INFERENCE and is not named in the ledger.
- The census's reads at no-VSS idle after about 6.2 s come from this latch.
- Further detail (not needed for the gate). Register diff at 6.0 / 7.5 s, no-VSS against VSS 10 Hz (`g4-regs.py`):
  R2b.5 set, R2a.5, Rd2 = 5, Rd4 = 8, Rd7 = 4, Re0.2 set, Rae.6 clear, Rb0 high byte 0, Re8.5 set. R2b.5 is tested
  at 0x4C02 next to calls of 0x4726 (self-test code-output region 0x4BF0-0x4C2E); Re0.2 is set at 0x4EEC (R27.4
  clear). INFERENCE: a self-test or diagnostic state.

## 6. Gated rows (per row: gate, condition, definition)

### Calibration bytes that disable a feature on this car (FACT: bytes; poked to read)

| Byte | Value | Rows it gates | Poke result |
|---|---|---|---|
| **0xC4D8** ([Rf2+0x314]) | 1 | C0D2: 0x8537 `cmpb R0,[Rf2+314]; jne 8544` skips the HSI2 BP routine 0x81A8 | 0 -> C0D2 read; 0x0126 = 121 at 60 and 100 Hz, 189 at 140 Hz; 0x0756 40406 / 43231 / 52545 (filtered) |
| **0xCF43** ([Rf6+0xF]) | 0 | C098 (0x878C, > 3), C0A6 (0x877C) and C91C (0x927B) via Re1 (= 5), CA38 (0x9264, >= 4), D13A (0xAAD5, > 3), D1CA/D1E6 (0xAD3A, > 3), DA92/DA62/DA6E (0xB276-0xB292, >= 3) | 4 or 5 -> C098, D13A, D1CA, DA92, DA62, DA6E; 3 -> DA92, DA62, DA6E |
| **0xD882-0xD885** ([Rfa+0x10..0x13]) | 0xFF x 4 | R87.0 (0x9051-0x9098: road-speed byte 0x039B against these four thresholds); never set. Gates CA58 (0x9565) and (other group) D802 | not poked |
| **0xC7CE/0xC7CF** ([Rf4+0x30/0x31]) | 0x00 / 0x7F | Re3.1 (0x922E-0x9238: ECT Ra7 must be > [C7CF] and < [C7CE]: empty window). Gates C9F2, CA0E, D396 and the 0x957E site of D8FA | opened (0x7F/0x80) at WOT: Re3.0 set, Re3.1 still clear: byte 0x0139 = 16 < [0xC7D0] = 40, and Rce.0 = 1 (0x922B `jb B0,Rce`) |
| **0xCF3F** ([Rf6+0xB]) | 0 | R19.0 (0xAA2C `cmpb R0,[Rf6+b]; je`), gate of CD96 (0xAB71) | 1 -> not read (R27.4 also needed, 0xAA32) |

0x0126 is the raw BP byte: 0x83D6 filters [0x0126] into [R74+96] = **0x0756**, so **0x0757 is that filtered BP**
(R74 = 0x07C0, FACT run). With 0xC4D8 = 1 it never updates from HSI2. Other writers of 0x0756 (FACT, listing):
0x7EEE-0x7EF5 stores [0x041C] ([R70+9C]) << 2 (the boost-loop pressure word) when Rad.4 is set (a BP sample from the
MAP sensor; the Rad.4 condition is not traced), and 0x7FE6 / 0x8E09-0x8E12 load the default byte [0xD048] = 239
into 0x0757 (0x8E09: when R28.7, or 0x0756 outside [0xC1E0]..[0xC1E2]). The 239 seen in every run is that default. The alternative 0x829C path (BP inferred from C2B4) also lives in
0x81A8 and is skipped.

**Checked: HSI2 does give BP on this calibration** (refutes "BP is not measured"; `g4v-bpmap2.py`, `g4v-bpmap3.py`).
0x7ED1 tests 0xC4D8; nonzero takes the 0x7F0E-0x7FC1 path. At low R66 it checks the stability of the pressure word
against [Rf6+390] / [Rf6+392] ([Rf6+390] = 0xD2C4 = 77 is the stability band of trace-4 §1; [Rf6+392] = 0xD2C6 is not decoded), sets Rad.6 and then Rad.4, and 0x7EEE-0x7EF5
stores [0x041C] << 2 to 0x0756. 0x7FE0 rejects a result at or below 0x8000 and loads the default [0xD048] (0x7FE6).
With HSI2 at 140 Hz and 5 s key-on, engine stopped: Rad = 0xD0 and 0x0756 = 44072 = 11018 x 4 = [0x041C] << 2. At
150 Hz 0x0756 = 56476 = 14119 x 4. At 90-130 Hz [0x041C] << 2 is 0x8000 or less, so the default stays. With PIP from
t = 0 the sample never happens. So HSI2 is the manifold-pressure input: it feeds the boost loop when running, and
its engine-off key-on sample becomes BP in 0x0757 (trace-4 §1). The census's 100 Hz is below the accepted range,
which is why every census run read 239.

### Rows and what they are

| Row | Call (ret) / input | Definition (listing) | Gate (FACT, listing) | Driven? |
|---|---|---|---|---|
| 0xC0D2 | 0x83BB (83C2), word; X = HSI2 Hz x 256 (0x065B9AAB / edge period, 0x83B0) | HSI2 frequency to BP byte: (Y + 0x80) >> 8 -> 0x0126, filtered to 0x0756/0x0757. Pairs (65535,63441) (41537,63441) (35414,47221) (29912,30883) (0,30883): 121 below 117 Hz, 248 at 162 Hz | 0xC4D8 = 0, then Rdc.2 clear, 0x0137 <= [0xDC9C] = 154, period >= [0xDC8A] = 1430 ticks, >= 2 edges | poke: read (above) |
| 0xD076 | 0x8513 (851A), word; R98 (airflow word: 2224 part, 9307 at ad6 1023) | **TP failure substitute**: Ra2 (TP word) = [0xC002] (16000) + Y(R98) when TP is out of range (0x851A-0x8522); Ra2 - Rca -> R90. Pairs (3584,48000) (3072,8320) (1536,5312) (512,2880) (154,0) | Rdc.4 = TP fault: 0x0118 (TP) outside [0xDB88] 3200 .. [0xDB86] 63360 (0x84EF-0x84FD); Rda.7 clear; R98 >= [0xD046] = 614 | yes: ad7 = 0 or 1023 (Rdc = 16), and ad7 1000 in g4-hiload |
| 0xDDB2 | 0x861A (8621), word; Ra4 | TP-fault substitute vs RPM: Y -> [0x03C8] and [0x03DA] (R6e+0x48, +0x5A) | Rdc.4 (TP fault) and Re0.7 (0x85E1, 0x860E; Re0.7 cleared at 0x85DE when [0x0337] < [0xC7BE] unless R94.0/R94.1/Re1.3) | no (TP fault runs: Re0.7 clear) |
| 0xC0A6 / 0xC098 | 0x877C / 0x878C, byte; ECT Ra7 | limit compared with counter [0x0343] -> R26.6 (0x8793-0x8798) | Re1.7 (needs 0xCF43 != 0), then Re1.0 -> C0A6, else 0xCF43 > 3 -> C098 | C098 by poke |
| 0xCA38 | 0x9264 (926B), word signed; ECT | Y -> [0x0158] (R6a+0xD8), the open-loop multiplier 0x0158 start value | 0xCF43 >= 4, R26.6, Re6.1 (0x924A-0x925B) | no (CF43 4 not enough: R26.6/Re6.1) |
| 0xC8B2 | 0x92C0 (92C7) and 0xB75C (B763), byte; road speed 0x04EF | road-speed threshold vs [0x0140]: at 0x92C7 part of a long enable chain; at 0xB763 sets R2E.0 | 0x92A5-0x92BD: R24.0 clear, Re9.2, R25.6, R87.0 clear, Rae.1 clear, Re3.1 clear, Rd8.7 clear, Rc1.5 clear, then Re2.7. 0xB756: Re5.4 clear, Re2.7 | no: Re2.7 needs 0x031E above C92A(ECT) = 62259; max reached 53451 (WOT), 52828 (hiload) |
| 0xC8BE | 0x92D0 (92D7), byte; 0x04EF | as C8B2, second threshold | chain above, Re2.6 | no |
| 0xDDFA | 0x955C (9563), word; load 0x031C | open-loop multiplier R3c (first choice in 0x9556) | Rd8.7 (set at 0x8C07: [0x01A4] <= [0xDD26] = 100 and ...) | no |
| 0xCA58 | 0x9568 (956F), byte; 0x04EF | open-loop multiplier R3c vs road speed (second choice) | R87.0: never (0xD882-5 = 0xFF) | cal-disabled |
| 0xC9F2, 0xCA0E, 0xD396 (+ D8FA @ 0x957E) | 0x9574/0x958D (word, Ra4), 0x9597 (byte, 0x0757) | open-loop multiplier R3c = C9F2(RPM) x D8FA(BP) (+ CA0E(RPM) x D396(BP)) (third choice) | Re3.1: empty ECT window 0xC7CE/F; also 0x0139 >= 40, Re9.2, Rce.0 clear | cal-disabled |
| 0xC190, 0xC182, 0xC19A | 0x9829, 0x9834, 0x9893, byte; R1C (scratch) | per-cylinder/per-bank terms in 0x97F6-0x98BF (stores [R16+0x32E], [R14+0x240]) | 0x981B: R18.0 / Re8.1; 0x9890: R19.0. Not traced further | no |
| 0xDDD2, 0xD9F8, 0xDA28 | 0xA658 (word, R30 = [R74+96..97] / 0x3BC), 0xA662 (0x0228), 0xA67D (0x0214) | BP-ratio terms: [0x0224] (R6c+0xA4) and R38 x 0xEF00 / BP (0xA684) | R69.2 = R69.3 ([0x0294] >> 5 vs [0xD8B6]) & R28.0 & R69.4 (0xA5C9-0xA5D5); also (Rdc & 0xE8) = 0, [0x015B] >= 0 | no |
| 0xCD96 | 0xAB83 (AB8A), word; 0x03EA | idle-air adder: Y + [Rf6+BE] -> [0x046A], added to R20 (0xAB8A-0xAB93) | R19.0 (0xCF3F != 0 and R27.4) and 0x04EF <= [0xD8D0] | cal-disabled (CF3F = 0) |
| 0xD1CA / 0xD1E6 | 0xAD6A / 0xAD73, word; R3c | decel idle-air cap (alternatives to 0xD1B6), -> R1c -> 0x0150 | R9A.0 and 0xCF43 > 3; byte 0x03E2 < [0xCFE4] -> D1CA, else D1E6 | D1CA by poke |
| 0xDA92, 0xDA62, 0xDA6E | 0xB276 (word, R98), 0xB285 (byte 0x013D), 0xB292 (byte 0x013E) | product DA92 x DA62 x DA6E -> R34, sets Re9.6 (0xB27D-0xB2A0), filtered into [0x033A] | Re7.3, Rc2 >= [0xCF98], Rdb.4/0xCF97; enabled by 0xCF43 >= 3 | by poke |
| 0xC43F (table), 0xC4B4, 0xC490 | 0xB5AD (cols C124(RPM), rows C140(load), 10 cols, Rf2+0x27B), 0xB5E4/0xB5ED (word, 0x0420) | C43F cell against [0xC206]/[0xC207] sets/clears Re6.7 (hysteresis); C4B4/C490 follow | R29.4 clear (0xB586); C4B4: Rdf.7 and Re6.7 clear | no |

Second open-loop table 0xCA72 (8 x 10): rows C996(0x031E) 26214, 29491, 32768, 36044, 39321, 42598, 45875, 52429;
columns C97E(Ra4) 1875, 2321, 2768, 3214, 3661, 4107, 4554, 5000, 5700, 6700 rpm (bench col 1.398 at 2500 rpm).

## 7. Not resolved, and why

- Rows still unread, with the gate known from the listing:
  - C9F2, CA0E, D396: cannot be read as calibrated. Besides the empty ECT window, they need 0x0139 >= [0xC7D0] = 40,
    and 0x0139 stops at [0xD326] = 16 (trace-6 §4). FACT (bytes).
  - C8B2, C8BE: Re2.7 needs 0x031E above 0xC92A(ECT) = 62259; the bench reached 53451 at WOT and 52828 in the
    high-load run.
  - C0A6, C91C: 0xCF43 = 5 with Rc9.4 set and Rc9.5 clear (trace-5 §8). Rc9 is the debounced input byte from port
    0x0930 (Rc9.7 = bit 3, Rc9.5 its complement: trace-5 §5); Rc9.4 was not mapped to a port bit.
  - CA38 (R26.6 and Re6.1 with 0xCF43 >= 4), DDB2 (Re0.7 with the TP fault), DDFA (Rd8.7 chain at 0x8BE4), C190,
    C182, C19A (R18.0 / Re8.1 / R19.0 at 0x97F6-0x98BF), DA28 (R69.2 chain), C43F, C4B4, C490 (R29.4, Rdf.7),
    D1E6 (0x03E2 >= [0xCFE4]), CD96 (R27.4 besides 0xCF3F): each needs its flag setter traced back to an input.
  - DDD2 and D9F8 were read by the trace-5 EGR pokes (0xD894, 0xD9F8).
- Roles of the outputs 0x0224, 0x033A, 0x03C8/0x03DA, R2E.0, Re6.7, Re9.6 are not traced to an actuator.
- Why [0x041C] is not monotonic below 110 Hz on the bench (90 Hz reads 15296 against 2570 at 100-110 Hz).
- What R2a.6 entry and the R2a.5 latch need on a real car (the latch would otherwise follow every standstill
  start).

Resolved since the first pass: the standstill gate (§5: the R2a.5 latch and the 0x5149 restart); what counts 0x0139
up (Re7.7, trace-6 §1).

## 8. Read rows: definitions (FACT data flow from the listing; roles INFERENCE where said)

| Row | Call (ret) | Definition | Read when |
|---|---|---|---|
| 0xCBA2 (table, 4 cols) | 0x9728 (972B) | Rows C0F8(load), cols CB62(Ra4), R34 = 4. Cell -> R1a, the divisor of R1e << 5 (capped 0xE6) -> R1c (0x972B-0x9758); replaced by [0xDB0B] when [0x015B] < 0 and [0xDB0A] != 0 (0x9708-0x9714). Cells 15..51 | idle >= 300 s, cruise, decel (any run >= ~60 s) |
| 0xC178 | 0x976C (9773), byte | Y(R1c ratio) x (R1e - R1a) << 4 / (cell(CB82) x 0xF000 / Ra4) (0x9773-0x97A6), into the per-bank word [R16+0x32A]; (0x100 - Y) when R18.0 (0x9789) | as CBA2, when Re8.0 (R27.0) clear |
| 0xCA66 | 0x96EA (96F1), byte; road speed 0x04EF | Multiplier (flat 128 = 1.0) on the signed table 0xCBC2 (Rf4+0x424, rows C0F8, cols CB62, 4 cols): Y x cell >> 7 -> [0x0308] (0x96E4-0x96F8) | as CBA2 |
| 0xD926, 0xD976 (tables, 8 x 10) | 0xA334, 0xA352 | Rows C140(load), cols C124(Ra4), R34 = 10; blended by [0x0329] (0xA33A, routine 0xA73A), + D910(BP) blend, x D904(ECT) x D91C(ACT), x [0xD894], / [0xD88D] -> byte [0x0217]; [0x0214] = R98 (airflow) x [0x0217] (0xA3AF-0xA3C9). Cells 0 at low load, to 24. Role: a desired flow as a fraction of airflow (canister purge or EGR, INFERENCE) | R28.0 (0xA305): set at 0xA2E2 when Rce.0, Rda.7 clear, no Rdc fault bits 2-7, Rdf.4, and the after-start timer 0x8099 on [0xD88E]. Cruise 120 s, EGO run |
| 0xD910 | 0xA358 (A35F), byte; BP 0x0757 | blend factor between the two tables (0 at BP >= 216, 128 at <= 212) | as D926 |
| 0xD904 / 0xD91C | 0xA365 / 0xA36F, byte signed; ECT / ACT | multipliers (flat 125, 128) | as D926 |
| 0xC97E, 0xC996, 0xCA72, 0xCA2A | §4 | second open-loop table and its normalisers | Re9.2 (after-start timer) and R26.2 |
| 0xC098 | 0x878C (8793), byte signed; ECT | limit vs counter [0x0343] -> R26.6 (flat 0) | 0xCF43 > 3 (poke) |
| 0xD1CA | 0xAD6A (AD71), word; R3c | decel idle-air cap (flat 0) -> R1c -> 0x0150 | 0xCF43 > 3 (poke), R9A.0, 0x03E2 < [0xCFE4] |
| 0xDA92, 0xDA62, 0xDA6E | §6 | product -> R34, Re9.6; DA92 vs R98 (airflow) 0 below 1229, 128 from 2765; DA62 vs byte 0x013D, DA6E vs byte 0x013E | 0xCF43 >= 3 (poke) |
| 0xD13A | §4 | idle-air base multiplier, alternative to D14C | 0xCF43 > 3 (poke) |

0xC43F (table, unread): 10 cols C124(Ra4), rows C140(load) (0xB58E-0xB5AD); cell compared with [0xC206] = 13
and [0xC207] = 0 to set/clear Re6.7 (hysteresis, 0xB5B0-0xB5C1). Cells are 0 except 128 at the high-RPM
columns of the upper rows. Gate R29.4 clear (0xB586).

## 9. Check (second pass)

| Claim | Verdict | Evidence |
|---|---|---|
| §1: 0x78B0 builds R32 x R34 + R30; every batch-3 table has row and column sources swapped | Confirmed | eec-dis 0x78A1-0x78C1. `g4v-axes-idle`, `g4v-axes-part` (lookup_details against the check's own interpolation): CB12 row 0.9375 = C15C/16, col 9.0 = C118/16; CAC2 row 2.625 = C0EA/16; CC52 row 1.914 = C140/256, col 8.4375 = CBE2/16; C223 row 0.8125 = CD42/16, col 0.3125 = (C124 >> 4)/16; D20A row 0.898 = D092/256, col 6.0 = D0A6/16; D25E row 0.727 = D0B4/256, col 4.137 = D0D4/256. Also: C118 tops out at 144 = 9 x 16 (10 breakpoints), C15C at 112 = 7 x 16 (8), C0EA has 8 |
| §2: the batch-3 breakpoints | Confirmed | `g4v-bk.py` reproduces every list |
| §5: gate 0x2B33-0x2B3F, road speed <= [0xCFB8] = 4 | Confirmed | `g4v-istop.py` (VSS 10 Hz, 0x04EF = 8): 0xCFB8 = 07 runs to 30 s, 08 or 0xFF stop at 6.34 s; 6 Hz (0x04EF = 5) with stock 4 runs; none and 3 Hz stop at 6.33 s. Stopped: 0x0238 = 120, 0x032E = 31130, R2A = 52; running R2A = 28 |
| §5: a warm-idle standstill state; the census's no-VSS warm-idle reads come from it | Weakened | Not warm- or idle-specific; a one-time decision about 6.2 s after PIP starts; 0xCF43 >= 3 suppresses it (§5) |
| §6: 0xC4D8 = 1 skips 0x81A8, so C0D2 is never read; at 0 it is; 0x0757 is filtered BP with default [0xD048] | Confirmed | ROM 0xC4D8 = 01, 0xD048 = 0xEF. `g4v-gates.py`: stock 0x0126 = 0, 0x0756 = 61184, C0D2 not read; 0xC4D8 = 0: 0x0126 121 and 0x0756 40138 at 100 Hz, 189 and 52370 at 140 Hz. Short offsets are signed (R74 = 0x07C0, +0x97 = -0x69 gives 0x0757) |
| §6: HSI2 feeds the boost loop and BP is not measured | Refuted | §6: the key-on MAP sample is BP |
| §6: 0xD882-0xD885 = 0xFF keep R87.0 clear, gating CA58 and D802 | Confirmed | Listing 0x9051-0x9098. `g4v-r87.py` (HSI5 200 Hz, 0x039B = 89, 2500 rpm): stock R87 = 0, R25 = 0xC8, neither read; 0xD884 = 0x20 and 0xD885 = 0x10 give R87 = 1 and both read 1437 times |
| §6: Rdc.4 is the TP fault; D076 the TP substitute | Confirmed | `g4v-gates.py`: tp 1023 (0x0118 = 65472) or 0 give Rdc = 16 and D076 read; R98 = 2224, Ra2 = 22659 = 16000 + 6659 (D076 between (1536, 5312) and (3072, 8320)). In range: Rdc = 0, Ra2 = 24320, D076 not read. Limits [0xDB88] = 3200, [0xDB86] = 63360. Bits 7, 5 and 3 (ECT, ACT, MAF low) were not re-run |

Also re-run: the 0xCF43 pokes reproduce with the first pass's drive (`g4v-cf43.py`: 3 reads the DA92 group 36 times,
4 or 5 also C098, D13A and D1CA). In a drive with VSS 10 Hz from the start, 0xCF43 = 3 or 4 does not read the DA92
group, so that group depends on the drive. The C7CE/C7CF window is empty in the listing (0x922E `cmpb Ra7,[C7CF];
jle` always branches for a signed byte). 0xAA2C skips the CD96 block when CF3F = 0. KAM caller 0x9D7F-0x9DED:
cell = Ra1 (C0F8 row) x 10 + R9F (C124 column), remapped through `scall 0x9E38`, arrays [R32+0x694] and
[R32+0x6EA]; 0x9DF0-0x9E37 (the +0x80 store to 0x074E/0x0750) was not re-read.

## 10. Idle-air inputs and the Re9.6 term (S1b review)

From the listing (FACT unless marked). Base pointers at run time: R6A 0x0180, R6C 0x0280,
R6E 0x0380, R70 0x0480, R72 0x0580, R74 0x07C0. Timer table 0xBA73 as in trace-6 §0.

- **R40 is the desired idle speed**, as on T4J1 and VET1: at 0xABBF-0xABD6 it is halved, clamped,
  stored to 0x015A and shifted left 6; 0xABDA stores R40 - Ra4 (RPM x 4) and 0xACE1 forms
  Ra4 - R40. The sum counts 8 rpm. It is filtered at 0x0156, toward word 0x020A when R92.5 or
  R9A.4 (0xAA89-0xAAB5).
- **0xD14C / 0xD13A** (rets 0xAAD3, 0xAADC): input R30 = R40 >> 1, capped 0xFF (0xAABB-0xAAC6),
  the desired idle speed byte, not the filter word itself.
- **0xDA58** (ret 0xA911): input byte 0x03EC, timer entries 0xBAF2 (1 s, up while Rc1.7) and
  0xBAF7 (down while Rc1.2), capped by byte 0xD8CF (0xB963-0xB96D). Rc1.7 (0xB957-0xB973): Rda.7
  (cranking) clear, Rae.7 (VPWR 0x0337 below [Rfa+5c], cleared at [Rfa+5b]) and Rce.7 (closed
  throttle). Rc1.2 (0xB978-0xB987): Rc2 at least [Rfa+5a] and VPWR at least [Rfa+5b].
- **0xD1B6, 0xD1CA, 0xD1E6** (0xAD6A-0xAD7C): input R3c = word 0x038A - R40, floored
  (0xAD4C-0xAD55). 0x038A is stored from Ra4 at 0xA8D1 on every pass except at closed throttle
  (Rce.7), where it follows RPM down and takes a rise only under the type-byte tests
  (0xA8B1-0xA8D1).
- **Re9.6 and 0xDA92 / 0xDA62 / 0xDA6E** (0xB254-0xB33D): Re9.6 is set at 0xB2A0 when the product
  is computed and cleared at 0xB2AB otherwise. Byte 0x013D: timer entry 0xBB27, 1 s while Re9.6;
  nothing else writes it, so it is the total time on since power-up. Byte 0x013E: entry 0xBB2C,
  1/8 s while Re9.6, cleared at 0xB2AE when the term is off. The product, filtered into 0x033A and
  ramped (0xB2C9-0xB31F), goes to word 0x011E, and 0xBC6B with R32 = 4 (0xB336-0xB33D) writes it
  as the width of DUCE duty output 2 (0x094A; trace-4 §5). What output 2 drives is a vehicle fact.
- **0x0538** (0xD458, 0xD75A, `axis.spk_mod5`): the commanded λ in open loop (high byte of 0x032E),
  0x80 in closed loop; trace-5 §1 traced it, and the ledger now names it so.
