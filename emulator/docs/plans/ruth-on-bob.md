# RUTH on a BOB engine: reproduce the real-world swap, explain it, then tune it

Written 2026-11-28 from the owner's goal: **run RUTH (the 1997 Mondeo 2.5 V6 EEC-V module, strategy
ATAFF) on the Scorpio Cosworth 2.9 24v BOB engine, as people have tried in real life, and see how
it runs.** In real life it runs badly. The end goal is to work out how to tune RUTH, or a similar
ECU, for the BOA / BOB engine. The starting point is the R6 section "RUTH and the Cosworth 2.9 24v
(BOA/BOB)" in `research/05-hardware-io/ataff-definition/README.md`: what fits, what the tune must
change at the addresses R1-R5 traced, the hardware, and what the simulator lacks.

AGENTS.md binds every step. Two rules carry most weight here:
- **Simulation rule 1:** the tune is the subject of the test, so calibration edits are allowed as
  a tuner's change followed by the module being seen to follow it. Nothing else writes the
  module's memory, and no plant input is held to quieten a symptom.
- **Research rule 4:** when RUTH runs badly on the BOB engine, the cause is found in the ROM and
  the runs before anything changes. The plant is not tuned until it agrees.

No step names RUTH or BOB in production code: the engine, vehicle and the choice of strategy are
data and user configuration.

