<!-- Research notes for the emissions-cycles plan (emulator/docs/plans/emissions-cycles.md), retrieved 2026-11-25, copied as written. Paths under <research scratch> were a session scratch folder and are not in the repository: the data they describe is in emulator/definitions/cycles/. Line numbers in code citations are at 93659eb. -->

# Emissions-test cycles as routines: code survey (branch edis-e4)

Read-only survey of `/Users/matthew/Development/Personal/EEC-IV-Stuff/.claude/worktrees/edis-e4/emulator`.
Line numbers are for edis-e4 HEAD `93659eb`. Function names are the stable reference, because the build
lands after edis-e4 and main's explicit-state work are both merged (§9). No cargo was run.

Labels:
- **FACT**: a file and line read here, a source quoted with its URL, or arithmetic on downloaded data
  (the scripts are in `<research scratch>/tools/`).
- **INFERENCE**: reasoned, with the reason given.
- **UNKNOWN**: not established here.

Design statements are proposals and carry no label.

---

## 0. Summary

- **This is more than a couple of `.routine` files.** The routine language can ramp throttle and brake,
  change gear, wait and check. It has no speed-trace follower, no emissions model, no record of results
  beyond pass/fail log lines, and no plot in the Routines tab. The plant has no automatic gearbox and
  ignores the vehicle definition files: every strategy drives a 1550 kg Mustang with a T5.
- **What already works for a cycle.**
  - Emulated time on a fixed 20 ms routine poll.
  - A torque-balance vehicle with gears, brake, drag and rolling resistance, and a driver's clutch that
    slips on take-off.
  - Cold start and soak: `engine-temp`, `ambient`, `stop`, `wait`, `start`.
  - Fuel measured from the module's own injector pulses, λ per bank, and thermactor air.
  - A headless runner: `eec-bench {"cmd":"routine"}` into `Session::routine`, and `BenchHost::run` for
    tests.
- **Smallest useful slice:**
  1. Speed traces as data.
  2. One new `cycle` step whose driver runs at the routine poll.
  3. Running totals integrated in the plant every 1 ms (distance, fuel, CO2 from fuel carbon).
  4. Per-phase results on the `RoutineRun`.
  5. A Trace/Results view in the Routines tab.

  HC, CO and NOx need a new engine-out and catalyst model. Every number from it would be INFERENCE, so
  it is a second slice with an owner decision on how pass/fail is shown (§6).
- **The UK in-service test is not a drive cycle.** FACT, DVSA MOT manual 8.2.1.2: it is a no-load fast
  idle and idle test of CO %, HC ppm and λ, each held for at least 5 s. It needs a second result type
  (concentrations, not g/km) and no trace driver (§5.4).

---

## 1. The routine language (`src/routine.rs`)

### 1.1 What exists (FACT)

- **Module doc** (lines 1-54) lists every step and signal.
- **`BUILTIN`** (67-81): 13 built-ins, each embedded with `include_str!("../routines/*.routine")`.
  New cycle routines are added here, and the UI library picks them up (`ui/src/routines.rs`,
  `Library::load`).
- **Limits:**
  - `START_TIMEOUT_S` 10 (84) and `STOP_TIMEOUT_S` 10 (86).
  - `DEFAULT_UNTIL_TIMEOUT_S` 60 (88).
  - `MAX_STEPS` 100 000 after `repeat` expansion (92). A 1 Hz trace written as one step per second would
    fit (FTP is 1875 rows, §8), but a `cycle` step is the right form.
- **`Signal`** (95-127, names table 130-162): `rpm`, `ecu-rpm`, `mph`, `ect`, `ect-f`, `ecu-ect-f`,
  `act`, `throttle`, `airflow`, `lambda`, `lambse`, `spark`, `isc`, `torque`, `vbat`, flags, `phase`,
  `atmr1`.
  - Speed is mph only; there is no `kph`.
  - There is no target speed, distance, fuel, error or emissions signal.
  - `module_only()` (173) and `is_flag()` (177) classify signals.
- **`Cmp`** (186-197): `< <= > >= ==`, `A..B`, flag and phase comparisons.
  - `Cmp::test` (210) is instantaneous. There is no "held for S seconds" form, which the MOT's "for at
    least 5 seconds" rule needs (§5.4).
- **`Ramp`** (242-246): `Throttle`, `Brake`, `Rpm`.
- **`Action`** (249-280): `Start`, `Stop`, `Set{what,to,over}`, `Gear(0-5)`, `Hold`, `Rollers`, `Ambient`,
  `EngineTemp`, `Warmup`, `Sti`, `KeyCycle`, `Key`, `KeyStart`, `Ignition`, `SparkOut`, `Coil`, `Wait`,
  `WaitUntil`, `Expect`, `ExpectCodes`, `ExpectPass`, `ExpectPhases`, `Log`.
- **Parser:** `parse` (397-572), one line per step, `#` comments, nested `repeat N ... end`.
  - Control values are checked against `engine::Control` ranges through `control_value` (330).
  - `gear` accepts `N|n|neutral|0` or `1..=5` (457-464).
- **`RoutineHost` trait** (575-607): `now_s`, `engine`, `readings`, `set_sti`, `key_cycle`, `codes`,
  `set_key` (default Err), `phase` and `phase_history` (default None/empty), and `poll_slack_s`
  (default 0; edis-e4 only).
- **Four implementors:**
  - `BenchHost` (routine.rs 1256).
  - `Session` (session.rs 3199).
  - UI `Machine` (ui/src/machine.rs 1761).
  - `StubHost` in `ui/src/copy_lint.rs` (311-375).

  A new trait method needs a default or four impls.
- **Log and results:**
  - `LogKind {Step, Info, Pass, Fail}` (610).
  - `LogEntry {t, line, kind, text}` (618).
  - `RunStatus {Running, Finished, Aborted(String)}` (627).
  - `RoutineRun {routine, next, status, log, passed, failed, t0, pending, current_line, sti_held,
    starter_held, warmup_was, faults_was, ignition_was}` (649-671).
  - That is the whole result record: log lines and two counters. No samples and no structured results.
  - `push` (702) increments `passed` and `failed` from `Pass` and `Fail` entries.
  - `end` (724-747) puts back STI, START, warm-up, faults and ignition. Throttle, gear and brake stay as
    they are ("like a driver taking their hands off").
