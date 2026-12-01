# p4b-spark: 1GAA code 0x8900-0x8DFF (spark advance)

Package list `packages/p4b-spark.tsv` (21 lookups, 6 of them gated; 37 scalars); fragment
`p4b-spark.toml` (10 ram, 17 functions, 3 axes, 4 tables, 37 scalars, no flags: no calibration byte
here is tested bit by bit). Every address is 1GAA's unless it says ANY1 or A9L. Labels: **FACT** =
1GAA code, bytes or a cited run; **INFERENCE** = reasoned, reason given; **UNKNOWN**. Runs (in
`runs/p4b-spark/`, each with its log):

| Run | What it shows |
|---|---|
| `city_lookups` | the city drive (lever OD), then `lookup_details` of the 15 read lookups (pairs, cells, call sites), `axis` of the 3 read tables, `function_points` of the 5 gated curves |
| `ram_on_road` | warm idle in P, OD at 41.6 mph and 28.5 mph, a free rev in N: Ra9 82 and 57 (2.0 per mph on the car file's 8000 pulses per mile), RPM rate 0x0432, idle-spark stage 0x03DE = 2 at idle with spark 72 (18°), ceiling 0x0448 = 98, 0x043E = 60 (CF0C at 720 rpm) |
| `dashpot_timer` | warm idle, then a 30 % blip in N: 0x042D holds 255 (its 1/8 s timer saturated), dashpot air 0x0168 3071-3247 open and decaying after the close, Iscflg 255 at deceleration, 1 at idle, 0 off idle |
| `undefined_check` | a script for `check_fragment.sh -s` (no log beside it: the check prints it), with the fragment appended: after the city drive `undefined` lists 85 lookups, none returning into 0x8900-0x8DFF |

No experiment (poke, hold) was needed: every scale here follows from the code's arithmetic on
quarter degrees, or from the RAM it is compared with.

## How the spark is built (0x891E-0x8C81, FACT, code; A9L's Update_advance 0x55C3-0x5851 aligned)

- 0x891E runs when Re9.3 is set. Re6.5 (N_byte 0x0279 below [0xCE57], clear at or above [0xCE56])
  and Re6.4 (Load at or above [0xCE54], clear below [0xCE52]) off closed throttle set Re7.6; with
  Re7.6 or underspeed, or while cranking, Rbc = 0x28 (10°) and the sum is skipped (0x8963-0x898C).
  1GAA's bytes (0, 0, 65535, 65535) keep Re7.6 clear.
- 0x0256 (ram.spark_retard) = [0xCE66] with the octane input (Rc7.3, port 0x0930 bit 1, KOEO 341 at
  0x38E6) and [0xCE72] non-zero, minus [0xD6E4] while Re1.5, clamped ±240; subtracted at the end.
- Ra0 = rpm_norm, Ra2 = load_norm (0x89BF-0x89D0); 0x0447 = blend of ECT and ACT by [0xCE6C];
  0x044A = table 0xD1DE (ECT adder); 0x0448 = fn 0xCF3A(RPM) + 0x044A + table 0xD216 (ACT adder)
  - 0x0256: the idle-spark ceiling.
- 0x0442 = fn 0xD052(RPM rate 0x0432) x fn 0xD072(Ra9) / 128 when TP is within [0xD49C] of closed,
  Ra9 at or below [0xD4A6], the TP change 0x0430 at or below [0xD4A0], the timer 0x042D at or above
  [0xD4AA] and Iscflg not negative; added to closed- and part-throttle sums.
- R18 = table 0xD1C0 (rows fn 0xCEF8 of Load, cols rpm_norm) when RPM x 4 / 8 > Ra9 x [0xCE70]:
  the torque-reduction retard, subtracted in all three sums (A9L 0x96C0).
- Closed throttle (APT bit 7): fn 0xCF0C(RPM) + fn 0xCF2C(ECT) + [0xCE5C] + 0x0442; Red.4 above
  [0xCE60] (hysteresis [0xCE62]) with Atmr1 below fn 0xD046(Tcstrt) sets R28.6, which subtracts
  fn 0xCF4E(Bp); otherwise [0xCE6E] is added out of drive (Re7.7 clear); [0xCE79] = 1 would send
  closed throttle to the part-throttle sum; minus R18; times fn 0xCE18(dashpot / 32) / 128 while
  Iscflg is negative (deceleration).
- Off closed throttle: R1a = fn 0xCFB2(RPM) at WOT, 0 otherwise. With [0xCE71] = 0 WOT would be
  fn 0xCFB2 + fn 0xD006(Bp) + fn 0xD010(ECT) + fn 0xD01E(ACT) + [0xCE64] - R18 (A9L's WOT sum);
  1GAA's [0xCE71] = 1 sends WOT to the part-throttle sum with R1a added.
- Part throttle: the four tables already in the ledger (LOM, altitude, base blend, EGR), + table
  0xD24E x Mfamul / 128 when Rec.0 and [0xC53C] non-zero (0 in 1GAA), + 0x044A x fn 0xCFEA(RPM / 64)
  / 128, + 0x0442, + table 0xD216 x fn 0xCF7A(RPM) / 128, + R1a, - R18, x [0xCE68] / 128, +
  [0xCE5E]; minus fn 0xD4CA(Ra9) while Hspflg.
- All paths: minus 0x0256, stored to 0x043E (0x8C78), then the idle-spark stage 0x8D4A gives Rbc.

**0xCFB2 is not a normaliser** (asked by the brief, since the gearbox tables 0x9AE2/0x9B00 list it as
a `?` row candidate): its one call site is 0x8B53 (lookup_details), its Y values are 0-26, and the
result in R1a is added to the spark sum in quarter degrees (0x8C56) or is the base of the WOT sum
(0x8B6F). FACT. Id given: **`function.wot_spark_rpm`** ("WOT spark adder vs RPM", A9L's 0x9504
Wotadvrpm at the aligned place). The gearbox tables' rows come from some other curve (their
package's to trace).

## The idle-spark stage (0x8D4A-0x8EB5, FACT code; read with p5a's 0x8EB6 code)

State byte 0x03DE. 0: the computed spark passes through, or [0xC586] (20°) while R25.3 is clear
(R25.3: the idle-speed control has seen the first rise above the desired idle after a start,
0x9305-0x931A; or the self-test fixed idle, 0x905E). R23.0 (no after-start retard, Iscflg > 0,
desired idle at most [0xC580] above the base [0xCC58]/[0xCC5A]) starts state 1: 0x043C ramps from the
last spark toward the target (0x8EB6: [0xC582] in drive, [0xC584] less a curve of Ctntmr in
neutral) through the filter 0x620A with time constant [0xC58C]; within [0xC56E] of the target and
past [0xC570] / 128 of the ramp time ([0xC588]) it goes to state 2, closed loop: target + gain x
the idle-speed error 0x0162, clamped to [0xC572]..0x0448. Leaving idle (R23.1: not closed throttle
at a road speed at or below [0xCC48]) gives state 3, a load-weighted blend back to the computed
spark, ending in state 0 within [0xC56E]. Run ram_on_road: state 2 at warm idle, spark 72 = the
drive/neutral target, 0x0448 = 98.

## Entries

| Entry | Code | Labels |
|---|---|---|
| `ram.spark_temp` 0x0447 | 0x89D3-0x89E0 blend 0x620C | FACT; = ECT (weight 0) |
| `ram.road_speed` 0x00A9 | Ra9, high byte of the filtered VSS word (0x6B66) | FACT (0.9 per Hz, ANY1.md section 11; run ram_on_road 2.0 per mph). Same id and address as p5a-idle/p5b-idle-tcc; p3b-fuel calls it `ram.vehicle_speed` in mph |
| `ram.rpm_rate` 0x0432 | 0x6C51-0x6C87 | FACT code; the 0.25 rpm/s scale INFERENCE (arithmetic with the 2.4 us tick; the filtered values in ram_on_road lag a free rev, so the run neither confirms nor refutes it) |
| `ram.dashpot_air` 0x0168 | 0x931E-0x93E0; added to the desired air at 0x95A4 (p5a's trace) | FACT; lb/min INFERENCE (A9L's); same id as p5a-idle's entry |
| `ram.rpm_coarse` 0x00A7 | high byte of Ra6 | FACT |
| `ram.ect_spark_add` 0x044A, `ram.rpm_rate_spark_add` 0x0442, `ram.idle_spark_max` 0x0448, `ram.spark_retard` 0x0256 | writers 0x89FF, 0x8A8F, 0x8A16, 0x89BB | FACT |
| `ram.fast_close_timer` 0x042D | timer list entry 0xA451 (type 0x40: 1/8 s up), cleared at 0xA277 below [0xD4A8] | FACT (bytes, code); run dashpot_timer: 255 |
| `function.spark_temp_norm` 0xCED4 | inline 0x89E4 (spark temp), 0x8C9D (ACT) | FACT; A9L 0x9488 |
| `function.load_high_norm` 0xCEF8 | inline 0x8AA7 on Load; rows of 0xD1C0 | FACT; the `axis` tool's 0xC31A is wrong |
| `function.ct_spark_rpm` 0xCF0C | inline 0x8AD4 | FACT; name INFERENCE (A9L 0x94AC) |
| `function.ct_spark_ect` 0xCF2C | inline 0x8ACA | FACT; name INFERENCE (A9L 0x94C0) |
| `function.idle_spark_max_rpm` 0xCF3A | inline 0x8A03 into 0x0448 | FACT |
| `function.start_retard_bp` 0xCF4E | GATED inline 0x8B1E; R28.6 never set (fn 0xD046 all 0) | FACT bytes; name INFERENCE (A9L 0x94CE) |
| `function.act_spark_weight` 0xCF7A | inline 0x8C4A | FACT |
| `function.wot_spark_rpm` 0xCFB2 | inline 0x8B53 | FACT; name INFERENCE (A9L 0x9504) |
| `function.ect_spark_weight` 0xCFEA | inline 0x8C34 on Ra7 | FACT |
| `function.wot_spark_bp` / `_ect` / `_act` 0xD006, 0xD010, 0xD01E | GATED inline 0x8B66, 0x8B73, 0x8B7F: only with [0xCE71] = 0 | FACT bytes; names INFERENCE (A9L 0x9528, 0x9532, 0x9540) |
| `function.start_retard_time` 0xD046 | inline 0x8B01 on Tcstrt; Atmr1 below it | FACT; name INFERENCE (A9L 0x9568) |
| `function.rpm_rate_spark` 0xD052, `function.rpm_rate_spark_weight` 0xD072 | inline 0x8A74, 0x8A7E | FACT; name INFERENCE for the first (mechanical) |
| `function.high_speed_retard` 0xD4CA | GATED inline 0x8C6A under Hspflg; speed limits all 255 | FACT bytes; name INFERENCE (A9L 0x980D) |
| `function.dashpot_spark_mult` 0xCE18 | inline 0x8B45 on 0x0168 / 32 while Iscflg < 0 | FACT; x unit INFERENCE |
| `axis.load_high`, `axis.spark_ect`, `axis.spark_act` | inverted normalisers | INFERENCE (format rule) |
| `table.spark_torque_reduction` 0xD1C0 | 0x8ABC, 3 x 10 | FACT; name INFERENCE (A9L 0x96C0) |
| `table.spark_ect_adder` 0xD1DE | 0x89F9, 8 x 7 | FACT; name INFERENCE (A9L 0x9710) |
| `table.spark_act_adder` 0xD216 | 0x8CB2, 8 x 7 | FACT |
| `table.spark_economy_adder` 0xD24E | GATED 0x8C25 ([0xC53C] = 0), 8 x 10 | FACT code and bytes; name INFERENCE (A9L 0x96B4; the economy name from p3a's MFA fuel) |
| scalars of the sums (CE52-CE79, D49C-D4AA, D6E4) | as each `src` | FACT; A9L names where aligned are INFERENCE |
| scalars of the idle-spark stage (C56E, C570, C580, C586, C58C) and CC58/CC5A | 0x8D4A-0x8E63 | FACT; C586's name INFERENCE (R25.3's meaning from the idle code); CC58/CC5A names INFERENCE (A9L Nubase/Neu_rpm), shared with p5a-idle |
| ignition-type-2 scalars (C016-C020) | 0x8CB9-0x8D49, only with [0xD6F4] = 2 | FACT code; role UNKNOWN (blocker 1) |

## Blockers

1. **Ignition type 2 mode (0x8CB9-0x8D49), scalars C016, C017, C018, C01A, C01C, C01E, C020.** The
   block runs only with the ignition selector [0xD6F4] = 2 (1GAA has 4, EDIS), so no plant run can
   reach it on this image. It sets or clears R2F.6, which picks an HSO command byte (0x4AAC-0x4AB7)
   and the IDM handler's bits (0x5674-0x5688) of the type-2 ignition. What the two modes are (and so
   the role of every threshold) is UNKNOWN: ANY1.md section 1 leaves the type 0-3 hardware
   unidentified. Names are mechanical ("Ignition type 2 mode: ..."), labelled INFERENCE. Tried:
   the aligned A9L code (Niac/Iacflg and Min_cl_ld compares of the same shape, but a different use),
   the HSO and IDM readers of R2F.6. Would close with a type-2 module's description or a type-2 image.
2. **`function.rpm_rate_spark` (0xD052) and `scalar.counter_spark_add` (0xD6E4) roles.** Both are
   traced mechanically; 0xD052's x scale rests on ram.rpm_rate's arithmetic (INFERENCE), and what
   the counters 0x0262-0x0265 behind Re1.5 count is not traced (ram.count_over, outside this code).
   Both are 0 in 1GAA.
3. **Unit of the TP change 0x0430** (`scalar.rpm_rate_spark_tp_rate_max`): counts x 32 per
   background pass; the pass time (about 10 ms) is INFERENCE from p3a's timing.

Nothing else is open: every lookup and scalar of the package list is an entry; the five gated
curves and the gated table are defined from the code and bytes with each gate in `src`
(0xCF4E: fn 0xD046 all 0; 0xD006/0xD010/0xD01E: [0xCE71] = 1; 0xD24E: [0xC53C] = 0; 0xD4CA: the
speed limits all 255), since no real engine can open a gate the calibration holds shut.

## Shared with other packages

- `function.wot_spark_rpm` 0xCFB2: proposed as a row normaliser by the gearbox tables (p6); it is not one.
- `ram.road_speed` 0x00A9 (p3b-fuel `ram.vehicle_speed`, p5a-idle and p5b-idle-tcc `ram.road_speed`).
- `ram.dashpot_air` 0x0168 (p5a-idle, same id).
- `scalar.base_idle_neutral` 0xCC58 and `scalar.base_idle_drive` 0xCC5A: also read by the idle
  code 0x90B8-0x91AA (p5a-idle's list).
- The idle-spark stage reads scalars of p5a-idle's list (0xC572-0xC58A, 0xCC48) and fn 0xD02C at 0x8EF2.
- `ram.rpm_rate` 0x0432 and the TP change 0x0430 are written by p2-inputs' code (0x6BBC, 0x63CC).
