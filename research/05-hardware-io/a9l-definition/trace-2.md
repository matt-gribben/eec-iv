# A9L (GUFB) batch 2: fuel and transient — trace and poke evidence

Companion to `trace-2.toml`, which held the ready-to-paste ledger entries; they are merged into `research/09-calibrations/GUFB/ledger.toml` and the batch file was not kept.
Scope: the 31 census rows of batch B (`census.tsv`, batch `B-fuel`). Image: openeec A9L.bin
(sha256 b65e5384…7b42e). Listing: `emulator/testdata/A9L_lst.txt`, cited by CPU address.

Labels follow ledger-format.md §3: FACT (read from code or ROM bytes, or shown by a run),
INFERENCE (deduced, reason given), UNKNOWN, CONFLICT (two sources disagree).

## 1. Verdicts

"Run" is the poke run of §3 that shows the effect. Most predictions were written from the listing
arithmetic before the run. Worked out after the run: the ldrow (B3) and tprow (B14) figures, which
were recomputed for the bytes actually poked (an addressing slip, said where it happened); the bias
mean shift and the Enpip1 values 150 and 55 (B6); and the min(Anpip, Enpip) jump scaling (B6),
which was read from the listing to explain the jump sizes. "XDF" is the community definition
(INFERENCE until checked); "confirmed" means the code agrees with its title, axis role and
equation, "corrected" means the code shows something else.

| # | Address | Ledger id | What the code does (FACT) | Run (predicted → seen) | XDF |
|---|---|---|---|---|---|
| B1 | 0x8CD2 fn | `function.ect_fuel_scale` | ECT → 4.4 column of 9BF0, 9C40, 9CE8, 9D38 | cold/ectcol: column 4.6875 → 4.6875 | confirmed |
| B2 | 0x8D16 fn | `function.perload_scale` | Perload → 4.4 row of 9BF0 (and 9069) | cold/perrow: row 2.454 → 2.4375 (truncated to 1/16) | confirmed |
| B3 | 0x8CB2 fn | `function.adapt_load_scale`, `axis.load_adaptive` | Load → 8.8 row of 9BA0 and of the adaptive cells | warm/ldrow: 9BA0 row 1.115 → 1.113 | confirmed |
| B4 | 0x9148 fn | `function.inj_load_scale`, `axis.load_inj` | Load → 4.4 row of 9160 | warm/injrow: row 1.0625 → 1.0625 | confirmed |
| B5 | 0x9B10 fn | `function.hego_rpm_scale`, `axis.hego_rpm` | Rpmx4 → 8.8 column of the three HEGO tables | hego/rpmcol3: column 3.0, Bias 2 → 2 | confirmed |
| B6 | 0x9DC8 tbl | `table.hego_bias` | signed bias, Bias 0x194 | hego/bias20: Bias 20 → 20; mean λ +0.0098 → +0.0095 | confirmed (X/2048 λ) |
| B6 | 0x9DA8 tbl | `table.hego_amplitude` | ramp and jump size | hego/amp34: ramp 1243 → 1204 counts/s; jumps about ×2 | confirmed (X/512 λ) |
| B6 | 0x9D88 tbl | `table.hego_delay` | expected PIPs to the HEGO; ramp divisor | hego/delay80: Enpip1 80 → 80; ramp halves | corrected: unit is rev, not rev/s |
| B6 | 0x8D6E fn | `function.hego_ramp_mult` | ramp multiplier: Y on the ramp going the bias's way, 256 − Y the other | hego/ramp192: ramp 932/311 → 900/292 counts/s | confirmed (Y scale traced: 128 = 1.0) |
| B6 | 0x8D78 fn | `function.hego_jump_mult` | jump multiplier, unbiased side | hego/jump342half: rich-going jumps halve | confirmed |
| B6 | 0x8D86 fn | `function.hego_jump_mult_bias` | jump multiplier, bias side | hego/jump344half: lean-going jumps halve | confirmed |
| B6 | 0x8D90 fn | `function.hego_delay_mult` | multiplies the expected PIP count (16 = 1.0) | hego/fn346x2: Enpip1 80 → 80 | confirmed (Y scale traced: 16 = 1.0) |
| B7 | 0x8C9E fn | `function.tar_scale` | Tar → 4.4 column of 91CB | accel/tarcol: column 1.5 → 1.5 | title confirmed; X unit corrected (Tar, not deg/s) |
| B7 | 0x8CA8 fn | `function.ect_accel_scale` | ECT → 4.4 row of 91CB | accel/ectrow: row 5.0625 → 5.0625 | confirmed |
| B7 | 0x91C1 fn | `function.accel_tp` | Aefuel multiplier vs TP (128 = 1.0) | accel/tp_half: Aefuel 2 → 2 | confirmed; X is counts/4, not volts |
| B7 | 0x8DA6 fn | `function.accel_bp` | Aefuel multiplier vs Bp (128 = 1.0) | accel/bp64: Aefuel 2 → 2 | confirmed |
| B9 | 0x9CAC fn | `function.hl_perload` | Perload threshold for the high-load open-loop timer | warm/hl1000: Hltmr_Off 0, Hltmr counts, Clflg 0 after 2 s | confirmed |
| B10 | 0x9CE8 tbl | `table.tf_surface_fuel` | surface-fuel target (× Mteisf/2) | tf/isf40: Eftr 8 → 7-8; tfcruise/isf40: Fuelflow1 +72 → +72 | confirmed; unit is a mass (lb), not lb/min |
| B10 | 0x9D38 tbl | `table.tf_time_constant` | time constant (× Mteftc ÷ 2 Kft) | tf/isf40_tau2: Eftr 4 → 4, slower | confirmed X/8 s; "X/32" rejected |
| B11 | 0x8C18 fn | `function.lammul_step_time` | Lammul step period vs ECT | warm/lammul: 1 step per 2 passes → 2; y50: 3 → 3 | corrected: 1/1024 s, not s |
| B12 | 0x9E00 | `table.adaptive_cells`, `axis.adapt_row` | cell map: own cell / borrowed cell / learn rate | warm/kam_borrow: Kamrf1 288 → 288 | confirmed |
| B13 | 0x9204 fn | `function.air_charge_max` | clip on the per-PIP air charge Archi | air37/clip4000: Archi 4000, Load 4691 → 4691 | confirmed |
| B14 | 0x90C6 fn | `function.tp_maf_scale`, `axis.tp_maf` | TP above closed → 8.8 row of 9102 | maf/tprow: row 0.818 → 0.8164 | confirmed; X is counts × 64 |
| B14 | 0x9102 tbl | `table.maf_fail_air` | failed-MAF air charge | maf/cell10: Archg +1285 → +1286 | confirmed (X/131072 lb) |
| B15 | 0x922C fn | `function.inj_breakpoint` | injector slope breakpoint | warm/bp0: Bgful1 +90 → +91 | Y confirmed; X corrected (Vbat × 16, not /4096) |
| B16 | 0x9862 fn | `function.crank_pw_time` | cranking PW multiplier (16384 = 1.0) vs Crktmr | crank/half: Bgful1 ×0.5 → 1487 → 743 | confirmed X/8 s; Y scale traced |
| B17 | 0x989E fn | `function.undsp_fuel` | underspeed fuel multiplier (64 = 1.0) | undsp/half: Fuelflow1 ×0.5 → 440 → 220 | confirmed |
| B18 | 0x9B54 fn | `function.ct_drive_fuel` | open-loop λ multiplier, closed throttle, Dndsup, EGO cold | ctdrive/m96: Lambse1 ×0.750 → ×0.750 | confirmed |
| B18 | 0x9B6C fn | `function.ct_neutral_fuel` | open-loop λ multiplier, closed throttle, neutral | cold/ctneu96: ×0.748 → ×0.741 | confirmed |
| B19 | 0x91B9 | `scalar.inj_firing_order` | sequence position → cylinder | inj/order: bank 2 lean, stall | confirmed (1-3-7-2-6-5-4-8) |
| B19 | 0x91B0 (+1..8) | `scalar.inj_output_port` | cylinder → Fuelpw1 or Fuelpw2 | inj/kam_swap: rich bank swaps | confirmed (bytes at 0x91B1-0x91B8) |

All 31 are FACT for address, layout, input, consumer and condition. Physical units that rest on the
research's mass units (Archg 2⁻²⁴ lb, Fuelflow 1/8192 lb/min) stay INFERENCE, as the ledger already
labels them. Nothing in batch B is left UNKNOWN except Tar's physical unit (B7).

Supporting scalars in the toml (read in the same expressions): 0x9AB3, 0x9AB4, Alpha 0x9000,
Frctae 0x900B, Aetar 0x900A, Gaclmult 0x9002 (a word), Mteisf 0x9011, Mteftc 0x9012, Kft 0x900C,
Meftra 0x9014, Meftrd 0x9015, Tfctm 0x9010, Numpr 0x8FE1, Olmtd1 0x8FE2, Cthin 0x8FE0, HLODH 0x9A9E.

Not pasted, but found and needed by the merge:
- 8CDE (axis.rpm) and 8CFA (axis.load) are batch A's. They are also the columns of 9102 and of the
  adaptive cells (8CDE), and the rows of 9CE8, 9D38 (>> 4) and the three HEGO tables (8CFA).