- **The waiting state machine:** `Pending {None, Until, Condition{signal,cmp,deadline,abort_on_timeout},
  Ramp{what,from,to,t0,t1}}` (636-641).
  - `poll` (751-821) advances the pending step: a `Ramp` is re-evaluated at each poll through
    `set_control` (772-778), then the following steps start until one waits.
  - This is the place for a `Pending::Cycle` (§4.1). The explicit-state plan names `RunStatus` and
    `Pending` as already explicit, its model.
- **`start_step`** (824-1049) carries one arm per action, including the engine-mode writes for
  start and stop (836-853).
- **`value`** (1119-1170) reads signals from the host's phase, the module's readings (`A9lReadings`)
  and the plant (`e.state`, `e.ctl`, `e.out`).
- **`needs_engine`** (1082-1088) gates routines that need the Engine vehicle.

### 1.2 Fixed-grid polling (FACT)

- **UI:** `ROUTINE_POLL_STATES = STATES_PER_SECOND / 50` (20 ms, machine.rs 378) and `RoutineClock`
  (393-423).
  - Runs are cut at grid points, and the routine is told the grid time through `Machine::routine_now`
    (554, used by `now_s` at 1763).
  - `ROUTINE_POLL_SLACK_S` is 1e-9.
  - These are edis-e4 only; origin/main has no `RoutineClock` (`git show origin/main:` grep found none).
- **`BenchHost::run`** (1206-1218) polls, then `run_seconds(0.02)`, until `max_s`.
- **`Session::routine`** (session.rs 2376-2431) polls, then `advance_seconds(ROUTINE_POLL_S)`
  (`ROUTINE_POLL_S` 0.02, line 779; the call at 2397).
- INFERENCE: all three hosts poll every 20 ms of emulated time. A driver at the poll runs at 50 Hz,
  which is ample for a 1 Hz trace (§8).

### 1.3 Headless entry points (FACT)

- **`eec-bench`** (`bench/src/lib.rs`): command spec `routine` (240-248), parsed at 724-731 into
  `Command::Routine { source: RoutineSource::Text|Builtin, max_seconds }`.
  - It reaches `Session::routine`, which returns JSON `{name, status, reason, passed, failed, seconds,
    log[{t,line,kind,text}]}` (2403-2430).
  - `max_seconds` defaults to `DEFAULT_ROUTINE_SECONDS` 1200 (session.rs 758). It is capped at
    `MAX_RUN_SECONDS` 3600 (750, check at 2390).
- **`BenchHost::run(routine, max_s)`** (routine.rs 1206) is used by the tests.
- **`eec-run` has no routine option.** The `BenchHost` doc (routine.rs 1172) says "for tests and
  `eec-run --routine`", but `src/bin/eec-run.rs` has no `--routine` flag (its options are listed at
  lines 3-39 and parsed at 75-118). The doc is stale on edis-e4.
- **Speed:** INFERENCE from the dyno plan's quote of the bench README ("about 20× real time"): a 2474 s
  FTP with its soak is about 2 min of wall time headless.

### 1.4 Copy lint and text rules on built-ins (FACT)

- **`ui/src/copy_lint.rs` `routine_strings`** (384-415) runs every built-in against `StubHost`.
  - The stub uses a fake clock in 0.25 s steps up to 5000 s, and an engine that is never stepped (speed
    stays 0, and Crank becomes Run at once).
  - The test runs with every repository engine and with none, and also cancels each built-in.
  - Every distinct log line and abort reason is linted (`routine_strings_cover_the_built_ins`, 668).
- **Consequences for a `cycle` step:**
  - On the stub it must end by itself (trace end, at most 5000 s).
  - It must log a bounded number of distinct lines: phase boundaries and results, not one per second
    or per violation.
- **`ui/src/routines.rs`** test `builtin_descriptions_follow_the_text_rules`:
  - exactly one `about` line, at most 100 chars, no trailing period;
  - none of the words `about`, `A9L`, `GUFB`, `TFI`, `EDIS`, `bench`.

---

## 2. The plant's vehicle model (`src/engine.rs`)

### 2.1 Constants (FACT)

- **`EngineConfig`** (299-389) has `gears: [f64; 5]`, `final_drive`, `wheel_radius_m`, `mass_kg`, `cda`,
  `crr` (382-388), and `vss_mph_per_hz` (335).
- **`EngineConfig::for_ledger`** (501-547) fills them with generic values for "a 1989-93 Mustang 5.0":
  - gears `[2.95, 1.94, 1.34, 1.00, 0.63]`;
  - final drive 2.73, wheel radius 0.316 m, mass 1550 kg;
  - CdA 0.72 m², Crr 0.012;
  - `max_rpm` 6400, `stall_rpm` 400, `inertia` 0.25.
- The engine part comes from `EngineConstants::for_ledger`; the vehicle part does not depend on the
  ledger. So every strategy's plant is this Mustang.

### 2.2 Controls and state (FACT)

- **`EngineControls`** (620-651), the user's side:
  - `throttle` 0-1, `brake` 0-1, `gear` 0-5;
  - `hold_rpm` and `rpm` (dyno), `mph` (rollers, only with hold);
  - `ambient_c`, `warmup_rate`;
  - `mode` (moves to `EngineState` on main, §9).
- **There is no clutch control.**
- **`Control` ranges** (565-618): throttle and brake 0-100 %, rpm 0-10 000, mph 0-200, ambient -40 to
  60 °C, temperature -40 to 130 °C.
- **`EngineState`** (676-718): `rpm`, `ect_c`, `act_c`, `map_ratio`, `airflow_kgh`, `cyl_air_kgh`,
  `lambda` and `lambda_exh` per bank, `ego_v`, `fuel_gps`, `ego_hot_s`, `mph`, `torque_nm`, `clutch`,
  `stalled`, `vbat`, `thermostat`.
- **`EngineOutputs`** (722-743): `spark_adv`, `spark_landed`, `inj_pw_ms`, `inj_pulses`,
  `inj_open_states` (per step), `isc_duty`, `evr_duty`.
- Private: `speed_ms` and `am_on` (thermactor air: AM1 and AM2 both on, set in `measure` 1365-1368).

