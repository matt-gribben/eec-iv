# trace-3: census batch C (idle and ISC, A/C, EGR, purge, thermactor timers)

The ledger entries were in `trace-3.toml`; they are merged into `research/09-calibrations/GUFB/ledger.toml` and the batch file was not kept. This file holds the evidence: the listing lines, the runs and what each run predicted.

All 34 batch-C entries are traced and each has a poke run whose result matched the prediction. That makes 28 functions, 2 tables and 4 timer sets, plus the two existing axes (`ect_isc`, `atmr3`), which now name their normaliser in `source`. Another 14 calibration scalars are read beside these entries; they are written as scalars.

The merged ledger (GUFB ledger plus trace-3) loads through the real loader:
- Command: `eec-bench --ledgers t3/ledgers`, which reports `"builtin": false`.
- `definition` lists 15 tables and 39 functions.
- Every function `reference` was taken from the session's `function_points`, using the entry's `x_signed`.
- Every scalar `reference` was compared with the ROM bytes, with 0 mismatches (`t3/refs.py` and the check in section 1.3).

The labels follow ledger-format §3:
- **FACT**: the address, the layout, the input variable, the use, and any ratio the code fixes.
- **INFERENCE**: physical units that rest on the ledger's existing chains (lb/min, inHg, inH2O, V, %).
- **CONFLICT**: recorded in `conflict` keys and summarised in section 6.

## 1. Method

### 1.1 Tools

The scratch tools are in `a9ldef/t3/`. They do not touch the repo, `runs/` or `repo/`.

| File | What it does |
|---|---|
| `h.py` | Run harness. It builds a jsonl script (pokes, `plant engine`, routines, `read` of RAM) and runs the instrumented `eec-bench` on the openeec A9L.bin. It also holds a ROM model for predictions: the integer semantics of the function lookup 35B7/360C and of the table lookup 36EA/371F, with the pokes applied. |
| `exps.py`, `exps2.py` | Each experiment runs twice in parallel: a baseline, and the same script with the poke lines added. Results go to `results.json` and `results2.json`. The scripts and outputs go to `t3/out/x_<name>_{base,poke}.{jsonl,out}`. |
| `refs.py` | Writes `refs.json`: the `function_points` of every entry, with the call site's signs. |
| `xdfraw.py` | Reads GUFB.xdf directly. `tools/xdf.py` drops the `YEq` of 1-D functions: for every function in xdf.json the Y equation is the identity ZEq, while the XDF has, for example, `YEq = X*8` rpm for FN825A. |

The runs use these routine texts. The poke variant adds `{"cmd":"poke_cal",...}` before `plant`.

- **Idle (hot start):**
  - `ambient 20 / warmup 1 / engine-temp 88 / start / wait 3`
  - read at 3 s
  - `wait 7` and read at 10 s
  - `wait 20` and read at 30 s
  - `wait 40` and read at 70 s
- **Cruise (hot start, dyno):**
  - `ambient 20 / warmup 1 / engine-temp 88 / hold 700 / start / wait 5 / throttle 15 / rpm 2000 over 3 / wait 60`
  - read at 68 s
  - `wait 50` and read at 118 s
  - `wait 60` and read at 178 s
  - Altitude runs add `CENSUS_BP_HALF=17800 CENSUS_BARO_KPA=80`, which gives Bp 190.
  - PFE runs poke `0x97D9 = 1` in both the baseline and the variant.
- **Dashpot:**
  - idle start, then `wait 17 / hold 1500 / throttle 25 over 0.2 / wait 3`
  - read "open"
  - `throttle 0 over 0.05 / wait 0.3` and read
  - `wait 1` and read
  - `wait 3` and read
- **WOT and A/C** (`CENSUS_NDS=450`, so A/C is requested):
  - `hold 700 / start / wait 8 / rpm 3000 over 2 / throttle 100 over 0.3 / wait 2`
  - read at 2 s, 6 s and 12 s of WOT
  - then 10 % throttle, read at 2 s and 5 s
- **Crank:** `engine {ambient 20, temperature 88}`, then `engine {mode crank}`, then `run 0.3` and read, then `run 0.5` and read.
- **Ctnq:** `hold 700 / start / wait 10 / rpm 1100 over 2 / wait 8`, then read.

### 1.2 Reading the listing

