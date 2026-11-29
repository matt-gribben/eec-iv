# RUTH full build: the sub-steps

Written 2026-11-27, after EEC-V V4 and the cold-start plant merged to `main` (e5a0509). It splits
build plan §0.5 (`evidence/eec-v/build-plan.md`, "The RUTH full build") into steps that are built
one at a time on `claude/busy-gauss-4n3rk0`, each committed and checked with the owner before the
next. AGENTS.md binds every step: trace through the ROM (FACT / INFERENCE / UNKNOWN with
`bank:addr` and runs), the generic mechanisms only, and the real-world rule (no ECU memory changes
or held inputs to make a check pass).

**PATS (owner, 2026-11-27, revised the same day).** Route (c), PATS mapped out of the tune (the
calibration switch 1:2067 = 00 with its checksum balance, laid as host patches), is RUTH's
default: a tune change of the kind this tuning tool exists to make, which the simulation rule does
not forbid. Route (d), the PATS module emulated over the EBC so the unmodified ROM checks the key,
was meant for later; it was built in R3 ahead of that plan and stays as an option a session
chooses (`set_pats_route module`). Route (b), RAM held every pass, writes the module's memory and
is not used for RUTH.

Inputs: `research/05-hardware-io/ataff-definition/` (census of 488 lookups, traces 1-3, the
engine verdict, `ignition-hardware.md`), ATAFF-v4r and ATAFF-v5r, `research/09-calibrations/
ATAFF/ledger.toml` (466 functions, 115 tables, 83 axes, 10 scalars from the census; `[plant]`,
`[bench]`, `[machine]` from the early start), the Duratec engine file and the Mondeo vehicle file.