### 2.3 Step order and vehicle physics (FACT)

`step` (1140-1150) runs every `STEP_STATES` (1 ms, line 48) in this order: `select_ignition`, `measure`,
`run_mode`, `schedule_crank`, `physics`, `drive_inputs`.

`physics` (1383-1575):
- **Free running:** `free = mode != Crank && !hold_rpm` (1498).
- **Ratio:** `gears[gear-1] * final_drive`; neutral is 0 (1500-1501).
- **Driver's clutch** (1502-1509):
  - 0 in neutral or when not free.
  - Otherwise `rate = -2/s if rpm < 900 && slip > 20 rad/s else +1/s`.
  - Clutch torque is `30·(w_e − w_wheel)` clamped to ±600·clutch N·m (1511).
  - The clutch is not reset on a gear change between two non-zero gears. INFERENCE: a direct 1→2 change
    at speed keeps it locked and syncs RPM through the 600 N·m clamp. Going through N drops it to 0 and
    re-engages at 1/s, so it takes 1 s to lock fully.
- **Vehicle** (1525-1539):
  - `drive = t_clutch·ratio·0.92/r`, a literal 0.92 driveline efficiency.
  - `resist = 0.5·1.2·CdA·v² + (if moving: crr·m·g + brake·m·g·0.9)`, where `moving` is v > 0.05 m/s.
  - At rest with `drive <= 0` the speed is held at 0.
  - There is no road grade.
  - Full brake is 0.9 g, and the brake acts only while moving.
- **Hold (dyno/rollers)** (1537-1539): `mph = ctl.mph`, and the RPM is held in `run_mode` (1183-1190)
  with a 3000 RPM/s slew.
- **NDS** (`drive_inputs` 1595-1597): in gear when `gear > 0 && (hold_rpm || clutch > 0.5)`.
- **VSS** (1605-1610): a square wave at `mph / vss_mph_per_hz`.
- **Coolant and intake air** (1545-1560; `heat_out` at 1552): runs with `tdt = dt·warmup_rate`. The engine cools towards
  ambient when stopped, so the engine side of an FTP soak is modelled by `wait` with the engine off
  (INFERENCE from the `heat_out` term, which runs whatever the mode). For the module side, see §4.1
  "Soak".
- **INFERENCE, a hazard for a trace driver:** in gear at rest with the brake on and idle above 900 rpm
  (a cold fast idle), the clutch rule ramps engagement at +1/s. The clutch then drags the engine and
  pushes the car until `moving`, where the brake bites. The engine is loaded at what should be a
  neutral or clutch-down idle.
  - The existing routines avoid this by selecting N before stopping (`routines/city-drive.routine`:
    `throttle 0`, `gear N`, `brake 50`).
  - A cycle driver should do the same: N, which zeroes the clutch, at every stop. Not run, since cargo
    is not used here.

### 2.4 Quantities available for emissions (FACT)

- **Fuel** (`measure`, 1253-1369):
  - Grams per engine cycle per bank (`fuel_step`), from each injector's latest pulse less dead time,
    through the module's own two-slope model (`injector_grams`, 393).
  - Top-ups are added (1316-1331). Bank-fire profiles average every pulse (`PulseLog::cycle_grams`).
  - An injector silent for 1.5 cycles counts as zero (fuel cut).
  - `physics` turns this into `fuel_gps` (1424-1430).
  - **There is no cumulative fuel counter.** `inj_open_states` is per step, and `PulseLog.ended` keeps
    only the last `PULSES_KEPT` = 32 pulses (45).
- **λ** per bank in the cylinder (`lambda`) and at the sensor (`lambda_exh`, with the 0.35 thermactor
  air fraction when `am_on`).
- **Cold fuel loss:** `cold_fuel_loss` 0.3 at -7 °C, falling to 0 at 80 °C (`EngineConfig` 364-371; fields at 369-371).
  It is documented as fuel that "does not burn (wets the port and cylinder walls, or leaves as unburned
  hydrocarbons)". It is the one existing term that maps onto HC, and it is an INFERENCE constant.
- **Misfire:** the share of cylinders fired in the last 1.5 cycles (`f_spark`, 1476-1490). Also spark
  advance against an MBT guess (1475), `map_ratio`, `cyl_air_kgh`, `ect_c`, `ego_hot_s`.
- **EGR:** `evr_duty` is measured (1363) but only moves the EVP sensor (1603). It has no effect on
  combustion.
- **What is absent:** no exhaust temperature, catalyst, NOx, CO or HC anywhere in `src/` or `ui/src/`
  (grep, FACT). Engine-physics EP4 plans "EGT to the EGO and catalyst"
  (docs/plans/engine-physics.md §10); it is not built.

### 2.5 Vehicle files (FACT)

- **Parsing:** `definitions/vehicles/*.toml` (schema `vehicle/1`) parse into `defs::VehicleDef`
  (defs.rs 1145-1199), with `gears: Vec<f64>`, `final_drive`, `driveline_efficiency`, `wheel_radius_m`,
  `mass_kg`, `cda_m2`, `crr`. The required fields are listed at 1159-1160.
- **No transmission field:** nothing says automatic or manual, and there is no shift schedule or
  converter data.
- **The plant never reads them.**
  - `VehicleDef` is consumed only inside `defs.rs` (`Build`, 1380-1392; `DefSet::build`).
  - `EngineConfig::for_ledger` uses its own constants.
  - Two of the files say so in their headers: "The engine plant does not read vehicle files: its vehicle
    values are its own stand-ins."
- **Only the Mustang file is complete:**
  - `mustang-50-t5-1989.toml` loads; its values are today's `EngineConfig` tail.
  - `ford-explorer-40-auto-1994.toml` (VET1) is refused for `driveline.final_drive` and `body.cda`
    (UNKNOWN in the file; test `the_explorer_vehicle_lacks_only_its_unsourced_fields`,
    tests/defs_files.rs 114-123). Its A4LD ratios are `[2.474, 1.474, 1.0, 0.75]`, it has 4 gears, and
    the mass is 1838 kg.
  - `ford-thunderbird-sc-manual-1994.toml` (T4J1) is refused for gears, final drive, radius, mass and
    CdA (test at 150-157).
  - So wiring vehicle files into the plant (engine-physics EP1) would today change only the Mustang,
    and to identical values.
