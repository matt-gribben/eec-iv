# trace-1: A9L census batch A (spark), traced and probed

Ledger entries: merged into `research/09-calibrations/GUFB/ledger.toml` (the batch file `trace-1.toml` was not kept). Listing: `emulator/testdata/A9L_lst.txt` (cited by
CPU address). ROM: openeec `A9L.bin`. Probe scripts and raw responses:
`probes/<name>.jsonl` (kept; the `.out` responses were not kept), driver `a9ldef/t1/probe.py`, one script per probe
(`t1/p1.py` … `t1/p9.py`).

Labels: **FACT** (code, ROM bytes or a probe), **INFERENCE** (reasoned, reason given),
**UNKNOWN**, **CONFLICT** (two sources disagree; both named).

## 0. Verdicts (all 25 batch-A rows)

| Addr | Ledger id | What it is (from the code) | Verdict |
|---|---|---|---|
| 0x8CDE | function.rpm_scale (axis.rpm source) | Rpmx4 → column 8.8 for the 8×10 spark tables, backflow, injector timing, failed MAF, EGR, MFA fuel, adaptive | FACT, probe moves the column |
| 0x8CFA | function.load_scale (axis.load source) | Load → row 8.8 for the spark tables, 0x9710, EGR, HEGO, transient fuel | FACT, probe moves the row |
| 0x8D32 | function.mfa_load_scale | Load → row of 0x96B4 / 0x9A4E | FACT, probe moves the row |
| 0x8D46 | function.mfa_rpm_scale | Rpmx4 → column of 0x96B4 / 0x9A4E | FACT, probe moves the column |
| 0x8FD8 | scalar.mfa_timers | Check_Timers bands that gate MFA entry after a start | FACT, probe (MFA window poked open; 200 blocks entry, §4.3) |
| 0x90B9 | function.bp_mult_mfa | Bp → Mult_bp311 (0x200), MFA spark/fuel/EGR weight | FACT, probe moves 0x200 |
| 0x92CE | function.spkmul_dashpot | Daspot/64 → Spkmul while Iscflg = −1 | FACT, probe moves Spkmul and Saf |
| 0x92F2 | function.spkmul_neutral | (desired − actual) Rpmx4 → Spkmul in idle RPM control, not in drive | FACT, probe moves Spkmul and Saf |
| 0x9488 | function.ect_spark_scale (axis.ect_spark source) | ECT → column of 0x9710 | FACT, probe moves the column and Saf |
| 0x94C0 | function.ct_spark_ect | closed-throttle spark adder vs ECT | FACT, probe −2° × Spkmul |
| 0x94CE | function.ct_spark_bp | closed-throttle start-up subtractor vs Bp | FACT, probe (both signs) |
| 0x94DA | function.lom_load | Load threshold vs RPM for the lugging timer | FACT, probe clears Lugtmr |
| 0x94EE | function.pt_spark_act | part-throttle adder vs ACT | FACT, probe −2° |
| 0x94F8 | function.bp_mult_alt | Bp → weight of T9614 (and altitude lugging fuel) | FACT, probe at sea level and altitude |
| 0x9528 | function.wot_spark_bp | WOT adder vs Bp | FACT, probe at sea level and altitude |
| 0x9532 | function.wot_spark_ect | WOT adder vs ECT | FACT, probe −2° |
| 0x9540 | function.wot_spark_act | WOT adder vs ACT | FACT, probe |
| 0x954E | function.ct_spark_neutral | closed-throttle neutral subtractor vs Ctntmr | FACT, probe −8° × Spkmul |
| 0x9568 | function.kicker_time | start-up kicker time vs Tcstrt (s, against Atmr1) | FACT, probe switches 0x94CE off |
| 0x9748 | function.dwell_low_temp | dwell vs Vbat, cool coil (only with [944A] ≠ 0) | FACT, probe; XDF Y scale CONFLICT |
| 0x9760 | function.dwell_high_temp | dwell vs Vbat, hot coil (only with [944A] ≠ 0) | FACT, probe; XDF Y scale CONFLICT |
| 0x9778 | function.knock_retard_step | retard per knock event vs RPM/32 → Retinc | FACT, probe moves Retinc; XDF unit CONFLICT |
| 0x9784 | function.knock_window_length | Y/1024 × PIP period + WINLEN → Htime_delta | FACT, probe moves Htime_delta |
| 0x9792 | function.knock_window_position | Y × 128 + WOPEN → Htime_beta | FACT on the RAM step, probe; PIP-fraction scale INFERENCE |
| 0x98EE | function.bp_mult_sea | Bp → Mult_bp212A (0x201): weight of T95C4, sea-level lugging fuel, sea-level EGR | FACT, probe at sea level and altitude |

Also: 17 scalars and 1 flag that the same code reads (§2.6, §2.7, §3, §5, §6), 18 RAM variables, the
five axes with `source`, and fn92D6 (outside the batch, same call site as fn92F2, never read).

Every XDF title, sign and X equation for these 25 matches the code. These XDF statements are
corrected: the Y scale of 0x9748/0x9760, the Y unit of 0x9778, and TTNOV's scale (§8). Where the
earlier research gave these, the probes confirm it (a9l-tables-and-idle.md §1.3, §2, §6.5).

## 1. Method

- **Binary.** The census build, `a9ldef/target/release/eec-bench`, is unchanged. It runs one
  process per probe on the openeec A9L.bin.
- **A/B under one snapshot.** Each probe:
  1. sets up the engine plant and runs a routine to the condition;
  2. takes `snapshot base`;
  3. for each variant: `restore base`, `poke_cal` its bytes, `run` a fixed time, then `read` and
     `read_word` the RAM it needs and `lookups` the table/function cursors.
  - `restore` brings back the ROM and the edit list too, so each variant starts from the stock
    calibration with its own poke only.
  - The emulator is deterministic. The same setup and variant in two processes gives identical
    RAM: the `base` rows of p1/p9a, p3/p9b and p2/p9c, and the shared variant
    `944A_1+945A_00+945B_5A` in p6b/p6c.
