# T4J1 (CZAW0-e708e5b1): what the ROM knows about forced induction

Image: `research/09-calibrations/CZAW0-e708e5b1/roms/T4J1.BIN` on the edis-e4 worktree
(sha256 d7c0e87f...2374), mapped 0x2000-0xFFFF, file offset = address - 0x2000.
Listing: the walked listing of the same image (12709 lines, the one profile-trace.md §14.1 aligned)
and `eec-dis` (linear); neither listing is kept here. Nothing was run: no cargo, no
eec-bench. Bytes come from `tools/rom.py` (dump: `b`, `w`, `t` table, `f` word function, `fb`
byte function) and `tools/inl.py` (decodes the inline arguments of the lookup calls
0x7530/0x7525/0x74AF/0x74BA: table address and input RAM word). Run from the repository root: `python3 -I emulator/docs/plans/evidence/boost/tools/rom.py
research/09-calibrations/CZAW0-e708e5b1/roms/T4J1.BIN t dc5c 10 10`.

Base registers (FACT, CZAW0.md): Rf0 D992, Rf2 DBBA, Rf4 DD88, Rf6 E6E6, Rf8 EA42, Rfa EF44,
Rfc F1DA, Rfe FD2C. RAM bases R72 0180, R74 0280, R76 0380, R78 0480, R7A 0580; **short offsets are
signed** (R76+9e = 0x031E, R76+98 = 0x0318, R76+fe = 0x037E).
Units used below: Raa = rpm x 4; Load 0x031E = 1/32768 (32768 = Load 1.0 = 776 mg of air per
cylinder by run, profile-trace §14.3); spark words and bytes in quarter degrees (0x0554 and the clamp
[0xEA52] = 200 = 50°, FACT); ECT Rad / ACT Rae 2 °F per count (INFERENCE, ledger); BP byte 0x07E3
1/8 inHg (INFERENCE, but see §2: the code normalises by 128 x 239).
Labels: FACT = bytes or listing; INFERENCE = reason given; UNKNOWN = nothing bounds it.

## 0. Summary (for the boost model)

| Question | Answer | Label |
|---|---|---|
| Load measurement | **MAF only** (ad6, curve 0xD9A6 to 5.0 V = 3556 counts); air per intake 0x037E, Load = 0x037E x 32768 / [0xDDAA] = 7169, **saturating at 0xFFFF = Load 2.0**. No speed-density path except the MAF-failure (FMEM) fallback, which uses the TP-load table | FACT |
| MAF before / after the blower | before the throttle, and the throttle sits on the blower inlet plenum with the bypass hose there, so the meter sees all air and the bypass recirculates downstream of it | INFERENCE (sources §9; the ROM cannot tell) |
| Boost / manifold pressure input | **none**. The only pressure input is BP (hsi:2 frequency), transfer 0xDAC8 saturating at 162 Hz, and the filtered BP word is **clamped to 128..240 counts (16.0..30.0 inHg)** by [0xDBC0] / [0xDBC2]: it cannot read above one atmosphere | FACT |
| Bypass / wastegate / boost output | **none driven by the ROM** for boost: the bypass is vacuum-only (source). One output switches at high load: **lso:4 on when air 0x037C >= [0xE71A] = 9227 (Load 1.29) or TP R9A >= [0xE71C] = 34560**, no hysteresis, enable [0xE718] = 1. Its harness role is UNKNOWN | FACT (logic) / UNKNOWN (role) |
| Load above 1 bar | the calibration expects it: the TP-load WOT reference row 0xDCB6 reaches **179 = Load 1.40** (3000-4000 rpm, 100 °F ACT, 29.875 inHg, hot); spark rows to **Load 1.4** (base, limit), **1.6** (MBT, adders), injection/knock-window table rows 0.9-1.3; base and limit spark fall with load right up to 1.4 (limit row 1.4: -10° at 500-1000 rpm) | FACT (bytes, the 128 = Load 1.0 scale through the code, §3) |
| Overboost / load cut | **none**: every compare on 0x031E / 0x0320 / 0x037C / 0x037E was followed (§5); none cuts fuel or spark at high load. The only cuts are the rpm limiter and the PIP floor | FACT |
| Knock control | KI on hsi:1, enabled [0xEA6F] = 1; active above Load 0.50, ECT > 186 °F, 800 rpm, synced; retard **1.5° (below 2816 rpm) to 2.0° (above 4000 rpm) per knocking PIP**, max **10°**, recovery **0.25° per 640 ms** (§6) | FACT |
| High-load fuel | open loop at Load >= 1.03 at once (hysteresis to 1.00), and after 4 s above an rpm-dependent load (0.75 .. 0.34); warm open-loop λ from 0xE0D4: at Load >= 1.05 **0.797 to 2000 rpm, 0.75 at 3000, 0.648 at 4000-5000** (AFR 11.7 / 11.0 / 9.5 at 14.64) | FACT |
| SC identity | T4J1 = F4SF-12A650-GB, 1994-95 Thunderbird SC, manual, with EGR (seller listing, §9) + ROM: WOT reference 1.40, spark to 1.4/1.6, rich WOT, lso:4 at 1.29, MAF to 1126 kg/h, no transmission control; W4D2 (named 'T-Bird SC' by [MC]) holds the same bytes at the addresses checked (§9) | FACT (bytes) / INFERENCE (identity, non-Ford sources) |

