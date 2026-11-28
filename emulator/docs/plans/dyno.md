# Plan: virtual dyno (power runs, mapping and A/B compare against the emulated ECU)

**Status:** planned 2026-11-20, re-baselined 2026-11-28 against `910ec3d` (branch `claude/affectionate-albattani-xd77hv`). Nothing below is implemented except what §2 lists. Build order (owner): D1 (mechanism) with D3 (UI), then D4 (chassis). All three can start now (§8).
**Scope:** `eec-emu` core (`src/engine.rs`, `src/runtime.rs`, `src/session/`, `src/routine.rs`, a new `src/dyno.rs`), `eec-bench`, the planned MCP server, `eec-ui`.
**Replaces:** the "Dyno routine" item and the `dyno { rpm, hold_s }` routine step of [engine-physics](./engine-physics.md) §8. This plan owns the dyno; engine-physics owns the engine model the dyno measures.
**Related plans:** [engine-physics](./engine-physics.md) (EP4, EP5), [na-breathing](./na-breathing.md), [boost-model](./boost-model.md), [ruth-full-build](./ruth-full-build.md) (R11, R13), [ruth-on-bob](./ruth-on-bob.md) (B4), [automatics](./automatics.md), [ledger-format](./ledger-format.md), [ui-polish](./ui-polish.md) (§6, §8), [emissions-cycles](./emissions-cycles.md), [definition-workbench](./definition-workbench.md) (phase 5, MCP), [controller](./controller.md), [faults](./faults.md).

**Re-baselined 2026-11-28. What changed:**
- **Every code reference re-read at `910ec3d`.** The plan was written against `089278d`; `session.rs` is now `src/session/` over a shared `src/runtime.rs`, the UI's `Machine` holds a `Session`, and `engine.rs` has more than tripled. Function names are the reference; line numbers are hints.
- **Dependencies now met:** ledger phase 4a, controller C2 and Q1, the ignition switch, EDIS E4, optional `[readings]` roles, and the vehicle half of engine-physics EP1 (engine, vehicle and transmission files drive the plant). So D3 no longer waits for a UI log, and D4 no longer waits for EP1.
- **Still blocking calibrated numbers:** EP4 (the plant still computes torque from the mean-value model; `cycle.rs` is not called by it), EP5 (no knock), R11 (running loss, thermal model, inertia), the breathing against engine speed, and the environment half of EP1 (baro, humidity).
- **Measured today's WOT curve** (§2): torque is nearly flat and power climbs to the plant's speed limit. The graph D3 draws is correct for the model and does not yet look like an engine's.
- **Changed for AGENTS.md's simulation rule:** the absorber only absorbs unless the run names a motoring dyno (§3.2); conditioning is a named cell condition, a fan or conditioned coolant, never a silent hold (§3.4); a sweep starts when the engine has settled, not after a fixed wait.
- **Changed for the single runtime:** the run store and the ECU, cursor and phase columns live in `Runtime` and `Session`, which the bench and the UI both drive. A non-blocking `dyno_start` joins the blocking `dyno` so the UI can run one (§4.4).
- **New facts folded in:** strategies with a neutral rev limiter (VET1, T4J1), charged engines, automatics on rollers, engine-file ratings, and the owner's copy rule that nothing on screen names a thing that does not exist.

**Labels.** Claims carry **FACT** (a function and line at `910ec3d`, a ROM address from the research files, a source with its exact words, a run with its commands, or arithmetic shown), **INFERENCE** (reasoning, or a source read only as a summary) or **UNKNOWN**. Design statements (what to build) are proposals and carry no label.

**Source handling.** The 2026-11-20 research read some sources directly and saw others only as fetched summaries; a review then re-opened the 80/1269 texts, wahiduddin's equation images, MAHA BA052301, DTec, SuperFlow, Ford Racing, the ISO 1585:2020 preview and Sodré (R85, 1999/99/EC and MAHA TH052301 were not re-opened). Claims from sources read directly are FACT with the source's words; claims from summaries are INFERENCE. The re-baseline re-opened no external source: §3.5 and §12 stand as written. The A9L research lines quoted in §2 were re-found by text, not re-traced.

---

## 0. Summary

- **A kinematic hold exists; power, runs and records do not.** FACT: with `ctl.hold_rpm` set, `run_mode` slews RPM to the target at 3,000 RPM/s (`engine.rs:2051-2059`). `physics` still computes `s.torque_nm = combustion - loss` every step (`engine.rs:2549`), before the `free` test (`engine.rs:2559`). `routines/dyno-sweep.routine` ramps 700 to 6000 RPM over 30 s at 25 % throttle. Tests already use the hold as a dyno (`tests/edis_a9l.rs` `an_open_coil_loses_its_cylinders`, `tests/eec_v_plant.rs` `ruth_on_the_dyno`). Missing: power, a ramp made in the plant, inertia runs, a chassis rig, correction, recording, run storage, compare, and a graph.
- **Three run types, one plant hook.**
  - Steady: the absorber holds RPM; the reading is the mean once two windows agree.
  - Sweep: the RPM target ramps at a set rate inside the plant, every 1 ms.
  - Inertia: the engine accelerates a drum freely; torque comes from the drum's acceleration.
  - All three live in a `Dyno` sub-state of `EngineSim`. With no run active the hold path is unchanged; existing tests pin that.
- **Two rigs.** Engine (crank torque, no gearbox) and chassis (gear, final drive, driveline loss and tyre from the vehicle file; wheel torque and power). The vehicle file already drives the plant, so the chassis rig follows D1 directly.
- **Correction** (SAE J1349, DIN 70020, EEC 80/1269, Uncorrected) is a pure function of the stored raw run and its environment, applied when the run is read.
- **Every run logs what the ECU did** alongside torque and power: spark, target λ against plant λ, load, MAF or MAP, injector PW and duty, boost, and WOT, open-loop, rev-limit and misfire events.
- **Runs are deterministic.** The same command log from the same image gives a byte-identical run record. A and B taken from one restored snapshot differ only by the edit between them.
- **What the numbers mean today:**
  - The ECU side is the real strategy code, and the air and fuel are physical (the engine file's intake or boost hardware, the injectors' own pulses, the port film).
  - Spark and mixture efficiency, friction and the heat to the coolant are stand-ins (§5). D1 proves the mechanism and D3 draws it; a spark delta means something about an engine only from EP4, and a knock limit exists only after EP5.
  - These labels go in run records and session output, never in the UI (§5.3).

## 1. Goal

The owner's request: a virtual dyno to do power runs, with proper hp and torque graphing, and see the effect of tuning adjustments: "I know it's not real life but possibly helpful for making tuning adjustments and seeing what happens".

Agreed scope:

1. Steady-state, sweep and inertia runs.
2. Engine dyno and chassis dyno; the chassis rig takes gearing, driveline loss and tyre from the vehicle file, and the gear is chosen per run.
3. Correction to SAE J1349, DIN 70020 and EEC 80/1269 from the environment, with others noted.
4. A log of what the ECU did alongside torque and power.
5. Run storage, overlay and delta plots, and an A/B workflow: edit a cell, rerun, compare.
6. Scriptable from routines, `eec-bench` and later MCP, so an agent can run "advance 2° in these cells, run, compare".
7. Any engine, vehicle and strategy the library holds; nothing in the dyno names one (AGENTS.md).
8. Real use only (AGENTS.md simulation rule): a run is something a dyno operator could do to a real engine or car, and an edit is a tuner's change the module is then seen to follow.

## 2. What exists (`910ec3d`)

