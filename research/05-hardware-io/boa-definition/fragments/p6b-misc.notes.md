# p6b-misc: 1GAA code 0x9E00-0xBFFF

Package p6b-misc of the GTAS4 ledger (1GAA, Scorpio Cosworth 24V, EDIS-6, A4LD). Fragment
`p6b-misc.toml` beside this note. The package list has 76 items: 5 lookups and 71 scalars (one,
0xCE6A, a flag byte). All 76 are entries; nothing is left out. Every address is 1GAA's unless it
says ANY1 or A9L. The 1GAA listing with the A9L and ANY1 alignments is `align/a9l_1gaa.ann` and
`align/any1_1gaa.ann`.

Written: 70 scalars, 1 flag, 4 curves, 1 table, 5 RAM entries, 0 new axes (the table reuses
`axis.load` and `axis.rpm`). The glossary file is empty: the only curve input name is "RPM", which
the glossary already defines and the ledger already uses (`function.rpm_norm`).

## Runs

| Run | What it shows |
|---|---|
| `p6b-misc/knock_window` | Built-in city drive on the engine plant, then `lookup_details` of 0xD2BC, 0xD2AA, 0xD29E (4127 lookups each, single call sites 0xA6C0, 0xA6D2, 0xA6E7, input 23 = 736 rpm) and the RAM they feed: 0x0322 = 31130 (curve 0 + base 31130), 0x0324 = 80 (3 x Rb4 11252 / 1024 + 48), 0x0328 = 24, R4D = 0 (knock off) |
| `p6b-misc/blocks_city` | The same drive, then the program database's per-block counts for every routine in the package, and Rba, 0x037A, 0x0378, 0x0155, Rec. FACT for every "gated" and "never reached" claim below |

Per-block counts from `blocks_city` (4822 background passes):

- 0x9E0D (fan): 0x9E0D and 0x9E14 (return) only, 4821 times.
- 0x9F17 (timers and flags): 0x9F7C once (Atmr2 start), 0xA05A every pass and 0xA060 never
  (economy mode fails on its maximum RPM), 0xA0C0-0xA144 every pass (stay tests clear it),
  0xA160 4745 (Lugtmr up), 0xA176 never, 0x9F8A never (Re2.1, engine stopped).
- 0xA4B7 (signature PIP, duty factor): never entered. Rba = 0x8000, 0x037A = 0xD555.
- 0xA5C8 (PIP transient vote): entered once, returned at 0xA5D3.
- 0xA641 (knock pulse scheduler): 37504 entries, all returning at 0xA647.
- 0xA6B5 (knock window and enable): the three window curves on every new PIP; 0xA6F5 (advance
  rate) and 0xA705-0xA753 (ceiling table) never; 0xA7BF executed and 0xA7C5 never (knock enable
  fails on ECT); 0xA786 1335 times (tip-in arm flag set at closed-throttle idle), 0xA7AB never.
- 0xA832 (base pointers, console): 0xA880-0xA88F every pass; 0xA83D-0xA85D never (no console).

## How the code reads (FACT unless marked)

**Comparisons.** `cmpb X,Y` sets the flags of X - Y; `jc` is taken when X >= Y, `jnc` when
X < Y, `jle`/`jge`/`jgt` are signed. A9L's decompiled comments confirm the sense at aligned sites
(0x9E2A ↔ A9L 0x64AB "if (R42 >= [9420])"). Some A9L comments state the opposite sense at signed
tests (A9L 0x6E14 "if ECT < [946c]" on a `jle` that skips the body when ECT is at or below);
the entries follow the code.

**Timers.** The list at 0xA391, walked by 0xA327-0xA38E: type bit 5 counts the elapsed time in
1/1024 s, bit 6 in 1/8 s, bit 7 in seconds (0xA2C7-0xA324 make the three tick counts from the
elapsed 2.4 us ticks x 128 / 52083), bit 2 counts down, bit 1 a word, bit 0 gates on a flag bit
(bit 3 inverts the gate). Parsed in full during the trace; the entries cite the types they use.

**Vehicle speed.** Ra9 is the high byte of Ra8, 96,000,000 / ticks per VSS pulse filtered
(0x6B3F-0x6B66), 0.9 count per Hz of VSS. p4b-spark defines it as `ram.vehicle_speed` (scale
1.1111 Hz); the scalars compared with it here use `"10/9"` Hz, the same value.

## Entries

### Electric fan, 0x9E0D-0x9F16 (gated: [0xCCA5] = 0)