- **The pseudo-C after `jc` and after signed `jle`/`jgt`/`jge` gives the jump's condition as the body's condition** (FACT: opcode semantics, cross-checked against runs). Examples:
  - **58EB:** `cmpw R3a,800; jc 58fb` is printed `if (R3a > 800) {crank ISC lookup}`. The lookup actually runs when Tslpip < 0x800, and run 935A reads 0x935A while cranking.
  - **5982:** `jc 5992` is printed `if (Atmr1 > Tkdtm) {fn92C0}`. The adder applies while Atmr1 < 25 s: run 92C0 shows it at 10 s and not at 30 s.
  - **6876:** `jc 687b` is printed `if (R42 > TP) Acwflg = 1`. The flag is actually set when TP > TPS_Min + [0x9408]; otherwise its own hysteresis line at 6882 would contradict it.
  - **619C, 6698 (`jle`, signed):** the printed sense is reversed. Ctnflg needs ECT > CThigh, as in run 955A.
  - The `goto` forms (`if (X) goto L`) are printed correctly.
- **Short indexed offsets are signed** (FACT: base registers read from the running module, R74 = 0x027E, R72 = 0x0180, R76 = 0x037A). So:
  - `[R74+a]` is 0x288, which is Em; the listing header's "188 Eftrff" belongs to `[R72+8]` = 0x88.
  - `[R74+80]` is 0x1FE (Bp).
  - `[R74+de]` is 0x25C (Load).
- **The calibration base registers** read in the run are:
  - Rf0 0x8C00, Rf2 0x8E5A, Rf4 0x8FD6, Rf6 0x93A8
  - Rf8 0x9430, Rfa 0x97A8, Rfc 0x9A7E, Rfe 0x9E5A
- **The census `routine` column says "Sub31@5293" for 0x99AE, 0x99FE, 0x98E2, 0x98F8, 0x991C, 0x9926 and 0x9986. This is a labelling slip, not a different routine.**
  - Sub31 (5293-52AB) is the clamp helper, called from 51B8 and 547F.
  - The table code from 52AC to 5417 belongs to Calc_EVP. The jumps at 5284/5287 skip Sub31's body to reach it.

### 1.3 References

`refs.json` holds the `function_points` output with the call site's signs. The ledger form is the unsigned raw pairs, reversed. Point counts equal the census "points used" for all 28 functions.

For the scalars, the 18 `reference` values equal the ROM bytes (byte, or little-endian word, × count).

## 2. Idle speed and ISC (Update_Idle 58B0-5EC3)

RAM used:

| Variable | Address | Unit |
|---|---|---|
| Dsdrpm | 0x166 | desired RPM / 16 |
| Desnlo | 0x164 | |
| Desmaf | 0x158 | 1/4096 lb/min, INFERENCE |
| Daspot | 0x15C | |
| Ipsibr | 0x154 | |
| Iscflg | 0x157 | |
| Ibgpsi | 0x160 | |
| Iscdty | 0xB8 | 0x8000 = 100 % |
| Debyma_fm | 0x262 | |
| KAM cell (Isflag 2) | 0x7E8 | |

Baseline idle, hot start: ECT 194-196 °F, ACT 122 °F at 70 s, Tcstrt 95 (190 °F), Bp 240.

| t (s) | Rpmx4 | Dsdrpm | Desnlo | Desmaf | Ipsibr | Iscdty | Debyma_fm |
|---|---|---|---|---|---|---|---|
| 3 | 3464 | 52 | 2741 | 3524 | -672 | 13628 | 1271 |
| 10 | 3080 | 48 | 1717 | 2940 | -912 | 10476 | 687 |
| 30 | 2788 | 46 | 1024 | 2612 | -683 | 7556 | 359 |
| 70 | 2900 | 46 | 1024 | 2654 | -642 | 8060 | 401 |

**Desired RPM** (FACT, listing 593F-5B2D, after the jc correction):
- R40 (RPM/8) = fn8DC4(ECT) + fn8DD4(ACT) + fn955A(Ctntmr) [if Ctnflg] + Bzzrpm 8 [if Atmr1 < 80] + fn92C0(Tcstrt) [if Atmr1 < 25].
- Desnlo: a rise is taken at once; a fall is filtered (5AB9 path 59BF-59DE).
- Then R40 + Nubase 84, and Dsdrpm = R40 / 2.
- Check: at 70 s, R40 = 8 (Bzzrpm only) gives (8 + 84) / 2 = 46, which is the value read.

**Feed-forward air** (FACT):
- Desmaf = 2·((A·M) >> 2) + Daspot + 2·(Ipsibr asr 1) + 2·(KAM asr 1).
- A = fn939C(Dsdrpm); M = 0x9366[row fn9AFC(Atmr3)][column fn924C(ECT)].
- At 70 s: A = fn939C(46) = 103 and M = cell[5][4.875] = 64, giving 2·((103·64) >> 2) = 3296 = 2654 + 642. KAM is 0 because the KAM is fresh.

