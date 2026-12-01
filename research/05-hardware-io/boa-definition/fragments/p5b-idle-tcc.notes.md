# p5b-idle-tcc: the rest of idle control, the ISC output and the converter clutch (1GAA 0x93E5-0x99FF)

Package list: `../packages/p5b-idle-tcc.tsv` (4 lookups, 56 scalars). Fragment:
`p5b-idle-tcc.toml` (4 functions, 56 scalars, 13 RAM entries). Glossary: no new axis or curve
names (the curves use Load, Barometric pressure, Throttle rise above its filtered value and
Vehicle speed, all in `emulator/ui/src/glossary.rs`), so `p5b-idle-tcc.glossary.tsv` is empty.

Labels: **FACT** = 1GAA code, bytes or a cited 1GAA run; **INFERENCE** = reasoned, reason
given; **UNKNOWN**. Addresses are 1GAA's unless marked. Runs are `../runs/p5b-idle-tcc/NAME.jsonl`
with their logs; none pokes the calibration, RAM or code, and none holds an input.

| Run | What it is |
|---|---|
| city_lookups | warm city drive on the automatic (the built-in text, lever for gears), then `lookup_details` of the four curves |
| warm_idle | hot start in P, 60 s, then the idle RAM read once a second; then drive on the brake 20 s |
| koer_idle | warm start, STI grounded until the self-test phase reads KOER, then 6 s of `run` with logging breakpoints in the idle loop (breakpoints log only in `run`, not in `routine`) |
| tcc_road | warm road run in OD to 50 mph, a 14 % cruise (clutch locked), tip-in to 45 %, back to 14 %, throttle closed, 14 %, brake 20 %, with logging breakpoints at the two release-event stores 0x9844 and 0x9849 |

## Method