## 1. Inputs: no boost or manifold-pressure input exists

A/D scan table 0x5422 (FACT, bytes `00 18 01 | 01 0a 01 | 02 06 01 | 03 08 01 | 04 16 01 | 05 44 02 |
07 1a 01 | 08 0c 01 | 09 0e 01 | 0a 12 01 | 0b 14 01 | 0c 10 01 | ff`) plus ch6 converted directly:
every channel has a role (profile-trace §2): 0 TOT (windows open), 1 VCAL, 2 VPWR, 3 OCC, 4 EGO2/FPM,
5 EPC feedback (unused), 6 MAF, 7 TP, 8 ECT, 9 ACT, 10 NDS, 11 EGO1/STI, 12 EVP. No MAP channel.
HSI (mask 0xEF): 0 PIP, 1 KI, 2 BP, 3 unused (needs [0xE6F2] = 7, it is 0), 4 A/C, 5 VSS, 6 CID, 7 IDM.

### 1a. BP is barometric only (hsi:2)

- 0x7FFE `cmpb R0,[Rf2+a]`: [0xDBC4] = 0x01 selects the sensor path 0x80C3 (0 would infer BP from
  Load against the TP-load WOT reference at 0x8038-0x80A5: the A9L "BP at WOT" scheme, not used).
- 0x80E1-0x815E: period over Rb2 edges -> R18; `ldw R30,9aa9; ldw R32,65b; divw R30,R18`:
  0x065B9AA9 / period_ticks = Hz x 256 at the 2.4 µs tick (416667 / period x 256: calc); then
  `call 7530` with inline args 0x0136 0x0030 = **function 0xDAC8** of R30; +0x80; high byte -> 0x033D;
  filter `call 800d`.
- 0xDAC8 (FACT): x 23704 (92.6 Hz) -> 10307; 29912 (116.8 Hz) -> 30883; 35414 (138.3 Hz) -> 47221;
  41537 (162.3 Hz) -> 63441, **flat above**. High byte: 40, 120.6, 184.5, 247.8 (5.0 .. 31.0 inHg at
  1/8). 159 Hz -> 239 (29.9 inHg), the trace-3 run value.
- 0x800D-0x8037: the filtered word [0x07E2] is **clamped to max [0xDBC0] = 0xF000 and min
  [0xDBC2] = 0x8000**, i.e. BP byte 0x07E3 in 128..240 (16.0..30.0 inHg). 0x8162-0x817E: outside
  those limits (or KAM fault R28.7) it is replaced by [0xE7D2] = 0xEF (239).
- KOEO 126 window: edge interval [0xFE5C] = 1200 .. [0xFE5E] = 1861 ticks (112-174 Hz).
- Consumers of 0x07E3 are corrections only: the TP-load / air-charge-limit temperature x BP product
  (0x83CA, normalised by 0x7780 = 30592 = 128 x 239), the base-spark A/B blend weight, EGR altitude
  table 0xF05E, idle air (0xA6CB-0xA6EE). None feeds Load.
- So the plant's boost model must **not** drive BP with manifold pressure: BP stays atmospheric.

### 1b. MAF

- 0x68FF-0x6910: Vmaf 0x031A = ch6 x 0x2800 / VCAL (0x4000 = 4.0 V at VCAL 512, calc); curve
  **0xD9A6** -> 0x031C (FACT bytes): 0.4 V 32, 0.8 V 74, 1.0 V 106, 2.0 V 384, 3.0 V 1005, 3.6 V 1585,
  4.0 V 2087, 4.25 V 2382, 4.5 V 2792, 4.75 V 3133, **5.0 V 3556 (flat above)**.