| Step | What | Done when |
|---|---|---|
| R1 | Validate the declarations by running RUTH: drive it through key-on, crank, cold and hot idle, warm-up, part throttle and WOT on the dyno, overrun and the rev limit, record every lookup the session's cursor sees (bank, columns, width, signs), and compare each with its ledger entry. Correct what the run contradicts; list what no run reached. | A test pins that every structure the runs look up matches its declaration; the member's `definition_checked` is set if the reached set is complete enough, or the unreached entries are listed |
| R2 | Trace the open roles (345 entries whose role is not traced): units, flag writers, the A/D and expander channel map, every output and what it drives, dashboard RAM, idle targets, fuel scaling (base fuel constant, injector slope, stoich), the IMRC switch rpm, the rev and fuel cuts. Fable research agents, in groups, with runs. | Each entry's role is FACT or INFERENCE with its trace, or UNKNOWN bounded by the code |
| R3 | The closed-loop and phase chain with its thresholds; the EBC traced from RUTH's code (helper 0:5A1D, the priority-17 handler, the query descriptors) and modelled as a generic SCP bus-controller peripheral; on it, PATS route (d): a PATS module that answers RUTH's query 0x26 (header 43 97; 0x28 in the first draft, corrected in R3 from the descriptor table 1:7F52) in-frame, 0x7F for a valid key and nothing or a wrong code otherwise, so the unmodified ROM checks the key (a wrong key starts, cuts fuel about 1 s after it runs above underspeed, sets P1260 (or U1451 when the module is silent: alternatives, never both), and locks out after four starts through KAM 0x08F7); and the OBD-II and self-test path (KOEO and KOER entry, the code store) on the same model. | Route (c) is RUTH's default (owner, revised); route (d) passes the start and lock-out runs as a selectable option; register semantics labelled from the code |
| R4 | RUTH's engine profile in its ledger: `[readings]`, `[self_test]` where supported, `[bench]`, `[plant]`, `[plant.inputs]`, `[plant.ignition]` (with `msd_max_rpm` before the multi-spark band is swept), `[phase]`, pins and labels, the engine and vehicle links, `[profile.pats]`. | The ledger loads with every capability the traces prove |
| N1 | (Owner, 2026-11-27: before R5.) Physical breathing for every naturally aspirated engine: the compiled manifold divider in `breathe_natural` (area / (area + 1.6e-4 x rpm), unsourced) gives 75 kPa at wide-open throttle at 4500 rpm, so RUTH reaches a load of 0.56 and never its 0.75 open-loop threshold (r3-fuel-scaling.md section 7). Reuse the orifice and pumping model of `induction.rs`, with throttle bore, discharge coefficient, idle-valve and leak areas, volumes and volumetric efficiency from each engine file, sourced or labelled. | Wide-open throttle near ambient from the model; every moved golden named and explained; EEC-IV regression byte-identical |
| R5 | Fix the Duratec engine and Mondeo vehicle files where the runs disagree; settle the displacement CONFLICT if the ROM holds a constant. | Each change sourced or labelled |
| R6 | README section "RUTH and the Cosworth 2.9 24v (BOA/BOB)": what transfers to a BOB profile and what will differ, each row labelled. | Written |
| R7 | Tests: `tests/engine_ruth.rs` (starts, idles, closes the loop on both banks, the rev and fuel cuts), `tests/ledger_ruth.rs` (the readings against RAM, the phase), every built-in routine as run. | Full suite and clippy clean |
| R8 | UI: RUTH opens through its ledger with every capability it proves, glossary terms for its new signals, capability gating, shots in both themes from the Linux harness (`ui/shoot-linux.sh`). | Shots read; then V5a |
| R9 | (Owner, 2026-11-28: scheduled after R4.) RUTH's inputs that have no plant mechanism yet (`r2-io-monitors.md` "Plant inputs R4 must add", `r4-profile.md` R4d): the intake-runner monitor (ad:13) following R9C bit 3 within the windows 1:2376-1:237A (P1518); the purge-valve monitor (ad:15) against the purge duty (0x141C / 0x141E, P0443); the EGR pressure feedback (ad:7), a rest voltage plus a rise with the EGR duty R99; the misfire chip behind the expander (commands 0xED / 0xFA / 0xA9 with the LSSI D echo, P1309); the engine-off timer (expander command 0x65 at boot, minutes since key-off, so task 44's hot-restart factor acts); the A/C demand and brake switches (LSSI B bits 4 and 3); fuel level (ext:15, ext:17). Each traced in the ROM first, then modelled through a generic mechanism (an input that follows an output, an expander device model), never a held value that only quietens a code. | Each input driven by physics or a traced device model with its label and source; a warm idle and a drive set none of P1518, P0443, P1309; the hot-restart factor 0x1220 is non-zero after a short soak; what stays a stand-in is labelled PLACEHOLDER with its open trace |
| R10 | (Owner, 2026-11-28: follow-up.) The self-test over the diagnostic bus as a ledger profile: the generic `[self_test.link]` proposed in `r3-obd-runs.md` section 5 (the bus, the module's node, the requests that start the engine-off and engine-running tests, the results request, the accepted / refused answer, the status RAM), so a strategy whose test runs on the bus, with no STO or STI pin, offers KOEO and KOER in the session, routines and UI as the STO strategies do. RUTH first: mode 0x31 routines 0x81 / 0x82, mode 0x33 for the results, status 0x138C (`r3-obd-selftest.md` section 5). | The key designed and in `ledger-format.md`; RUTH's KOEO and KOER run through it to their codes (the same as `tests/ruth_obd.rs` gets by hand); the UI's Run KOEO / KOER enabled for RUTH |
| R11 | (Owner, 2026-11-28: follow-up, found in R7.) **The plant physics RUTH's runs exposed, generic for every engine** (`research/05-hardware-io/ataff-definition/r7-decel-stall.md` section 6, `r7-cold-start.md` section 5). (a) The running loss reads the engine file's Chen-Flynn friction instead of the one compiled formula (0.97 + 0.15 x rpm/1000 bar plus pumping), and every strategy's warm idle air and fuel balance is re-checked after it. (b) The thermal model as data and physics: the thermal mass from the engine file (coolant, oil, metal, each sourced; the 70 kJ/K compiled in today was chosen for a 5.0's warm-up), the heat to the coolant from the burn and from friction (at idle the indicated work all ends as friction heat), checked against a measured warm-up curve of a production engine. (c) Rotating inertia per engine from sources (the Duratec's 0.16 kg m2 is a PLACEHOLDER; flywheel, clutch and crank figures or a logged neutral run-down). (d) The misfire limit (λ 1.6, INFERENCE) sourced. Each a physical model with its source or label, never a constant moved until a routine passes. | Each item modelled or labelled with its source; the decel cut to neutral (case C of r7-decel-stall.md) re-run and its dip explained; the cold-start warm-up times re-read against the measured curve; every strategy's engine tests re-pinned with reasons |
| R12 | (Owner, 2026-11-28: follow-up, found in R7.) **Hardware evidence for the cam phase.** RUTH's `cid_rise` 380 rests on its calibrated injection angle (r7-decel-stall.md section 3.2). Wanted: a scope trace of a running Duratec 25's cam and crank signals, or the manual's drawing of the cam sensor and its target against cylinder 1. Also re-read every strategy's injector-close angle at a warm cruise, not only at the cold start: RUTH's earlier check was taken in a window where its angle is not the calibrated one, and the others were checked the same way. | The Duratec cam phase FACT or a documented CONFLICT; a table of every strategy's injector-close angle at a warm cruise and a warm idle in the plant's convention |
| R13 | (Owner, 2026-11-28: "defined correctly on a per engine basis", found in R7.) **The built-in routines' remaining engine-sized values, per engine** (generic; `docs/code-quality-findings.md` "Built-in routines tuned to A9L / Mustang", `docs/adversarial-audit-findings.md` item 3). Done in R7: wot-pull's `airflow > 400` is `ve > 0.4` (a new routine signal, the air over the engine file's swept volume at ambient density). Left: wot-pull's `wait until rpm >= 5500` (ANY1 and VET1 meet their limiters first; RUTH's rated speed is 6250, the 5.0's 4200), the idle bands `rpm 600..950`, cold-start's fast idle `700..1600`, koer's `rpm >= 1350`, koeo's `wait 57`, the gears a routine uses against the vehicle's gearbox, `rpm 6000` targets. Each defined from data the routine can read (a routine signal or term from the engine or vehicle file, e.g. the rated power speed, or from the strategy's own traced value such as its desired idle), never one engine's number, and each change named in the tests it moves. | No built-in routine holds a number tied to one engine; every strategy's routine tests re-pinned with reasons |

## Status

- **R1 done (2026-11-27).** `tests/ruth.rs` `ruth_lookups_over_its_range_match_their_declarations`:
  67 of 115 tables and 219 of 466 functions reached in the runs, every one as declared, none
  undeclared.
- **R2 done (2026-11-27).** Four notes in `research/05-hardware-io/ataff-definition/`:
  `r2-fuel-air.md`, `r2-spark.md`, `r2-io-monitors.md`, `r2-transmission.md`. Of the 425 entries
  whose text named an untraced input or role, 410 now have their role FACT or INFERENCE; 15 of
  group A stay UNKNOWN, each bounded in its note. 67 RAM and calibration scalars added to the
  ledger. Corrections: the automatic block is switched off by 1:36F3 = 00 (not 1:36F4); RUTH's ECT
  and ACT bytes are 2 °F a count (25 entries fixed; 12 read through a scratch register still to
  check); the "idle routine" 0:8EAA is an exhaust and catalyst temperature model; 0x089B is the
  learned barometric pressure; the rev limit is a torque limit from 6790 rpm and an all-injector
  cut at 7000 rpm (unit FACT by run); knock control, cam timing and most OBD monitors are off in
  this calibration (1:3F04, 1:4D32, mask 1:6816 = 0x12). Still open from R2: fuel scaling (base
  fuel constant, injector slope, stoich; anchor 9:76A5-9:76FB), the 15 group-A entries, the
  twelve scratch-register temperatures.
- **R3 done (2026-11-28).** Notes in
  `research/05-hardware-io/ataff-definition/`: `r3-closed-loop.md` (A), `r3-ebc-pats.md` (B),
  `r3-obd-selftest.md` (C), `r3-fuel-scaling.md` (D, the R2 leftovers), `r3-obd-runs.md` (E).
  - Closed loop (R60 bit 4) waits on R69 bit 5: the modelled exhaust temperature above 850 °F
    (1:25E6) with the start-temperature delay 1:5516, or the band timers 1:25DC; it closes 28-61 s
    after a start. The HEGO inputs were wrong (inverted, 13094 a volt) and the loop closed by
    chance at lambda 0.90-0.93; now upright, 39285 a volt, word step 64, as 9:8C1C reads them, both
    banks switch and hold 0.987-1.011, and `ruth_starts_idles_and_closes_the_loop` waits for both
    banks to switch. The decel fuel cut (Rc3 bit 7) is traced, and reached by run in R5.
  - The EBC is a generic SCP bus-controller model (`src/scp.rs`, `[machine.scp]`), off unless a
    ledger configures it. PATS: the query is message 0x26 (not 0x28); P1260 or U1451, never both.
    **Owner, 2026-11-28: route (c), PATS mapped out of the tune, is RUTH's default**; route (d),
    the PATS module on the bus, is an option (`set_pats_route module`), and passes the start,
    wrong-key, silent-module and four-start lock-out runs (`tests/ruth_pats.rs`). The answer a real
    module gives with no key (`none = 01`) is a PLACEHOLDER.
  - OBD-II and self-test run on the model through a generic scan-tool node (`scp_request`,
    `scp_frames`, routine steps `tester`, `scan`, `expect scan`): modes 01, 02, 03, 04, 07, Ford
    physical 0x13, KOEO and KOER by mode 0x31/0x33, the output test (`tests/ruth_obd.rs`). No
    self-test pin. Not run: modes 0x14, 06, 08, 22, 23, 27, 30.
  - Fuel scaling (D): stoich 14.64 (1:34C4), injector slopes 2.5505 / 2.6632 g/s (1:32AA,
    1:32AC), breakpoint 3.19 mg (1:25DA), dead time fn 1:32B0 (0.97 ms at 14 V), MAF 0.142574 kg/h
    a count (INFERENCE strong). 14 of the 15 group-A UNKNOWN entries closed; 14 scratch-register
    temperatures fixed to 2 °F a count.
  - **Ledger (closes R3):** 98 entries appended to RUTH's ledger: `r3-closed-loop.md` §9.1-9.2
    (41 RAM, 23 scalars), `r3-obd-selftest.md` §7 (11 RAM, 3 scalars, not `[profile]`,
    `[self_test]` or the MIL pin), `r3-obd-runs.md` §5 (4), and the fuel-scaling note's own list
    (16; its 0x0890, 0x06DB and 1:32E3 entries are the closed-loop ones). Reconciled: the adaptive
    trim 0x0890 / 0x0892 is 1/256 with 0x0100 = 1.0 (FACT, fuel-scaling §1; the closed-loop note's
    0x80 = 1.0 came from runs whose cells read 0); the start temperature 0x02DF has its writer
    (fuel-scaling §9). `[phase]`, `[self_test]` and the MIL pin stay for R4 (`[phase]` cannot load
    until `tkyon2`, `ectcnt` and `chkair` are optional roles, a generic change).
- **N1 done (2026-11-28; `emulator/docs/plans/na-breathing.md`).** Every naturally aspirated
  engine breathes through the `induction.rs` orifice model on nine `[induction]` keys; the old
  divider is a labelled PLACEHOLDER fallback no shipped file uses. RUTH at wide-open throttle: 99 /
  97 kPa at 4500 / 6000 rpm (was 75 / 69), load 0.83 / 0.81, barometric learn 29.9 inHg, the 0.75
  open-loop threshold reached. Moved tests are named in the note §7. Open: warm idle vacuum up to
  22.7 inHg (a labelled 1 inHg PLACEHOLDER allowance; VE against rpm is the fix); T4J1 and ANTI
  idle areas still fitted to the old divider. The idle check in `tests/breathing_natural.rs` reads
  two 20 s means: RUTH's closed-loop idle hunts about 17 s per cycle, 702-741 rpm, 25.8-27.5 kPa
  (cause not traced).
- **N1b merged (2026-11-28):** citations for the 302 HO, Cologne 4.0, Modular 4.6 and BOA
  breathing values, no number changed (`na-breathing-sources.md`).
- **R8 done (2026-11-28; `research/05-hardware-io/ataff-definition/r8-ui.md`).** RUTH opens in the
  UI through its ledger with its eight capabilities, the refused controls naming their reasons; on
  the engine it starts and idles, the engine and ECU columns agreeing; shots in both themes read
  from the Linux harness. Found in the shots and fixed generically: the CHECK ENGINE lamp on any
  output, with `self_test` or `obd` (RUTH's device bit: the bulb check, then out); the bench's
  supply on a converter channel (`koeo_ad_counts` counts checked per input; RUTH read 0.0 V); a
  scalar's value read from the image (`ScalarEntry::value_in`: RUTH's stoichiometric word, so
  Target AFR shows); the tachometer's red line from a cut speed in rpm and the dial past it (RUTH
  7000 on an 8000 rpm dial). Read and left: FMEM 40 is R7C bit 6, the barometric default after a
  KAM loss (8:265B, 8:3326). Next: V5a, done the same day (build plan V5a: V5.3 and V5.4 in
  `tests/eec_v_plant.rs`).
- **R9 done (2026-11-29; `research/05-hardware-io/ataff-definition/r9-inputs.md`,
  `tests/ruth_inputs.rs`).** Each input traced, then modelled through a generic mechanism:
  - The **device behind the expander** is a register file (a word per command code and
    sub-address, written with a strobe and read back, 9:5A28): `[machine] expander` `registers`.
    The old expander returned 0 for every setting read back, the P1309 of the runs. That it is
    the misfire chip is INFERENCE; the words the chip itself fills read 0, PLACEHOLDER (the
    misfire monitor is off in this calibration).
  - The **purge valve** is on DUCE channel 2 (`signal.purge`, new); its monitor is the low side
    of a load fed from the battery (`follows_supply`, ratio 0.25 PLACEHOLDER inside the ROM's
    bounds). The **EGR feedback** rests at the module's own default (205 counts, 1:484A) and
    rises with the regulator duty (`follows`, the rise PLACEHOLDER; RUTH's EGR duty stayed 0 in
    every run, so the rise was not exercised: what enables its EGR is an open trace).
  - The **intake runners** are engine hardware: `[induction] runner_kind`, `runner_travel` and
    the position switch's levels in the Duratec file (travel and levels PLACEHOLDER inside
    RUTH's windows, FACT); the ledger keeps the module's output and feedback input (`runner`).
    On an engine with no switch the input rests at the open line's level and the module sets its
    fault. The earlier note's output polarity was inverted and is corrected. The runners' effect
    on breathing is not modelled (no sourced data): open.
  - **A/D channels 13 to 15** convert on an 8065 once something drives them (an 8061 grounds them).
  - The **engine-off timer** answers command 0xE5 with the unpowered time in the layout the boot
    assembles (`soak_timer`; rate 43 and a minute a count PLACEHOLDER): ten minutes off read 9 in
    0x12F0 and 0x08EA. The **hot-restart factor** stays 0 after the plant's own soak (84 degC
    coolant, 40 degC intake: the table's temperature term is 0 there) and is 290 with a
    heat-soaked restart's temperatures set as the test's named condition. Open: the under-bonnet
    heat soak as physics, so the acceptance's "non-zero after a short soak" holds from the
    plant's own soak.
  - **Brake and A/C demand** are the expander's switch inputs (`inputs 0xE4`, `port_in:0x0017`
    bits 3 and 4); the brake follows the existing pedal control. The **A/C**: the clutch output
    (R9E bit 2, clear = engaged), the compressor's load, the refrigerant's high side and its
    high-pressure switch on A/D 5 (which forces the fans) from the vehicle file's `[ac]`; the
    **steering** switch on A/D 6 and the pump's load from `[steering]`. Every A/C and steering
    number is a PLACEHOLDER in the Mondeo file. Driver controls `ac` and `steer` in the session,
    the bench, routines (`ac on|off`, `steer on|off`, flags `ac-clutch`, `ac-high-pressure`,
    `fan`, signal `runner`) and the UI's Vehicle switches, with engine-bay indicators.
  - Runs: a warm idle, a dyno pull through the runner switch and a drive with purge set none of
    P1518, P0443, P1309 (all three were pending before); with the A/C on the idle air goes from
    9.7 to 17 kg/h at the same speed.
  - Not modelled: fuel level (ext:15, ext:17; the formula and P0460's conditions read, no
    sender circuit traced).
- **R11 done (2026-11-29; `research/05-hardware-io/ataff-definition/r11-plant-physics.md`).**
  (a) The running loss takes the engine file's Chen-Flynn set where it has one (5.0, Duratec,
  BOA); the 4.0, 3.8 SC, YB and 4.6 have no `a` and keep the old line, a labelled PLACEHOLDER
  (it is Heywood's total-friction correlation). Warm idle: A9L unchanged (19.3 kg/h), RUTH 15.6
  kg/h (17.1 before) with two degrees more retard, lambda 1.00 everywhere. (b) The coolant
  warms by the first law over the engine (fuel less exhaust less flywheel work) into each engine
  file's `[thermal]` lump (Duratec 121 kJ/K from the manual's fills and mass), with the block's
  loss to the air from a measured map; checked against the measured warm-up of a production
  five-cylinder (Haury and Volkering, Chalmers 2011): the heat split agrees (59 % to the lump
  against 60 % measured at their point), the curve is of the measured order, slower in the first
  minutes (one lump) and faster at the end (no heater). 20 to 88 degC at idle: RUTH 22 minutes
  (28 before), A9L 10, ANTI 15 (32 before). (c) Inertia: no figure found for any engine; the
  labels stay. (d) The misfire limit lambda 1.6 stays INFERENCE, bounded by sources. Case C
  re-run: the dip is 644 rpm (420 before), explained as the neutral fall (31 N m on 0.16 kg m2,
  1850 rpm/s) over the module's exit delay and the film's refill. Seven tests re-pinned, each
  with its reason (section 7). Open: `a` for four engines, the Duratec's `a`, fills and two
  masses marked PLACEHOLDER, a second thermal node and a heater, inertia.