- **RPM held on the dyno** (`hold <rpm>`) for every spark A/B. A spark change then cannot feed
  back through RPM into Spkmul.
- **Poke all Y.** Each function poke sets every stored Y byte or word, through the X-minimum
  pair, to one value (`ally()` in probe.py). The result then does not depend on interpolation.
  - Signed-Y functions get a negative byte (0xF8 = −8), so one run proves the scale and the sign.
- **Normalisers are checked through the cursor** of a table they feed: `lookups` gives the
  table's row/col. They are not checked through 0xA6/0xA8, which other code overwrites in the
  same pass.
- **Signedness from the routine entry.** The census `access` column gives (X, Y) signedness from
  the entry point the code calls (listing 35AC-3640):

  | Entry | Width | X | Y |
  |---|---|---|---|
  | subyteLU 35AC | byte | signed | unsigned |
  | SSByteLU 35B1 | byte | signed | signed |
  | USByteLU 35B4 | byte | unsigned | signed |
  | UUbyteLu 35B7 | byte | unsigned | unsigned |
  | SUWordLU 3601 | word | signed | unsigned |
  | SSWordLU 3606 | word | signed | signed |
  | UUWordLu 360C | word | unsigned | unsigned |

  - The XDF `Flags` agree for every function here: 0x40 = X signed, 0x80 = Y signed,
    0x300 = word. (xdf.json drops the function Y equations: tools/xdf.py writes `ZEq` over
    `YEq`, so the raw GUFB.xdf was read with `t1/xdfraw.py`.)
- **Base registers** (listing headers): Rf0 = 0x8C00, Rf2 = 0x8E5A, Rf4 = 0x8FD6, Rf6 = 0x93A8,
  Rf8 = 0x9430, Rfa = 0x97A8, Rfc = 0x9A7E, Rfe = 0x9E5A.
- **RAM bases.** R72 = 0x180 and R74 = 0x27E; the index offsets are signed bytes. Saftot is
  `[R74+1c]` = 0x29A, and Load is `[R74+de]` = 0x27E − 0x22 = 0x25C.
  - Every RAM address in trace-1.toml uses an offset ≥ 0x80: Load, Bp, Vbat, Mult_bp*,
    Mfamul, Htime_*, Dwl*, and the R72 ones.
  - So they are the same under either reading. Mph_FiltH `[R74+3f]` is **0x2BD**.

## 2. Part throttle and WOT

Saf (0xC2, ° × 4) in Update_advance 55C3-580E (FACT, listing):

```
part throttle (56EC-57F4):
  LOM  = T95C4·Mult_bp212A/128 + T9614·fn94F8(Bp)/128
  base = T9574 + (LOM − T9574)·Lugtmr/[943F]
  Saf  = (base + T9664·Egract/64 + T96B4·Mult_bp311/128·Mfamul/128 + T9710(fn9488(ECT), row)
          + fn94EE(ACT) − T96C0)·[943E]/128 + [9434]
WOT (56A1-56EA): Saf = fn9504(Rpmx4) + fn9528(Bp) + fn9532(ECT) + fn9540(ACT) + [943A] − T96C0
```

Condition **p1** (`t1/p1.py`, `probes/p1_part_throttle.*`):

- Setup: 20 °C ambient, engine at 88 °C, `hold 2000`, start, 5 s, throttle 15 %, 15 s; then 2 s
  per variant.
- Stock state: Rpmx4 8000, Load 8614 (0.263), ECT 99 (198 °F), ACT 79 (158 °F), Bp 240,
  Lugtmr 32, Mult_bp212A 128, Mult_bp311 128, Mfamul 0, **Saf 147** (36.75°).
- Cursors: 0x9574/0x95C4/0x9614 at row 2.625, col 6.0; 0x9710 at col 4.1406; 0x96B4 at row
  0.777, col 3.0.
- Check: T95C4 at row 2.625, col 6 = 152 + (144 − 152)·0.625 = 147. Saf = 147 + 0 (T9710 rows
  2-3, col 4) + 0 (fn94EE(79)) = **147**.

### 2.1 Normalisers (8CDE, 8CFA, 9488, 8D32, 8D46)

| Variant (all Y =) | Cursor result | Saf | Expected |
|---|---|---|---|
| stock | 0x9574 (2.625, 6.0); 0x9710 col 4.1406; 0x96B4 (0.777, 3.0) | 147 | fn8CDE(8000) = 6.0; fn8CFA(8614) = 2.625; fn9488(99) = 4.1406; fn8D32 = 0.777; fn8D46 = 3.0 |
| 8CDE = 0 | col **0.0** on 0x9574/0x95C4/0x9614; 0x9710, 0x96B4 unchanged | 105 | T95C4 col 0, rows 2-3: 112 − 12·0.62 = 104.5 → 105 |
| 8CFA = 0x300 | row **3.0** on 0x9574/0x95C4/0x9614/0x9710 | 144 | T95C4 row 3, col 6 = 36° = 144 |
| 9488 = 0 | 0x9710 col **0.0** | 155 | + T9710 col 0, rows 2-3: 0 + 12·0.625 = 7.5 → 155 |
| 8D32 = 0x100 | 0x96B4 row **1.0** | 147 | × Mfamul 0 |
| 8D46 = 0x200 | 0x96B4 col **2.0** | 147 | × Mfamul 0 |

- The 8CDE poke also moved Load (8614 → 8594). That is FACT that fn8CDE feeds the per-PIP air
  charge as well: the 0x9BA0 column, Load_Calc 3EAF.
- Call sites (listing):
  - 8CDE: 3A97 (0x9102), 3EAF (0x9BA0), 4639 (0x9069), 4792/4973 (adaptive), 4D38 (0x9160,
    `shrw 4` to 4.4), 52B4 (EGR), 55DB (spark).
  - 8CFA: 437D (HEGO), 4FC2 (transient, `shrw 4`), 52C3 (EGR), 55EA (spark).
  - 8D32/8D46: 5795/5786 (spark), 536B/535C (MFA EGR, only with Mfa_on).