- The existing `table.accel_enrichment` (0x91CB) can now carry an absolute scale (B7, B8).

## 2. Method

- **Binary**: the census build (`a9ldef/target/release/eec-bench`), not rebuilt. The repo, its
  worktrees, emulator/src and emulator/ui were not touched.
- **RAM bases**: R72 = 0x0180, R74 = 0x027E, R76 = 0x037A (listing 2162-216a). Short offsets are
  signed bytes, so [R74+de] = 0x025C (Load), [R72+c5] = 0x0145 (Lugtmr, as the ledger has it),
  [R74+80] = 0x01FE (Bp, as the ledger has it). RAM used here: Lambse1 0x020A, Bias 0x0194,
  Enpip1 0x0268, Anpip1 R9C, Clflg 0x0210, Olflg Ree.2, Aisf 0x0294, Eftr R9E, Eftrff 0x0188,
  Aefuel 0x018C, Aeftrff 0x03A2, Tar 0x029E, Archg 0x0252, Archi 0x0256, Air37 0x03A6,
  Archcor 0x03B3, Injdly 0x0180, Bgful1 0x0394, Fuelflow1 0x0234, Fuelpw1/2 0x0206/0x0208,
  Lammul 0x0168, Multmr 0x0147, Crktmr 0x014F, Hltmr 0x014C, Hltmr_Off R29.0, Kamrf1/2
  0x07B4/0x07B6, KAM cells 0x0704 (bank 1) and 0x075A (bank 2), Isflag 0x016B, Refflg Rec.3,
  Ra1 (b7 Cranking, b2 Undsp), R26 (b0 Imfmflg, b2 Nflg, b6 Dndsup).
- **Background pass**: 21.4 ms at warm idle (FACT: Tslamu1 0x0274 steps by 8928 IO ticks of
  2.4 µs between Sub11 calls, and Lambse1 by 14 counts per call on a ramp; run ramp_dt in §7). Several results below are
  per pass.
- **Poke runs**: one eec-bench process per run. The setup lines bring the engine plant to the
  condition, then `snapshot`; each arm is `restore` + its `poke_cal` (or `write_ram`) + the same
  sampling (run Δt, read RAM) + `lookups` + `engine`. The machine is deterministic, so the base arm
  and a poke arm differ only by the poke. A null result is never used: for every entry the code reads through a
  lookup routine, each arm's `lookups` shows it read in the window (counts in §4). 0x9E00, 0x91B9
  and 0x91B1-0x91B8 are indexed directly (no hook); their evidence is the RAM or plant effect.
- **Closed loop** is reached about 60 s after a warm start (Clflg = 1), so the HEGO runs wait for
  it (`wait until closed-loop`).
- **Listing pseudo-code**: SAD's text after a `jc` that follows a `cmp` states the body's condition
  the wrong way round at 4240 ("if (R38 > Perload)") and 4491 ("if (R3c > [R14+9c])"). The
  instructions were read, not the text: `cmp a,b; jc x` jumps when a ≥ b. B6 and B9 depend on it,
  and both runs agree with the instruction reading.

## 3. Runs

The exact request lines of every run are in §7 (setup, snapshot, each arm's pokes, the sampling
pattern). Run names used in the toml and below:
hego, cold, tf, warm, accel (env `CENSUS_AD=0:512`), maf (env `CENSUS_AD=6:0`), air37, inj,
crank, undsp, ctdrive (env `CENSUS_NDS=450`), tfcruise. The environment variable applies to the
whole process, so it is the same in every arm.

## 4. Entries

### B1. 0x8CD2 fuel ECT column scaler (FACT)

- Listing: 452c `R32 = 0x8CD2`; 4531 `R36 = [9AB3]`; 4535 Sub14; 4537 `asrw R34,7`; 453a
  `subyteLU` (X signed, Y unsigned); 453d `R30 = R38` (column, 4.4) → 4557 `UTabLu16` on 9BF0.
  The same at 4569-457a with [9AB4] for 9C40, and at 4fa4-4fb6 with Alpha [9000] for 9CE8/9D38.
- Sub14 (46e8-46ff): `R34 = w·ACT + (127 − w)·ECT + ECT` = `w·ACT + (128 − w)·ECT`, then `>> 7`:
  an ACT/ECT blend with weight w/128 on ACT. All three weights are 0 in A9L, so the input is ECT.
- Bytes: (127,144) (120,144) (−15,0) (−128,0): −30 °F → column 0, 240 °F → column 9 (16 per
  column). Matches the ledger's axis.ect_fuel.
- Run cold/ectcol (Y of the (−15,0) pair → 32): ECT 37 (74 °F). Predicted column
  (32 + 112·52/135)/16 = 4.69 → 75/16 = 4.6875. Seen: 9BF0, 9C40, 9CE8 and 9D38 all at column
  4.6875 (base 3.4375 = 55/16, 144·52/135 = 55.5). Lambse1 25096 → 25579 (the hotter
  column has leaner cells). Lookups 628 (9BF0) in both arms.

### B2. 0x8D16 Perload row scaler (FACT)

- Listing: 4540 `R32 = 0x8D16`, 4545 `R34 = Perload` (0x0260), 4549 UUWordLu, 454c `R32 = R38`
  (low byte, 4.4 row) → 4557 UTabLu16 9BF0. Also 463f-464e: the same normaliser shifted `<< 4`
  (8.8) for the MFA fuel table 9069 (batch C/never read).
- Bytes give Perload 0.075 … 0.90, as axis.perload.
- Run cold/perrow (Y at X 4915 16 → 32): Perload 8635; predicted (32 + 3720·16/8192)/16 = 2.454 →
  39/16 = 2.4375. Seen 2.4375 (base 1.875 = 30/16). Lambse1 25096 → 24855.

### B3. 0x8CB2 adaptive and backflow Load row scaler (FACT); axis.load_adaptive

- Listing: 3eb5-3ec1 (Load_Calc: Nrmrld for 9BA0, 8.8 row with UTabLookUp, 10 columns);
  4769-4775 (Adapt?: learning row Rowtbu); 4979-4985 (Sub16: row of the 2 × 2 KAM interpolation).
- CONFLICT on the source only (already in the census): the ledger's axis.load cites fn8CFA for
  9BA0. Bytes of 8CB2 equal those of 8CFA in A9L, so values agree. The toml adds axis
  load_adaptive and the commented block moves table.maf_backflow to it.
- Run warm/ldrow: the poke set Y of the (19661,1536) pair to 512 (the pair intended was the next
  one; the prediction was made for the poke actually applied). Load 5160: predicted
  (256 + 1883·256/16384)/256 = 1.115; seen 1.113 (base 1.574). Archcor stayed 128 (those cells are
  128).

### B4. 0x9148 injector-timing Load row scaler (FACT); axis.load_inj

- Listing: 4d41-4d4d, `ldb R32,R38` takes the low byte as a 4.4 row; 4d58 UTabLu16 9160 (10 columns).
  Columns: 4d30-4d3e, fn8CDE `>> 4`.
- CONFLICT on source only, as B3; the toml adds axis load_inj.
- Run warm/injrow (Y at 19661 96 → 32): Load 5177; predicted 16 + 1900·16/16384 = 17.86 → 17/16 =
  1.0625; seen 1.0625 (base 25/16 = 1.5625). Injdly unchanged (22528 = 88 × 256): the cells there
  are all 88.

### B5. 0x9B10 HEGO RPM column scaler (FACT); axis.hego_rpm

- Listing 4366-4371: `R32 = Rfc+92` (0x9B10), Rpmx4, UUWordLu → Nrmces; 4374-4380 Ldscale (8CFA)
  → Nrmrld; then 9DC8 (4391, STabLookup, signed), 9DA8 (43b2), 9D88 (43c6), all with R34 = 4
  columns.
- Bytes (12000,768) (3600,256) (2800,0): columns at 700, 900, (1950), 3000 rpm.
- Run hego/rpmcol3 (all Y 768): column 0 → 3.0; Bias 0 → 2. Predicted: row 1.57, column 3 cells
  4 (row 1) and 0 (row 2) → 4 − 0.57·4 = 1.7 → 2.

### B6. HEGO closed-loop group (FACT)

Callers: Calc_Fuel_ratio 42c6 runs only in closed loop (4b30: Sub13 when Olflg, else 42c6), and
calls Sub11 once per bank (R16 = 0 then 2; Lambse1 0x020A / Lambse2 0x020C).

Sub11 arithmetic (4366-44fd), all in Lambse counts (32768 = λ 1.0):
- `Bias = T9DC8` (signed), `a = T9DA8`, `d = T9D88`; `x = min(230, (|Bias| << 7) / a)` (43cf-43e2).
- **No switch this pass** (Swtfl = 0): if `4a > |Bias|`: rate `R = (4a − |Bias|) · m / (d · 960 / Rpmx4)`
  with `m = fn8D6E(x)` or `256 − fn8D6E(x)` (by bias sign and HEGO state, 4405-4410); Lambse moves
  `R · Δt` (Δt in 1/65536 s from `(IO_Timer − Tslamu1) × 0x2844`, 442c-4436), leaner when the HEGO
  reads rich (Egofl = 1). So R is counts per second.