- **Automatic transmission data in the strategy (FACT, VET1 ledger,
  `research/09-calibrations/50a1cbf8/ledger.toml`):**
  - `transmission = "automatic"` (60).
  - Outputs `ss34 = { pin = "lso:1", display = "SS 3-4" }` (3709) and `tcc = { pin = "dco:4" }` (3718),
    both in `occ_outputs` (3777), and `scalar.trans_type` (2929).
  - The Explorer vehicle file says: "The ROM decides only that the gearbox is automatic (trans type
    [0xCA0B] = 4, a 3-4 shift solenoid and a converter clutch)".
  - INFERENCE: for an A4LD the 3-4 shift and the converter clutch are ROM-decided and can be read from
    those pins (as `am_on` reads AM1 and AM2 through `Pin::output_on`). The 1-2 and 2-3 shifts and the
    converter's characteristic are hydraulic and hardware facts; that data is UNKNOWN here.
  - Other ledgers name automatics with no plant data: 46736244 (F-150, E4OD), d444a58c (Mustang GT
    automatic). Manuals: GUFB (A9L, 5-speed), GHAJ0 (Escort Cosworth).

### 2.6 Dyno and rollers (FACT)

- `hold N` / `hold off` and `rollers MPH` exist (`Action::Hold`, `Action::Rollers`, start_step 876-893).
- Hold is kinematic: RPM is forced, and the torque is computed but does not move the RPM. Under hold,
  `mph = ctl.mph` whatever the gear. The dyno plan (§2 table) notes that a held "chassis" run feeds the
  ECU an RPM/VSS ratio unrelated to the gear.
- **The dyno plan is planned and not built** (docs/plans/dyno.md status line; no `src/dyno.rs`). Its
  chassis rig (D4) waits for EP1.
- **INFERENCE: a cycle should not use hold.** An emissions chassis dyno absorbs road load while the
  engine drives freely, which is what the free-running road model already does, with the plant's
  `mass_kg` as the equivalent inertia and CdA/Crr as the road-load curve. The regulatory road-load
  setting method is UNKNOWN here.

---

## 3. UI (`emulator/ui`)

### 3.1 Routines tab (FACT)

- **`ui/src/panels/routines.rs` `render_routines`** (17-33) has three columns:
  - the library list (`render_routine_list`, 35);
  - the text editor (`render_routine_editor`, 114), which parses on every draw;
  - the log column (`render_routine_log`, 195-233), a fixed 420 px wide, with a header row (name,
    passed, failed, Step i/n or Finished or Aborted) over a `uniform_list` of log rows.
- **App state** (ui/src/app.rs):
  - `routine: Option<RoutineRun>`, kept until the next run (400-401), `routine_clock` (404),
    `routine_gen` (406).
  - `start_routine` (1014-1028; it starts the run if paused, `if !self.running`, line 1024).
  - `poll_routine` (1045-1066), `report_routine_end` and the toast (`routine_toast`, 288).
- **Driven controls:** while a routine drives the engine, the Engine panel's sliders, gear and dyno
  become indicators marked `Driven by Routine` (ui/src/controls.rs `Driver::Routine` 38/47, 312-333).
  The user's values come back when it ends (`UserEngine`/`held.track`, controls.rs 126-136;
  app.rs `track_held`).
  - This already satisfies the owner's driven-signal rule for throttle, brake and gear during a cycle.
- **Gate:** `Machine::routine_run_gate` (machine.rs 1039). The capability gate is `Control::RoutineRunEngine`,
  with the tooltip "No engine profile for this strategy" (ui/src/gates.rs 18, 56, 223).
- **Plot primitives:**
  - The only line plot is the Instruments curve plot: `render_curve` (instruments.rs 1234), drawn on
    `canvas` with `PathBuilder` (1297-1311), with axes from `nice_ticks` (1127).
  - `gauge.rs` and `key_switch.rs` also draw on canvas.
  - The UI has no plot dependency.
  - The dyno plan's D3 plans to factor `render_curve` into a shared multi-series plot (dyno.md §6
    "Plot primitive"); not done.
- **Units:** View > Units is `Imperial` (mph, °F), `Metric` (km/h) or `Uk` (mph, °C) (ui/src/units.rs
  9-17).
- **Run speed:** `Speed {X1, X10, Max}` (ui/src/run_loop.rs 20-44).
  - INFERENCE, arithmetic: at 10x a 1874 s FTP takes about 3 min 7 s of wall time.
  - At Max it depends on the frame budget. UNKNOWN; the explicit-state notes saw about half real time
    under a Linux container harness.

### 3.2 Screenshot harness (FACT)

- **`ui/src/shots.rs`** (feature `shots`, macOS-only platform crate; the Cargo.toml feature is at
  ui/Cargo.toml 12).
  - Shots are numbered (edis-e4 reaches 95: `EEC_SHOTS_T4J1_ROM` shots 94-95).
  - Run with `EEC_ROUTINES_DIR=… EEC_UI_SETTINGS=… EEC_SHOTS_ROM=… cargo test --release -p eec-ui
    --features shots shots -- --ignored --nocapture` (doc 9-11). The env vars are listed at 13-31.
- **Routines shots:**
  - 14 `14-tab-routines` (510-511), with keyboard navigation checks.
  - 15 `15-routine-running`, running "Cold start and warm-up" (525-527).
  - 25 `25-engine-during-routine` (546).
  - A short routine is run to its end ("Stall and restart", about 15 s emulated at 10x, 575).
  - Helpers: `routine_index` (414) and `run_routine` (418-423), which select by name and click Run.
- **Time:** the harness drives simulated wall time (`EecApp::run_for`, app.rs 1402-1412). A full cycle
  costs real CPU time for every emulated second.
  - New shots should run a short trace, or cancel a long one partway for the "running" view.
  - The "results" view needs a whole run. A short cycle (§8: ECE 195 s) or the MOT idle routine
    (about 60 s) keeps it cheap.
- **Retakes:** the same harness gives both themes (Modern and Retro) and three unit systems
  (`EEC_SHOTS_UNITS`).

---

## 4. Additions, smallest set

### 4.1 (a) Speed-trace driver