- The ledger's axis values are unchanged, and they stay INFERENCE (format §3 rule 3). The axis
  blocks gain `source`.
- The census CONFLICT on `axis.load` (0x9BA0 rows from fn8CB2, 0x9160 rows from fn9148) is
  batch B. The ROM confirms the breakpoints are identical:
  - fn8CB2 has the same bytes as fn8CFA;
  - fn9148 is the same breakpoints with Y in 4.4: 16, 96, 112.

### 2.2 Barometric multipliers (98EE, 94F8, 90B9)

Update_AD 3CAE-3CCA (FACT): `Mult_bp311 (0x200) = fn90B9(Bp)` and `Mult_bp212A (0x201) =
fn98EE(Bp)`. Both are computed every pass.

- **Users of 0x201:**
  - 5700: × T95C4, LOM spark;
  - 45AA: × fn982A, sea-level lugging open-loop fuel;
  - 52DD: × T99AE, sea-level EGR.
- **Users of 0x200:**
  - 57A9: × T96B4 × Mfamul;
  - 465C: × T9069 × Mfamul;
  - 537C: × T9A4E × Mfamul.
  - **4AAA and 4CDA are not users.** They are `a1` = `ldw` immediate 0x0200; the listing's
    "Mult_bp311" name there is a symbol clash.
- **fn94F8** is looked up directly at 5726 (spark, × T9614) and at 45C5 (lugging fuel, × fn9846).

| Probe | Variant | 0x201 | 0x200 | Saf | Expected |
|---|---|---|---|---|---|
| p1 (Bp 240) | stock | 128 | 128 | 147 | |
| p1 | 98EE all Y = 64 | **64** | 128 | **73** | 147·64 >> 7 = 73 |
| p1 | 94F8 all Y = 128 | 128 | 128 | **287** | 147 + T9614(2.62, 6) = 147 + 140 |
| p1 | 90B9 all Y = 64 | 128 | **64** | 147 | Mfamul 0 |
| p7 (Bp 190, `CENSUS_BP_HALF=17800`) | stock | **0** | **37** | **148** | fn98EE(190) = 0; fn90B9(190) = (190−176)/48·128 = 37; Saf = T9614(2.19, 6) = 152 − 20·0.19 = 148 |
| p7 | 94F8 all Y = 0 | 0 | 37 | **0** | LOM = 0, so only 94F8 weights T9614 |
| p7 | 98EE all Y = 128 | 128 | 37 | **298** | T95C4 + T9614 = 150.5 + 148 |

This settles the research's naming INFERENCE: 0x95C4 is the sea-level table and 0x9614 the
altitude table. Each is weighted by its own BP curve; the curves overlap only at Bp 212-222.

### 2.3 Lugging timer (94DA, [943F], [9440])

Listing 5811-5846 (FACT):
- At WOT the routine returns before the test, so Lugtmr keeps counting at WOT.
- Otherwise: if Load > fn94DA(Rpmx4), Lugtmr_up (count up, 1/8 s, to [943F]).
- Else: Lugtmr_dwn, and if [9440] bit 0 is set, Lugtmr = 0 at once.

| Probe | Variant | Lugtmr | Saf | Expected |
|---|---|---|---|---|
| p1 | stock (Load 8614 > fn94DA(8000) = 655) | 32 | 147 | |
| p1 | 94DA all Y = 0xFFFF | **0** | **152** | base = T9574(2.625, 6) = 152 |
| p9a | [943F] = 64 | **47** | 148 | counts on: 32 + 15 in 2 s (1/8 s); blend 47/64: 152 − 5·0.73 |
| p9a | [9440] = 0 and 94DA = 0xFFFF | **17** | 149 | counts down 32 → 17 in 2 s; blend 17/32 |

### 2.4 Part-throttle ACT adder (94EE)

- p1, ACT 79 (fn94EE = 0); all Y = 0xF8 (−8): **Saf 147 → 139**.
- So the adder is −2° (0.25° per count), signed Y, and [943E] = 128 passes it through.

### 2.5 WOT adders (9528, 9532, 9540, [943A])

Condition **p2**:
- Setup: `hold 3000`, warm, throttle 100 %, 6 s; 1 s per variant.
- State: Rpmx4 12000, ECT 102, ACT 85, Bp 240, Apt (Rd0) = 1, **Saf 85**.
- Check, with fn values recomputed from the ROM by the routine's integer arithmetic:
  fn9504(12000) = 90, fn9528(240) = 0, fn9532(102) = 0, fn9540(85) = −5, [943A] = 0, T96C0 = 0.
  **90 − 5 = 85**.

| Variant | Saf | Expected |
|---|---|---|
| 9528 all Y = −8 | 77 | −8 |
| 9528 all Y = +16 | 101 | +16 |
| 9532 all Y = −8 | 77 | −8 |
| 9540 all Y = −8 | 82 | −8 − (−5) = −3 |
| [943A] = 16 (p9c) | 101 | +16 |
| p7b: Bp 190, stock | 101 | fn9528(190) = +16 |
| p7b: 9528 all Y = 0 | 85 | |

### 2.6 Part-throttle scalars ([943E], [9434]) (p9a)

- [9434] = 8: Saf 147 → **155** (added after the multiplier).
- [943E] = 64: Saf 147 → **73** (× 64/128 before the adder).

### 2.7 Torque-reduction gate, TTNOV [9448] (p10)

- Listing 55F2-5616 (FACT):
  - R34 = Mph_FiltH (0x2BD) × [9448], an unsigned byte multiply;
  - R36 = Rpmx4 >> 3 (RPM/2);
  - T96C0 is looked up and subtracted only when R34 < R36.
- Setup: road, 3rd gear, throttle 12 %, 10 s after 25 mph; 1 s per variant.
- State: Rpmx4 6656 (1664 rpm), Mph_FiltH 33 (0x2BC = 8517, 33.3). 0x96C0 is not looked up
  while moving (count 318, last at 7.05 s).

| [9448] | 2 × TTNOV × 33 | 0x96C0 lookups in 1 s |
|---|---|---|
| 255 (stock) | 16830 | 0 |
| 26 | 1716 > 1664 | 0 |
| 24 | 1584 < 1664 | 39 |
| 10 | 660 | 39 |