- At A9L's 0.3168 kg/h per count (the unit profile-trace §14.3 checked against displacement by run;
  INFERENCE): 4.0 V = 661 kg/h, **5.0 V = 1126 kg/h**. Need at Load 1.4, 4400 rpm, 3.8 l:
  0.776 g x 1.4 x 6 x 4400/120 = 239 g/s = 860 kg/h (calc); an NA 3.8 at Load 0.9, 5000 rpm needs
  ~630 kg/h. The meter's range is sized for boost (INFERENCE).
- KOEO 158/159 (0x4400-0x4425) and KOER 159 (150-400 counts, 0x481E): MAF range checks only.

## 2. Load and air charge (0x6914-0x6AE2, 0x8388-0x8587, 0x95E9)

- Air per intake: MAF integration 0x6914-0x69AF, manifold filling / lag 0x69D5-0x6A7F, result
  **0x037E** (stored 0x6ADE). Load 0x031E = 0x037E << 15 / [0xDDAA] = 7169 with `jnv` ->
  `ldsbw R14,ff`: **saturates at 0xFFFF = Load 2.0** (0x95E9-0x95FF; also 0x8503-0x8511). So the
  module can represent 2x the NA charge of 776 mg; a boost model above Load 2.0 would read as 2.0.
- 0x0372 cap (0x6A72-0x6A7B) applies only while R9D.0. 0x838B-0x83A3: `ldw R30,[0xDDAE]` = 0xFFFA;
  `cmpw R30,R9a` (0xFFFA - TP); `jgtu` -> clear. So R9D.0 needs TP R9A >= 0xFFFA (and Raa <= [0xDDB0]
  = 0, Raa >= [0xDDB2] = 0): **unreachable, the cap never applies** (FACT).
- Scale of the WOT-reference air R38 at 0x8404-0x841D (FACT, calc): R38 = cell x R14 x 7169 >> 21
  (`norm`, `ml3w x [0xDDAA]`, `shrdw` by k + 5) = cell x 112 at R14 = 32768, i.e. **twice** the air
  of the same cell in the FMEM path (cell x 56, §3). So 0x0372 = R38 x [0xDD9C] 0xC000 >> 16 =
  **1.5 x** WOT-reference air, and 0x05C8 = R38 x [0xDD8E] 0x7333 >> 16 = **0.90 x** WOT-reference
  air. 0x6AB8-0x6ADE stores min(lagged charge, max(0x036A, 0x05C8)) to 0x037E: the filtered MAF
  charge 0x036A always passes, so this caps transient overshoot only, not steady boost (FACT for the
  code; purpose INFERENCE).
- Fuel load 0x0320: [0xE6EE] = 0x01 -> 0x0320 = 0x031E (0x855B-0x8562), no BP rescaling (FACT).

## 3. The calibration expects Load ~1.4 at WOT (TP-load table 0xDC5C)

- 10 x 10, rows TP above closed (fn 0xDBDC of R9A), cols rpm (fn 0xDC18 of Raa: 500 750 1000 1250
  1500 1750 2000 3000 4000 5000). **Row 9 (WOT, 0xDCB6): 111 125 133 143 152 160 165 179 179 175**.
  Rows 6-8 (TP 260-460 counts above closed) already reach 125-172. Subtractor 0xDCC0 all 0.
- Scale, from the code (FACT): 0x83A8-0x8422 builds R14 = tcorr(ECT, ACT) [0xE7E6, 128 = 1.0 at
  ECT 200 °F / ACT 100 °F] x BP byte x fn 0xDEF6(ACT) / 0x7780 (= 128 x 239). fn 0xDEF6 is the
  air-density ratio to 100 °F (ACT 0 °F -> 39879, 100 °F -> 32768, 250 °F -> 25821: (460+100)/(460+T),
  calc matches). So R14 = 32768 at 100 °F ACT, 29.875 inHg, hot. The WOT cell at the current rpm
  (`ldw R32,900`: row 9) times R14, `norm`, x 7169, `shrdw` by (k + 5) gives twice the air (§2);
  the product in the FMEM path 0x8470-0x8488 is air = R14 x D x 7169 / 2^30, i.e. Load = D at
  R14 = 32768, with D = 0x0350 = cell << 8. **Cell 128 = Load 1.0, so row 9 = Load 0.87 (500 rpm),
  1.12 (1250), 1.29 (2000), 1.40 (3000-4000), 1.37 (5000)** at standard conditions.