| Entry | Poke | Prediction | Result |
|---|---|---|---|
| 0x8DC4 | Y of pairs X=103, X=90 → 20 (ECT 180-206 °F) | Dsdrpm +10 | Dsdrpm 46 → **56** (70 s), Desnlo 1024 → 3584 = 14<<8. Engine 725 → 902 rpm (desired 896) |
| 0x8DD4 | Y of pairs X=88, X=-128 → 20 (ACT < 176 °F) | Dsdrpm 56 | **56**; engine 892 rpm |
| 0x955A | Y at X=220, X=5 → 20 | Dsdrpm 56 (Ctnflg = 1, Re8 = 6) | **56** at 30 and 70 s |
| 0x955A site 2 | Y = 40 flat, held 1100 rpm (Rpmx4 4400) | threshold 3400 → 4680: Ctnq set (base clears above 4200) | R24 64 → **66** (Ctnq), Re8 9 → **6** (Ctnflg 1), Dsdrpm 47 → 67 |
| 0x92C0 | Y at X=127, X=50 → 30 | R40 = 8 + 30 = 38, so Dsdrpm (38 + 84) / 2 = 61 while Atmr1 < 25 | **61** at 10 s; 50 at 30 s (filter decaying); 46 at 70 s. Engine 998 rpm at 10 s |
| 0x939C | Y at X=122, X=42 → 150 | Desmaf − 2·(Ipsibr asr 1) = 2·((150·64) >> 2) = 4800 | 3162 + 1638 = **4800** (Ipsibr at the clamp −1638) |
| 0x924C | Y → 32 (column 2.0) | M = cell[5][2] = 83, so 2·((103·83) >> 2) = 4274 | 2670 + 1604 = **4274**; lookup cursor column 4.875 → **2.000** |
| 0x9AFC | Y at X=65535, X=30 → 512 (row 2.0) | M = cell[2][4.875] = 72, so 3708; no change before 30 s | 2786 + 922 = **3708** at 30 and 70 s; 3 and 10 s identical to base; cursor row **2.0** |
| 0x9286 | Y above 600 rpm → 1000 | Debyma_fm = Desmaf + 1000 − 2253 (base Desmaf − 2253) | 1658 + 1000 − 2253 = **405** at 70 s; holds at all four reads (base 401 = 2654 − 2253) |
| 0x929A | Y → 64 | Iscdty = fn9256(Debyma_fm·239/240) / 2 | 8889, 9074, 8428, 8428 = **fn9256(X)/2 exactly** at 3, 10, 30, 70 s |
| 0x92B2 | all Y → 0 | no integral: Ipsibr stays 0 | **0** at every read (base −672 to −912); engine idles 854 rpm against 736 desired |
| 0x930E | Y → 65535 | Ibgpsi never reaches Y, so Ipsibr stays exactly 0 | Ipsibr **0** at every read (base −672, −912, −683, −642); Ibgpsi 172, 506, 1443, 3316 (+48 per s) |
| 0x930E | Y → 200 | integral updates every 200 passes instead of 5 | Ipsibr −51 at 10 s (base −912), −269 at 70 s (base −642); Ibgpsi read 172, 105, 45, 149 (below 200 at every read) |
| 0x935A | Y at X=127, X=90 → 100 | Iscdty = 100 << 8 = 25600 while cranking | **25600** at 0.3 and 0.8 s (base 19712 = 77 << 8) |
| 0x932A | all Y → 1 | after throttle close Daspot falls 1 per 0x932A lookup | 4096 → 4076 → 4035 → 3911 at 0.3, 1.3 and 4.3 s. From 0.3 s on, the drop equals the change in the 0x932A lookup count (run 932A_lk: 41 and 124). In the first 0.3 s it falls 20 against 12 lookups, because the open-throttle path still ran during the 0.05 s close. Base 4088 → 1951 → 1318 → 0 |
| 0x9346 | all Y → 1000 | Daspot = 1000 while open | **1000** (base 4088 = fn9346(5992)) |

**Background pass rate** (FACT for these runs; INFERENCE as a general constant):
- **What a pass is:** Update_Idle is vector 21CC of task list A, the normal-running list, and appears once there. Its other vector, 221E, is in list C, the running self-test. So "per pass" means once per run of list A. The same holds for Calc_EVP 21BA, Calc_EGR 21BC and Upd_canpTm 21C8.
- **At idle:** 0x9366, looked up once per Update_Idle run, counted 3408 in 70.5 s, so about 48 passes/s (21 ms). Ibgpsi in run 930E_max rose 506 → 3316 between 10 and 70 s, which is 47 per s.
- **At 1500 rpm held with the throttle closed:** 41 passes/s (run 932A_lk).
- This settles the research's open question (a9l-tables-and-idle.md section 6.5) for these conditions: fn930E's 5 passes are about 0.1 s.