- So the gate is RPM > 2 × TTNOV × Mph_FiltH. FACT by code and probe.
- The XDF's X*4 is CONFLICT. The mph unit of Mph_FiltH is INFERENCE: it matches the routine's
  speed, but no independent check was made.

## 3. Closed throttle

Listing 5619-569F (FACT):

```
R42 = fn94C0(ECT) + fn94AC(Rpmx4) + [9432]
if Hcsdq and Atmr1 < fn9568(Tcstrt):  R42 −= fn94CE(Bp)                    (5656-567A)
elif Nflg:                            R42 += [9442]; R42 −= fn954E(Ctntmr)  (567C-568F)
Saf = (R42 − T96C0)·Spkmul/128
```

- Hcsdq (Red.4): set when Rpmx4 > [9436] = 4200 (1050 rpm); cleared below 4200 − [9438]
  = 3200 (800 rpm).
- Nflg (R26.2) = Cl_thrtl and not Ndsflg (67D4-67DD).

### 3.1 Warm idle, RPM held (p3, p9b)

- Setup: `hold 700`, warm, start, 40 s; 1 s per variant.
- State:
  - Rpmx4 2796; ECT 98; Rd0 0xFF (Cl_thrtl); R26 0x86 (Nflg = 1); Red 0x08 (Hcsdq = 0);
    Iscflg 1; Ctntmr 41 at Atmr1 41.
  - Dsdrpm 46 (736 rpm). fn92F2 input **148** = 4·736 − 2796, so R40 at 5CFA is the desired
    RPM × 4 (FACT, run).
  - Spkmul **96** = fn92F2(148).
  - **Saf 93** = fn94AC(2796) 124 × 96/128.

| Variant | Spkmul | Saf | Expected |
|---|---|---|---|
| 94C0 all Y = −8 | 96 | **87** | (124 − 8)·96/128 = 87 |
| 954E all Y = 32 | 96 | **69** | (124 − 32)·96/128 = 69 |
| 92F2 all Y = 100 | **100** | **96** | 124·100/128 = 96.9 |
| 92CE all Y = 100 | 96 | 93 | not used while Iscflg = 1 |
| [9442] NSADD = 16 | 96 | **105** | (124 + 16)·96/128 = 105 |
| [9432] = 16 (p9b) | 96 | **105** | same |

### 3.2 Start-up kicker (p4)

- Setup: ambient and engine at 25 °C (77 °F), `hold 1200`, start, 5 s; 1 s per variant.
- State:
  - Tcstrt 39 (78 °F); Atmr1 6; Red 0x18 (Hcsdq = 1); Spkmul 106.
  - fn9568(39) = 30 s, so Atmr1 6 < 30 and fn94CE applies.
  - **Saf 102** = 124·106/128.

| Variant | Saf | 0x94CE lookups | 0x954E lookups | Expected |
|---|---|---|---|---|
| stock | 102 | 297 | 3 | fn94CE = 0 |
| 94CE all Y = 40 | **69** | 297 | 3 | (124 − 40)·106/128 = 69.6 |
| 94CE all Y = −8 | **109** | 297 | 3 | (124 + 8)·106/128 = 109.3: Y signed, subtracted |
| 94CE = 40, 9568 all Y = 0 | 102 | **254 (stops)** | **46 (resumes)** | Atmr1 ≥ 0: kicker off, neutral path on |
| 94CE = 40, 9568 all Y = 4 | 102 | 254 | 46 | Atmr1 6 ≥ 4: off. So Y is in seconds against Atmr1 |

### 3.3 Dashpot (p3b)

- Setup: `hold 2000`, throttle 15 % for 10 s, throttle 0, 0.5 s; 0.3 s per variant.
- State:
  - Iscflg −1; Daspot 1719; fn92CE input **26** = 1719 >> 6; Spkmul 127.
  - **Saf 123** = 124·127/128.
- Variants:
  - 92CE all Y = 100: Spkmul **100**, Saf **96**.
  - 92F2 all Y = 100: no change. fn92F2 is only for Iscflg > 0 (5CE9).

## 4. MFA

### 4.1 8D32 / 8D46

See §2.1.

### 4.2 90B9

See §2.2.

### 4.3 MFA cannot start with the stock calibration (FACT), and 0x8FD8

Entry test, Set_Timers 66F5-6758 (FACT):
- Check_Timers(0x8FD8) must have elapsed.
- Not WOT and not open loop.
- **Mfanlo < Rpmx4 < Mfanhi**: `cmpw Rae,[Rf4+e]; jleu 6755` and `cmpw Rae,[Rf4+10]; jc 6755`.
- |Rpmx4 − RPM_Filt2| < Mfasn.
- Perload < Mfalh.
- Ndsflg (drive).
- Bp ≥ Mpmnbp + Mpnbph.
- Vehicle speed, if Vstype ≠ 0.
- Then Mfa_on comes after Swtcnt (100) EGO switches.

Stock ROM:
- Mfanlo [8FE4] = 0x5DC0 = 24000 (6000 rpm) and Mfanhi [8FE6] = 0x1CE8 = 7400 (1850 rpm). **No
  RPM passes both tests.**
- Mfall [8FF2] = 0x8000 also exits MFA below Perload 1.0 (6793).
- So Mfa_on stays 0 and Mfamul (0x272) stays 0. 0x96B4, 0x9069 and 0x9A4E contribute nothing
  in stock A9L.
- This is why the census `poke_mfa` (0x8FDD = 1, already 1 in the ROM) reached none of the MFA
  tables.

Probes **p8, p11, p11b, p11c** (road, 3rd gear, then 100-120 s; hot start, so the 0x8FD8 hot
delay of 75 s applies; snapshot at Atmr1 ≈ 23):
- p8: Mfanlo = 4000, Mfanhi = 12000, Mfall = 0 (± Vstype = 0). No start: Rec = 0, Mfactr = 0.
  - p8 read speed at the wrong byte (0x1BD). R74 = 0x27E, so Mph_FiltH is 0x2BD.
