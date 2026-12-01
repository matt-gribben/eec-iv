# Open issues after the Cosworth 24V plant work (2026-12-01)

A follow-up list. It covers what the work of 2026-12-01 left unresolved:
- the BOB engine file from EXIT's data;
- EGR;
- A/C;
- the VIS;
- cold start;
- the lamp research.

Each item gives:
- what is open;
- where the evidence is;
- what kind of work closes it: **source** (a document or measurement to find), **trace** (ROM work), **build** (plant or tool work), or **owner** (a decision);
- what would settle it.

Car names: the BOA modules (GTAS4 / 1GAA, 7af4e252 / BABY) are in the 1991-94 Granada Scorpio. The BOB module (ABAR0 / EXIT) is in the 1995-98 Scorpio, a different car that replaced it.

State on main: `72939bea`. Every suite passes, with no known failures. Five tests are `#[ignore]`d, each with its reason in its doc comment.

## 1. Cold start (highest priority)

The cold-start plant code is held on branch **`cold-start-b5`** on origin (a4116a11, local name `worktree-agent-a2181282392c835ee`). It contains B4 and the stored-fuel research, and is behind main. When you merge main into it, expect a conflict in the `tests/data/a9l-config.txt` golden, which needs re-recording, and take main's 5W-30 oil and A9L phase-reader fix. Its evidence is on main, in `evidence/cold-start/exit-cold-stall.md` §6 and `module-film-models.md` §6. Plan record: `bob-plant-models.md` answers 10-14.

With B5, EXIT, RUTH and FTE1 start from -7 and -20 °C soaks. Main today: A9L starts cold, and EXIT stalls at -7 °C.

| # | Issue | Evidence | Kind | Settled by |
|---|---|---|---|---|
| 1.1 | **A9L (the 5.0) stalls at -7, -20 and 0 °C on B5.** Its mixture is right (λ 0.80-0.91 after start), but it loses speed after the flare even at full burn: at -7 °C, 174-196 N·m of combustion against 194-201 N·m of loss. Then the module's own sequential-sync gap (FACT, traced) leaves 4-6 charges with almost no fuel. | `exit-cold-stall.md` §6.5-6.9; `module-film-models.md` §6; `v8-friction.md` | source | A logged cold start of a stock 5.0 (rpm, MAF, Desmaf against time); a cold-soaked 5.0's injector pulses on a scope through sync |
| 1.2 | **The 5.0's cold friction at cranking speed is about 25 % high** (INFERENCE from the cold-to-warm cranking ratios of other engines). No V8 motored-friction data was found. | `v8-friction.md` | source | Motored or cranking torque, 80-300 rpm, on a petrol V8 at 20, 0, -10 and -20 °C; or a 5.0's cranking current at those temperatures |
| 1.3 | **A9L's -7 °C idle loss is about 40 % above what its own cold air carries** (215 against about 155 N·m). Not traced to a friction term. | `v8-friction.md` | trace + source | As 1.1 |
| 1.4 | **RUTH's cold tip-in misses its band** (1.12 s against 1 s). One film v per temperature can't follow a film whose equilibrium mass moves with load. | `module-film-models.md` §6 | build | A generic film law with the module's equilibrium mass M_eq(T, load) instead of one v(T) |
| 1.5 | **EXIT's run-up:** 8 firing events to leave crank (inside Ma's 3-8) but 15 to reach 1000 rpm. The test `exit_leaves_crank_within_the_measured_run_up` is on the B5 branch. | `exit-cold-stall.md` §6 | source | A measured run-up for a V6, or Ma's Fig. 2.9 criterion confirmed for a larger engine |
| 1.6 | **γ (pulse saturation) is a straight line from -15 to 25 °C.** Ma's -10, -5 and 0 °C starts exist but were never printed. Whether γ scales with port size is UNKNOWN: every source engine is an I-4. | `exit-cold-stall.md`, `stored-fuel-return.md` | source | Ma's unprinted runs (write to the author or MIT); SAE 950067; large-port film data |
| 1.7 | **No source gives a rate for the stored cold-start fuel's return.** | `stored-fuel-return.md` | source | Sampson's MIT thesis (1721.1/34083); full texts of SAE 971656 and 1999-01-0220; SAE 982645 |
| 1.8 | **RUTH's after-start loss is lower than its calibration implies** (29 % against 50-65 % at -7 °C). | `module-film-models.md` §6 | source | As 1.6 |
| 1.9 | **EXIT's cold film cells look extrapolated** (flat from -34 to +3 °C, exactly linear in load), so the BOB keeps the generic film. The BOA 2.9, 4.0, 3.8 SC, YB and 4.6 have no module film trace yet. | `module-film-models.md` | trace | A film-model trace of each of those engines' modules (as A9L, RUTH) |