| Piece | Where (FACT unless marked) | What it gives the dyno |
|---|---|---|
| One runtime | `runtime::Runtime` holds the CPU, plant, table cursor, edits, key and phase tracker (`runtime.rs:242`) and the one stepping loop (`advance_with`, `:385`). `Session` answers commands over it; the UI's `Machine` holds a `Session` (`ui/src/machine/mod.rs:68`) and runs through `Session::advance_with` and `poll_routine` (`session/mod.rs:1286, 1299`) | One place for the sampler and the run store; the bench and the UI cannot drift |
| Plant step, 1 ms | `STEP_STATES` = 5,000 states (`engine.rs:45`); `step` runs `select_ignition`, `measure`, `read_gearbox`, `run_purge`, `run_mode`, `schedule_crank`, `physics`, `drive_inputs` (`engine.rs:2016-2029`) | A fixed 1 ms clock in emulated time |
| Speed hold | `run_mode` hold branch, target clamped to `cfg.max_rpm`, slew `3_000.0 * dt` (`engine.rs:2051-2059`) | An ideal speed-controlled absorber that also motors the engine |
| Net torque | `combustion = torque_per_gram * air_g_cycle * f_spark * f_lambda` (`engine.rs:2541`); loss = (`fmep_bar.0 + fmep_bar.1·kRPM + (1 − map_ratio)`) bar over the displacement, plus a blower's drive torque (`:2542-2548`); `s.torque_nm = combustion - loss` (`:2549`) | The quantity every run type measures |
| Free integration | `w = w_e + (combustion + starter - loss - t_clutch) / cfg.inertia * dt`, clamped to `cfg.max_rpm` (`engine.rs:2661-2662`); an automatic couples through `gb.couple` (`:2561-2640`) | The inertia run's equation, with a different inertia |
| Engine files | `EngineConfig::for_ledger` (`engine.rs:449`) reads the file the ledger's `[application.*] engine` link names into `defs::PlantDef` (`defs.rs:1246`): geometry, displacement, injectors, thermostat, TP counts, stoichiometry, `max_rpm`, `[induction]`, `[boost]`, the port film, the starter, `friction.inertia`. Seven ship | The dyno runs any engine with a file |
| Still compiled in | `EngineConfig::with_engine` (`engine.rs:470-510`): `torque_per_gram` 88, `fmep_bar` (0.97, 0.15), `heat_capacity` 70 kJ/K, `baro_kpa` 101.3, `stall_rpm` 400, for every engine | These set the absolute numbers; R11 and EP4 replace them (§9) |
| Inertia | `cfg.inertia` is the file's `friction.inertia`, else `INERTIA_STAND_IN_KGM2` 0.25 (`engine.rs:441, 505`). The 5.0 and 4.6 give 0.25 and the Duratec 0.16, each a labelled placeholder; the 4.0, 3.8 SC, YB and BOA are UNKNOWN | `J_e`. No figure is sourced (R11c) |
| Breathing | The file's intake (`breathe_charged`, `induction::Passthrough`), a Roots blower (`breathe_roots`) or a turbo (`breathe_turbo`); the legacy divider is a PLACEHOLDER for a file with neither (`engine.rs:2392-2430`). na-breathing N1 and boost B0-B6 are built | WOT manifold pressure is physical (97 to 99 kPa, na-breathing §6) |
| Fuel and spark | Injector openings feed ports with a film (`Port`, `defs::FuelFilm`); `charge_burn` is the mean `mixture_efficiency` of the cylinders' own charges (`engine.rs:1301, 2306-2317`). Each firing is stored with its advance (`apply_ignition`, `:2100`); `f_spark` is the mean over the latest firings times the share of cylinders that fired (`:2520-2531`) | The ECU's own pulses and sparks reach torque, charge by charge; an open coil shows as lost torque |
| Vehicle and gearbox | `cfg.vehicle` is the vehicle file the ledger links (`defs::VehicleDef`, `defs.rs:1933`: gears, final drive, `driveline_efficiency`, wheel radius, mass, CdA, Crr, VSS pulses per mile); `cfg.drive_ratio(gear)` (`engine.rs:458`); an automatic is a transmission file and `gearbox.rs`. Seven vehicle and four transmission files ship | The chassis rig's driveline. The 0.92 literal is gone |
| Rollers today | With `hold_rpm`, `s.mph = ctl.mph` (`engine.rs:2687`) and NDS reads in gear whenever `gear > 0` (`:2821-2824`); the step `rollers MPH` sets it (`routine.rs:1053`); `hold_speed` holds an automatic's road speed with the engine free against the converter (`engine.rs:2595, 2610`) | INFERENCE: a held manual run feeds the ECU a road speed unrelated to the gear. The chassis rig fixes that |
| Cooling | Heat in is 244 W per kg/h of air; the radiator passes `(150 + 0.15·RPM + 15·kph)·thermostat` W/K, `kph` from `s.mph` (`engine.rs:2698-2703`). Tests turn the rollers at 60 mph for the radiator's air "as a chassis dyno's fan gives it" (`tests/eec_v_plant.rs` `ruth_on_the_dyno`) | At 0 mph a loaded hold has almost no cooling (measured below; `cold-start-fixes.md`) |
| Plant and ECU values | `EngineState` (`engine.rs:667`) and `EngineOutputs` (`:1084`): torque, MAP ratio, airflow, λ per bank, spark fired and landed, injector PW and duty, boost. `DashboardReadings::read_with` (`:3086`) reads the ledger's `[readings]` roles, some optional (`lugtmr`, `map`, `boost_duty`). Power is computed nowhere | The record's plant and ECU columns |
| Throttle region, phase, cursor | The `[phase]` profile has a `wot` flag (`phase.rs:466`) and the tracker lives in `Runtime`; so does the table cursor, observed before every instruction (`runtime.rs:245, 406`), whose `Hit` carries fractional row and column (`tables.rs:143`) | `wot` and open-loop events with no new role; which cell the ECU read, in every front end |
| Edits, snapshots, log | `poke_cal`, `snapshot`, `restore` (`session/inspect.rs:38, 119, 148`); `restore` replaces the whole state, edits and ROM included; at most 64 snapshots. `execute` logs state-changing commands (`session/mod.rs:541`); the module doc states the invariants (no wall-clock time, non-finite numbers become `Null`, a replayed log gives the same machine) | A/B from one snapshot; the reproducibility contract a run record inherits |
| Routines | `rpm R over S` ramps the target at each poll; every host polls on a fixed 20 ms grid (`routine_poll_states`, `RoutineClock`, `routine.rs:1437, 1454`); limits 1,200 s default, 3,600 s at most (`session/mod.rs:95, 87`). Signals include `torque`, `ve`, `map`, `boost`, `spark-cmd`; none for power. `RoutineHost` (`routine.rs:684`) is implemented by `Session` and `BenchHost` only | INFERENCE: a routine-ramped sweep is a staircase of 20 ms steps (6 RPM at 300 RPM/s); a finer ramp must be made in the plant |
| UI | Instruments has four tabs, `Dashboard`, `Tables`, `Curves`, `Engine bay` (`ui/src/instruments.rs:407-410`); a disabled tab carries its gate's tooltip. The Engine tab has the `Dyno` switch and, for an automatic, `Rollers hold` (`controls.rs:378`); the `DYNO` lamp follows `hold_rpm` (`instruments.rs:252`). `render_curve` is the only plot, hand-drawn on a canvas in one series colour (`:1425`). `units.rs` converts torque by View > Units and has no power unit | The dyno tab is the fifth. The plot, series colours and power units are new |
| Ratings | Every engine file has `[ratings] peak_power` and `peak_torque`, with `rpm` on all but the YB's (`defs::Field.rpm`, `defs.rs:136`). They are generic fields of the checked `Doc`; `PlantDef` does not carry them | Rated points for the graph |
| Cycle model | `cycle.rs`: `brake_torque_nm` (`:236`), `mbt` (`:508`), `borderline` (`:543`), `knock_margin` (`:562`), checked by `tests/cycle_calibrated.rs`. The plant does not call it | EP4 and EP5 connect it |
| Environment | `defs::Environment` (`defs.rs:2636`) is used by no production code. `baro_kpa` is fixed and no command sets it; `ambient` is an engine control. A strategy with a BP sensor gets the ledger's fixed `[bench] bp_half_period_states`; one that reads MAP gets `map_ratio × baro_kpa` | Correction inputs today: ambient temperature, 101.3 kPa, RH 0 |

**Today's WOT curve, measured.** FACT (an experiment, not a test: the release `eec-bench` built from this tree, A9L, `plant engine`, routine `engine-temp 88 / hold 1500 / rollers 60 / start / wait 5 / throttle 100 / wait 20`, then `engine rpm=N`, `run 6 s`, `engine` at each speed):

| RPM | Torque (N·m) | Power (hp) | MAP (kPa) | Plant λ | Spark fired (°) | ECT (°C) |
|---|---|---|---|---|---|---|
| 1500 | 284 | 60 | 100.2 | 0.73 | 14.5 | 92 |
| 2500 | 314 | 110 | 99.5 | 0.81 | 22.3 | 94 |
| 3200 | 311 | 140 | 98.7 | 0.80 | 22.1 | 96 |
| 4200 | 306 | 180 | 96.9 | 0.82 | 23.6 | 97 |
| 5000 | 296 | 208 | 95.2 | 0.80 | 25.9 | 98 |
| 6000 | 281 | 237 | 92.8 | 0.80 | 25.7 | 99 |
| 6200 | 279 | 243 | 92.3 | 0.80 | 25.6 | 99 |

- Against the engine file's ratings (406.7 N·m at 3200, 225 hp at 4200; re-rated 372.9 N·m at 3000, 205 hp at 4200): the torque peak is 77 % and 84 %, and 4200 RPM power is 80 % and 88 % (arithmetic). engine-physics §2's 263 and 236 N·m predate na-breathing.
- **The shape is not an engine's:** torque falls 11 % from 2500 to 6200 RPM and power never peaks below the plant's 6400 RPM limit. FACT (na-breathing §8 item 1): one volumetric efficiency per engine holds from idle to the red line, so "its wide-open air is flat with speed"; the fix named there is a `VE(rpm)` curve in `[induction]`. INFERENCE: the compiled loss line adds to it. A run confirms each once it changes.
- **Without the rollers' air the coolant runs away:** the same run at 0 mph went from 88 to 139 °C in 78 s of WOT, past A9L's WOT spark retard (below) and past the 130 °C the `temperature` control accepts. The radiator and heat terms are INFERENCE and are R11(b)'s to replace.
- Speed: 83 s of emulated time took 7.5 s of wall time (11×).

**What strategies do on this plant.** These matter for every dyno result:
- **A9L WOT needs about 77 % throttle.** FACT (engine-sim-a9l.md:416-418, Update_WOT): the WOT flag is Apt bit 0 at 0xD0, set when TP > TPS_Min + 555 + 5 counts. FACT: the plant's TP is `tp_closed + throttle·(tp_wot − tp_closed)` (`engine.rs:2810`) with the engine file's 176 and 900 (INFERENCE values there). INFERENCE, arithmetic, assuming TPS_Min settles at 176: throttle > 560/724 = 77.3 %. Other strategies have their own thresholds; the `wot` event shows where each falls.
- **A9L WOT spark is a curve, not a table.** FACT (a9l-tables-and-idle.md:170): `fn9504(Rpmx4) + fn9528(Bp) + fn9532(ECT) + fn9540(ACT) + [943A] − R18`. A WOT run tests the 1-D curve; per-cell mapping of the 2-D spark tables needs part throttle (§3.2). fn9532 takes 2° at 236 °F and 4° at 246 °F and above (FACT, a9l-tables-and-idle.md:259), which the 0 mph run above crosses.
- **A9L part-throttle spark blends over 4 s.** FACT (a9l-tables-and-idle.md:184): Lugtmr counts in 1/8 s steps to 32. A steady point at high part load needs at least 4 s.
- **Rev limiters fire on some strategies and not on A9L.** FACT (engine-physics.md:970): A9L's Nlmt_flg sets at 8000 RPM, above the PIP floor (6503 RPM) and the plant's 6400. FACT (`tests/engine_vet1.rs` `vet1_rev_limit_in_neutral`): VET1 in neutral halves fuel from 4000 RPM and cuts it at 5200. FACT (`tests/engine_t4j1.rs` `t4j1_rev_limit_in_neutral`, `tests/engine_anti.rs` `anti_rev_limit_on_the_dyno`, ruth-full-build R8): T4J1, ANTI and RUTH have limits the plant can reach. So an engine-rig run, where the module reads neutral, measures a neutral limiter where the strategy has one; power past it is a chassis-rig run in gear.
- **A9L accel enrichment never arms.** FACT: the plant feeds TAR the profile's constant `tar_counts` (`engine.rs:2797`). FACT (engine-sim-a9l.md:464-466): Tar is 0 at 654 counts and above, and enrichment arms only when Tar > 20 with load rising. So a sweep cannot show the enrichment artefact SuperFlow describes (§3.2.2). UNKNOWN: what drives TAR on a real module.
- **Adaptive fuel learns between runs.** FACT (engine-physics.md:949): A9L's KAM cells clip at 97 and 159 and apply in open loop too. Each run of an A/B pair starts from the same restored state.

## 3. Design

### 3.1 Where the dyno lives

A new `src/dyno.rs` holds the run settings, the control law, the sampler and the correction functions, with typed errors (`DynoError`, not `String`) and typed settings; its types are `Clone` and `PartialEq`. Three owners:

1. **`EngineSim.dyno: Dyno`** (in the plant, so a snapshot carries it; not in `EngineState`, whose fields `tests/engine_natural.rs` hashes by name): the control state and the bins not yet drained.
   - **Control**, in `run_mode`: a new branch before the hold branch, `else if let Some(target) = self.dyno.speed_target(t)`. The hold branch stays textually the same.
   - **Physics**: torque as now. An inertia run, and a kinematic run whose absorber is unloaded (§3.2), use the free equation with the run's inertia.
   - **Sample**, after `physics` and before `drive_inputs`: `Dyno::sample` takes the step's plant values and, at a bin edge, the ECU's readings through the ledger's dashboard profile (`step` has `&mut Cpu` and `cfg.ledger`).
2. **`Runtime`** (the one loop): at the instruction boundary where `plant.update` closed a bin, `advance_with` copies the cursor's latest spark and fuel `Hit`s and the phase tracker's region and phase into that bin. Every front end gets these columns from the same code. The bin edge is fixed in plant time, not by when a host drains it (§3.7).
3. **`Session.dyno_runs`** (the run store, outside the snapshot state): `Session::advance_with` moves a finished run from the plant into it. The UI reads the store through its `Session`; it has no store of its own.

`BenchHost` (`routine.rs:1502`, tests and `eec-run --routine`) has its own loop and no cursor: it runs the control and the plant and ECU columns, and writes `null` in the cursor and phase columns. Its loop is not extended; a test that wants a full record uses `Session`.

**Bit-identical when off.** With `dyno` idle, no branch, field or arithmetic on the hold or free path changes. `tests/tfi_golden.rs` (`stock_a9l_dyno_edge_trace_matches_main`), `tests/engine_natural.rs` (`natural_breathing_is_pinned`) and every engine test pass unchanged. That is proof P1.

**The dyno owns some controls during a run.** While a run is active the dyno sets `ctl.rpm` and `ctl.throttle`, and `ctl.gear`, `ctl.lever` and `ctl.mph` on the rig's terms (§3.3). `apply_engine_settings` (`session/helpers.rs:162`) refuses a write to one of those during a run. The UI shows those controls as driven (ui-polish §5.3; `controls::Driver` gains `Dyno`).

**A run does not set `ctl.hold_rpm`; it adds a predicate.** An inertia run needs the free equation, and FACT `free = s.mode == EngineMode::Crank || !ctl.hold_rpm` (`engine.rs:2559`). `Dyno` gives `kinematic()` (the absorber is holding or ramping the speed this step) and `active()` (any run). With no run both are false, so P1 holds. The sites that read `hold_rpm` and must also read the predicate:
- `free` (`engine.rs:2559`): false while `kinematic()`.
- The manual clutch (`engine.rs:2651-2653`, 0 when `!free`): 0 on the engine rig; locked on the chassis rig while a run is active.
- NDS (`engine.rs:2821-2824`): in gear on the chassis rig during a run.
- Road speed in hold (`engine.rs:2639, 2687`): from the gear on the chassis rig (§3.3), not `ctl.mph`.
- The `DYNO` lamp (`instruments.rs:252`) and the Engine tab's `Dyno` switch (`controls.rs:381`): lit, and shown as driven, while `active()`.

### 3.2 Run types and how the plant controls them

Symbols: `J_e` is `cfg.inertia` (engine, flywheel and clutch; §2). ω = RPM·π/30. α = dω/dt. `T_net` is the plant's `torque_nm`.

**The absorber.** A setting, recorded in the run: `brake` (default) or `motoring`.
- `brake` is an eddy-current or water brake: it absorbs and cannot drive. When holding the target would need a negative absorber torque (`T_net − J_e·α_target < 0`: a fuel cut at a rev limiter, a closed throttle, a misfire), the absorber unloads, the engine runs the free equation with no absorber torque, and the bins are flagged `unloaded`. A sweep that stays unloaded for `stall_s` (default 2 s) ends there with the event `limit`: a pull to the rev limiter ends at the limiter, as on a real dyno. This is what ruth-on-bob B4's "wide open on the dyno to the rev limit" runs.
- `motoring` is an AC dyno: it holds the target either way, as `hold_rpm` does today. It is for friction and overrun measurements, and the record names it.
- INFERENCE: the absorb-only rule is standard dyno behaviour, not from a source read for this plan. The existing `hold` switch stays a motoring hold, unchanged.

#### 3.2.1 Steady state (absorber holds RPM)

- **Settings:** a point list (`points` in RPM, or `from`, `to`, `step`), `throttle` in percent (or, from D2, a `load` target), `settle_s` (default 5 s), `average_s` (default 2 s).
- **Control:** the target moves to each point at the existing 3,000 RPM/s slew, then holds. α is 0 during the hold, so the absorber torque equals `T_net`.
- **Reading:** after `settle_s`, two consecutive windows of `average_s`.
  - The point is accepted when the two window means of torque differ by at most 2 %. That follows ISO 1585 §5.3.9 and 80/1269 §5.3.6. FACT (80/1269 consolidated 1989, §5.3.6, read directly): readings "shall be the average of two stabilized consecutive values which do not vary more than 2 % for the brake load and fuel consumption".
  - Otherwise the point waits one more window, up to `settle_max_s` (default 20 s), and is stored with `stable: false`. A point the brake absorber cannot hold is stored `unloaded`.
  - The standards ask more of real rigs: stabilisation "for at least one minute" within "± 1 % or ± 10 min−1" (FACT, 80/1269), and a second reading "approximately 1 min after the first" (FACT, ISO 1585:2020 §5.3.9, preview read directly). The shorter defaults depart from both, a cost choice recorded in the run.
- **Use:** mapping. DTec (read directly): steady state is "excellent for setting mixtures and timing at individual operating points for mapping". SuperFlow (read directly): steady-state is where "inertia is not a factor in the power equation".

#### 3.2.2 Sweep (ramp under load: the classic power run)

- **Settings:** `from`, `to`, `rate` (RPM/s; default 300), `throttle` (percent; default 100), `back` (return to `from` afterwards; default true). With no `from` or `to` the run takes 25 % of the engine's `max_rpm` and `max_rpm − 100` (INFERENCE choice, recorded), so a built-in routine holds no engine's number (ruth-full-build R13).
- **Start:** the dyno holds `from` at the sweep throttle until the steady test of §3.2.1 passes (two `average_s` windows of torque within 2 %), up to `settle_max_s`; the ramp then starts, and the record says whether it started settled. The manifold has then filled and the λ step from the throttle is over, by observation and not by a fixed wait.
- **Control:** the target is evaluated every 1 ms in the plant: `rpm(t) = from + rate·(t − t0)`, clamped at `to`. While loaded the RPM is the target exactly, so α equals the commanded rate. Rates above 3,000 RPM/s are refused.
- **Absorber torque** (what a load cell would read): `T_brake = T_net − J_e·α`.
- **Inertia-corrected torque:** `T_brake + J_e·α`, which is `T_net`. Both are stored. Display defaults to inertia-corrected, so a sweep and a steady run overlay directly, and so the displayed curve does not depend on the placeholder `J_e` (open decision 6).
- **Size of the J_e·α term,** FACT (arithmetic, J_e = 0.25, α = rate·2π/60):

  | Rate (RPM/s) | J_e·α (N·m) | Source of the rate |
  |---|---|---|
  | 177 | 4.6 | `dyno-sweep.routine` (5300 RPM over 30 s) |
  | 300 | 7.9 | default; Theroux "about 300-330" (speed-talk, summary) |
  | 500 | 13.1 | HP Academy forum default (summary) |
  | 600 | 15.7 | "Most folks dyno using a 600 RPM/Sec" (speed-talk, summary) |
  | 3,000 | 78.5 | the hold slew cap |

  INFERENCE: at 300-600 RPM/s that is 2-5 % of today's 314 N·m peak, the same order as the published sweep-rate effects (SuperFlow, read directly: a 600 RPM/s test "makes the least power", a step test "makes the most").
- **Why in the plant and not in a routine:** see §2. A routine step `dyno sweep` starts the run and waits for it (§4.6). Made at 1 ms in emulated time, the ramp is identical in every host.
- FACT (SuperFlow, read directly): "A sweep test ... will often trigger the acceleration fuel map along with the main fuel map". On A9L this cannot happen on this plant (§2). A strategy whose accel enrichment reads a signal the plant moves shows it in the λ columns.

#### 3.2.3 Inertia (drum)

- **Settings:** `from`, `to`, `drum` (kg·m² on the engine rig, equivalent mass at the roller surface in kg on the chassis rig), `throttle` (percent; default 100), optional `parasitic` coefficients `[a, b, c]` (default zero). On the engine rig they give a drum torque loss `T_par = a + b·ω + c·ω²` in N·m. On the chassis rig they give a force at the roller surface, `F_par = a + b·v + c·v²` in N.
- **Control:** the dyno settles at `from` as a sweep does, then releases. On the engine rig the engine runs the free equation against the combined inertia, with no clutch slip:
  `ω += (T_net − T_par(ω)) / (J_e + J_drum_eff) · dt`
  - On the chassis rig (D4) the same step goes through the driveline: `ω += (T_net − (F_par(v)·r_tyre + T_loss(ω) + T_tyre) / (i·η)) / (J_e + J_wheels/i² + J_roll_eff/i²) · dt`, where i = i_gear · i_final, v = ω·r_tyre/i, and `J_roll_eff = drum_kg · r_tyre²`. INFERENCE: standard rigid-body mechanics; the exact placement of η on the inertia terms is settled in D4.
  - At `to` the run ends; the dyno returns to speed hold at `to` and slews back to `from`.
- **Measurement as an inertia dyno makes it:** α is found by a finite difference of RPM across each 10 ms bin, not read from the plant. Then `T_drum = J_drum_eff·α + T_par`; inertia-corrected `T = T_drum + J_e·α`.
  - FACT (DTec, read directly): "P[kW] = ΔE_rot / Δt / 1000" with E_rot = J·ω²/2.
  - FACT (Ford Racing, read directly): power from "knowing the inertia of the drum and how quickly it was accelerated".
- **Self-test:** the inertia-corrected drum torque must equal the plant's mean `T_net` over the bin, to within the finite-difference error (proof P5). That checks the whole measurement chain against the plant. Both sides use the same `J_e`, so the check holds whatever the placeholder is; the run's length and the uncorrected drum torque do move with it.
- **Drum size.** FACT (DTec): a flywheel giving a run of "around the 10 second mark generally gives good results"; "If the acceleration is too quick then the engines own inertia plays a significant part".
  - Proposed default: the drum is sized per run for a 10 s pull from the engine's own steady torque at `from` (`J = T·10 s / Δω − J_e`), recorded in the run. A fixed 8 kg·m² suited one 5.0 (INFERENCE, arithmetic: 300 N·m over 31.4 rad/s²) and is no default for a general system.
  - Chassis rig: FACT (MAHA BA052301 §9.1.4, read directly): roller inertia "ca. 250…300 kg (LPS 3000)" equivalent mass per axle. Proposed default: 300 kg, a property of the rig, not of the car.
  - `to` must be at most `cfg.max_rpm − 100` (the plant clamps there, `engine.rs:2662`).