## 3. A/C WOT cut-out (Sub35 686A-68B5, Update_AC 63DD-648B)

**The logic** (FACT, after the jc correction at 6876):
- **Acwflg** (Reb.7) is set when TP > TPS_Min + [0x9408] (34560 = 540 counts). It is cleared when TP < that − [0x940A] (20 counts).
- **Acwtmr** (0x214) counts seconds while Acwflg is set and stops at 254.
- **Wcotmr** (0x215, 1/8 s, counting up) is zeroed while fn8D56(TP − TPS_Min) > Acwtmr.
- **The relay:** while the A/C is requested and Wcotmr < [0x93FD] (24 = 3 s), Update_AC sets WOT_AC (R46.6, the relay that turns the A/C off).
- So Y is the longest A/C cut at WOT, in seconds, and 255 means the A/C stays off for the whole WOT period.

**Run 8D56** (CENSUS_NDS 450, held at 3000 rpm, WOT; Y at X=65535 and X=35840 set to 3):

| WOT time | Acwtmr | Wcotmr base / poke | R46 base / poke |
|---|---|---|---|
| 2 s | 2 | 0 / 0 | 0xC0 / 0xC0 (cut in both) |
| 6 s | 6 | 1 / **31** | 0xC8 / **0x80** (A/C on in the poke) |
| 12 s | 12 | 0 / **79** | 0xC8 / 0x88 |

After WOT, the base Wcotmr counts 18 → 42 and the A/C returns once it passes 24. This matches the prediction: Acwtmr reaches 3 at about 2.2 s, then the counter rises 8 per s.

## 4. EGR (Sub30 5103, Calc_EVP 5136-54D8, Calc_EGR 54D9-5586)

### 4.1 Conditions (FACT)

- **Egren** (R28.0) requires all of the following:
  - not cranking;
  - Fmem_flags & 0xFA = 0;
  - the EGR timer set expired (0x97C7);
  - Apt bit 0 clear. Rd0 reads 0xFF at closed throttle, 0 at part throttle and 1 at WOT (run x_apt), so EGR is off at closed throttle and at WOT. This is why 0x99AE and the rest are absent from idle and long_idle in the census;
  - on sonic EGR only, EVP_Raw > EVP_Def − EGRDB.
- **Egr_type 0x97D9 = 0**, so A9L runs sonic EGR, and 0x98B0, 0x98BA, 0x995E and 0x9986 (the PFE path) are not read on the stock calibration.

### 4.2 Desired EGR

The chain (FACT, listing 52AC-53AE):
1. sum = (T99AE · fn98EE(Bp)) >> 7 + (T99FE · fn98F8(Bp)) >> 7. Scale_R3c (584A) is a signed multiply by R38, then >> 7.
2. t = (fn98E2(ECT) · fn991C(ACT) · sum · 8) >> 16.
3. Egrate (0x16F) = (Egr_mult [0x97CD] = 128 · t) >> 8, times Tsegre/EGRMPT after a cold start, plus [0x97CC] (0), clamped to 255.
4. In the base cruise, fn98EE(240) = 128 and fn98F8(240) = 0. At Bp 190, Mult_bp212A reads 0 and fn98F8 gives 128.

The prediction for cell 40, ECT multiplier 127 and ACT multiplier 128: (127·128·40·8) >> 16 = 79, then (128·79) >> 8 = **39**.

**Units of Egrate and Egract** (the ratio is FACT, the absolute unit INFERENCE):
1. The desired flow fed to fn9926 is X = (Egrate·164·Ampem >> 21) · 956 / Bp. At sea level that is Egrate·Ampem / 3197.
2. Em = fn9904(EVP) · Bp/239, and fn9904 holds exactly the pairs of fn9926 with X and Y swapped, so at steady state Em ≈ X.
3. Egract = Em·3200 / Ampem = Egrate·3200/3197 ≈ Egrate. So Egrate and Egract share one unit; the base cruise reads Egrate 26 and Egract 23.
4. If Ampem is in 1/1024 lb/min, Em in 1/128 lb/min (XDF FN219A/FN221) makes Egrate/4 a percentage, which agrees with XDF FN908A "X/4 EGR%". The listing comment "EGRACT = 100*EM/AMPEM" is off by the factor 4.

### 4.3 Base values

Cruise at 2000 rpm, 15 % throttle, Load ≈ 0.28:

| Condition | Egrate | Egract | Delopt | Egrdc | Em | Evp |
|---|---|---|---|---|---|---|
| Sea level, 68 s | 26 | 23 | 18432 | 19714 | 30 | 18176 |
| Altitude, Bp 190, 68 s | 22 | 18 | 16128 | 16899 | 19 | 15936 |
| PFE (0x97D9 = 1), 68 s | 26 | 0 | 0 | 29491 | 0 | 19648 |