- Compare (same code family, same table role, FACT bytes): VET1 (1994 Explorer 4.0 NA) 0xC1A4 row 9
  = 100 99 99 97 94 97 99 100 100 90; ANTI (Escort Cosworth turbo) 0xC36E = 108 106 111 118 133 173
  173 168 173 160. T4J1 sits with the turbo, ~1.8x the NA engine (INFERENCE as a comparison: each
  strategy's own Load scale).
- W4D2 0xDCB6: identical row (FACT).

## 4. Load axes and cells above 1.0 (spark)

Normalisers (FACT): spark rows fn 0xEDB8 (0x031E): 4915 -> 0, 39322 -> 7, 45875 -> 8 (rows Load
0.15, 0.30 .. 1.20 step 0.15, then **1.40**); spk_load5 0xEDD0 (byte 0x031F): Load 0.40 .. **1.60**;
MBT fn 0xFAB0: 3277 -> 0, 52429 -> 5 (Load 0.1, 0.4, 0.7, 1.0, 1.3, **1.6**). VET1 (NA) tops at 0.70
and 0.90 for the same axes.

Cells (FACT bytes; base and limit signed x 0.5°, MBT unsigned x 0.25°; cols 500 750 1000 1250 1500
1750 2000 2500 3000 4000 5000 rpm):

| Row (Load) | Base A 0xEB9D | Spark limit 0xECDD |
|---|---|---|
| 1.05 (r6) | 7 10 11 13 15 16 20 23 26 28 29 | -5 -4 0 4 6 9 12 17 18 22 24 |
| 1.20 (r7) | 3 6 8 11 12 13 15 20 23 27 28 | -10 -9 -4 0 1 4 8 12 15 20 22 |
| 1.40 (r8) | 0 3 5 7 9 10 12 17 20 25 27 | -10 -10 -9 -4 -1 2 3 8 13 16 18 |

Base B 0xEC00 r8: 0 3 5 6 6 6 6 10 12 17 22. MBT 0xEE82 (rpm 500 1000 2000 3000 4000 5000): Load 1.3
2 7 14 21 26 27; Load 1.6 0 3 10 18 24 25. Ceiling 0xEE4C all 255 (63.75°, no ceiling). Spark is
min(base, limit sum) + adders (ledger note, 0x25F5-0x2630). The rows keep falling past Load 1.0:
a boost calibration (INFERENCE). W4D2's limit r8 (0xED35) is identical (FACT).

## 5. Every compare on load / air words, followed (no overboost cut)

| Site | Test | Flag / use | Bytes |
|---|---|---|---|
| 0x6ACB | 0x037E cap logic (§2) | air charge | |
| 0x7000 | 0x037E >= [0xDDA0] = 1887 (Load 0.26) | injection scheduling branch | FACT |
| 0x8852-0x8861 | 0x0320 >= [0xDDDA] + [0xDDDC] = 31457 (0.96) set, < 30474 (0.93) clear | **Re9.0** (lugging, ldflg), feeds chain item 9 only with cold ECT | FACT |
| 0x98CB-0x98F2 | load < [0xDE30] = 2949 (0.09) with rpm drop | Re8.3 (decel) | FACT |
| 0x991A-0x9932 | load <= [0xDE2C] = 983 (0.03) set, > 983 + [0xDE2E] 4751 = 5734 (0.175) clear | Reb.4 (light load) | FACT |
| 0xA531 | load vs ([0xE747] (+ [0xE748])) << 6 | idle/dashpot byte 0x015D | FACT |
| 0xD25F-0xD293 | load > fn 0xEA96(Raa) (11567 = 0.35 below 700 rpm, 0 above 730 rpm) or WOT R24.0 -> Red.7; then byte timer [0x0131] (timer entries 0xD3D2 `41 31 01 80 ed`, 0xD3D7 `45 31 01 40 ed`: counts while Red.7, down while Red.6) capped at [0xEA4A] = 16; [0xEA4B] = 1 clears it at idle | Red.7 / 0x0131 = the weight input of the spark-limit transient adder 0xED9A (weight fn 0xECB3: 64 at 0, 0 from 16). **0xED9A is all 0**: no effect | FACT |
| **0xD29F-0xD2B4** | 0x0320 >= fn 0xDF8A(ECT) = **33751 (1.03)** set, < 33751 - [0xDDE0] 983 = 32768 (1.00) clear | **Rec.6** -> closed-loop chain item 10: open loop at once ([0xDDDE] = 0) | FACT |
| **0xD2B7-0xD2DF** | 0x0320 >= fn 0xDFA6(rpm): 24576 (0.75) <= 1750 rpm, 22118 (0.675) 2000, 13763 (0.42) 3000, 11141 (0.34) >= 4000; clear 983 lower | Reb.2; **Rec.4 = Reb.2 and R26.2** -> chain item 11: open loop after [0xDDDF] = 32 (4 s) | FACT |
| 0xD2E2-0xD2FE | load <= fn 0xDFC2 = 1409 (0.043) set, > 1901 clear | R29.0 (closed throttle) | FACT |
| 0xD6F7-0xD710 | load < [0xEA5C] 29491 (0.90) set, > [0xEA5A] 32768 (1.0) clear | R2D.5 (tip-in retard armed, §6) | FACT |
| 0xD71C-0xD729 | load > [0xEA62] = 16384 (0.50) | knock control active (§6) | FACT |
| **0xD06E-0xD07E** | air 0x037C >= [0xE71A] = 9227 (9227/7169 = **Load 1.29**) (not cranking) or TP R9A >= [0xE71C] = 34560 | **lso:4 on** (R46.4), else off; enable [0xE718] = 1. With the enable at 0 the routine returns at 0xD069 (`df 1b`, je 0xD086 ret) before either write, so R46.4 keeps its last state (frozen, not off) | FACT |

No compare sets an injection-cut or spark-cut flag. Cuts exist only in the rpm limiter (R4D.3 /
R9D.4, 0x63B0-0x63D7) and the PIP floor (profile-trace §9). A boosted plant that over-boosts will
not see the module react except through knock retard.

## 6. Knock control (FACT unless marked)

- Input: hsi:1 handler 0x56C7-0x56E6: on an edge, if [0xEA6F] != 0 and ([0x0316] x Rc4) >> 16 >
  [0x0314] (a window test; [0x0316] = fn 0xE572(Raa) = 36045 flat), set R4C.5 and R2E.0. The PIP
  handler 0x64B5-0x64C1 turns R4C.5 into **R4C.2 = knock this PIP**. R2E.0 feeds only KOER 225.
- Active (R4C.0), 0xD713-0xD74B: Rad > [0xEA64] = 0x5D (93: 186 °F), Raa > [0xEA5E] = 3200
  (800 rpm), Load 0x031E > [0xEA62] = 16384 (**0.50**), [0xEA6F] = 1, R2E.6 (synced). Otherwise the
  retard 0x0318 and the timer 0x0584 are zeroed.
- Retard, in the spark routine 0x66EC-0x671A: when R4C.0, PIP high, R4C.2, Rcd = 0 and Raa <
  [0xEA60] = 20000 (5000 rpm): **0x0318 -= [0x0299]**, floor **[0xEA56] = 0xD8 = -40 (-10°)**.
  [0x0299] = byte fn **0xEB0C**(rpm/32) (0xD621-0xD66A): x 88 (2816 rpm) -> 6, x 125 (4000 rpm) -> 8:
  **1.5° to 2.0° per knocking PIP**.
- Recovery 0xD679-0xD6AF: timer **0x0584** counts 1/1024 s while R4C.0 (timer table entry at
  0xD428 `23 84 05 01 4c`: word, 1/1024 s rate, conditional on R4C.0). Each time it passes
  [0xDE48] = 640 (0.625 s) it loses 640 and 0x0318 += 1: **+0.25° per 0.625 s** (10° in 25 s).
- Spark = Rc2 + 0x0318 + Rcd (0x673E-0x6747), then clamped [0xEA51] = 0 .. [0xEA52] = 200 (0..50°):
  the module never commands spark after TDC, so the negative cells in §4 clip at 0°.
- Tip-in retard Rcd (0x671E-0x673B): on R2D.6, Rcd = [0xEA57] = 0xB0 (-80, **-20°**), decaying
  +[0xEA58] = 1 (0.25°) per spark event. R2D.6 (0xD6B0-0xD6F4): rise of Ra8 over its filtered value
  0x0312 > [0xEA54] = 2560 with Rad > [0xEA65] = 90 (180 °F), Raa < [0xEA66] = 28000 (7000 rpm) and
  R2D.5 (Load came from below 0.90). **Ra8 = TP**: its only writer 0x797B stores [0x011A] (ch7, TP)
  or a substitute (0x7930-0x797B); 2560 = 40 A/D counts x 64. So a fast throttle opening from light
  load retards 20°, recovering 0.25° per spark event.
- **hso:9** (table 0x544A) is scheduled only by 0xD5A2-0xD5D9, which returns at once when [0xEA6F]
  = 0; its edge times use 0x030E = fn 0xEB18(rpm)<<7 + [0xEA68] (0x8000) and 0x0310 = table
  **0xEB22** (rows Load 0.5, 0.7, 0.9, 1.0, 1.1, 1.2, 1.3 via fn 0xEAF0; cols rpm 0..5500 via 0xEAC4;
  all rows 105 105 95 80 77 71 63 60 65 70 75) + [0xEA6A] = 20. INFERENCE: hso:9 is the knock
  sensing window and 0xEB22 its length (the ledger names 0xEB22 'injection timing', also INFERENCE).
- The plant has a knock model (`knock_tau_mult`); for boost it must produce KI edges on hsi:1 for
  the module to retard. The module's response bounds are the numbers above.

## 7. High-load fuel (FACT unless marked)

- Open-loop path 0x89B1: if Ref.2 (warm-up timer done) and R26.2 -> **WOT/warm table 0xE0D4**
  (0x8A4F), else the open-loop table 0xE174 minus startup 0xE124. R26.2 (0x8815-0x8844): ECT Rad >=
  [0xDDD3] = 90 (180 °F, Re2.7, hysteresis [0xDDD5] = 10) for more than [0xDDD4] = 1 count of
  [0x013A]. The table is **not** gated by throttle: it is the warm open-loop λ wherever open loop.
- 0xE0D4 (x 1/128; rows Load 0.05, 0.15, .. 0.90, **1.05 and above** (fn 0xDFF6 on 0x0320 saturates
  at 34406); cols rpm 500 750 1000 1250 1500 1750 2000 3000 4000 5000):
  r5 (0.75) 128x6 113 96 87 87; r6 (0.90) 109x7 96 83 83; **r7 (>=1.05) 102x7 96 83 83**
  -> λ 0.797 (11.7:1) to 2000 rpm, 0.750 at 3000, **0.648 (9.5:1) at 4000-5000**.
  Multipliers: fn 0xE08A(ECT) flat 128 and fn 0xE00E(ACT) flat 64 (no temperature term), [0x015A]
  (ramps to 0x100), [0xDDFC] = 256.
- The 1.05 top of the λ axes is the normaliser saturating, so every load above 1.05 uses row 7; it is
  not evidence for an NA engine (it corrects profile-trace §10 / the engine file's 'Against').
- Open loop starts at Load >= 1.03 (Rec.6, §5), after 4 s above the rpm curve (Rec.4), or at WOT
  R24.0: TP R9A > [0xEF52] + [0xEF4E] = 33536 (524 counts above closed), off <= 32000 (0x772C-0x7747).
- `routines_t4j1_wot_pull` (emulator/tests/engine_t4j1.rs) reads λ 0.70 with 373 kg/h at 5445 rpm:
  103.6 g/s / (5445/120 x 6) = 381 mg per intake = **Load ≈ 0.49** (calc, 776 mg = 1.0). At >= 4000
  rpm, rows 3 (0.45) and 4 (0.60) of 0xE0D4 hold 97 and 90: λ 0.76 .. 0.70. The table alone gives
  the 0.70; the NA plant only reaches half load there (FACT bytes, calc).
- 0xE174 (cold path) r7 (>=1.05): 77 86 95 102 x7 by ECT -30..240 °F.
- W4D2 0xE0D4 r6-r7: identical except r6 col 6 (102 vs 109) (FACT).

## 8. Outputs: no modulated boost output; one on/off high-load output of unknown role

| Output | Driven by | Boost-related | Label |
|---|---|---|---|
| hso:0-5 | injectors | no | FACT |
| hso:6, hso:7, DCO3 | fans (OCC 564/562/563) | no | FACT |
| hso:8 | SAW | no | FACT |
| hso:9 | knock window, only with [0xEA6F] != 0 (§6) | knock only | FACT (gate), role INFERENCE |
| lso:0 | AIR bypass, not driven: [0xE722] = 0 takes 0xA7F3 (R25.6 set, lso:0 untouched) | no | FACT |
| lso:1, lso:2 | shift solenoids, only [0xE6F2] = 7 (= 0) | no | FACT |
| lso:3 | Rbd.1 (0xCCA6-0xCCC5), set from fault/FMEM flags R9E/R9F gated per bit by [0xF3CF..0xF3DE] (Rfc+0x1F5..0x204, 0xCCC9-0xCD72), routine enabled by [0xF3D1] (Rfc+0x1F7) | no (a fault-lamp shape) | FACT (inputs), role INFERENCE |
| **lso:4** | **air >= Load 1.29 or TP >= 34560**, enable [0xE718] = 1 (0xD065-0xD086); no OCC test | **the only high-load switch** | FACT logic; role UNKNOWN |
| lso:5 | STO | no | FACT |
| lso:6 | 0xCFFD-0xD04E: on when hot (Rad > [0xE795] = 125, 250 °F), rpm outside a window, KOER, < [0xE791] = 5 s since start, TP-timed WOT window; the A/C cut-out (WAC) shape, as VET1's lso:6 WAC | no | FACT (inputs), role INFERENCE |
| lso:7 | fuel pump | no | FACT |
| DCO0, 1, 2 | ISC, EVR, CANP | no | FACT / INFERENCE (ISC) |
| DCO4 | duty 0x0260 from 0xC650-0xC882 (vehicle speed 0x05B6, set-speed, resume, TP shapes) | no (speed-control shape) | INFERENCE |
| DCO5-7 | period 2777 in 0xD51E-0xD522, no `call d587` caller and no other writer found | unused | FACT (search) |
| VFS 0x0963 | [0x0236] when Re7.4 (transmission) | no | FACT |

lso:4 elsewhere (FACT, other ledgers): VET1 TAB (never on), ANY1 shift solenoid 3-4, GUFB/A9L
SCVNT; none has T4J1's load/TP logic, so no alignment names it. Candidates (unverified, INFERENCE
only): a high-speed fuel-pump relay or another boost-dependent relay of the Super Coupe harness.
Searches for a 1994-95 SC pinout or a two-speed pump found nothing. For the plant, show lso:4 as an
indicator, not as an actuator.

## 9. SC identity

ROM (FACT bytes; reading INFERENCE): WOT reference Load 1.40 (§3), spark rows to 1.4/1.6 with
falling cells (§4), WOT λ 0.65 at 4000-5000 rpm (§7), lso:4 at Load 1.29 (§5), MAF to ~1126 kg/h
(§1b), knock control (§6), no transmission control ([0xE6F1] = 3, [0xE6F2] = 0). W4D2 has the same
bytes at 0xDCB6, 0xE718-0xE71D, 0xEA6F, 0xED35, 0xDDAA (FACT, this session); its MAF curve Ys are
T4J1's / 1.2 (its 2.0 µs tick, profile-trace §14.5) and 0xE0D4 r6 col 6 is 102 (T4J1 109).

Sources:
- [S-TBSC] https://www.tbscshop.com/eec-iv-1994-1995-thunderbird-sc-manual-trans-t4j1-with-egr-f4sf-12a650-gb/
  (fetched 2026-11-25): title "EEC-IV 1994 1995 Thunderbird SC Manual Trans T4J1 with EGR
  F4SF-12A650-GB"; "Compatible with: 1994 - 1995 Ford Thunderbird with Supercharged 3.8L". A Super
  Coupe parts seller, not Ford: catch code T4J1 -> **F4SF-12A650-GB** -> 1994-95 Thunderbird SC,
  manual. The same title appears on an eBay listing https://www.ebay.com/itm/254970756114 (search
  result title only, not fetched), and a search summary of the TCCoA thread
  https://www.tccoa.com/threads/west-coast-region-thunderbird-supercoupe-parts-authority.130962/
  (not fetched: redirect to a gated host) gives "EEC-IV EEC calibration code T4J1 -- '94-'95 5speed
  (f4sf-12a650-gb)". This agrees with the ROM (manual, EGR on DCO1) and with
  [WTB]'s manual-only-on-SC. Label: FACT for what the seller states; INFERENCE that it is right
  (one non-Ford source).
