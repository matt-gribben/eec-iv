# Plan: virtual dyno (power runs, mapping and A/B compare against the emulated ECU)

**Status:** planned, 2026-11-20. Nothing below is implemented except what §2 lists. D1 starts after definition-workbench phase 4a (the strategy ledger, branch `ledger-4a`) merges (merged 2026-11-20, `5287289`).
**Scope:** `eec-emu` core (`src/engine.rs`, `src/session.rs`, `src/routine.rs`, a new `src/dyno.rs`), `eec-bench`, the planned MCP server, `eec-ui`.
**Replaces:** the "Dyno routine" item and the `dyno { rpm, hold_s }` routine step of [engine-physics](./engine-physics.md) §8. This plan owns the dyno; engine-physics owns the engine model the dyno measures.
**Related plans:** [engine-physics](./engine-physics.md) (EP1 layers and environment, EP4 combustion, EP5 knock, EP8 UI), [definition-workbench](./definition-workbench.md) (phase 4a ledger, phase 5 remap, component 6 agent interface), `ledger-format.md` (on branch `ledger-4a`: capabilities, `[readings]`, reserved names), [ui-polish](./ui-polish.md) (copy rules, homes), [controller](./controller.md) (the UI apply point and command log), [faults](./faults.md) and [ignition-switch](./ignition-switch.md) (they change the same `Action`, `Signal` and `RoutineHost` code), [ignition-edis](./ignition-edis.md) (torque per firing).

**Labels.** Claims carry **FACT** (a file and line at main `089278d`, a ROM address from the research files, a source with its exact words, or arithmetic shown), **INFERENCE** (reasoning, or a source read only as a summary) or **UNKNOWN**. Design statements (what to build) are proposals and carry no label. Lines marked "4a" are on branch `ledger-4a`. `engine.rs` is being rewritten by other work, so function names are the stable reference; the line numbers are for `089278d`.

**Source handling.** The research step read some sources directly (the text, an equation image, or preview pages) and saw others only as fetched summaries. "Read directly" below means read by that research step. A later review re-opened the 80/1269 consolidated and 1980 texts, wahiduddin's equation images, MAHA BA052301, DTec, SuperFlow, Ford Racing, the ISO 1585:2020 preview and Sodré; the DIN offset, the 80/1269 clause numbers and the §6.4.1 wording rest on that re-reading. R85 (the PDF came back empty), 1999/99/EC and MAHA TH052301 were not re-opened. Claims from sources read directly are FACT with the source's words. Claims from summaries are INFERENCE. Claims that came only from search-engine summaries are left out.

---

## 0. Summary

- **A kinematic engine dyno already exists, without power or records.** FACT: with `ctl.hold_rpm` set, `run_mode` holds RPM at the target and slews at 3,000 RPM/s (`engine.rs:975-981`). `physics` still computes `torque_nm = combustion - loss` every step (`engine.rs:1206-1209`), because the free-running branch comes after (`let free`, `engine.rs:1210`). `routines/dyno-sweep.routine` ramps 700 → 6000 RPM over 30 s at 25 % throttle. `tests/edis_a9l.rs:256-275` already uses hold plus `torque_nm` as a dyno measurement. Missing: power, a smooth sweep made in the plant, inertia runs, a chassis rig, correction, recording, run storage and compare.
- **Three run types, one plant hook.**
  - Steady: the absorber holds RPM; the reading is the mean after a settle time.
  - Sweep: the RPM target ramps at a set rate inside the plant, every 1 ms.
  - Inertia: the engine accelerates a drum freely; torque comes from the drum's acceleration.
  - All three live in a `Dyno` sub-state of `EngineSim`. When no run is active, the existing hold path is unchanged, and `tests/tfi_golden.rs` pins that.
- **Two rigs.** Engine (crank torque, no gearbox) and chassis (gear, final drive, driveline loss and tyre from the vehicle definition; wheel torque and power). The chassis rig waits for engine-physics EP1, which makes `VehicleDef` drive the plant.
- **Correction** (SAE J1349, DIN 70020, EEC 80/1269, Uncorrected) is a pure function of the stored raw run and its environment. It is applied when the run is read, so any standard can be shown for any run.
- **Every run logs what the ECU did** alongside torque and power, read from strategy RAM through the ledger's `[readings]` and `[ram]` entries: spark, target λ against plant λ, load, MAF, injector PW, and WOT, rev-limit and knock events where the ledger names them.
- **Runs are deterministic.** The same command log from the same image gives a byte-identical run record. A and B taken from one restored snapshot differ only by the edit between them.
- **Trust, stated plainly:**
  - The ECU side is the real strategy code.
  - On today's engine model the spark and λ efficiency curves are invented (§5). D1 therefore proves the mechanism; a spark delta means something about an engine only from EP4.
  - From EP4, numbers are calibrated on one engine (5.0 HO, ±5 %), and other engines are illustrative (±10 %).
  - Knock limits exist only after EP5. Before EP5, advancing spark past where a real engine knocks shows a gain.
  - These labels go in run records and session output, never in the UI (§5.3).

## 1. Goal

The owner's request: a virtual dyno to do power runs and see the effect of tuning adjustments, "I know it's not real life but possibly helpful for making tuning adjustments and seeing what happens".

Agreed scope:

1. Steady-state, sweep and inertia runs.
2. Engine dyno and chassis dyno; the chassis rig takes gearing, driveline loss and tyre from the vehicle definition, and the gear is chosen per run.
3. Correction to SAE J1349, DIN 70020 and EEC 80/1269 from the environment (baro, air temperature, humidity, fuel), with others noted.
4. A log of what the ECU did alongside torque and power: spark, target against actual λ, load, MAP/MAF, injector PW, knock margin, rev-limiter and WOT-enrichment events.
5. Run storage, overlay and delta plots, and an A/B workflow tied to workbench phase 5 remap: edit a cell, rerun, compare.
6. Scriptable from routines, `eec-bench` and later MCP, so an agent can run "advance 2° in these cells, run, compare".
7. Trust shown honestly, and the work staged on the engine-physics phases (§8).

## 2. What exists (main `089278d`)

| Piece | Where | What it gives the dyno |
|---|---|---|
| Plant step, 1 ms | FACT: `STEP_STATES` = 5,000 states = 1 ms (`engine.rs:33`); `step` runs `select_ignition`, `measure`, `run_mode`, `schedule_crank`, `physics`, `drive_inputs` in that order (`engine.rs:944-954`); `update` (`engine.rs:1316`) calls `step` only when `now >= next_step` (`engine.rs:1332-1333`) | A fixed 1 ms clock in emulated time, independent of the host |
| Speed hold | FACT: `run_mode` hold branch, target clamped to `cfg.max_rpm`, slew `3_000.0 * dt` (`engine.rs:975-981`) | An ideal speed-controlled absorber |
| Net torque every step | FACT: `s.torque_nm = combustion - loss` (`engine.rs:1209`); the field is documented as "combustion less friction and pumping" (`engine.rs:679-680`) | The quantity every run type measures |
| Free integration | FACT: `w = w_e + (combustion + starter - loss - t_clutch) / cfg.inertia * dt`, clamped to `cfg.max_rpm` (`engine.rs:1227-1228`); `inertia` 0.25 kg·m² (`engine.rs:458, 513`); `max_rpm` 6400 (`engine.rs:486`) | The inertia run's equation, with a different inertia |
| Vehicle | FACT: clutch torque `30·(w_e − w_wheel)` clamped to ±600·clutch (`engine.rs:1223`); drive force uses a literal 0.92 efficiency (`engine.rs:1237`); in hold, `mph = ctl.mph` (`engine.rs:1247-1249`); NDS reads in gear whenever `gear > 0 && (hold_rpm \|\| clutch > 0.5)` (`engine.rs:1297-1298`) | INFERENCE: a held "chassis" run today feeds the ECU an RPM/VSS ratio unrelated to the gear. The chassis rig fixes that |
| Spark into the plant | FACT: each coil firing is stored with its advance in `cyl_spark` and `recent_sparks` (`apply_ignition`, `engine.rs:1002-1024`); `f_spark` is the mean over the latest N/4 firings times the share of cylinders fired (`engine.rs:1189-1202`) | Spark edits reach torque per firing. An EDIS open coil already shows as lost torque (`tests/edis_a9l.rs:256-275`) |
| Fuel into the plant | FACT: injector HSO records become fuel per cycle per bank (`measure`, `engine.rs:1052-1069`), then λ per bank, then `f_lambda` (`engine.rs:1204`) | λ is computed from the injector pulses the ECU actually commanded |
| Outputs | FACT: `EngineState` (`engine.rs:648`) has `torque_nm`, `map_ratio`, `airflow_kgh`, `cyl_air_kgh`, `lambda` and `lambda_exh` per bank, `fuel_gps`, `clutch`. `EngineOutputs` (`engine.rs:689`) has `spark_adv`, `spark_landed`, `inj_pw_ms` per injector, ISC and EVR duty. Power is computed nowhere | Plant columns of the run record |
| ECU readings | FACT: `A9lReadings` (`engine.rs:1349`): rpm, spark_adv (Saftot), pw_ms, lambse1, closed_loop, load, maf, lugtmr and others. 4a: `A9lReadings::read_with` reads them through the ledger's `[readings]` roles (ledger-format §4.13) | ECU columns of the run record |
| Table cursor | FACT: `TableCursor` lives in session `State` (`session.rs:760`); a `Hit` carries fractional row and column (`tables.rs:112`) | Which spark or fuel cell the ECU was reading at each sample |
| Edits and snapshots | FACT: `poke_cal` (`session.rs:1382`), `undo_edits` (`session.rs:1407`), `snapshot` (`session.rs:1420`), `restore` (`session.rs:1449`); `State` holds `edits` (`session.rs:764`), and `restore` replaces the whole `State` (`session.rs:1450-1451`), so it puts the snapshot's edit record and ROM back; at most 64 snapshots (`session.rs:581`) | A/B today: snapshot the base, run A, restore, re-apply the edit, run B |
| Command log | FACT: `execute` logs state-changing commands (`session.rs:833-848`), up to `MAX_LOG` 100,000 (`session.rs:600`); determinism invariants at `session.rs:21-26` (no wall-clock time in responses, non-finite numbers become `Null`, a replayed log gives the same machine) | The reproducibility contract a run record inherits |
| Routines | FACT: `rpm R over S` ramps the target, applied only at `poll` (`routine.rs:643-649`); `Session::routine` polls every 20 ms of emulated time (`session.rs:607, 1716`); default limit 1,200 s (`session.rs:583`), at most 3,600 s (`session.rs:575`); `torque` is the only dyno-related signal and there is no power signal (`routine.rs:125, 923`); other plant output signals exist, such as airflow, lambda, spark and isc (`routine.rs:118-125`) | INFERENCE: a routine-ramped sweep is a staircase of 20 ms steps (6 RPM steps at 300 RPM/s) |
| UI routine slices | FACT (when written): the UI ran `min(budget − total, ROUTINE_SLICE)` and stopped at a wall-clock deadline, polling the routine wherever a run stopped. Since the EDIS E4 leftovers the UI polls a routine on a fixed 20 ms grid from its start (`machine::RoutineClock`, `ROUTINE_POLL_STATES`), so its poll instants no longer depend on wall time or slice size (`a_routine_runs_the_same_in_any_slice`) | A routine-ramped sweep is reproducible in the UI at 20 ms steps; a finer sweep must still be generated inside the plant |
| Engine definitions (EP0) | FACT: `EngineDef.inertia_kgm2` (`defs.rs:1348`); `VehicleDef` with gears, final drive, `driveline_efficiency`, wheel radius, mass, CdA, Crr (`defs.rs:1574-1627`); `Environment` with `baro_pa`, `temp_k`, `rh`, `fuel` (`defs.rs:1665`); `cycle.rs` `brake_torque_nm` (`:236`), `mbt` (`:507`), `borderline` (`:542`), `knock_margin` (`:561`). No production code reads `defs` or `cycle` yet | Engine inertia, vehicle driveline, environment and knock margin, once EP1/EP4/EP5 connect them |