In the PFE row, Desem = 31, Desdp = 2500, Bpcor = 244 and EPT_Filt = 26258.

### 4.4 Poke runs

| Entry | Poke | Prediction | Result |
|---|---|---|---|
| 0x99AE | 80 cells = 40 | Egrate 39 | **39** at 68, 118, 178 s; Delopt 18432 → 25856 and Evp follows |
| 0x99FE, sea level | 80 cells = 40 | no change (weight 0) | **no change** (control) |
| 0x99FE, altitude | 80 cells = 40 | Egrate 39 from the altitude table alone | 22 → **39** |
| 0x98F8 | both runs 99AE = 40 and 99FE = 20; Y at X=255, X=222 → 128 | sum 60, so 59 | 39 → **59** |
| 0x98E2 | both 99AE = 40; Y at X=115, X=65 → 64 | (64·128·40·8) >> 16 = 40, then 20 | 39 → **20** |
| 0x991C | both 99AE = 40; Y at X=28, X=0 → 64 | 39 >> 1 = 19 | 39 → **19** |
| 0x9926 | all Y → 100 | Delopt → 100·256 + EVP_Def 6144 = 31744 | **31744** at all reads |
| 0x9942 | all Y → 0 | Egrdc held at EGRDCOFF 11469 | **11469** at all reads; Evp 18176 → 12096 |
| 0x9942 | all Y → 500 | Egrdc at the 0x7333 clamp | **29491** by 68 s |
| 0x9942, PFE site | 97D9 = 1 in both; Y → 0 | Egrdc = EGRDCOFF | 29491 → **11469** |
| 0x9904 | all Y → 100 | Em = 100·240/239 = 100; Egract = 320000/Ampem | Em **100**; Egract 68, 66, 65 against Ampem 4661, 4792, 4864 (**all exact**) |
| 0x98B0 (PFE) | Y at X=255, X=196 → 200 | Bpcor = 200 | 244 → **200** |
| 0x98BA (PFE) | all Y → 30000 | R40 = 30000·0xEF00/(244·128) = 58770; Delpr = R40 − EPT term | Delpr **58770** (the EPT term is 0 because EPT_Filt = KEptzer = 6144 in the poked run) |
| 0x995E (PFE) | all Y → 8192 | Em = high byte of 2·((8192·(240·75 + 0x3A75)) >> 16) = 32 | Em **32** |
| 0x9986 (PFE) | all Y → 0 | Desdp target = (R40 >> 2)·4, R40 = fn98BA(2·AM)·61184/31232 | Desdp **4096, 4284, 4412** against R40 4098, 4286, 4415 (exact) |

**Plant note:**
- In the PFE runs the plant's exhaust-pressure input moves with EGR duty: EPT_Filt is 26258 in the base run and 6144 or 11851 in the poked runs.
- In the PFE base run Delpr stays 0, because the EPT term (12800) exceeds R40 (4098). So the stock-plant PFE path computes no EGR flow.
- This affects only conditions with 0x97D9 poked; the sonic path that A9L uses is consistent (Egract tracks Egrate).

## 5. Purge and thermactor (Upd_canpTm 6335-63C7, Upd_air_mgt 6191-62B4)

**Purge** (FACT):
- **Conditions:** the timer set 0x93F6 has expired; Hvq1 is set (ECT < 230 °F, cleared above 236 °F, [0x93ED]/[0x93EE]); Nactmr ≥ [0x93F0] = 1 s; and closed loop, or [0x93EF] ≠ 0.
- **Duty:** Purgdc (0x12C) = (fn9A66(Cprgtmr) · ((2·fn9A72(AM/128)·fn9A5A(Prgtmr)) >> 8)) >> 7. The duty is Purgdc/128, because on-time = Purgdc·0xA3·2 >> 8 of the 0xA3 period.
- **Base cruise:** purge starts after the hot delay of 165 s. At 178 s, AM = 4064 gives X = 31, so fn9A72 = 45 + (11·6)/20 = 48 = Purgdc, as read.

| Entry | Poke | Prediction | Result (178 s unless stated) |
|---|---|---|---|
| 0x9A72 | all Y → 100 | 100 | **100** |
| 0x9A5A | Y → 64 | (128·((2·48·64) >> 8)) >> 7 = 24 | **24** |
| 0x9A66 | Y at X=255, X=8 → 64 | (64·48) >> 7 = 24 | **24** |
| 0x93F6 | byte 0 (hot) → 100 | purge from 100 s | at 118 s: Purgdc 0 → **48**, Prgflg 0 → **1** |
| 0x97C7 | byte 0 (hot) → 200 | no EGR in the run | Egren **0**, Egrate 26 → **0** at all reads |