| Step | What | Done when |
|---|---|---|
| B0 | **Real-world evidence.** Gather what people report from fitting a Mondeo / Duratec (or other EEC-V or EEC-IV) module to a Cosworth 2.9 24v: the symptoms (idle, cold start, part throttle, WOT, codes, fuel trims), what was fitted (gearbox, injectors, MAF, crank wheel and sensor, coil pack), and what helped. Each report cited and labelled. | A note with the reports; the symptoms the simulation must reproduce, each with its source; owner reviewed |
| B1 | **The crank wheel.** Settle the CONFLICT of R6: the Mondeo manual puts the 36-1 gap at 90 degrees BTDC, an EDIS-6 wheel at 60. Find what RUTH's internal stage expects (documents, a scope trace from a running Mondeo, the stage's behaviour in the ROM where it shows), and make the wheel and gap engine or hardware data the plant reads, not an EDIS-variant constant. | The gap RUTH expects labelled with its evidence; the plant's stage reads the wheel from data; RUTH on its own Duratec unchanged in its tests |
| B2 | **The BOB engine and the car.** A BOB engine file from the BOA file plus BOB's documented changes (variable-resonance intake, EGR, cam chains, heads; S-FS24V, S-WSM-BOB), each value sourced or a labelled PLACEHOLDER. A Scorpio vehicle file with the gearbox the real swaps used (B0). The parts fitted in the swap (injectors, MAF meter, coil pack) as hardware data. | The files load; `tests/defs_files.rs` names them; every value labelled |
| B3 | **A strategy on a chosen engine and vehicle** (generic). A session (and the UI, routines, eec-bench through the one runtime layer) runs a loaded strategy's plant on an engine and a vehicle file the user names, in place of the ledger's links; or the build loader (`definitions/builds/`, engine-physics §6.6) finished to the same end. | RUTH runs on the BOB engine file through the session with no RUTH or BOB name in the code; every other strategy unchanged |
| B4 | **Stock RUTH on the BOB engine.** The runs a real owner and a dyno operator would make: cold and hot starts, warm-up, idle, part throttle, a drive through the gears, wide open on the dyno to the rev limit, a key cycle. Each reading as a datalogger takes it (load, trims, adaptive cells, spark, lambda, injector duty, codes, rev limit). | The symptoms of B0 reproduced, or the difference from them stated with its cause; a mismatch report against RUTH on its own Duratec |
| B5 | **Why it runs badly.** Each symptom traced through the ROM to its cause (the standard air charge 1:3004 and the load-indexed tables, injector duty, the rev limits, the spark tables against the Cosworth's burn, the IMRC and EGR monitors, adaptive limits, the crank wheel), FACT / INFERENCE / UNKNOWN as the research rule asks. | Every B4 symptom has a traced cause or is listed UNKNOWN with the trace that would settle it |
| B6 | **The tune.** Calibration edits, one cause at a time, each followed by the same runs: the module is seen to follow the edit, and the symptom goes or is explained. A tune written as data a tuner applies (the edits with their reasons), not as code. | RUTH on the BOB engine starts, idles, closes the loop with trims near the middle, pulls cleanly to the BOB's own rev limit, and sets no code the engine does not deserve; the tune recorded with every edit's evidence |
| B7 | **Other ECUs on BOA / BOB.** The same method for the other candidates: T4J1 or ANY1 on the BOA (`definitions/builds/t4j1-on-boa.toml`, `research/05-hardware-io/edis-native/ANY1-vs-BOA.md`), other EEC-V V6 modules if their images arrive. | A comparison of what each needs, from runs |

## Inputs the owner may have

- The real-world attempts: forum threads or notes from people who fitted a Mondeo or similar
  module to a BOA or BOB, and what they saw (B0).
- The gearbox those cars used: the Scorpio 24v is automatic only (A4LDE), and RUTH's calibration
  is a manual with its automatic code switched off (B2). Answered: Type 9 or MT-75 RWD manual.
- A scope trace of a running Mondeo's crank signal against its spark, or a Mondeo wiring diagram
  (B1, and the connector map R6 lists as UNKNOWN).

## Owner's answers (2026-11-28)

- **Real-world reports (B0):** the owner recalls a thread on the fordpower forum about fitting
  a Mondeo / Duratec-type module to a BOA or BOB. Not yet found or read; B0 starts there and
  cites what it finds (or records that it could not be found).
- **Gearbox (B2):** the swaps used rear-wheel-drive manual boxes, the Ford Type 9 or the MT-75
  (RWD). So the Scorpio vehicle file takes a manual, not the Scorpio 24v's A4LDE automatic, which
  also suits RUTH's calibration (a manual, its automatic code switched off). Which of the two, and
  its ratios and final drive, are B2's to source per build; both may be offered as vehicle files.

## Status

- 2026-11-28: written. Not started. Order with the RUTH full build's R7 and R8: owner to decide.
- 2026-11-29: started at the owner's request ("Do the rest of item 4"), alongside R9, R11 and R12.
- **B0 done** (`research/05-hardware-io/ataff-definition/b0-bob-swap-evidence.md`). The fordpower
  thread is topic 10169, public, read in full: Dave2302, Dave H and Matt ran two V6 Cosworths on
  1997 manual Mondeo RUTH modules (Matt's a stock BOB Scorpio with a hybrid 2WD MT-75; Dave2302's a
  modified 3.0 FBE in a 4x4 Puma with a manual-select automatic, not a Type 9 or MT-75). The
  symptoms to reproduce: unmodified RUTH starts and runs on the BOB's wheel, coil pack and loom
  "pretty well" (Y1), very slightly rich (Y2), lean on two of three modules in the modified engine
  with the same image (Y3, cause UNKNOWN), no VIS without an IMRC-style position feedback (Y4), a
  base map that needs tweaking (Y5), a coolant reading out of range with the Scorpio sensor (Y6,
  weak), no traction control (Y7), and no wheel or timing problem (Y8). Two cited threads (9246,
  10121) are login-only and were not read.
- **B1 done** (that note section 4). RUTH's stage expects the gap where the BOB's EDIS-6 wheel has
  it, 60 degrees BTDC: INFERENCE, strong (the swaps ran unmodified "pretty well", which a 30 degree
  error could not; a MegaSquirt 2.5 Duratec V6 figure near 58 degrees); the 90 degrees of the 1997
  Mondeo manual and of fordscorpio's EEC-V page sit in text shared with the four-cylinder engines.
  It stays a CONFLICT in name until a V6-specific Ford page or a scope trace is found. The wheel is
  now engine data: `plant.crank_gap_btdc` (Duratec and BOA files 60, INFERENCE with their
  evidence); a wheel off the stage's gap (`EdisVariant::gap_btdc`) shifts PIP, the SAW reads and
  the firings by the difference (`EdisParams::gap_error`, unit test
  `a_wheel_off_the_stages_gap_shifts_its_timing`). RUTH on its own Duratec is unchanged (60 = 60).
- **B2 done.** `definitions/engines/ford-cosworth-bob-2.9-24v.toml`: the BOA file with the BOB's
  documented differences (210 PS DIN at 6000 rpm, 286.6 N m at 4250, rod 130.55 mm, two simplex
  chains, variable intake, the head and cam data FACT from the BOB manual; breathing re-sized
  from its own rating) and a full `[plant]` as a RUTH swap fitted it: the BOB's injector (about
  201 cc/min, a search summary: weak), its 60 degree wheel, and the cam phase RUTH ran on
  (PLACEHOLDER from the Duratec file, with the swaps' evidence); thermostat and TPS counts
  PLACEHOLDER. `definitions/vehicles/ford-scorpio-24v-mt75-1995.toml`: the saloon converted to an
  MT-75 (the TD / late 2.3 set 3.61 / 2.08 / 1.36 / 1.00 / 0.76, FACT for the set; the 3.64 axle;
  205/65R15 and 1564 kg with their CONFLICTs; CdA and the speed sensor's count PLACEHOLDER).
  `tests/defs_files.rs` names both (`the_bob_engine_and_the_scorpio_load`). The variable intake is
  recorded, not modelled (the plant breathes through one manifold).
- **B3 done.** Any strategy's engine plant runs on an engine and a vehicle file the user names
  (`engine::PlantFiles`, `EngineSim::on_files`), the ledger's links where none is named, through the
  one session layer: the session's and eec-bench's `plant_files` (a running engine plant rebuilt on
  the choice, a load drops it; an engine with another cylinder count than the strategy's own is
  refused, and so is a name that is not a file id), and in the window the Vehicle tab's Engine and
  Car menus under the header while the vehicle is Engine (the engine files the strategy can run, the
  vehicle files the plant can drive; held while a routine drives the engine). `tests/plant_files.rs`
  and `machine::tests::the_machine_runs_a_strategy_on_a_chosen_engine`: RUTH on the BOB engine in
  the MT-75 Scorpio starts and idles on its own target; the refusals change nothing. Linux shots
  read in Modern and Retro (the menus, RUTH running on the BOB). Every other strategy is unchanged
  (the full suite).
- **B4 done** (`research/05-hardware-io/ataff-definition/b4-stock-ruth-on-bob.md`). The changes:
  - the BOB file gains its `[thermal]` (the BOA's, PLACEHOLDER) and its VIS with no position
    switch;
  - `ford-cosworth-bob-2.9-24v-vis-switch` is the same engine with the swap's switch;
  - the Scorpio gains the Mondeo's A/C and steering data (PLACEHOLDER);
  - the BOB injector is put on the same basis as RUTH's own: 2.393 g/s, PLACEHOLDER within
    2.29-2.62 g/s for the 191.8-210 cc/min figures at the BOB's 2.75-3.0 bar.

  Stock RUTH runs on the BOB (Y1) through every built-in routine RUTH runs on its own engine, with
  one exception: it stalls back to idle after highway and wot-pull (below). Findings:
  - Without the VIS switch it stores P1519 at WOT above about 3275 rpm and runs 7-10 degrees less
    WOT spark (9-15 % less torque) than with it, which matches the swaps' "keep the ECU happy"
    (Y4). With the switch, its WOT spark is the spark it runs on its own engine.
  - Its load reads about 1.13 times the Duratec's at the same breathing (RUTH's 2544 cm3 standard
    charge), so it sits in higher load cells (Y5).
  - It runs about 4.5 % lean at the file's injector figure and about 4.5 % rich at 210 cc/min, so
    the "slightly rich" report (Y2) hangs on the injector figure and the rail pressure.
  - The cells survive a key cycle.
  - Not in any report: both BOB files stall back to idle after a run to 6000 rpm in neutral. The
    first fuel after RUTH's 1050 rpm cut exit comes too late for the BOB plant's heavier
    closed-throttle drag. Cause UNKNOWN; a smaller inertia makes it worse.

  B5 leads are in the note's section 5.
- **B5 done** (`research/05-hardware-io/ataff-definition/b5-why-ruth-runs-as-it-does-on-bob.md`).
  - **WOT spark without the VIS switch** (FACT, code and runs). The runner monitor's stuck-closed
    filter has a limit of 1:2362 = 0. Its flag, 0x1141 bit 7, sets the monitor state 0x15C4 and
    then the runner state 0x15C0 to 1. Task 54 then clears the runner weights 0x1653 and 0x1654,
    and task 60's runner spark adders go to 0. The borderline adder 0x1658 (table 1:47CE) is the
    whole WOT difference from 4000 rpm: 9.75 / 9.0 / 9.0 degrees.
  - **The stall back to idle** (FACT for the plant). The BOB file's port film (vapour share 0.47,
    a generic single-spray study) meets RUTH's transient fuel, which matches the Duratec's 0.83 and
    adds no refill after a cut. The charges after the exit run at about 1 / 0.47, lambda 2.1, and
    misfire. With the Duratec's film the BOB catches (experiment, restored). The real BOB's film
    is UNKNOWN.
  - **Load.** RUTH's reading of the plant BOB passes the top rows of its spark tables (0.8) and of
    its lambda table (about 0.85) at WOT. The reading rests on the BOB file's VE inference (above
    about 0.82). At part load the borderline spark falls steeply between rows 0.5 and 0.6. The
    standard charge 1:3004 has seven readers to trace before a B6 edit.
  - **Sources.** No Ford figure for the BOB's fuel pressure, injector flow or ECT sensor was found
    in the Scorpio 1995 manual's V6 24V pages; Y2 and Y6 stay open.
- 2026-11-29, at the owner's request: both BOB files take the Duratec's port film as a PLACEHOLDER
  (the B5 note, section 2.5). Every built-in routine then passes on both BOB files as on RUTH's own
  engine; the stock BOB still stores P1519 without the VIS switch.