The code was read from `../align/a9l_1gaa.ann` and `any1_1gaa.ann` (every site aligns with
ANY1's code at the address each `src` gives), `function` and `xrefs` on every RAM byte involved,
and the inline lookup arguments from the bytes after each call (two bytes: high nibble picks
Rf0 + 2n, low 12 bits the offset; then the input address). Timer units come from the timer list
0xA391 (parsed here: flag bit 5 = 1/1024 s on the pass time 0x0142, bit 6 = 1/8 s, bit 7 = 1 s;
bit 0 a condition mask and flag register, bit 3 run while clear, bit 2 down, bit 1 word), the
routine 0xA2B7-0xA390 (A9L's timer routine, aligned). Filter time constants are 1/1024 s
(0x6203/0x620A through 0x6235: factor = pass time x 65536 / (word + pass time), as
`p2-inputs.notes.md` traces it).

### The idle routine (0x9016: calls 0x90AC, 0x92CD, 0x931E, then 0x93E5, 0x949C, 0x95C9, jump 0x964B)

- **0x93E5, the mode Iscflg 0x0173** (FACT, code; runs warm_idle, koer_idle). Throttle not closed
  (Rd0.7 clear): Iscflg 0, Isctmr and the closed-throttle timer 0x013D cleared, 0x016C = Rpmx4.
  Closed: -1 with the dashpot air above [0xCC70] (p5a), above road speed [0xCC48] (p5a), or while
  0x013D is at or below `idle_closed_throttle_delay`; 1 while Rpmx4 is at or below desired x 4 +
  `idle_rpm_control_band`; above the band: 2 at once if last pass's Iscflg was above 0
  (0x9434-0x9438, the trim keeps pulling the RPM down); with KOER (`koer_idle`) 2 once 0x013D
  passes `koer_idle_trim_delay`; otherwise -1 until Isctmr reaches
  `idle_steady_time` and while the RPM moves more than `idle_steady_rpm_band` (which restarts the
  wait); then in neutral 2, in drive 2 only with Load above `idle_low_load` (+ `idle_low_load_ac_add`
  with Rea.3), else -1. [0xD6FF] = 4 decides the neutral/drive split (0x946E-0x9473).
- **0x949C, the trim** (FACT, code; runs). With Iscflg above 0 and 0x044C at or above
  `idle_trim_start_delay`: the 32-bit integrator 0x03DA (high word `ram.idle_air_trim`) adds
  (|error| x 65536 / (desired x 16)) x (pass time x 65536 / time constant) x base air (R20), signed
  by the error, clipped to the trim limits. Time constant `idle_trim_tc_above` when the RPM is
  above target (and the trim stops while `bypass_air_min` holds the bypass air at its floor),
  `idle_trim_tc_below` when below (and the trim stops at duty 0x7D70, 98 %). KOER takes the
  `koer_*` words (run koer_idle logs 192, 160, 2458, 63078). Then the desired air 0x0164 = 2 x
  (base + dashpot / 2 + trim / 2 + learned cell / 2) (0x9580-0x95C4; the KAM cell at
  0x0712 + 2 x Isflag 0x0174, thrown away outside the trim limits through 0xA957).
- **0x95C9, air to duty** (FACT, code; run warm_idle checks the arithmetic to the count). 0x0164
  less `idle_air_bp_reduction` x 16; bypass air 0x034A = (0x0164 - `idle_closed_throttle_air`) x
  239 / Bp, floor `bypass_air_min`; duty = `isc_flow`(0x034A) x (`isc_duty_load_mult`(Load high
  byte) or, in KOER, `koer_idle_duty_mult`) / 128 x `isc_duty_gain` + `isc_duty_offset`, clipped
  at 100 %, into Rb2. Run warm_idle: 0x0164 1872, 0x034A 438, Rb2 11563 = isc_flow(438) exactly;
  in drive 3144, 1710.
- **0x964B, the learning** (FACT, code; run warm_idle: KAM cell 0 rose 0 to 150 in 20 s in drive,
  the trim 626). With Iscflg 1: |error| above `idle_learn_error_max` clears Isctmr; with Isctmr
  at or above `idle_learn_delay`, R26.7 clear, a non-zero trim, KAM good, and the pass count
  0x016A at or above `idle_learn_interval`: one count moves from the trim to the KAM cell (limits
  `idle_air_trim_max/min`), the KAM checksum 0x071E follows.

The air unit (1/4096 lb/min on 0x0164, 0x034A, the trim and the limits) is the X unit of
`function.isc_flow`, which the ledger carries from A9L through ANY1: INFERENCE, labelled on every
entry that uses it. The arithmetic linking them is FACT (run warm_idle).

### The engine-speed switched output (0x972E)

[0xD4B1] = 0 skips it (and the HSO 0 command at 0x4AC2-0x4ADA). With it non-zero, Re4.7 follows
Rpmx4 with `rpm_output_on` / `rpm_output_off` (both 7000 rpm) and drives HSO 0 high. FACT (code);
defined statically, since no condition on this image reads the two words.

### The gearbox routine to 0x99FF (0x974B; GEARBOX.md sections 1-4 for the outputs)

- **Release events** (FACT, code; run tcc_road confirms each hold time it reached). Each pass,
  R17 = `tcc_hold_inhibit`; then: a sensor-failure bit of Re0 (mask 0xEC) is an event; the brake
  (Rea.1) is an event with Re5.4 set; a closed throttle (Rce below `tcc_closed_tp`) is an event with
  Re5.4 set and the hold from `tcc_close_hold`(road speed); with the throttle open, the altitude
  lockout Re7.4 (`tcc_altitude_bp`, `tcc_altitude_bp_hyst`), ECT outside `tcc_ect_min..max` and
  the throttle lockout Rcb.6 without kickdown (`tcc_wide_tp_release`, `tcc_wide_tp_hyst`; off in
  1GAA, the sum overflows) are events; then the throttle change (TP - the 25 ms filtered TP 0x041C)
  / 2 against `tcc_tip_in_open/light` (hold `tcc_hold_tip_in`) and `tcc_tip_out_open/light` (hold
  `tcc_hold_tip_out`), the pair chosen by Rce against `tcc_open_tp`; the kickdown switch's first
  pass between `kickdown_tcc_rpm_min` and `kickdown_rpm_max` (hold `tcc_hold_kickdown`); the
  rising edge of Re5.0 (hold `tcc_hold_upshift`). The event stores R17 in the 1/8 s down-timer
  0x0424 (`ram.tcc_hold_timer`), which the clutch logic (package p6a) waits on.
- **Gear-ratio check** (FACT, code; GEARBOX.md section 3 and its runs). Above road speed
  `ratio_check_speed_min`, with 0x0423 at 0 and the clutch applied for `ratio_check_lock_time`:
  Rpmx4 / Ra9 sorted by `ratio_band_low_gear`, `ratio_band_3rd_min`, `ratio_band_4th_min`.
- **Learned engine speed per road speed** (FACT, code; run tcc_road): sampled every
  `nv_learn_interval` in the 3rd or 4th band, `nv_learn_scale` in the formula; after 3 equal
  samples into KAM 0x0701 (held 16..21); [0xCEAD] / 0x0701 scales the road-speed schedules.
- **Schedule blend** (FACT, code; run city_lookups): `gear_schedule_blend_min` and
  `gear_schedule_blend` blend two pairs of package p6a's tables into 0x0421 and 0x0420.
- `tcc_force_on` (0 in 1GAA) and `tcc_band_hold_after_close` (1) are switches, FACT from the code.

## Entries

| Entry | Address | Code | Labels and reasons |
|---|---|---|---|
| function.isc_duty_load_mult | 0xCD2A | inline 0x9617, input 0x0345; 0x961E-0x9627 | FACT (code, bytes, run city_lookups); x scale from ram.load (INFERENCE there) |
| function.idle_air_bp_reduction | 0xCD98 | inline 0x95C9, input Bp 0x070F; 0x95D0-0x95DA | FACT mechanics; air unit and BP unit INFERENCE (carried) |
| function.gear_schedule_blend | 0xC0EC | inline 0x9961, input R42 = Ra4 - 0x041E; 0x9968-0x9982 | FACT mechanics; name INFERENCE (the roles of 0x0420 and 0x0421 are read from p6a's code) |
| function.tcc_close_hold | 0xD6E7 | inline 0x97C6, input Ra9; to 0x0424 at 0x984C | FACT (code, run tcc_road: 16 at Ra9 147) |
| scalar.idle_air_trim_max / _min | 0xCC38 / 0xCC3A | 0x94B7/0x94BB, 0x958D/0x9593, 0x96AF/0x96A1 | FACT; signed (signed compares; the package list said unsigned); unit INFERENCE; A9L's Psibrm/Psibrn by alignment |
| scalar.idle_closed_throttle_air | 0xCC3C | 0x95DE | FACT (run warm_idle arithmetic); name INFERENCE (A9L's Ithbma role) |
| scalar.bypass_air_min | 0xCC3E | 0x95F7, 0x95FD, 0x94EA | FACT |
| scalar.idle_rpm_control_band | 0xCC44 | 0x942A | FACT (code, run koer_idle) |
| scalar.idle_steady_rpm_band | 0xCC46 | 0x945B | FACT; name INFERENCE (A9L's Ndif text) |
| scalar.idle_learn_error_max | 0xCC4A | 0x965A | FACT |
| scalar.idle_steady_time | 0xCC50 | 0x944C | FACT; Isctmr's 1 s from the timer list |
| scalar.idle_low_load, _ac_add | 0xCC51, 0xCC52 | 0x9476, 0x947D | FACT; Load scale INFERENCE (ram.load's); the A/C role of Rea.3 INFERENCE (A9L's Accflg, aligned) |
| scalar.idle_learn_delay | 0xCC53 | 0x9668 | FACT |
| scalar.idle_learn_interval | 0xCC54 | 0x9681 | FACT (code; run warm_idle step rate) |
| scalar.idle_trim_start_delay | 0xCC78 | 0x94A9 | FACT |
| scalar.idle_closed_throttle_delay | 0xCC80 | 0x941F | FACT (code, run koer_idle); A9L's Minmph proposal rejected: 1GAA compares a 1/8 s timer, the opposite way |
| scalar.idle_trim_tc_above / _below | 0xCC88 / 0xCC8A | 0x94B2 / 0x94F8 | FACT (run koer_idle logs both) |
| scalar.koer_idle_trim_tc_above / _below | 0xD714 / 0xD716 | 0x94C2 / 0x9500 | FACT (run koer_idle: the gate opens at the KOER phase) |
| scalar.koer_idle_trim_max / _min | 0xD83A / 0xD83C | 0x94C6 / 0x94CB | FACT (run koer_idle); unit INFERENCE |
| scalar.koer_idle_duty_mult | 0xD83E | 0x960F | FACT (code) |
| scalar.koer_idle_trim_delay | 0xD842 | 0x9441 | FACT (code); the branch was not reached in run koer_idle (the engine stayed below the KOER target while Re4.3 was set) |
| scalar.isc_duty_gain, isc_duty_offset | 0xC58E, 0xC590 | 0x9629, 0x9636 | FACT (run warm_idle: duty = isc_flow exactly) |
| scalar.rpm_output_off / _on | 0xD4B2 / 0xD4B4 | 0x9741 / 0x9735 | FACT (code), static: gated off by [0xD4B1] = 0; what HSO 0 drives UNKNOWN |
| scalar.gear_schedule_blend_min | 0xC022 | 0x9943 | FACT |
| scalar.tcc_ect_min / _max | 0xCEAB / 0xCEAC | 0x97D5 / 0x97DB | FACT (signed compares with Rab) |
| scalar.ratio_check_lock_time | 0xCEAE | 0x9863 | FACT (0x0426 a 1/8 s timer while Rcb.3) |
| scalar.nv_learn_interval, nv_learn_scale | 0xCEAF, 0xCEC9 | 0x98D7, 0x98F9 | FACT (run tcc_road: the formula gives 19, 0x042A = 19) |
| scalar.ratio_band_4th_min, _low_gear, _3rd_min | 0xCEB0-0xCEB2 | 0x988B, 0x9871, 0x9877 | FACT (code, GEARBOX.md runs); 0.225 rpm per Hz from Ra6 and Ra9 |
| scalar.tcc_tip_in_open/_light, tcc_tip_out_open/_light | 0xCEB4, 0xCEB6, 0xCEB8, 0xCEBA | 0x9802, 0x9810, 0x9808, 0x9816 | FACT (run tcc_road reached three of the four; the open-throttle fall by code) |
| scalar.tcc_hold_tip_in, _tip_out | 0xCEBC, 0xCEBD | 0x97F5, 0x981C | FACT (run tcc_road: 40, 24) |
| scalar.tcc_altitude_bp, _hyst | 0xCEBF, 0xCEC0 | 0x977D, 0x978A | FACT (code); BP unit INFERENCE (ram.bp's); the A9L proposal for 0xCEC0 (a PIP duty byte) is a shape match only |
| scalar.tcc_open_tp, tcc_closed_tp | 0xCEC2, 0xCEC4 | 0x97FC, 0x97BA | FACT (run tcc_road) |
| scalar.tcc_force_on | 0xCEC8 | 0x99FF | FACT (code) |
| scalar.tcc_wide_tp_release, _hyst | 0xCECA, 0xCECC | 0x9760, 0x9764 | FACT (code): off in 1GAA (the sum overflows) |
| scalar.ratio_check_speed_min | 0xCECF | 0x9856 | FACT |
| scalar.tcc_hold_inhibit | 0xCED1 | 0x97AC | FACT (run tcc_road: brake, 16) |
| scalar.tcc_tp_filter_tc | 0xCED2 | 0x97A0 | FACT (code; run tcc_road filter output) |
| scalar.kickdown_tcc_rpm_min, kickdown_rpm_max | 0xD718, 0xD71C | 0x982E/0x9A48, 0x9828/0x9A80 | FACT (code; GEARBOX.md run kickdown_auto) |
| scalar.tcc_hold_kickdown | 0xD722 | 0x9834 | FACT (code) |
| scalar.tcc_hold_upshift | 0xD723 | 0x9840 | FACT (code); name INFERENCE (Re5.0 from the 3-4 upshift table 0xD3E4) |
| scalar.tcc_band_hold_after_close | 0xD72B | 0x99C3 | FACT (code); name INFERENCE |
| ram.* (13) | see the fragment | | each from its writer; the air unit INFERENCE as above; ram.koer_idle's name INFERENCE (the KOER script step that sets it); ram.isctmr's name A9L's |

## Blockers and open items

1. **What HSO 0 drives** (`rpm_output_on/off`, 0xD4B2/0xD4B4): UNKNOWN. The output is calibrated
   off ([0xD4B1] = 0), so no run can show it; the names are mechanical ("engine-speed switched
   output") and no `[signals]` entry exists for HSO 0. Tried: xrefs of Re4.7 (only 0x4ACF reads
   it, the HSO 0 command), the ANY1 alignment (the same code, also off).
2. **The absolute idle-air unit** (lb/min on 0x0164, 0x034A, the trim, its limits, the leak, the
   BP reduction): INFERENCE, carried from `function.isc_flow`'s X (A9L's unit through ANY1). The
   arithmetic between them is FACT (run warm_idle). A probe cannot settle an absolute air unit
   without a flow reference on the plant; not closed here.
3. **`koer_idle_trim_delay` (0xD842)** was not reached at run time: in run koer_idle Re4.3 was set
   only 0.2 s, at the start of the KOER phase, with the engine below the KOER target. Defined from
   the code. A KOER on a hotter idle (RPM above the self-test target at the phase start) would
   reach it; not attempted.
4. **Names labelled INFERENCE**: `gear_schedule_blend` (the roles of 0x0420 and 0x0421 are read
   from package p6a's code), `idle_closed_throttle_air` (A9L's Ithbma role), `idle_low_load_ac_add`
   (Rea.3 as the A/C flag, A9L's Accflg), `idle_steady_rpm_band` (A9L's text), `tcc_hold_upshift`,
   `tcc_band_hold_after_close`, `ram.koer_idle`, `ram.isctmr`.
5. **Behaviour worth a second look** (FACT as code, the intent UNKNOWN): Rcb.4, set while road
   speed is between the lock-up and release speeds, stops the hold-off timer, so a throttle-change
   release held in that band lasts until the speed leaves it; and the throttle lockout Rcb.6 lets
   the kickdown switch through rather than releasing (calibrated off in 1GAA in any case).
6. **Package list corrections**: 0xCC38/0xCC3A, 0xCEB4-0xCEBA and 0xD83A/0xD83C are compared
   signed and are written `signed = true`; 0xCEAB/0xCEAC are signed bytes against ECT. The A9L
   proposals for 0xCC80 (Minmph) and 0xCEC0 (a PIP duty byte) do not fit the 1GAA code.

## Shared with other packages

- **RAM this fragment defines that other code uses**: `ram.road_speed` (Ra9, 0x00A9: the speed
  limiter, p5a's [0xCC48] test, the whole gearbox routine, p6a); `ram.tp_filtered_slow` (0x041E,
  written at 0x6E74 in p3a's range); `ram.idle_rpm_error` (0x0160, written in p5a's 0x92CD);
  `ram.idle_trim_start_time` (0x044C, its gate R25.3 set in p5a's 0x931A); `ram.tcc_hold_timer`
  (0x0424, read by p6a's clutch logic at 0x9A15 and 0x9A30); `ram.load_hi`; `ram.bypass_air`
  (the input of the ledger's `function.isc_flow`); `ram.desired_idle_air`, `ram.idle_air_trim`,
  `ram.idle_closed_throttle_time`, `ram.isctmr`, `ram.koer_idle` (read in p5a's 0x90B4 and 0x9345
  too), `ram.tp_filtered_tcc`.
- **RAM from sibling fragments referenced in src text**: `ram.tp` (0x00A4), `ram.tp_rel` (0x00CE),
  `ram.isc_duty` (0x00B2), all p2-inputs.
- **Scalars read by p6a's code too**: `kickdown_tcc_rpm_min` (0xD718, also 0x9A48) and
  `kickdown_rpm_max` (0xD71C, also 0x9A80).
- **p6a's tables** 0xC114, 0xC146, 0xC178, 0xC1AA (blended by `gear_schedule_blend`), 0xD34E,
  0xD380, 0xD3B2, 0xD3E4 (the lock-up, release and 3-4 speeds) and its curves 0xD322, 0xD416 feed
  this code; the outputs 0x0420/0x0421 (written here) are read in p6a's range. [0xCEAD] (p1-system)
  is the default of the learned KAM byte 0x0701 written here.