- [S-WTB] https://en.wikipedia.org/wiki/Ford_Thunderbird_(tenth_generation) (fetched): "supercharged
  and intercooled version of the 3.8 L OHV V6"; "When running at a maximum of 5,600 rpm, the
  supercharger provided 12 psi of boost" (1989-93); 1994: "The Eaton M90 roots-type supercharger was
  given a larger, square style inlet", "larger fuel injectors", "an increase in compression to
  8.5:1", 230 hp at 4,400 rpm, 330 lb-ft at 2,500 rpm; M5R2 "(1989–1995 Super Coupe only)";
  "base V6 Thunderbirds and Super Coupes continued to use the older EEC-IV".
- [S-BYP] https://2carpros.com/questions/ford-thunderbird-1993-ford-thunderbird-1993-38-t-bird-stuck-on-vac--484270
  (fetched; a forum reply quoting diagnosis text for a 1993 Thunderbird SC): "Ensure actuator rod
  rests against lever stop when vacuum is less than 3 in. Hg. Actuator rod should be fully open
  (horizontal) when vacuum is greater than 8 in. Hg."; "Low Boost: By-pass actuator not closing".
  No solenoid named. So the bypass is a vacuum actuator: closed below 3 inHg vacuum, fully open
  above 8 inHg vacuum (FACT as quoted; that 1994-95 is the same: INFERENCE).