0x9E0D returns at 0x9E14 when [0xCCA5] is 0 (1GAA; run `blocks_city`). The plant cannot open the
gate: it is a calibration switch. All 13 are defined from the code.

| Entry | Code | Meaning |
|---|---|---|
| fan_hi_ect_on 0xCCAD | 0x9E1F jge | R98.7 (high) set at ECT >= 242 °F; also set by the ECT failure flag Re0.5 (0x9E1C) |
| fan_hi_ect_off 0xCCAB | 0x9E52 jge | R98.7 kept while ECT >= 230 °F, cleared below |
| fan_hi_load_rpm_min 0xCCB0 | 0x9E26-0x9E2F | the load route needs RPM / 16 (0x0279, A9L N_byte, 0x6CD3-0x6CE1) >= 113 (1808 rpm) |
| fan_hi_load_min 0xCCAE | 0x9E31-0x9E3A | and Load >= 1.5 |
| fan_hi_load_speed_max 0xCCB1 | 0x9E3C-0x9E44 | and Ra9 <= 80 (89 Hz) |
| fan_hi_load_ect_min 0xCCAC | 0x9E46 jlt | and ECT >= 234 °F |
| fan_lo_ect_on / off 0xCCB3 / 0xCCB2 | 0x9E5C-0x9E6F | R2E.1 set above 216 °F, cleared below 212 °F |
| fan_ac_speed_max 0xCCB5 | 0x9E7E-0x9E89 | with Rea.3 (A/C request Ree.7 on and the WOT cut-out R46.6 off, 0x9DFF-0x9E05), request R98.3 below Ra9 84 |
| fan_speed_off 0xCCB4 | 0x9E96 jgtu | with no on-condition, R98.3 cleared above Ra9 96 |
| fan_ac_hold 0xCCA4 | 0x9EA0-0x9EB6 | else cleared once the A/C has been off 10 s (0x0368, cleared at 0x9D0F while Rea.3); before that kept, except during a WOT cut-out (R98.6) shorter than [0xCC8E] |
| fan_lo_delay 0xCCA8 | 0x9EBC-0x9F09 | 0x036E (1/1024 s, cleared while R98.3 clear) must reach it before R46.0 is cleared (output on) |
| fan_hi_delay 0xCCA6 | 0x9ED0, 0x9EEE-0x9EF7 | 0x0370 reloaded with 40 (5 s) until the low speed is on, counts down in 1/8 s; at 0 with R98.7, R47.6 is set and R46.0 set |

Labels: values, scales and the mechanism FACT (code). The fan role is INFERENCE: the shape (ECT
on/off thresholds with hysteresis, an A/C term, a road-speed cut, a staged second speed, a timed
hold) is a cooling fan's, A9L's listing calls 0x9420/0x9422 "Fan High Speed Min RPM/Load" at the
aligned instructions, and ANY1.md section 8 names R46.0 (LSO 0) and R47.6 (port 0x092F bit 4) as
AM1 and AM2 that serve as the fan relays when the fan bytes are set. Which relay is which speed is
harness. The polarity R46.0 = 1 for off is FACT (0x9EDC with no request).

### Timers-and-flags pass, 0x9F17-0xA2B6 (every pass)

- **ct_count_rpm 0xC500, ct_count_rpm_hyst 0xC502** (0x9F81-0x9F96): Re2.1 set below 50 rpm,
  cleared above 250. With R26.6 and closed throttle it gates the 1 s count `ram.ct_count`, which
  opens the loop above `scalar.ct_count_max` (0x9F99-0xA0A8; ledger). FACT. In 1GAA the count runs
  only with the engine stopped.
- **ctntmr_rpm 0xCC02, ctntmr_rpm_hyst 0xCC04** (0x9FAC-0x9FCD, A9L 0x666F-0x668C): R24.1 (A9L
  Ctnq) below fn 0xD038(`ram.ctntmr`) x 32 + 0xCC02 in RPM x 4, cleared 100 rpm above; one of the
  conditions of `ram.ctntmr_on`. Name INFERENCE (A9L's closed-throttle neutral test, by
  alignment, as `ram.ctntmr`). fn 0xD038 is not in this package (all zero).
- **ctntmr_clamp_margin 0xCC56** (0x9FF1-0xA008): `ram.ctntmr` clamp = `scalar.ctntmr_max` +
  this. A9L's aligned operand is Drv_rpm; here it is only a margin. FACT.