**Data (new `src/cycle_trace.rs`, or `src/drive.rs`; pure, Clone)**
- `Trace { name, unit: Mph|Kph, dt_s, speed: Vec<f32>, phases: Vec<Phase { name, from_s, to_s }>,
  tolerance: Tolerance, shifts: Option<Vec<(t_s, gear)>> }`.
- Embedded like `BUILTIN`, with `include_str!` of `cycles/*.txt` in the EPA DDS two-column format,
  which needs a small parser.
- FACT: the EPA files are two numeric columns at 1 s after a two-line header (§8).
- **Phases:** an FTP's bag boundaries, or ECE/EUDC parts, either in a small header the parser accepts or
  in the routine text. The phase times are not established here (UNKNOWN).

**Routine language**
- One new step: `cycle NAME [phase NAME FROM..TO ...] [shift manual|auto] [standard ID]`.
  - It waits until the trace ends, like `wait`, using a new `Pending::Cycle { t0, idx, pi_state,
    violations, ... }`.
  - The driver runs in `poll` (751), in the same place as `Pending::Ramp` (772-778), and writes
    `ctl.throttle`, `ctl.brake` and `ctl.gear` through `set_control` (1108) and the `Gear` arm (870).
- **Soak and cold start: no new language, but use the key.** Two idioms exist (FACT):
  - `routines/hot-restart.routine` uses `stop`, `wait 60`, `start`. The module stays powered through
    the soak, so the ROM never runs its power-up path again (KAM read, prime, after-start timers).
  - `routines/cold-start-key.routine` uses `key off`, `wait 2`, `key on`, `wait 2`, `key start`.
    This needs a key-cycle profile (`Routine::uses_key_cycle`, routine.rs 1065; refused without one by
    `set_key`, routine.rs 1300-1304).
  - Cycle routines should soak and cold-start by key (`key off`, `wait 600`, `key on`, `key start`)
    where the strategy has a key-cycle profile. They should fall back to `stop`/`start` only where it
    has none. INFERENCE: a test soak is engine-off with the key out; which ROM behaviour differs after a
    power cycle is ROM-decided and can be run (cold-start-key versus cold-start).
  - FACT, EPA page below: the FTP is "the UDDS followed by a 10-minute soak and then a repeat of the
    first 505 seconds of the UDDS".
- **New signals:**
  - `kph`, `target` (target speed in the trace's unit), `speed-error`.
  - `distance`, `fuel` (g, from the totals in §4.2).
  - `violations` (count) and `cycle-done` (flag).

**Controller**
- **Speed-trace following:** the target comes from the trace, linearly interpolated between the 1 s
  points. That is a design choice; the source says only that schedules "are defined by a smooth fit
  of a specified speed vs. time sequence" (FACT, 40 CFR 1066.425(a), verbatim in the raw page).
  - A look-ahead of about 0.5-1 s, then PI on the speed error.
  - A feed-forward term from the required force `m·a_target + 0.5·1.2·CdA·v² + Crr·m·g`, using the
    plant constants already in `EngineConfig`.
  - INFERENCE: the throttle-to-torque map is very non-linear (inlet area `0.01 + 0.10·valve +
    2.0·throttle^1.5`, physics 1401), so the PI gain wants scheduling by gear and speed, or a
    feed-forward in throttle units fitted once per engine.
  - Brake when the required force is below the closed-throttle engine braking. Use the brake only when
    throttle is 0, never both.
- **Manual gears:** a per-cycle shift table (time → gear) when the regulation gives one, else speed
  bands.
  - Go through N for each shift: the clutch drops to 0 and re-engages at 1/s.
  - N at every stop (§2.3 hazard).
  - Gear 1 on launch, with the existing slipping clutch as the launch clutch.
  - INFERENCE: the existing clutch rule is already "clutch on launch". The 1/s re-engage may be too slow
    for a 1 s shift, so a driver-set clutch rate or a `clutch` control is the smallest plant addition
    if traces show violations at shifts.
  - Which regulations fix the gear per cycle (the old ECE/EU schedules) and which compute it per vehicle
    is UNKNOWN here. If a covered regulation computes manual shift points per vehicle, the data it
    needs (rated power and speed, a full-load curve) is not in `EngineConstants`.
- **Automatic:** there is no automatic gearbox in the plant (§2.5). The smallest honest option:
  - a speed-and-throttle shift schedule chosen by the driver from the gear count;
  - the clutch held locked above launch, standing in for a converter.

  The faithful option is a converter model, a hydraulic 1-2 and 2-3 schedule as vehicle data, and the
  ROM's own 3-4 (`ss34`, lso:1) and TCC (dco:4) read from the VET1 ledger's pins. That is a slice of its
  own and needs gear vectors longer or shorter than 5 (`gears: [f64; 5]`, Gear 1..=5 in the parser,
  `gear.min(5)` in physics 1500).
  - **NDS at idle.** A driver that selects N at stops makes the strategy's NDS input read neutral
    (`drive_inputs` 1596). INFERENCE: an automatic idles in Drive, and the ROM's idle control (ISC
    target, spark, fuel) is ROM-decided per NDS. So the approximate automatic gives neutral-idle
    emissions at every stop. The faithful option needs NDS "in gear" at rest through a slipping
    converter.
- **Trace violations:** count against `Tolerance { above, below, window_s, max_excursion_s }`.
  - FACT for the US (40 CFR 1066.425(b), via https://www.law.cornell.edu/cfr/text/40/1066.425; eCFR's
    own page redirected to a block page):
    - "The upper limit is 2.0 mi/hr higher than the highest point on the trace within 1.0 s of the given
      point in time" ((b)(1)); "The lower limit is 2.0 mi/hr lower than the lowest point on the trace
      within 1.0 s of the given time" ((b)(2)).
    - "Speed variations greater than the specified limits are acceptable for up to 2.0 seconds on any
      occasion" ((b)(4)(i)), when "clearly documented, including the time and speed values and the
      reason for the deviation"; "Speed variations (such as may occur during gear changes or braking
      spikes) may occur as follows" ((b)(4)). So `max_excursion_s` is inclusive (≤ 2.0 s).
    - All quoted strings were checked verbatim in the raw page saved at
      `dl/code-cfr1066/lii-1066-425.html`, with `tools/find_quotes.py`.
    - A vehicle that cannot maintain the required acceleration does not count that as outside the
      limits ((b)(4)(ii)).
    - Otherwise "Void the test" ((b)(4)).
  - UNKNOWN here: the EU/UNECE (R83, R154/GTR 15) and ADR tolerances, and the California ones (whether
    California differs from the federal FTP trace and tolerance, or only in limits, is not established
    here; the EPA page also lists LA-92 schedules). Store them as data per standard.