- [S-WSM89] https://workshop-manuals.com/ford/thunderbird/v6-232_3.8l_sc/powertrain_management/fuel_delivery_and_air_induction/upper_intake_manifold_-_intake_air_plenum/component_information/service_and_repair/
  (fetched, 1989 SC): "Remove plenum and throttle body assembly as a unit"; "Slide plenum into bypass
  hose"; electrical connections at TP sensor, idle air bypass valve and EGR transducer; no solenoid.
  The throttle body sits on the blower inlet plenum, with the bypass hose at that plenum
  (INFERENCE: throttle -> blower -> manifold, bypass from manifold back to the blower inlet, so the
  MAF upstream of the throttle meters all air and the bypass does not recirculate through it).
- BBK 70 mm throttle body instructions for the 1989-95 SC (JEGS PDF
  https://www.jegs.com/InstallationInstructions/100/129/129-1715_i.pdf, 403 on fetch; text seen only
  in a search summary): ACT sensor in the inlet tube between the air box and the throttle body.
  Where ACT sits is **UNKNOWN** (that snippet is unverified). The ROM bounds what it expects: the
  spark-limit ACT adder 0xED5E (x 0.5°: 26 29.5 31.5 33 34 34.5° by rpm) is weighted by fn 0xECCF of
  ACT (signed: 0 at <= 100 °F, -25/128 at 150 °F, -31/128 at 200 °F, -39/128 at 250-254 °F), i.e. up
  to ~8° less spark limit at 200 °F and ~10° at 250 °F (FACT bytes; the 2 °F unit INFERENCE). The
  calibration acts on ACT up to 250 °F, which fits charge air after the blower better than inlet-tube
  air, but heat soak can also reach there (INFERENCE either way).