## 2. BOB breathing and idle (EXIT)

| # | Issue | Evidence | Kind | Settled by |
|---|---|---|---|---|
| 2.1 | **The plant idles at 858 rpm against EXIT's desired 720**, with EXIT's spark held back to 5.5° and its valve air at 0. EXIT's base idle table and the one published log (about 860 rpm, 0.38-0.42 lb/min) disagree by half. `exit_trims_its_idle_air_inside_its_range` is ignored. | `bob-plant-models.md` B3b record; `trace/r1-air-charge.md` §4 | source | A warm idle datalog from a car on EXIT, in P/N and D (rpm, PID 0x10, 0x11AE, 0x0848) |
| 2.2 | **EXIT's load reads 5.9-7.8 % over its own model** at 235 counts and 2100 rpm (down from 10 %). `exit_infers_standard_pressure_on_a_drive` is ignored. Interpolating area between table rows, where EXIT interpolates charge, adds part of it. | B3b record; `na-breathing.md` | source | The BOB throttle plate's effective area against angle (the throttle body is the BOA's, carried over) |
| 2.3 | **Two EXIT figures for the closed-plate air disagree by 14 %:** 1:3166 (0.48 lb/min) and 1:2374 row 0 less the unmetered air (0.42). The file uses row 0 (owner). | B3b record | trace | What 1:3166 means to EXIT, if it is not the closed-plate air |
| 2.4 | **The physical path of the 0.140 lb/min unmetered air** is UNKNOWN (PCV is a weak INFERENCE). | `trace/r1-air-charge.md` | source | The 1995 workshop manual's breather and intake layout |
| 2.5 | **Full-throttle torque falls short of Ford's figures:** 225-228 N·m against 241-247 at 5250-6000 rpm. | B3b record | trace | Check the torque map at high speed; the √T against 1/T question in 2.6 |
| 2.6 | **EXIT's charge-temperature law is √T; the plant's VE conversion uses 1/T.** That would put the curve 3.7 % lower. | B3b record | trace | Trace how EXIT's ACT correction 1:230C feeds its load |
| 2.7 | **Throttle bore** (60 mm placeholder) **and the TP sensor's wide-open volts** are UNKNOWN. `tp_wot` is 959, inside the ROM's 938-980 count window. | `egr-and-bob-sensors.md` §4-5 | source | The 1995-98 Scorpio TP pinpoint test (303-14), or an OBD log of PID 0x11 at wide open; a measured bore |

## 3. VIS (the BOB's variable intake)

| # | Issue | Evidence | Kind | Settled by |
|---|---|---|---|---|
| 3.1 | **Vacuum-chain PLACEHOLDERs:** the actuator's stroke (10-25 kPa), travel (0.5 s), reservoir (0.5 L), actuator volume (0.1 L) and check valve. | `trace/r5-vis.md`; both BOB files | source | The workshop manual's VIS section, part numbers, or a measurement |
| 3.2 | **Which output level opens the ducts** is INFERENCE (strong): energised means vacuum, which means the ducts are closed. | `r5-vis.md` §2 | source | A vacuum gauge or the actuator rod at 3000 rpm wide open against 4000 rpm |
| 3.3 | **The per-state breathing comes from one owner's rolling-road chart** (a BOB on a BOA module in a Sierra), read by eye. Below 2500 rpm the split is UNKNOWN. | `r5-vis.md` §5; B3b record | source | A dyno run of a BOB with the VIS held open and held closed |
| 3.4 | **How the swaps wired RUTH's runner output** is UNKNOWN. On the switched file it closes the BOB's ducts above about 3275 rpm, which is wrong for the BOB. | B3b record | source | A swap's wiring diagram |
| 3.5 | **"Hose off" caps the supply side only.** The vacuum leak a loose hose causes is not modelled. | B3b record | build | A leak orifice on the hose-off condition |

## 4. EGR

| # | Issue | Evidence | Kind | Settled by |
|---|---|---|---|---|
| 4.1 | **The valve response (0.20 s) is a bound from the modules' own loops** under the owner's scoring rule, not a measured figure. A 1 s lead after a target step would give 0.14 s. | `egr-and-bob-sensors.md` §8-9 | source | A measured EVR and valve response, for example a scope on a 1995-98 Scorpio's EVR line |
| 4.2 | **The EVR's dependence on source vacuum is not modelled.** The bound depends on it, and on the valve-area slope. | §9 | build + source | Ford's EVR output against source vacuum |
| 4.3 | **Valve flow area against lift** has no hardware source. The full-open area (61.0 mm² BOB) is a module-derived bound. | §8 | source | The valve's flow curve |
| 4.4 | **Exhaust gas density behind the orifice** is assumed (0.45 kg/m³, or the plant's exhaust temperature). | `egr-and-bob-sensors.md` | build | Compute from the plant's exhaust temperature everywhere |
| 4.5 | **EXIT's DPFE idle zero (0x083E) stays at its KAM default of 110 counts** against the sensor's 102. INFERENCE: the 40 s idle is too short for it to learn. | §9.7 | trace | Trace the zero's learn conditions and time |
| 4.6 | **About 20 ABAR0 curves that read 0x0102 still have no x unit** (purge, catalyst, 1:3222, 1:307A, 1:575E). | `egr-and-bob-sensors.md` | trace | Fill the units: 0x0102 is 1/1024 lb/min |
| 4.7 | **The BOA never drives its EVR in the built-in KOER**, so its KOER EGR step is never exercised. | B2 report in §8 | trace | Find the KOER EGR step's conditions in GTAS4 |
| 4.8 | **Not converted to the EGR model:** RUTH's DPFE (owner decision 8, until RUTH's feedback block is traced) and A9L's EVP (decision 7). | plan answers | owner + trace | — |

## 5. A/C and inputs

| # | Issue | Evidence | Kind | Settled by |
|---|---|---|---|---|
| 5.1 | **The `[ac]` and `[steering]` figures in both Scorpio automatic vehicle files are PLACEHOLDERs** (the MT-75 file's). | vehicle files | source | Compressor and head-pressure figures for each car |
| 5.2 | **That the BOA's LSO 6 drives a cut-out relay in series with the driver's switch** is INFERENCE. | `boa-definition/fragments/b1-ac.notes.md` | source | A 1991-94 Granada Scorpio A/C wiring diagram |
| 5.3 | **What pulses the BOA's A/C line for the heated windscreen** is UNKNOWN. | COMPLETE.md §6.5 | source | The Granada Scorpio's wiring diagram (Ford EVTM, Haynes 1245), or a scope on ACC with the screen on |
| 5.4 | **An analogue A/C pressure transducer** is deferred until a strategy reads one (decision 9). | — | owner | — |

## 6. Gearbox

| # | Issue | Evidence | Kind | Settled by |
|---|---|---|---|---|
| 6.1 | **The A4LDE's solenoid valve response (30 ms) is a PLACEHOLDER** (Tameson's direct-operated figure, measured on air). | `abar0-definition/r-transmission.md` §12 | source | A Ford or solenoid maker figure for the A4LD/A4LDE solenoids |
| 6.2 | **EXIT's 1-2 ms SS3 dropout** (its own `ei` inside a called routine) is modelled as real. What the real expander chip does between serial refreshes is UNKNOWN. | §12 | source | The expander's datasheet or a scope on the solenoid line |
| 6.3 | **Vehicle file names:** `ford-scorpio-24v-auto-1991.toml` is the Granada Scorpio's. A rename touches ledgers and tests. | — | build | Rename to name the Granada Scorpio |

## 7. Ledgers and emulator

| # | Issue | Evidence | Kind | Settled by |
|---|---|---|---|---|
| 7.1 | **T4J1 (CZAW0-e708e5b1) probably has A9L's phase-reader flaw:** a 98 ms PIP timeout as "no PIP". The GTAS4, GHAJ0, 58665f2f, 50a1cbf8 and 7af4e252 timeouts (0.85 s) are not that flaw, but their role is unproven. | `evidence/cold-start/phase-no-pip.md` | trace | Trace each strategy's first-PIP or stall flag (A9L's is R2D.4) |
| 7.2 | **The BOA ledgers' remaining blockers.** | `boa-definition/COMPLETE.md` §6: 14 items, among them units carried from A9L, mechanically traced roles, KAM layout, the O2 open level, scan-tool KOEO over DCL needing 91 blocks against 60, HSO record bytes, BABY's latched mode | trace | Per item |
| 7.3 | **EXIT's ledger blockers.** | `abar0-definition/README.md` and trace notes | trace | Per item |
| 7.4 | **The BOA's lamp is INFERENCE "none".** STO J1-17 and STI J1-48 are strong INFERENCE. | `research/05-hardware-io/boards/scorpio-24v-lamp-wiring.md` | source | A 1992-94 Granada Scorpio 2.9 24V EVTM or Haynes wiring page, or the owner's handbook's warning-lamp page |
| 7.5 | **The 8065 merges all HSI edges within one 32-state window into one capture;** the emulator makes one capture per edge. No effect on counts (INFERENCE). | `research/05-hardware-io/io-timing.md` C23 | build | Model the window, if a strategy is found that depends on it |
| 7.6 | **The stray 10 30 10 slow block at key-on** (seen in the UI on 1GAA). | earlier UI testing | trace | — |
| 7.7 | **Pins recorded on macOS only:** the TFI and natural-breathing pins moved with the 5W-30 change, and the Linux pins were already stale (ROADMAP). | `tests/engine_natural.rs`, `tests/tfi_golden.rs` | build | Re-record in the cloud sessions' Linux |

## 8. Already on the roadmap

These have their own plans:
- the NGVC0 and NGVB5 ledgers (`ngv-ledgers.md`), including 22CA's unexplained checksum;
- the tool-gap audit (`tool-gap-audit.md`). Its inputs, the agents' scratch scripts, are temporary.

## 9. Housekeeping

- About 30 agent worktrees remain under `.claude/worktrees/`, local to this machine; their build folders were deleted on 2026-12-01. All their work is on main or in `cold-start-b5` on origin, so all of them can be removed.

## Suggested order

1. **Cold start** (1.1-1.4): a film law against load (1.4) is a build that needs no new source; the rest need sources.
2. **Cheap traces:** 7.1 (T4J1 phase reader), 4.5 (DPFE zero), 4.6 (ABAR0 units), 2.6 (√T against 1/T).
3. **Owner measurements, if a car is available:** 2.1 (idle log), 2.7 (TP at wide open), 3.2 (VIS rod), 4.1 (EVR scope).
4. **Document hunts:** the Granada Scorpio EVTM (5.2, 5.3, 7.4) and the 1995 workshop manual (2.4, 3.1).
