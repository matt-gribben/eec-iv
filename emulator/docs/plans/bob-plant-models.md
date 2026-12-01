# Plan: BOB engine file from EXIT's traces, EGR/DPFE model, A/C request, cold-start stall

Written 2026-12-01 as a review and plan (a planning agent, before any build). Decisions for the owner are at the end; record the answers there as they come.

Nothing was run or changed. Every number below is from the code, the trace notes, or my own arithmetic on ROM bytes read with `xxd`; the builders' first steps re-measure them. The headline finding is in piece 1: three errors in the BOB file cancel at warm idle today, so the injector fix cannot land alone.

Paths are under `/Users/matthew/Development/Personal/eec-iv/`. "BOB file" means `emulator/definitions/engines/ford-cosworth-bob-2.9-24v.toml` and its `-vis-switch` twin, which differ only in two runner-feedback keys and must be edited together.

---

## Piece 1. BOB engine file from EXIT's data

### 1a. Injectors

**Diagnosis**
- `trace/p05.md` §1 (code 8:5512, 1:71D3-1:7207) settles the model:
  - below the breakpoint mass: pulse = mass / low slope;
  - above it: pulse = mass / high slope, less a fixed offset.
- The plant's `EngineConfig::injector_grams` (`emulator/src/engine.rs:432-437`) is the same form, so the existing three keys fit exactly. No new mechanism is needed.
- Values (ROM FACT; unit INFERENCE strong, 2^-21 lb/s as RUTH's):

| Key | Value | Source |
|---|---|---|
| `injector_low_flow` | 3.761 g/s | 1:2514 = 17390 |
| `injector_flow` | 2.557 g/s | 1:2512 = 11824 |
| `injector_breakpoint` | 3.47 mg (0.92 ms) | 1:24B8 = 257 x 2^-25 lb |

- The low slope covers the first 3.47 mg of every pulse. The warm idle pulse (6.69 mg) is already above the breakpoint.
- The file's 2.629 g/s (lines 138-140) read R73 at 2^-23 lb/s. `p05.md` §1 "Finding (conflict)" shows that unit is wrong.

**What the change does**
- At the idle pulse (2.18 ms) the plant will deliver 6.67 mg where it delivers 5.72 mg now: 17 % more.
- At a 15 ms full-throttle pulse the change is under 0.1 %.
- 2.629 "worked" only because it cancels a second error. `p05.md` §1 records EXIT's air charge 0x0120 as 109 mg an intake while its MAF word gives 84 mg: a factor of 1.3, not traced.
- With the true slopes and nothing else, EXIT's idle lambda command would go from about 1.10 to about 1.28. So 1a must land with the air-charge trace (R1 below).

**Research still needed**
- **R1:** trace 1:6F59 to 1:704A, the unmetered-air term 0x0114 (`p01.md` §9; 1:24BA = 287, flow unit open, p01 blocker 5) and the manifold filter 0x0184 (`p03.md`). Settle whether EXIT adds air the meter does not see.
  - My arithmetic says 1/2048 lb/min for 1:24BA would give exactly the 1.3. That is a guess to test, not a finding.
  - If the trace confirms it, the plant needs a generic unmetered-air path: `[induction] unmetered_air_area`, an orifice into the manifold that bypasses the meter, sourced from the module's figure.
- Not modelled, to be labelled in `src`: the slope's temperature term 0x112E (0 in every run; writer 8:45E4).

### 1b. Throttle air

**Diagnosis**
- The plant's opening law is `a_leak + a_idle*valve + a_throttle*throttle^1.5` (`emulator/src/induction.rs:317`), with `a_throttle = pi/4 * bore^2 * Cd` (`engine.rs:1111`) and TP linear in the control (`engine.rs:3514`).
- I decoded table 1:2374 from the ROM. Rows are TP counts above closed (0, 50, 100, then 100 a row to 800; curve 1:22EC). Columns are 1000 to 5000 rpm in 500s, then 6000 (1:2328). Cells are load x 128.
- Inverting the choked cells at standard conditions:

| TP above closed | EXIT's total effective area | Plant now |
|---|---|---|
| 0 | 1.5-2.0e-5 m2 | 1.52e-5 |
| 50 | 2.5e-5 | 5.6e-5 |
| 100 | 3.6e-5 | 1.3e-4 |
| 200 | 9.7e-5 | 3.4e-4 |
| 300 | 2.0e-4 | 6.0e-4 |
| 400 | 2.9e-4 | 9.3e-4 |

- The plant passes about 3 times EXIT's area from 50 to 400 counts. That is the 1.6 times flow at 30 % throttle and the barometric learn running to 31 inHg (`p01.md` §8, run r6-bp).
- It is not the bore or Cd. The table saturates from about 600 counts, so it says nothing about the wide-open area. The error is the shape `throttle^1.5`.

**Mechanism (generic)**
- Optional `[induction.throttle_area]` curve: x = throttle travel 0 to 1 (the travel `tp_closed` to `tp_wot` spans), y = the plate's effective area in m2, without the leak.
- When present it replaces `a_throttle * throttle^1.5`; its last point is the wide-open area. Absent, the code path is bit-identical.
- Carry it in `Passthrough` as a `Copy` curve, following the `VeCurve` pattern (`defs.rs:1721`, `induction.rs` `VeCurve::MAX`). Refuse it beside `[boost]`, as the VE curve is.
- Source label: EXIT 1:2374 inverted through the file's own pumping model (INFERENCE, the `isc_flow` precedent of `na-breathing.md` §5). The builder redoes my inversion through `Passthrough` with the file's VE curve.

**Effect on Ford's torque curve**
- None if the curve ends at today's wide-open area (60 mm x 0.8): the VE fit and `ruth_on_the_bob_makes_fords_curve_with_the_runner_switch` run at 100 % throttle.
- Part-throttle runs move: every EXIT and RUTH-on-BOB test that sets a throttle percentage.

**Second finding, needs the owner**
- Row 9 of 1:2374 is EXIT's own wide-open load against rpm, with the same 3500 rpm dip as Ford's curve:

| rpm | 1000 | 1500 | 2000 | 2500 | 3000 | 3500 | 4000 | 4500 | 5000 | 6000 |
|---|---|---|---|---|---|---|---|---|---|---|
| EXIT load | 0.74 | 0.74 | 0.74 | 0.78 | 0.86 | 0.82 | 0.91 | 0.95 | 0.89 | 0.84 |

- The file's fitted `volumetric_efficiency_curve` is 5 to 9 % higher from 2000 rpm (peak 1.004).
- Either the torque model makes too little torque per gram, or the fit is right and EXIT's load unit is off. Decision 1 below.

### 1c. Closed-plate air

**Diagnosis**
- The leak is not the error. Two independent EXIT figures agree with the file's 1.52e-5 m2: 1:3166 (0.48 lb/min) and row 0 of 1:2374 (0.41-0.62 lb/min).
- `p09.md` §4-§5 run q1-idle: 0x0268 = 1762 with the integrator held at -860 and the valve air at 0. So EXIT's base demand is 2 x 0x026A = 2622, which is 0.64 lb/min or 17.4 kg/h at 736 rpm.
- The plant idles at 836 rpm on 12.8 kg/h. Its engine needs at least a quarter less air than EXIT's calibration says the BOB needs.
- Candidates, in order:
  1. `[friction] a = 0.50 bar`, labelled "prototype value, not fitted to an idle balance" (file line 83; the Duratec's fitted value is 0.66);
  2. no unmetered air (R1);
  3. idle torque per gram of the map at light load.
- Nothing here is fixed by touching `closed_leak_area`.

**Fix**
- After R1, give `[friction] a` an idle balance against EXIT's base idle air, the method the Duratec file used. Label it INFERENCE, a fit to the module's figure. Decision 2 below.
- The VE fit depends on friction (the file says about 1.5 % at 0.66), so the VE curve is re-derived after it.

### 1d. Flood-clear

**Diagnosis**
- EXIT's own limits bound the sensor (`p02.md` §10, `p01.md` §6):
  - closed position 110-265 counts (P1124);
  - default closed 275 (1:2062);
  - wide open is above closed + 662 (1:3B2A);
  - P0123 above 980 (1:5682).
- At key-on with the pedal down the closed value is still 275, so the wide-open reading must lie in 938-980 counts.
- The file's `tp_wot = 900` (line 144) can never clear a flood. `tp_closed = 176` is inside its window.

**Fix**
- `tp_wot` in 938-980, INFERENCE bounded by those four ROM values.
- Research R4 looks for the BOB sensor's own voltage. Failing that, Decision 4.
- Do this before 1b: the area curve's x axis is this travel.

### Files, proofs, risks for piece 1

**Files**
- the two BOB engine files;
- `emulator/src/defs.rs` (`IntakeDef`, new curve reader);
- `emulator/src/induction.rs` (`Passthrough::inlet_area`);
- `emulator/src/engine.rs` (`ChargedParts::intake` at 1106; the unmetered path if R1 confirms);
- `emulator/docs/plans/na-breathing.md` §4 table;
- `research/05-hardware-io/abar0-definition/README.md` §13-14;
- `research/09-calibrations/ABAR0/ledger.toml` (`src` texts that quote the plant mismatch).

**Proofs** (each observed after the module's own state settles)

| Test | Asserts |
|---|---|
| `tests/exit.rs` `exit_infers_standard_pressure_on_a_drive` | After 100 s warm, then D at 30 % throttle (r6-bp's conditions), 0x0257 stays within 1 inHg of 29.9 and the kept word stays off its limits |
| `exit_idles_warm_in_closed_loop...` (existing) | Lambda command band tightened to what R1 predicts; the "8 % more fuel" comment removed |
| `exit_trims_its_idle_air_inside_its_range` | Warm in Park: valve air 0x114C above its floor, Ra3 bit 7 clear, rpm within 50 of desired x 16 |
| routine `flood-clear` on EXIT | `expect phases clear-flood`, crank pulse 0, engine not running |
| `tests/defs_files.rs` | The new curve's refusals: units, not ascending, beside `[boost]` |
| `tests/breathing_natural.rs` | An engine file without the curve is bit-identical |

**Risks**
- `engine_natural.rs` pins (A9L, ANY1, VET1) must not move: none of their files changes and both mechanisms are opt-in. A moved pin is a regression to explain, not to re-record.
- `tests/plant_files.rs`: RUTH on the BOB runs about 17 % richer at idle before its trims. Full-throttle lambda (band 0.76-0.82) and torque are near unchanged unless friction or VE change, in which case the bands and the long doc comment are re-derived.
- `tests/exit_trans.rs` drives use throttle percentages that will pass about a third of the air. Re-derive them as N1 did (`na-breathing.md` §7), not by widening bands.
- `tests/exit_complete.rs` and `bench/tests/boa_complete.rs` "nothing undefined": new operating points may read lookups no run reached.
- Shots (`emulator/ui/src/shots.rs`): only if a built-in routine's line numbers change.

---

## Piece 2. EGR and DPFE/PFE model

**Diagnosis**
- There is no EGR flow anywhere. The plant has three stand-ins:
  - `evp_counts` (`engine.rs:2692`, A9L's valve position);
  - `[plant.inputs] follows` rows (`engine.rs:3633-3645`) for GTAS4 and BABY (`["pfe","evr",655,400]`) and ATAFF (`["dpfe","egr",205,900]`), all PLACEHOLDER;
  - nothing for EXIT: A/D 12 is not in `driven_ad`, so the zero learns 512 counts and the regulator sits at its 90 % cap (`p06.md` §1-2, run d2-egr-drive).

**Physics and sources**
- Path: exhaust pressure, then the metering orifice, then the tube, then the valve, then the manifold. Two restrictions in series, solved for the tube pressure.
  - A DPFE reads exhaust minus tube pressure.
  - A PFE reads tube pressure, gauge.
- Both modules carry most of the model in their own calibration:

| Item | EXIT | BOA |
|---|---|---|
| Back-pressure against air | 1:3D24 | fn 0xD5AE |
| Orifice flow against drop | 1:3D4C (inverse 1:3D7C) | fn 0xD5D6 (inverse 0xD606) |
| Density term | 1:57E2 | 0xD96E |
| Sensor slope | 1:3B8C | XFREPT 0xD492 = 0.167 inH2O a count |
| Sensor zero | default 110 counts (0.54 V) | KOEO window 590-720 counts |
| Duty needed against vacuum | 1:2E4F | starts at 30 %, capped 90 % |

- Cross-check I made: EXIT's slope, with 0x131E at 1/1744 inHg a count (p06's INFERENCE), is 0.143 inH2O a count. Ford's metal-case DPFE is about 0.139 (0.45 V at rest to about 4.6 V at 120 inH2O). **That Ford figure is recalled, not fetched.**
- EXIT's back-pressure of about 5000 counts at 6300 rpm is 9.7 kPa, against the file's unsourced 10 kPa.
- **Research R2:**
  - close p06's unit blocker (0x1176, 1:3D4C) through 0x0102;
  - fetch Ford's DPFE and PFE transfer tables (the PCED manual) and the EVR and valve opening vacuums;
  - turn BOA's curves (`fragments/p4a-egr-purge.notes.md`) into SI.
- Valve area against duty has no hardware source. It stays INFERENCE, bounded by "the module's largest desired flow is reachable under its duty cap".

**Charge and burn**
- EGR enters the manifold volume. The manifold keeps a burned-gas share (first-order mixing), and the cylinders' air is the pumped flow x (1 - share). The air meter sees air only.
- Burn: the cycle model already has the dilution term `1 - 2.06 x^0.77` in `s_lam` (`cycle.rs:364-370`). Expose it as a burn multiplier and multiply it into the `burn` passed to `TorqueMap` (`engine.rs:3126-3128`; axis `TorqueMap::BURN` 0.85 to 2.0).
- A file with `[egr]` needs the burn axis even without cold-burn keys (`defs.rs:2237`).
- Not modelled, to be labelled: the charge heated by EGR, and the exhaust flow lost to it.
- Module-side checks, printed and not tuned to:
  - EXIT's 1:23D8 (charge displaced per EGR share);
  - each module's EGR spark adder against the plant's best-spark shift.

**Keys**
- Engine file `[egr]`, all or none:
  - `feedback` = `"dpfe"` or `"pfe"`;
  - `orifice_area`;
  - `[egr.valve_area]`: duty to m2;
  - `response`;
  - `gas_temp`;
  - `[egr.sensor]`: Pa to V.
- Ledger: `[plant.inputs] egr = [[feedback input signal, regulator output signal]]`. The input is on an ad or ext pin named in `driven_ad`; the output is any output pin. This replaces the hard-wired `signal.evr` lookup for this purpose.
- Ledger edits:
  - ABAR0: add `dpfe` to `driven_ad` and the row `["dpfe","egr_vr"]`;
  - GTAS4 and 7af4e252 (BABY): replace the `follows` row with `["pfe","evr"]`;
  - ATAFF: Decision 8.
- A9L's `evp` stays as it is (Decision 7).

**Files**
- `emulator/src/defs.rs` (`EgrDef`, on the `IntakeDef` pattern);
- `emulator/src/induction.rs` (manifold inflow and burned share; identical when the flow is 0);
- `emulator/src/engine.rs` (`measure` duty read at 2906, `physics` burn, `drive_inputs` sensor counts);
- `emulator/src/cycle.rs` (dilution helper);
- `emulator/src/ledger.rs` (row parser beside 7204-7263);
- the BOB and BOA engine files, the Duratec's if decided, and the three ledgers;
- `emulator/docs/plans/faults.md` §2.3 (the wire-fault levels stay the ledger's).

**Proofs**

| Test | Asserts |
|---|---|
| Unit, `induction.rs` | Series orifice and valve conserve flow; zero EGR is bit-identical |
| `tests/exit_egr.rs` `exit_closes_its_egr_loop` | On d2-egr-drive's conditions: duty word 0x0164 leaves 29491 and settles; measured rate 0x1166 within 2 counts of desired 0x1167; idle zero 0x083E near the sensor's rest, not 32768; no EGR record pending |
| `exit_koer_egr_step_passes` | P1408 not set |
| `tests/exit_complete.rs` wire faults | DPFE open and short still set P1400 / P1401 |
| `tests/boa_selftest.rs` | KOEO and KOER pass with no `follows` row: the PFE word falls more than 100 counts when the valve opens |
| `boa_egr_share_follows_its_table` | On a dyno hold, the module's measured share against its desired share |
| `tests/cycle_calibrated.rs` | Dilution moves best spark earlier |

**Risks**
- The pins hold if the 5.0 and 4.0 files get no `[egr]`.
- `tests/ruth_inputs.rs` `ruth_drive_sets_no_monitor_code` moves if ATAFF is converted.
- The BOA's completeness sweep now reads EGR lookups under real flow.
- Catalogue and `ledger_format` tests for the new row.

---

## Piece 3. A/C request

**Diagnosis**

| | Cause | Evidence |
|---|---|---|
| BOA: request never arrives | The request is `acc` on `hsi:4`. `switches` accepts only `port_in` and `lsi_x` pins, and `switch_on` handles only those. The bench key `koeo_hsi_low = ["acc"]` holds the line low under the engine plant too | `ledger.rs:7250-7254`; `engine.rs:1894-1911`; `ledger.rs:1181`, `engine.rs:3806`; `COMPLETE.md` §6.5; `p6a-trans.notes.md` blocker 1 |
| BOA: no clutch | Its output `wac` (LSO 6) is a cut-out relay in series with the request, not a clutch command. `ac_clutch` ignores the driver's request, so it cannot express that | `engine.rs:2965` |
| EXIT: request arrives, nothing follows | The ledger now has `["ac_demand","ac"]`, but no `ac_clutch` row (HSO 13, engaged low) and no `fans` rows (DCO 4, 5). The pressure switch `fan_switch` (LSI B bit 1) is `held` at 1 because `states` takes only ad or ext pins. Runs p12-ac-load and p13 predate the switch row | `ledger.rs:7204-7216`; `p12.md`, `p13.md` §11 |
| Both: no compressor | Neither Scorpio automatic vehicle file has `[ac]` or `[steering]`; only the manual-car file does. The compressor and head-pressure model already exists and works for RUTH | `engine.rs:2946-2980`, `3185-3194`; `tests/ruth_inputs.rs:189` |

**Fix (generic)**
- `switches` rows accept an `hsi` pin: the plant drives its level (`periph.schedule_hsi_edge`), and a switched pin takes precedence over the rest-low hold.
- `states` rows accept `port_in`, `lsi_x` and `hsi` pins with levels 0 or 1.
- New `ac_cutout = [[output, level when cut]]`, exclusive with `ac_clutch`. Engaged = driver's request and not cut and engine running.
- Add `[ac]` and `[steering]` to `emulator/definitions/vehicles/ford-scorpio-24v-auto-1991.toml` and `-1995.toml`, PLACEHOLDER as the manual-car file labels them.
- Ledger rows:
  - GTAS4 and BABY: `["acc","ac"]`, `ac_cutout [["wac",1]]`;
  - ABAR0: `ac_clutch [["ac_clutch",0]]`, `fans`, `states [["fan_switch","ac_high_pressure",1,0]]`, and drop `fan_switch` from `held`.
- Check first: GTAS4's `wac` note says the bit is also the watchdog toggle. Trace that the plant reads the relay state and not the toggle.
- An analogue pressure transducer input is specified in the roadmap only. No strategy in the corpus reads one (Decision 9).
- Fix the stale comment at `engine.rs:750-753` ("The plant has no compressor").

**Heated windscreen**
- The BOA code counts changes of the A/C line inside a window (`p2-inputs.notes.md`: 0x03C8, [0xC006], [0xC008]).
- What pulses the line on the car is UNKNOWN. It stays a blocker until research R4 finds the car's circuit (Decision 6).

**Files**
- `emulator/src/ledger.rs`, `emulator/src/engine.rs`;
- `emulator/src/routine.rs:1661` (the "no A/C request input" check);
- the two vehicle files, the three ledgers;
- `COMPLETE.md` §6.5 and the `src` texts that say "defined from the code".

**Proofs**

| Test | Asserts |
|---|---|
| `tests/boa_ac.rs` `the_ac_request_reaches_the_boa_modules` | Ree bit 7 follows `ac on` / `ac off`; KOEO with the request on sends 539 |
| `the_boa_cut_out_releases_and_re_engages` | Full throttle sets R98 bit 6 and the clutch drops; it returns after the calibrated times |
| `tests/exit_complete.rs` `exit_engages_its_ac_clutch` | Re8 bit 2, then HSO 13 low, then plant `ac_clutch`; A/C air 0x1184 above 0; idle error within 60 rpm; the fan follows; the pressure switch brings the high fan |
| Self-test | P1464 with the request held 5 s |
| `tests/ruth_inputs.rs` A/C and steering tests | Unchanged |

**Risks**
- The BOA and EXIT completeness sweeps reach the A/C code for the first time: lookups marked "gated" get run evidence.
- `ledger_format` control and state lists.
- UI copy lint for any new status text.

---

## Piece 4. The -7 °C stall

**Diagnosis**
- EXIT commands what its calibration says (`p06.md` §10): 202 ms for the first ten crank PIPs, then 134 ms; ECT, ACT and BP read correctly.
- The rhythm is one pulse a cylinder a cycle. This is my inference: 531 mg x v 0.13 against 0.49 g of air is lambda 0.485, and the run read 0.48. It answers p06's open question unless the measurement says otherwise.
- **The injector change is not a cause.** A 134 ms pulse is 352 mg at 2.629 g/s and 344 mg on the two slopes: 2.4 % less.
- The plant's film law is linear in mass (`engine.rs:1429-1447`, `FuelFilm::at` `defs.rs:1595`). At -7 °C the file gives v 0.13, tau 4.3 s (held in seconds below 1000 rpm) and u about 0.28.
  - Each 344 mg pulse leaves about 300 mg on the wall, and about 10 % of the film returns each 0.48 s cycle.
  - My arithmetic gives lambda 0.49, 0.43, 0.35 over the first three cycles. The run read 0.48, 0.35, 0.32.
  - `mixture_efficiency` (`engine.rs:1490`) is 0.2 at 0.35 and 0 at 0.30.
- EXIT leaves crank only above 275 rpm for 4 PIPs (1:3C1E flat, `p01.md` §5). The starter's free speed is 255 rpm (file line 152), and the plant "catches" at 255 (`engine.rs:2534-2541`). So EXIT keeps the crank pulse until combustion alone holds 275 rpm for 0.27 s. The run peaked at 311 rpm.
- FTE1 commands the same 351 mg at -7 °C on the same starter and the same cold film curves and starts. Its run law takes over about a quarter of a second after the crank fuel (`fte1-cold-start-v4r.md` §2.2).
- So the stall is the film flooding over several crank cycles while the run-up is too slow to end them.

**Physics and sources**
1. **Pulse-mass saturation (leading candidate).** `film-sources.md` §6.2-6.7 already lists it as measured and not in the plant.
   - Qi Ma 2005: the burned mass barely moves with the injected mass. At -20 °C, 585 to 882 mg injected gave 27 to 32 mg burned.
   - His Eq. 2.18: the share used is `1 - (2/pi) atan(m / gamma(T))`, with gamma from 200 mg at 10 °C to 500 mg at -20 °C.
   - With gamma about 370 mg at -7 °C, my arithmetic gives lambda 1.24, 0.90, 0.70, 0.58 over the first four cycles in place of the flood.
   - It cannot go in as written: at 88 °C with gamma 200 mg it would take 12 % off a 40 mg full-throttle pulse.
   - **Research R3b:** read Ma chapters 2 and 5 for the equation's range (tests ran to 45 °C), refit v and tau over his traces with the term in (the §6.3 fits were made without it), and define where it stops acting. The excess goes to a liquid sink that does not burn and does not feed the afterfire model.
2. **Run-up after first fire.** Ma Fig. 2.9: speed passes 1000 rpm within 3 to 8 firing events. Check the torque map's lowest speed cell, the cold burn multiplier (an extrapolation below 20 °C, `cold-combustion-sources.md` Open 1) and the efficiency of EXIT's crank spark there.
3. **Film time constant at cranking speed.** Unsourced (`film-sources.md` §6.5; SAE 950067 is the document).
4. **Battery fall with temperature.** Not modelled (`starter-sources.md` Open); it lowers cranking speed further.

**First step: measurement (R3a)**
- A labelled experiment: EXIT at -7 °C, logged per intake event (injected mass, vapour, film, charge lambda, spark efficiency, torque per gram, friction, starter, rpm).
- The same log for FTE1 on the 4.6 as control.
- It ranks 1 to 3 before anything is built.

**Mechanism and keys**
- Engine-file curve `[plant.fuel_pulse_saturation]` (x degC, y g), optional. Absent or outside its sourced range it changes nothing.
- The same figures go in every engine file, as `[oil]` does, since no engine's own is known.

**Files**
- `emulator/src/defs.rs` (`FuelFilm`), `emulator/src/engine.rs` (`Port::receive`);
- every engine file;
- `emulator/docs/plans/evidence/cold-start/film-sources.md`, `emulator/docs/plans/cold-start-fixes.md`.

**Proofs**

| Test | Asserts |
|---|---|
| `exit_cold_start_routine_passes` | The built-in `routines/cold-start.routine`, unedited, passes for EXIT |
| `exit_leaves_crank_within_the_measured_run_up` | Crank flag Rdd bit 7 clears and rpm passes 1000 within 8 firing events of the first (Ma Fig. 2.9) |
| Unit | A warm pulse is delivered whole; a cold pulse's used share matches Eq. 2.18 |
| Every other strategy's cold-start routine test | Re-run; each move explained against its ROM |

**Risks**
- The pins are warm runs (88 °C) and must hold. That is the design constraint on the term's warm end.
- Cold tests of A9L, VET1, ANY1, T4J1, FTE1 and RUTH move.
- If the sourced terms do not start EXIT, it is reported as a blocker (Decision 5).
- Final proof runs after piece 1: the friction and injector changes move the run-up.

---

## Order of work

**Stage 0: research.** All four run in parallel; none touches the plant.

| Task | Content |
|---|---|
| R1 | EXIT air-charge chain and unmetered air |
| R2 | EGR units and the Ford sensor documents |
| R3 | The cold-start measurement and the Ma refit |
| R4 | BOB TP sensor volts, throttle body, an idle-air datalog, the heated-windscreen circuit |

**Stage 1: builds.**

| Build | Depends on | Notes |
|---|---|---|
| B1: piece 3 (A/C) | Nothing | Starts at once |
| B3a: throttle-area curve mechanism, `tp_wot`, the area curve | R4 for `tp_wot` only | Mechanism can start at once |
| B3b: injectors, unmetered air, friction, VE | R1, Decisions 1 and 2 | One change, landed together |
| B2: piece 2 (EGR) | R2 | Mechanism can be built against unit tests before the file values exist |
| B4: piece 4 | R3; final proof after B3b | |

- All builds touch `engine.rs`, `defs.rs` and `ledger.rs`. Use separate worktrees and merge in the order B1, B3a, B3b, B2, B4.
- Each merge asserts the three pins unchanged.

**Hand-offs**
1. Trace agent, EXIT fuel and air (R1), then B3b's ledger and file texts.
2. Plant builder, intake (B3a, B3b).
3. Research agent (R2 and R3b documents, R4).
4. Plant builder, EGR (B2), with the BOA and EXIT ledger rows.
5. Wiring builder (B1).
6. Cold-start builder (R3a, then B4).

---

## Decisions for the owner

1. **Breathing source.** Keep the VE curve fitted to Ford's torque (peak 1.004), or take EXIT's wide-open row (peak 0.95) and record a 5 to 9 % shortfall against the torque model. I recommend EXIT's row: it is the engine's own module and independent of the plant's torque placeholders. The cost is that the RUTH-on-BOB torque test fails until the torque model is looked at.
2. **Friction.** Is an idle-balance fit of `[friction] a` to EXIT's base idle air acceptable (the Duratec precedent), or does it need an independent source?
3. **Throttle area.** A module-derived area curve as plant truth (INFERENCE, the `isc_flow` precedent): acceptable?
4. **`tp_wot`.** If no sensor figure is found, a value inside the ROM-bounded 938-980 window.
5. **Cold start.** Accept Ma's one-engine equation as the generic term, and accept "blocker, not tuning" if EXIT still stalls with it.
6. **Heated windscreen.** A new driver control only if the car's circuit is found.
7. **A9L's EVP.** Fold into `[egr]` now (moves the A9L pin) or later. I left it out.
8. **RUTH's DPFE.** Convert now with a Duratec `[egr]`, or keep its `follows` row until RUTH's feedback block (R7C bit 4, untraced) is traced.
9. **Analogue A/C pressure transducer.** Defer until a strategy reads one.

### Critical Files for Implementation
- /Users/matthew/Development/Personal/eec-iv/emulator/src/engine.rs
- /Users/matthew/Development/Personal/eec-iv/emulator/src/defs.rs
- /Users/matthew/Development/Personal/eec-iv/emulator/src/ledger.rs
- /Users/matthew/Development/Personal/eec-iv/emulator/src/induction.rs
- /Users/matthew/Development/Personal/eec-iv/emulator/definitions/engines/ford-cosworth-bob-2.9-24v.toml

## Owner's answers (2026-12-01)

1. **Breathing source:** EXIT's own wide-open row (1:2374 row 9). Record the 5-9 % shortfall against the torque model as an open item; the RUTH-on-BOB torque test is re-derived or reported, not widened.
2. **Friction:** fit `[friction] a` to EXIT's base idle air once R1 is in (INFERENCE, the Duratec method); re-derive the VE curve after it.
3. **Throttle area and `tp_wot`:** yes to both: the area curve from EXIT's 1:2374 (INFERENCE), and `tp_wot` inside the 938-980 count window if R4 finds no sensor figure.
4. **Cold start:** Ma's pulse-mass saturation as the generic term, bounded to his measured range; if EXIT still stalls, report a blocker, never tune.
5. Decisions 6-9 not asked: the plan's defaults stand (heated windscreen only if its circuit is found; A9L's EVP left as it is; RUTH's DPFE keeps its `follows` row until its feedback block is traced; no analogue A/C transducer until a strategy reads one).
6. **Friction target, revised after R1** (the owner's answer replaces answer 2's target): fit `[friction] a` so the plant's metered warm idle air lands in the published log's 0.38-0.42 lb/min at about 860 rpm (fordscorpio cleanmaf, INFERENCE that it is a 1995-98 Scorpio 24V; research/08-emulator-notes/egr-and-bob-sensors.md section 5). R1 (`trace/r1-air-charge.md` section 4) shows EXIT's base idle table runs about half above that, so it is not a steady-state target. Fit after the injector slopes and the unmetered air land.
7. **VIS:** fold it into the breathing build. Trace EXIT's VIS first (which state opens the ducts; the 3000-3375 rpm window; any runner-dependent air table, as RUTH's 1:41CA / 1:249A pair). Then an output-only runner row, and a second VE curve for the runners moved, blended by position. Per-state curves come from EXIT's calibration or published figures only; otherwise the split stays UNKNOWN. The VE curve is re-derived once, per state.
8. **VIS as a vacuum system, with a bypass condition** (owner, 2026-12-01): the BOB's VIS is vacuum-operated: the module switches an air solenoid that opens or closes the vacuum feed to the actuator. The plant models that chain generically: module output, solenoid (its normal state and the level that energises it), vacuum supply (manifold vacuum, through a check valve and reservoir where the car has one), actuator (its sense and the vacuum where it starts and finishes its stroke, its travel), then runner position and breathing. A new faults-panel condition holds the solenoid open, so the actuator is fed vacuum regardless of the module. This is how engine conversions often run the VIS. The condition sits with the other plant conditions (`ignition::Faults`, beside `gearbox_unplugged`; UI `controls.rs`), with generic names (runner solenoid held open), never VIS- or BOB-specific ones. A "hose off" condition (no vacuum, actuator at its spring position) follows from the same chain at no extra cost. Every actuator figure comes from R5's sources or is a labelled PLACEHOLDER. Under the bypass, the module's own commands and any runner monitor see what a real car would.
9. **VIS breathing split** (owner, after R5, `trace/r5-vis.md`): EXIT carries no per-state air (FACT), and its wide-open row is the engine under its own VIS schedule. The second state comes from the one published open/closed chart (passionford 2016, robrs2: a BOB on a BOA EEC-IV in a Sierra, three rolling-road runs), as its open/closed torque ratio at each rpm, applied about EXIT's row and its schedule. Label it INFERENCE (one owner's chart, a different module and car, read by eye), and replace it if a better source turns up. R5's sense: energised = vacuum = secondary ducts closed (INFERENCE strong); spring = open. Placeholders: actuator thresholds, travel, check valve.
10. **Cold start, after B4** (owner): B4 (Ma's saturation and the refitted film) stays on its branch. EXIT and FTE1 start with it, but A9L stalls at -7 and -20 °C, because the module's own sync gap is no longer bridged and no source gives the stored-fuel return rate (`evidence/cold-start/stored-fuel-return.md`). Trace A9L's lean after-start mixture at -7 °C first, and merge only when A9L starts or the cause is understood.
11. **EGR valve response** (owner): bounded as the valve area was: the fastest response at which each module's own loop settles at its calibrated cruise points. INFERENCE, a module-derived bound, until a measured figure turns up.
12. **Cold start, after the A9L trace** (owner): B4 stays on branch `worktree-agent-a5f1f3f4a7aea60cc` (f4c8c172). The cause is traced (`exit-cold-stall.md` §6.9): A9L commands lambda about 0.5 with its film compensation off; Ma's term discards about half of its crank fuel, which used to become port film and carry it through the module's own sync gap. Whether a large V8 port really loses that fuel is UNKNOWN (Ma's gamma is from one I-4). It waits for a source: large-port film data near -7 °C, Ma's unprinted -10/-5/0 °C runs, or SAE 950067.

## Build B3b record (2026-12-01)

Runs: `research/05-hardware-io/abar0-definition/trace/b3b-probes/` (`idle`, `vis_sweep`, `vis_held`,
`vis_hose`; run from that folder with `../../../../../emulator/target/release/eec-bench --script X.jsonl`).
Experiments on the engine file (friction and leak values tried, then restored) are labelled as such.

1. **Injectors and unmetered air** (R1). Injector keys 3.761 / 2.557 g/s and 3.47 mg (1:2514, 1:2512,
   1:24B8, unit INFERENCE strong). New generic `[induction] unmetered_air_area` (`Passthrough::a_unmetered`,
   ambient into the manifold past the meter), the BOB's 4.43e-6 m2 from 1:24BA (0.140 lb/min), its path
   UNKNOWN. Warm idle (run `idle`, 120 s, before the friction fit): lambda command 0x1112 = 32596 (0.995),
   adaptive word 0x082E = 256 (1.000), as R1 predicted; but 969 rpm against EXIT's 720 with the valve air
   0x114C = 0.
   - EXIT's table 1:2374 is the charge its load 0x01A4 reads, meter plus 0x0114, so the throttle-area
     curve and the closed-plate leak are its inverted totals less the unmetered area. Row 0 then gives
     the leak 1.32e-5 m2 (0.42 lb/min), where 1:3166 says 0.48: the two EXIT figures agreed only while
     the unmetered air was missing. The leak moved to row 0's figure (see 5).
   - Coordinator's note: `exhaust_backpressure` 30.1 kPa at 0.1512 kg/s from EXIT's 1:3D24
     (INFERENCE); the quadratic is low by up to 2.1 kPa at 30-90 g/s and exact from 121 g/s.
2. **VE from EXIT's row 9.** Less EXIT's unmetered term (0.0354 x 1000 / rpm of load), x 310.93 / 288.15
   from the table's 100 degF to standard air by the plant's density law. The plan's 5-9 % shortfall was
   that reference: converted, the scheduled row is 0.763 0.775 0.782 0.828 0.915 0.874 0.968 1.020 0.953
   0.904, within -4.4 to +2.3 % of the torque fit it replaces. Open: EXIT's own temperature law is
   sqrt(310.93 / T), which would put the curve 3.7 % lower; the plant's charge temperature law.
3. **VIS vacuum chain** (generic): `runner_actuator = "vacuum"`, `runner_solenoid`,
   `runner_vacuum_position`, `runner_vacuum_start` / `_full`, `runner_reservoir_volume`,
   `runner_check_valve`, `runner_actuator_volume` (`defs::VacuumRunner`; `engine::runner_vacuum`). Ledger
   `runner` takes an output-only row (`ledger::RunnerRow`); ABAR0 `runner = [["vis"]]`. Plant conditions
   `Faults::runner_solenoid_held_open` and `runner_vacuum_hose_off` through the session, eec-bench and the
   UI's engine switches. Run `vis_sweep`: closed 2250-3250 and 5250-6000 rpm, open elsewhere, the
   canister at 63 kPa vacuum after the first stroke and 52.6 after the second. `vis_held`: closed at every
   speed (74 kPa). `vis_hose`: open at every speed.
4. **Breathing per runner state**: `[induction.volumetric_efficiency_curve_moved]`, blended linearly by
   the runners' position. The BOB's split: EXIT's row where its schedule puts that state, the other by
   S-PF-VIS's open / closed torque ratio (INFERENCE). Below 2500 rpm the split is UNKNOWN (the chart's
   first ratio held). Torque on the dyno against Ford's curve: 4500 rpm 280.5 N m; 5250-6000 rpm
   225-228 N m (Ford 247-241.5): the shortfall is open (EXIT's 6000 rpm column, its rich 0.73 lambda
   there, and the tripled back-pressure).
5. **Friction**: with the leak at 1.52e-5 m2 the plate alone metered 0.469 lb/min at the plant's 37 degC
   intake air, above the log's whole band, so no friction could fit (experiments: 0.70 / 0.90 / 1.10 bar
   gave 912 / 880 / 842 rpm on 0.469). With the leak at row 0's 1.32e-5 m2: 0.50 / 0.70 / 0.90 bar gave
   894 / 858 / 822 rpm on 0.407 lb/min. `a` = 0.70 bar (INFERENCE). The VE conversion does not depend on
   friction.
6. **Blocker**: `exit_trims_its_idle_air_inside_its_range` (ignored): EXIT asks 720 rpm and the plate and
   unmetered air alone idle the engine at 858 rpm with EXIT's spark held to 5.5 degrees, valve air 0.
7. **Blocker**: `exit_infers_standard_pressure_on_a_drive` (still ignored; runs `bp_drive`, `bp_drive15`):
   at 235 counts and 2068-2105 rpm EXIT's load 0x01A4 stands 5.9-7.8 % over its model 0x024C (was about
   10 %), 0x0257 at 31.25-31.875 inHg. The valve is not the excess; the throttle curve's choked-cell
   means sit 3.4-4.5 % over EXIT's unchoked cells at 2000 rpm and the plant's area-linear interpolation
   adds a few %. More travel points have no physical source (the other rpm columns repeat each row's
   travel); the plate's area against its angle, or the plant's part-load breathing, would settle it.
8. **RUTH on BOB** (`plant_files.rs`): RUTH's `imrc` output energises the BOB's VIS solenoid, so with
   the switch it closes the ducts from about 3275 rpm (EXIT closes them at 2000-3400 and 5025-6100);
   without it its fault path drops the command and they rest open. The torque expectation is
   re-derived: where the ducts rest open, Ford x the state's efficiency over the replaced fit, less
   the friction's 4.67 N m; with them closed (above 3500 rpm, switched; owner, 2026-12-01) the
   plant's own closed-cycle model at the run's air, best-torque spark and best mixture, less the
   running loss it charged: 247.1 / 240.0 / 232.3 / 219.7 / 232.2 N m at 3500 / 4000 / 4300 / 5000 /
   6000 rpm (scaling Ford gave 246.2 / 244.0 / 238.4 / 225.0 / 232.1). RUTH makes 0.975 / 0.985 /
   0.986 / 0.985 / 0.978 of it: the bands unchanged (0.965 above 3500 rpm). Whether the swaps wired
   RUTH's output straight to the solenoid is UNKNOWN.
9. **Owner's answers (2026-12-01)**: the leak 1.32e-5 m2 accepted (INFERENCE); open item: 1:3166 stands
   14 % over it. No idle measurement exists: `exit_trims_its_idle_air_inside_its_range` stays a blocker.
13. **Cold start, the two-part change** (owner, after `evidence/cold-start/module-film-models.md`): build one generic plant step, landed together. (1) A cold loss on all fuel reaching the cylinder (the direct share as well as the film's outflow), fuel that neither burns nor returns as film, sized from Ma 2005 and Darnton and cross-checked against each module's commanded lambda; the held B4 saturation mechanism may carry it. (2) Each engine's cold port film from its own module's model where the trace supports it (the 5.0 from A9L, the Duratec from RUTH); EXIT's cold cells look extrapolated and are not a basis for the BOB. Proof: A9L, EXIT, RUTH and FTE1 start from -7 and -20 °C soaks, RUTH's cold tip-in lambda follows its command, warm runs bit-identical.
14. **Build B5 record (2026-12-01)**: answer 13 built (`evidence/cold-start/module-film-models.md` §6). The cold loss is the B4 saturation moved onto the charge (`fuel_pulse_saturation_on = "charge"`: the cylinder burns U(c) of what reaches it), γ refitted to Ma's traces with each module film in (51-67 mg at −25 to −15 °C for both films); the 5.0 and the Duratec take v and τ below 30 °C from A9L and RUTH; u 0 below 16 °C in those two files; every other file unchanged. EXIT, RUTH and FTE1 start from −7 and −20 °C. Blockers: A9L still stalls at −20, −7 and 0 °C (mixture now λ 0.8-1.0; the post-flare speed loss at best mixture and the module's sequential-sync gap, which no film of the module's size bridges); RUTH's cold tip-in is back within 10 % at 1.12 s against the 1 s band (one v(T) cannot carry the module's load-dependent film).