- p11: the same, reading the remaining conditions. Rpmx4 9712 against RPM_Filt2 8935: the
  difference 777 is above Mfasn [8FE8] = 400.
- p11b: + Mfasn = 0xFFFF. Still no start. The vehicle-speed test is
  Mph_FiltH ≥ Vsmpg + Vsmpgh = 254 + 10 (clipped to 255), with Vstype [8EA1] = 1. **That is a
  second stock block: no road speed passes it.**
- **p11c: + Vstype = 0. MFA starts**, and 0x8FD8 gates it:

| Variant | Swtflg (Rec.7) | Mfactr | 0x9069 / 0x9A4E read | RAM |
|---|---|---|---|---|
| stock | 0 | 0 | no | Rpmx4 9712, Saf 152 |
| window, [8FD8] = 75 (stock) | 0 at the read | 0 | **yes** (757 lookups) | engine state changed (Rpmx4 3696) |
| window, [8FD8] = 0 | **1** | 39 | **yes** (742) | changed |
| window, [8FD8] = **200** | 0 | 0 | **no** | identical to stock |

- So FACT: the hot-start byte [8FD8] holds MFA off until Atmr1 ≥ its value (200 > Atmr1 123).
- The mid and cold bytes follow the same routine (Check_Timers), which `cl_timers` already
  shows.
- MFA in stock A9L is disabled four ways:
  - the RPM window (Mfanlo > Mfanhi);
  - Mfall = 1.0;
  - Vsmpg = 254 mph;
  - and, at a steady cruise, Mfasn.
- With MFA running, Mfamul never left 0 at the read, so the MFA spark adder 0x96B4 still
  contributed nothing. Mfamul's ramp (67E2-67F7) needs Mfa_on at the end of the pass; not
  followed further (batch C owns 0x9069/0x9A4E).
- FACT: the layout and consumer, from the listing and the census read at 66FA in every running
  condition.
  - Semantics, listing 374F-3785 (CY = 1 means "not yet"):
    - hot (Tcstrt ≥ CThigh 170 °F): elapsed when Atmr1 ≥ [8FD8] = 75 s;
    - mid: Atmr1 ≥ [8FD9] = 189 and Atmr2 ≥ [8FDA] = 0;
    - cold (Tcstrt ≤ CtLow 56 °F): Atmr1 ≥ [8FDB] = 0 and Atmr2 ≥ [8FDC] = 189.

## 5. Dwell (9748, 9760, [944A], [945A], [945B])

Update_dwell 5852-58AF (FACT):
- Runs only when Tfi_dwell [944A] ≠ 0. It is 0 in A9L, so the TFI module sets the dwell.
- Coil-temperature blend, Sub14 46E8 with signed byte multiplies:
  `T = (w·ACT + (128 − w)·ECT) >> 7`, where w = DWLWF [945A] = 112.
- T > DWLTBP [945B] (signed `jle`) selects 0x9760; otherwise 0x9748.
- The input is (uns)Vbat; the result goes to Dwlbse (0x23E).
- Dwlbst (0x23A) = Dwlbse·0xCB73 >> 16, and Calc_dwell subtracts it from a time built from the
  PIP period Rba (2CD0-2CE5). Rba is in 2.4 µs ticks: 3125 at 2000 rpm (p5).
- So one Dwlbse count = 2.4 µs × 0xCB73/65536 = **1.9073 µs = 2⁻¹⁹ s**: 1573 = 3.00 ms,
  2621 = 5.00 ms.
- CONFLICT with the XDF YEq X/512 ms (1.953 µs per count). The XDF description itself says
  "Y conversion might be X/524288", which agrees with the code.

| Probe | Variant | Dwlbse | Dwlbst | Table read |
|---|---|---|---|---|
| p6 | [944A] = 0 (stock) | 0 | (stale 2082) | none |
| p6 | [944A] = 1 | **1648** = fn9760(227) | 1309 = 1648·0xCB73 >> 16 | 0x9760 |
| p6 | + 9760 all Y = 2000 | 2000 | 1589 | 0x9760 |
| p6 | + 9748 all Y = 1000 | 1648 | 1309 | 0x9760 (T = 88 > 38) |
| p6 | + [945B] = 0x7F, 9748 = 1000 | **1000** | 794 | 0x9748 |
| p6c | w = 112, [945B] = 0x57 / 0x58 | 1648 / **1000** | | T = (112·87 + 16·97) >> 7 = 88: 88 > 87 → hot; 88 ≤ 88 → cool |
| p6c | w = 0x7F / 0, [945B] = 90 | 1000 / 1648 | | ACT-only 87 → cool; ECT-only 97 → hot |
| p6b | w = 0x80, [945B] = 90 | 1000 | | 0x80 is −128 in the signed multiply (T = −87), not "1.000" |
| `t1/confirm.jsonl` | cold start at 25 °C with [944A] = 1 | | | 0x9748 read 10 times on its own |

## 6. Knock (9778, 9784, 9792, [9460], [9461], [9470], [9472])

UPd_KnkRet 6D17-6DA9 (FACT) runs on every new PIP:
- X = Rpmx4 >> 7 = **RPM/32**. The listing's "RPM/128" at 6D24 is wrong.
- Htime_beta (0x226) = fn9792(X)·128 + WOPEN [9470].
- Htime_delta (0x228) = fn9784(X) × Rba (PIP period, 2.4 µs) × 64 >> 16, + WINLEN [9472].
  That is **Y/1024 of the PIP period**.
- Retinc (0xE2) = fn9778(X).
- Knock_chk 2A4C-2A6E: only with Knock_enabled, Knock_occurred and Tipret = 0. Then
  Spkadv[cyl] −= Retinc, floored at Retlim [9460]; Saftot = Spkadv + Saf (2AB7-2AC8). So Retinc
  is in **0.25° per knock event**.