- **Switch** (445b-44c3): `J = (4a [+ |Bias| on the bias side]) · f / 16`, f = fn8D78(x) or
  fn8D86(x); then `J · min(Anpip, Enpip) / Enpip` (4487-44a5, Anpip = R9C, PIPs counted since the
  last jump at 287f), applied lean when the HEGO reads rich. Then
  `Enpip = (2 d · g · PIPsC) >> 8` with g = fn8D90(x), or 16 after an fn8D86 jump (44cd-44f3).
- Hence: d is a delay of d/4 crank revolutions (Enpip = d PIPs at g = 16, PIPsC 8, 4 PIPs per
  rev); over one delay the ramp moves `(4a − |Bias|) · 8` counts; jump + ramp = 64 a counts =
  a/512 λ; g has 16 = 1.0; fn8D6E, fn8D78, fn8D86 have 128 = 1.0.
- The Enpip/Anpip scaling explains a coincidence in the runs: fn346x2 (Enpip 80 after a rich-going
  jump) and jump344half (bias-side f halved at Enpip 40) give the same next jump `J·A/80` and
  produced identical Lambse1 traces (400 of 400 samples).

Run hego (warm idle, closed loop, Rpmx4 ≈ 2705, Isflag 2; 400 samples of 10 ms). Ramp = median slope of
the segments between jumps; jumps = Lambse1 steps of more than 40 counts in one sample.

| Arm | Poke | Bias | Enpip1 | Ramp up / down (counts/s) | Jumps up (lean) | Jumps down (rich) | Prediction |
|---|---|---|---|---|---|---|---|
| base | none | 0 | 40 | 585 / −589 | 136-217 | −285…−435 | ramp 68·128/14 = 622; Enpip 40 |
| bias20 | 9DC8 all 20 | 20 | 40, 150* | — / −112 | 78-234 | none | Bias 20; x = 150; mean λ +20/2048 |
| delay80 | 9D88 all 80 | 0 | 40, 80 | 229 / −271 | 54-136 | −346…−435 | Enpip 80; ramp 311 |
| fn346x2 | 8D90 Y ×2 | 0 | 40, 80 | 469 / −520 | 68-102 | −367…−544 | Enpip 80 after rich jumps |
| amp34 | 9DA8 all 34 | 0 | 40 | 1204 / −1170 | 353-462 | −870…−1088 | ramp 1243; jumps ×2 |
| rpmcol3 | 9B10 all Y 768 | 2 | 40, 55 | 557 / −577 | 112-234 | −165…−278 | column 3; Bias 2 |
| ramp192 | 8D6E Y 192 at x ≤ 88 | 0 | 40 | 900 / −292 | 204-544 | −217…−435 | 932 / 311 |
| jump342half | 8D78 (0,128) → 64 | 0 | 40 | 585 / −613 | 204-544 | −122…−217 | rich-going jumps halve |
| jump344half | 8D86 (0,128) → 64 | 0 | 40 | 469 / −520 | 68-102 | −367…−544 | lean-going jumps halve |

\* Enpip1 150 (bias20) and 55 (rpmcol3) are fn8D90 at the arm's input: x = 128·20/17 = 150 gives
Y = 50 + 22·12/26 = 60 and Enpip = (2·40·60·8) >> 8 = 150; x = 128·2/17 = 15 gives Y = 22 and
Enpip = 55. Both match (worked out after the run). In bias20, fn8D78(150) = 0, so the rich-going
jumps vanish, as seen; its single "down" ramp figure mixes both ramp directions and is not a
down-ramp rate. Mean Lambse1:
base 31933, bias20 32244 (+311 counts = +0.0095 λ; predicted 20/2048 = +0.0098 λ, positive =
lean, as the XDF says). Lookup counts in the 4 s window: 9DC8/9DA8/9D88/9B10 about 2240 in every
arm; 8D6E about 2145; 8D78, 8D86, 8D90 45-49.

### B7. Accel enrichment group (FACT)

- Do_accelpump 4ef4-4f8c: off while cranking or while Tar ≤ Aetar [900A] = 20 (4efb-4f03); with
  Aeoflg set it needs Load − Aeload > Aeacld [9008] = 65503 (in effect never).
  column `fn8C9E(Tar)` (4.4), row `fn8CA8(Sub14 blend with Frctae [900B] = 0)` (4.4), UTabLu16
  91CB (8 columns); then
  `Aefuel = ((cell · fn91C1((TP − TPS_Min) >> 8) · fn8DA6(Bp) · 8) >> 16) · Gaclmult · 0x222 >> 16`.
  Gaclmult is read with `ldw` (a word, 51).
- Tar (3968-397f): `((0xA3AE − TAR_Raw) · 0xBCAE · 2) >> 24` rounded: 0.3685 per A/D count of
  channel 0 below 654.7; cleared at 3c7f when TP falls by more than Tpdlta. Its physical unit is
  not in the code (UNKNOWN); the XDF's deg/s at X/2 is not confirmed.
- The plant holds TAR at 700, so these are read only with channel 0 forced (env CENSUS_AD=0:512:
  Tar 53). Run accel (warm idle 40 s, Bp 240, ECT 98, TP at TPS_Min):

| Arm | Poke | Prediction | Seen |
|---|---|---|---|
| base | none | row (78/16) 4.875, column (10/16) 0.625; cell 6 → Aefuel 5 | 4.875, 0.625, Aefuel 5 |
| tp_half | 91C1 Y halved | Aefuel ((6·64·128·8)>>16)·51·546>>16 = 2 | 2 (λ 0.852 → 0.906) |
| bp64 | 8DA6 Y all 64 | 2 | 2 |
| tarcol | 8C9E (34,0) → (34,16) | column (16 + 96·19/210)/16 → 24/16 = 1.5 | 1.5 |
| ectrow | 8CA8 (−25,0) → (−25,16) | row (16 + 80·123/150)/16 → 81/16 = 5.0625 | 5.0625 |

Lookups 2008-2009 for 8C9E, 8CA8, 91CB, 91C1, 8DA6 in every arm.

### B8. The fuel word and its units (FACT chain, physical unit INFERENCE)

- Sub21 4c68-4c7e: `F = (AM · 0x117C / Lambse) · Kamrf · 32` (32-bit, high word R42). Sub22 4c7f
  adds Aeftrffl:Aeftrff. Sub23 4c88-4ca5 with nominal R14 = 0x80 · 0x40 gives
  Fuelflow1 = 32 · R42. With the research's Fuelflow = 1/8192 lb/min (a9l-tables-and-idle.md §4.2),
  R42 is 1/256 lb/min.