- **airdump_perload 0xCC18, airdump_perload_hyst 0xCC1A** (0xA00B-0xA030): Reb.2 above Perload
  0.67, cleared with the 1 s timer 0x014E below 0.64; 0x9C04-0x9C17 set `ram.chkair` when 0x014E
  passes [0xCC16]. **airdump_ct_rpm 0xCC12, airdump_ct_rpm_hyst 0xCC10** (0xA27B-0xA2A5): Reb.4
  above 5790 rpm, cleared below 5600; with closed throttle Reb.3, else the 1 s timer 0x014F is
  cleared; read at 0x9BF7-0x9C02 against [0xCC14]. Mechanism FACT; the thermactor-air role is
  A9L's (Hmtmr, Ctupr_flg, Ctaflg, Chkair at the aligned instructions): INFERENCE. Perload's scale
  1/32768 is INFERENCE (Load's).
- **atmr2_ect 0xD6FE** (0x9F73-0x9F7F): the first pass with ECT above 100 °F starts Atmr2.
  FACT (run: reached once).
- **Economy mode, 17 scalars** (0xA033-0xA14A; A9L MFA 0x6705-0x6746, Mfanlo, Mfanhi, Mfasn,
  Mfalh, Vsmpg, Vsmpgh): entry needs RPM between 0xC526 and 0xC528, |RPM - filtered RPM 0x0242|
  < 0xC52A, Load between 0xC530 and 0xC52C, Bp >= 0xC523 + 0xC524, Ra9 >= 0xC2F2 + 0xC2F3 (with
  VSS), relative TP < 0xC538, the warm-up timers of 0xC51E (call 0x62CC) and Re3.4 clear; then
  0x0155 counts passes with an EGO cross flag (R27.3, or R27.0 with Re0.1 and two HEGOs) to 0xC525
  and Rec.0 is set. The stay tests (every pass) widen each limit by its hysteresis (0xC534, 0xC536,
  0xC532, 0xC52E, 0xC53A), and add Bp >= 0xC523, Ra9 >= 0xC2F2, ECT >= 0xC53D and no failure
  flags in Re0 & 0xA8. FACT for all. "Economy mode" follows p3a-fuel's `table.mfa_lambda`; the
  scalars' names state the test. 1GAA disables the mode twice: maximum RPM 0 (run: 0xA060 never)
  and a speed limit that carries (255 + 254).
- **lugtmr_clear_below 0xCE6A bit 0** (0xA176-0xA183): set, Lugtmr is cleared at once at or below
  the load limit; clear, it counts down (Red.6). Only bit 0 is tested. FACT.
- **ll_load_hyst 0xC504, ll_speed_hyst 0xC564**: the hysteresis of R27.5 (Load vs
  `function.ll_load_rpm`) and R29.0 (Ra9 vs `scalar.ll_speed_min`), two of the low-load window's
  conditions. FACT.
- **high_vss_on 0xC56D, high_vss_off 0xC56C** (0xA232-0xA248): `ram.high_vss` set above, cleared
  below; both 255. FACT. A9L calls the bit Ecadq2 (ECADN, EDNHYS).
- **adaptive_ect_min 0xC594, adaptive_ect_max 0xC595** (0xA252-0xA269): Re2.0 and the 1 s word
  timer 0x0140 run while 176 °F <= ECT <= 226 °F and not underspeed; 0x0140 is read at 0x7C0E
  against [0xC598] (A9L Adptmr against ADAPTIM, aligned). Mechanism FACT; adaptive-fuel role
  INFERENCE (alignment; 0x7C0E is another package's code).
- **fast_close_rate 0xD4A8** (0xA26D-0xA277): the 1/8 s timer 0x042D (p4b-spark's
  `ram.fast_close_timer`) is cleared while the filtered half TP change 0x0430 is below -9600
  (-300 relative-TP counts a pass). FACT; the unit is per pass, whose length varies.

### Signature PIP and PIP duty factor, 0xA4B7-0xA640 (gated by the ignition type)

0xA4B7 is called at 0x540B only with R4F.4 clear; 0x258B-0x25BB set R4F.4 for [0xD6F4] >= 4, so
on SAW ignition it never runs (run: not entered). 0xA5C8 is called at 0x541F only with Pip_double
R4D.0 (from Double_edge R2D.2, set only in the SPOUT path 0x592C-0x5A16 that SAW never takes).
The plant cannot reach either with this ignition type; all eight are defined from the code.

- **sig_ratio_steady 0xD4AE, sig_ratio_gain 0xC30C, sig_ratio_min 0xC30E, sig_ratio_max 0xC310**
  (0xA4BF-0xA53A, A9L 0x6B11-0x6B8A: Ssfctr, Fkskay, Sigkll, Sigklu): Sigkal 0x037A = filtered
  PIP period x 16384 / signature high time, updated only on steady periods, held 2.857-4.0; at
  signature sync the high time becomes Sigkal x signature high time / Rba (0x55AE-0x55BD). FACT.
- **duty_factor_steady 0xC014, duty_factor_gain 0xD712** (0xA53E-0xA5C3): once a cycle, Rba
  (A9L Mkay) = filtered period x 16384 / high time over two PIPs, held 0x7333-0x8CCD. FACT. Rba
  stays 0x8000 on 1GAA (run).
- **pip_transient_clear 0xD708, pip_transient_set 0xD709** (0xA5C8-0xA63C, A9L 0x6C14-0x6C8E):
  a vote between two predictions of the period sets or clears bit 7 of 0x0378 (A9L Tl0FLG) after
  these counts. Mechanism FACT; the "transient" role INFERENCE (A9L's reader at 0x596A gates the
  transient spark routine with Trsrpm; that path is SPOUT only).

### Knock and tip-in, 0xA641-0xA7F7

Knock control is off: [0xCEAA] = 0 (A9L Kihp) returns the pulse scheduler at 0xA647 and fails the
enable at 0xA7D9; the enable also fails earlier on `scalar.knock_ect_min` = 127 (254 °F) in every
run. The three window curves are read on every new PIP regardless (0xA6B5-0xA6EE).

- **knock_window_start 0xD2BC + knock_window_start_base 0xCEA0**: 0x0322 = Y x 128 + 31130. The
  pulse delay from the PIP edge is Rb8 x Rba x 4 / 65536 x 0x0322 / 65536 x 2 (0xA683-0xA6A1),
  which with Rba = 0x8000 (its value on 1GAA) is Rb8 x 0x0322 / 16384: Y in 1/128 and the base in
  1/16384 of the PIP high time. FACT (code and run: 0x0322 = 31130 with Y 0).
- **knock_window_length 0xD2AA + knock_window_length_base 0xCEA2**: 0x0324 = Y x Rb4 / 1024 + 48
  ticks (0xA6D9-0xA6E3); run: 80 = 3 x 11252 / 1024 + 48. FACT.
- **knock_retard_step 0xD29E**: 0x0328, subtracted from the knocking cylinder's correction
  (0x5770-0x5790, floor [0xCE90]); the corrections are added to the spark word in quarter-degrees
  (0x57F5-0x5818). FACT (run: 24 at 736 rpm).
- **knock_advance_interval 0xD2C6** (GATED, R4D.6): Y x 16 against the 1/1024 s timer 0x0236,
  so Y / 64 s between advance steps of one quarter-degree. FACT from the code.
- **knock_advance_ceiling 0xD2D2** (GATED, R4D.6): 8 x 10, rows `function.load_norm` of Load,
  columns `function.rpm_norm` of RPM x 4 (inline calls 0xA710, 0xA71A; the same structure as
  `table.mfa_lambda` at 0x7267-0x7283), unsigned lookup 0x6267, result R3B compared signed as the
  ceiling of each correction. All zero. FACT from the code; A9L uses a scalar ADVLIM here.
- **knock_skip_rpm 0xCEA4, knock_skip_max 0xCEA9** (GATED by 0xA647): above 5000 rpm, after a
  knock or signature PIP, up to 12 pulses in a row are skipped (A9L RPMCNL, WINCLD). Mechanism
  FACT; names INFERENCE (A9L's window-count role).
- **knock_rpm_min 0xCE98, knock_load_min 0xCE9A, knock_ect_min 0xCE9C** (0xA7BF-0xA7DE): the
  enable conditions (A9L RPMMIN, LODNOK, ECTNOK). FACT.
- **tip_tp_filter_tc 0xD4AC**: the 0x6203 filter of TP into 0x0326 (A9L Tbart). FACT.
- **tip_load_max 0xCE94, tip_load_hyst 0xCE96** (0xA777-0xA79E): R2D.5 (A9L Ctflg) set at closed
  throttle (APT negative) with Load below 0.18, cleared at 0.23. **tip_tp_rate 0xCE8E,
  tip_ect_min 0xCE9D, tip_rpm_max 0xCE9E** (0xA7A1-0xA7BC): R2D.6 (A9L Tipflg) when (TP -
  filtered TP) / 2 >= 32736 (1023 counts), ECT > 254 °F and RPM < 5000. R2D.5 and R2D.6 start
  the spark retard Rca at 0x57C0-0x57DE. Mechanism FACT; "tip-in retard" is A9L's role
  (INFERENCE). The ECT limit 127 means it never fires on 1GAA.

The A9L comment at A9L 0x6DCB reads "if ((uns) 0 < Apt)" for the arming test; the code is
`cmpb R0,Rd0; jle` (skip when APT >= 0), so it arms at closed throttle (APT negative), as
ANY1.md reads Rd0.7. The run agrees: 0xA786 is reached 1335 times, at idle.

### Base pointers and console, 0xA832-0xA8C3

- **base_pointer_count 0x2020** = 8 words copied from 0x2022 to Rf0-Rfe every pass. FACT.
- **console_hso_delay 0x200E** = 93 ticks (223 us) after the IO timer for HSO command 0x0F,
  only when external 0x0D00 reads 0x2A in its high byte (A9L "console present?"). GATED: no
  console in a car. Mechanism FACT; "calibration console" INFERENCE (A9L's comments).

### RAM entries

`ram.rpm_byte` 0x0279 (RPM / 16), `ram.ac_off_time` 0x0368 (s since the A/C was engaged),
`ram.economy_ego_count` 0x0155, `ram.tip_tp_filtered` 0x0326, `ram.tip_tp_change` 0x0244. Each
with its writer in `src`. The curves' input is RPM x 4 shifted right 7 in R42 at 0xA6BA-0xA6BD
(`ram.rpmx4`), a register, so no RAM entry.

## Shared with other packages

- Ra9 0x00A9: p4b-spark's `ram.vehicle_speed`; my speed scalars use its scale.
- 0x042D: p4b-spark's `ram.fast_close_timer`, cleared by `scalar.fast_close_rate`.
- 0x0326 (`ram.tip_tp_filtered`) is also written at 0x57C7 (p4b-spark's spark code, the tip-in
  retard start) and 0x20B6 (p1-system's start values, which mention it).
- The per-cylinder knock corrections 0x032B-0x0332 and 0x0328 are read by the spark code
  0x5760-0x5818 (p4b-spark); [0xCE90], [0xCE91], [0xCE92], [0xCEA8], [0xCEAA] belong there.
- 0x0279 (`ram.rpm_byte`) is read at 0x7AEE and 0x8922; 0x0368 (`ram.ac_off_time`) at 0x9DC8
  (the WOT A/C cut-out, the package before mine) and 0x91BE.
- 0x0242 (filtered RPM, p2-inputs' `scalar.rpm_slow_filter_tc`) feeds `scalar.economy_rpm_steady`.
- Not in my list but read in my code (for whoever owns them): fn 0xD038 (0x9FAC, all zero),
  [0xCC8E] (0x9EAF), [0xCCA5] and [0xCCAA] (fan switches), the warm-up timer bytes
  0xC51E-0xC522 (0xA042, call 0x62CC), [0xC4FE] and the 0xC770/0xC78C/0xC7A8 curves (ledger).

## Blockers

None of the 76 items is left without an entry. Open points, each labelled in the fragment:

1. **Roles that rest on alignment, with code that never runs on 1GAA**: the 13 fan scalars
   (gated by [0xCCA5] = 0; the outputs' fan use is ANY1's reading and harness), the two PIP
   transient counts (SPOUT path only), the knock-window skip pair, and the console delay. Names
   labelled INFERENCE. What would confirm: a sibling image with [0xCCA5] set run on the plant
   (the fan pins switching with ECT), a CID/SPOUT image for the transient vote.
2. **Thermactor-air and adaptive-fuel roles** of the two timers fed here (0x014E, 0x014F, 0x0140)
   come from A9L's names at the aligned readers (0x9BF7-0x9C17, 0x7C0E), in other packages' code.
   INFERENCE on the names. Tried: the readers in the listing; the plant has no thermactor
   test ([0xD72F] = 0) to observe.
3. **Units carried from the ledger**: Bp 0.125 inHg (`scalar.economy_bp_min`, `_hyst`) and
   Perload 1/32768 (`scalar.airdump_perload`, `_hyst`) are INFERENCE as their RAM's are.
4. **`scalar.fast_close_rate` unit** is per background pass, whose period varies; the counts are
   FACT, a per-second rate is not defined.