- **R12 done (2026-11-29; `research/05-hardware-io/ataff-definition/r12-cam-phase.md`).** No
  public scope trace or drawing of the Duratec's cam sensor against cylinder 1 was found; the
  1997 manual says the sensor reads a reference cam and is needed only for starting, with no
  angle. `cid_rise` 380 stays INFERENCE (strong); nothing found conflicts with it. The plant
  reports each cylinder's injector-close angle (`inj_close_deg`), and the note has the table at
  a warm idle and a 2000 rpm cruise for every strategy: all sequential ones end on a closed
  valve (158 to 388 degrees before intake BDC); RUTH 388 at idle and 264 at the cruise, as R7
  reasoned; T4J1 moves 100 degrees between the two.
- **R7 done (2026-11-28).** `tests/ruth.rs` (the plan's `engine_ruth.rs` and `ledger_ruth.rs` in
  one file) and `tests/ruth_obd.rs`: starts, idles and closes the loop on both banks; the readings
  against RAM; the phases (power-up, prime, key-on, crank, after-start, closed loop:
  `r7-phases.md`, the power-up timer 0x16CA against 1:4868 and the after-start fuel path at
  9:7972 through a new generic `after_start` predicate); the decel cut on a coast and the recovery
  when the clutch goes down after it (a regression test of `r7-decel-stall.md`, which fails with
  the old cam phase); the speed limits free-revving in neutral (the torque limit's three-cylinder
  cut rotating, source 4, and the 7000 rpm period cut coming and going, governed between about
  6950 and 7100 rpm); every built-in routine pinned with its reasons: city-drive, highway,
  wot-pull, cold-start, dyno-sweep, hot-restart, stall, flood-clear, edis-los, key-start and
  cold-start-key pass (cold-start-key in its strategy-neutral form, the owner's choice: RUTH's
  warm-up wait lies inside its after-start); koeo and koer fail for want of an STI (the test runs
  on the bus, R10). Full suite and clippy clean (the UI's `read_only_folder` test fails only as
  root, documented).