### 3.3 Engine rig and chassis rig

**Engine rig** (D1):
- No gearbox: gear 0 (an automatic's lever at its default). The module's gear input reads neutral and its VSS reads 0, as on an engine in a cell with no driveline.
- The measured value is crank torque: `T_brake` (sweep), `T_drum` (inertia) or `T_net` (steady).
- Strategies that limit speed or change fuel or spark in neutral do so here (§2: VET1 cuts at 5200 RPM). The run records NDS, VSS and the events, so the limiter shows as what it is. A run past it is a chassis-rig run.

**Chassis rig** (D4). FACT (Ford Racing, read directly): most chassis tests are roll-on runs where the wheels "are accelerated in a particular gear from a low speed to a high speed ... in one continuous sweep", and "most dyno runs are run in the 1:1 gear ... whenever possible".
- **Settings:** `gear` (default: the gear whose ratio is nearest 1.0), driveline and tyre values from `cfg.vehicle`. With no vehicle file the rig is refused. FACT: ANY1, VET1, T4J1 and ANTI link the stand-in `generic-rwd-manual-5` (INFERENCE in their ledgers), so their wheel figures are a stand-in car's until each has its own file; the record names the vehicle file.
- **Manual car:** clutch locked, wheel speed = ω_e / (i_gear · i_final), road speed = wheel speed × r_tyre. VSS is driven from that speed (through the file's `vss_pulses_per_mile`; a file without it drives no VSS, recorded), and NDS reads in gear. The ECU sees the RPM/VSS ratio of the chosen gear.
- **Automatic car:** the rollers are the controlled speed (`hold_speed`'s path), the lever position is a setting, and the engine runs against the converter or its lock-up clutch. The sweep is a roller-speed ramp; RPM is measured, not commanded, and the record carries the converter slip and the gear the module chose. Built second within D4.
- **Wheel torque** (what the tyre delivers to the rollers):
  `T_wheel = (T_net − J_drv·α) · i_gear · i_final · η − T_loss(ω) − T_tyre`
  - `J_drv = J_e + J_wheels / (i_gear·i_final)²`: only the parts on the car's side of the tyre. INFERENCE: standard rigid-body mechanics.
  - The rollers' own inertia is not subtracted. It is the load the tyre accelerates, so its J·α is part of wheel power. FACT (SuperFlow, read directly; its equation in words): wheel power = inertia power + dyno losses + absorber power.
  - η is `VehicleDef.driveline_efficiency` (0.92 in the Mustang file, INFERENCE there).
  - `T_loss(ω) = T0 + c·ω`, `T_tyre` and `J_wheels` are new optional vehicle-file keys (`driveline.loss_fixed`, `driveline.loss_per_speed`, `wheels.inertia`, `wheels.tyre_loss`), each with its label and source like every other field. A file without them runs with those terms absent, and the record says so. INFERENCE (S&B, summary): losses "do increase with speed", and the fixed part "can be taken to remain constant even if the engine is tuned".
  - FACT (Ford Racing): "as the gear ratio strays from a 1:1, the efficiency drops". A per-gear η is open decision 7.
- **Reported:** wheel torque and wheel power as the measured values, and the plant's crank torque as a separate column. A real chassis dyno must back-calculate crank power; the sim knows it. A coast-down (MAHA's method, FACT, BA052301 §9.2.2: "the drag power, which is automatically determined after the clutch is disengaged") can be offered later as a run option; not in D4's minimum.
- **The radiator's air is the cell fan (§3.4), not the roller speed.** Today the radiator term reads `s.mph`, so turning the rollers cools the engine; on a chassis dyno the car stands still.
- **Reflected car mass is not on a chassis dyno.** FACT, arithmetic: the 1,550 kg car on the road reflects 1550·0.316²/(1.94·2.73)² = 5.5 kg·m² in 2nd and 20.8 kg·m² in 4th. On the dyno only the rollers, wheels and driveline are reflected.

### 3.4 Start state and conditioning

The sim has no sensor noise. INFERENCE: run-to-run spread comes only from state (ECT, ACT, adaptive memory and its timers, the starting RPM and the transient into the run). FACT (DTec, read directly): "Accuracy is not important, repeatability is!"

- **Start state:** each run records the snapshot it started from (name and a `fnv1a64` hash of the snapshot's RAM, KAM and plant state), or `none`. For A/B, both runs start from the same snapshot (§4.7).
- **Conditioning is a named cell condition, recorded in the run** (AGENTS.md simulation rule 2: a dyno cell's conditioned coolant or air is real when the run names it). Nothing is held silently, and the thermal model is never bypassed without the record saying which condition did it.
  - `fan` (km/h of air at the radiator; chassis and engine rig): a new plant input that replaces road speed in the radiator term during a run. It is physical modelling, not a hold: ECT still follows the thermal model. Default 100 km/h, a PLACEHOLDER with no source (the 60 mph the existing tests turn the rollers at); UNKNOWN: a real cell fan's air speed at the radiator.
  - `coolant` (°C; engine rig only): the cell's cooling tower holds the coolant at this temperature. FACT (80/1269 consolidated 1989): coolant within "± 5 K" of the thermostat temperature. The record names it as conditioned coolant.
  - `intake_air` (°C; optional): conditioned intake air. Without it ACT follows ambient and heat soak (`soaked_air_c`, `engine.rs:800`).
  - With none set, the engine has only its own radiator at 0 mph, and a loaded run overheats within a minute or two (§2). The run is allowed and records the drift; it ends with the event `overheat` if ECT passes the range the sensor curve covers.
- **Ambient** comes from `ctl.ambient_c` (default 20 °C) and `cfg.baro_kpa` (101.3, fixed) until the environment half of EP1.
- These rest on the plant's INFERENCE radiator and heat figures; R11(b) replaces them and the settings stay.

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
- **The environment is partial until the rest of EP1.** Only `ambient` can be set; baro is 101.3 kPa and the plant has no humidity term (§2).
  - So in D1 the correction is a pure function with unit proofs, and a run's CF comes from `ambient_c`, 101.3 kPa and RH 0.
  - The RH and baro fields of a run's environment are accepted only once the plant breathes that air and the module's BP or MAP input follows it. An RH input before then would move corrected numbers while raw ones stay put.
- **Charged engines.** The listed formulas are for naturally aspirated engines; ISO 1585:2020's turbocharged factor is UNKNOWN (below). For a `[boost]` engine the run stores CF but `dyno_run` returns `in_range: false` for every standard but `raw`, and the UI shows such a run uncorrected.
- **Fuel** is recorded with the run once `Environment.fuel` reaches the plant. No listed standard corrects for it, except J1349's UNKNOWN fuel clause.

### 3.6 Logged channels

Each column has a `kind`, which tells a reader how far to trust it:
- `ecu`: strategy RAM through the ledger, exact to the emulation.
- `measured`: decoded by the plant from the module's real output edges, exact.
- `model`: computed by the engine model.
- `dyno`: the rig's own quantities.

A column whose source the engine, vehicle or ledger does not have is absent from the record's `columns`, not zero.

| Column | Unit | Kind | Source |
|---|---|---|---|
| `t_s` | s | dyno | emulated time since run start |
| `rpm` | RPM | dyno | plant `state.rpm` |
| `alpha` | rad/s² | dyno | commanded rate (sweep), finite difference (inertia), 0 (steady) |
| `torque_nm` | N·m | model | plant `torque_nm`, inertia-corrected (`T_net`) |
| `torque_brake_nm` | N·m | dyno | sweep `T_net − J_e·α`; inertia `T_drum`; steady `T_net` |
| `power_kw` | kW | dyno | torque_nm·ω/1000; hp = W/745.6999 and PS = W/735.49875 are derived when the run is read (the constants `defs::unit_si` already uses) |
| `wheel_torque_nm`, `wheel_power_kw`, `mph`, `gear`, `slip` | | dyno | chassis rig only (D4); `slip` for an automatic |
| `throttle` | % | dyno | `ctl.throttle` × 100 |
| `unloaded` | flag | dyno | the brake absorber is unloaded (§3.2) |
| `spark_cmd` | ° BTDC | ecu | `[readings] spark_adv` |
| `spark_fired`, `spark_landed` | ° BTDC | measured | `EngineOutputs.spark_adv`, `.spark_landed` |
| `lambda_target` | λ | ecu | `[readings] lambse1` |
| `lambda`, `lambda_exh` | λ per bank | model | plant λ in the cylinders (from the ECU's injector pulses, after the port film) and at the sensors |
| `closed_loop` | flag | ecu | `[readings] closed_loop` |
| `load` | strategy units | ecu | `[readings] load` |
| `maf_ecu` | raw | ecu | `[readings] maf`; kg/h by the ledger scale |
| `map_ecu`, `boost_duty_ecu` | inHg, % | ecu | the optional `[readings] map`, `boost_duty` |
| `airflow_kgh`, `ve` | kg/h, ratio | model | plant `airflow_kgh`; the routine signal `ve` (`routine.rs:1399`) |
| `map_kpa`, `boost_kpa`, `charge_c`, `turbo_rpm`, `wastegate`, `bypass` | | model | `map_ratio × baro_kpa`; `EngineOutputs.boost` on a charged engine |
| `pw_ms_ecu` | ms | ecu | `[readings] pw_ms` |
| `pw_ms_inj`, `inj_duty` | ms per injector, % | measured | `EngineOutputs.inj_pw_ms`, `.inj_duty` |
| `ect_c`, `act_c` | °C | model | plant temperatures |
| `ect_ecu_f`, `act_ecu_f` | °F | ecu | `[readings] ect_f`, `act_f` |
| `region`, `phase` | name | ecu | the phase tracker (`[phase]` profile), copied by `Runtime` at the bin edge; D1 where the ledger has `phase` |
| `spark_cell`, `fuel_cell` | row, column (fractional) | ecu | the table cursor's latest `Hit` for the spark and fuel tables in use, copied by `Runtime` at the bin edge (D2) |
| `rev_limit` | flag | ecu | a new optional `[readings] rev_limit` role, traced per strategy (VET1's Re1.0 and Re1.1 are in its tests; A9L's Nlmt_flg address is UNKNOWN); D2 |
| `knock_margin_deg` | ° | model | `cycle::knock_margin` (D6, after EP5) |
| `knock_retard_deg` | ° | ecu | strategies with a knock sensor, behind the reserved `knock` capability (D6) |

**Events** are derived from flag columns and recorded as `{t_s, rpm, kind, on}`. Kinds: `wot` (the phase tracker's region), `open_loop`, `rev_limit`, `limit` (a brake sweep that stopped pulling, §3.2), `misfire` (the share of cylinders fired drops below 1), `unstable` (a steady point that did not settle), `overheat`, and `knock` (after EP5). A run summary lists the events, so a comparison shows when, for example, WOT enrichment started in one run and not the other.
- FACT (Ford Racing, read directly): a 420 → 430 hp "gain" after a part swap was catalyst-temperature protection richening the first run; "If the operator was monitoring the A/F ratio commanded by the PCM, the activation of catalyst temperature protection would become self-evident".

### 3.7 Sampling and determinism

- **Bins of 10 ms of plant time** (10 steps): plant values are the mean over the bin; ECU values are read once at the bin's last step, as a logger would; flags are OR-ed over every step of the bin.
- Bin edges are fixed in plant time from the run's start, so the record does not depend on when the host drains it (every `HARVEST_EVERY` instructions, a routine poll or a UI frame).
- **Steady points** are stored as one row per point (window means). Their raw bins are dropped unless the run sets `keep_bins` (default false). INFERENCE, arithmetic: 256 points at 9 s or more each is at least 230,400 bins, about 74 MB with its raw bins and about 80 KB without (256 rows × about 40 columns × 8 bytes).
- **Bounded.** The plant's undrained bins are capped (1 s of bins; the runtime drains every instruction batch, so the cap is a guard). The run store is bounded by count and bytes (§4.2).
- **Size,** INFERENCE, arithmetic: a 30 s sweep is 3,000 bins × about 40 columns × 8 bytes, about 1 MB; a run of the default 1,200 s limit with every bin kept is about 38 MB.
- **Snapshots during a run** are refused. `restore`, `reset`, `load`, a key-off and a stall abort the run: the partial run is dropped and the plant's dyno state returns to idle.
- **Replay:** `dyno`, `dyno_start` and `dyno_stop` are state-changing commands, so the command log records them. Replaying the log rebuilds the run store, with the same ids and byte-identical records.
- **Run hash:** `fnv1a64` over the canonical encoding of settings, start state hash, edits and every sample's bits (the hash `session::image_hash` uses, `session/command.rs:276`).

## 4. Data and API

### 4.1 Run record (JSON, schema `dyno-run/1`)

```json
{
  "schema": "dyno-run/1",
  "id": 3,
  "name": "wot spark +2",
  "hash": "fnv1a64:9c1e...",
  "strategy": { "key": "<strategy key>", "ledger": "fnv1a64:...", "image": "fnv1a64:..." },
  "edits": [ { "addr": "0x9506", "bytes": "<2 bytes>" } ],
  "start": { "snapshot": "base-warm", "state_hash": "fnv1a64:...", "settled": true },
  "settings": {
    "mode": "sweep", "rig": "engine", "absorber": "brake", "from": 2000, "to": 6000, "rate": 300,
    "throttle": 100, "fan_kph": 100.0, "coolant_c": null, "intake_air_c": null, "drum": null, "gear": null
  },
  "environment": { "ambient_c": 20.0, "baro_kpa": 101.3, "rh": 0.0, "fuel": null },
  "engine": { "file": "<engine id>", "j_e": 0.25, "j_e_label": "PLACEHOLDER", "max_rpm": 6400, "vehicle": null },
  "trust": {
    "breathing": "intake",
    "combustion": "placeholder",
    "running_loss": "placeholder",
    "thermal": "placeholder",
    "absolute": "uncalibrated",
    "knock": "none"
  },
  "columns": [ { "name": "rpm", "unit": "rpm", "kind": "dyno" }, { "name": "spark_cmd", "unit": "° BTDC", "kind": "ecu", "src": "readings.spark_adv" } ],
  "samples": [ [2000.0, 18.5], [2003.0, 18.5] ],
  "points": [],
  "events": [ { "t_s": 0.0, "rpm": 2000.0, "kind": "wot", "on": true } ],
  "summary": { "peak_torque_nm": 314.0, "peak_torque_rpm": 2500, "peak_power_kw": 181.0, "peak_power_rpm": 6200 }
}
```

- Values in the example are illustrative, not a run's.
- `trust` values, each read from the plant's configuration and never typed by hand:
  - `breathing`: `intake` | `roots` | `turbo` | `legacy_divider` (the PLACEHOLDER path);
  - `combustion`: `placeholder` (today's spark and mixture curves) | `cycle` (EP4);
  - `running_loss`: `placeholder` (the compiled line) | `engine_file` (R11a);
  - `thermal`: `placeholder` | `engine_file` (R11b);
  - `absolute`: `uncalibrated` | `calibrated` (an engine whose EP4 proof holds) | `illustrative`;
  - `knock`: `none` | `model` (EP5).
- `samples` is row-major in `columns` order. Non-finite values become `null` (session invariant). No field carries wall-clock time.
- Correction is not stored in `samples`. `dyno_run` and `dyno_compare` return corrected values on request, with `cf`, `standard`, `revision` and `in_range`.

### 4.2 Storage

- **In the session:** `Session.dyno_runs`, at most 64 runs and at most 256 MB of samples, ids counting from 1 per load. `load` clears it, as it clears snapshots and the log. The UI uses the same store through its `Session`.
  - A run is refused with `DynoError::StoreFull` when its largest possible size (`max_seconds` × 100 bins × its column count × 8 bytes, or one row per point for a steady run without `keep_bins`) would take the store past 256 MB. `dyno_drop` frees space.
- **On disk:** `eec-bench` writes a run as JSON or CSV with `dyno_export`; the UI's `Export` writes the same bytes through a save dialog. The core does no file I/O for runs.
  - Runs go to a path the request or the dialog gives. A project folder (`<project>/dyno/`) is open decision 4.
- **CSV:** one header row of `name [unit]`, then the samples. The record's metadata goes in a sidecar `.json`, so the CSV opens cleanly in a spreadsheet.

### 4.3 Overlay and delta

- **Alignment:**
  - Sweeps and inertia runs are resampled onto a common RPM grid (default 50 RPM, `grid_rpm`) by linear interpolation of the loaded, rising bins. An automatic's chassis run is aligned on road speed.
  - Steady runs are matched point by point on RPM (and load, from D2).
  - Points in only one run are listed and not differenced.
- **Delta** = B − A per column, plus `pct` for torque and power. ECU columns are differenced too, so "spark +2.00°" is visible beside "torque +x N·m".
- **Mismatch list:** `dyno_compare` returns a `mismatch` array naming every setting that differs between the runs (mode, rig, absorber, rate, gear, drum, throttle, conditioning, environment, strategy key, engine file, start state hash, `trust`). It refuses only when the modes differ or the ranges do not overlap.
- **Smoothing** is display-only, with one filter for every run in an overlay (a centred moving average over `smooth` bins, default 0). Deltas are computed from the unsmoothed grid.
  - INFERENCE (HP Academy forum, summary): "The more smoothing applied the less precise the final curve will be". Dynomax (summary) warns against a different "sample filter" between runs.
- **Overlay count:** up to four runs (one plus three). FACT (MAHA §9.2.2, read directly): "A max. of 3 additional curves can be placed in the background."

### 4.4 Session commands

All go through `Session::execute`, are checked like `engine::Control` ranges (`engine.rs:548-600`), return typed errors (a `SessionError` variant carrying `DynoError`), and appear in `eec-bench`'s `COMMANDS` table (`bench/src/lib.rs:90`) and therefore in MCP.

| Command | Fields | Logged | Response |
|---|---|---|---|
| `dyno_start` | `mode` ("steady"/"sweep"/"inertia"), `rig` ("engine"/"chassis", default engine), `absorber` ("brake"/"motoring"), `from`, `to`, `rate`, `points` [rpm], `step`, `throttle` (percent), `load` (D2), `settle_s`, `settle_max_s`, `average_s`, `back`, `drum`, `parasitic` [a, b, c], `gear`, `lever`, `fan_kph`, `coolant_c`, `intake_air_c`, `keep_bins` (steady only), `name`, `max_seconds` | yes | the run's `id`; the run then advances with the machine (`run`, a routine, or the UI's frames) |
| `dyno` | as `dyno_start` | yes | starts the run and runs the machine until it ends: `id`, `hash`, `summary`, `events`, `time_s` |
| `dyno_stop` | none | yes | ends the active run; the partial run is dropped |
| `dyno_status` | none | no | `{ mode, phase, run_id, t_s, rpm, progress }` or idle |
| `dyno_runs` | none | no | per run: `id`, `name`, `mode`, `rig`, key settings, `summary`, `hash`, `edits` count, `start.snapshot` |
| `dyno_run` | `id`, `standard` (default `raw`), `columns` (default all), `every` (thin to every Nth bin) | no | the record, corrected as asked |
| `dyno_compare` | `a`, `b`, `standard`, `grid_rpm`, `smooth`, `columns` | no | `grid`, `a`, `b`, `delta`, `pct`, `mismatch`, `cf_a`, `cf_b` |
| `dyno_ab` | `base` (snapshot name), `edits` (as `poke_cal`: list of `{addr, bytes}`; later also engineering-unit edits, §4.7), `run` (the `dyno` fields), `standard` | yes | runs A and B and returns their ids plus the `dyno_compare` result |
| `dyno_drop` | `id` or `all` | yes | the remaining count |

- `dyno` is limited by `max_seconds` (default 1,200 s, at most `MAX_RUN_SECONDS` 3,600 s, `session/mod.rs:87`). The UI uses `dyno_start`, because its frames advance the machine; both end in the same store with the same record.
  - Cost, INFERENCE, arithmetic from the §3.2.1 defaults: each steady point takes at least 5 + 2·2 = 9 s, plus the slew, and up to 20 s when it does not settle. A 16 × 16 map is at least 2,304 s emulated and up to 5,120 s, so a full map is one request per row (16 points, at most 320 s) or per few rows.
  - Measured here: A9L at WOT ran at 11× real time (§2), so 2,304 s is about 3.5 minutes of wall time.
- The `engine` status (`engine_status`, `session/helpers.rs:306`) gains `power_kw` and `dyno: { mode, phase, run_id, t_s }`.
- Refusals are `DynoError` variants with plain texts: a run in progress, `to` above the engine's limit, a rate out of range, no such snapshot, the chassis rig without a vehicle file, the store full. Texts that reach a UI toast pass ui-polish §8 (`copy_lint`), and none names a model or feature the system lacks.

### 4.5 eec-bench and MCP

- `eec-bench` gets the command specs above, plus `dyno_export { id, path, format: "json"|"csv", standard }`, which is bench-only because it writes files. The path is bounded and written like the bench's other outputs.
- MCP reuses `parse_command`, `to_json` and `COMMANDS` (`bench/src/lib.rs:713, 435, 90`), so it gets the dyno commands with no further work.

Example, today's commands plus D1 (A/B on one breakpoint of a WOT spark curve, raw edit). `ADDR` and `BYTES` stand for the address of one breakpoint's Y word and its new value, taken from the ledger's definition of the curve (`function_points` reads it); they are placeholders:

```json
{"cmd":"plant","plant":"engine"}
{"cmd":"routine","text":"engine-temp 88\nstart\nwait until closed-loop timeout 120"}
{"cmd":"snapshot","name":"base-warm"}
{"cmd":"dyno","mode":"sweep","rate":300,"throttle":100,"name":"A"}
{"cmd":"restore","name":"base-warm"}
{"cmd":"poke_cal","addr":ADDR,"bytes":"BYTES"}
{"cmd":"dyno","mode":"sweep","rate":300,"throttle":100,"name":"B"}
{"cmd":"dyno_compare","a":1,"b":2,"standard":"sae_j1349"}
```

`dyno_ab` does the same in one request.

### 4.6 Routine steps and signals

Steps, replacing engine-physics §8's `dyno { rpm, hold_s }`:
- `dyno sweep [FROM TO] [rate R] [throttle P] [gear N] [fan K] [as NAME]`
- `dyno steady RPM[,RPM...] | FROM..TO step S [throttle P] [gear N] [settle S] [average S] [as NAME]`
- `dyno inertia [FROM TO] [drum J] [gear N] [throttle P] [as NAME]`
- `dyno stop`

Rules:
- `rig chassis` is implied by `gear N`.
- A `dyno` step starts the run and returns at once. `wait until dyno-done [timeout S]` waits for it.
- A routine that ends with a run still active stops that run (like the faults put back at the end).

New signals: `power` (kW), `absorber` (N·m), `dyno-done` (flag), `dyno-run` (the id of the latest run, for `log`).

New `RoutineHost` methods, with defaults that refuse (as `scp_send` has, `routine.rs:723`): `dyno_start(settings) -> Result<u32, DynoError>`, `dyno_stop()`, `dyno_status() -> DynoStatus`. `Session` and `BenchHost` implement them by calling `EngineSim::dyno`; the UI needs nothing, because its routines run through `Session::poll_routine`.

`dyno-sweep.routine` stays as it is: it exercises the plain hold path, which P1 keeps unchanged. D1 adds a built-in `dyno-power.routine`: warm up, `dyno sweep` with no range (the engine's own, §3.2.2), `wait until dyno-done`, `expect not stalled`, `expect ve > 0.4` at the top as `wot-pull` does. It holds no engine's number, so every strategy with an engine profile runs it (ruth-full-build R13), and each strategy's routine test pins what its run shows (events, the limiter where it has one).

### 4.7 A/B workflow and edits

- **An edit is the subject of the test** (AGENTS.md simulation rule 1): `dyno_ab` exists to make a tuner's change and see the module follow it. Its result always carries the ECU columns' delta (`delta.spark_cmd`), so the change is seen in what the module commanded, not only in torque. Nothing else in the dyno writes calibration, RAM or code.
- **The restore trap.** FACT: `restore` puts back the snapshot's edit record and ROM (§2). So the base snapshot defines the baseline calibration, and B's edits are applied after each restore. `dyno_ab` does exactly this: restore base, run A, restore base, apply edits, run B, compare. B's run record lists its edits. A third run of A from the same base must give A's hash (proof P9).
- **Raw edits** are `poke_cal` bytes. The agent must know the scale and width, which the ledger's definition gives (`table_cells`, `function_points`).
- **Engineering-unit edits** (table or curve id, a cell list, a delta with its unit, resolved through the ledger's scale and width) belong to definition-workbench phase 5, which lists "Edit cells, scalars and flags" and does not yet specify this form. If phase 5 does not take it, D2 defines the resolution as a thin layer over `poke_cal`. The session's existing `remap` command reorders an image's banks and is unrelated; this plan says "edit".
- **Which cells to edit:** the `spark_cell` and `fuel_cell` columns (D2) tell the agent which cells the ECU used at each RPM and load.
- **Agent loop:** warm up and snapshot; `dyno_ab` with an edit; read `delta.torque_nm` and `delta.spark_cmd`, and check `events` and `mismatch`; keep or drop the edit. The run record's `trust` block tells the agent what the torque response rests on (§5).

### 4.8 Capability gating

- **The dyno rides the existing `engine` capability.** `engine` requires `bench` and `dashboard` (ledger-format §6.1), so every required `[readings]` role the dyno logs is present whenever the dyno is available. No new capability. The `dyno*` session commands, the routine steps and the UI tab are added to `CONSUMERS[engine]`'s gate-site list (`ledger.rs:113`), so the gate-site test covers them.
- **Optional columns:** optional `[readings]` roles exist (`lugtmr`, `map`, `boost_duty`, `ledger.rs:859-882`); `rev_limit` and later `knock_retard` are added the same way. A ledger without one has no such column and no events of that kind, not a refusal. `region` and `phase` need the `phase` capability and are absent without it.
- **Knock:** `knock_margin_deg` comes from the plant (EP5) and needs no capability. `knock_retard_deg` reads strategy RAM and goes behind the reserved `knock` capability once that is defined.
- **Chassis rig:** needs the ledger's `vehicle_def` link to resolve (`cfg.vehicle`). It is not a ledger capability, because the vehicle is not part of the strategy.
- **Unknown or modified ROM:** the dyno needs what the engine plant needs, an engine profile, and nothing more; a ledger beside the image supplies it (AGENTS.md rule 5). Without one every dyno control is disabled with the existing texts (`gates.rs`: `No engine profile for this strategy`, `Unknown strategy`).

## 5. What the numbers mean, per phase

### 5.1 What is real and what is model

- **Real, exact to the emulation:** the strategy's code and calibration; what it commands (spark advance, injector pulses, ISC, boost and EVR duty); every `ecu` and `measured` column.
- **Physical model today:** the air (the engine file's intake, Roots or turbo hardware, each value labelled in its file) and the fuel that burns (the injectors' pulses through the port film). Open there: efficiency against engine speed, the throttle law, bores (na-breathing §8).
- **Stand-ins today** (each labelled in the code):
  - FACT: MBT = 25 + 15·(1 − MAP ratio), less 3° per bar of boost on a charged engine (INFERENCE stopgap, boost D11) (`engine.rs:2513`);
  - f_spark = 1 − ((adv − MBT)/40)², clamped 0.1-1 (`engine.rs:2520-2531`);
  - mixture efficiency 1 − 1.2·(λ − 0.9)², with a rich burn limit and a lean misfire at λ 1.6 (INFERENCE; `mixture_efficiency`, `engine.rs:1301`);
  - 88 N·m per gram of air per cycle, and the loss line 0.97 + 0.15·kRPM bar plus pumping, for every engine (`engine.rs:503-504`).
  - INFERENCE: so a spark delta shows the parabola's slope, not the engine's, and a fuel delta shows a real change in burning fuel through a stand-in efficiency curve. FACT (boost-model open item 7, measured 2026-11-26): ANTI at full throttle made 251 N·m at 3500 RPM and 178 PS against the published 290 N·m and 220 PS; the air was right and the spark stand-in cost 11-15 %.
  - D1 and D3 therefore prove and show the mechanism (control, measurement, records, compare, the graph), not tuning truth.
- **From R11:** the running loss from the engine file's Chen-Flynn friction, the thermal model as data, sourced inertia. Every dyno number moves when it lands.
- **From EP4:** torque from the per-event cycle (`cycle.rs`): MBT from the burn. An engine whose re-rated peaks then hold within ±5 % is `calibrated` (engine-physics §9 names the 5.0 HO); others are `illustrative`.
  - INFERENCE: deltas are then more trustworthy than absolutes, because A and B share every systematic error of the model and of the start state.
- **From EP5:** borderline spark and knock margin exist. Before EP5, spark advanced past the knock limit still shows a torque gain.
- **Correction** changes absolute numbers, not percentage deltas (§3.5).

### 5.2 Per-engine status (feeds `trust.absolute`)

| Engine file | Runs today | After EP4 |
|---|---|---|
| `ford-302-ho-1989` (A9L) | `uncalibrated`; inertia placeholder | `calibrated` once the EP4 proof passes |
| `ford-duratec-2.5-24v-v6` (RUTH), `ford-cologne-4.0-ohv-1993` (ANY1, VET1), `ford-modular-4.6-sohc-2v` (FTE1) | `uncalibrated`; inertia placeholder or stand-in | `illustrative` |
| `ford-essex-3.8-sc-1994` (T4J1), `ford-cosworth-yb-2.0-turbo` (ANTI) | `uncalibrated`; MBT under boost a stopgap; inertia stand-in | `illustrative` |
| `ford-cosworth-boa-2.9-24v` | no strategy links it yet (ruth-on-bob B1-B3 make a BOB engine runnable) | `illustrative` |

### 5.3 How it is shown

- **In run records, session output, CSV sidecars and MCP:** the `trust` block and the column `kind`s, as above.
- **Not in the UI.** ui-polish §8 allows no source, hedge or accuracy text, and (owner's hard rule, 2026-11-28) no copy names a thing that does not exist: no "not modelled", no trust or accuracy wording, no label for a missing model. `copy_lint` enforces it. The UI steers by function instead:
  - A column the run does not have is not drawn (no empty `Knock margin` trace before EP5).
  - Compare opens on `Delta`.
  - Rated peaks from the engine file are drawn as plain points (open decision 11).
- This file and the bench README carry the explanation.

## 6. UI

**Home** (an amendment requested of ui-polish §6, the only place homes are specified):
- The Instruments window gets a fifth tab, `Dyno`, after `Engine bay` (`ui/src/instruments.rs:407-410`), gated like `Engine bay` (`bay_gate`).
- The Engine tab's `Dyno` switch stays the manual hold.
- Nothing is rendered before D3 ships.

**Layout:**
- Top row: run type segments `Steady  Sweep  Inertia`; rig segments `Engine  Chassis` (Chassis rendered from D4); fields; `Start run` and `Stop run`.
- Middle: the plot, torque and power against RPM on two Y axes, with `Overlay  Delta` segments, a cursor readout and the rated points.
- Under the plot: the ECU traces, sharing the RPM axis.
- Right: the run list.

**Strings** (ui-polish §3.1 terms, minimal, functional; every label gets a glossary tooltip):

| Element | Text |
|---|---|
| Tab | `Dyno` |
| Run type | `Steady`, `Sweep`, `Inertia` |
| Rig | `Engine`, `Chassis` |
| Fields | `From`, `To`, `Step`, `Rate`, `Throttle`, `Gear`, `Drum`, `Settle`, `Average`, `Fan`, `Coolant`, `Intake air` (units as field suffixes: `rpm`, `rpm/s`, `%`, `kg·m²`, `kg`, `s`, the speed and temperature units of View > Units) |
| Correction picker | label `Correction`; items `SAE J1349`, `DIN 70020`, `EEC 80/1269`, `Uncorrected` |
| Buttons | `Start run`, `Stop run`, `Compare`, `Export` |
| Plot | `Overlay`, `Delta`; axes `RPM`, `Torque`, `Power`; units from View > Units (`N·m` or `lb·ft`; `kW`, `hp` or `PS`) |
| Readouts | `Torque`, `Power`, `Absorber`, `CF` |
| Run list columns | `Run`, `Type`, `Rate`, `Gear`, `Peak torque`, `Peak power`, `CF` |
| ECU traces | `Spark`, `λ`, `λ target`, `Load`, `MAF` or `MAP`, `Injector PW`, `Boost` (a charged engine) |
| Event markers | `WOT`, `Open loop`, `Rev limit`, `Misfire` |
| No value | `--` |
| Disabled, no engine profile | the tab disabled with the gate's tooltip, as `Engine bay` is |
| Disabled, Chassis without a vehicle | tooltip `No vehicle profile` (open decision 12) |
| Disabled during a run (Engine tab RPM, throttle, gear, rollers) | the driven pattern of ui-polish §5.3; tooltip `Driven by Dyno` (`controls::Driver::Dyno`) |

Notes:
- `Start run` and `Stop run`, not `Run`, because ui-polish keeps `Run` for the transport button and `Start` for the engine.
- A CF outside the standard's validity range is shown in WARN colour, with no text. Settings that differ between compared runs are shown in WARN colour in the run list, with no text.
- No source, hedge, accuracy, phase or plan text anywhere, and nothing that names what the system lacks (§5.3).
- Units: `units.rs` gains a power conversion beside `torque_nm`; the graph follows View > Units and offers `PS` as a pick for the power axis.

**Plot primitive:** `render_curve` (`ui/src/instruments.rs:1425`) is the only plot and is hand-drawn on canvas; the UI has no plot dependency. D3 factors it into a shared line plot with several series, two Y axes, a shared X axis, a cursor readout, point marks and a delta mode. The Curves tab then uses it, and emissions-cycles E-phases reuse it for speed traces. The theme gains series colours for up to four runs (today only `series_1`), in both themes.

**UI host:** the UI's `Machine` holds a `Session` and runs through `Session::advance_with`, so a UI run is the same code and the same store as a bench run. `Start run` sends `dyno_start` through `Session::execute`; the frames advance it. The UI's own log (`Machine::engine_command`) records engine and key commands but not plant changes, resets or routines' engine writes (controller.md, "Not in C2"), so a UI run is reproducible from its start snapshot, not from the UI log alone.

**Shots:** headless harness only (`docs/plans/evidence/ui-shots/shoot.sh`), on one naturally aspirated and one charged strategy.

## 7. Validation

Every proof observes as a dyno operator or a datalogger would (AGENTS.md simulation rule 3): it reads the run record, waits for the state it tests, and edits calibration only where the edit is the subject (P7, P9). Proofs that need a corpus image fail when the image is absent rather than passing on an early return. Absolute torque and power are not pinned before D5: R11 and EP4 will move them.

| Proof | Phase | Pass condition |
|---|---|---|
| P1. Off means off | D1 | `tests/tfi_golden.rs`, `tests/engine_natural.rs` and every existing engine, routine and session test pass unchanged with no run active |
| P2. Replay | D1 | The same command log replayed twice gives byte-identical `dyno_run` output and equal hashes. `dyno` and `dyno_start` followed by `run` give the same record. A `dyno sweep` step in `BenchHost` from the same machine and plant state gives equal plant and ECU columns |
| P3. Inertia term | D1 | Sweep at 300 and 600 RPM/s: `torque_nm − torque_brake_nm` = `J_e`·α (7.854 and 15.708 N·m at 0.25 kg·m²) at every loaded bin of the ramp, to 1e-9 |
| P4. Sweep against steady | D1, again in D5 | One naturally aspirated and one charged strategy, WOT: the inertia-corrected sweep at 300 RPM/s against steady points every 500 RPM agrees within 2 % at each point (a proposed threshold, to be confirmed by the first run; a turbo's spool lag is expected to exceed it and is then recorded with its cause, not tuned away). At 100 RPM/s the difference shrinks |
| P5. Inertia chain | D1 | Inertia run with the sized drum: drum torque plus `J_e`·α equals the bin-mean plant `torque_nm` within 1 % at each bin after the first 200 RPM; the run lasts 8-20 s |
| P6. Correction | D1 | CF = 1.0000 at each standard's reference conditions. DIN at 936 mbar and 17 °C = 1.07671 (MAHA's worked example). Every row of the §3.5 table to 4 decimals. p_sat(25 °C) = 31.61 hPa |
| P7. Compare | D1 | A run compared with itself gives zero deltas and an empty `mismatch`. After an A/B with +8 counts on the Y word of one WOT spark curve breakpoint on A9L: `delta.spark_cmd` is +2.00° at that breakpoint's RPM and falls to 0 at the neighbouring breakpoints (linear interpolation is INFERENCE from the function format; the run confirms it) |
| P8. Conditioning | D1 | Two WOT steady runs from the same snapshot. With no conditioning, `ect_c` rises through the run and the record shows it (and, on A9L, the WOT spark retard in `spark_cmd` once past 236 °F). With `fan`, `ect_c` settles and stays within 5 K over the run. With `coolant`, `ect_c` is the set value and the record names conditioned coolant |
| P9. A/B | D1 | `dyno_ab` gives the same two records as the manual sequence of §4.5. A third run from the base gives A's hash |
| P10. Brake absorber | D1 | A sweep on a strategy with a reachable limiter (VET1 in neutral) ends with `limit` near its cut speed, with `unloaded` bins and no negative absorber torque; the same sweep with `motoring` runs to `to` and shows negative torque past the cut |
| P11. Any engine | D1 | `dyno-power.routine` finishes on every strategy with an engine profile; each strategy's test pins its events |
| WOT event | D1 (phase) | On A9L a sweep at 75 % throttle has no `wot` event; one at 80 % has one, and `lambda_target` follows the open-loop WOT value |
| Cursor columns | D2 | `spark_cell` and `fuel_cell` are equal in a bench run and a UI-driven `Session` run from the same snapshot |
| Load hold | D2 | The load controller holds the plant's air per cylinder within ±1 % at every steady point of a grid run row by row; `spark_cell` lands in the expected cell |
| Unit edit | D2 | "+2° in cells (r, c)" by table id and unit gives `delta.spark_cmd` = +2.00° at points whose `spark_cell` is (r, c) |
| UI | D3 | Shots on a naturally aspirated and a charged strategy: a sweep's torque and power curves, an overlay and a delta; `copy_lint` and the ui-polish §8 checklist pass; the `Dyno` tab is disabled without an engine profile; a run started in the UI and a `dyno` request from the same snapshot have equal hashes |
| Chassis | D4 | Manual, steady in the 1:1 gear: `wheel_torque_nm` = T_net·i·η less the file's losses exactly. The module's VSS ÷ RPM matches the gear. Two gears at the same engine RPM: equal crank torque; wheel torque differs only by ratio and loss. A strategy with a neutral limiter runs past it in gear. Automatic: a roller ramp in a held lever position, the record carrying slip and the module's gear |
| Calibrated | D5 | The 5.0's re-rating: 372.9 N·m at 3000 and 205 hp at 4200, each within ±5 % (EP4's proof, run as a dyno sweep and as steady points) at the J1349 reference (990 mbar dry, 25 °C, RH 0, CF = 1). A spark sweep at 3000 WOT peaks within 0.5° of `cycle::mbt` |
| Knock | D6 | `knock_margin_deg` at steady points equals `cycle::knock_margin`; the borderline spark found by a run equals `cycle::borderline` within 0.5°; advancing past it raises `knock` events |
| Agent | D7 | An agent, using only MCP, runs "advance 2° in these cells, run, compare" end to end and reports the delta and events |

## 8. Phases

Order (owner): **D1, D3, D4**, then D2; D5 to D7 follow their dependencies.

| Phase | Waits for | Delivers | Proof |
|---|---|---|---|
| **D1. Mechanism** | nothing (4a, the runtime layer and the engine files are in) | `src/dyno.rs` with typed settings and errors; the `Dyno` sub-state in `EngineSim`; steady, sweep and inertia runs on the engine rig with the brake and motoring absorbers; absorber torque, inertia-corrected torque, power; the `fan`, `coolant` and `intake_air` conditions; the 10 ms sampler with plant and `[readings]` columns, and `region`/`phase` from `Runtime`; the run store in `Session`; correction functions (§3.5); `dyno_start`, `dyno`, `dyno_stop`, `dyno_status`, `dyno_runs`, `dyno_run`, `dyno_compare`, `dyno_ab`, `dyno_drop`; `engine` status power; routine steps and signals; `eec-bench` specs and `dyno_export`; `dyno-power.routine`; ratings read into `PlantDef` (for D3) | P1-P11, WOT event |
| **D3. UI** | D1 (it can start once D1's commands and record exist) | The `Dyno` tab; the shared plot (two axes, overlay, delta, cursor, rated points); series colours; power units; run list; export; driven Engine-tab controls during runs. This is engine-physics EP8's "Dyno routine plot" | UI row |
| **D4. Chassis rig** | D1 | The chassis rig for a manual car, then an automatic (§3.3); the optional driveline loss, wheel inertia and tyre keys in the vehicle schema; VSS from the gear; the `Chassis` segment and its gate | Chassis row |
| **D2. Mapping and A/B extras** | D1; workbench phase 5 for the unit edit (else D2's thin layer) | Load controller (target: plant air per cylinder, or the ECU `load` role) for RPM × load grids; `spark_cell` and `fuel_cell`; the `rev_limit` role traced per strategy | D2 rows |
| **D5. Calibrated numbers and environment** | engine-physics EP4; ruth-full-build R11; `VE(rpm)` (na-breathing §8); the environment half of EP1 (baro, RH, BP or MAP input from baro) | `trust` moves off `placeholder`; correction from a settable environment; absolute numbers pinned | Calibrated row, which is EP4's own proof |
| **D6. Knock** | engine-physics EP5; the `knock` capability defined | `knock_margin_deg`, `knock` events, the `Knock margin` trace; `knock_retard_deg` for strategies with a knock sensor | Knock row |
| **D7. Agent** | workbench phase 6 (MCP) | Nothing new in the core: MCP exposes the commands; progress and cancel for long runs | Agent row |

**First build steps (D1), in order:** (1) `dyno.rs` correction functions and P6, no plant change; (2) the `Dyno` sub-state, the `kinematic()`/`active()` predicate sites and P1; (3) the sweep with the brake absorber and the sampler's plant columns, P3 and P10; (4) steady and inertia runs, P4 and P5; (5) the ECU and phase columns, the run store, the session commands and the log, P2; (6) conditioning and P8; (7) compare, `dyno_ab`, P7 and P9; (8) routine steps, `dyno-power.routine`, bench specs and export, P11. D3 starts after step 5.

## 9. Dependencies and amendments requested

**Met since 2026-11-20:**
- **definition-workbench phase 4a** (merged `5287289`): the ledger, capabilities, `[readings]`, `DashboardReadings::read_with`.
- **One runtime** (`runtime.rs`, EEC-V V2-0b) and **controller C2 and Q1** (`apply_engine_settings`; the UI keeps `Machine`, which now holds a `Session`).
- **Ignition switch, EDIS E1-E4, faults' first switches:** merged; `Action`, `Signal` and `EngineSettings` have settled. The faults build (ROADMAP §2 item 6) will touch them again; whichever lands second rebases.
- **Engine, vehicle and transmission files drive the plant** (boost B1, automatics, cold-start-fixes): the vehicle half of EP1, in fact if not in engine-physics.md's status line.
- **Physical breathing** (na-breathing N1, boost B0-B6) and the **port film and per-charge mixture** (cold-start plant).
- **Optional `[readings]` roles** and the `[phase]` `wot` flag.

**Still open, and what waits on each:**
- **engine-physics EP4** (per-event combustion) and **EP5** (knock): D5 and D6. Requested there as before: EP4's proof names the J1349 reference environment (990 mbar dry, 25 °C, RH 0) so it and D5 are one test. FACT, arithmetic: J1349's CF is 0.9733 at 1013 mbar dry and 25 °C, 2.7 points of the ±5 % band.
- **ruth-full-build R11** (owner, 2026-11-28): the running loss from the engine file, the thermal model as data and physics, sourced inertia, the misfire limit. It changes every dyno number and the conditioning behaviour. D1's proofs are relations, not absolutes, so they survive it; each strategy's `dyno-power` pins are re-read with R11's re-pinning.
- **ruth-full-build R13**: built-in routines hold no engine's number. `dyno-power.routine` is written that way from the start; `wot-pull`'s `rpm >= 5500` is R13's.
- **na-breathing §8 item 1** (`VE(rpm)` in `[induction]`): the shape of the torque curve. Not a blocker for D1 or D3; open decision 13 asks whether to pull it forward.
- **Environment** (the rest of EP1): a settable baro and humidity that the plant breathes and the module's BP or MAP input follows.
- **definition-workbench phase 5:** the engineering-unit edit (§4.7), and a project folder for runs.
- **ledger-format:** the optional `[readings] rev_limit` role (D2) and later `knock_retard`; the `dyno*` gate sites in `CONSUMERS[engine]`.
- **Vehicle schema** (engine-physics §6): optional `driveline.loss_fixed`, `driveline.loss_per_speed`, per-gear efficiency, `wheels.inertia`, `wheels.tyre_loss` (D4).
- **Engine schema:** `ratings.peak_power` and `peak_torque` (with `rpm`) read into `PlantDef` as optional typed fields with their labels (D1, for D3).
- **ui-polish §6 and §3.1:** the `Dyno` home and strings of §6 here; `Driven by Dyno`; glossary entries for the new labels.
- **engine-physics §8:** already points here; its routine step `dyno { rpm, hold_s }` is replaced by §4.6, EP4's proof "on a dyno routine" is D5's run, and EP8's "Dyno routine plot" is D3.

**Uses this plan:**
- **ruth-on-bob B4** ("wide open on the dyno to the rev limit"): a brake-absorber sweep, engine rig or chassis rig in gear (§3.2). It needs D1, and D4 for the in-gear limit.
- **emissions-cycles:** the D3 plot primitive; its ASM dyno load (`EngineControls.road_load_n`, planned there) is a road-load absorber on the same rollers and should share D4's chassis code.

## 10. Open decisions (recommendation first)

1. **What `SAE J1349` computes.** Recommendation: the AUG2004 printed form (1.176/0.176), recorded as `"revision": "AUG2004"`, until the current text is read. Alternative: the measured-friction form CP = (OP + FP)·d − FP, using the plant's own friction, which the sim knows exactly. Its exact wording in the standard is UNKNOWN (INFERENCE from SuperFlow's description), so it waits.
2. **What `EEC 80/1269` means.** Recommendation: the 88/195 form (= ISO 1585 = ECE R85), with the 1980 form available as `eec_80_1269_1980` in session output only.
3. **Default correction.** Recommendation: from data, not a strategy name: the standard the engine file's `[ratings] standard` names where it maps to one offered, else `Uncorrected`. Alternative: one fixed default (`SAE J1349`).
4. **Where runs live on disk.** Recommendation: explicit paths through `dyno_export` and the UI's save dialog now; the workbench project folder once it exists.
5. **Absorber model.** Changed by the re-baseline. Recommendation: kinematic speed control that only absorbs (`brake`), with `motoring` as a named option (§3.2). Alternative: a simulated eddy-current absorber with a PI controller and tracking error, which adds realism that does not help a comparison.
6. **Sweep display torque.** Recommendation: inertia-corrected (`torque_nm`), so sweeps overlay steady runs and the graph does not depend on the placeholder `J_e`. Alternative: brake torque, as an uncorrected load cell reads it.
7. **Chassis driveline loss.** Recommendation: `T0 + c·ω` plus η from the vehicle file, η per gear optional, all absent when the file gives none. Alternative: η only.
8. **Default drum.** Changed by the re-baseline. Recommendation: engine rig sized per run for a 10 s pull; chassis rig 300 kg (MAHA's per-axle figure, a rig property). Alternative: a fixed engine-rig drum.
9. **Bin size.** Recommendation: 10 ms. Alternative: 1 ms raw, 10× the storage for no gain at 600 RPM/s or less.
10. **Capability.** Decided by later work: ride `engine`, as every plant feature since (boost, automatics, engine bay) has.
11. **Rated points on the graph.** New. Recommendation: draw the engine file's `peak_power` and `peak_torque` points from D3, as plain marks with a glossary tooltip. Today's curves sit 12-23 % under the 5.0's (§2), and the marks show that with no words. Alternative (the earlier decision): only for a `calibrated` engine, from D5.
12. **Chassis gate text.** New. Recommendation: `No vehicle profile`. `Vehicle` is the ui-polish term for the Manual / Bench / Engine selector, so this needs the owner's word; the earlier `No drivetrain profile` needed a new glossary term.
13. **Curve shape before D5.** New. Recommendation: build D1 and D3 now, and pull `VE(rpm)` (na-breathing §8 item 1, traced per engine: the 5.0's from A9L's fn9C90, RUTH's from its TP air table) ahead of D4, because it is what makes the graph look like an engine's. Alternative: accept the flat torque line until EP3/EP4.
14. **Default conditioning.** New. Recommendation: `fan` on by default at a labelled PLACEHOLDER speed, `coolant` off, so a default run does not overheat and nothing is pinned. Alternative: no conditioning by default (a default WOT run then overheats, §2), or conditioned coolant by default on the engine rig.
15. **D1 before R11?** New. Recommendation: yes. The mechanism does not depend on R11, and no absolute number is pinned before D5. Alternative: R11 first, so the first graphs already carry the engine files' friction.

## 11. Risks and UNKNOWNs

**Risks:**
- **The graph looks wrong for an engine.** Flat torque, power rising to the plant's limit, peaks 12-23 % under the 5.0's ratings, a turbo engine 13-19 % under (§2, §5.1). It is correct for the model. Mitigation: rated points (decision 11), `VE(rpm)` (decision 13), then R11 and EP4.
- **Over-trust before EP4 and EP5.** An agent told "advance 2°, run, compare" gets a confident delta from a stand-in spark curve and no knock limit. Mitigation: the `trust` block in every record and response, and a D6 rerun of any spark recommendation.
- **Numbers will move** with R11, `VE(rpm)` and EP4, and each strategy's pinned runs with them. Mitigation: D1 pins relations and events, not absolutes.
- **Inertia is a placeholder on every engine.** It sets the sweep's absorber torque and an inertia run's length, not the inertia-corrected curve (§3.2). Mitigation: display the corrected curve; the record carries `j_e_label`.
- **Thermal drift.** At 0 mph a WOT hold gains about 50 °C in 80 s (§2). Mitigation: the `fan` default and the `overheat` event; R11(b).
- **The environment is partial** (§3.5): baro is fixed, so corrected numbers across temperatures mix a real density effect with the ECU's spark against ACT.
- **Long mapping runs** exceed the default run limits and are split into rows (§4.4).
- **Correction constants come from secondary sources** for J1349 (current revision) and DIN 70020. Only EEC 80/1269 and R85 were read as primary texts. No standard read covers a charged engine.

**UNKNOWNs:**
- The SAE J1349_202511 and _201109 texts: formula, limits, friction method and fuel correction.
- The DIN 70020 primary text and its validity limits.
- The ISO 1585:2020 §6 formula and its turbocharged factor.
- The JIS D1001 temperature exponent.
- The RAM address of A9L's Nlmt_flg, and each other strategy's rev-limit flag as a ledger role (some are in tests, none in `[readings]`).
- What drives the TAR input on a real A9L module, and so whether a real sweep would arm accel enrichment.
- The A9L background-loop period (it bounds how fast a steady point can settle); measurable as the interval between executions of its loop head.
- Every engine's rotating inertia (R11c), and the vehicle files' wheel inertia, tyre loss and fixed driveline loss.
- A real dyno cell fan's air speed at the radiator, and representative drum inertia for makes other than MAHA.
- Whether a turbo engine's sweep and steady torque agree within P4's 2 % at 300 RPM/s (spool lag); the first run decides the threshold.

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
- Repo, read at `910ec3d`: the files and tests cited inline under `emulator/src/`, `emulator/ui/src/`, `emulator/bench/src/`, `emulator/tests/`, `emulator/routines/` and `emulator/definitions/`; `research/05-hardware-io/engine-sim-a9l.md` and `a9l-tables-and-idle.md`; `AGENTS.md`; the plans listed at the top, `ROADMAP.md` and `cold-start-fixes.md`.