- **Placement, an owner decision.**
  - **At the routine poll (recommended for the first slice):**
    - no `engine.rs` change for the driver;
    - the same code in all four hosts;
    - 50 Hz against a 1 Hz trace;
    - it leaves the hold and free paths untouched, so `tests/tfi_golden.rs` cannot move.
  - **In the plant at 1 ms, as the dyno plan puts its control (dyno.md §3.1):** finer, but it touches
    `step`/`physics` and the predicates the dyno plan lists.

  Either way the driver state must be `Clone` (session snapshots). At the poll it lives in `RoutineRun`,
  which is not snapshotted. INFERENCE: acceptable, since a routine is not snapshotted today either.

### 4.2 (b) Per-step accumulation and bag results

**Plant totals (1 ms, the only `engine.rs` change in the first slice)**
- Add `EngineState.totals: Totals { t_s, distance_m, fuel_g, ... }`, integrated in `physics` every step:
  `distance_m += speed_ms·dt`, `fuel_g += fuel_gps·dt`.
  - Better still for fuel: count each pulse's grams once as `measure` reads it (`PulseLog::read` already
    computes grams per pulse). `fuel_gps` is a per-cycle rate built from the latest pulse, so its
    integral is close but not exact across RPM changes (INFERENCE).
  - `EngineState` is `Clone` and printed whole by session refusal tests (explicit-state §3.6), so new
    fields appear there. That is fine, but such tests compare a whole struct.
- **Bags:** the routine reads `totals` at each phase boundary. A bag is the difference, which needs no
  per-sample storage.