- **R7: the stall after the decel fuel cut traced (2026-11-28;
  `research/05-hardware-io/ataff-definition/r7-decel-stall.md`).** The cut ends a loop late and each
  first pulse waited a cycle: RUTH's calibrated start angle (276 degrees, 152 at a warm idle; the 0
  seen in the first 75 s at closed throttle is R46 left holding the stacked PSW by 9:806D) ended a
  cycle early with the plant's cam rise at 20 degrees. The Duratec file now gives `cid_rise` 380
  (INFERENCE, strong; a cam-sensor trace would confirm) and the port film from RUTH's own X-tau model
  above 30 degC. city-drive and highway pass; case C dips to about 420 rpm and recovers. Open, for
  the plant (section 6): the running loss is one formula for every engine and does not read the
  engine files' Chen-Flynn friction (generic plant work, every strategy's idle balance to re-check);
  the inertia 0.16 kg m2 stays a PLACEHOLDER. Both scheduled as R11, the cam-sensor evidence as R12.
- **R7: the cold-start routine's warm-up traced (2026-11-28; `r7-cold-start.md`).** RUTH's cold
  idle is normal; the plant warms its coolant by the air taken over a compiled 70 kJ/K, so a 2.5 V6
  at idle needs about 205 s at 10x to reach 80 °C (A9L 124, ANTI 259). The routine's 120 s was
  A9L's own time and VET1, T4J1 and ANTI failed it too; it is now a 300 s guard on the state. RUTH
  passes every cold-start check; the thermal model as data and physics is R11.