**Thermactor** (Thrmhp [0x9E65] = 1; the bits are FACT):
- If the timer set 0x93B6 has not expired, or Hspflg is set: Chkair = 0, Iac (R47.4) = 0, Sbs1 (R47.3) = 0.
- Otherwise, if the set 0x93CE has not expired: Usaflg = 1, Iac = 1, Sbs1 = 1.
- Otherwise, the 62A3 path: Iac = 0, Sbs1 = 1.
- That these three states are bypass, upstream and downstream air is INFERENCE from the flag names (Usaflg) and GUFB.xdf (BYSTM/UPSTM). The code shows only the two solenoid bits.
- In the base hot-start run, R47 reads 0x59 until the 56 s hot upstream delay and 0x49 after it.

| Entry | Poke | Prediction | Result |
|---|---|---|---|
| 0x93B6 | byte 0 → 40 | bypass to 40 s | R47 0x59 → **0x41** (bits 3-4 clear) and Usaflg 1 → 0 at 3, 10, 30 s; same as base at 70 s |
| 0x93CE | byte 0 → 10 | downstream from 10 s | R47 0x59 → **0x49** and Usaflg → 0 at 10 and 30 s |

## 6. Verdicts

| # | Address | Ledger id | Verdict |
|---|---|---|---|
| 1 | 0x924C | function.isc_col_ect (+ axis.ect_isc source) | FACT; XDF agrees |
| 2 | 0x9AFC | function.isc_row_atmr3 (+ axis.atmr3 source) | FACT; CONFLICT with the XDF: Y is the row, not a column |
| 3 | 0x8DC4 | function.idle_rpm_ect | FACT; XDF agrees (8 rpm per count) |
| 4 | 0x8DD4 | function.idle_rpm_act | FACT; XDF agrees |
| 5 | 0x955A | function.idle_rpm_ctn | FACT at both sites; XDF agrees |
| 6 | 0x92C0 | function.idle_rpm_start | FACT; XDF agrees |
| 7 | 0x939C | function.isc_air_neutral | FACT (product A·M); lb/min INFERENCE; XDF agrees |
| 8 | 0x9286 | function.isc_air_rpm | FACT; lb/min INFERENCE; XDF agrees |
| 9 | 0x929A | function.isc_duty_load | FACT; XDF agrees; CONFLICT with the listing comment at 5E2E |
| 10 | 0x92B2 | function.isc_gain_rpm | FACT; CONFLICT with the XDF title (the X is engine RPM, not RPM error); the 1/64 normalisation is INFERENCE |
| 11 | 0x930E | function.isc_update_passes | FACT; CONFLICT with the XDF (Y counts passes between integral updates, not a rate) |
| 12 | 0x932A | function.dashpot_decay | FACT (per background pass); XDF agrees except the "per pass" |
| 13 | 0x9346 | function.dashpot_clip | FACT; XDF agrees |
| 14 | 0x935A | function.isc_crank_duty | FACT; XDF agrees (Y/1.28 %) |
| 15 | 0x8D56 | function.ac_wot_cutout | FACT; XDF agrees (s); CONFLICT with the listing comment "Table 9056"; X kept in A/D counts (XDF volts: INFERENCE) |
| 16 | 0x98B0 | function.egr_bp_corr | FACT (PFE only); inHg INFERENCE; XDF agrees |
| 17 | 0x98BA | function.egr_upstream_p | FACT (PFE only); units INFERENCE; XDF agrees |
| 18 | 0x98E2 | function.egr_ect | FACT; XDF agrees |
| 19 | 0x98F8 | function.egr_bp_alt | FACT; XDF agrees |
| 20 | 0x9904 | function.egr_flow_evp | FACT; Y unit INFERENCE, consistent with the XDF |
| 21 | 0x991C | function.egr_act | FACT; XDF agrees |
| 22 | 0x9926 | function.egr_valve_pos | FACT; the XDF's Y in V is kept as 4 A/D counts (V INFERENCE) |
| 23 | 0x9942 | function.egr_duty_step | FACT at both sites; % duty INFERENCE; XDF agrees |
| 24 | 0x995E | function.egr_flow_dp | FACT (PFE only); XDF agrees |
| 25 | 0x9986 | function.egr_desired_dp | FACT (PFE only); XDF agrees |
| 26 | 0x99AE | table.egr_sea | FACT; the 1/4 % unit is INFERENCE, consistent with the XDF |
| 27 | 0x99FE | table.egr_alt | FACT; as 99AE |
| 28 | 0x9A5A | function.purge_timer | FACT; XDF agrees |
| 29 | 0x9A66 | function.purge_ramp | FACT; XDF agrees |
| 30 | 0x9A72 | function.purge_duty_am | FACT; CONFLICT with the XDF X unit ("lb"; it is lb/min of AM) |
| 31 | 0x93B6 | scalar.air_bypass_timers | FACT; XDF BYSTM3/2/5/1/4 agrees |
| 32 | 0x93CE | scalar.air_upstream_timers | FACT; XDF UPSTM agrees |
| 33 | 0x93F6 | scalar.purge_timers | FACT; XDF PRGTD agrees |
| 34 | 0x97C7 | scalar.egr_timers | FACT; XDF EGRTD agrees |