- **CO2 and fuel economy (first slice):** from measured fuel mass and a fuel carbon fraction.
  - INFERENCE: the real tests compute fuel economy by carbon balance from the measured CO2, CO and HC.
    Here the measured quantity is the fuel the module commanded, so CO2 = fuel × carbon fraction ×
    44.01/12.011 is direct. The constants (fuel carbon fraction, density) the regulations use are
    UNKNOWN here.
  - This is the one result that is a measurement of what the strategy did ("measured" kind, in the
    dyno plan's terms).
- **HC, CO and NOx (second slice):** a new engine-out model, `g/s = f(λ, cyl_air, rpm, spark − MBT,
  ect, misfire share, cold fuel loss, EGR duty)`, then a catalyst efficiency against a light-off state.
  - There is no exhaust temperature, so the light-off would be driven from heat input or exhaust
    energy; thermactor air (`am_on`) helps oxidation.
  - Every coefficient is INFERENCE; they are "model" kind columns.
  - The existing `cold_fuel_loss` is the natural HC seed.
  - Note: `lambda_exh` already includes injected air, as a tailpipe probe would see it.
- **Result record:** `RoutineRun.results: Option<CycleResult>`:
  - `CycleResult { cycle, standard, unit (g/km | g/mi), phases: Vec<PhaseResult { name, t_s, distance,
    fuel_g, co2_g, [hc_g, co_g, nox_g], violations, max_error }>, weighted: …, limits: …,
    pass: Option<bool>, trust: … }`.
  - Bag weighting is per regulation (UNKNOWN here).
  - Limit checks are pushed as `LogKind::Pass`/`Fail` entries ("CO2 162 g/km", "NOx …"), so the
    existing passed/failed counters, the header and the toast work unchanged.
  - `Session::routine` adds a `cycle` key to its JSON (2421-2430).
  - The trust labels go there, never in the UI (dyno.md §5.3).
- **Samples for the plot:** a 1 Hz (or 10 Hz) row of target, actual, gear, throttle and brake in the
  result. INFERENCE: 1874 rows × 6 × 8 B is about 90 KB, trivial. The dyno plan's 10 ms bins are not
  needed.

### 4.3 (c) Results view in the UI

**Placement**
- In the Routines tab, give the log column's header segments `Log  Trace  Results`, shown only when the
  run has a `results`. Or make the log column wider when a cycle runs.
  - The alternative home is a new Instruments tab, as the dyno plan places `Dyno`. The Routines tab keeps
    the run and its result together, which is smaller.
- **Trace:**
  - Target speed and actual speed against time, with the tolerance band.
  - Violations as WARN markers, phase boundaries as vertical lines, and a cursor readout.
  - Factor `render_curve` (instruments.rs 1234) into a multi-series plot (the dyno D3 primitive).
  - Live while running, from the 1 Hz rows.
- **Results:** a table of phase × {distance, fuel, CO2, [HC, CO, NOx]}, then weighted, limit, and a
  pass/fail lamp per row.
  - Fuel economy is shown by the units system: Imperial mpg (US), UK mpg (imperial gallon), Metric
    L/100 km. INFERENCE: the result unit (g/km or g/mi) should follow the standard, not the display
    units.
- **Text rules (owner memory):**
  - Minimal visible text; every term (bag, phase, g/km, CO2, NOx, HC, CO, λ, tolerance, violation)
    gets a glossary tooltip (`ui/src/glossary.rs`).
  - No source, plan or accuracy text.
  - Pass/fail is a lamp (an indicator, not a control).
- **Standard selection:** it comes from the routine (`cycle … standard ID`), so no picker is needed in
  the first slice.
- **Shots:** add, for example, 96 `cycle-running` (a short trace, cancelled) and 97 `cycle-results`
  (the ECE 195 s, or the MOT routine), in both themes, and the Results table in all three unit systems.

### 4.4 Size of the first slice (INFERENCE)

| Piece | Files | Size |
|---|---|---|
| Trace parser and embedded traces | `src/cycle_trace.rs`, `cycles/*.txt`, `routine.rs` `BUILTIN` | S |
| `cycle` step and driver | `routine.rs` (`Action`, `Pending`, `poll`, `start_step`, `value`, `needs_engine`, module doc) | M |
| Totals | `engine.rs` `EngineState`, `physics`, `measure` | S |
| Results record and session JSON | `routine.rs`, `session.rs` 2376-2431, `bench` README | S |
| UI Trace/Results | `ui/src/panels/routines.rs`, a plot factored from `instruments.rs`, `glossary.rs`, `shots.rs` | M |
| Built-ins | per standard, e.g. `ftp75.routine`, `hwfet.routine`, `us06.routine`, `nedc.routine`, `wltc.routine`, `mot.routine`, ADR | S each, plus the copy-lint pass |
| Gas model (second slice) | `engine.rs` or a new `src/exhaust.rs` | M-L; all INFERENCE |
| Automatic gearbox (third slice) | `engine.rs`, `defs.rs` vehicle schema (transmission type, shift and converter data), the ledger's `ss34`/`tcc` pins | L |

---

## 5. Limits and traps (FACT unless marked)

### 5.1 Run length

- `DEFAULT_ROUTINE_SECONDS` 1200 and `MAX_RUN_SECONDS` 3600 (session.rs 758 and 750).
- FTP with its soak is 1874 + 600 = 2474 s (§8), so `eec-bench` needs `max_seconds` (or a larger
  default). UDDS 1369 s also exceeds 1200 s.
- The UI and `BenchHost::run(max_s)` have no cap. The copy-lint stub runs to 5000 s.
- INFERENCE: if a WLTC is 1800 s (UNKNOWN here) it fits under 3600 s.

### 5.2 Gears and speed

- Gears 0-5 only; the US06 peak is 80.3 mph (§8).
- `Control::Mph` allows 200, and `max_rpm` is 6400.
- INFERENCE, arithmetic: in 5th (0.63 × 2.73) at 80.3 mph (35.9 m/s) the engine turns
  35.9/0.316 × 1.72 × 60/2π ≈ 1866 rpm. That is fine.

### 5.3 Stall and start

- A stall turns the engine Off (physics end).
- A cycle step should log a stall once and either abort or restart with `start`. INFERENCE: a real test
  is void.

### 5.4 UK MOT is a different routine

FACT, DVSA, https://www.gov.uk/guidance/mot-inspection-manual-for-private-passenger-and-light-commercial-vehicles/8-nuisance,
8.2.1.2:
- "Make sure the engine is hot"; "Do a HC hang-up check to make sure that HC is less than 20ppm".
- "Raise the engine speed to between 2,500rpm and 3,000rpm and hold it steady"; "Allow the engine speed
  to return to idle (between 450rpm and 1,500rpm)".
- Basic-test limits: "CO up to 0.2% at fast idle", "HC up to 200ppm at fast idle", "Lambda between 0.97
  and 1.03 at fast idle", "CO up to 0.3% at idle".
- "make sure that a particular limit has been exceeded constantly for at least 5 seconds".
- The page's charts (the limits by date of first use) are images and were not read; UNKNOWN here.

What the routine language needs for it:
- Holding 2500-3000 rpm free-running needs an RPM-by-throttle controller (the same PI as the cycle
  driver; `hold` would force the RPM and is not a fair test).
- Signals for tailpipe concentrations: `co-pct`, `hc-ppm`, and `lambda` as the tailpipe sees it.
  - INFERENCE: tailpipe λ is not the plant's in-cylinder `lambda` but `lambda_exh` after air injection,
    or a Brettschneider λ from the modelled gases.
- `expect SIGNAL CMP for S`: held for S seconds, a small `Pending` variant.
- CO and HC need the gas model (second slice). λ alone is available in the first slice.

### 5.5 Units

- Signals are mph only. EU and AU traces are in km/h (the EPA copies of ECE/EUDC are "Vehicle Speed,
  kph", §8).
- Add `kph`, or let the trace carry its unit and the driver convert.

### 5.6 Zero distance

- On the copy-lint stub (speed stays 0) and on a run aborted before the car moves, distance is 0.
- Per-distance results (g/km, g/mi, L/100 km, mpg) must then show `NO_VALUE` (`--`, routine.rs 646),
  never NaN or inf, in log lines and in the UI.
- In the session JSON, non-finite numbers become `null` (a session invariant quoted in dyno.md §2).
  INFERENCE: still compute them as `Option` so the log text never sees them.

### 5.7 Determinism

- The poll grid differs by host in how it is reached (UI `RoutineClock`; Session `advance_seconds(0.02)`;
  `BenchHost::run_seconds(0.02)`), but each polls every 20 ms of emulated time.
- INFERENCE: a driver at the poll is reproducible per host. A cross-host comparison of a cycle result is
  worth a test (`a_routine_runs_the_same_in_any_slice` is the UI's existing slice-independence test,
  cited in dyno.md §2).

---

## 6. Owner decisions to raise

1. **Driver placement:** at the routine poll (smallest; recommended) or in the plant at 1 ms (the dyno
   plan's pattern).
2. **Pass/fail on modelled gases.**
   - HC, CO and NOx would come from an invented model, and the UI rules forbid accuracy or source text
     (dyno.md §5.3; owner memory "EEC UI text rules").
   - Options:
     - (a) show pass/fail only for measured quantities (CO2, fuel economy, trace violations, λ) and show
       the gases as values without a lamp;
     - (b) show all lamps and keep the trust labels in the session JSON and docs only.
3. **Vehicle:** accept "every strategy drives the Mustang T5" for the first slice, or wire `VehicleDef`
   (EP1).
   - Wiring gains nothing until the Explorer's axle and CdA and the Thunderbird's fields are sourced
     (§2.5).
4. **Automatic gearbox:** an approximate driver-chosen schedule now, or the faithful converter with the
   ROM's 3-4 and TCC (VET1 pins) later. The owner's own engine is EDIS-6; which vehicle and gearbox it
   sits in is UNKNOWN here.
5. **Result units:** by standard (US g/mi; EU, UK and AU g/km) or by the display units setting.
6. **Soak by key or by `stop`:** by key needs a key-cycle profile (§4.1 "Soak"). Should cycle routines
   be refused on strategies without one, or fall back?

---

## 7. After the merge with main (explicit-state)

FACT, from `git show origin/main:emulator/docs/plans/explicit-state.md` and the diff HEAD..origin/main.
In that diff, `-` lines are edis-e4 only and `+` lines are main only. The merge base is `f5d7b00`;
edis-e4 has 83 commits on it and main has 13.

- **X1:**
  - `EecApp::running: bool` and `stop` become `run: RunState { Paused, Running, Stopped(StopReason) }`,
    with `fn running()` (§2.5 "Built").
  - `start_routine`'s `if !self.running` (app.rs 1024) becomes `if !self.running()`.
  - shots.rs reads move to `a.running()` and `a.run`.
- **X2:**
  - The mode moves into `EngineState` as a private field, read with `EngineSim::mode()`.
  - Writers use `crank()` (Crank unless Run), `stop()` and `set_mode()`, with causes `Host`, `Key`,
    `Caught`, `Stall` and `PowerLost`.
  - In routine.rs, `start` uses `e.crank()` and `stop` uses `e.stop()`. `Signal::Running` and
    `Signal::Cranking` read `e.mode()`.
  - The copy-lint stub's `ctl.mode` writes move as well.
  - **Effect on this work:**
    - the driver writes only `ctl.throttle`, `ctl.brake` and `ctl.gear`, which X2 leaves alone;
    - a stall check reads `state.stalled` (still a field, D-X2a) or `mode()`;
    - a restart uses `crank()`.
- **X3:**
  - `Session { loaded: Option<Loaded { image, state }> }`.
  - UI `Machine { loaded: Option<Loaded { rom, cpu, code, identity }> }`, with `cpu()`, `cpu_mut()`,
    `rom()` and `has_rom()` replacing `machine.cpu.as_ref()` (99 sites).
  - `poll_routine` (app.rs 1051) reads `self.machine.cpu.as_ref()`, so that becomes `cpu()`.
- **edis-e4 keeps:** `poll_slack_s`, `RoutineClock`, `ExpectPass`/`codes_pass`, the HSO STO log in
  `BenchHost`, and the Explorer and Thunderbird vehicle files. None of these is on main.

---

## 8. Trace data facts (from the EPA files)

Downloaded to `<research scratch>/dl/code-epa-dds/` and parsed with `tools/dds_summary.py` and
`tools/dds_accel.py` (`python3 -I`).

The EPA page lists these files:
- Page: https://www.epa.gov/vehicle-and-fuel-emissions-testing/dynamometer-drive-schedules.
- It describes the files as "tab delimited ASCII columns".
- It describes the FTP as "the UDDS followed by a 10-minute soak and then a repeat of the first 505
  seconds of the UDDS".

| File (URL under https://www.epa.gov/) | Header | Rows | Step | Duration | Peak | Max Δv per s |
|---|---|---|---|---|---|---|
| sites/default/files/2015-10/uddscol.txt | "Urban Dynamometer Driving Schedule", mph | 1370 | 1 s | 1369 s | 56.7 | +3.3 / −3.3 |
| sites/default/files/2015-10/ftpcol.txt | "Federal Test Procedure", mph | 1875 | 1 s | 1874 s (UDDS + 505; no soak rows) | 56.7 | +3.3 / −3.3 |
| sites/default/files/2015-10/hwycol.txt | "Highway Fuel Economy Test", mph | 766 | 1 s | 765 s | 59.9 | +3.2 / −3.3 |
| system/files/other-files/2025-03/us06col.txt | "US06 Supplemental FTP Driving Schedule", mph | 601 | 1 s | 600 s | 80.3 | +8.4 / −6.9 |
| sites/default/files/2015-10/sc03col.txt | "SC03 - a Supplemental FTP Driving Schedule", mph | 601 | 1 s | 600 s | 54.8 | +5.1 / −6.1 |
| sites/default/files/2015-10/ececol.txt | "UN/ECE Elementary Urban Cycle (Part One of the Type 1 Test)", kph | 196 | 1 s | 195 s | 50.0 | +3.8 / −3.0 |
| sites/default/files/2015-10/eudccol.txt | "UN/ECE Reg 83 Extra-Urban Driving Cycle (Part 2 of the Type 1 Test)", kph | 401 | 1 s | 400 s | 120.0 | +3.0 / −5.0 |

Notes on the table:
- FACT, arithmetic: the integrated distance is UDDS 7.45 mi, FTP 11.04 mi, HWFET 10.26 mi, US06 8.01 mi,
  SC03 3.58 mi, ECE 0.994 km and EUDC 6.955 km (trapezoid over the 1 s rows).
- INFERENCE: how many ECE repeats precede the EUDC in the EU/UN test (the NEDC) is a regulation fact
  and UNKNOWN here (R83 was not read). If it is four, the test is 4 × 195 + 400 = 1180 s.
- WLTC (GTR 15 / R154) and the Australian ADR 37/79 cycles are not on that page. UNKNOWN here. The
  sibling folders `emis/traces/` and `emis/inservice/` exist beside this one and were not read.
- Max Δv per second is per 1 s row, in the file's unit, so US06's +8.4 mph/s is about 3.8 m/s².
  INFERENCE: whether the Mustang plant can follow that in 1st and 2nd is untested, and
  1066.425(b)(4)(ii) excuses a vehicle that cannot.

---

## 9. Sources used

- 40 CFR 1066.425, as reproduced by Cornell LII: https://www.law.cornell.edu/cfr/text/40/1066.425.
  The eCFR URL https://www.ecfr.gov/current/title-40/chapter-I/subchapter-U/part-1066/subpart-E/section-1066.425
  redirected to an unblock page and could not be read.
- EPA dynamometer drive schedules:
  https://www.epa.gov/vehicle-and-fuel-emissions-testing/dynamometer-drive-schedules, and the data files
  in §8.
- DVSA MOT inspection manual, section 8:
  https://www.gov.uk/guidance/mot-inspection-manual-for-private-passenger-and-light-commercial-vehicles/8-nuisance.
- Repository files as cited.

**Quote check:** every quoted regulation string above was found verbatim (whitespace-normalised) in the
raw pages, using `tools/find_quotes.py` under `python3 -I`. The raw pages are saved at:
- `dl/code-cfr1066/lii-1066-425.html`;
- `dl/code-dvsa/mot-8.json` (the gov.uk content API for the same page);
- `dl/code-epa-page/dds.html`.

The first reading went through a page summariser, and a paraphrase was corrected: the CFR says "for up to
2.0 seconds on any occasion".
