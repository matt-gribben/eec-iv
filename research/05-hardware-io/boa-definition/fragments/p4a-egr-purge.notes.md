# p4a-egr-purge: 1GAA code 0x8000-0x88FF

Research note for `p4a-egr-purge.toml`. Every address is 1GAA's unless it says ANY1 or A9L.
Labels: **FACT** = 1GAA's code, bytes or a cited run; **INFERENCE** = reasoned, reason given;
**UNKNOWN** = not traced. Runs (eec-bench scripts with logs beside them):

| run | what |
|---|---|
| `runs/p4a-egr-purge/city_lookups` | the city drive (lever OD), then `lookup_details` of every lookup in the package and `axis` of the two tables |
| `runs/p4a-egr-purge/egr_dyno` | warm engine, the dyno holding 2500 rpm at 20 % throttle (a dyno cell's speed hold), the EGR, feedback and transient-fuel RAM read every 5 s for 30 s after 90 s |
| `runs/p4a-egr-purge/coast_down` | warm car on the road, lever OD, 35 % throttle to 55 mph, throttle shut; the decel fuel cut flags and the road speed every 0.5 s |

No run pokes the calibration or holds an input beyond the dyno's speed hold; no experiment
entries.

Package code was not "purge" code: 0x8000-0x88FF holds the transient-fuel rate, the decel fuel
cut, the fuel-used output (DOL), the fuel pump test 0x81D7 (no calibration: the immediate 0x400
against Tslpip), the EGR routine with both its branches, and the ignition-counter flag. The
canister purge is elsewhere (BIDI 1, GTAS4.md section 4).

## How the code was read (FACT)

- **Inline lookups.** `call 0x619A/0x6124/0x611E/0x6119` are followed by two words: the curve
  (high nibble 0 = Rf0, A = Rfa, E = Rfe; low 12 bits the offset) and the input address. The
  decodes are in the fragment's header. The `axis` tool's row normaliser for 0xD504 (0xC73E) was
  wrong: the code's are 0xC238 (RPM, column, inline 0x828F) and 0xC268 (Load, row, inline 0x8299),
  the ledger's `rpm_norm` and `load_norm`, so both EGR tables are 8 x 10 on the ledger's `load` and
  `rpm` axes, 80 bytes apart (0xD504, 0xD554, then 0xD5A4).
- **Product-quotient routines** 0x84D3 (a x b, normalised) and 0x84F8 (/ c, shift byte R39):
  result = a x b / c x 2^(16 - R39). Checked on the dyno: 0x0416 = 6480 x 25 / 375 x 32 = 13824
  (R39 11), as logged.
- **Filters** 0x6203/0x620A: time constants in 1/1024 s (p2-inputs header). 0 means no filtering
  (0xD482: the stored 0x0224 equals the value worked out from the other logged words).

## EGR (0x81EC-0x88E5)

The type byte [0xD494] = 1 (GTAS4.md section 7) sets R98.4 (EGR fitted) and Re6.6 (pressure
feedback); 0 would set R98.4 only (valve-position branch); 2 or more turns EGR off (ANY1's 2).

| item | what the code does | label |
|---|---|---|
| ram.egren R28.0 | enable: part throttle (APT bit 0 clear), not cranking, Fmem & 0xFC = 0, Re1.5 clear, the start delays [0xD452] run (Check_Timers, 0x824A); valve-position branch also needs EVP above closed - EGRDB | FACT; A9L Egren aligned |
| scalar.egr_timers 0xD452 x5 | the Check_Timers block; not in the package list (pointer read), added because its reader 0x824A is here | FACT read; the meaning of each byte INFERENCE from scalar.cl_timers (same routine) |
| table.egr_sea 0xD504, table.egr_alt 0xD554 | desired EGR, 1/4 % | FACT: 0x836C-0x8384 compute EGR mass = AM x E / (400 - E) x 32, so E / 400 is EGR's share of air plus EGR; 0x83A6 computes the actual share on the same scale (dyno: 25 against 6.37 %) |
| function.egr_bp_alt 0xD4EE | altitude-table weight of Bp; all zero | FACT (bytes); BP unit as ram.bp |
| function.egr_ect 0xD4E2, egr_act 0xD4FA, scalar.egr_mult 0xD458 | three 1/128 multipliers | FACT (the x 8 >> 16 and x 256 >> 16 arithmetic, 0x82F3-0x8302) |
| scalar.egr_ramp_time 0xD451, ram.tsegre 0x0268 | after a cold start (Tcstrt <= CTlow) Egrate x Tsegre / 10 | FACT; A9L aligned |
| table.egr_economy_cut 0xD66A, scalar.economy_spark_egr 0xC53C | economy mode (Rec.0) cut of EGR, and the spark term at 0x8C09; [0xC53C] = 0 so never | FACT code; the economy-mode name is A9L's MFA, INFERENCE; static definition (gated by a calibration byte, the plant cannot open it) |
| scalar.egr_offset 0xD457 | added to Egrate | FACT |
| ram.egr_flow_desired 0x0416, ram.egr_flow 0x0418 | flows, 32 per AM count | FACT ratio; lb/min INFERENCE (AM's unit) |
| function.egr_bp_corr 0xD5A4 | Bp correction, the divisor of the upstream pressure: x 239 / Y | FACT code; A9L's pairs exactly; units A9L's, INFERENCE |
| function.egr_backpressure 0xD5AE | upstream pressure from AM | FACT code; units INFERENCE (A9L's inH2O, whose input is AM x KAMRF1) |
| ram.egr_dp 0x0224 | upstream - (feedback - zero) x XFREPT | FACT (dyno: 18032 against 18034 computed) |
| function.egr_bp_density 0xD96E | square root of Bp / 239 (X 16384 at Bp 239): density correction of the measured flow | FACT code; Y = sqrt(X) on the scales within 0.6 % from X 1311 up (calc) |
| function.egr_flow_dp 0xD5D6 | measured EGR flow from the pressure drop, square-root shaped (orifice) | FACT (dyno: 14129 reproduced) |
| function.egr_desired_dp 0xD606 | desired drop from desired flow; the exact inverse of 0xD5D6 | FACT |
| ram.egr_down_target 0x0222, scalar.egr_down_min/max 0xD474/0xD472, scalar.egr_down_tc 0xD484 | desired downstream pressure = upstream - desired drop, clamped -100..50 inH2O, filtered | FACT (dyno -5902 reproduced); inH2O INFERENCE |
| ram.egr_fb_target 0x0226, scalar.egr_fb_counts_per_dp 0xD47E | desired feedback reading = zero + target x 12288 / 8192 | FACT (dyno 33086 reproduced); the inverse of XFREPT within 0.2 % |
| scalar.egr_fb_transfer 0xD492 | XFREPT, 0.167 inH2O a count | FACT relation; inH2O A9L's, INFERENCE |
| ram.egr_fb_error 0x0404 and the controller 0xD45A, 0xD45C, 0xD45E, 0xD466, 0xD460, 0xD462 | duty = 0.61 u[n-1] + 0.39 u[n-2] + 3.07 x (e[n] - 1.64 e[n-1] + 0.67 e[n-2]) / ..., clamped 0..90 %, start 30 % | FACT (0x83E1-0x84B8); duty 1/32768 FACT through scalar.evr_period's on-time arithmetic (p1-system) |
| ram.egr_on R98.1, scalar.egr_min_flow 0xD480 / _hyst 0xD470 | loop on above 52, off at 26 AM counts of desired flow | FACT; lb/min INFERENCE |
| ram.egr_fb 0x0104, scalar.egr_fb_tc 0xD486 | filtered feedback | FACT |
| ram.egr_fb_ok Ree.3, 0xD478 / 0xD476 | feedback below 1000 counts (clears above 1010) | FACT; the package list's A9L pairing (load test 0x9ADC/0x9ADE) is wrong: 1GAA reads the feedback word there |
| ram.egr_fb_zero 0x0720 and the learns 0xD48A, 0xD48E, 0xD490, 0xD47A, 0xD46F, 0xD46E, 0xD47C, 0xD488 | key-on learn (Putmr between TKYON2 and 0.51 s, no PIP seen after the first 50 ms, reading inside 590-720 counts, + 24 counts), once until the engine has run 10 s (KAM 0x0710 bit 7); warm-idle learn (closed throttle, ECT >= 180 F, within 50 rpm of desired idle) | FACT code; the A9L pairings of 0xD47A (0x947E) and 0xD48E (0x9484) are with unrelated code |
| valve-position branch 0x87D4-0x88E5: function.egr_flow_evp 0xD636, function.egr_valve_pos 0xD64E, scalar.evp_min/max 0xD7F8/0xD7FA, evp_tc 0xD49A, evp_closed_tc 0xD498, evp_target_tc 0xD496, scalar.egrdb 0xD464, ram.evp_filtered 0x0414, ram.evp_closed 0x0122 | sonic EGR: EVP validated, filtered, desired position from desired flow, measured flow from position | FACT code, defined statically: the branch runs only with [0xD494] = 0 (0x8388), 1GAA has 1; a calibration byte no plant condition changes |

## Transient fuel rate (0x8000-0x8090; A9L 0x4F8D-0x50D4 aligned)

The code A9L calls its fuel-transient (Aisf/Eftr) model: 0x0250 follows a target (0x7F94, a
table cell x [0xC543] / 2) at a rate 0x009C = Kft x gap x 2 / R40 (R40 a temperature term from
0x7F7F); the transient fuel 0x0308/0x030A = rate x multiplier x 0x78 x 2 / 65536, the multiplier
[0xC541] (rising, p3b's item) or [0xC542] (falling), and 0 unless the gates pass:
- Refflg (Rec.3) clear and Iscflg >= 0; with Iscflg > 0, RPM above desired idle by [0xC54A];
- |gap| above [0xC546] (not in A9L) and |gap| x 256 / target above [0xC548].
Scalars: tf_rate_gain 0xC540, tf_decay_mult 0xC542, tf_gap_min 0xC546, tf_gap_rel_min 0xC548,
tf_rpm_min 0xC54A. FACT code; the 1/128 scales of 0xC540 and 0xC542 are A9L's (INFERENCE). Run
egr_dyno: 0x009C = 0 and 0x0308 = 0 at steady state (no gap), as the code predicts.

## Decel fuel cut (0x8091-0x81AB)

Flags: Re8.4 RPM above desired idle > [0xC55E] (hyst [0xC55C]); Re8.3 RPM above idle > [0xC55A]
and Load <= [0xC554] (hysteresis [0xC558], [0xC556]); Re3.3 road speed >= [0xC568] (hyst
[0xC569]); Re3.2 Load <= [0xC550] (clear above + [0xC552]); Re3.1 RPM/speed ratio 0x02FC <=
[0xC566] (hyst [0xC565]). The cut (R27.1 set, fuel multiplier R40 = 0, Ppctr cleared) needs
closed throttle, Re3.3, not self-test, ECT >= [0xC567] = 224 F, then either the shift path
(neutral, Re8.4, gearbox switch type <= 3, Nddtim < [0xC56A]) or the main path (Re8.3; Cttmr >=
[0xC560]; Cttmr > [0xC561] unless Re3.2 or Re3.1; in drive, or switch type < 2).
- As calibrated the cut never happens in normal driving: the shift path needs switch type <= 3
  (1GAA has 4), the main path needs RPM 7000 above desired idle (past the 6304 rpm fuel cut),
  and ECT must be 224 F or more. FACT (code, bytes). Run coast_down: 55 mph coast-down in drive
  at 196 F, R27.1 never set (Re3.3, Re3.1 set; Re8.3 clear).
- Road speed Ra9 reads 2 counts per mph on the plant (coast_down: 109 at 55.0 mph, 94 at 47.3);
  the plant's vehicle file assumes its speed-sensor count, so 0.5 mph a count is INFERENCE.
- The A9L pairings are by role (A9L's Sub28 has the same flags in another order), INFERENCE for
  the names, FACT for every compare.

## Fuel-used output (0x81AC) and the ignition-counter flag (0x88E6)

- scalar.dol_fuel_scale 0xC2F0 = 48000: the DOL count Rbe gains 2 x tally x 48000 / 206307328.
  FACT code; A9L builds the same divisor from InJPP x 0x1E7C. Name INFERENCE (A9L's Dol_count).
- scalar.ign_count_limit 0xD6E1 = 180 and scalar.ign_count_enable 0xD6E2 = 0: Re1.5 (ledger
  ram.count_over) from p1-system's per-cylinder ignition check counters; off in 1GAA. FACT code;
  the ignition-fault name follows p1-system's INFERENCE.

## Shared with other packages

- **ram.am (0x009E)**: p2-inputs' entry; my curves and RAM cite it in `src` only (no `source`).
- **[0xC541]** (Meftra, the rising transient multiplier) is read at 0x8046 here and at 0x7F32; it is
  in p3b-fuel's list, the counterpart of my tf_decay_mult.
- **p1-system's** scalar.egr_fb_start 0xD468 (read again at 0x8589), scalar.evr_period 0xD46A
  (0x84BE, the duty's on time), scalar.egr_fb_zero_min/max 0xD876/0xD878 (the key-on learn window
  0x85DC-0x85E8) and the per-cylinder ignition counters 0x0262-0x0265.
- **Ledger** scalar.tkyon2 0xD48C (the start of the key-on learn window, 0x85CC), table.spark_egr
  (reads my ram.egr_actual at 0x8BF6), ram.count_over, ram.mfamul, ram.bp, ram.ect, ram.act.
- The RPM to speed ratio 0x02FC (p2-inputs' writer) and Nddtim Rc3 (p2-inputs).

## Blockers

1. **Absolute unit of the transient-fuel quantity 0x0250** (scalar.tf_gap_min is in its raw
   counts). Tried: the code (a table cell at 0x7F8C times [0xC543] / 2, its own table not in this
   package); no 1GAA reference ties it to a fuel mass. Needs the owner of 0x7F32-0x7FFF (p3b) to
   trace the target table's unit.
2. **Fuel-used output meaning**: what one DOL count is in fuel volume to the receiving instrument
   is not traced (scalar.dol_fuel_scale kept as raw counts). Tried: A9L's divisor construction;
   no instrument document in the corpus.
3. (2026-12-01: strengthened, not closed: the XFREPT slope agrees within 3 % with published Ford PFE
   charts (3.25 V rest), and Ford's DAC course text names FN074 / FN219 / FN221 with EM in lb/min;
   `research/08-emulator-notes/egr-and-bob-sensors.md` section 2.) **EGR physical units** rest on A9L's XDF units (1/256 inH2O for the pressure drop, lb/min for
   AM): every ratio between them is FACT in 1GAA's code and the dyno run, the absolute units are
   INFERENCE. Would be confirmed by a BOA PFE sensor transfer (none found) or the plant modelling
   EGR flow (it does not: GTAS4.md section 7).
4. **The valve-position branch** (0xD636, 0xD64E, 0xD7F8, 0xD7FA, 0xD49A, 0xD498, 0xD496, 0xD464)
   is defined from the code only; no run can reach it without changing [0xD494], which a real car
   cannot do. Its units follow the code's arithmetic (the EVP A/D word and the flow words), FACT;
   lb/min INFERENCE as above.
5. **Road-speed scale** (0.5 mph a count for scalar.dfso_speed_min/hyst) rests on the plant
   vehicle file's speed-sensor count, labelled INFERENCE there.
6. **Role names INFERENCE**: ram.egren, ram.dfso (A9L's flags by alignment); table.egr_economy_cut,
   scalar.economy_spark_egr (A9L's MFA as "economy mode"); scalar.dol_fuel_scale;
   scalar.ign_count_limit/enable (p1-system's ignition-check name). Each mechanical role is FACT.