**Scalars added** (FACT for address, width and value; physical units INFERENCE where marked):
- Idle and ISC: nubase 0x904A, tkdtm 0x9066, inlrpm 0x93DA, ithbma 0x902E, psibrn 0x902C, psibrm 0x902A.
- EGR: egr_mult 0x97CD, egr_offset 0x97CC, egrmpt 0x97D2, egrdcoff 0x97CE, egr_type 0x97D9.
- A/C: ac_wot_tp 0x9408, ac_wot_delay 0x93FD.
- Thermactor: thrmhp 0x9E65.

**Not in this batch, and referred to only in notes:**
- 0x98EE (the sea-level EGR weight; batch A);
- 0x9390 (idle air in drive; never read: drive branch);
- 0x92CE, 0x92F2 and 0x92D6 (Spkmul; batch A and never-read);
- 0x8CDE and 0x8CFA (the EGR table axes, already `axis.rpm` and `axis.load`).

**UNKNOWN:** none of the 34. The physical units marked INFERENCE above stay INFERENCE until a sensor or flow calibration is available. These are:
- lb/min of AM and Desmaf;
- inHg of Bp;
- inH2O of the PFE pressures;
- V of the A/D counts;
- the % of Egrate.

## 7. Pasting into the ledger

Pasting changes `Definition`. It grows from 13 to 15 tables and from 11 to 39 functions, because every function without `definition = false` joins it. The fixed outputs that change are:
- the goldens `emulator/tests/data/a9l-definition.txt`, `a9l-definition-rust.txt` and `a9l-used-when.txt` (tests `definition_from_the_ledger_matches_the_golden`, the Rust-definition golden and `used_when_lines_are_pinned` in `tests/ledger_gufb.rs`), which are regenerated with `EEC_WRITE_GOLDEN=1`;
- `tests/session_a9l.rs:411,427`, which compare against `tables::a9l()` counts. These follow the ledger, so they should hold.

The alternative is `definition = false` on the 28 functions. It keeps them out of `Definition` and out of the UI, and keeps today's goldens. Tables have no such key. The choice is the integrator's.

The table test (`ledger_gufb.rs` around line 283) also requires every table's `note` to be longer than its `used_when`. Both new tables meet this.

`ledger_reference_data_matches_the_rom` compares scalar references as unsigned raw words. So `psibrn` is written as 63898, the raw form of -1638.

## 8. Exact pokes per run

Each run is the baseline script plus these `poke_cal` lines, given as address = bytes and inserted before `plant`. Word values are little-endian.