**Absolute numbers today are far from the rating.** FACT (engine-physics.md:70-78, arithmetic): at WOT, 263 N·m at 3200 RPM and 236 N·m at 4200 RPM, 62-71 % of the published ratings (65 % and 62 % of the 1987-92 rating, 71 % and 68 % of the re-rating). The cause is airflow (INFERENCE there).

**What the ECU can do on this plant.** These matter for every dyno result on A9L:
- **WOT needs about 77 % throttle.** FACT (engine-sim-a9l.md:416-418): the WOT flag is Apt bit 0 at 0xD0, set when TP > TPS_Min + 555 + 5 counts. FACT: the plant's TP is `tp_closed + throttle·(tp_wot − tp_closed)` with 176 and 900 (`engine.rs:1292, 499-500`). INFERENCE, arithmetic, assuming TPS_Min settles at 176: WOT needs throttle > 560/724 = 77.3 %. `dyno-sweep.routine`'s 25 % is a part-throttle sweep.
- **WOT spark is a curve, not a table.** FACT (a9l-tables-and-idle.md:170): at WOT, spark = `fn9504(Rpmx4) + fn9528(Bp) + fn9532(ECT) + fn9540(ACT) + [943A] − R18`. A WOT power run on A9L therefore tests the 1-D WOT curve; per-cell mapping of the 2-D spark tables needs part throttle (§3.2).
- **WOT spark depends on coolant.** FACT (a9l-tables-and-idle.md:259): fn9532 gives −4° at ≥ 246 °F and −2° at 236 °F.
- **The rev limiter cannot fire.** FACT (engine-physics.md:905): A9L Nlmt_flg sets at 8000 RPM; the ROM ignores PIP periods under 2.306 ms (6503 RPM, `engine.rs:393-394`); the plant clamps at 6400. UNKNOWN: the RAM address of Nlmt_flg.
- **Part-throttle spark blends over 4 s.** FACT (a9l-tables-and-idle.md:184): Lugtmr counts in 1/8 s steps to 32 (4 s) while Load is above fn94DA(RPM). A steady point at high part load needs at least 4 s to settle.
- **Accel enrichment never arms.** FACT: the plant holds the TAR input at 700 counts (`engine.rs:1287`, "below 654 counts arms acceleration enrichment"); 4a moves the value into the profile (`ad[ch.tar] = inp.tar_counts`) but keeps it constant. FACT (engine-sim-a9l.md:464-466): Tar (0x29E) ≈ max(0, 654 − counts) × 0.37, so it is 0 at 700 counts, and accel enrichment is armed only when Tar > Aetar [0x900a] = 20 and load is rising. So no throttle movement arms A9L accel enrichment on this plant, and a sweep cannot show the enrichment artefact SuperFlow describes (§3.2.2). UNKNOWN (engine-sim-a9l.md:467): what drives TAR on a real module.
- **KAM learns between runs.** FACT (engine-physics.md:884-891): KAM cells clip at 97-159 and apply in open loop too. Each run of an A/B pair must start from the same restored state.

## 3. Design

### 3.1 Where the dyno lives

A new `src/dyno.rs` holds the run settings, the control law, the sampler and the correction functions. It has no dependencies, and its types are `Clone` and `PartialEq`. `EngineSim` owns a `dyno: Dyno` field, so a snapshot carries it.

Inside `step`:
1. **Control**, in `run_mode`: a new branch *before* the existing hold branch: `else if let Some(target) = self.dyno.speed_target(t)`. The hold branch stays textually the same.
2. **Physics**: `physics` computes torque as now. For an inertia run the `free` test and the inertia term change (§3.2.3). For a kinematic run, `free` is false, as under hold.
3. **Sample**, after `physics` and before `drive_inputs`: `Dyno::sample` reads the step's plant values and, at a bin edge, the ECU's RAM through the ledger (`step` already has `&mut Cpu`).
4. **Cursor columns, in the host** (D2). FACT: the table cursor is not in `EngineSim`. It is a field of session `State` (`session.rs:760`) and of the UI `Machine` (`ui/src/machine.rs:320`), and each host observes it once per instruction, after the plant update and before the instruction (`session.rs:1077-1080`, `ui/src/machine.rs:660`). `step` (`engine.rs:944`) cannot reach it, and `BenchHost` (`routine.rs:940-943`) has only `cpu` and `engine`. So `spark_cell` and `fuel_cell` are filled by the host: when `plant.update` closes a bin, the host copies the cursor's latest spark and fuel `Hit`s into that bin before it calls `cursor.observe` for the same instruction. That ties the value to the bin edge in plant time, not to when the host drains the record (§3.7).
   - `BenchHost` gains a `TableCursor` field, built with `TableCursor::for_image(&cpu.bus)` as `Session` builds its own (`session.rs:977`, `tables.rs:164`), and its run loop (today `harness::run_seconds`, `harness.rs:145`, which takes only the CPU and the model) observes it in the same order as `Session`. That means a cursor-aware variant of `run_seconds` or a loop of its own in `BenchHost`.
   - A host without a cursor writes `null` in those two columns. Every other column comes from `EngineSim` and is the same in every host.

**Bit-identical when off.** With `dyno` idle, no branch, field or arithmetic on the hold or free path changes. `tests/tfi_golden.rs` (`stock_a9l_dyno_edge_trace_matches_main`, hold-mode PIP/IDM/SPOUT edge counts and hashes) and every engine test must pass unchanged. That is proof D1-P1.

**The dyno owns some controls during a run.** While a run is active the dyno sets `ctl.rpm` and `ctl.throttle`, and `ctl.gear` and `ctl.mph` on the rig's terms (§3.3). An `engine` command that writes one of those during a run is refused with "dyno run in progress". The UI shows those controls as driven (ui-polish §5.3).

**A run does not set `ctl.hold_rpm`; it adds a predicate.** An inertia run needs the free equation, and FACT `free = ctl.mode != EngineMode::Crank && !ctl.hold_rpm` (`engine.rs:1210`), so setting `hold_rpm` would block it. Instead `Dyno` gives `kinematic()` (a steady or sweep run, or the hold and return phases of an inertia run) and `active()` (any run). With no run both are false, so P1 holds. The sites that read `hold_rpm` today and must also read the predicate:
- `free` (`engine.rs:1210`): false while `kinematic()`, as under hold; an inertia run's free phase uses the §3.2.3 equation.
- The clutch (`engine.rs:1215-1216`, set to 0 when `!free`): 0 on the engine rig; locked (1) on the chassis rig while a run is active.
- NDS (`engine.rs:1297`, `in_gear = gear > 0 && (hold_rpm || clutch > 0.5)`): in gear on the chassis rig during a run, through the locked clutch or `active()`. Without this, a kinematic chassis run with gear > 0 would read neutral.
- The `DYNO` lamp (`ui/src/instruments.rs:276`, from `e.ctl.hold_rpm` at `:137`): on while `hold_rpm` or `active()`.
- The Engine panel (`ui/src/panels/engine.rs:83`, the hold switch at `:102`): the switch shows as driven during a run.

### 3.2 Run types and how the plant controls them

Symbols: `J_e` is engine, flywheel and clutch inertia (`cfg.inertia`, 0.25 kg·m² on A9L; from `EngineDef.inertia_kgm2` after EP1). ω = RPM·π/30. α = dω/dt. `T_net` is the plant's `torque_nm`.

#### 3.2.1 Steady state (absorber holds RPM)

- **Settings:** a point list (`points` in RPM, or `from`, `to`, `step`), `throttle` in percent (or, from D2, a `load` target), `settle_s` (default 5 s), `average_s` (default 2 s).
- **Control:** the target moves to each point at the existing 3,000 RPM/s slew, then holds. α is 0 during the hold, so the absorber torque equals `T_net`.
- **Reading:** after `settle_s`, two consecutive windows of `average_s`.
  - The point is accepted when the two window means of torque differ by at most 2 %. That follows ISO 1585 §5.3.9 and 80/1269 §5.3.6. FACT (80/1269 consolidated 1989, §5.3.6, read directly): readings "shall be the average of two stabilized consecutive values which do not vary more than 2 % for the brake load and fuel consumption".
  - Otherwise the point waits one more window, up to `settle_max_s` (default 20 s), and is stored with `stable: false`.
  - The standards' timing and speed band apply to real rigs with noise and thermal drift: one-minute stabilisation and a speed band (FACT, 80/1269: "for at least one minute"; "± 1 % or ± 10 min−1"), and a second reading "approximately 1 min after the first" (FACT, ISO 1585:2020 §5.3.9, preview read directly: "The second reading shall be determined without any adjustment of the engine, approximately 1 min after the first"). Here the speed is exact, and ECT can be held (§3.4). The shorter defaults (5 s settle, back-to-back 2 s windows) depart from both, as a cost choice recorded in the run.
- **Use:** mapping. DTec (read directly): steady state is "excellent for setting mixtures and timing at individual operating points for mapping". SuperFlow (read directly): steady-state is where "inertia is not a factor in the power equation".

#### 3.2.2 Sweep (ramp under load: the classic power run)

- **Settings:** `from`, `to`, `rate` (RPM/s; default 300), `throttle` (percent, as the `engine` command; default 100), `pre_s` (hold at `from` first; default 3 s), `back` (return to `from` afterwards; default true).
- **Control:** the target is evaluated every 1 ms in the plant: `rpm(t) = from + rate·(t − t0)`, clamped at `to`. The RPM is set to the target exactly (no slew), so α equals the commanded rate. Rates above 3,000 RPM/s are refused.
- **Absorber torque** (what a load cell would read): `T_brake = T_net − J_e·α`.
- **Inertia-corrected torque:** `T_brake + J_e·α`, which is `T_net`. Both are stored. Display defaults to inertia-corrected, so a sweep and a steady run on the same engine overlay directly (open decision 6).
- **Size of the J_e·α term,** FACT (arithmetic, J_e = 0.25, α = rate·2π/60):

  | Rate (RPM/s) | J_e·α (N·m) | Source of the rate |
  |---|---|---|
  | 177 | 4.6 | `dyno-sweep.routine` (5300 RPM over 30 s) |
  | 300 | 7.9 | default; Theroux "about 300-330" (speed-talk, summary) |
  | 500 | 13.1 | HP Academy forum default (summary) |
  | 600 | 15.7 | "Most folks dyno using a 600 RPM/Sec" (speed-talk, summary) |
  | 3,000 | 78.5 | the hold slew cap |

  INFERENCE: at 300-600 RPM/s that is 2-4 % of a 370 N·m peak, the same order as the published sweep-rate effects (SuperFlow, read directly: a 600 RPM/s test "makes the least power", a step test "makes the most").