- **R4 done (2026-11-28; `research/05-hardware-io/ataff-definition/r4-profile.md`).** RUTH's
  ledger loads with `definition`, `dashboard`, `bench`, `engine`, `phase`, `pats`, `key_cycle`
  and `obd`. R4a: `[machine] device_select` (selects at 1:7CBD, DF for the duties), idle air on
  channel 7, the traced outputs and inputs as signals. R4b: `[readings]` with `synced` = R72 bit
  7; `lugtmr` an optional role (generic). R4c: the stored-code profile (`obd`). R4d: the A/C and
  power-steering switches held at rest (both fans were forced on, and a steering load reported),
  the pump monitor following the pump (no P0231), `[plant.ignition] msd_max_rpm` (new key, 1250).
  R4e: `tkyon2`, `chkair`, `ectcnt` optional phase roles (generic) and R3's `[phase]` block. Not
  done, by design: `self_test` (no STO/STI), the lamp on a device bit (UI, R8), the monitor inputs
  with no mechanism yet (IMRC, purge, EGR feedback, misfire chip, engine-off timer, A/C demand,
  brake, fuel level).
- **For R4, the plant inputs the R2 groups found missing or wrong** (details in the notes):
  `plant.max_rpm` above 7100 (done in R5: 7600); `[plant.ignition] msd_max_rpm` 1250 (a
  new key; the stage rejects RUTH's SAWs from 1200 to 1250 rpm); vehicle speed (done in R5: the
  capture at 0x0C18, not 0x0C2C, which is the automatic's output shaft); the A/C pressure switch on ad:5 at rest high and the
  power-steering switch on ad:6 at rest low (mid-scale today forces both fans on and a steering
  load); the fuel-pump monitor (0x0F30 bit 0), the intake-runner monitor (ad:13, following R9C
  bit 3), the purge-valve monitor (ad:15), EGR pressure feedback (ad:7, following the EGR duty);
  the misfire chip and engine-off timer behind the expander; A/C demand and brake (LSSI B bits 4,
  3); fuel level (ext:15, ext:17); keep-alive RAM across key-off. Profile entries proposed with
  them: `[readings]` (r2-io-monitors.md), `[machine] device_select` (moves `signal.isc` to
  `dev:0x0C82.7`) and `captures`, `[signals]` pins, and the injector dead-time role for 1:32B0
  together with a refit of the Duratec file's injector flow (r2-spark.md).
- **R6 done (2026-11-28; reframed the same day for the owner's purpose: a BOB engine on a RUTH
  ECU).** `research/05-hardware-io/ataff-definition/README.md`, section "RUTH and the Cosworth 2.9
  24v (BOA/BOB)": what fits as it is (cylinders, firing order, sequential injection, MAF metering
  within RUTH's meter range, idle speed), what the tune must change at traced addresses (standard
  air charge 1:3004 to 5541, injectors at about 87 % duty if kept, the rev limits, road speed,
  IMRC/VRIS, EGR), the hardware (ignition stage, a crank-wheel gap CONFLICT of 90 against 60
  degrees to settle first, the gearbox: a manual or a separate controller), and what the simulator
  needs to show it (a BOB engine file, a Scorpio vehicle file, a session running a strategy on a
  chosen engine and vehicle).