- The advance recovery at 6D89 adds 1 count (0.25°, not the listing's "1 degree"), capped at
  ADVLIM [9461].
- Kihp [947A] = 0. The census poke_knock (947A = 1) never set Knock_enabled. So the RAM results
  are observable and the spark effect is not.

p5:
- Setup: `hold 2000`, throttle 15 %; 0.5 s per variant.
- State: X = 62; Rba **3125** (= 7.5 ms / 2.4 µs); Retinc 15; Htime_beta 32768; Htime_delta 9.

| Variant | Retinc | Htime_beta | Htime_delta | Expected |
|---|---|---|---|---|
| stock | 15 | 32768 | 9 | fn9778(62) = 15; fn9792 = 0; fn9784(62) = 3 → 3·3125/1024 = 9.2 |
| 9778 all Y = 8 | **8** | | | |
| 9784 all Y = 10 | | | **30** | 10·3125/1024 = 30.5 |
| 9792 all Y = 2 | | **33024** | | 2·128 + 32768 |
| [9470] WOPEN = 0 | | **0** | | |
| [9472] WINLEN = 100 | | | **109** | +100 |
| p5b: 4000 rpm hold, stock | 9 | 32768 | 35 | X 124: fn9778 = 9; fn9784 = 23 → 23·1563/1024 = 35.1 |

- The XDF's "sec/degrees" for 9778 does not fit 2A5F. Y is a retard step in 0.25° per knock
  event: CONFLICT on the unit.
- The PIP-fraction meaning of Htime_beta (XDF WOPEN X/32768, so 9792 Y/256) needs Sub39
  6CE5-6D08 (× PIPH_PW × Mkay, ×2 by a branch). It is not traced, so it stays INFERENCE.

## 7. Ledger check

- **Merge.** `t1/merge.py` pastes trace-1.toml into a copy of `research/09-calibrations/GUFB/`,
  at `t1/ledgers/GUFB/ledger.toml` with code.sig. It replaces the five axes and inserts the rest
  in section order.
- **Load.** `eec-bench --ledgers t1/ledgers A9L.bin` with `info` + `definition`: no refusals.
  The definition has 13 tables and 36 functions (11 built-in + 2 profile-only kept out + 25 new).
- **Confirmed by a run.** `t1/confirm.jsonl` runs a cold start, idle, part throttle, a dashpot
  close and WOT, with [944A] = 1.
  - The lookups list **all 24 read functions as `confirmed: true`** (the caller's width and signs
    equal the entry's), each with its new name.
  - 0x92D6 is not read (drive only).
- **References.** Every `reference` array equals the ROM bytes, pair by pair, ending at the
  X-minimum pair as `read_function` stops.
- **Tests.** Adding 25 definition functions changes `Definition.functions`. Tests that pin it
  will need their goldens refreshed: `tests/data/a9l-definition.txt` (§12 of ledger-format.md)
  and any count of 11. The entries do not set `definition = false`, because the point is that
  the UI shows them.

## 8. Corrections found (listing, research, XDF)

| Where | Says | Code / probe says | Label |
|---|---|---|---|
| Listing 5603 `jc`, 5667 `jc`, 586B `jle`, 6D9B `jle` pseudo-C | conditions printed inverted ("R34 > R36", "Atmr1 > R38", "R34 < [945b]", "R30 < ADVLIM") | the body runs when R34 < R36, Atmr1 < fn9568, blend > DWLTBP, R30 > ADVLIM (probes p4, p6c) | FACT |
| Listing 4AAA, 4CDA | "R30 = Mult_bp311" | `a1` = immediate 0x0200 | FACT |
| Listing 9431 data line | "97,00 closed throttle spark adder" | ROM 0x9432 = 0x0000 (the data listing is one byte off here) | FACT |
| Listing 6D24 | "RPM / 128" | Rpmx4/128 = RPM/32 | FACT |
| Listing 6D89 | "add 1 degree" | 1 count = 0.25° | FACT |
| a9l-tables-and-idle.md §2.1 | 95C4 = sea level and 9614 = altitude "INFERENCE from the BP functions" | confirmed by probe (§2.2) | FACT now |
| GUFB.xdf 0x9748/0x9760 YEq | X/512 ms | 2⁻¹⁹ s per count (1000/524288 ms) | CONFLICT |
| GUFB.xdf 0x9778 YUnits | sec/degrees | 0.25° per knock event | CONFLICT |
| GUFB.xdf TTNOV 0x9448 | X*4 rpm/mph | RPM > 2·TTNOV·Mph_FiltH (55F2-5603; probe p10: boundary between 24 and 26 at 33 mph, 1664 rpm) | CONFLICT (the code's scale FACT; the mph unit INFERENCE) |
| GUFB.xdf 0x90B9 desc | "also used in part throttle spark and EGR" | true, but only through the MFA tables × Mfamul, which is always 0 in stock A9L (§4.3) | FACT |
| GUFB.xdf 0x945A desc | "set to 1.000 to run off ACT alone" | signed byte: 0x80 is −128; the maximum is 0x7F (127/128) | FACT |

## 9. Not done, and why

- **fn92D6** (drive): defined from the listing and the ROM only. It needs Dndsup; the census
  never read it, and no probe was run.
- **MFA tables 0x9069/0x9A4E** (batch C): probe p11c shows how to reach them (five pokes, §4.3).
- **Knock spark effect** (Retinc and the limits acting on Saftot): needs Knock_enabled. The
  census poke of Kihp did not set it. The RAM results above are what is shown.

## 10. Probe command logs
Folder (scratch): `probes/ (the `.jsonl` scripts are kept; the `.out` responses were not)`. Each `<name>.jsonl` is the eec-bench script, run as `eec-bench <A9L.bin> --script <name>.jsonl` (environment in the table); `<name>.out` holds the raw responses. Below: the setup routine, the run length, and the `poke_cal` bytes of each variant (each variant starts with `restore base`).

**p1_part_throttle**: routine `ambient 20; warmup 1; engine-temp 88; hold 2000; start; wait 5; throttle 15; wait 15`; run 2.0 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x94EF=F8, 0x94F1=F8, 0x94F3=F8, 0x94F5=F8
- variant 3: 0x98EF=40, 0x98F1=40, 0x98F3=40, 0x98F5=40
- variant 4: 0x94F9=80, 0x94FB=80, 0x94FD=80, 0x94FF=80, 0x9501=80, 0x9503=80
- variant 5: 0x90BA=40, 0x90BC=40, 0x90BE=40, 0x90C0=40
- variant 6: 0x94DC=FF FF, 0x94E0=FF FF, 0x94E4=FF FF, 0x94E8=FF FF, 0x94EC=FF FF
- variant 7: 0x8CE0=00 00, 0x8CE4=00 00, 0x8CE8=00 00, 0x8CEC=00 00, 0x8CF0=00 00, 0x8CF4=00 00
- variant 8: 0x8CFC=00 03, 0x8D00=00 03, 0x8D04=00 03, 0x8D08=00 03, 0x8D0C=00 03, 0x8D10=00 03
- variant 9: 0x948A=00 00, 0x948E=00 00, 0x9492=00 00, 0x9496=00 00, 0x949A=00 00, 0x949E=00 00, 0x94A2=00 00
- variant 10: 0x8D34=00 01, 0x8D38=00 01, 0x8D3C=00 01, 0x8D40=00 01, 0x8D44=00 01
- variant 11: 0x8D48=00 02, 0x8D4C=00 02, 0x8D50=00 02, 0x8D54=00 02

**p2_wot**: routine `ambient 20; warmup 1; engine-temp 88; hold 3000; start; wait 5; throttle 100; wait 6`; run 1.0 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x9529=F8, 0x952B=F8, 0x952D=F8, 0x952F=F8, 0x9531=F8
- variant 3: 0x9533=F8, 0x9535=F8, 0x9537=F8, 0x9539=F8, 0x953B=F8, 0x953D=F8, 0x953F=F8
- variant 4: 0x9541=F8, 0x9543=F8, 0x9545=F8, 0x9547=F8
- variant 5: 0x9529=10, 0x952B=10, 0x952D=10, 0x952F=10, 0x9531=10

**p3_ct_idle_hold700**: routine `ambient 20; warmup 1; engine-temp 88; hold 700; start; wait 40`; run 1.0 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x94C1=F8, 0x94C3=F8, 0x94C5=F8, 0x94C7=F8
- variant 3: 0x954F=20, 0x9551=20
- variant 4: 0x92F4=64 00, 0x92F8=64 00, 0x92FC=64 00, 0x9300=64 00, 0x9304=64 00
- variant 5: 0x92CF=64, 0x92D1=64, 0x92D3=64
- variant 6: 0x9442=10 00

**p3b_dashpot**: routine `ambient 20; warmup 1; engine-temp 88; hold 2000; start; wait 5; throttle 15; wait 10; throttle 0; wait 0.5`; run 0.3 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x92CF=64, 0x92D1=64, 0x92D3=64
- variant 3: 0x92F4=64 00, 0x92F8=64 00, 0x92FC=64 00, 0x9300=64 00, 0x9304=64 00

**p4_kicker**: routine `ambient 25; engine-temp 25; hold 1200; start; wait 5`; run 1.0 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x94CF=28, 0x94D1=28
- variant 3: 0x94CF=F8, 0x94D1=F8
- variant 4: 0x94CF=28, 0x94D1=28, 0x9569=00, 0x956B=00, 0x956D=00, 0x956F=00, 0x9571=00, 0x9573=00
- variant 5: 0x94CF=28, 0x94D1=28, 0x9569=04, 0x956B=04, 0x956D=04, 0x956F=04, 0x9571=04, 0x9573=04

**p5_knock**: routine `ambient 20; warmup 1; engine-temp 88; hold 2000; start; wait 5; throttle 15; wait 5`; run 0.5 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x9779=08, 0x977B=08, 0x977D=08, 0x977F=08, 0x9781=08
- variant 3: 0x9785=0A, 0x9787=0A, 0x9789=0A, 0x978B=0A, 0x978D=0A, 0x978F=0A, 0x9791=0A
- variant 4: 0x9793=02, 0x9795=02
- variant 5: 0x9470=00 00
- variant 6: 0x9472=64 00

**p5b_knock_4000**: routine `ambient 20; warmup 1; engine-temp 88; hold 4000; start; wait 5; throttle 30; wait 5`; run 0.5 s per variant.
- variant 1: stock (no poke)

**p6_dwell**: routine `ambient 20; warmup 1; engine-temp 88; hold 2000; start; wait 5; throttle 15; wait 5`; run 0.5 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x944A=01
- variant 3: 0x944A=01, 0x9762=D0 07, 0x9766=D0 07, 0x976A=D0 07, 0x976E=D0 07, 0x9772=D0 07, 0x9776=D0 07
- variant 4: 0x944A=01, 0x974A=E8 03, 0x974E=E8 03, 0x9752=E8 03, 0x9756=E8 03, 0x975A=E8 03, 0x975E=E8 03
- variant 5: 0x944A=01, 0x945B=7F, 0x974A=E8 03, 0x974E=E8 03, 0x9752=E8 03, 0x9756=E8 03, 0x975A=E8 03, 0x975E=E8 03
- variant 6: 0x944A=01, 0x945A=00, 0x945B=3E

**p6b_dwell_weight**: routine `ambient 20; warmup 1; engine-temp 88; hold 2000; start; wait 5; throttle 15; wait 5`; run 0.5 s per variant.
- variant 1: 0x944A=01, 0x945A=80, 0x945B=5A, 0x974A=E8 03, 0x974E=E8 03, 0x9752=E8 03, 0x9756=E8 03, 0x975A=E8 03, 0x975E=E8 03
- variant 2: 0x944A=01, 0x945A=00, 0x945B=5A, 0x974A=E8 03, 0x974E=E8 03, 0x9752=E8 03, 0x9756=E8 03, 0x975A=E8 03, 0x975E=E8 03

**p6c_dwell_weight**: routine `ambient 20; warmup 1; engine-temp 88; hold 2000; start; wait 5; throttle 15; wait 5`; run 0.5 s per variant.
- variant 1: 0x944A=01, 0x945A=7F, 0x945B=5A, 0x974A=E8 03, 0x974E=E8 03, 0x9752=E8 03, 0x9756=E8 03, 0x975A=E8 03, 0x975E=E8 03
- variant 2: 0x944A=01, 0x945A=00, 0x945B=5A, 0x974A=E8 03, 0x974E=E8 03, 0x9752=E8 03, 0x9756=E8 03, 0x975A=E8 03, 0x975E=E8 03
- variant 3: 0x944A=01, 0x945B=57, 0x974A=E8 03, 0x974E=E8 03, 0x9752=E8 03, 0x9756=E8 03, 0x975A=E8 03, 0x975E=E8 03
- variant 4: 0x944A=01, 0x945B=58, 0x974A=E8 03, 0x974E=E8 03, 0x9752=E8 03, 0x9756=E8 03, 0x975A=E8 03, 0x975E=E8 03

**p7_altitude_pt** (env `CENSUS_BP_HALF=17800 CENSUS_BARO_KPA=80`): routine `ambient 20; warmup 1; engine-temp 88; hold 2000; start; wait 5; throttle 15; wait 15`; run 2.0 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x94F9=00, 0x94FB=00, 0x94FD=00, 0x94FF=00, 0x9501=00, 0x9503=00
- variant 3: 0x98EF=80, 0x98F1=80, 0x98F3=80, 0x98F5=80

**p7b_altitude_wot** (env `CENSUS_BP_HALF=17800 CENSUS_BARO_KPA=80`): routine `ambient 20; warmup 1; engine-temp 88; hold 3000; start; wait 5; throttle 100; wait 6`; run 1.0 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x9529=00, 0x952B=00, 0x952D=00, 0x952F=00, 0x9531=00

**p8_mfa**: routine `ambient 20; warmup 1; engine-temp 88; start; wait 5; gear 1; throttle 20 over 1; wait until mph >= 12 timeout 15; gear 2; throttle 25; wait until mph >= 25 timeout 20; gear 3; throttle 12; wait 5`; run 120.0 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x8EA1=00, 0x8FE4=A0 0F, 0x8FE6=E0 2E, 0x8FF2=00 00
- variant 3: 0x8EA1=00, 0x8FE4=A0 0F, 0x8FE6=E0 2E, 0x8FF2=00 00, 0x8FD8=00
- variant 4: 0x8EA1=00, 0x8FE4=A0 0F, 0x8FE6=E0 2E, 0x8FF2=00 00, 0x8FD8=C8

**p9a_pt_scalars**: routine `ambient 20; warmup 1; engine-temp 88; hold 2000; start; wait 5; throttle 15; wait 15`; run 2.0 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x9434=08 00
- variant 3: 0x943E=40
- variant 4: 0x943F=40
- variant 5: 0x9440=00, 0x94DC=FF FF, 0x94E0=FF FF, 0x94E4=FF FF, 0x94E8=FF FF, 0x94EC=FF FF

**p9b_ct_scalars**: routine `ambient 20; warmup 1; engine-temp 88; hold 700; start; wait 40`; run 1.0 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x9432=10 00

**p9c_wot_scalars**: routine `ambient 20; warmup 1; engine-temp 88; hold 3000; start; wait 5; throttle 100; wait 6`; run 1.0 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x943A=10 00

**p10_ttnov**: routine `ambient 20; warmup 1; engine-temp 88; start; wait 5; gear 1; throttle 20 over 1; wait until mph >= 12 timeout 15; gear 2; throttle 25; wait until mph >= 25 timeout 20; gear 3; throttle 12; wait 10`; run 1.0 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x9448=18
- variant 3: 0x9448=1A
- variant 4: 0x9448=0A

**p11_mfa**: routine `ambient 20; warmup 1; engine-temp 88; start; wait 5; gear 1; throttle 20 over 1; wait until mph >= 12 timeout 15; gear 2; throttle 25; wait until mph >= 25 timeout 20; gear 3; throttle 12; wait until mph >= 33 timeout 30`; run 100.0 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x8FE4=A0 0F, 0x8FE6=E0 2E, 0x8FF2=00 00
- variant 3: 0x8FE4=A0 0F, 0x8FE6=E0 2E, 0x8FF2=00 00, 0x8FD8=00
- variant 4: 0x8FE4=A0 0F, 0x8FE6=E0 2E, 0x8FF2=00 00, 0x8FD8=C8

**p11b_mfa**: routine `ambient 20; warmup 1; engine-temp 88; start; wait 5; gear 1; throttle 20 over 1; wait until mph >= 12 timeout 15; gear 2; throttle 25; wait until mph >= 25 timeout 20; gear 3; throttle 12; wait until mph >= 33 timeout 30`; run 100.0 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x8FE8=FF FF, 0x8FE4=A0 0F, 0x8FE6=E0 2E, 0x8FF2=00 00
- variant 3: 0x8FE8=FF FF, 0x8FE4=A0 0F, 0x8FE6=E0 2E, 0x8FF2=00 00, 0x8FD8=00
- variant 4: 0x8FE8=FF FF, 0x8FE4=A0 0F, 0x8FE6=E0 2E, 0x8FF2=00 00, 0x8FD8=C8

**p11c_mfa**: routine `ambient 20; warmup 1; engine-temp 88; start; wait 5; gear 1; throttle 20 over 1; wait until mph >= 12 timeout 15; gear 2; throttle 25; wait until mph >= 25 timeout 20; gear 3; throttle 12; wait until mph >= 33 timeout 30`; run 100.0 s per variant.
- variant 1: stock (no poke)
- variant 2: 0x8EA1=00, 0x8FE8=FF FF, 0x8FE4=A0 0F, 0x8FE6=E0 2E, 0x8FF2=00 00
- variant 3: 0x8EA1=00, 0x8FE8=FF FF, 0x8FE4=A0 0F, 0x8FE6=E0 2E, 0x8FF2=00 00, 0x8FD8=00
- variant 4: 0x8EA1=00, 0x8FE8=FF FF, 0x8FE4=A0 0F, 0x8FE6=E0 2E, 0x8FF2=00 00, 0x8FD8=C8