- **Why in the plant and not in a routine:** see §2. A routine step `dyno sweep` starts the run and waits for it (§4.6). Generated at 1 ms in emulated time, the ramp is identical in `Session`, `BenchHost` and the UI's `Machine`.
- **Throttle is fixed for the whole sweep.** The run starts with `pre_s` at the sweep throttle, so that the manifold has filled (`engine.rs:1118-1122`) and the λ transient from the throttle step is over before sampling starts.
  - FACT (SuperFlow, read directly): "A sweep test ... will often trigger the acceleration fuel map along with the main fuel map". On A9L this cannot happen on this plant: TAR is held constant, so Tar is 0 and accel enrichment never arms (§2). A strategy whose accel enrichment reads a signal the plant does move would show it in the λ columns.

#### 3.2.3 Inertia (drum)

- **Settings:** `from`, `to`, `drum` (kg·m² on the engine rig, equivalent mass at the roller surface in kg on the chassis rig), `throttle` (percent; default 100), optional `parasitic` coefficients `[a, b, c]` (default zero). On the engine rig they give a drum torque loss `T_par = a + b·ω + c·ω²` in N·m. On the chassis rig they give a force at the roller surface, `F_par = a + b·v + c·v²` in N, with v the roller surface speed in m/s, so no roller radius is needed.
- **Control:** the dyno holds `from` for `pre_s`, then releases. On the engine rig the engine runs the free equation against the combined inertia, with no clutch slip:
  `ω += (T_net − T_par(ω)) / (J_e + J_drum_eff) · dt`
  - `J_drum_eff` is `drum` on the engine rig.
  - On the chassis rig (D4) the same step goes through the driveline: `ω += (T_net − (F_par(v)·r_tyre + T_loss(ω) + T_tyre) / (i·η)) / (J_e + J_wheels/i² + J_roll_eff/i²) · dt`, where i = i_gear · i_final, v = ω·r_tyre/i (the tyre and roller surfaces move together), and `J_roll_eff = drum_kg · r_tyre²` (the rollers' equivalent mass at the tyre). INFERENCE: standard rigid-body mechanics; the exact placement of η on the inertia terms is settled in D4.
  - At `to` the run ends; the dyno returns to speed hold at `to` and slews back to `from`.
- **Measurement as an inertia dyno makes it:** α is found by a finite difference of RPM across each 10 ms bin, not read from the plant. Then `T_drum = J_drum_eff·α + T_par`; inertia-corrected `T = T_drum + J_e·α`.
  - FACT (DTec, read directly): "P[kW] = ΔE_rot / Δt / 1000" with E_rot = J·ω²/2.
  - FACT (Ford Racing, read directly): power from "knowing the inertia of the drum and how quickly it was accelerated".
- **Self-test:** the inertia-corrected drum torque must equal the plant's mean `T_net` over the bin, to within the finite-difference error (proof D1-P5). That checks the whole measurement chain against the plant.
- **Drum size.** FACT (DTec): a flywheel giving a run of "around the 10 second mark generally gives good results"; "If the acceleration is too quick then the engines own inertia plays a significant part".
  - INFERENCE, arithmetic, with T ≈ 260 N·m: 300 RPM/s (31.4 rad/s²) needs J_total ≈ 8.3 kg·m². Proposed engine-rig default: `drum` 8 kg·m².
  - Chassis rig: FACT (MAHA BA052301 §9.1.4, read directly): roller inertia "ca. 250…300 kg (LPS 3000)" equivalent mass per axle. Proposed default: 300 kg.
  - The plant clamps at 6400 RPM (`engine.rs:1228`), so `to` must be at most `cfg.max_rpm − 100`.

### 3.3 Engine rig and chassis rig

**Engine rig** (D1):
- Gear 0. The ECU sees neutral (NDS 704 counts) and VSS from `rollers` (default 0 mph).
- The measured value is crank torque: `T_brake` (sweep), `T_drum` (inertia) or `T_net` (steady).
- UNKNOWN: whether any strategy limits RPM or changes spark in neutral with VSS 0 at high RPM. For A9L, no such limit is listed in the research files read. Runs record NDS and VSS, so a strategy that does so shows it in the ECU columns.

**Chassis rig** (D4, after EP1). FACT (Ford Racing, read directly): most chassis tests are roll-on runs where the wheels "are accelerated in a particular gear from a low speed to a high speed ... in one continuous sweep", and "most dyno runs are run in the 1:1 gear ... whenever possible".
- **Settings:** `gear` (default: the gear whose ratio is nearest 1.0, i.e. 4th on the T5), driveline and tyre values from the build's `VehicleDef`.
- **Clutch locked**, wheel speed = ω_e / (i_gear · i_final), road speed = wheel speed × r_tyre. VSS is driven from that speed, not from `ctl.mph`, and NDS reads in gear. The ECU sees the RPM/VSS ratio of the chosen gear.
- **Wheel torque** (what the tyre delivers to the rollers):
  `T_wheel = (T_net − J_drv·α) · i_gear · i_final · η − T_loss(ω) − T_tyre`
  - `J_drv = J_e + J_wheels / (i_gear·i_final)²`: only the parts on the car's side of the tyre. INFERENCE: standard rigid-body mechanics.
  - The rollers' own inertia is *not* subtracted. It is the load the tyre accelerates, so its J·α is part of wheel power. FACT (SuperFlow, read directly; its equation in words): wheel power = inertia power + dyno losses + absorber power.
  - For the RPM dynamics of an inertia run the full reflected inertia `J_e + (J_wheels + J_roll_eff)/(i_gear·i_final)²` applies (§3.2.3).
  - η is `VehicleDef.driveline_efficiency`, which replaces the literal 0.92 (`engine.rs:1237`).
  - `T_loss(ω) = T0 + c·ω` and `T_tyre` are new optional vehicle fields (an amendment requested of engine-physics §6; default 0). INFERENCE (S&B, summary): losses "do increase with speed", and the fixed part "can be taken to remain constant even if the engine is tuned".
  - FACT (Ford Racing): "as the gear ratio strays from a 1:1, the efficiency drops". A per-gear η is an open decision (7).
- **Reported:**
  - wheel torque and wheel power, as the measured values;
  - the plant's crank torque as a separate column. A real chassis dyno must back-calculate crank power; the sim knows it exactly.
  - A coast-down (MAHA's method, FACT, BA052301 §9.2.2: "the drag power, which is automatically determined after the clutch is disengaged") can be offered as a run option, to show the drag-added estimate against the known crank torque. Not in D4's minimum.
- **Reflected car mass is not on a chassis dyno.** The car does not move on rollers. FACT, arithmetic: the 1,550 kg car on the road reflects 1550·0.316²/(1.94·2.73)² = 5.5 kg·m² in 2nd and 20.8 kg·m² in 4th. On the dyno only the rollers (`drum`), wheels and driveline are reflected.

### 3.4 Start state and conditioning

The sim has no sensor noise. INFERENCE: run-to-run spread comes only from state (ECT, ACT, KAM and its timers, the starting RPM and the transient into the run). FACT (DTec, read directly): "Accuracy is not important, repeatability is!"

- **Start state:** each run records the snapshot it started from (name and a `fnv1a64` hash of the snapshot's RAM, KAM and plant state), or `none`. For A/B, both runs start from the same snapshot (§4.7).
- **Coolant hold** (`ect_c`, default: hold at the value at run start): a cooling tower. The thermal block (`engine.rs:1256-1268`) is bypassed for ECT while the hold is on.
  - INFERENCE: at WOT, `heat_in` is 244 W per kg/h (`engine.rs:1258`) against a radiator of (150 + 0.15·RPM + 15·kph)·thermostat (`engine.rs:1261`). With 0 mph a long mapping session can creep ECT. A9L takes 2-4° of WOT spark at 236-246 °F (§2).
  - FACT (80/1269 consolidated 1989): coolant within "± 5 K" of the thermostat temperature.
- **Intake air hold** (`act_c`, optional): ACT normally relaxes to ambient plus soak with τ 60 s (`engine.rs:1266-1268`). The record stores ACT at start and end either way.
- **Ambient** comes from `ctl.ambient_c` (default 20 °C, `engine.rs:632`) and `cfg.baro_kpa` until EP1, then from the build's `Environment`.

### 3.5 Correction standards

**Convention.** corrected = raw × CF, applied to torque and power alike. The raw run is stored; CF is computed from the run's recorded environment when the run is read.

**Inputs:**
- Total pressure p (mbar) and air temperature t (°C), each per standard below.
- The standards take the temperature of the air drawn in by the engine, upstream of the air cleaner. FACT (80/1269 consolidated): measured "within 0,15 m upstream" of the air cleaner. The dyno uses ambient, not ACT, which is measured after the intake has heated the air.
- Vapour pressure p_v = RH · p_sat(t), with p_sat [hPa] = 6.11 · 10^(7.5·t / (237.7 + t)). FACT (DTec, read directly).
- Dry pressure p_d = p − p_v.

| Id | Display | Formula | p | T | Reference | Validity flag |
|---|---|---|---|---|---|---|
| `sae_j1349` | `SAE J1349` | CF = 1.176·[(990/p_d)·((t + 273)/298)^0.5] − 0.176 | dry, mbar | t °C + 273, as printed | 25 °C, 990 mbar dry, RH 0 | outside 15-35 °C or 900-1050 mbar dry |
| `din_70020` | `DIN 70020` | CF = (1013/p)·((t + 273)/293)^0.5 | total, mbar | t °C + 273, as printed | 20 °C, 1013 mbar; humidity ignored | none stated (UNKNOWN) |
| `eec_80_1269` | `EEC 80/1269` | α = (99/p_s)^1.2·(T/298)^0.6 | dry, kPa | K = t + 273.15 | 298 K, 99 kPa dry | outside 0.93-1.07, or T outside 288-308 K, or p outside 80-110 kPa |
| `eec_80_1269_1980` | (session only) | K = (990/p_s)·(T/298)^0.5 | dry, mbar | K | 298 K, 990 mbar dry | outside 0.96-1.06 |
| `sae_j607` | (session only) | CF = (1013/p_d)·((t + 273)/288)^0.5 | dry, mbar | t °C + 273 | 15 °C, 1013 mbar dry | none |
| `raw` | `Uncorrected` | CF = 1 | | | | |

Evidence for each row:
- **SAE J1349.** FACT (wahiduddin.net/calc/cf.htm, equation image read directly): AUG2004 `cf = 1.176·[(990/Pd)·((Tc+273)/298)^0.5] − 0.176`; JUN90 used 1.180/0.180.
  - FACT, arithmetic: 1/0.85 = 1.17647 and 0.15/0.85 = 0.17647, so the AUG2004 form is "correct indicated power by density, less 15 % friction".
  - INFERENCE (wahiduddin, summary): the intended range is 15-35 °C and 900-1050 mbar. AUG2004 prefers measured friction power, with 85 % only when no friction data exist.
  - INFERENCE (SAE Mobilus, summary): the current revision is J1349_202511. Its text, and that of _201109, is UNKNOWN (paywalled).
  - The `sae_j1349` id is therefore the AUG2004 printed form, and the run record says so (`"revision": "AUG2004"`).
  - Conflicts left visible: Sodré and Soares (2003) give an older pure-density form with T0 = 302.4 K. MAHA's manual prints the ISO form under the J1349 name. Neither is used.
- **DIN 70020.** FACT (MAHA BA052301 §2.9.3, read directly): Ka = (1013/p)·(T/293)^0.5 with p "Atmospheric pressure at the dyno" and T "Air temperature at the dyno in Kelvin (0°C = 273 K)". Worked example: "ambient temperature T = 17°C = 290K" at 936 mbar gives "Ka = 1.07671".
  - FACT, arithmetic: 1013/936·√(290/293) = 1.07671; with 1013.25 it would be 1.07698. The constant is therefore 1013, not 1013.25.
  - FACT, arithmetic: with t + 273.15 the same example gives 1.07699, and 20 °C gives 1.00026 instead of 1. The temperature offset is therefore 273, as printed, as for J1349 and J607.
  - DTec (read directly) gives the same formula with the same offset: "DIN 70020, corrected to 20ºC & 1013mBar: K = (1013/Pabs) x ((Temp+273) / 293) ^ 0.5". Sodré eq. 1 (read directly) gives the same form, and its text says it "does not account for air humidity".
  - The DIN text itself is UNKNOWN: withdrawn, and not found online. The only worked example is MAHA's, a dyno manual and not the standard.
- **EEC 80/1269.** Two different formulas carry this name. The display `EEC 80/1269` means the form as amended by 88/195/EEC.
  - FACT (80/1269 consolidated to 25.07.1989, §6.4.1, read directly): αa = (99/Ps)^1.2·(T/298)^0.6, with Ps "the total barometric pressure minus water vapour pressure" in kPa, and Pso = 99 kPa "based on a total pressure of 100 kPa and a water vapour pressure of 1 kPa". Test window 288-308 K and 80-110 kPa. Valid if 0.93 ≤ αa ≤ 1.07; beyond that "the correct value obtained shall be given and the test conditions ... precisely stated" (§6.4.1; the words "correct value" are as printed).
  - FACT (UN/ECE R85 §5.4.1, OJ L323 7.11.2014, read directly): the identical formula and limits. FACT (Sodré eq. 4, read directly): ISO 1585 has the same form. INFERENCE (Sodré, summary): its reference values are p0 = 1.000 bar, pv0 = 0.010 bar, T0 = 298 K.
  - FACT (80/1269 as published, OJ L375 31.12.80 §5.2, read directly): the 1980 form K = (990/ps)·(T/298)^0.5, valid 0.96-1.06. It is kept as `eec_80_1269_1980` for session use.
  - The 88/195 temperature exponent is zero when an automatic air temperature control is still working at 25 °C (FACT, same text). The sim has no such control, so the exponent stays 0.6.
- **Others, not offered in the UI:**
  - `sae_j607` ("STD"). FACT (DTec): "corrected to 15ºC, 1013mBar". FACT (Ford Racing): "SAE J1349 typically about 4% lower than SAE J607".
  - ISO 1585 equals the 88/195 form above. ISO 1585:2020 adds a factor for turbocharged engines with ambient compensation; its text is UNKNOWN.
  - JIS D1001: the sources conflict (Sodré gives exponent 0.75, MAHA the ISO form). Not implemented.
  - J1349's fuel correction: UNKNOWN.

**Cross-check table.** FACT, my arithmetic with the formulas above. RH 0 unless stated; p is total pressure; p_v from Magnus.

| Condition | p_v (mbar) | J1349 AUG04 | J1349 JUN90 | J607 | DIN 70020 | EEC 80/1269 (88/195) | EEC 1980 |
|---|---|---|---|---|---|---|---|
| 990 mbar, 25 °C (SAE reference) | 0 | 1.0000 | 1.0000 | 1.0408 | 1.0319 | 1.0003 | 1.0003 |
| 1013 mbar, 20 °C (DIN reference) | 0 | 0.9636 | 0.9635 | 1.0086 | 1.0000 | 0.9633 | 0.9693 |
| 936 mbar, 17 °C (MAHA example) | 0 | 1.0510 | 1.0512 | 1.0860 | **1.07671** | 1.0526 | 1.0437 |
| 950 mbar, 35 °C, RH 50 % | 28.0 | 1.1078 | 1.1082 | 1.1362 | 1.0933 | 1.1113 | 1.0919 |
| 1000 mbar, 25 °C, RH 30 % | 9.5 | 0.9994 | 0.9994 | 1.0403 | 1.0216 | 0.9997 | 0.9997 |

- The EEC columns give 1.0003 at 25 °C because they use K = t + 273.15 against 298. The J1349, J607 and DIN columns use t + 273, as printed, and give exactly 1 at their own references.
- J607 sits 4.1 % above J1349 at the SAE reference, in line with Ford's "about 4%".

**What correction can and cannot do:**
- Two runs under the same environment have the same CF. A percentage delta is unchanged by correction; an absolute delta is scaled by CF.
- FACT (Ford Racing, read directly): the factors correct "only for the change in the density of the air ... and cannot account for things like engine borderline spark sensitivity. As inlet air temperature increases, the PCM will generally retard spark." The ECU columns show when that happened.
- **Before EP1 the environment is partial.** No command sets `baro_kpa` (FACT: it is a config field, `engine.rs:417`). The plant has no humidity term. The ECU's BP input is fixed at `A9L_BP_HALF_PERIOD` whatever baro is (`engine.rs:852-853`).
  - So in D1 the correction is a pure function with unit proofs. Its inputs are `ambient_c`, `baro_kpa` and RH 0.
  - The RH and baro fields of a run's environment are accepted only once EP1 makes the plant breathe that air. An RH input before then would move corrected numbers while raw ones stay put.
- **Fuel** (from `Environment.fuel`) is recorded with the run. No listed standard corrects for it, except J1349's UNKNOWN fuel clause.

### 3.6 Logged channels

Each column has a `kind`, which tells a reader how far to trust it:
- `ecu`: strategy RAM through the ledger, exact to the emulation.
- `measured`: decoded by the plant from the module's real output edges, exact.
- `model`: computed by the engine model.
- `dyno`: the rig's own quantities.

| Column | Unit | Kind | Source |
|---|---|---|---|
| `t_s` | s | dyno | emulated time since run start |
| `rpm` | RPM | dyno | plant `state.rpm` |
| `alpha` | rad/s² | dyno | commanded rate (sweep), finite difference (inertia), 0 (steady) |
| `torque_nm` | N·m | model | plant `torque_nm`, inertia-corrected (`T_net`) |
| `torque_brake_nm` | N·m | dyno | sweep `T_net − J_e·α`; inertia `T_drum`; steady `T_net` |
| `power_kw` | kW | dyno | torque_nm·ω/1000; `power_hp` = W/745.6999, `power_ps` = W/735.49875 are derived when the run is read |
| `wheel_torque_nm`, `wheel_power_kw` | N·m, kW | dyno | chassis rig only (D4) |
| `throttle` | % | dyno | `ctl.throttle` × 100 |
| `spark_cmd` | ° BTDC | ecu | `[readings] spark_adv` (A9L Saftot 0x029A) |
| `spark_fired` | ° BTDC | measured | `EngineOutputs.spark_adv` (decoded advance) |
| `spark_landed` | ° BTDC | measured | `EngineOutputs.spark_landed` (timing-light measure) |
| `lambda_target` | λ | ecu | `[readings] lambse1` (A9L 0x020A) |
| `lambda_b1`, `lambda_b2` | λ | model | plant λ per bank, in the cylinder (from the ECU's injector pulses) |
| `lambda_exh_b1`, `lambda_exh_b2` | λ | model | plant λ at the EGO after the exhaust delay |
| `closed_loop` | flag | ecu | `[readings] closed_loop` |
| `load` | (strategy units) | ecu | `[readings] load` (A9L 0x025C) |
| `maf_ecu` | raw | ecu | `[readings] maf` (A9L 0x0250); kg/h by the ledger scale |
| `airflow_kgh` | kg/h | model | plant `airflow_kgh` (what the meter sees) |
| `map_kpa` | kPa | model | plant `map_ratio × baro_kpa`. A9L has no MAP sensor; a speed-density strategy adds its own ECU column through `[ram]` |
| `pw_ms_ecu` | ms | ecu | `[readings] pw_ms` |
| `pw_ms_inj` | ms per injector | measured | `EngineOutputs.inj_pw_ms` |
| `ect_c`, `act_c` | °C | model | plant temperatures |
| `ect_ecu_f`, `act_ecu_f` | °F | ecu | `[readings] ect_f`, `act_f` |
| `spark_cell`, `fuel_cell` | row, column (fractional) | ecu | the table cursor's latest `Hit` for the spark and open-loop fuel tables in use, copied by the host at the bin edge (§3.1 step 4; D2) |
| `wot` | flag | ecu | optional `[readings] wot` (A9L Apt bit 0 at 0xD0); D2, needs a 4a amendment |
| `rev_limit` | flag | ecu | optional `[readings] rev_limit` (A9L Nlmt_flg, address UNKNOWN); D2 |
| `knock_margin_deg` | ° | model | `cycle::knock_margin` (D6, after EP5) |
| `knock_retard_deg` | ° | ecu | strategies with a knock sensor, behind the reserved `knock` capability (D6) |

**Events** are derived from flag columns and recorded as `{t_s, rpm, kind, on}`. Kinds: `wot`, `open_loop` (closed_loop falls), `rev_limit`, `knock` (after EP5), `misfire` (the share of cylinders fired drops below 1, from the `f_spark` term), `unstable` (a steady point that did not settle). A run summary lists the events, so a comparison shows when, for example, WOT enrichment started in one run and not the other.
- FACT (Ford Racing, read directly): a 420 → 430 hp "gain" after a part swap was catalyst-temperature protection richening the first run; "If the operator was monitoring the A/F ratio commanded by the PCM, the activation of catalyst temperature protection would become self-evident".

### 3.7 Sampling and determinism

- **Bins of 10 ms of plant time** (10 steps):
  - plant values are the mean over the bin;
  - ECU values are read once at the bin's last step, as a logger would;
  - flags are OR-ed over every step of the bin.
- Bin edges are fixed in plant time from the run's start. So the record does not depend on when the host drains it (every 1M instructions in `harvest`, every 20 ms routine poll, or a UI frame).
- **Steady points** are stored as one row per point (window means). Their raw bins are dropped once the point's means are taken, unless the run sets `keep_bins` (default false). INFERENCE, arithmetic: a steady run is long: 256 points at 9 s or more each is at least 230,400 bins, about 74 MB with its raw bins, and about 80 KB without them (256 rows × about 40 columns × 8 bytes).
- **The run store is outside `State`.** It is a `Session` field next to `log` and `snapshots`, so 64 snapshots do not each copy every stored run. The plant's `Dyno` holds only the control state and the bins not yet drained.
- **Size,** INFERENCE, arithmetic: a 30 s sweep is 3,000 bins × about 40 columns × 8 bytes, about 1 MB. A run of the default 1,200 s limit with every bin kept is 120,000 bins, about 38 MB (same arithmetic).
- **Snapshots during a run** are refused ("dyno run in progress"). `restore` during a run aborts it: the partial run is dropped and the restored plant's dyno state is reset to idle.
- **Replay:** `dyno` is a state-changing command, so the command log records it. Replaying the log rebuilds the run store, with the same ids and byte-identical records.
- **Run hash:** `fnv1a64` over the canonical encoding of settings, start state hash, edits and every sample's bits (the same hash the command log uses for images, bench/src/lib.rs `load` `image_hash`).

## 4. Data and API

### 4.1 Run record (JSON, schema `dyno-run/1`)

```json
{
  "schema": "dyno-run/1",
  "id": 3,
  "name": "wot spark +2",
  "hash": "fnv1a64:9c1e...",
  "strategy": { "key": "GUFB", "ledger": "fnv1a64:...", "image": "fnv1a64:..." },
  "edits": [ { "addr": 38150, "bytes": "<2 bytes>" } ],
  "start": { "snapshot": "base-warm", "state_hash": "fnv1a64:..." },
  "settings": {
    "mode": "sweep", "rig": "engine", "from": 2000, "to": 6000, "rate": 300,
    "throttle": 100, "pre_s": 3.0, "ect_c": 88.0, "act_c": null, "drum": null, "gear": null
  },
  "environment": { "ambient_c": 20.0, "baro_kpa": 101.3, "rh": 0.0, "fuel": null, "to_ecu": "fixed_bp" },
  "engine": { "build": null, "j_e": 0.25, "max_rpm": 6400 },
  "trust": {
    "plant_model": "legacy",
    "spark_response": "invented",
    "lambda_response": "invented",
    "engine_def": null,
    "absolute": "uncalibrated",
    "knock": "none"
  },
  "columns": [ { "name": "rpm", "unit": "rpm", "kind": "dyno" }, { "name": "spark_cmd", "unit": "° BTDC", "kind": "ecu", "src": "readings.spark_adv" } ],
  "samples": [ [2000.0, 18.5], [2003.0, 18.5] ],
  "points": [],
  "events": [ { "t_s": 0.0, "rpm": 2000.0, "kind": "wot", "on": true } ],
  "summary": { "peak_torque_nm": 255.1, "peak_torque_rpm": 3250, "peak_power_kw": 103.0, "peak_power_rpm": 4600 }
}
```

- Values in the example are illustrative, not measured.
- The `edits` entry is the Y word of fn9504's first (X, Y) pair: 38150 = 0x9506 = 0x9504 + 4·0 + 2. FACT: fn9504 has word width (`tables.rs:712`), and a word function is read as 4-byte pairs, X then Y (`read_function`, `tables.rs:467-483`: step 4, X at `a`, Y at `a + 2`), so 0x9504 itself is an X (RPM) value. The two bytes are a placeholder.
- `trust` values:
  - `plant_model`: `legacy` | `cycle` (EP4);
  - `spark_response` and `lambda_response`: `invented` | `cycle`;
  - `absolute`: `uncalibrated` | `calibrated` (an engine whose EP4 proof holds: the 5.0 HO, ±5 %) | `illustrative` (other engines, ±10 %);
  - `knock`: `none` | `model` (EP5).
- `samples` is row-major in `columns` order. Non-finite values become `null` (session invariant). No field carries wall-clock time.
- Correction is not stored in `samples`. `dyno_run` and `dyno_compare` return corrected values on request, with `cf`, `standard`, `revision` and `in_range`.

### 4.2 Storage

- **In the session:** `Session.dyno_runs`, at most 64 runs (the snapshot limit) and at most 256 MB of samples, ids counting from 1 per session. `load` clears it, as it clears snapshots and the log.
  - A `dyno` request is refused with "dyno store full" when its largest possible size (`max_seconds` × 100 bins × its column count × 8 bytes, or one row per point for a steady run without `keep_bins`) would take the store past 256 MB. `dyno_drop` frees space. The count limit alone does not bound memory, because one steady run with raw bins can be tens of MB (INFERENCE, arithmetic, §3.7).
- **On disk:** `eec-bench` writes a run as JSON or CSV with `dyno_export`. The core stays dependency-free and does no file I/O.
  - Until the workbench's project folder exists (component 6: "a session is a project folder per image"), the request gives the path.
  - After that, runs go to `<project>/dyno/<id>-<name>.json` (open decision 4).
- **CSV:** one header row of `name [unit]`, then the samples. The record's metadata goes in a sidecar `.json`, so the CSV opens cleanly in a spreadsheet.

### 4.3 Overlay and delta

- **Alignment:**
  - Sweeps and inertia runs are resampled onto a common RPM grid (default 50 RPM, `grid_rpm`) by linear interpolation of the raw bins. The ramp is monotonic in RPM, so this is exact to the bin resolution.
  - Steady runs are matched point by point on RPM (and load, from D2).
  - Points in only one run are listed and not differenced.
- **Delta** = B − A per column, plus `pct` for torque and power. ECU columns are differenced too, so "spark +2.00°" is visible beside "torque +x N·m".
- **Mismatch list:** `dyno_compare` returns a `mismatch` array naming every setting that differs between the runs (mode, rig, rate, gear, drum, throttle, environment, strategy key, start state hash, plant model). It refuses only when the modes differ or the RPM ranges do not overlap.
- **Smoothing** is display-only, with one filter for every run in an overlay (a centred moving average over `smooth` bins, default 0). Deltas are computed from the unsmoothed grid.
  - INFERENCE (HP Academy forum, summary): "The more smoothing applied the less precise the final curve will be". Dynomax (summary) warns against a different "sample filter" between runs.
- **Overlay count:** up to four runs (one plus three). FACT (MAHA §9.2.2, read directly): "A max. of 3 additional curves can be placed in the background."

### 4.4 Session commands

All go through `Session::execute`, are validated like `engine::Control` ranges (`engine.rs:541`), and appear in `eec-bench`'s `COMMANDS` table (`bench/src/lib.rs:85`) and therefore in MCP.

| Command | Fields | Logged | Response |
|---|---|---|---|
| `dyno` | `mode` ("steady"/"sweep"/"inertia"), `rig` ("engine"/"chassis", default engine), `from`, `to`, `rate`, `points` [rpm], `step`, `throttle` (percent 0-100, as the `engine` command), `load` (D2), `settle_s`, `settle_max_s`, `average_s`, `pre_s`, `back`, `drum`, `parasitic` [a, b, c], `gear`, `ect_c`, `act_c`, `keep_bins` (steady only), `name`, `max_seconds` | yes | the run summary: `id`, `hash`, `summary`, `events`, `time_s` |
| `dyno_runs` | none | no | per run: `id`, `name`, `mode`, `rig`, key settings, `summary`, `hash`, `edits` count, `start.snapshot` |
| `dyno_run` | `id`, `standard` (default `raw`), `columns` (default all), `every` (thin to every Nth bin) | no | the record, corrected as asked |
| `dyno_compare` | `a`, `b`, `standard`, `grid_rpm`, `smooth`, `columns` | no | `grid`, `a`, `b`, `delta`, `pct`, `mismatch`, `cf_a`, `cf_b` |
| `dyno_ab` | `base` (snapshot name), `edits` (as `poke_cal`: list of `{addr, bytes}`; from phase 5 also remap edits, §4.7), `run` (the `dyno` fields), `standard` | yes | runs A and B and returns their ids plus the `dyno_compare` result |
| `dyno_drop` | `id` or `all` | yes | the remaining count |

- `dyno` blocks until the run ends, like `routine`. It is limited by `max_seconds` (default 1,200 s, at most `MAX_RUN_SECONDS` 3,600 s).
  - Cost, INFERENCE, arithmetic from the §3.2.1 defaults: each steady point takes at least `settle_s` plus two `average_s` windows, 5 + 2·2 = 9 s, plus the slew between points, and up to `settle_max_s` 20 s when it does not settle. A 16 × 16 map is therefore at least 256 × 9 = 2,304 s emulated, and up to 256 × 20 = 5,120 s. The minimum is over the 1,200 s default, and the worst case is over `MAX_RUN_SECONDS` 3,600 s (`session.rs:575`), so a full map is one request per row (16 points, at most 320 s) or per few rows.
  - FACT (bench README): `eec-bench` runs A9L at about 20× real time, so 2,304 s is about 115 s of wall time.
- The `engine` status (`engine_status`, `session.rs:1940`) gains `power_kw`, `power_hp`, `power_ps`, `absorber_nm`, and `dyno: { mode, phase, run_id, t_s }`. `power_kw` and `power_hp` keep engine-physics §8's names.
- Refusals use plain text: "dyno run in progress", "to must be at most <max_rpm − 100>", "rate must be more than 0 and at most 3000", "no snapshot named <x>", "chassis rig needs a vehicle definition", "no engine profile for this strategy", "dyno store full".

### 4.5 eec-bench and MCP

- `eec-bench` gets the command specs above, plus `dyno_export { id, path, format: "json"|"csv", standard }`, which is bench-only because it writes files.
- MCP reuses `parse_command`, `to_json` and `COMMANDS` (`bench/src/lib.rs:12-13`), so it gets the dyno commands with no further work. Routine progress and cancel (definition-workbench component 6; `RoutineRun::cancel`, `routine.rs:593`) apply to long `dyno` requests too: progress as the point or RPM reached, and cancel drops the partial run.

Example, today's commands plus D1 (A/B on one cell of the WOT spark curve, raw edit). `ADDR` and `BYTES` stand for the address of one breakpoint's Y word and that word + 8 written as two bytes (Y is a word at 0.25° per count, `tables.rs:712`), taken from the A9L definition of fn9504; they are placeholders, not values:

```json
{"cmd":"plant","plant":"engine"}
{"cmd":"routine","text":"engine-temp 88\nhold 2000\nstart\nwait 20"}
{"cmd":"snapshot","name":"base-warm"}
{"cmd":"dyno","mode":"sweep","from":2000,"to":6000,"rate":300,"throttle":100,"name":"A"}
{"cmd":"restore","name":"base-warm"}
{"cmd":"poke_cal","addr":ADDR,"bytes":"BYTES"}
{"cmd":"dyno","mode":"sweep","from":2000,"to":6000,"rate":300,"throttle":100,"name":"B"}
{"cmd":"dyno_compare","a":1,"b":2,"standard":"sae_j1349"}
```

`dyno_ab` does the same in one request.

### 4.6 Routine steps and signals

Steps, replacing engine-physics §8's `dyno { rpm, hold_s }`:
- `dyno sweep FROM TO rate R [throttle P] [gear N] [as NAME]`
- `dyno steady RPM[,RPM...] | FROM..TO step S [throttle P] [gear N] [settle S] [average S] [as NAME]`
- `dyno inertia FROM TO drum J [gear N] [throttle P] [as NAME]`
- `dyno stop`

Rules:
- `rig chassis` is implied by `gear N`.
- A `dyno` step starts the run and returns at once. `wait until dyno-done [timeout S]` waits for it.
- A routine that ends with a run still active stops that run (like the coil faults put back at the end).

New signals:
- `power` (kW)
- `absorber` (N·m)
- `dyno-done` (flag)
- `dyno-run` (the id of the latest run, for `log`)

New `RoutineHost` methods: `dyno_start(settings) -> Result<u32, String>`, `dyno_stop()`, `dyno_status() -> DynoStatus`. Every host (Session, `BenchHost`, the UI's `Machine`, `ui/src/machine.rs:735`) implements them by calling `EngineSim::dyno`. The control, plant and ECU columns come from the core, so all three hosts run the same code for them. The only host-side part is the copy of the cursor columns at each bin edge (§3.1 step 4), which each host's run loop does in the same place.

These changes touch `Action`, `Signal`, `RoutineHost` and the `Control` range table, as the faults, controller and ignition-switch plans do. Land them in the same order those plans agree, or in one refactor (§9).

`dyno-sweep.routine` stays as it is: it is the routine that exercises the plain hold path (the module following a held engine), which P1 keeps unchanged. D1 adds a built-in `dyno-power.routine` (warm up, a WOT sweep 2000 → 6000 at 300 RPM/s, `wait until dyno-done`, `expect power` in a range set from the first run).

### 4.7 A/B workflow and remap (workbench phase 5)

- **The restore trap.** FACT: `restore` puts back the snapshot's edit record and ROM (§2). So the base snapshot defines the baseline calibration, and B's edits are applied *after* each restore. `dyno_ab` does exactly this: restore base, run A, restore base, apply edits, run B, compare. B's run record lists its edits. A third run of A from the same base must give A's hash (proof P9).
- **Edits before phase 5** are raw `poke_cal` bytes. The agent must know the scale and width: A9L 2-D spark table cells are bytes at 0.25° (`tables.rs:672-689`), and the WOT spark curve fn9504 has word values at 0.25° (`tables.rs:712`). Either way +2° is +8 counts.
- **Edits after phase 5** use an engineering-unit edit: table or curve id, a cell list, and a delta with its unit, resolved through the ledger's scale and width. "Advance 2° in these cells" then needs no scale knowledge.
  - FACT: definition-workbench phase 5 does not specify such an edit. Its Remap component lists "Edit cells, scalars and flags", a diff, the checksum and export (definition-workbench.md §5), and its phase row is "Edit, diff, checksum, export image". §9 requests it as a phase 5 amendment, so the dyno calls remap and does not duplicate it.
  - If phase 5 does not take the amendment, D2 defines the resolution itself as a thin layer over `poke_cal`: look up the table or curve in the ledger, convert the delta to counts by its scale, and write each cell at its width.
  - The `edits` field of `dyno_ab` accepts either form; the record stores the resolved bytes and the remap form.
- **Which cells to edit:** the `spark_cell` and `fuel_cell` columns (D2) tell the agent which cells the ECU used at each RPM and load. "These cells" can therefore come from a previous run rather than a guess.
- **Agent loop:**
  1. Warm up and snapshot.
  2. `dyno_ab` with an edit.
  3. Read `delta.torque_nm` and `delta.spark_cmd`, and check `events` and `mismatch`.
  4. Keep or drop the edit.

  Before EP5 the loop has no knock limit, and before EP4 the torque response to spark is the invented parabola of §5. The run record's `trust` block says so to the agent.

### 4.8 Capability gating (ledger phase 4a)

- **The dyno rides the existing `engine` capability.** The dyno is a feature of the engine plant. `engine` already requires `bench` and `dashboard` (ledger-format §6.1, 4a), so every `[readings]` role the dyno logs is present whenever the dyno is available. No new capability, no new `CONSUMERS` row and no new gate test. The `dyno*` session commands and the routine steps are added to `CONSUMERS[engine]`'s gate-site list, so `consumers_match_the_gate_sites` covers them.
- **Optional columns:** `wot`, `rev_limit` and later `knock_retard` need new *optional* `[readings]` roles. Today all roles are fixed and all are required for `dashboard` (ledger-format §4.13). This is a format change requested of 4a's follow-up (§9). A ledger without them gives `null` columns and no events of that kind, not a refusal.
- **Knock:** `knock_margin_deg` comes from the plant (EP5) and needs no capability. `knock_retard_deg` reads strategy RAM and goes behind the reserved `knock` capability (ledger-format §4.18) once that is defined.
- **Chassis rig:** needs the build's vehicle definition (EP1). It is not a ledger capability, because the vehicle is not part of the strategy.
- **Unknown strategy:** every dyno control is disabled, and `Unknown strategy` takes precedence (ledger-format §6.1 notes). A disabled `Tab` cannot carry a tooltip, so the text goes on a wrapping `div` (§6).

## 5. Trust: what the numbers mean, per phase

### 5.1 What is real and what is model

- **Real, exact to the emulation:**
  - the strategy's code and calibration;
  - what it commands (spark advance, injector pulses, ISC and EVR duty);
  - every `ecu` and `measured` column.
- **Model before EP4:**
  - FACT: MBT = 25 + 15·(1 − MAP ratio) (`engine.rs:1188`);
  - f_spark = 1 − ((adv − MBT)/40)², clamped 0.1-1 (`engine.rs:1198`);
  - f_λ = 1 − 1.2·(λ − 0.9)² (`engine.rs:1204`);
  - a constant VE and an invented throttle area (`engine.rs:1115`).
  - INFERENCE: so on today's model a spark delta shows the parabola's slope, not the engine's. A fuel delta shows the effect of a real change in delivered fuel through an invented efficiency curve.
  - D1 therefore proves the *mechanism* (control, measurement, records, compare, determinism) and not tuning truth.
- **From EP4:**
  - torque comes from the per-event cycle (`cycle.rs`): MBT from the burn, Chen-Flynn friction;
  - the 5.0 HO is calibrated: its re-rated peaks hold within ±5 % (engine-physics §9, EP4 proof);
  - other engines (BOA, Duratec) are illustrative at ±10 %.
  - INFERENCE: deltas are then more trustworthy than absolutes, because A and B share every systematic error of the model and of the start state. The phrase applies properly only from here.
- **From EP5:** borderline spark and knock margin exist. Before EP5, spark advanced past the knock limit still shows a torque gain.
- **Correction** changes absolute numbers, not percentage deltas (§3.5).

### 5.2 Per-engine status (feeds `trust.absolute`)

| Engine definition | Before EP4 | After EP4 |
|---|---|---|
| None (today's `EngineConfig`, A9L) | `uncalibrated` | n/a (replaced by `ford-302-ho-1989`) |
| `ford-302-ho-1989` | `uncalibrated` | `calibrated` once the EP4 proof passes |
| `ford-cosworth-boa-2.9-24v` | not runnable (inertia UNKNOWN, FACT: `definitions/engines/ford-cosworth-boa-2.9-24v.toml:57`) | `illustrative` |
| Others | n/a | `illustrative` |

### 5.3 How it is shown

- **In run records, session output, CSV sidecars and MCP:** the `trust` block and the column `kind`s, as above.
- **Not in the UI.** The UI copy rule allows no source, hedge or accuracy text, and engine-physics §1.1 already decided "never in the UI; labels in session output and files". The UI steers by function instead:
  - Compare opens on `Delta`.
  - Published peaks (EP4, from the parsed `[ratings]`) are drawn as points with no source text, as engine-physics §8 specifies. They appear only for a `calibrated` engine.
- This file and the bench README carry the explanation.

## 6. UI

**Home** (an amendment requested of ui-polish §6, which is the only place homes are specified):
- The Instruments window gets a fourth tab, `Dyno`, after `Curves` (`ui/src/instruments.rs:173-183`).
- The Engine tab's hold switch becomes `Dyno` (ui-polish §3.1, already decided) and keeps working as today's manual hold.
- Nothing is rendered before D3 ships.

**Layout:**
- Top row: run type segments `Steady  Sweep  Inertia`; rig segments `Engine  Chassis` (Chassis rendered from D4); fields; `Start run` and `Stop run`.
- Middle: the plot with `Overlay  Delta` segments and units `kW  hp  PS`.
- Under the plot: the ECU traces, sharing the RPM axis.
- Right: the run list.

**Strings** (ui-polish §3.1 terms, minimal, functional):

| Element | Text |
|---|---|
| Tab | `Dyno` |
| Run type | `Steady`, `Sweep`, `Inertia` |
| Rig | `Engine`, `Chassis` |
| Fields | `From`, `To`, `Step`, `Rate`, `Throttle`, `Gear`, `Drum`, `Settle`, `Average`, `ECT`, `ACT` (the coolant and intake holds; units as field suffixes: `rpm`, `rpm/s`, `%`, `kg·m²`, `kg`, `s`, `°C`) |
| Correction picker | label `Correction`; items `SAE J1349`, `DIN 70020`, `EEC 80/1269`, `Uncorrected` |
| Buttons | `Start run`, `Stop run`, `Compare`, `Export` |
| Plot | `Overlay`, `Delta`; axes `RPM`, `Torque`, `Power`; units `N·m`, `kW`, `hp`, `PS` |
| Readouts | `Torque`, `Power`, `Absorber`, `CF` |
| Run list columns | `Run`, `Type`, `Rate`, `Gear`, `Peak torque`, `Peak power`, `CF` |
| ECU traces | `Spark`, `λ`, `λ target`, `Load`, `MAF`, `Injector PW`, `Knock margin` (from D6) |
| Event markers | `WOT`, `Open loop`, `Rev limit`, `Misfire`; `Knock` (from D6) |
| No value | `--` |
| Disabled, no engine profile | tooltip `No engine profile for this strategy`, on a wrapping `div` around the `Dyno` tab (below) |
| Disabled, Chassis without a vehicle | tooltip `No drivetrain profile` (on a wrapping `div`, below) |
| Disabled during a run (Engine tab RPM, throttle, gear) | the driven pattern of ui-polish §5.3; tooltip `Driven by Dyno` |

Notes:
- **Tooltips on tabs and segments.** FACT: the Instruments tabs are gpui-component `Tab`s (`ui/src/instruments.rs:16, 173-183`), and 4a disables the Dashboard tab with no tooltip because "gpui-component 0.8.1's `Tab` has no tooltip" (ledger-format.md §6.6, 4a). ui-polish.md:741 gives the fix: "where a disabled item shows no tooltip, put the tooltip on a wrapping `div` with an id". The `Dyno` tab is disabled on a strategy without the `engine` capability, and its tooltip `No engine profile for this strategy` (or `Unknown strategy`) goes on a wrapping `div` with an id. The `Chassis` segment is a `ToggleGroup` item, which ui-polish.md:741 also flags, so it does the same. Buttons such as `Start run` need no wrapper: a gpui-component `Button` shows its tooltip when disabled (ui-polish.md:741).
- `Drivetrain` is not yet a glossary term. ui-polish §3.1 keeps `Vehicle` for the Manual / Bench / Engine selector, and "build" is not a glossary term, so the chassis tooltip needs a glossary entry (requested in §9).
- `Start run` and `Stop run`, not `Run`, because ui-polish keeps `Run` for the transport button and `Start` for the engine.
- A CF outside the standard's validity range is shown in WARN colour, with no text.
- Settings that differ between compared runs are shown in WARN colour in the run list, with no text.
- No source, hedge, accuracy, phase or plan text anywhere. The explanatory note in the Engine panel (`ui/src/panels/engine.rs:269-272`) already breaks the copy rule; ui-polish handles it, and this plan adds nothing like it.

**Plot primitive:** `render_curve` (`ui/src/instruments.rs:593`) is the only plot and is hand-drawn on canvas; the UI has no plot dependency. D3 factors it into a shared line plot with several series, a shared X axis, a cursor readout and a delta mode. The Curves tab then uses the shared plot too.

**UI host:**
- The UI does not use `Session` (controller.md §0, item 1). Its `Machine` implements `RoutineHost`, so the dyno works there through the same core code.
- A UI run is deterministic from its start state. It is *reproducible from a log* only once the UI has a command log: controller C2 (`apply_engine_settings` and the UI log) or the answer to controller open question Q1. D3 depends on that.
- The UI's run store is a `Machine` field with the same 64-run and 256 MB limits.

## 7. Validation

| Proof | Phase | Pass condition |
|---|---|---|
| P1. Off means off | D1 | `tests/tfi_golden.rs` and every existing engine, routine and session test pass unchanged with no run active. The A9L image must be present for this proof: FACT, `tfi_golden.rs` "Skips if the A9L image is not in the research corpus" (`:5`) by returning early when `common::a9l_image()` is `None` (`:26`), as `tests/edis_a9l.rs:259` does. D1's proof run fails if the image is absent rather than passing on an early return |
| P2. Replay | D1 | The same command log replayed twice gives byte-identical `dyno_run` output and equal hashes. A `dyno` request in `Session` and a `dyno sweep` step in `BenchHost`, both started from the same machine and plant state (the session's `Cpu` and `EngineSim` cloned into the `BenchHost`, since `BenchHost` has no snapshots), give equal sample arrays. The D1 columns are compared; `spark_cell` and `fuel_cell` do not exist until D2 |
| P3. Inertia term | D1 | Sweep at 300 and 600 RPM/s: `torque_nm − torque_brake_nm` = 7.854 and 15.708 N·m (J_e = 0.25) at every bin of the ramp (after `pre_s`, before `to`; α is 0 in the `pre_s` hold and differs on the `back` ramp), to 1e-9 |
| P4. Sweep against steady | D1, again in D5 | A9L, WOT, inertia-corrected sweep at 300 RPM/s against steady points every 500 RPM from 1500 to 6000: within 2 % at each point (a proposed threshold, to be confirmed by the first run). Expected sources of difference: manifold filling lag (`engine.rs:1118-1122`), the 15 ms MAF lag, per-PIP ECU updates, and the recent-sparks mean in `f_spark`. At 100 RPM/s the difference must shrink |
| P5. Inertia chain | D1 | Inertia run 2000 → 6000 with an 8 kg·m² drum: drum torque plus J_e·α equals the bin-mean plant `torque_nm` within 1 % at each bin above 2200 RPM; the run lasts 8-20 s |
| P6. Correction | D1 | CF = 1.0000 at each standard's reference conditions (J1349 990 mbar dry, 25 °C; DIN 1013 mbar, 20 °C; EEC 99 kPa dry, 298 K). DIN at 936 mbar and 17 °C = 1.07671 (MAHA's worked example). Every row of the §3.5 table to 4 decimals. p_sat(25 °C) = 31.61 hPa |
| P7. Compare | D1 | A run compared with itself gives zero deltas and an empty `mismatch`. After an A/B with +8 counts on the Y word of one WOT spark curve breakpoint: `delta.spark_cmd` is +2.00° at that breakpoint's RPM, falls linearly to 0 at the neighbouring breakpoints, and is 0 beyond them (beyond the last breakpoint it stays +2.00°). This assumes fn9504 interpolates linearly between its (X, Y) pairs (INFERENCE from the 1-D function format, `tables.rs:411`); the first run confirms it |
| P8. Conditioning | D1 | Two 16-point steady runs at WOT from the same snapshot, one without the hold and one with it. Without the hold, `ect_c` drifts by more than 2 °C over the run (a proposed threshold; if the plant does not drift that far at 0 mph, the snapshot is taken below thermostat temperature so that it does), and any WOT spark change shows in `spark_cmd`. With the hold, the drift is under 0.5 °C and `spark_cmd` shows no coolant-driven change. The hold-on case alone passes by construction (the thermal block is bypassed for ECT, §3.4), so the proof is the pair |
| P9. A/B | D1 | `dyno_ab` gives the same two records as the manual sequence of §4.5. A third run from the base gives A's hash |
| WOT event | D2 | With the `wot` role on A9L: a sweep at 75 % throttle has no `wot` event; one at 80 % has one, and its `lambda_target` follows the open-loop WOT value |
| P2 with cursor columns | D2 | P2 rerun with `spark_cell` and `fuel_cell` included, the `BenchHost` cursor cloned from the session's: equal sample arrays |
| Load hold | D2 | The load controller holds the plant's air per cylinder within ±1 % at every steady point of a 16 × 16 grid, run as 16 requests of one row each (§4.4); `spark_cell` lands in the expected cell |
| Remap edit | D2 (after phase 5) | "+2° in cells (r, c)" by table id and unit gives `delta.spark_cmd` = +2.00° at points whose `spark_cell` is (r, c) |
| UI | D3 | Screenshots on A9L; ui-polish §8 copy checklist passes; the `Dyno` tab is disabled on a strategy whose ledger lacks `engine`, and hovering it shows `No engine profile for this strategy` from its wrapping `div`; a UI run and a session run from the same snapshot have equal hashes (after controller C2) |
| Chassis | D4 | Steady in 4th: `wheel_torque_nm` = T_net·i·η − losses exactly. ECU VSS ÷ RPM matches the gear. 2nd against 4th at the same engine RPM: identical crank torque; wheel torque differs only by ratio and modelled loss |
| Calibrated | D5 | 5.0 HO re-rating: 372.9 N·m at 3000 and 205 hp at 4200, each within ±5 % (EP4's proof, run as a dyno sweep and as steady points). The run's environment is the J1349 reference, 990 mbar dry, 25 °C, RH 0, so CF = 1 and the raw and `sae_j1349` numbers are the same; the ±5 % applies to that number. A spark sweep at 3000 WOT peaks within 0.5° of `cycle::mbt` |
| Knock | D6 | `knock_margin_deg` at steady points equals `cycle::knock_margin`. On ON 85 at 3000 RPM, the borderline spark found by the run equals `cycle::borderline` within 0.5° and is 26.0 ± 0.5° (engine-physics §9 gives "26.0° against about 22°" with no tolerance; ±0.5° is proposed); advancing past it raises `knock` events |
| Agent | D7 | An agent, using only MCP, runs "advance 2° in these cells, run, compare" end to end and reports the delta and events |

## 8. Phases

| Phase | After | Delivers | Proof |
|---|---|---|---|
| **D1. Mechanism** on today's engine model | workbench 4a merged | `src/dyno.rs`; the `Dyno` sub-state in `EngineSim`; steady, sweep and inertia runs on the engine rig; absorber torque, inertia-corrected torque, power; coolant and intake holds; 10 ms sampler with `ecu` columns from 4a `[readings]`; run store in `Session`; correction functions (§3.5); `dyno`, `dyno_runs`, `dyno_run`, `dyno_compare`, `dyno_ab`, `dyno_drop`; `engine` status power fields; routine steps and signals in every host; `eec-bench` specs and `dyno_export`; a new built-in `dyno-power.routine` | P1-P9 |
| **D2. Mapping and A/B** | D1; the `[readings]` amendment; workbench phase 5 for the remap edit row | Load controller (target: plant air per cylinder, or the ECU `load` role) for RPM × load grids; `spark_cell` and `fuel_cell` from the table cursor; `wot` and `rev_limit` columns and events; remap edits in `dyno_ab` once phase 5 exists | D2 rows of §7 |
| **D3. UI** | D1; controller C2 (UI apply point and log); ui-polish §6 home | The `Dyno` tab; the shared plot primitive (overlay, delta, cursor); run list; export; driven Engine-tab controls during runs. This is engine-physics EP8's "Dyno routine plot" | D3 row of §7 |
| **D4. Chassis rig and environment** | engine-physics EP1 (`VehicleDef` and `Environment` drive the plant, BP from baro, moist air) | Chassis rig (§3.3); driveline loss and tyre fields; wheel-speed VSS; correction from the build's environment including RH and baro; `No drivetrain profile` gate | D4 row of §7 |
| **D5. Calibrated numbers** | engine-physics EP4; EP1 (the run's environment must drive the plant, §7 D5 row) | Torque from the per-event cycle; `trust` from the engine definition; typed `[ratings]` (peak power and torque with RPM and standard) parsed into `EngineDef`; published peaks drawn on the plot | D5 row of §7, which is EP4's own proof |
| **D6. Knock** | engine-physics EP5; the `knock` capability defined | `knock_margin_deg`, `knock` events; `knock_retard_deg` for strategies with a knock sensor | D6 row of §7 |
| **D7. Agent** | workbench phase 6 (MCP) | Nothing new in the core: MCP exposes the commands; progress and cancel for long runs | D7 row of §7 |

The owner's staging holds:
- the mechanism first, on today's model, after 4a;
- real numbers after EP4;
- knock with EP5;
- the chassis rig after EP1.

D2 and D3 can run in parallel after D1.

## 9. Dependencies and amendments requested

- **definition-workbench phase 4a** (branch `ledger-4a`, 14 commits from `ecfc395`). It rewrites the code the dyno hooks:
  - `engine.rs`: `EngineConfig.ledger`, `for_ledger`, `A9lReadings::read_with`; `physics` changes by one line (the air-pump bits come from the profile, `prof.bidi_am1` and `bidi_am2`); `run_mode` and `EngineControls` are untouched;
  - `session.rs`: the `Command` enum, `engine_cmd`, `set_plant`;
  - `routine.rs` gates; bench; the UI Instruments and Engine panel.

  D1 starts after it merges.
- **definition-workbench phase 5 (remap):** an edit by table or curve id, a cell list, and a delta with its unit (for example `° BTDC`), resolved through the ledger's scale and width, returning the bytes written. `dyno_ab` and the agent loop (§4.7) depend on it. Without it, D2 adds the same resolution over `poke_cal` (§4.7).
- **engine-physics §9 and EP4 proof environment.** FACT: EP4's VE is calibrated at "100 kPa / 303 K" (engine-physics.md:167, :331 at 089278d), `Environment::default` is 101.3 kPa, 298.15 K, RH 0 (`defs.rs:1674-1676`), and the ±5 % proof (engine-physics.md:1075) names no correction standard or environment. FACT, arithmetic (J1349 AUG2004 form): CF = 0.9733 at 1013 mbar dry and 25 °C, and 0.9980 at 1000 mbar and 30 °C, so the environment alone moves the result by up to 2.7 points of the ±5 % band. Requested: EP4's proof names the same environment as D5 (the J1349 reference, CF = 1), so D5 and EP4's proof are one test.
- **ledger-format, 4a follow-up:** optional `[readings]` roles `wot` (flag), `rev_limit` (flag) and later `knock_retard` (number, °). They are optional and outside the `dashboard` requirement. The `dyno*` gate sites are added to `CONSUMERS[engine]`.
- **engine-physics:**
  - §8 "Dyno routine" points here (done with this plan: one cross-reference line).
  - Also requested: §8's routine step `dyno { rpm, hold_s }` is replaced by §4.6 here; EP4's proof "on a dyno routine" is D5's run; EP8's "Dyno routine plot" is D3.
  - §6 vehicle schema: optional `driveline.loss_fixed_nm`, `driveline.loss_per_rads`, per-gear efficiency, `wheels.inertia`, `tyre.loss_nm`.
  - `[ratings]` parsed as typed fields of `EngineDef`.
- **ui-polish §6 and §3.1:** the `Dyno` home and strings of §6 here; `Driven by Dyno` as a third value of the §5.3 driven tooltip; a glossary entry for `Drivetrain` (the chassis gate tooltip `No drivetrain profile`), since `Vehicle` is reserved for the selector; and the wrapping-`div` tooltip for the disabled `Dyno` tab (§6), which the Dashboard tab could share.
- **controller:** C2's apply point and UI command log cover the dyno commands; open question Q1 decides whether the UI moves onto `Session`.
- **faults, controller, ignition-switch:** the same `Action`, `Signal`, `RoutineHost`, `EngineSettings`/`Control` and UI apply point are being changed by all four plans. Sequence them or land one refactor first.
- **ignition-edis:** torque counts per firing (E1-E3 done), so an EDIS limp-home or an open coil shows as lost torque on the dyno. The dyno assumes no TFI, no V8 and no cylinder count.
- **dcl-model:** no overlap beyond `lib.rs` module lines. DCL is a separate logging path; the dyno reads RAM through the ledger.

## 10. Open decisions (recommendation first)

1. **What `SAE J1349` computes.** Recommendation: the AUG2004 printed form (1.176/0.176), recorded as `"revision": "AUG2004"`, until the current text is read. Alternative: the measured-friction form CP = (OP + FP)·d − FP, using the plant's own friction, which the sim knows exactly. Its exact wording in the standard is UNKNOWN (INFERENCE from SuperFlow's description), so it waits.
2. **What `EEC 80/1269` means.** Recommendation: the 88/195 form (= ISO 1585 = ECE R85), with the 1980 form available as `eec_80_1269_1980` in session output only.
3. **Default correction.** Recommendation: `SAE J1349` for A9L and US engines (the 5.0's rating is "SAE net"); per build later. Alternative: `DIN 70020` for European builds (BOA).
4. **Where runs live on disk.** Recommendation: the workbench project folder (`<project>/dyno/`) once it exists; until then, explicit paths through `dyno_export`. Alternative: next to the command log.
5. **Absorber model.** Recommendation: kinematic (ideal speed and ramp control), which is deterministic and needs no tuning. Alternative: a simulated eddy-current absorber with a PI controller and tracking error. It adds realism that does not help a comparison.
6. **Sweep display torque.** Recommendation: inertia-corrected (`torque_nm`), so sweeps overlay steady runs; the brake value is one switch away in session output. Alternative: brake torque, as an uncorrected load cell reads it.
7. **Chassis driveline loss.** Recommendation: `T0 + c·ω` plus η from the vehicle file, η per gear optional. Alternative: η only. That is simpler, but it cannot show the fixed losses S&B describe.
8. **Default drum.** Recommendation: engine rig 8 kg·m², chassis rig 300 kg (MAHA's per-axle figure). Alternative: size the drum per run for a 10 s pull.
9. **Bin size.** Recommendation: 10 ms. Alternative: 1 ms raw, which is 10× the storage for no gain at sweep rates of 600 RPM/s or less (6 RPM per 10 ms).
10. **Capability.** Recommendation: ride `engine` (§4.8). Alternative: a new `dyno` capability, which adds a `CONSUMERS` row and a test but gates nothing `engine` does not.

## 11. Risks and UNKNOWNs

**Risks:**
- **Over-trust before EP4 and EP5.** An agent told "advance 2°, run, compare" gets a confident delta from an invented spark curve and no knock limit. Mitigation: the `trust` block in every record and response, D1-D4 records marked `invented`, and a later D6 rerun of any spark recommendation.
- **The ECU's view of the environment is fixed until EP1.** INFERENCE: changing `ambient_c` changes the plant's air and ACT, but BP stays at the constant. Corrected numbers across temperatures therefore mix a real density effect with ECU spark-vs-ACT behaviour. That is realistic for ACT but not for baro.
- **A9L WOT needs > 77 % throttle**, and the rev limiter cannot fire. A "full-throttle" run at 75 % is a part-throttle run, and "rev limiter events" will never appear on A9L.
- **Hot-spot conflicts** with faults, controller and ignition-switch (§9).
- **Long mapping runs** exceed the default routine and run limits (§4.4): a 16 × 16 steady map is at least 2,304 s and up to 5,120 s, so it is split into rows. Long `dyno` requests need progress and cancel (component 6).
- **Memory.** The steady case dominates: one 16 × 16 steady run is about 74 MB if it keeps its raw bins, against about 1 MB for a 30 s sweep. Hence steady runs drop raw bins by default, and the store is bounded at 256 MB as well as 64 runs (§4.2). The UI keeps its own store with the same limits.
- **Correction constants come from secondary sources** for J1349 (current revision) and DIN 70020. Only EEC 80/1269 and R85 were read as primary texts.

**UNKNOWNs:**
- The SAE J1349_202511 and _201109 texts: formula, limits, friction method and fuel correction.
- The DIN 70020 primary text and its validity limits.
- The ISO 1585:2020 §6 formula and its turbocharged factor.
- The JIS D1001 temperature exponent.
- The RAM address of A9L Nlmt_flg.
- What drives the TAR input on a real A9L module (engine-sim-a9l.md:467), and so whether a real sweep would arm accel enrichment.
- The A9L background-loop period (a9l-tables-and-idle.md:603). It can be measured as the interval between executions of 0x58B0, and it bounds how fast a steady point can settle.
- Whether any target strategy limits RPM or alters spark in neutral with VSS 0 at high RPM (engine rig).
- The BOA engine inertia (`ford-cosworth-boa-2.9-24v.toml:57`); the `t4j1-on-boa` override of 0.18 kg·m² is a placeholder.
- Representative drum inertia for makes other than MAHA.

## 12. Sources

- 80/1269/EEC consolidated to 25.07.1989 (with 88/195/EEC and 89/491/EEC): αa formula, limits, test conditions, accuracy, stabilisation. https://legislation.gov.uk/eudr/1980/1269/pdfs/eudr_19801269_1989-07-25_en.pdf (read directly)
- 80/1269/EEC as published: Ka = (990/ps)(T/298)^0.5, 0.96-1.06. https://eur-lex.europa.eu/legal-content/EN/TXT/PDF/?uri=CELEX:31980L1269 (read directly)
- 1999/99/EC: Annex I aligned with R85. https://eur-lex.europa.eu/legal-content/EN/TXT/PDF/?uri=CELEX:31999L0099 (read directly)
- UN/ECE R85 §5.4.1. https://eur-lex.europa.eu/legal-content/EN/TXT/PDF/?uri=CELEX:42014X1107(01) (read directly)
- ISO 1585:2020 preview (foreword, §5.3). https://cdn.standards.iteh.ai/samples/70078/584ea45965bb4b14b2565dfe1bd047d9/ISO-1585-2020.pdf (preview pages read directly)
- Ford Racing, "Dynamometer testing and Ford Racing calibrations": dyno types, J1349 against J607, logging list, the catalyst-protection A/B example. https://Performanceparts.ford.com/download/pdfs/EnginePerformanceTechTips.pdf (read directly)
- MAHA LPS 3000 operating manual BA052301-en: correction formulas and the DIN worked example, roller inertia, run procedure, background curves. https://www.maha.de/restriction/check-asset/support_documents/dokumente/Betriebsanleitungen/04%20Leistungsmesstechnik/BA052301-en.pdf (read directly)
- MAHA technical handbook TH052301-en: parasitic loss and coast-down. https://sunmaskin.se/wp-content/uploads/2023/04/LPS-3000-dynamometer-teknisk-handbok-TH052301-en.pdf (read directly)
- DTec, "Inertia Dynamometer Design (DIY Dyno)": inertia formulas, DIN/J1349/J607 forms, Magnus, run length, repeatability. https://dtec.net.au/Downloads/Inertia%20Dyno%20Design%20Guide.pdf (read directly)
- SuperFlow, "Why the Horsepower Numbers Will Never Match" (5.20.2010; written by a competitor of Dynojet, so its statements about Dynojet are its claims): wheel-power equation, step against sweep, enrichment artefact. https://cdn.shopify.com/s/files/1/0451/1340/9690/files/dynojet.pdf (read directly)
- wahiduddin.net: J1349 JUN90 and AUG2004 equation images (read directly); reference conditions and ranges (summary). https://wahiduddin.net/calc/cf.htm, https://wahiduddin.net/calc/calc_hp_dp.htm
- Sodré and Soares (2003): equations 1-4 (read directly); findings (summary). https://www.scielo.br/j/jbsmse/a/PYvWVw3p3Zbt7syV5zXtSdN/?lang=en
- SAE J1349_202511 catalogue entry (summary). https://saemobilus.sae.org/standards/j1349_202511-engine-power-test-code-spark-ignition-compression-ignition-installed-net-power-torque-rating
- Summaries only (INFERENCE): speed-talk t=2523 (sweep rates), HP Academy (ramp rates, steady-state ignition tuning, smoothing), Dynolyze (ramp rate and run time), S&B Race Engineering (coast-down and losses), Dynomax (repeatability), Wikipedia "Dynamometer" (absorber types, 15-20 % wheel loss).
- Repo: `emulator/src/engine.rs`, `session.rs`, `routine.rs`, `tables.rs`, `defs.rs`, `cycle.rs`, `bench/src/lib.rs`, `ui/src/instruments.rs`, `ui/src/panels/engine.rs`, `ui/src/app.rs`, `ui/src/machine.rs`, `tests/tfi_golden.rs`, `tests/edis_a9l.rs`, `routines/dyno-sweep.routine`; `research/05-hardware-io/engine-sim-a9l.md`, `research/05-hardware-io/a9l-tables-and-idle.md`; the plans listed at the top; `ledger-format.md` on branch `ledger-4a`.