- **R5 done (2026-11-28).** `research/05-hardware-io/ataff-definition/r5-engine-vehicle.md`.
  The Duratec file's injector slopes (2.5505 / 2.6632 g/s), breakpoint and stoich are the ROM's
  own, with the ledger's MAF unit (0.142574 kg/h), the dead-time role on 1:32B0, `power_on_ram`
  and the pulse-width scale; the displacement CONFLICT is settled for 2543 / 2544 cm3 (the
  standard air charge 1:3004 and Ford's SVT Contour supplement). On the plant RUTH's load at wide
  open is 0.83 at 4500 rpm and 0.81 at 6000, the plant's lambda is within 1 % of the command
  (it was 40 % lean of it), and the closed-loop idle holds 0.99 to 1.01 on both banks. RUTH's
  vehicle speed is the device at 0x0C18 with a programmable divider at 0x0C14 (a new `divider`
  key on `[machine] captures`), 8000 pulses a mile (1:524A); the decel fuel cut is reached on a
  real coast-down and ends at 1050 rpm (`tests/ruth.rs`). Not modelled, labelled: the unmetered
  air 1:3158 (purge and brake-servo air share its adder; the PCV breathers are after the meter)
  and the hot-air term. Finished after the merge: the thermostat 92 / 106 degC (FACT, the
  manual's 303-03 specifications, was the 89 / 100 stand-in); `plant.max_rpm` 7600, a labelled
  model ceiling above RUTH's 7000 rpm cut (the 6400 stand-in hid both rev limits); the stale
  displacement and idle-target text (1:520A = 725 rpm); the ledger's slope-word notes and
  `[ram.vss]` (FACT by run); R2's note now says 0x0C2C is the output shaft. Still open,
  labelled: the throttle bore (PLACEHOLDER, below the SVT's 60 mm), VE and volumes, the
  unmetered-air path and the hot-air term, tyre / mass / CdA not re-checked.
- **R13 done (2026-11-29).** No built-in routine holds one engine's numbers. The strategy's own
  desired idle is a `[readings] idle_rpm` role, read with or without the dashboard capability,
  traced on every engine-plant strategy (A9L 0x0166, ANY1 0x0176, VET1 and T4J1 0x015C, ANTI
  0x015A, each a byte of 16 rpm; RUTH word 0x118C in rpm x 16, stored at 0:84C5; FTE1 byte
  0x1456; ledger-format §4.13). New routine terms: signals `idle-target`, `idle-error`,
  `ecu-rpm-error`, `rated-pct` (the engine file's `ratings.peak_power` rpm) and flag `codes-sent`;
  steps `rpm idle|rated`, `hold idle|rated`, `gear top`. The routines: the idle bands are
  `idle-error -150..200` (cold fast idle `-200..400`, hot restart `-150..350`; the old bands'
  widths about their engines' targets), koer waits for the KOER phase, koeo for the fast codes,
  dyno-sweep runs idle to rated speed and checks the module's rpm against the engine's,
  wot-pull pulls to the rated speed, highway and stall use top gear. A live STO decode leaves out
  a pulse still lit (its class is not known until it ends) and holds the last code until a code
  gap has passed (session and harness alike). Tests moved, each with its reason in its comment:
  the stall routine now passes on ANY1, VET1 and T4J1 and the cold start on ANTI and VET1 (each
  engine within tens of rpm of the ROM's own raised target, which the old fixed bands sat under);
  wot-pull passes on ANY1 and VET1 at their 4200 rpm rated speed, their limiters now pinned by
  `any1_wot_pull_to_its_limiter` and `vet1_wot_pull_to_its_limiter` (the old target as test data);
  ANY1's cold start still misses, now 424 rpm over the ROM's own 1584 rpm target (the plant's cold
  idle air and friction, R11); RUTH's koeo fails at L7 too (no STO). Open: FTE1's routines use
  `gear N` on its automatic (they need lever steps; FTE1 has no key-cycle profile either), and
  koer's goose waits (`wait 64`, `wait 35`) are still one prompt's timing (a step that waits for
  the strategy's own dynamic-response prompt would replace them).