| Run | Script | Pokes |
|---|---|---|
| 8DC4 | idle | 0x8DC9 = 20; 0x8DCB = 20 |
| 8DD4 | idle | 0x8DDB = 20; 0x8DDD = 20 |
| 955A | idle | 0x955D = 20; 0x955F = 20 |
| 955A_ctnq | Ctnq (1100 rpm) | 0x955B, 0x955D, 0x955F, 0x9561 = 40 |
| 92C0 | idle | 0x92C1 = 30; 0x92C3 = 30 |
| 939C | idle | 0x939F = 150; 0x93A1 = 150 |
| 924C, 924C_lk | idle | 0x924D, 0x924F, 0x9251, 0x9253 = 32 |
| 9AFC, 9AFC_lk | idle | 0x9AFE = [0, 2]; 0x9B02 = [0, 2] (512) |
| 9286 | idle | 0x9288 = [232, 3]; 0x928C = [232, 3] (1000) |
| 929A | idle | 0x929C = [64, 0]; 0x92A0 = [64, 0] |
| 92B2 | idle | 0x92B3, 0x92B5, 0x92B7, 0x92B9, 0x92BB, 0x92BD = 0 |
| 930E | idle | 0x9310 = [200, 0]; 0x9314 = [200, 0] |
| 930E_max | idle | 0x9310 = [255, 255]; 0x9314 = [255, 255] |
| 93B6 | idle | 0x93B6 = 40 |
| 93CE | idle | 0x93CE = 10 |
| 935A | crank | 0x935B = 100; 0x935D = 100 |
| 932A, 932A_lk | dashpot | 0x932C, 0x9330, 0x9334, 0x9338, 0x933C, 0x9340, 0x9344 = [1, 0] |
| 9346 | dashpot | 0x9348, 0x934C, 0x9350, 0x9354, 0x9358 = [232, 3] (1000) |
| 8D56 | WOT, CENSUS_NDS=450 | 0x8D58 = [3, 0]; 0x8D5C = [3, 0] |
| 9A72 | cruise | 0x9A73, 0x9A75, 0x9A77, 0x9A79, 0x9A7B, 0x9A7D = 100 |
| 9A5A | cruise | 0x9A5B = 64; 0x9A5D = 64 |
| 9A66 | cruise | 0x9A67 = 64; 0x9A69 = 64 |
| 93F6 | cruise | 0x93F6 = 100 |
| 97C7 | cruise | 0x97C7 = 200 |
| 99AE | cruise | 0x99AE..0x99FD = 40 (80 bytes) |
| 99FE_sea | cruise | 0x99FE..0x9A4D = 40 (80 bytes) |
| 99FE_alt | cruise, CENSUS_BP_HALF=17800 CENSUS_BARO_KPA=80 | 0x99FE..0x9A4D = 40 |
| 98F8 | cruise; both runs 0x99AE.. = 40 and 0x99FE.. = 20 | 0x98F9 = 128; 0x98FB = 128 |
| 98E2 | cruise; both runs 0x99AE.. = 40 | 0x98E7 = 64; 0x98E9 = 64 |
| 991C | cruise; both runs 0x99AE.. = 40 | 0x991D = 64; 0x991F = 64 |
| 9926 | cruise | 0x9928, 0x992C, 0x9930, 0x9934, 0x9938, 0x993C, 0x9940 = [100, 0] |
| 9942 | cruise | 0x9944, 0x9948, 0x994C, 0x9950 = [0, 0] |
| 9942p | cruise | 0x9944, 0x9948, 0x994C, 0x9950 = [244, 1] (500) |
| 9942_pfe | cruise; both runs 0x97D9 = 1 | 0x9944, 0x9948, 0x994C, 0x9950 = [0, 0] |
| 9904 | cruise | 0x9906, 0x990A, 0x990E, 0x9912, 0x9916, 0x991A = [100, 0] |
| 98B0 | cruise; both runs 0x97D9 = 1 | 0x98B1 = 200; 0x98B3 = 200 |
| 98BA | cruise; both runs 0x97D9 = 1 | 0x98BC, 0x98C0, …, 0x98D8 (step 4, 8 words) = [48, 117] (30000) |
| 995E | cruise; both runs 0x97D9 = 1 | 0x9960, 0x9964, …, 0x9984 (step 4, 10 words) = [0, 32] (8192) |
| 9986 | cruise; both runs 0x97D9 = 1 | 0x9988, 0x998C, …, 0x99A8 (step 4, 9 words) = [0, 0] |

**RAM read** (addresses checked against the running base registers):

| Group | Variables |
|---|---|
| Idle and ISC | Dsdrpm 0x166, Desnlo 0x164, Desmaf 0x158, Daspot 0x15C, Ipsibr 0x154, Iscflg 0x157, Ibgpsi 0x160, Iscdty 0xB8, Debyma_fm 0x262, Ctntmr 0x144, Re8, R24 |
| EGR | Egrate 0x16F, Egract 0x16E, Delopt 0x20E, Egrdc 0xD2, Em 0x288, Evp 0x170, EVP_Def 0x128, Desem 0x17E, Delpr 0x176, Desdp 0x174, Conpr 0x17C, Bpcor 0x1FF, EPT_Filt 0x104, KEptzer 0x7EE, Kamrf1 0x7B4 |
| Purge | Purgdc 0x12C, Prgtmr 0x149, Cprgtmr 0x14A, Ref (Prgflg bit 6) |
| A/C | Acwtmr 0x214, Wcotmr 0x215, R46 (WOT_AC bit 6), Rea |
| Thermactor | R47 (bit 3 Sbs1, bit 4 Iac), R25 (Chkair bit 6), Rca (Usaflg bit 7) |
| Other | Apt Rd0, Egren R28 bit 0 |

**Scratch helpers** (not deliverables; reproducible from sections 1.1 and 8):
- in `a9ldef/t3/`: `h.py`, `exps.py`, `exps2.py`, `refs.py`, `xdfraw.py`, `dump.py`;
- the outputs `results.json`, `results2.json` and `refs.json`;
- the run scripts and outputs in `out/`;
- the merged ledger used for the loader check in `ledgers/GUFB/`.