Hardware still UNKNOWN (nothing found): M90 drive ratio / pulley size for 1994-95, intercooler
effectiveness and placement, boost at each rpm. Bounded only by [S-WTB] 12 psi at 5600 rpm (1989-93)
and by the ROM's own WOT reference (Load 1.40 at 3000-4000 rpm, 1.29 at 2000, 1.12 at 1250).

## 10. What this means for the boost model on T4J1 (INFERENCE)

- Drive only the MAF with the post-throttle mass flow (the meter sees blower air). Load up to 2.0 is
  representable; the module expects ~1.3-1.4 at full load from 2000 rpm.
- Keep BP atmospheric (its clamp stops at 30.0 inHg). ACT placement is UNKNOWN (§9): pick one and
  label it; the ROM's ACT retard reaches to 250 °F.
- Bypass: vacuum-only, closed below 3 inHg manifold vacuum, open above 8 inHg (S-BYP): no ROM output.
- lso:4 should be visible as an indicator (driven signal), switching at Load 1.29 / TP 34560.
- The module answers boost only through open-loop enrichment (0xE0D4), the spark tables' high-load
  rows and knock retard (max 10°); it has no overboost protection.
- The engine file's induction note 'Against: the WOT lambda and HEGO tables' load axes stop at 1.05'
  is answered by §7 (saturation).