- Sub29 50ca-50e9: `Aeftrff:Aeftrffl = Eftr · Meftra · 120 + (Aefuel / 2) << 16`, so Aefuel is
  1/512 lb/min of fuel (the XDF's "Adaptive Control Accel Enrichment Max" also uses X/512 lb/min)
  and Eftr (counts per second of Aisf) adds `Eftr · (Meftra/128) · 2⁻¹⁶ lb/s`: one Aisf count is
  2⁻¹⁶ lb (6.92 mg).
- Run tfcruise/isf40 checks the chain end to end: Eftr 8 → Eftrff 4 (8·154·240 >> 16) → Aeftrff 2
  → Fuelflow1 2008 → 2080 (+72; predicted 32 · 2.26).
- Accel enrichment cell 0x91CB therefore = 2·128·546/65536 = 2.133 Aefuel counts at all multipliers
  1.0 = 546/131072 lb/min ≈ 0.0042 lb/min (proposed for the existing table in the toml's commented
  block; label the unit INFERENCE like the other mass units).

### B9. 0x9CAC high-load Perload threshold vs ECT (FACT)

- Listing 421d-4245: `fn = fn9CAC(ECT)` (SUWordLU, X signed). If `fn > Perload` → Hltmr_Off = 1.
  Else if `fn + HLODH [9A9E] < Perload` → Hltmr_Off = 0 (the instruction `cmpw R38,Perload; jc 4245`
  skips the clear when fn + HLODH ≥ Perload; SAD's text has the comparison reversed).
  Hltmr (0x014C, 1/8 s) runs while Hltmr_Off = 0 (timer list 6a07); closed loop is refused when
  Hltmr > Ol_time (4295-42a0).
- Bytes: 0.78 Perload at ECT ≤ 200 °F, 0.70 at ≥ 210 °F.
- Run warm/hl1000 (all Y 1000; Perload ≈ 7700 > 1000 + 1966): Hltmr_Off 1 → 0 at once, Hltmr counts
  1, 3, 5, 8, … (8 per s), Clflg 1 → 0 and Olflg set once Hltmr passed 16 (2 s). Base arm: Hltmr_Off
  stays 1, Hltmr 0, Clflg 1. Lookups 4175-4180.

### B10. 0x9CE8 and 0x9D38 transient (wall-film) fuel (FACT; mass unit INFERENCE)

- Sub29 4f8d-50ed, running, not cranking or underspeed, Atmr1 > Tfctm [9010] = 3 s:
  column `fn8CD2(Sub14 with Alpha)`, row `fn8CFA(Load) >> 4`, both 4.4, UTabLu16, 10 columns.
  `R40 = T9D38 · Mteftc`; `target = T9CE8 · Mteisf / 2`;
  `Aisf += Eftr · Δt` (5029-5049, Δt via × 0x2844 as in B6);
  `Eftr = Kft · 2 · (target − Aisf) / R40` (50a0-50c7, sign kept);
  so `d(Aisf)/dt = (target − Aisf)/τ`, `τ = T9D38 · Mteftc / (2 Kft)` s = (cell/8) · (Mteftc/32) /
  (Kft/128). The fuel term (B8) is used only when the relative change is above Tfcded and the
  engine is not in idle RPM control (504f-509c); otherwise Eftr still runs but adds nothing.
- Run tf (warm idle; row 1.56, column 7.5, T9D38 there 48, so τ = 48·16/154 = 4.99 s):

| Arm | Poke | Predicted | Seen (Aisf at 0.25, 1.25, … 11.25 s; Eftr) |
|---|---|---|---|
| base | none | Aisf steady 5 | 5 throughout; Eftr 0 |
| isf40 | all 9CE8 cells +40 | target 45; Eftr = 77·2·40/768 = 8; τ ≈ 5 s | 6, 13, 18, 23, 26, 29, 32, 34, 36, 37, 38, 39; Eftr 7, 6, 5 … 1 (τ ≈ 5.4 s; Eftr is an integer, so the tail is slower) |
| isf40_tau2 | as isf40, and all 9D38 cells × 2 | Eftr 4; τ ≈ 10 s | 5, 8, 11, 14, 17, 19, 21, 23, 25, 26, 27, 28; Eftr 4, 3, … 1 |

  Lookups 4273 in every arm. Run tfcruise (dyno 2000 rpm, throttle 12 %, closed loop, Iscflg 0):
  B8 above.

### B11. 0x8C18 Lammul recovery step period vs ECT (FACT)

- Listing 4a32-4a59: `if fn8C18(ECT) ≤ Multmr and Lammul ≠ 0x100: Lammul ±= 1 toward 0x100,
  Multmr = 0`. Multmr is a byte timer in 1/1024 s (timer list 6a35, flag byte 0x20). Lammul
  multiplies open-loop λ (Sub13 469e-46ac).
- Lammul is moved away from 0x100 only by fn9CC8 at drive engagement (4a5d-4a82), which needs
  TRLOAD [9E5C] ≥ 4; A9L has 3. In the stock calibration this function has no effect.
- Run warm/lammul (write Lammul = 320): 317, 310, 303, … 256 by 2.8 s, one step every 2 passes
  (25/1024 s ≥ 21.4 ms → second pass). Arm lammul_y50 (Y 50): one step every 3 passes (predicted 3).
  Lookups 4038 in both.

### B12. 0x9E00 adaptive cell map (FACT)

- Listing: index `row·10 + column`. Rows 0-7: Load via fn8CB2, columns via fn8CDE (4769-47a3,
  4970-4991). Row 8, column Isflag (`Isflag + 0x50`, 4956-495d) when Refflg (Rec.3) is set.
- Read (Sub17 4a87-4a9d): cell ≥ 0 → its own index; cell < 0 → index −cell. Kamrf = KAM cell
  + 128 (49fb-4a08), 256 = 1.0; bilinear over the four cells around (Nrmrld, Nrmces) through the
  2 × 2 register "tables" at 0x003C/0x0040 (49d5-49f8), or the row 8 cell alone.
- Learn (47ac-47e9, Sub15 4897-493a): a negative cell is not learned; a positive cell steps its KAM
  value by one (within Adp_ctl_min/max [9AEE]/[9AEF]) after its switch counter exceeds 2 × cell.
- ROM: rows 0-1 all −82 (borrow idle cell 82 = row 8 column 2, neutral without A/C); rows 4-6
  columns 0-2 borrow 43, 53, 63; row 7 and parts of rows 6 and 8 borrow 57 or 89.
- Run warm (warm idle closed loop, Refflg 1, Isflag 2 → cell 82, value 10):
  kam_own (KAM 0x0756 = 150, 0x07AC = 140): Kamrf1 278, Kamrf2 268 (= value + 128).
  kam_borrow (0x9E52 = −5; KAM 0x0709 = 160, 0x075F = 140): Kamrf1 288, Kamrf2 268, predicted
  288/268. Base: Kamrf1 257, Kamrf2 256.
- Form: no ledger kind fits a direct-index map whose last row is indexed by a flag word. The toml
  uses a table with an index row axis (adapt_row 0-8) and the RPM columns; the UI will not get a
  live cursor for it (no UTabLookUp), and `definition` shows it unconfirmed (None), which the
  tables test accepts. A scalar with `count = 90` is the alternative.

### B13. 0x9204 air charge maximum (FACT)

- Listing 3ed9-3ee4: `Air37 (0x03A6) = fn9204(Rpmx4)`; the PIP path clips Archi to Air37
  (2d56-2d70, research §4.1). Flat 43621 in A9L (1.18 g per cylinder at 2⁻²⁴ lb).
- Run air37/clip4000 (both Y 4000): Archi 4407-4441 → 4000, Load → 4691 = 4000·8192/6986 (Engdisp).

### B14. 0x90C6 and 0x9102 failed-MAF air (FACT)

- Listing 3a8c-3af7, with Imfmflg (R26.0) set and Tfmflag (Rc5.4) clear: column fn8CDE(Rpmx4),
  row fn90C6(TPS_Raw − TPS_Min, floor 0) (both 8.8), UTabLookUp 9102 (10 columns);
  `Archg = Archfg = (cell + ((Debyma_fm << 8) / Rpmx4) / PIPsC) · (Bp << 7) / 0xEF`.
  TPS_Raw is the A/D reading × 64 (14016 = 219 × 64).
- The engine stalls with the MAF failed at warm idle (λ 0), so run maf holds 1000 rpm on the dyno
  with throttle 6 % (R26 = 131, Imfmflg set):

| Arm | Poke | Predicted | Seen |
|---|---|---|---|
| base | none | (46 + 30) · 240 · 128 / 239 = 9768 | Archg 9768; row 0.8398, column 2.5 |
| cell10 | all 9102 cells +10 | +10 · 128 · 240/239 = +1285 | 11054 (+1286); plant λ 0.678 → 0.580 |
| tprow | 90C6 last pair X 0 → 128 | row (2694 − 128) · 512/6272/256 = 0.818 | 0.8164 (209/256) |

  The tprow poke moved the X of the end pair, not a Y (an addressing slip). The result still
  checks the normaliser arithmetic; inputs below 128 would run the search past the end in that arm.

### B15. 0x922C injector slope breakpoint (FACT; mass INFERENCE)

- Listing 4bd4-4c07: `BP = fn922C(Vbat) · Rpmx4 / 2` (Vbat 0x0211, byte, V × 16; census inputs
  191-227 = 11.9-14.2 V); if the bank fuel F' > BP the pulse is `BP/Low_slope + (F' − BP)/Hi_slope`,
  else `F'/Low_slope` (through Sub24/25/18).
- Flat 8160 = 3.447 mg per injection (2⁻³⁰ lb, research §4.2).
- Run warm/bp0 (both Y 0): predicted ΔPW = 3.447 mg · (1/2.475 − 1/3.289) s/g = 0.345 ms = +90 counts
  of Bgful (2⁻¹⁸ s). Seen Bgful1 800 → 891 in the first 0.1 s (+91), then closed loop pulls it back.
- XDF X is X/4096 V (a word); the code's input is the byte Vbat, so X/16 V.

### B16. 0x9862 cranking PW multiplier vs crank time (FACT)

- Listing 4afd-4b0d: `R3c = fn9862(Crktmr) · (fn987A(ECT) · Bp / 239)`, Sub26 `<< 2` and the high
  word: Y/16384. Crktmr 0x014F is a byte timer in 1/8 s (timer list 6a59). Skipped at WOT
  (clear-flood, 4adc).
- Run crank (cold engine 20 °C, `engine mode crank` after the snapshot): Bgful1 1487 (5.67 ms) while
  Crktmr 0-2; arm half (both Y 8192): 743. Lookups 244/239.

### B17. 0x989E underspeed fuel multiplier (FACT)

- Listing 4b88-4b99 (Sub20, per bank): `R14 = R40 · R38`, R38 = 0x40 or fn989E(ECT) while Undsp.
  Undsp: running and Rpmx4 < [97BE] = 800 (200 rpm); cleared above 800 + [97C0] = 1200 (37c6-37ee).
- Run undsp (warm start, dyno 700 → 180 rpm; Ra1 = 0x46, Undsp set, not cranking): Fuelflow1 440;
  arm half (Y 32): 220; plant λ 0.73 → 1.46. Lookups 358 in both.

### B18. 0x9B54 and 0x9B6C closed-throttle λ multipliers (FACT)

- Sub13 (open loop only; 4b30). `m` (45a4-468d): Ldflg → lugging pair; else Dndsup and Cl_thrtl and
  not Wrmego → fn9B54; else Nflg and CtLow < Tcstrt < Cthin and Atmr1 < Olmtd1 → fn9B6C · Numpr >> 7
  (4616); else MFA; else Nflg → fn9B6C (467b); else WOT → fn9B80. `Lambse = X · m >> 5 · Lammul …`.
- Run cold/ctneu96 (cold start 20 °C, Atmr1 12-14 s, Nflg set; both Y 96): Lambse1 25096 → 18591
  (× 0.741; predicted 92/123 = 0.748); plant λ 0.97 → 0.72.
- Run ctdrive/m96 (warm start, CENSUS_NDS=450 so Dndsup is set, R26 = 194; closed throttle, EGO
  not yet warm): Lambse1 27922 → 20941 (× 0.750). Lookups 454/455 for 9B54. Without the NDS input
  ("gear 1" alone) Dndsup stays 0 and 9B54 is not read.

### B19. 0x91B9 firing order and 0x91B1-0x91B8 output port (FACT)

- Listing 2fff-3031: the sequence counter Inj_bank (0 to Cyl_wrap − 1) indexes 0x91B9 for the
  cylinder number; `0x91B0 + cylinder` gives the port (0 → Fuelpw1 0x0206, 2 → Fuelpw2 0x0208,
  also 319e-31ae, 32d3-32db, 336d-337f). 30c8-30d0 uses the order for the self-test cylinder cut-out.
- ROM: order 1, 3, 7, 2, 6, 5, 4, 8; ports 0, 0, 0, 0, 2, 2, 2, 2 for cylinders 1-8.
- Run inj (cold start, open loop, so the KAM factor is not trimmed away):
  kam (KAM bank 1 all 160, bank 2 all 128; Kamrf1 288): plant λ [0.833, 0.934];
  kam_swap (same + ports 2,2,2,2,0,0,0,0): [0.939, 0.828] — the rich bank moves, as predicted.
  order ([1,3,3,2,2,1,4,4], cylinders 5-8 never injected; warm idle): bank-2 λ 0.86 → 3.46, 1.85,
  4.0 while bank 1 stays 0.86-0.95, and the engine stalls within 0.5 s.

## 5. XDF disagreements found (the code wins)

| Entry | XDF | Code |
|---|---|---|
| 8C18 Y | seconds | 1/1024 s (Multmr) |
| 8C9E X | deg/s, X/2 | Tar counts (0.3685 per A/D count below 654.7); physical unit UNKNOWN |
| 91C1 X | volts, X/50 | (TP − TPS_Min) >> 8: A/D counts / 4 |
| 90C6 X | volts, X/12800 | A/D counts × 64 (about counts/200 V if 1023 counts = 5 V) |
| 922C X | volts, X/4096 | Vbat byte, V × 16 |
| 9D88 unit | revs per second | revolutions (cell/4) |
| 9CE8 unit | lb/min, X/4096 | a mass: X/4096 lb at Mteisf = 32 (A9L: × 2/32) |
| 9D38 | "X/8, maybe X/32" | X/8 s at Mteftc/32 = Kft/128 = 1 |
| Gaclmult 9002 | 8 bits | read as a word (`ldw`) |
| Functions' Y | raw (no scale) | 8D6E/8D78/8D86 128 = 1.0; 8D90 16 = 1.0; 9862 16384 = 1.0; 989E 64 = 1.0 |
| 91B0 | port table at 0x91B1 | the code's base is 0x91B0 with a 1-based cylinder index: same bytes |

## 6. Notes for the merge

- XDF disagreements of §5 that change a value the ledger shows carry a `conflict` string on the
  entry (tar_scale, lammul_step_time, inj_breakpoint, accel_tp, tp_maf_scale, hego_delay,
  tf_surface_fuel). The HEGO functions' X scale (1/512, bias over amplitude in λ) rests on the bias
  and amplitude scales, so it is labelled INFERENCE; the raw input 128·|bias cell|/amplitude cell is
  FACT.

- `trace-2.toml` parses and loads: merged into a copy of the ledger (entries inserted after their
  kind, plus the commented row and `source` changes), `eec-bench --ledgers <copy>` accepts it and
  `definition` after a closed-loop idle lists 20 tables and 33 functions, with 9BA0, 9160, 9CE8,
  9D38, 9D88, 9DA8 and 9DC8 confirmed by their lookup column counts. The copy was in the scratch
  folder only.
- Adding definition tables and functions changes `Definition` and so the goldens
  `tests/data/a9l-definition.txt` (and the Rust-side golden and used-when list in
  `tests/ledger_gufb.rs`). They need regenerating with `EEC_WRITE_GOLDEN=1`, or the normalisers can
  take `definition = false` as fn018 does.
- `used_when` strings hold conditions only. The names of RAM variables (Mteisf, Kft, Isflag …) in
  them follow the existing style ("× Egract/64").
- The census's "0x91B0 is not a conflict" stands: the ledger entry starts at 0x91B1.
- Two census findings are confirmed: the 9BA0 and 9160 row normalisers (B3, B4), and the plant gap
  for TAR (B7).

## 7. Run requests

Every run is `eec-bench <openeec A9L.bin> --script <file>` with the environment shown (if any).
Consecutive one-byte `poke_cal` lines are shown merged into one line (the same bytes at the same
addresses). "then N × (…)" stands for N repetitions of a `run` for Δt followed by one `read` per
listed RAM address (`/w`: a 2-byte read). After the sampling each arm sends `lookups` and `engine`.

#### run hego
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait until closed-loop timeout 300\nwait 20\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "base"}
{"cmd": "restore", "name": "base", "id": "arm:base"}
# then 400 x ({"cmd":"run","seconds":0.01} + reads Lambse1@0x20a/w, Bias@0x194, Enpip1@0x268, Olf@0xee, Rpmx4@0xae/w)
{"cmd": "lookups", "id": "lk:base"}
{"cmd": "engine", "id": "en:base"}
{"cmd": "restore", "name": "base", "id": "arm:bias20"}
{"cmd": "poke_cal", "addr": "0x9dc8", "bytes": [20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20]}
# then 400 x ({"cmd":"run","seconds":0.01} + reads Lambse1@0x20a/w, Bias@0x194, Enpip1@0x268, Olf@0xee, Rpmx4@0xae/w)
{"cmd": "lookups", "id": "lk:bias20"}
{"cmd": "engine", "id": "en:bias20"}
{"cmd": "restore", "name": "base", "id": "arm:delay80"}
{"cmd": "poke_cal", "addr": "0x9d88", "bytes": [80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80, 80]}
# then 400 x ({"cmd":"run","seconds":0.01} + reads Lambse1@0x20a/w, Bias@0x194, Enpip1@0x268, Olf@0xee, Rpmx4@0xae/w)
{"cmd": "lookups", "id": "lk:delay80"}
{"cmd": "engine", "id": "en:delay80"}
{"cmd": "restore", "name": "base", "id": "arm:fn346x2"}
{"cmd": "poke_cal", "addr": "0x8d91", "bytes": [255]}
{"cmd": "poke_cal", "addr": "0x8d93", "bytes": [255]}
{"cmd": "poke_cal", "addr": "0x8d95", "bytes": [244]}
{"cmd": "poke_cal", "addr": "0x8d97", "bytes": [164]}
{"cmd": "poke_cal", "addr": "0x8d99", "bytes": [124]}
{"cmd": "poke_cal", "addr": "0x8d9b", "bytes": [100]}
{"cmd": "poke_cal", "addr": "0x8d9d", "bytes": [78]}
{"cmd": "poke_cal", "addr": "0x8d9f", "bytes": [50]}
{"cmd": "poke_cal", "addr": "0x8da1", "bytes": [40]}
{"cmd": "poke_cal", "addr": "0x8da3", "bytes": [32]}
# then 400 x ({"cmd":"run","seconds":0.01} + reads Lambse1@0x20a/w, Bias@0x194, Enpip1@0x268, Olf@0xee, Rpmx4@0xae/w)
{"cmd": "lookups", "id": "lk:fn346x2"}
{"cmd": "engine", "id": "en:fn346x2"}
{"cmd": "restore", "name": "base", "id": "arm:amp34"}
{"cmd": "poke_cal", "addr": "0x9da8", "bytes": [34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34, 34]}
# then 400 x ({"cmd":"run","seconds":0.01} + reads Lambse1@0x20a/w, Bias@0x194, Enpip1@0x268, Olf@0xee, Rpmx4@0xae/w)
{"cmd": "lookups", "id": "lk:amp34"}
{"cmd": "engine", "id": "en:amp34"}
{"cmd": "restore", "name": "base", "id": "arm:rpmcol3"}
{"cmd": "poke_cal", "addr": "0x9b12", "bytes": [0, 3]}
{"cmd": "poke_cal", "addr": "0x9b16", "bytes": [0, 3]}
{"cmd": "poke_cal", "addr": "0x9b1a", "bytes": [0, 3]}
{"cmd": "poke_cal", "addr": "0x9b1e", "bytes": [0, 3]}
{"cmd": "poke_cal", "addr": "0x9b22", "bytes": [0, 3]}
# then 400 x ({"cmd":"run","seconds":0.01} + reads Lambse1@0x20a/w, Bias@0x194, Enpip1@0x268, Olf@0xee, Rpmx4@0xae/w)
{"cmd": "lookups", "id": "lk:rpmcol3"}
{"cmd": "engine", "id": "en:rpmcol3"}
{"cmd": "restore", "name": "base", "id": "arm:ramp192"}
{"cmd": "poke_cal", "addr": "0x8d6f", "bytes": [255]}
{"cmd": "poke_cal", "addr": "0x8d71", "bytes": [200]}
{"cmd": "poke_cal", "addr": "0x8d73", "bytes": [192]}
{"cmd": "poke_cal", "addr": "0x8d75", "bytes": [192]}
{"cmd": "poke_cal", "addr": "0x8d77", "bytes": [192]}
# then 400 x ({"cmd":"run","seconds":0.01} + reads Lambse1@0x20a/w, Bias@0x194, Enpip1@0x268, Olf@0xee, Rpmx4@0xae/w)
{"cmd": "lookups", "id": "lk:ramp192"}
{"cmd": "engine", "id": "en:ramp192"}
{"cmd": "restore", "name": "base", "id": "arm:jump342half"}
{"cmd": "poke_cal", "addr": "0x8d85", "bytes": [64]}
# then 400 x ({"cmd":"run","seconds":0.01} + reads Lambse1@0x20a/w, Bias@0x194, Enpip1@0x268, Olf@0xee, Rpmx4@0xae/w)
{"cmd": "lookups", "id": "lk:jump342half"}
{"cmd": "engine", "id": "en:jump342half"}
```
#### run hego (arm jump344half)
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait until closed-loop timeout 300\nwait 20\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "base"}
{"cmd": "restore", "name": "base", "id": "arm:base"}
# then 400 x ({"cmd":"run","seconds":0.01} + reads Lambse1@0x20a/w, Olf@0xee)
{"cmd": "lookups", "id": "lk:base"}
{"cmd": "engine", "id": "en:base"}
{"cmd": "restore", "name": "base", "id": "arm:jump344half"}
{"cmd": "poke_cal", "addr": "0x8d8f", "bytes": [64]}
# then 400 x ({"cmd":"run","seconds":0.01} + reads Lambse1@0x20a/w, Olf@0xee)
{"cmd": "lookups", "id": "lk:jump344half"}
{"cmd": "engine", "id": "en:jump344half"}
```
#### run cold
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nengine-temp 20\nwarmup 1\nstart\nwait 12\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "base"}
{"cmd": "restore", "name": "base", "id": "arm:base"}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Lambse1@0x20a/w, ECT@0xb0, Perload@0x260/w, Rpmx4@0xae/w, Atmr1@0xc8, Olf@0xee, R26@0x26)
{"cmd": "lookups", "id": "lk:base"}
{"cmd": "engine", "id": "en:base"}
{"cmd": "restore", "name": "base", "id": "arm:ectcol"}
{"cmd": "poke_cal", "addr": "0x8cd7", "bytes": [32]}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Lambse1@0x20a/w, ECT@0xb0, Perload@0x260/w, Rpmx4@0xae/w, Atmr1@0xc8, Olf@0xee, R26@0x26)
{"cmd": "lookups", "id": "lk:ectcol"}
{"cmd": "engine", "id": "en:ectcol"}
{"cmd": "restore", "name": "base", "id": "arm:perrow"}
{"cmd": "poke_cal", "addr": "0x8d28", "bytes": [32, 0]}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Lambse1@0x20a/w, ECT@0xb0, Perload@0x260/w, Rpmx4@0xae/w, Atmr1@0xc8, Olf@0xee, R26@0x26)
{"cmd": "lookups", "id": "lk:perrow"}
{"cmd": "engine", "id": "en:perrow"}
{"cmd": "restore", "name": "base", "id": "arm:ctneu96"}
{"cmd": "poke_cal", "addr": "0x9b6e", "bytes": [96, 0]}
{"cmd": "poke_cal", "addr": "0x9b72", "bytes": [96, 0]}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Lambse1@0x20a/w, ECT@0xb0, Perload@0x260/w, Rpmx4@0xae/w, Atmr1@0xc8, Olf@0xee, R26@0x26)
{"cmd": "lookups", "id": "lk:ctneu96"}
{"cmd": "engine", "id": "en:ctneu96"}
```
#### run tf
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait until closed-loop timeout 300\nwait 20\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "base"}
{"cmd": "restore", "name": "base", "id": "arm:base"}
# then 48 x ({"cmd":"run","seconds":0.25} + reads Aisf@0x294/w, Eftr@0x9e/w, ECT@0xb0, Load@0x25c/w)
{"cmd": "lookups", "id": "lk:base"}
{"cmd": "engine", "id": "en:base"}
{"cmd": "restore", "name": "base", "id": "arm:isf40"}
{"cmd": "poke_cal", "addr": "0x9ce8", "bytes": [175, 175, 168, 161, 152, 130, 86, 42, 42, 42, 187, 187, 180, 172, 162, 139, 92, 44, 44, 44, 203, 203, 194, 185, 174, 149, 98, 45, 44, 44, 219, 219, 209, 198, 186, 160, 107, 48, 47, 46, 235, 235, 225, 213, 200, 173, 118, 52, 49, 48, 253, 253, 241, 229, 215, 188, 133, 58, 53, 49, 255, 255, 255, 247, 232, 207, 157, 67, 59, 51, 255, 255, 255, 255, 250, 231, 192, 81, 69, 56]}
# then 48 x ({"cmd":"run","seconds":0.25} + reads Aisf@0x294/w, Eftr@0x9e/w, ECT@0xb0, Load@0x25c/w)
{"cmd": "lookups", "id": "lk:isf40"}
{"cmd": "engine", "id": "en:isf40"}
{"cmd": "restore", "name": "base", "id": "arm:isf40_tau2"}
{"cmd": "poke_cal", "addr": "0x9ce8", "bytes": [175, 175, 168, 161, 152, 130, 86, 42, 42, 42, 187, 187, 180, 172, 162, 139, 92, 44, 44, 44, 203, 203, 194, 185, 174, 149, 98, 45, 44, 44, 219, 219, 209, 198, 186, 160, 107, 48, 47, 46, 235, 235, 225, 213, 200, 173, 118, 52, 49, 48, 253, 253, 241, 229, 215, 188, 133, 58, 53, 49, 255, 255, 255, 247, 232, 207, 157, 67, 59, 51, 255, 255, 255, 255, 250, 231, 192, 81, 69, 56, 48, 48, 48, 48, 48, 48, 64, 96, 96, 96, 48, 48, 48, 48, 48, 48, 64, 96, 96, 96, 48, 48, 48, 48, 48, 48, 64, 96, 96, 96, 48, 48, 48, 48, 48, 48, 64, 96, 96, 96, 48, 48, 48, 48, 48, 48, 64, 96, 96, 96, 48, 48, 48, 48, 48, 48, 64, 96, 96, 96, 48, 48, 48, 48, 48, 48, 64, 96, 96, 96, 48, 48, 48, 48, 48, 48, 64, 96, 96, 96]}
# then 48 x ({"cmd":"run","seconds":0.25} + reads Aisf@0x294/w, Eftr@0x9e/w, ECT@0xb0, Load@0x25c/w)
{"cmd": "lookups", "id": "lk:isf40_tau2"}
{"cmd": "engine", "id": "en:isf40_tau2"}
```
#### run warm
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait until closed-loop timeout 300\nwait 20\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "base"}
{"cmd": "restore", "name": "base", "id": "arm:base"}
# then 40 x ({"cmd":"run","seconds":0.1} + reads Hltmr_Off@0x29, Hltmr@0x14c, Olf@0xee, Clflg@0x210, Perload@0x260/w, Load@0x25c/w, Archcor@0x3b3, Injdly@0x180/w, Bgful1@0x394/w, Lammul@0x168/w, Kamrf1@0x7b4/w, Kamrf2@0x7b6/w, ECT@0xb0)
{"cmd": "lookups", "id": "lk:base"}
{"cmd": "engine", "id": "en:base"}
{"cmd": "restore", "name": "base", "id": "arm:hl1000"}
{"cmd": "poke_cal", "addr": "0x9cae", "bytes": [232, 3]}
{"cmd": "poke_cal", "addr": "0x9cb2", "bytes": [232, 3]}
{"cmd": "poke_cal", "addr": "0x9cb6", "bytes": [232, 3]}
{"cmd": "poke_cal", "addr": "0x9cba", "bytes": [232, 3]}
# then 40 x ({"cmd":"run","seconds":0.1} + reads Hltmr_Off@0x29, Hltmr@0x14c, Olf@0xee, Clflg@0x210, Perload@0x260/w, Load@0x25c/w, Archcor@0x3b3, Injdly@0x180/w, Bgful1@0x394/w, Lammul@0x168/w, Kamrf1@0x7b4/w, Kamrf2@0x7b6/w, ECT@0xb0)
{"cmd": "lookups", "id": "lk:hl1000"}
{"cmd": "engine", "id": "en:hl1000"}
{"cmd": "restore", "name": "base", "id": "arm:ldrow"}
{"cmd": "poke_cal", "addr": "0x8cbc", "bytes": [0, 2]}
# then 40 x ({"cmd":"run","seconds":0.1} + reads Hltmr_Off@0x29, Hltmr@0x14c, Olf@0xee, Clflg@0x210, Perload@0x260/w, Load@0x25c/w, Archcor@0x3b3, Injdly@0x180/w, Bgful1@0x394/w, Lammul@0x168/w, Kamrf1@0x7b4/w, Kamrf2@0x7b6/w, ECT@0xb0)
{"cmd": "lookups", "id": "lk:ldrow"}
{"cmd": "engine", "id": "en:ldrow"}
{"cmd": "restore", "name": "base", "id": "arm:injrow"}
{"cmd": "poke_cal", "addr": "0x9152", "bytes": [32, 0]}
# then 40 x ({"cmd":"run","seconds":0.1} + reads Hltmr_Off@0x29, Hltmr@0x14c, Olf@0xee, Clflg@0x210, Perload@0x260/w, Load@0x25c/w, Archcor@0x3b3, Injdly@0x180/w, Bgful1@0x394/w, Lammul@0x168/w, Kamrf1@0x7b4/w, Kamrf2@0x7b6/w, ECT@0xb0)
{"cmd": "lookups", "id": "lk:injrow"}
{"cmd": "engine", "id": "en:injrow"}
{"cmd": "restore", "name": "base", "id": "arm:bp0"}
{"cmd": "poke_cal", "addr": "0x922e", "bytes": [0, 0]}
{"cmd": "poke_cal", "addr": "0x9232", "bytes": [0, 0]}
# then 40 x ({"cmd":"run","seconds":0.1} + reads Hltmr_Off@0x29, Hltmr@0x14c, Olf@0xee, Clflg@0x210, Perload@0x260/w, Load@0x25c/w, Archcor@0x3b3, Injdly@0x180/w, Bgful1@0x394/w, Lammul@0x168/w, Kamrf1@0x7b4/w, Kamrf2@0x7b6/w, ECT@0xb0)
{"cmd": "lookups", "id": "lk:bp0"}
{"cmd": "engine", "id": "en:bp0"}
{"cmd": "restore", "name": "base", "id": "arm:lammul"}
{"cmd": "write_ram", "addr": "0x168", "bytes": [64, 1]}
# then 40 x ({"cmd":"run","seconds":0.1} + reads Hltmr_Off@0x29, Hltmr@0x14c, Olf@0xee, Clflg@0x210, Perload@0x260/w, Load@0x25c/w, Archcor@0x3b3, Injdly@0x180/w, Bgful1@0x394/w, Lammul@0x168/w, Kamrf1@0x7b4/w, Kamrf2@0x7b6/w, ECT@0xb0)
{"cmd": "lookups", "id": "lk:lammul"}
{"cmd": "engine", "id": "en:lammul"}
{"cmd": "restore", "name": "base", "id": "arm:lammul_y50"}
{"cmd": "write_ram", "addr": "0x168", "bytes": [64, 1]}
{"cmd": "poke_cal", "addr": "0x8c19", "bytes": [50]}
{"cmd": "poke_cal", "addr": "0x8c1b", "bytes": [50]}
# then 40 x ({"cmd":"run","seconds":0.1} + reads Hltmr_Off@0x29, Hltmr@0x14c, Olf@0xee, Clflg@0x210, Perload@0x260/w, Load@0x25c/w, Archcor@0x3b3, Injdly@0x180/w, Bgful1@0x394/w, Lammul@0x168/w, Kamrf1@0x7b4/w, Kamrf2@0x7b6/w, ECT@0xb0)
{"cmd": "lookups", "id": "lk:lammul_y50"}
{"cmd": "engine", "id": "en:lammul_y50"}
{"cmd": "restore", "name": "base", "id": "arm:kam_own"}
{"cmd": "write_ram", "addr": "0x756", "bytes": [150]}
{"cmd": "write_ram", "addr": "0x7ac", "bytes": [140]}
# then 40 x ({"cmd":"run","seconds":0.1} + reads Hltmr_Off@0x29, Hltmr@0x14c, Olf@0xee, Clflg@0x210, Perload@0x260/w, Load@0x25c/w, Archcor@0x3b3, Injdly@0x180/w, Bgful1@0x394/w, Lammul@0x168/w, Kamrf1@0x7b4/w, Kamrf2@0x7b6/w, ECT@0xb0)
{"cmd": "lookups", "id": "lk:kam_own"}
{"cmd": "engine", "id": "en:kam_own"}
{"cmd": "restore", "name": "base", "id": "arm:kam_borrow"}
{"cmd": "poke_cal", "addr": "0x9e52", "bytes": [251]}
{"cmd": "write_ram", "addr": "0x709", "bytes": [160]}
{"cmd": "write_ram", "addr": "0x75f", "bytes": [140]}
# then 40 x ({"cmd":"run","seconds":0.1} + reads Hltmr_Off@0x29, Hltmr@0x14c, Olf@0xee, Clflg@0x210, Perload@0x260/w, Load@0x25c/w, Archcor@0x3b3, Injdly@0x180/w, Bgful1@0x394/w, Lammul@0x168/w, Kamrf1@0x7b4/w, Kamrf2@0x7b6/w, ECT@0xb0)
{"cmd": "lookups", "id": "lk:kam_borrow"}
{"cmd": "engine", "id": "en:kam_borrow"}
```
#### run accel  (env CENSUS_AD=0:512)
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 40\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "base"}
{"cmd": "restore", "name": "base", "id": "arm:base"}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Aefuel@0x18c/w, Tar@0x29e, TP@0xaa/w, TPSmin@0x126/w, Bp@0x1fe, ECT@0xb0, ACT@0xb1, Aeftrff@0x3a2/w)
{"cmd": "lookups", "id": "lk:base"}
{"cmd": "engine", "id": "en:base"}
{"cmd": "restore", "name": "base", "id": "arm:tp_half"}
{"cmd": "poke_cal", "addr": "0x91c2", "bytes": [0]}
{"cmd": "poke_cal", "addr": "0x91c4", "bytes": [0]}
{"cmd": "poke_cal", "addr": "0x91c6", "bytes": [19]}
{"cmd": "poke_cal", "addr": "0x91c8", "bytes": [61]}
{"cmd": "poke_cal", "addr": "0x91ca", "bytes": [64]}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Aefuel@0x18c/w, Tar@0x29e, TP@0xaa/w, TPSmin@0x126/w, Bp@0x1fe, ECT@0xb0, ACT@0xb1, Aeftrff@0x3a2/w)
{"cmd": "lookups", "id": "lk:tp_half"}
{"cmd": "engine", "id": "en:tp_half"}
{"cmd": "restore", "name": "base", "id": "arm:bp64"}
{"cmd": "poke_cal", "addr": "0x8da7", "bytes": [64]}
{"cmd": "poke_cal", "addr": "0x8da9", "bytes": [64]}
{"cmd": "poke_cal", "addr": "0x8dab", "bytes": [64]}
{"cmd": "poke_cal", "addr": "0x8dad", "bytes": [64]}
{"cmd": "poke_cal", "addr": "0x8daf", "bytes": [64]}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Aefuel@0x18c/w, Tar@0x29e, TP@0xaa/w, TPSmin@0x126/w, Bp@0x1fe, ECT@0xb0, ACT@0xb1, Aeftrff@0x3a2/w)
{"cmd": "lookups", "id": "lk:bp64"}
{"cmd": "engine", "id": "en:bp64"}
{"cmd": "restore", "name": "base", "id": "arm:tarcol"}
{"cmd": "poke_cal", "addr": "0x8ca3", "bytes": [16]}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Aefuel@0x18c/w, Tar@0x29e, TP@0xaa/w, TPSmin@0x126/w, Bp@0x1fe, ECT@0xb0, ACT@0xb1, Aeftrff@0x3a2/w)
{"cmd": "lookups", "id": "lk:tarcol"}
{"cmd": "engine", "id": "en:tarcol"}
{"cmd": "restore", "name": "base", "id": "arm:ectrow"}
{"cmd": "poke_cal", "addr": "0x8cad", "bytes": [16]}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Aefuel@0x18c/w, Tar@0x29e, TP@0xaa/w, TPSmin@0x126/w, Bp@0x1fe, ECT@0xb0, ACT@0xb1, Aeftrff@0x3a2/w)
{"cmd": "lookups", "id": "lk:ectrow"}
{"cmd": "engine", "id": "en:ectrow"}
```
#### run maf  (env CENSUS_AD=6:0)
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nhold 1000\nstart\nwait 10\nthrottle 6\nwait 5\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "base"}
{"cmd": "restore", "name": "base", "id": "arm:base"}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Archg@0x252/w, Bp@0x1fe, Rpmx4@0xae/w, Debyma@0x262/w, TPSraw@0x122/w, TPSmin@0x126/w, R26@0x26)
{"cmd": "lookups", "id": "lk:base"}
{"cmd": "engine", "id": "en:base"}
{"cmd": "restore", "name": "base", "id": "arm:cell10"}
{"cmd": "poke_cal", "addr": "0x9102", "bytes": [36, 31, 20, 20, 20, 19, 18, 17, 16, 16, 78, 75, 68, 57, 44, 35, 29, 27, 25, 24, 98, 97, 95, 91, 85, 76, 60, 50, 39, 35, 106, 110, 114, 115, 116, 115, 110, 100, 85, 72, 108, 115, 117, 119, 120, 121, 123, 124, 123, 121, 110, 116, 119, 122, 124, 127, 129, 135, 154, 154, 141, 146, 150, 154, 157, 158, 167, 180, 233, 233]}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Archg@0x252/w, Bp@0x1fe, Rpmx4@0xae/w, Debyma@0x262/w, TPSraw@0x122/w, TPSmin@0x126/w, R26@0x26)
{"cmd": "lookups", "id": "lk:cell10"}
{"cmd": "engine", "id": "en:cell10"}
{"cmd": "restore", "name": "base", "id": "arm:tprow"}
{"cmd": "poke_cal", "addr": "0x90d2", "bytes": [128, 0]}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Archg@0x252/w, Bp@0x1fe, Rpmx4@0xae/w, Debyma@0x262/w, TPSraw@0x122/w, TPSmin@0x126/w, R26@0x26)
{"cmd": "lookups", "id": "lk:tprow"}
{"cmd": "engine", "id": "en:tprow"}
```
#### run air37
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 40\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "base"}
{"cmd": "restore", "name": "base", "id": "arm:base"}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Air37@0x3a6/w, Archi@0x256/w, Load@0x25c/w)
{"cmd": "lookups", "id": "lk:base"}
{"cmd": "engine", "id": "en:base"}
{"cmd": "restore", "name": "base", "id": "arm:clip4000"}
{"cmd": "poke_cal", "addr": "0x9206", "bytes": [160, 15]}
{"cmd": "poke_cal", "addr": "0x920a", "bytes": [160, 15]}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Air37@0x3a6/w, Archi@0x256/w, Load@0x25c/w)
{"cmd": "lookups", "id": "lk:clip4000"}
{"cmd": "engine", "id": "en:clip4000"}
```
#### run inj
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nengine-temp 20\nwarmup 1\nstart\nwait 8\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "base"}
{"cmd": "restore", "name": "base", "id": "arm:base"}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Kamrf1@0x7b4/w, Kamrf2@0x7b6/w, Olf@0xee, Fpw1@0x206/w, Fpw2@0x208/w)
{"cmd": "lookups", "id": "lk:base"}
{"cmd": "engine", "id": "en:base"}
{"cmd": "restore", "name": "base", "id": "arm:kam"}
{"cmd": "write_ram", "addr": "0x704", "bytes": [160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 16 ...
{"cmd": "write_ram", "addr": "0x75a", "bytes": [128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 12 ...
# then 8 x ({"cmd":"run","seconds":0.25} + reads Kamrf1@0x7b4/w, Kamrf2@0x7b6/w, Olf@0xee, Fpw1@0x206/w, Fpw2@0x208/w)
{"cmd": "lookups", "id": "lk:kam"}
{"cmd": "engine", "id": "en:kam"}
{"cmd": "restore", "name": "base", "id": "arm:kam_swap"}
{"cmd": "write_ram", "addr": "0x704", "bytes": [160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 16 ...
{"cmd": "write_ram", "addr": "0x75a", "bytes": [128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 12 ...
{"cmd": "poke_cal", "addr": "0x91b1", "bytes": [2, 2, 2, 2, 0, 0, 0, 0]}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Kamrf1@0x7b4/w, Kamrf2@0x7b6/w, Olf@0xee, Fpw1@0x206/w, Fpw2@0x208/w)
{"cmd": "lookups", "id": "lk:kam_swap"}
{"cmd": "engine", "id": "en:kam_swap"}
{"cmd": "restore", "name": "base", "id": "arm:order"}
{"cmd": "poke_cal", "addr": "0x91b9", "bytes": [1, 3, 3, 2, 2, 1, 4, 4]}
# then 8 x ({"cmd":"run","seconds":0.25} + reads Kamrf1@0x7b4/w, Kamrf2@0x7b6/w, Olf@0xee, Fpw1@0x206/w, Fpw2@0x208/w)
{"cmd": "lookups", "id": "lk:order"}
{"cmd": "engine", "id": "en:order"}
```
#### run inj (arm order)
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 20\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "b"}
{"cmd": "restore", "name": "b", "id": "arm:base"}
# then 8 x ({"cmd":"run","seconds":0.1} + reads engine)
{"cmd": "restore", "name": "b", "id": "arm:order"}
{"cmd": "poke_cal", "addr": "0x91b9", "bytes": [1, 3, 3, 2, 2, 1, 4, 4]}
# then 8 x ({"cmd":"run","seconds":0.1} + reads engine)
```
#### run crank
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nengine-temp 20\nwarmup 1\nwait 1\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "base"}
{"cmd": "restore", "name": "base", "id": "arm:base"}
{"cmd": "engine", "mode": "crank"}
# then 20 x ({"cmd":"run","seconds":0.05} + reads Bgful1@0x394/w, Crktmr@0x14f, Ra1@0xa1, Bp@0x1fe, ECT@0xb0)
{"cmd": "lookups", "id": "lk:base"}
{"cmd": "engine", "id": "en:base"}
{"cmd": "restore", "name": "base", "id": "arm:half"}
{"cmd": "poke_cal", "addr": "0x9864", "bytes": [0, 32]}
{"cmd": "poke_cal", "addr": "0x9868", "bytes": [0, 32]}
{"cmd": "engine", "mode": "crank"}
# then 20 x ({"cmd":"run","seconds":0.05} + reads Bgful1@0x394/w, Crktmr@0x14f, Ra1@0xa1, Bp@0x1fe, ECT@0xb0)
{"cmd": "lookups", "id": "lk:half"}
{"cmd": "engine", "id": "en:half"}
```
#### run undsp
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 5\nrpm 180 over 1\nwait 2\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "base"}
{"cmd": "restore", "name": "base", "id": "arm:base"}
# then 10 x ({"cmd":"run","seconds":0.1} + reads Ra1@0xa1, Fflow1@0x234/w, Bgful1@0x394/w, Rpmx4@0xae/w)
{"cmd": "lookups", "id": "lk:base"}
{"cmd": "engine", "id": "en:base"}
{"cmd": "restore", "name": "base", "id": "arm:half"}
{"cmd": "poke_cal", "addr": "0x989f", "bytes": [32]}
{"cmd": "poke_cal", "addr": "0x98a1", "bytes": [32]}
# then 10 x ({"cmd":"run","seconds":0.1} + reads Ra1@0xa1, Fflow1@0x234/w, Bgful1@0x394/w, Rpmx4@0xae/w)
{"cmd": "lookups", "id": "lk:half"}
{"cmd": "engine", "id": "en:half"}
```
#### run ctdrive  (env CENSUS_NDS=450)
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 8\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "base"}
{"cmd": "restore", "name": "base", "id": "arm:base"}
# then 10 x ({"cmd":"run","seconds":0.1} + reads Lambse1@0x20a/w, R26@0x26, Rd0@0xd0, Ref@0xef, Olf@0xee, Rpmx4@0xae/w)
{"cmd": "lookups", "id": "lk:base"}
{"cmd": "engine", "id": "en:base"}
{"cmd": "restore", "name": "base", "id": "arm:m96"}
{"cmd": "poke_cal", "addr": "0x9b56", "bytes": [96, 0]}
{"cmd": "poke_cal", "addr": "0x9b5a", "bytes": [96, 0]}
# then 10 x ({"cmd":"run","seconds":0.1} + reads Lambse1@0x20a/w, R26@0x26, Rd0@0xd0, Ref@0xef, Olf@0xee, Rpmx4@0xae/w)
{"cmd": "lookups", "id": "lk:m96"}
{"cmd": "engine", "id": "en:m96"}
```
#### run tfcruise
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait until closed-loop timeout 300\nthrottle 12\nrpm 2000 over 3\nwait 15\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "base"}
{"cmd": "restore", "name": "base", "id": "arm:base"}
# then 12 x ({"cmd":"run","seconds":0.05} + reads Aisf@0x294/w, Eftr@0x9e/w, Eftrff@0x188/w, Aeftrff@0x3a2/w, Fflow1@0x234/w, Iscflg@0x157, Lambse1@0x20a/w)
{"cmd": "lookups", "id": "lk:base"}
{"cmd": "engine", "id": "en:base"}
{"cmd": "restore", "name": "base", "id": "arm:isf40"}
{"cmd": "poke_cal", "addr": "0x9ce8", "bytes": [175, 175, 168, 161, 152, 130, 86, 42, 42, 42, 187, 187, 180, 172, 162, 139, 92, 44, 44, 44, 203, 203, 194, 185, 174, 149, 98, 45, 44, 44, 219, 219, 209, 198, 186, 160, 107, 48, 47, 46, 235, 235, 225, 213, 200, 173, 118, 52, 49, 48, 253, 253, 241, 229, 215, 188, 133, 58, 53, 49, 255, 255, 255, 247, 232, 207, 157, 67, 59, 51, 255, 255, 255, 255, 250, 231, 192, 81, 69, 56]}
# then 12 x ({"cmd":"run","seconds":0.05} + reads Aisf@0x294/w, Eftr@0x9e/w, Eftrff@0x188/w, Aeftrff@0x3a2/w, Fflow1@0x234/w, Iscflg@0x157, Lambse1@0x20a/w)
{"cmd": "lookups", "id": "lk:isf40"}
{"cmd": "engine", "id": "en:isf40"}
```

#### run ramp_dt
```
{"cmd": "plant", "plant": "engine"}
{"cmd": "routine", "text": "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait until closed-loop timeout 300\nwait 20\n", "max_seconds": 1800}
{"cmd": "snapshot", "name": "base"}
{"cmd": "restore", "name": "base", "id": "arm:base"}
# then 150 x ({"cmd":"run","seconds":0.001} + reads L1@0x20a/w, T1@0x274/w, Egofl@0xee, Rpm@0xae/w)
```
