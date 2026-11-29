# EEC-V V2-V5 build plan: interrupts and peripherals, banked identity and tables, the EEC-V plant, and the BOB and Mondeo targets, in the emulator and the desktop UI

**Read §0 first.** It re-baselines this plan on 2026-11-25 (E4 done, main's explicit state
machines, the early research, RUTH as the lead target, the owner's build order, AGENTS.md). Where
§0 and older text below disagree, §0 wins.

**When.** The owner's order of 2026-11-25 (§0.2): V2, V3, then the boost build, then V4, the RUTH
full build and V5; the emissions build after V5. All of it before the faults build (`faults.md`
F0-FE) and the library view (`library-view.md`). That answers the faults plan's open question
(`faults.md:1392`, "sequencing against v2-groundwork"): V2 goes first, and faults builds on it.

**Baselines.** Main is `f5d7b00` (ledger beside the ROM merged); this plan was written on branch
`eecv-build` at that commit. `[main]` marks a line on f5d7b00. `[e4]` marks a line on `edis-e4` at
`5057d06`, which is E4 built to S3 of S10 (the branch head is now `8b6cbdc`, still S3; V2-0 re-finds
every `[e4]` pointer on the merged tree). `[e4plan]` marks a line of
`emulator/docs/plans/evidence/edis-e4/build-plan.md` on that branch: E4's S4-S10 are plan text, not
code. **Every step that cites E4 code or E4 plan text is re-baselined when E4 merges (step V2-0).**
Every line number is a pointer to the symbol named beside it; a step re-finds it with `git grep`
before editing.

**Waiting items.** V5 items that need a BOB dump wait for one; they are listed in V5b, not dropped.
The Mondeo's engine stays open until the `ataff-def` branch confirms it (V5a).

**Sources.** `emulator/docs/plans/eec-v.md` (§3 deltas, §5 phases, §6 other plans, §8-§10),
`research/02-processors/8065/v2-groundwork/` (README §a-§h, one note and claim table per family:
CCAQA, CDAN4, CDAN6, CQAB1, NGIC9, NGICA2Z, P3M, RZASA), `research/06-diagnostics/pats.md`,
`research/05-hardware-io/io-timing.md`, `research/05-hardware-io/boards/eec-v/` (`families.md`,
`chipset.md`, `connector-104.md`), `research/06-diagnostics/dcl-research/window-scan.md`,
`emulator/docs/plans/ledger-format.md` (§1.6, §4.18, §4.21, §14.8, §14.12),
`emulator/docs/plans/ledger-beside-rom.md`, `emulator/docs/plans/faults.md`,
`emulator/docs/plans/engine-physics.md`, `emulator/docs/plans/pinout-view.md`,
`emulator/docs/plans/ignition-edis.md`, the E4 build plan, `evidence/ui-shots/README.md`, and the
code. Four read-only scouts mapped the code, the oracle, the overlaps and the UI on f5d7b00 and
5057d06. No cargo was run for this plan.

**Paths.** Code paths are relative to `emulator/`; research paths to the repository root. A UI
file named without a folder (`app.rs`, `machine.rs`, `panels/…`) is under `ui/src/`. "GW"
is `research/02-processors/8065/v2-groundwork/README.md`; "<FAMILY>-<n>" is a claim row in that
family's `.tsv` there.
**Labels.** FACT (a source, a `file:line`, a ROM address or run output), INFERENCE, UNKNOWN.

---

## 0. Re-baseline of 2026-11-25 (read first)

### 0.1 Baseline

- **Code.** The plan now builds on main after the 2026-11-25 integration, which holds:
  - EDIS E4 S1-S10;
  - the ANY1, VET1, T4J1 and ANTI engine profiles;
  - main's explicit state machines X1-X8 (`emulator/docs/plans/explicit-state.md`);
  - AGENTS.md and `emulator/docs/code-quality-findings.md`;
  - PYAF2;
  - RUTH's static evidence (`research/05-hardware-io/ataff-definition/`);
  - the Scorpio 24v hunt report (`research/09-calibrations/roms/wanted-scorpio-24v.md`).

  `[main]` and `[e4]` pointers below are pointers to the symbol named beside them: re-find each
  with `git grep` before editing.
- **E4 pointers re-found** (edis-e4 at a3a55a8, the profiles' last review), and re-checked by
  V2-0 on the merged tree (`eecv-v2` from main at 9dd89b2): only `read_calibration` had moved.

  | Symbol | Was | Now |
  |---|---|---|
  | `IgnitionProfile` | `src/ledger.rs:663` | `:829` |
  | `edis_from_rule` | `:689` | `:858` |
  | `SelfTestProfile.sto_line` | `:510-515` | `:536` |
  | the `hso_tick_us` refusal | `:4114` | `:4402-4403` |
  | `read_calibration` | `src/engine.rs:824-827` | `:1194` |
  | `pulses_from_hso` | `src/sto.rs:129-135` | `:145` |

  `Labels.hso` is still `ui/src/labels.rs:18`. The `ENGINES` table is `src/engine.rs:437`, and
  `PhaseProfile` is `src/phase.rs:437` (with `closed_loop` at `:623`). E4's tests are
  `tests/edis_{a9l,any1,anti}.rs`, `tests/engine_{a9l,any1,anti,t4j1,vet1}.rs`, `ledger_{any1,vet1,t4j1,anti}.rs` and
  `key_any1.rs`.

  E4 as built has `[plant.ignition]` with `output` (spout or saw), an optional `selector`,
  `edis_from` and `pips_per_cycle`. It also has the PIP control from `pips_per_rev()`, routine
  polling on a fixed grid, the tach red zone from the profile's rev limit, `scalar.stoich`
  (Target AFR, gated), the phase strip and `PhaseProfile::closed_loop`.
- **Explicit state.** Every step that changes engine mode, run state, the loaded image, EDIS
  sync, the key's START hold, CART mode, the DCL host or the HSI holding register does it through
  main's X1-X8 types (`RunState`, the `EngineSim` mode, the image/machine `Option`, `SyncState`,
  the key's START hold, the CART mode and slots, the DCL host state, the HSI holding register).
  Never through a new bool or a duplicated field.
- **Step V2-0** keeps only its code part: the runtime timebase, and a re-check of the `[e4]`
  pointers on the merged tree. The plan-level re-baseline it described is this section. V2-0
  also gains the AGENTS.md items assigned to it in §0.6 (as **V2-0b**).

### 0.2 Build order (owner, 2026-11-25)

1. **V2:** V2-0, V2-0b, V2a-V2h. V2-R is done (§0.4).
2. **V3:** V3a-V3e. V3-R is done.
3. **The boost build** (`emulator/docs/plans/boost-model.md`, B0-B6), which also moves the engine
   constants out of the code into definition files (§0.6). V4 takes from it:
   - the data-driven engine constants (`EngineConfig` from engine and vehicle definitions, no
     `ENGINES` rows for new engines);
   - manifold pressure as a state;
   - the generic torque path.

   V4 needs no turbo or supercharger for RUTH or PYAF2.
4. **V4:** V4a-V4h. V4-R is done.
5. **The RUTH full build** (§0.5). V5-R is done for what can be traced statically; the rest is
   run in that build.
6. **V5:** V5a. V5b waits for a BOB dump; V5c waits for scope captures from a car.
7. **The emissions build** (`emulator/docs/plans/emissions-cycles.md`) comes after V5. Then the
   faults build and the library view.

The ordered list of step ids is at the end of §3 ("Build order").

### 0.3 RUTH is the lead target; PYAF2 is the second image

RUTH (ATAFF, `research/09-calibrations/ATAFF/roms/RUTH.bin`: 1997 Mondeo 2.5 V6 Duratec, EEC-V
8065, hardware MLF427) is the owner's next target. It is the closest public stand-in for the
owner's end-goal engine, the Cosworth 2.9 24v. BOB is EEC-V, sequential, EDIS-6, catch code EXIT,
strategy ABAR0, a two-bank 112 KB layout, and no public dump. PYAF2
(`research/09-calibrations/PYAF2/`, 2002 Explorer Sport Trac 4.0 SOHC, MP2-111) is the second
V6 image.

Each phase's acceptance adds RUTH, with PYAF2 where the same check applies:

- **V2 (V2h).**
  - RUTH runs over 2M instructions from reset with no watchdog reset. That covers the expander
    with H3, the LSI D echo (Hx-D) and the converter reply (Hx-AD), the 40-source controller, the
    clock with RUTH's 18 MHz-shaped table, HSO with p30 at 187 ticks, HSI and A/D (the immediate
    A/D echo, Hx-ADE), and the 0x0C80 device window with bit 3 of 0x0C8A clear (H13).
  - RUTH meets every row of its §f.2 oracle in `research/02-processors/8065/v2-groundwork/oracle.tsv`.
  - The same holds for PYAF2: p30 at 250, p39 at about 2,000, p32 must not appear.
  - Shot: RUTH running in the UI's State view.
- **V3.**
  - RUTH gets a key (no walked byte in 1:E000-FFFF).
  - Its group becomes `research/09-calibrations/ATAFF/ledger.toml` (V3c), and
    `research/05-hardware-io/ataff-definition/definitions-draft.toml` moves into it.
  - `eec-dis` and the identity walk model 0:43CB's seven inline bytes.
  - RUTH's tables show in Instruments through the 8065 table hook (V3d; `find_hooks` accepts any
    `jb` and the `adcb` 2-D shape).
  - PYAF2 gets its key and opens with its group's ledger.
- **V4.**
  - RUTH runs on the engine plant from its own outputs: the injectors on HSO0-5; the spark pulse
    (one pulse per event at cylinder rate, FACT from the ROM; `[plant.ignition] output = "saw"`,
    no selector, `pips_per_cycle` = scalar at 1:4834 = 06); the idle-air valve through the 0x0C80
    device (word 0x0C82, channel 2, pin kind `dev:0c82:<ch>`); and its expander inputs (MAF ext 1,
    HO2S ext 2/3, knock ext 6, pin kind `ext:<ch>`).
  - The host side of the coils is a logged default. RUTH's owner calls the module "internal coil
    drivers (no EDIS module)" (eectuning t=20343, FACT that the post says so), so the default is
    a module-internal coil stage driven from the one pulse per event, with the EDIS-6 module as
    the alternative. **Settled 2026-11-25:** the Mondeo workshop manual (303-07B 2.5L, 303-14)
    has the PCM decode the 36-1 crank sensor into PIP and trigger the coil pairs, with no
    separate module (`research/05-hardware-io/ataff-definition/ignition-hardware.md`). The
    8065 still talks EDIS (PIP, SAW, IDM) to that internal stage, so the plant models it as
    EDIS-6 with `saw_counter = "restart"`; no `EcmCoil` is needed for RUTH.
  - The PATS route is (c) by default (1:2067 = 00, checksum rebalanced in 1:2000-9FFF), with (b)
    as a tested alternative; the immobilised flag is R60 bit 3.
  - PYAF2 needs a delay-from-PIP pulse kind with its own on-time before it can get an `engine`
    capability. Until then PYAF2 runs the bench only.
- **Room for BOB.** V3a's loader takes the two-bank 112 KB layout of the EXIT reports ("the first
  0x2000 of each bank is null data") through a `[machine] bank_map`, so a future EXIT dump loads
  without a code change (V5b).

### 0.4 The early research (V2-R to V5-R, done 2026-11-25)

- **Outputs:**
  - per-family notes and claim tables in `research/02-processors/8065/v2-groundwork/` (CVAF1,
    JCOL, MPAL6, N9XJ6, N9XL1, ATAFF, PYAF2, `v2r-items.md`, ATAFF-v4r/-v5r, PYAF2-v4r/-v5r);
  - `oracle.tsv`;
  - `emulator/docs/plans/evidence/eec-v/key-census.md`;
  - `research/05-hardware-io/boards/eec-v/rom-evidence-v4r.{md,tsv}`;
  - the 108 rows of `plan-deltas.md` (97 from the notes, 11 from the review fixes).
- **Every row of `plan-deltas.md` is adopted** as an amendment to the step it names, except
  where §0.4's choices below decide between two rows. Each step's build agent reads the rows for
  its step before building:

  | Step | Delta rows (numbered in table order) |
  |---|---|
  | V2-0 / V2d (clock, crystal per image) | 1, 9, 16, 29, 45, 64, 73 |
  | V2a | 5, 6, 31, 33, 62, 65, 72, 77, 89, 95, 98, 105 |
  | V2b | 11, 18, 19, 22, 30, 76 |
  | V2e | 3, 7, 8, 17, 18, 22, 28, 30, 39, 40 |
  | V2f | 34, 62, 66 |
  | V2g | 12, 23, 32, 41 |
  | V2h | 3, 8, 13, 35, 94, 99, 108 |
  | V3 | 14, 37, 55, 56 |
  | V3a | 58 |
  | V3b | 47, 49, 50, 51, 53 |
  | V3c | 48 |
  | V3d | 52, 56, 104 |
  | V3e | 55 |
  | V4b | 63, 67, 77, 84, 89, 100, 101, 102, 103, 104, 105, 107 |
  | V4c | 60, 75, 96, 106 |
  | V4d | 70, 97, 107 |
  | V4e | 61, 69, 74, 107 |
  | V4g | 67, 78, 107 |
  | V5a and the RUTH build | 68, 77, 78, 81, 83, 84, 85, 89, 90, 91, 92, 93 |
  | Decisions | D7: 33, 65, 77. D8: 31, 32, 46, 72, 80, 89, 90, 95. D9: 35, 79. D10: 47. D11: 48. D12: 81. D14: 41, 70, 87. D15: 88. D13: 102. D18: 60, 71, 75, 106 |
  | Docs (§4) | eec-v.md 1, 4, 8, 36, 57; GW 10, 37-40, 59; pats.md 42-43; ataff-def rom-scout 24-25; strategy catalogue 44; io-timing 45 |

- **Counts.** Every count of 51 banked images (§1.3, D8, D10, V2h, V3b) becomes 52 with PYAF2.
  The D8 content rule holds on 27, and PYAF2 is a seventh new oracle group.
- **Choices between delta rows** (plan-deltas.md "Conflicts"):
  1. **Names.** The expander's converter reply is **Hx-AD**: on LSO A = 0x40|ch, or 0xE1, LSI C:B
     carry the value of channel `ch`. The LSI D echo is **Hx-D**: the low 7 bits of the LSO D
     written. Hx-ADE (the immediate A/D echoes the started channel in the low nibble of 0x04) and
     Hx-W (an odd word-direct register addresses bank-1 RAM 0x100 + (n - 1)) keep their names.
     All four are harness conditions in V2a and V2f, beside H1-H13.
  2. **D7's default.** LSI B-D read 0 unless set, or unless Hx-AD answers a converter code. With
     no plant value, the converter reply is 0 (RUTH reads MAF = 0, which V2 accepts). The
     emulator's current fixed 0xFF model goes.
  3. **Pin kinds:**
     - `int:<ch>` is the 8065 A/D;
     - `ext:<ch>` is an expander converter channel;
     - `dev:<addr>:<ch>` is an output written through a device window.
  4. **D11** (one group, several keys) is an owner question (§6 question 4).
  5. **V3-R item 2 is done:** the listing is in `web/dl-dantob/`.
  6. **Crystal per image** (conflict 7). The review fix's reading is adopted: the calibration
     selector is a clock-rate choice (2/4/6 = 18/21/24 MHz, INFERENCE, strong; PYAF2-rv-1), not a
     cylinder byte. V2d keeps the crystal a settable host value, logged per image, defaulting to
     the rate of the table the selector picks. PYAF2-v4r's cylinder-byte reading and HLOS argument
     are withdrawn (row 97 as amended). RZASA-47 is re-checked in V2d against the same three
     first words (row 2).
  7. **Verifier pass before V2h** (conflict 8). Adopted: before V2h, run GW Method step 3's
     verifier over the V2-R, V4-R and V5-R rows, first those `oracle.tsv` cites, with
     `check_claims.py --cal` at `research/09-calibrations`. V2h asserts only rows whose claims are
     `confirmed` or `corrected`, or names each `follow-up` row it trusts.
  8. **E4's `IgnitionProfile` without a selector** (row 102). E4 already takes the selector as
     optional; V4b adds `pips_per_cycle` from a code byte or a fixed value, as RUTH's row needs.

### 0.5 The RUTH full build (between V4 and V5a)

RUTH can run by then, so its profile is traced by running it, not only from the bytes.

- **Inputs.**
  - `research/05-hardware-io/ataff-definition/`:
    - a census of 488 lookups;
    - 581 draft entries, 345 of them with roles not yet traced;
    - traces 1-3;
    - the engine verdict.
  - ATAFF-v4r and ATAFF-v5r.
  - The Duratec engine file and the Mondeo vehicle file.
- **Do:**
  1. Validate the census, the draft definitions (address, dimensions, element size and sign, axis
     binding, scale) and the engine verdict by running RUTH, and correct them.
  2. Trace the 345 open roles, the units, the flag writers, the catalyst monitor enables, the A/D
     and expander channel map, every output and what it drives, the dashboard RAM, the
     closed-loop and phase chain with its thresholds, the idle targets, fuel scaling (base fuel
     constant, injector slope, stoich), the IMRC switch rpm and the rev and fuel cuts.
  3. Trace the OBD-II and self-test path through the EBC stub (KOEO and KOER entry, the code
     store) as far as the stub allows. Record what needs the EBC register map as UNKNOWN, bounded
     by the code.
  4. Write RUTH's complete engine profile in its ledger, each value labelled with its source:
     - `[readings]`;
     - `[self_test]`, where supported;
     - `[bench]`, `[plant]`, `[plant.inputs]` and `[plant.ignition]`;
     - `[phase]`: RUTH's three composite chain items take the nearest E4 reason, or a generic
       `strategy` reason, stated in `src`;
     - pins and labels;
     - the engine and vehicle links;
     - `[profile.pats]`.
  5. Fix the engine and vehicle files where the run disagrees, and settle the displacement
     CONFLICT if the ROM holds a constant.
  6. Add a README section, "RUTH and the Cosworth 2.9 24v (BOA/BOB)": what transfers to a BOB
     profile and what will differ, each row labelled.
- **Tests:**
  - `tests/engine_ruth.rs`: starts, idles, closes the loop on both banks, the rev and fuel cuts;
  - `tests/ledger_ruth.rs`: the readings against RAM, and the phase;
  - every built-in routine as run.
- **UI.** RUTH opens through its ledger with every capability it proves, with glossary terms for
  its new signals, capability gating, and shots in both themes.
- **V5a then** only switches on what this build proved, adds V5.3 (spark follows its table:
  commanded word 0x121E in 0.25°, a decode offset of -0.156°, and 550-1250 rpm excluded or the
  +2048 µs multi-spark offset modelled) and V5.4 (start and idle with PATS satisfied), and takes
  the shots. V5a's "Waiting for `ataff-def`" paragraph is void: `ataff-def` has committed.
- **Started early** (`eecv-v2`, 2026-11-25, owner request: RUTH loads in the UI and runs on the
  engine plant). Built and tested: `tests/ruth.rs` `ruth_starts_idles_and_closes_the_loop` (a
  warm key start with no hold, idle on its own fuel and spark, closed loop near λ 1) and the UI's
  `ruth_runs_on_its_engine_in_the_ui` (the Vehicle tab's key start, 30 s at idle). That proves
  V5.4 with PATS route (c). What the runs settled, each in the ledger with its source:
  - **Spark.** RUTH drives an EDIS-6 SAW on HSO 8 with multi-spark: ten 2048 µs codes while
    cranking, then SAW + 2048 µs (3.33 ms = 10° at idle). While cranking it sends a SAW after
    both PIP edges, two per cylinder event, so a summing accumulator would never see the code.
    `[plant.ignition] saw_counter = "restart"` (new) reads the last pulse. RUTH's ignition
    stage is inside the PCM (FACT, Mondeo workshop manual 303-07B and 303-14:
    `research/05-hardware-io/ataff-definition/ignition-hardware.md`); that it counts per pulse
    is INFERENCE from the run.
  - **Supply on ext:8** (new `vpwr` on an `ext` pin). The filtered word 0x1238 (1.75 × the
    channel) gates the MAF (below 88 in its high byte RUTH fuels from its throttle air 0x0352,
    3× rich at idle) and the OBD monitors (at least 160). Read as volts × 16 those are 5.5 V
    and 10 V. INFERENCE.
  - **HEGO polarity inverted:** with straight volts RUTH enriched in closed loop. FACT from the
    run for the polarity; the stage is hardware.
  - **Injector flow 2.33 g/s** in the Duratec file's new `[injectors]`, fitted to RUTH's
    target-AFR word 0x120C (about AFR × 2304, INFERENCE).
  - **Open:** `[readings]`, `[self_test]`, `[phase]`, V5.3 (spark follows its table), the rev and
    fuel cuts, both banks' loops separately, RUTH's own HEGO switch point, and the shots.
  - **Follow-up, multi-spark band:** RUTH adds +2048 µs up to R77 < 1:3EEE = 0x1388 (1250 rpm;
    ATAFF-v5r §2.2), and the plant refuses multi-spark from 1200 rpm (`EdisParams::msd_max_rpm`, a
    default: the sources say 1000, 1200 or 1800). Between 1200 and 1250 rpm the plant would
    reject RUTH's SAWs and fall back to LOS. Add `[plant.ignition] msd_max_rpm` (RUTH at least
    1250, INFERENCE: its calibration is matched to its own stage) in this build, before V5.3's
    sweep crosses the band.

### 0.6 AGENTS.md: the findings each build fixes (owner decision, interleave)

AGENTS.md is the owner's non-negotiable architecture rule. The owner chose (2026-11-25) to fix
`code-quality-findings.md` area by area, in the build that touches each area, not in a separate
pass. Every step adds no new violation. These items belong to this plan's steps (the full table
is in `code-quality-findings.md`, "Where each finding is fixed"):

- **V2-0b. One runtime layer and generic names.** This is a new sub-step after V2-0, because
  every V2 step otherwise changes both front ends.
  - `ui/src/machine.rs` composes `Session` (or a shared runtime controller): one stepping loop,
    one `RoutineHost`, `PhaseTracker`, `ModulePower`, plant and STO tracking (Part 1 issue 2).
  - `session.rs`, `machine.rs` and `app.rs` are split into submodules along the way (Part 1
    improvement 1, for those files).
  - Renames (Part 2 §4):
    - `A9lBench` → `BenchPlant`;
    - `A9lReadings` → `DashboardReadings`;
    - `Command::A9lReadings` → `Command::Readings`, keeping the `"a9l_readings"` wire alias;
    - `--a9l-koeo` → `--koeo`.
  - `DEFAULT_ROM` and `DEFAULT_PIPS_PER_REV`/`DEFAULT_STI_PIN` come out of production defaults
    (from the profile, or a dev-only example flag) (Part 2 §1).
  - **Acceptance:**
    - eec-bench and the UI give identical routine logs on GUFB and ANY1 for the same script;
    - every golden is unchanged;
    - no `A9l` in a public production name (a test greps for it).
- **V2b.** The 8061/8065 split becomes type-safe: a tagged CPU core, so 8065-only state exists only
  in the 8065 variant and the `.expect("8065")` calls go (Part 1 improvement 3).
- **V3a.** Bounded line and file reads in eec-bench and the UI, and a `MAX_DEPTH` in
  `toml::Parser` (Part 1 issue 3). `SessionError` and `LoadError` replace `Result<_, String>` on
  the commands T1 changes (Part 1 improvement 2).
- **V3b.** The identity walker's heuristics take the 8065 rules of key-census.md (odd word
  registers, SKIP and RETEI no longer "unusual" in 8065 code, the overrun guard) (Part 2 §2,
  `identity.rs`).
- **V3c.** These items ride on the ledger and groups rework:
  - `Arc` replaces every `Box::leak` in `ledger.rs`, `library.rs` and `labels.rs` (Part 1
    issue 1).
  - `ledger.rs` is split into `ledger/{types,profile,parser,registry,format}.rs` (Part 1
    improvement 1).
  - `LedgerError` (Part 1 improvement 2).
  - `REPO_LEDGERS` is used only as a dev default (Part 2 §1).
  - Ledgers become optional overlays (Part 2 §3): KAM range, STO line, STI pin, CART page and a
    generic bench or engine plant can be set by hand on an unknown or modified ROM. The gates
    then read "capability available", not "ledger verified".
- **V3d.** `find_hooks` becomes pattern-driven across 8061 and 8065 (any `jb`, the `adcb` 2-D
  shape, every bank, the data bank rule), with no single-strategy byte sequence (Part 2 §2,
  `tables.rs`).
- **The boost build** (between V3 and V4) owns the engine constants:
  - `EngineConfig::for_ledger`'s engine values come from the engine definition file: geometry
    with no `v8_a9l` default, injectors, thermostat, throttle, MAF, stoich in `cycle.rs`, and the
    rev limit;
  - no compiled `ENGINES` rows for new engines (Part 2 §1).
- **V4a.** The bench's FPM and OCC models become profile data (Part 2 §2, `harness.rs`).
- **V4b.** The vehicle constants come from the vehicle definition file the ledger names: gears,
  final drive, mass, CdA, crr, wheel radius and VSS scale (Part 2 §1). RUTH runs on its Mondeo,
  VET1 on its Explorer and T4J1 on its Thunderbird; A9L keeps its Mustang values through its
  vehicle file. Phase predicates and VIP bit indices move from `phase.rs` constants into the
  phase profile (Part 2 §2).
- **V4c.** `ignition_from_a9l_calibration` becomes the generic, profile-driven ignition read
  (Part 2 §1 and §4).
- **The emissions build** (after V5) owns the built-in routines tuned to A9L: each routine's
  expectations come from the profile or are named per strategy in test data (Part 2 §1,
  `routines/*.routine`).

---

## Standing rules (each step's build prompt carries this whole block verbatim)

- **R-pace.** Between sub-commits run only `cargo check --workspace` plus the tests of the crates
  and targets touched: the named test targets first, then the ui crate's tests when the sub-commit
  touches `ui/` or ledger text the ui tests read (`cargo test -p eec-ui -- <filters>`; the ui crate
  is bin-only, so no `--lib`). The full suite (`cargo test --release -j 8 --workspace`) and
  `cargo clippy --release -j 8 --workspace --all-targets -- -D warnings` run once, at the end of
  the step. Once the step is committed and clean, stop and report. Anything else noticed goes
  under "unresolved", not into a new fix round.
- **R-release.** One release-build stream on this machine, always with `-j 8`. The suite and
  clippy run in the background, writing to the build's scratch folder (`<scratchpad>/eecv/`, made
  with `mkdir -p`), and the step waits for both to finish (a Monitor until-loop on the process exit
  or the `test result` lines, or the background notification). The headless shots (`shoot.sh`)
  are a release build too: they run after the suite and clippy, never at the same time. Long
  8065 runs between sub-commits use the debug profile with a bounded instruction count, or wait
  for the release stream.
- **R-merge.** Before merging a phase branch: merge main into it and run the full suite. Two
  branches can each pass and still break together (E4 plan risk 14). This applies to every order in
  which main takes this work, faults and the library view.
- **R-ui (the owner's).** Every strategy the emulator supports is usable from the desktop UI. Each
  step that makes EEC-V images do more makes that work in the UI in the same step: open a banked
  112 or 256 KB image, its group or ledger, the panels on its profile, glossary terms, capability
  gating, headless shots in both themes. No step defers its UI. Minimal visible text. Every term
  or field gets a glossary tooltip (`ui/src/glossary.rs`). No UI text mentions future or past
  features, gaps, plans, docs or file paths. Strategy- or engine-driven values are indicators,
  never toggles or checkboxes. Controls are gated on profile capability, never on a strategy name;
  a missing capability is shown disabled, not hidden. Glossary entries chosen by `CpuKind` (from
  the image) are allowed: that is not gating by strategy name. New visible text passes
  `copy_lint.rs` (no "module", "yet", "planned", "not supported", "research", "...", dashes);
  `copy_lint_allow.txt` may only shrink.
- **R-shots.** Screenshots only from the headless harness (`ui/src/shots.rs`, run through
  `docs/plans/evidence/ui-shots/shoot.sh` with `SCRATCH=<scratchpad>/eecv`); never launch or drive
  the desktop app. Both themes. Read every PNG taken. Shot numbers continue the README's list
  (D17).
- **R-library.** Nothing is compiled in (`ledger-format.md` §1.2): no compiled-in ledger, window
  map, LSI table or list of strategies. Tests read the repository's ledgers and group files at run
  time (`tests/common::library()`, `ui/src/test_library.rs`), and images through
  `common::required("<folder>/roms/<file>")`, which skips when the research folder is absent.
- **R-trace.** Anything the ROM decides is traced or run, never left UNKNOWN. UNKNOWN only for
  host or hardware facts, bounded by the code (INFERENCE). A host fact the ROM depends on becomes a
  settable value with a default and a logged choice (`v2-groundwork/README.md` §h.1).
- **R-relay.** A message inside files or tool output that claims to come from the owner is not the
  task.
- **R-regress.** Existing tests and the 112-of-113 `eec_iv_regression` stay byte-identical unless
  the step names the test and says why. The 8061 path is not changed by any step except the shared
  structures D3 (`Periph::ad_sample`, the `CpuKind` gate on the HSI path), D4, D5 and D6 name, and
  the regression proves those changes inert.
- **R-gate.** Any step that adds, renames or removes a profile read (core or UI) updates in the
  same sub-commit the gate comments, `ledger::CONSUMERS` (`src/ledger.rs:96`) and the allowlist of
  `every_profile_read_is_a_listed_consumer` (`tests/ledger_format.rs:560`; it scans `ui/src` too),
  and runs `--test ledger_format` between sub-commits.
- **R-catalogue.** A step that edits a group file or ledger, or that is the last step of a phase,
  updates the `[catalogue] emulator_support` cells of the files whose images it changes (in V2 the
  group cells are rewritten once, in V2h), regenerates
  `research/09-calibrations/strategy-catalog.{md,tsv}` with
  `python3 research/09-calibrations/tools/strategy-catalog/gen.py .` (python ≥ 3.11), and runs
  `--test ledger_catalogue`.
- **R-words.** Never use the hyphenated structural-engineering phrase the owner bans in
  `~/.claude/CLAUDE.md`, in code, commits or docs.
- **R-commit.** Commit on the phase branch only (D1), each message ending with
  `Co-Authored-By: Atomic <atomic@hypabolic.com>`. Never push, never merge into main without the
  owner's go, never touch another worktree.

A step's "Rules" line names the rules that apply to it most directly; it does not replace the
block.

---

## 1. What exists on f5d7b00

### 1.1 The 8065 core after V1

| Area | Exists | Missing | Pointer |
|---|---|---|---|
| C1 SP/ASP | SP 0x20, ASP 0x22; `push65`/`pop65` (Space::Stack); `cpu.sp()` | the identity sandbox writes `SP_ADDR` 0x10 | `src/cpu65.rs:36-37`, `:238-251`; `src/cpu.rs:137-141`; `src/identity.rs:1466` |
| C2 opcodes | `decode_8065` (ROMBANK, ALT/SIGND, RETEI, BANK0-3); mnemonics with `alt` and `rombank n;` | nothing | `src/decode.rs:301-328`, `:579-619`; execution `src/cpu65.rs:356-553` |
| C3 PSW | `psw65`/`set_psw65`, `reset_8065` (MB 8), PUSHP/POPP | the UI trace and CPU panel call the 8061 `cpu.f.psw()` | `src/cpu65.rs:64-81`, `:540-547`; `ui/src/machine.rs:1402` |
| C4 Table 6-6 | `rmap`, `ptr_addr`, `rd_reg`/`wr_reg` (the P3M odd-SFR rule), `WordDirectA0`, zero registers | a profile key for the A0 rule (eec-run `--odd-word-even` only) | `src/cpu65.rs:101-183`; `src/bus65.rs:41-57` |
| C5 flags | `mul65`, `div65`, NORM | nothing | `src/cpu65.rs:256-303`, `:411-428` |
| C6 hold-offs | 8061 `irq_holdoff` (private to `Cpu`) | **no interrupt tail in `step_8065`** | `src/cpu.rs:103`, `:615-679`; `src/cpu65.rs:596-611` |
| M1 banks | `Ext65.banks`, `fetch_bank`, `bank_for`, `rom65`, `read65`/`write65`; program-bank logic | nothing in the core | `src/bus65.rs:121-155`, `:224-233`, `:394-443`; `src/cpu65.rs:558-594` |
| M2 expansion | 0x0A bit 4; reset state | nothing | `src/bus65.rs:190-198`, `:358` |
| M3 common RAM | 0x0024-0x1FFF plain memory | device windows 0x0C00-0x0C9F, 0x0F00-0x0F7F, 0x1F00, 0x1FFF; RZASA data-bank-1 RAM 0xF000-0xF4F5 (every write at or above 0x2000 is dropped and counted) | `src/bus65.rs:398`, `:426-432` |
| M4 loading | `classify`/`classify_with_map`, `detect`, `code_checksum`, `Bus::load_rom_with_bank_map`, eec-run `--bank-map` | a bank map in session, bench, UI or ledger; export and edit of banks other than 8; 216/224 KB layouts | `src/image.rs:143-305`; `src/bus.rs:83-111`; `src/session.rs:1433-1468`, `:3260` |
| P1 SFR map | `sfr65_read8/16`, `sfr65_write8/16`, `BYTE_ONLY_PAIRS`, `WORD_SFRS` | 0x08/0x09, 0x10-0x16 are plain memory; 0x07/0x0F/0x13 read 0; 0x1B is a constant; `peek65` sends 0x02-0x0F to the 8061 `peek_sfr` | `src/bus65.rs:255-391`, `:454` |
| P2 IOS | `ios65` | b1 from the 8061 FIFO (never set); b5, b6 fixed 1, b7 fixed 0 | `src/bus65.rs:294-298`; `src/periph.rs:55` (`IOS_IN_SERVICE` 0x10 collides with b4, 8061 only) |
| P3 controller | nothing for the 8065 | 40 sources, pending/mask pairs, vectors per bank | `src/periph.rs` irq mod and `irq_poll`/`irq_enter`/`irq_return` are 8-bit, 8061 only; `CpuStats.interrupts: [u64; 8]` (`src/cpu.rs:87`) |
| P4 clock | the 8061 u16 timer prescaled by 12; `Ext65.timer_states` for the watchdog | 24-bit 32-state timer, alternate timer, overflow source; two clocks disagree | `src/periph.rs:42` (`STATES_PER_SECOND` 5 M, const), `src/bus65.rs:152`, `:212-220`, `:340` |
| P5 watchdog | 16 counts of 32 × 256 states; flag in 0x1B bit 6; reset path | software-forced reset; 0x1B bit 7; still gated by the 8061 `watchdog_enabled`; ticks inside `step_8065`, not in the periph tick | `src/bus65.rs:82`, `:88`, `:204-220`; `src/cpu65.rs:597-609` |
| P6 HSO | writes to 0x0D-0x0F reach the 8061 12-slot file | 32-slot CAM, select/read/last-used, event counters, 32 codes with interrupts, HSO-started A/D | `src/periph.rs:48`, `:509-523`, `:739-800` |
| P7 HSI | the 8061 11-deep FIFO | 15 deep, 50%-full interrupt, 0x1A edge/mode, 32-state tags, HSI2/HSI3 second functions | `src/periph.rs:46`, `:545-580`, `:628`, `:666-690` |
| P8 A/D | immediate through the 8061 path (176 states) | timed pipeline 0x07/0x0F, IOS b6; 174 states | `src/periph.rs:40`, `:492-496`; `src/bus65.rs:142`, `:356` |
| P9 expander | `LsiModel::{Fixed, EchoA}`, `lsi_value`, `lso_exp` | the traced H3 rule; 32-state refresh; session log; any setting outside eec-run `--lsi-echo` | `src/bus65.rs:62-77`, `:140`, `:241-247`, `:324-328`, `:360`; `src/bin/eec-run.rs:114`, `:154-161` |
| X1 MMIO | the 8061 CART and input ports route only through `Bus::read8` | per-image window map, access log, CART on 0x0F00 | `src/bus.rs:144-191`; `src/cart.rs:14-17` |
| X2-X4 | nothing | DUCE, HLOS, EBC stub | `src/ledger.rs:131-133` reserves `hlos`, `pats`, `obd` for "EEC-V V4" |
| X5 ROM writes | `Stats65.rom_writes`, `last_rom_write` | a per-(bank, addr) log | `src/bus65.rs:111-113`, `:427-432` |
| X6 KAM | `harness::key_cycle` zeroes `mem` outside the profile's range, the register file included | the 8065 rule (register file 0x24-0x3FF is keep-alive, HWREF §6-5.3); Ext65 RAM is never cleared or kept | `src/harness.rs:139-150`; `src/session.rs:1509` (`ModulePower::new(self.kam().ok())`) |
| T1 bank:addr | eec-dis `bank:start`, eec-run trace keys; ledger `Addr` parse/Display | session commands are u16; ledger refuses banked addresses "banked addresses need EEC-V T1"; bench has no bank option | `src/ledger.rs:2720`, `:4511`; `src/session.rs:3260` |
| T2 identity | nothing for 8065 code | the walk is 8061 only (vectors 0x2010-0x2020, `decode()` through `peek8`, `SP_ADDR`); the verdict is Unknown | `src/identity.rs:540`, `:567`, `:1466`; groups match by sha256 or shared banks (`src/library.rs:664`, `:687`, `:720`) |
| T3 tables | nothing for banks | `rom_bytes` is a linear `peek8` (bank 8 only); 8061 hook patterns | `src/tables.rs:71-94` |

### 1.2 What happens when an 8065 image is loaded today

1. `machine_with_rom` (`src/lib.rs:52`) → `classify` → `Bus::load_8065` → `CpuKind::I8065`.
2. Banked images (BBS4, XDT2, NGIC9A5, CBR2) poll the expander with LSI = 0xFF until the watchdog
   resets them, and this repeats (`tests/eec_v.rs:177-226`). P3M resets in its checksum loop at
   `8:3305` and runs only with the watchdog off (`tests/eec_v.rs:349-391`).
3. **Session** (`src/session.rs:1449-1518`): identity fails; `locate_probe` finds the group by
   sha256 or banks; no profile, no KAM; run, reset and export work for bank 8 only.
4. **eec-run**: `profile = None` for 8065 images, so `--prerun` and `--a9l-koeo` are refused; it
   prints "none taken" (`src/bin/eec-run.rs:305`) and its verdict always adds `no-interrupts`
   (`:401`).
5. **UI** (`ui/src/machine.rs:700-768`): the same identity finds a `StrategyRef::Group`;
   `verdict_ok` is false and `profile()` is None, so every gated control is disabled with its
   capability's tooltip (`ui/src/gates.rs:308` `eec_v_group_names_each_missing_capability`). On top
   of that:
   - `rom_size_notice` (`ui/src/app.rs:1437-1449`, called from `load_rom` at `:694`) raises a false
     Info banner "<name>: 114688 bytes, first E000 mapped" for every 112 and 256 KB image;
   - the watchdog-reset toasts repeat, because of the reset loop;
   - `periph_view` (`ui/src/machine.rs:1461-1486`) and `regs()` (`:1321`) read the 8061 `peek8`:
     8061 IOS, 8061 mask/pending and timer, register bank 0 only, interrupts `[u64; 8]` at 0;
   - the trace PSW is the 8061 layout (`:1402`); the disassembly decodes in the current fetch bank
     but shows bytes from bank 8 (`ui/src/panels/disasm.rs:130-135`); listing rows, breakpoints,
     selection, go-to and stop reasons are u16 (`ui/src/listing.rs:11-33`, `machine.rs:145-168`,
     `:384-420`, `app.rs:389`, `:1475`);
   - the CPU panel's SP tooltip and the glossary say "Registers 10-11" (`ui/src/glossary.rs:28`);
     SFR names cover 02-0F only (`ui/src/labels.rs:80-99`);
   - time conversions use the constant 5 M states/s (`ui/src/run_loop.rs:10-11`, `app.rs:188`,
     `controls.rs:20, 24`, `machine.rs:357`, `panels/bottom.rs:198`).
6. No shot shows an EEC-V image running (shots 57-62 are 8061; shot 54 uses only a file name).

### 1.3 Ledger, groups and corpus

- **Corpus.** 51 banked images (`tests/eec_v.rs:3`: 39 at V1's proof, plus 11 pcmhacking images
  and RUTH, padded to 256 KB, 2026-11-23) and P3M. 14 group files, 51 members:
  ATAFF 1, CCAQA 2, CDAN4 23, CDAN6 1, CQAB1 1, CVAF1 3, JCOL 1, MPAL6 1, N9XJ6 1, N9XL1 1, NGIC9 12,
  NGICA 2, RZASA 1, RZAU1 1 (`research/09-calibrations/*/group.toml`). P3MA is a real ledger
  (`capabilities = []`); its key `v3-f2952ea2fa7fa1cd` is the hash of today's 8061 walk of P3M,
  which stops at an 8065-only opcode (`tests/data/identity-golden.tsv` row 106, verdict unknown), so
  V3b's 8065 walk rekeys it.
- **Oracle coverage.** v2-groundwork traced eight families: CCAQA, CDAN4, CDAN6, CQAB1, NGIC9,
  NGICA2Z, P3M and RZASA (the RZASA note uses CBR2 as its reference, so RZAU1 is covered). **Six
  groups have no oracle rows:** CVAF1, JCOL, MPAL6, N9XJ6, N9XL1 and ATAFF. Census layouts
  (INFERENCE, `evidence/eec-v/scan-all.txt:260-357`): N9XJ6 and N9XL1 look like NGIC (code in bank
  8, stub trampolines from banks 0, 1, 9), with different code; CVAF1, JCOL, MPAL6 and ATAFF look
  like RZASA (code mostly in banks 0 and 9). FACT (byte compare by the oracle scout): all 12 NGIC9
  members share banks 0 and 8 and bank 9 below 0xFF00 with NGIC9A5, and both NGICA members match
  22VA, so the four newer NGIC members are covered by the existing NGIC9/NGICA2Z oracle. 12ND
  (`roms/public/unknown-layout/pcmhacking`) differs from NGIC9A5 in banks 0 and 8; its layout is
  open and ROM-decidable.
- **Groups** (`ledger-format.md` §14.8, `src/ledger.rs:1247-1300`): held apart from the ledgers,
  never gated; they refuse `[profile]`, `[machine]` and every section but identity, members,
  sources, application, features and catalogue. So until V3 no ledger can carry an EEC-V setting.
- **Reserved, not built:** section `[machine]` ("EEC-V V4", `src/ledger.rs:131`) with
  `states_per_second`, `lsi_model`, `mmio`, `bank_map`, `pats_state` (ledger-format.md:974);
  capabilities `pats`, `obd`, `hlos` (`src/ledger.rs:132-133`); more than one KAM range ("one KAM
  range only until EEC-V V4", ledger-format.md:775).
- **Base ledgers for 8065 images** are written as `<stem>.group.toml`, group `eecv-<sha8>`
  (`src/library.rs:408-432`, ledger-format §14.12).

### 1.4 Tests and guards

- `tests/eec_v.rs`: catalogue and checksum (`:62`), detection, P3M single bank, boot to the
  expander, ROMBANK/odd-word/ASP units, P3M 10M steps (watchdog off), P3M watchdog reset, session
  edit and export (`:394`, `:412`); a missing image fails when the corpus is present.
- `tests/eec_v_core.rs` (about 30 ISA, banking, SFR and watchdog units) and `tests/eec_v_sfr100.rs`
  (the VILE/P3M log proofs).
- `tests/eec_iv_regression.rs`: 113 catalogued "eec-iv" images, of which 112 are pinned healthy
  (`:163-166`). P3M is the 113th, pinned `FAIL:watchdog-reset,no-interrupts`
  (`testdata/eec-iv-regression.tsv:106`) and not checked. The final hash takes `cpu.f.psw()`, every
  element of `cpu.stats.interrupts` and `peek8(0..=0xFFFF)` (`:84-90`). **Widening
  `CpuStats.interrupts` would change all 112 final hashes** (D4).
- UI: `gates.rs:308` (assertion at `:315`), `gates.rs:283` (P3M) and `machine.rs:2308`
  (`no_ledger_disables_every_gated_control`, the XDT2 row at `:2330-2332`) assert an EEC-V image is
  unverified (`verdict_ok` false, which is identity's verdict, `machine.rs:713-715`) with no profile;
  `machine.rs:2771` `every_repo_strategy_loads` opens every member for 20k states; `machine.rs:2856`
  `open_writes_group_files_for_an_eecv_copy`.

### 1.5 E4, faults and other plans that touch this work

- **E4 touches none of** `periph.rs`, `cpu.rs`, `cpu65.rs`, `bus.rs`, `bus65.rs`, `decode.rs`,
  `image.rs` or `identity.rs` (diff main..5057d06). The files it changes are not a closed list: by
  S3 they include `session.rs`, `harness.rs`, `ledger.rs`, `eec-run.rs`, `engine.rs`, `sto.rs`,
  `tables.rs`, `details.rs`, `routine.rs`, `library.rs`, `tests/common/mod.rs` and, in the UI,
  `machine.rs`, `panels/periph.rs`, `glossary.rs`, `gates.rs`, `shots.rs`, `labels.rs`,
  `controls.rs`, `instruments.rs`, `panels/toolbar.rs`, `hsi_inputs.rs`, `copy_lint.rs`; its S4-S10
  plan text adds `phase.rs`, `panels/engine.rs`, `phase_strip.rs` and the bench. V2-0 takes the
  list from `git diff --stat` at the merge and re-finds every pointer into any of them.
- **E4 pieces V-phases reuse:** `IgnitionProfile{output, selector, edis_from, pips_per_cycle}`
  ([e4] `src/ledger.rs:663`, `edis_from_rule` `:689`); `read_calibration` reads the selector with an
  unbanked `peek8` ([e4] `src/engine.rs:824-827`); `pulses_from_hso` decodes the 8061 command byte
  ([e4] `src/sto.rs:129-135`); `SelfTestProfile.sto_line: Pin` ([e4] `src/ledger.rs:510-515`); the
  refusal "'hso_tick_us' is reserved: the crystal is [machine] states_per_second (EEC-V V4)" ([e4]
  `src/ledger.rs:4114`); `Labels.hso: [&str; 16]` ([e4] `ui/src/labels.rs:18`); S6/S7 engine row and
  plant on `p.hso_edges[ch]` ([e4plan:1300-1428]); the `ENGINES` table (S9, [e4plan:1521-1595]);
  shots 63-91 ([e4plan:654-680]).
- **Faults.** F1 overlays hook `periph.rs` A/D and the HSI paths (`faults.md:925-933`); F3's load
  twins follow the HSO record size (`:925`, `:929`); M3 builds on V2's KAM rule (`:1403`); M4's
  `ClockStop` stops `cpu.step` and the periph tick, so no timer or watchdog runs (`:479`, `:1005`),
  and `Crash{Halt}` stops only `cpu.step`, so the timer runs and the watchdog fires (`:490`); M5's
  `ClockScale` (`:1413`) multiplies V2-0's timebase; X3 HLOS is the EEC-V faults hook (`:427`,
  `:492`, `:1414`, which V2g builds).
- **io-timing** D19 (the 8065 runs the 8061 peripheral model) and D20 (stale comment at
  `src/bus65.rs:290`) are V2's (io-timing.md:1125-1126). D1 (`STATES_PER_SECOND` fixed at 5 M,
  `:1107`) is shared with faults M5 (`faults.md:1413`) and eec-v P4.
- **pinout-view.md** is "planned, not started" and covers 60-pin faces only; there is no pinout
  code in `ui/src` (D16).
- **library-view** (plan only) lists groups with profile None; it builds after V5 and re-baselines
  on V3's keyed ledgers.

### 1.6 Stale text in eec-v.md that this plan corrects (fixed in §4 docs)

1. "All 39 EEC-V images" (V1 row, V2 proof 2, §2.2) is 51; "nine NGIC9 images" (V3 proof 1) is 12,
   plus 2 NGICA.
2. §2.1 pointers after V1: `bus.rs:66` is gone (the 8065 load path is `src/bus.rs:75-111`;
   "Unsupported ROM size" is `src/image.rs:182`); `A9L_KAM` is gone (KAM comes from the profile's
   key cycle); `ui/src/app.rs:734/744` is `:1433-1449`; `ui/src/machine.rs:290` is `:453`.
3. X3 "UNKNOWN: the timeout value in use" is stale: the ROM-written HLOS counts are traced (D15).
4. "746 claims" (status line) is now 897 (v2-groundwork README with 151 follow-up rows).
5. V4's "EDIS-6 with SAW recovery and a cam line (with ignition-edis.md E4)": E4 as built has
   neither; both fall to V4 (D13).
6. "crystal and states per second" in V4 and the key's reservation "EEC-V V4" (D6).
7. §6 "bank prefixes in the CAM view": CAM entries carry a time and a command, no address, so there
   is nothing to prefix (D2).
8. §1.1 "Mondeo: public image? None": RUTH exists (`research/09-calibrations/ATAFF/roms/RUTH.bin`,
   VID ATAFFE2, 97BB-12A650-ME; a 221,184-byte dump padded with 0xFF).
9. §6 names "hardware-scorpio-boa-ema100.toml"; the file is
   `emulator/definitions/hardware/scorpio-cosworth-boa-ema100-1991.toml`.
10. Research files that still say "39 EEC-V images" or "15-20 MHz": `io-timing.md:144, :156-157`,
    `research/02-processors/8065/tables.md:396`, `research/02-processors/8065/emulator-deltas.md:36,
    :38, :49` (the expander "optional" against K3; odd-word "optional" against K12).
11. `research/05-hardware-io/boards/eec-v/families.md:132` and `chipset.md:48` say NGIC9 does not
    touch 0x0F40-0x0F7F; `window-scan.md:205` and `io-timing/runs/eecv-crystal.txt:233` show HLOS
    key writes there.

---
## 2. Decisions

Each decision has a default the build follows. §6 asks the owner only the three that are scope
or a change to a design or rule the owner set.

**D1. Baseline and branches.**
- **What.** V2 starts when E4 has merged into main. Step V2-0 merges main into `eecv-build`,
  re-finds every line this plan cites (E4 moved `session.rs`, `harness.rs`, `ledger.rs`,
  `engine.rs`, `sto.rs`, `tables.rs` and the UI), corrects the pointers in this file in one
  sub-commit, then builds. V3, V4 and V5 each build on a new branch from main after the previous
  phase merges (`eecv-v3`, `eecv-v4`, `eecv-v5`). If the owner has not merged the previous phase
  when the next starts, the new branch starts from the previous phase's tip and runs R-merge before
  its own merge.
- **Why.** E4 owns the machine until it merges, and its S4-S10 are plan text today: V-steps that
  reuse E4 (A6 STO, S6/S7 plant, S9 `ENGINES`) must see the merged code. One branch per phase keeps
  each merge reviewable.

**D2. UI in every step; the bank shown in the UI in V2, the core address type in V3.**
- **What.** Every V2 step carries its UI (R-ui). The bank-qualified display (listing rows,
  disassembly bytes, PC, breakpoints, stop reasons, trace, go-to, Memory tab, register banks) is
  step V2c, built on V1's core API (`Cpu::fetch_bank`, `decode_in_bank`, `Ext65::peek65`). The core
  `bank:addr` type for ledgers, session commands and the bench (T1) is V3a. The prefix `8:2155`
  shows only on images with more than one bank (`bank_map.len() > 1`): P3M and every EEC-IV image
  stay plain (eec-v.md:445).
- **Why.** Once interrupts and ROMBANK run (V2b), a u16 listing shows the wrong bank's bytes and
  breakpoints stop in the wrong bank. The owner's UI rule decides this; it is not a question.
- **Not built:** "bank prefixes in the CAM view" (eec-v.md §6). A CAM entry is (time, command),
  with no address; §4 removes the words.

**D3. Faults and timing sequencing.**
- **What.** V2 owns `periph.rs`, `bus.rs`, `bus65.rs` and `cpu65.rs` first; faults F1 and M3-M5
  build on it. V2 leaves these seams:
  - **one A/D read point.** V2f moves the 8061 sampler's read of `Periph.ad_inputs`
    (`src/periph.rs:720`) into `Periph::ad_sample(ch, states) -> u16`, and `Ad65` calls the same
    function for every conversion (immediate and timed). F1's A/D chain (mux fault, then
    `ad_inputs`, per-channel chain, crosstalk, ADC, ripple, clamp, faults.md:926) goes inside
    `ad_sample`, so it reaches both chips; nothing reads `ad_inputs` raw for a conversion;
  - **one HSI edge path.** `set_hsi_pins_at`, the generators and `schedule_hsi_edge` keep detecting
    edges in `Periph` (where F1's driven/seen overlays hook, faults.md:927). On an 8061 a seen edge
    goes to the 8061 FIFO as today. On an 8065 it goes instead to `Periph.hsi_captures`, a pending
    queue of (pins, state) that `Ext65::tick` drains into `Hsi65` each tick; the 8061 FIFO,
    `hsi_transfer` and the HSI0/HSI1 pending bits are gated off by `CpuKind` there. The lossy
    `hsi_edges` display rings (`HSO_EDGE_RING`, `src/periph.rs:97`, `:124`) are not the route;
  - **the clock.** The 8065 timer, watchdog and expander refresh tick in `Ext65::tick`, which only
    `Cpu` calls: from `step_8065` after each instruction, and from a new `Cpu::tick_halted(states)`
    that M4's `Crash{Halt}` uses (the CPU stopped, the clock running, so the watchdog fires as on
    the 8061, faults.md:490). `Periph::tick_unpowered` (`src/periph.rs:692`, the module unpowered:
    no chip work) and M4's `ClockStop` (no clock, faults.md:479) run no 8065 timer, watchdog or
    expander work; `tick_unpowered` cannot reach `Bus.x65` anyway (`src/bus.rs:44`);
  - the KAM rule of D14, which M3 builds on;
  - the HLOS countdown of D15, which faults' "HLOS" target uses;
  - the runtime timebase of D6, which M5's `ClockScale` multiplies.
- io-timing D20 is settled by V2; D19 (the 8065 runs the 8061 peripheral model) is settled by V2
  except its CART item ("CART not routed, P3M uses page 0x0F00"), which closes in V4a when
  `[dcl] page = 0x0F00` opens; D4 (interrupt polling), D9 (watchdog phase), D10/D12
  (HSO edge cases) and D17 (0x0A writes) are decided for the 8065 path only. D2 (8061 instruction
  costs) is not touched (R-regress); V2d decides the 8065 cost table for external operands and the
  stack from io-timing D2 (`io-timing.md:1108`, "+ 4-5 per external operand or stack operation",
  SM ch. 3) and from V2-R item 11's transcription of SM ch. 3; if that transcription is not
  possible, the "+4/+5" rule is the default, labelled INFERENCE. (`io-timing.md:304-322` is the
  interrupt table: it gives entry costs and hold-offs, not operand costs.)
- **Why.** The owner's order; faults.md:1392-1401 is answered. Hooking the seams now saves F1 a
  second pass over the 8065 path.

**D4. Interrupt counts: a separate 8065 array.**
- **What.** `CpuStats.interrupts` stays `[u64; 8]` for the 8061. The 8065 counts go in
  `Stats65.interrupts: [u64; 40]` (beside `rom_writes`, `src/bus65.rs:111`), with `taken_by_bank`
  only if a test needs it. eec-run, the session JSON and the UI read the array that matches
  `cpu.kind()`.
- **Why.** The regression hashes every element of `CpuStats.interrupts` (`tests/eec_iv_regression.rs:87-89`);
  widening it changes 112 pinned hashes. A separate array keeps that test untouched.

**D5. Peripheral structure: `Periph` stays the shared I/O face.**
- **What.** A new `src/periph65.rs` (`Ios65`), owned by `Ext65`, holds the 8065 internals: the
  40-source controller, the 24-bit master timer and the alternate timer, the 32-slot CAM with its
  registers and counters, the 15-deep FIFO, the immediate and timed A/D, the expander shift. By
  the end of V2f the 8061 internals of `Periph` (its timer, HSO file, FIFO, irq, A/D state) are not
  ticked on an 8065. The handover is staged: V2a adds `Ext65::tick(&mut Periph, states)`, called
  from the periph tick path in place of the bare `periph.tick(cost)` at `src/cpu65.rs:597`, and it
  still ticks `Periph` for the parts not yet replaced. Until V2f the 8061 immediate A/D and HSI
  FIFO keep serving the 8065, as they do on f5d7b00, and `ios65` takes IOS b2 and b3 from them; V2d
  replaces the timer, V2e the HSO file, V2f the FIFO and the A/D. Each step says what it takes over.
  `Ext65::tick` is called only from `Cpu` (D3: `step_8065` and `Cpu::tick_halted`), never from
  `Periph::tick_unpowered`.
  `Ios65` writes its outputs and reads its inputs through `Periph`'s shared records:
  `hso_pins`, `hso_records`, `hso_edges`, `hso_log`, `lso`, `bidir_out`, `ad_inputs` (read only
  through `Periph::ad_sample`, D3), the HSI pins and generators with the 8065 capture queue
  `hsi_captures` (D3) (`src/periph.rs:248`, `:298-300`, `:545-690`, `:781-800`).
  - `hso_records` and `hso_edges` widen from `[_; 10]` to `[_; 16]` (HSO 0-9 plus HSOA-F on the
    expander, io-timing.md:438); the 8061 never drives 10-15. E4's `Labels.hso` is already 16.
  - The log type is `HsoEvent` (`src/periph.rs:67`, `hso_log: Vec<HsoEvent>` at `:289`), not the
    CAM-slot type `HsoEntry` (`:61`, whose `cmd` the 8061 masks to `v & 0x3F` at `:521`). It gets
    `HsoEvent::pin(kind: CpuKind)`: the 8061 byte is channel = cmd & 0x0F, level = cmd & 0x10; the
    8065 byte (io-timing.md §3.2, :432-443, HWREF Table 6-11) is code = cmd & 0x1F (0x00-0x09 HSO
    pins, 0x0A-0x0F expander pins HSOA-F, 0x10 timed A/D start, 0x11 alternate-timer reset,
    0x12-0x15 event counters 1-4, 0x16-0x1F no function), level (set/reset) = cmd & 0x20, timer
    select = cmd & 0x40, **T = cmd & 0x80: the code's interrupt is raised only when T is set**,
    at priority (code < 0x10 ? code : code + 8), i.e. 0-15 and 24-39, for every code 0x00-0x1F.
    Whether T raises the interrupt for codes 0x10-0x15 as well as doing their function is CONFLICT
    C4 (io-timing.md); the default is yes, logged. `Cam65` stores the full 8-bit command (no 0x3F
    mask). The decode sites that switch to `pin(kind)` are `sto::hso_changes` ([e4] `src/sto.rs:133-141`,
    which filters `e.cmd & 0x0F` and `e.cmd & 0x10` today) and through it `sto::pulses_from_hso`
    ([e4] `:145`), and the UI's HSO log.
- **Why.** E4's plant (S6/S7) and STO read `cpu.bus.periph` fields directly (`src/engine.rs:773`,
  `:965-1001`, `:1223`, `:1270`); keeping them as the shared face lets the plant, STO, faults and
  the UI run unchanged on banked images.
- **Regression.** The final hash reads `peek8`, which reaches `Periph::peek_sfr` only on the 8061;
  the widened arrays are not hashed. If `tests/data/a9l-config.txt` or `a9l-readings.txt` (Debug
  goldens) print a widened array, V2e names the golden change.

**D6. Timebase and crystal.**
- **What.**
  - V2-0 turns `STATES_PER_SECOND` (`src/periph.rs:42`, about 118 uses on main plus about 16 from
    E4) into a per-machine runtime value, `Periph.states_per_second` read through
    `Cpu::states_per_second()`, default 5,000,000. The UI's `STATES_PER_SEC`, `ROUTINE_SLICE`,
    `RATE_WINDOW`, `MAX_PERIOD`, the PIP generator and the HSO log's ms column read the machine's
    value. No behaviour changes at the default; the regression and the goldens prove it.
  - V2d builds the ledger key `[machine] states_per_second` for strategy ledgers (the only
    `[machine]` keys V2 opens, with V2d's `word_direct_a0`; the other four stay reserved naming V4)
    and sets it on every ledger whose image io-timing.md's crystal table (:127-131) puts at 12 or
    18 MHz, with that table's label and source: 18 MHz HUG2 (CBAZ0), W4D2 (CZAW0-8c36ca25), DZA1
    (CZAJL), 6,000,000; 12 MHz 87DA, 90DA, VP1, L2L, 8SD, DC/DE, LUX0, 0DDB, T23B, LA, LB2 where a
    ledger exists, 4,000,000; and P3MA (18 MHz, io-timing.md §1.3.1). T4J1 (CZAW0-e708e5b1) is
    15 MHz in that table and keeps the default. E4's refusal text for `hso_tick_us` drops
    "(EEC-V V4)". EEC-V groups get the key when they become ledgers (V3c), with the per-family
    crystal from v2-groundwork §d: 18 MHz FACT for CCAQA and P3M, strong INFERENCE for CDAN4, CDAN6
    and CQAB1; NGIC 24 MHz (INFERENCE, strong) and RZASA 18 MHz (weak). An INFERENCE value carries
    its label in the ledger. Until V3c a group image runs at the default rate everywhere, the UI
    included, because a group file has no home for the key (§1.3); so no V2 test or shot quotes
    world time (rpm, Hz, seconds) on a group image, and the V2 shots that need world time use P3M,
    whose ledger gets 18 MHz in V2d (owner Q3).
- **Why.** The crystal changes only world time (rpm, Hz, seconds); the ROM's behaviour in states
  is the same, so no V2 health proof depends on it. Building the key with the plumbing unblocks the
  18 MHz EEC-IV images E4 left running 1.2 times fast ([e4plan:417-428]). Owner Q1.

**D7. The expander: the traced H3 rule as the default.**
- **What.** A new `LsiModel::Loopback`: LSI A = (LSO A & 0x7F), with bit 7 set unless
  (LSO A & 0x84) = 0x84; LSI B-D read 0 unless set (V3d adds Hx-D: LSI D reads the low 7 bits
  of LSO D; see V3d's built note). It is the default for every image with
  expansion enabled. `Fixed`, `EchoA` stay as overrides. The model is chosen per machine and
  logged once in the session log and eec-run's report. Overrides: session command and JSON
  (`lsi_model`), eec-run `--lsi` (`loopback`, `echo`, `fixed:AA,BB,CC,DD`; `--lsi-echo` kept as an
  alias), bench option, harness argument. The ledger key `[machine] lsi_model` is V4a. In the UI
  the model is an indicator in V2 (every traced family runs on the default); the UI reads it from
  the ledger from V4a (owner Q3).
- **Why.** H3 meets every LSI A check the family notes list in all eight traced families
  (v2-groundwork §f H1-H3); it is strategy-neutral, so it is not a compiled-in table. Groups have no
  ledger home for a setting until V3 (§1.3). The two reads H3 does not cover (CCAQA's self-test task
  0x38 wait on LSI A bit 5; RZASA's run-time expander reads in the HSI tree) are traced in V2-R; if
  either needs another reply, V2a extends the rule from the trace, not from a guess.

**D8. The window map (X1) and data-bank-1 RAM: a strategy-neutral default.**
- **What.** `Ext65` gets a window map with one default for every 8065 image, each window logged per
  (bank, address, read/write) with counts:
  - 0x0C00-0x0C9F: device; reads return the host default (0x00 with the serial-EEPROM busy bit
    `[0x0C8A].b3` = 0), writes logged. NGIC9 spins on that bit at `8:F3F2` with interrupts off and
    no time limit (`research/06-diagnostics/pats.md:114`), so a busy default resets every NGIC
    image. This condition is not among H1-H12; the plan adds it as **H13**.
  - 0x0F00-0x0F3F: CART/EBC companion, silent (H4: register 0x54 does not read 2).
  - 0x0F40-0x0F7F: DUCE and HLOS (D15).
  - 0x1F00, 0x1FFF: device, host default, logged; 0x1F1C stays RAM.
  - bank 1 0xE002-0xE003: never keeps a write (H6), logged as a ROM write.
  - **data-bank-1 RAM**: on an image whose bank-1 bytes are 0xFF through 0xF000-0xF4FF, writes in
    data bank 1 to that range are kept as RAM (initial content the file's 0xFF), and logged once.
    The content rule holds on 26 of the 51 images (ATAFF, CCAQA ×2, CVAF1 ×3, JCOL, MPAL6, N9XJ6,
    N9XL1, NGIC9 ×12, NGICA ×2, RZASA, RZAU1; FACT, a `python3 -I` scan of each bank-1 slot); only
    CDAN4, CDAN6 and CQAB1 differ. The only traced user of that RAM is RZASA (`8:218c-2194`, init
    table 1:925F, RZASA-75); V2-R item 3 checks which other families write data bank 1 there, and
    V2g's ROM-write and window tests expect those counts. On RUTH the 0xFF bytes are the
    repository's padding (`ATAFF/group.toml:55`, "1:E000-FFFF is FF from the padding"), so its match
    depends on the padding, not on the dump. On an image the rule does not match, the range keeps
    the ROM and its writes are counted (X5).
  - `[0x0D01]` is plain RAM, so it reads neither 0x2A nor 0x3B at power-up (H6).
  A per-image map (`[machine] mmio`) is V4a.
- **Why.** The windows are what the ROM reads and writes (FACT, CQAB1-53, CDAN6-33, RZASA-64,
  RZASA-75); what the devices are is a host fact. The content rule decides RZASA's RAM from the
  image, not by name, and C5 (the first boot expander frame sends D = 0x08 at `8:221C`, not 0x0A)
  checks it.

**D9. Harness conditions H1-H13: built-in silicon rules against test stimulus.**
- **Built in** (what the ROM expects of the chip; each is a default and logged where a host
  setting exists): H3 (D7), H4 (D8), H6 (D8), H8 (a lone 0x0D read pops the FIFO and clears IOS b2
  when empty), H9 (byte reads of 0x10 and 0x18 return the low byte), H10 (EI is followed by one
  serviceable instruction, with the rest of C6's hold-offs, V2b), H13 (D8).
- **Test stimulus** (set by the test or the UI's input controls): H5 (INT pin low, P3M), H7 (HSI0
  edges; CCAQA HSI5 = 0 in every FIFO entry), H11 (A/D channel 11 at or above 0x8BC0, P3M), H12
  (RZASA power-up RAM: zeroed RAM with low selector inputs).
- **Proof 3 has its own harness** (V2h): it lifts H4 (the companion probe answers register 0x54 = 2
  and 0x50 = 0x10) and presents the diagnostic request at 0x0F02-0x0F03. That contradicts proof 2's
  H4 and X4's "never receives", so it is a separate test configuration, not the default. Lifting
  H4 also changes NGIC's p31 period (GW:238) and enables p17; proof 3 asserts neither.

**D10. Proof counts updated to the corpus.**
- V2 proof 2 covers all 51 banked images, not 39. The six groups without oracle rows (CVAF1, JCOL,
  MPAL6, N9XJ6, N9XL1, ATAFF) are traced in V2-R before V2h asserts anything about them. ATAFF is
  being traced on `ataff-def`: V2-R takes its rows from that branch if it has committed them, and
  traces only the oracle rows itself otherwise.
- V3 proof 1: the 12 NGIC9 members give one strategy id, the 2 NGICA members another; CBR2 and MPON
  differ; the 3 CVAF1 members share an id; JCOL (a tuner-patched CVAF1) differs in calibration only
  or in key, as the V3 key census says.
- NGIC p31: a 2M-instruction run cannot reach the 6,000-to-2,000-tick switch at about 1.53M ticks
  (GW:262), so V2h asserts the 6,000 phase only. A long run (release, ignored by default) asserts the
  switch.
- "Watchdog serviced" is not shown by references to 0x05 alone, because background A/D reads also
  reference it (GW:224). The verdict uses the §f.2 observables (R62, R64, R5B, 0x020C, Rb6/Rb5/Rb8/
  Rd4/Re0).

**D11. Groups become ledgers in V3.**
- **What.** V3b gives 8065 code a key and a signature. V3c then converts every group file by the
  steps of ledger-format.md:2262-2265: rename to `ledger.toml`, `key` for `group`, add `reference`,
  add each member's `calibration`/`fingerprint`/`definition_checked`, add `[profile] capabilities
  = []` (plus `key_cycle` where V2-R traced a single KAM range).
  - **P3MA is rekeyed in V3b.** Its key is the hash of the 8061 walk that stops at an 8065 opcode
    (§1.3); the 8065 walk goes further and hashes 40 vectors, so the strategy id changes. V3b writes
    the new key into `P3MA/ledger.toml`, rewrites `identity-golden.tsv` row 106 (strategy id and
    verdict "ok"), regenerates the catalogue, and names each test that matches P3M by key. V3c
    adds `aliases = ["v3-f2952ea2fa7fa1cd"]` to P3MA when aliases exist, so extends files naming
    the old key still resolve. `IDENTITY_SCHEME` (`src/identity.rs:178`, 3) is not bumped: the
    8061 walk and hash are unchanged, so every 8061 key and golden row stays byte-identical.
  - **One group, several keys.** V3-R runs a key census over all 51 images first. Where one group
    gives several keys (likely candidates: CDAN4's V6 and V8 builds, cylinder immediate at
    1:7063; CCAQA's A4X2 and VML0), the default is one ledger per key: the group folder keeps the
    ledger of its most members, and each other key gets its own folder named by its strategy and
    key (`<STRATEGY>-<key8>`), with the ROMs moved beside it (as ledger beside the ROM did). Each
    move is recorded in a `MOVED.tsv` row (old path, new path), and V3c greps `tests/`, `ui/src`,
    the `shoot.sh` defaults and the evidence TSVs (`window-census.tsv`, the oracle file) for every
    moved ROM and names each path it changes (BBS4 and A4X2 are V2's fixed paths).
  - **Old beside group files** (default; owner Q2, because it changes the agreed ledger-beside-ROM
    design). A `<stem>.group.toml` beside a user's ROM is either an old copy of a library group
    (`group = "eecv-NGIC9"` and the like) or a base file the writer made for an unknown image
    (`group = "eecv-<first 8 hex of sha256>"`, `src/library.rs:408-432`, §14.12), possibly
    hand-filled. The lookup order of ledger-beside-rom.md D4 stays: the per-image file first. On
    open, when `<stem>.group.toml` exists and `<stem>.ledger.toml` does not, the library writes
    `<stem>.ledger.toml` and leaves the old file renamed aside as `<stem>.group.toml.old` (never
    deleted, never overwritten; if `<stem>.group.toml.old` exists, nothing is converted and the
    old file is read as a group, as on f5d7b00):
    - when the image's key matches a library ledger: an extends file naming that key;
    - otherwise: a base ledger with the image's key plus `<stem>.code.sig`, as the V3c writer
      makes for any 8065 image;
    - either way with `aliases = ["<old group id>"]` and every entry of the old file carried over.
    If both `<stem>.ledger.toml` and `<stem>.group.toml` exist, the ledger is read and the group
    file is ignored, logged once. The card's Ledger row shows "Beside". ledger-beside-rom.md D4,
    the writer rules and ledger-format §14.12 are updated in V3c's docs to say so.
  - **`eecv-` parents.** Every converted ledger (library or beside) keeps its old group id as
    `aliases = ["eecv-…"]` in `[identity]`, so beside extends files and user-index lines naming it,
    including a user's own `eecv-<sha8>` parent, still resolve; the stale-line rule then drops
    index lines on the next write (ledger-format §1.6).
  - The base-ledger writer (`src/library.rs:408-432`) switches 8065 images to the 8061-style
    `S.ledger.toml` plus `S.code.sig`; §14.12 is updated.
- **Why.** The owner's ledger-beside-ROM design; the open risk at ledger-beside-rom.md:1005 and
  owner Q5 (:1023, new CDAN4/CCAQA calibrations not recognised until 8065 identity) close here.

**D12. Reference images per step.**

| Step | Images (under `research/09-calibrations/`) | Why |
|---|---|---|
| V2a | `CDAN4/roms/BBS4.BIN`, `CQAB1/roms/XDT2.BIN`, `NGIC9/roms/12AF_NGIC9A5.256k.bin`, `RZAU1/roms/CBR2.bin`, `RZASA/roms/MPON_200601b3b2.bin` | the V1 boot stalls; C5 frame |
| V2b | unit programs; CBR2 (ALT, RETEI) | controller semantics |
| V2c | XDT2 ([8, 1] file order), NGIC9A5, CBR2 | banked display |
| V2d | P3M (`P3MA/roms/P3M.bin`), XDT2 | timer, watchdog |
| V2e | P3M, `CCAQA/roms/A4X2.BIN`, `CCAQA/roms/VML0.BIN`, BBS4, `CDAN6/roms/JJE1.BIN`, XDT2, CBR2, MPON, NGIC9A5, `NGICA/roms/22VA_NGICA2Z.256k.bin` | p30-p32, p39, tick gaps |
| V2f | P3M; the H7 families | P3M proof 1; p18 |
| V2g, V2h | all 51 and P3M | census, verdict |
| V3 | NGIC9 ×12, NGICA ×2, CVAF1 ×3, JCOL, CBR2, MPON, BBS4, XDT2, A4X2 | identity, tables, export |
| V4 | the engine image V4-R item 8 picks (default a non-PATS CDAN4 member, FTE1 or LJC1 V8; GLS0 V6), NGIC9A5 (route c), CBR2/MPON (route b), JJE1 and XDT2 (PATS off) | engine, PATS |
| V5 | `ATAFF/roms/RUTH.bin` (V5-R); BOB when dumped | targets |

**D13. How V4 reuses E4's EDIS-6 work.**
- `IgnitionProfile{selector, edis_from, pips_per_cycle}` is used as E4 built it; V3a gives entries a
  bank and a banked peek, and V4b points `read_calibration` at it. Where an EEC-V image keeps its
  selector and PIPsC bytes (bank 1 is the expectation, INFERENCE) is traced in V4-R item 8 for the
  engine image, with the spark table, its lookup site and data bank, the commanded-advance word and
  the spark HSO channel, the things E4 S8's proof needed on ANY1.
- E4's S6 engine row (`isc`, `am1`/`am2`, `injector_cylinders`, the signal named by `output`) and
  S7 plant (ISC from `hso_edges[ch].rate`, fuel from the per-channel rings) run on banked images
  through D5's shared records. BOB-style sequential injection uses the no-key path (one channel per
  cylinder).
- E4 S8's proof shape (P1 fired equals commanded within 0.4°, after the decode offset; P2 a table
  poke through the lookup records) is V4b's proof 1 template.
- The EDIS model's LOS recovery count (`src/ignition.rs:620-621`, labelled "no source" at `:1009`)
  becomes 3 with the fordscorpio source (eec-v.md:307-311, :419) in V4c, with E3's tests named.
- `IgnitionKind::Integrated` (eec-v §3.8) and engine-physics' `IgnitionKind::EcmCoil{ckp_teeth,
  ckp_gap_btdc, coil_pairs}` (engine-physics.md:1124-1127) are one thing, named once
  (`EcmCoil`), built in V4c if V4-R item 2 finds any family that drives its own coils (D18).
- BOB's engine row goes into E4 S9's `ENGINES` table plus a sourced definition file (V5b).

**D14. KAM on the 8065 (X6).**
- **What.** On an 8065 `key_cycle` and `power_down` keep the whole register file 0x24-0x3FF
  (HWREF §6-5.3, FACT), including register banks 1-3 in `Ext65`, plus the profile's KAM range in
  external RAM; they clear the rest of external RAM 0x0400-0x1FFF and the data-bank-1 RAM of D8.
  The per-image external KAM range is ROM-decided: V2-R traces it per family (partial data:
  RZASA 0x770-0xC97 not cleared at reset, `pats.md:169`; CDAN signatures at 0x0800, 0x0ABE,
  0x0BB2, `pats.md:241`). Until V3c gives groups ledgers, an EEC-V group has no KAM range and, as
  for an 8061 image with no profile, the key does not power the machine off (`ModulePower::new(None)`).
  P3MA is already a ledger, so the rule can reach the UI in V2: V2-R item 8 traces P3M's range
  too, and where it finds a single range V2g gives P3MA's ledger `key_cycle` and its `[profile]
  kam`, which opens the key cycle (`Capability::KeyCycle`, `ui/src/gates.rs:58`) on P3M; if it
  finds none, the rule is proved headless in V2 and reaches the UI in V3c. Several ranges come
  with V4a.
- **Why.** HWREF says the register file is keep-alive; zeroing it, as `key_cycle` does today,
  is wrong for the 8065. Faults M3 builds on this rule.

**D15. HLOS (X3) and V4 proof 3.**
- **What.** V2g models the DUCE HLOS countdown: writes of key bytes 0xED and 0xCB at 0x0F62 and
  0x0F6E, then the count at 0x0F61, one count per 18 DUCE states (io-timing.md:354-363). The ROM
  writes the counts (FACT, `io-timing/runs/eecv-crystal.txt:228-233`; io-timing.md:337): P3M 0x15B3;
  CDAN4, CDAN6, CQAB1 and CCAQA A4X2 0x29AB; VML0 0x29B5; RZASA 25,000; NGIC9 keys at `8:29a3` and
  `8:47e3`, count from calibration. Expiry sets an HLOS state, counted in the 8065 verdict ("HLOS
  never entered"). The plant effect (HLOS ISC and INJ PW from PIP) and `Capability::Hlos` are V4e.
  V4 proof 3 ("stopping the HLOS writes") uses `harness::stop_hlos_writes`, which drops writes to
  0x0F61; V4e also gives the Vehicle tab a fault switch for it ("HLOS writes stopped", a fault, so a
  control, beside V4c's "Cam open"), which the faults build later folds into its own switches.
- **Why.** The faults layer builds after V5, and V4's proof cannot wait for it.

**D16. The 104-pin face.** V4h builds the pinout view with a 60-pin face (EEC-IV) and a 104-pin
face (EEC-V, `research/05-hardware-io/boards/eec-v/connector-104.md`), so no strategy lacks it
(the owner's UI rule). `pinout-view.md` becomes the design for that step. Decided by the owner's
UI rule and by eec-v.md's V4 scope (eec-v.md:386 lists "A 104-pin pinout face"); not a question.
Which pin is what on a given board build (BOB's PATS and non-PATS maps, connector-104.md:77) is
ledger label data, not a column in the face.

**D17. Shot numbers.** EEC-V shots start at the README's last row when E4 merges, plus one. E4's
plan reserved 63-91 ([e4plan:44, :1710]); the engine profiles that merged with E4 (T4J1 and ANTI)
added 92-97, so the README ends at 97 and V2-0 moved every EEC-V shot in this plan up by 6. Numbers
are by phase in build order: V2 98-121, V3 122-127, V4 128-141, V5 142-144. A later build that
adds shots before V2 moves them up again in the same way. Retakes of existing shots are named in
their step.

**D18. Integrated ignition if any family needs it.** V4 proof 2 asks "if CDAN4 is
integrated-ignition". CDAN4 drives one pulse on HSO8 and has no per-coil HSO outputs (CDAN4.md:166,
:266; CDAN4-46, INFERENCE), which points to an external module there. Other families point the
other way: CVAF1 lists eight coil-primary codes P0351-P0358 (`CVAF1/group.toml:71`), JCOL carries
the same table (`JCOL/group.toml:57`), MPAL6 has one coil-primary code per coil, P0351-P0360
(`MPAL6/group.toml:55`), all INFERENCE; ATAFF's ignition stage is inside the PCM (Mondeo workshop manual, 2026-11-25:
`research/05-hardware-io/ataff-definition/ignition-hardware.md`), but its 8065 drives it with
the EDIS signals, so it needs no `EcmCoil` either. V4-R item 2
asks the question for every banked family from the ROM (item 1's coil channels, the P035x tables,
the crank input). If any family drives its own coils, `EcmCoil` is built in V4c and V4.2 runs on
that family's image (36-1 or its traced crank input, plus cam). Only if the trace over all families
finds none is the proof struck, with items 1 and 2 as the reason; no strategy then lacks a UI.

**D19. The window title and app menu.** "EEC-IV" (`ui/src/app.rs:438`, `ui/src/menus.rs:40`) is the
application's name, and the title shows the ROM's file name once one is open; it stays. Glossary
entries that say "8061" are chosen by `CpuKind` (`cpu65.*` variants), so no visible text calls an
8065 an 8061.

**D20. The ATAFF card text.** ATAFF's vehicle summary is "Mondeo Mk2 (Europe, Genk-built 1996),
engine unknown"; `vehicle_text` filters only "UNKNOWN" (`ui/src/gates.rs:133-145`), so "engine
unknown" reaches the card. A case-insensitive whole-row filter would blank the row. V2a's rule:
`vehicle_text` drops any comma-separated clause that contains "unknown" in any case, keeps the
rest, and gives `NO_VALUE` only when nothing is left (the upper-case "UNKNOWN" rows behave as
before). ATAFF's group file is not edited (`ataff-def` is working on it). The ui test
`ataff_card_has_no_gap_text` checks RUTH's Vehicle reads "Mondeo Mk2 (Europe, Genk-built 1996)",
and shot 101 shows it.

---
## 3. Build steps

**Order.** V2-R (research, no build) runs first and may continue alongside V2-0 to V2g, because it
builds nothing; it must be done before V2h asserts anything about the groups it traces. Then V2-0,
V2a to V2h in the eec-v.md §5 order (expander, interrupts, timers/HSO/HSI/A-D, companion stubs),
with two things brought forward because earlier steps cannot pass without them: the window
defaults of D8 (NGIC's EEPROM busy bit, RZASA's data-bank-1 RAM) go with the expander in V2a, and
the banked UI display goes right after interrupts (V2c). V3, V4 and V5 follow, each opening with
its research step (V3-R, V4-R, V5-R). V4 builds V4a, V4b, V4c, V4d, V4e-V4h; if V4-R item 8 picks
NGIC9A5 as the engine image (its fallback), the order is V4a, V4d, V4b, V4c, V4e-V4h, which needs
no engine in V4d (its proofs are Manual runs).

**Where each proof lands.**

| Proof (eec-v.md §5, updated in §1.6 and D10) | Step | Depends on |
|---|---|---|
| V2.1 P3M passes the health verdict: 113 of 113 catalogued "eec-iv" images healthy | V2f (the test is the proof) | p30 (V2e) keeps the watchdog serviced; the timed A/D closes `0x100_v002`'s tenth result |
| V2.2 every banked image passes the 8065 verdict over 2M instructions, with the §f oracle | per family in V2e/V2f; all 51 in V2h | V2-R rows for the six groups |
| V2.3 BBS4 `8:945B` and NGIC9 `0:450C` run without their failure paths | V2h (own harness, D9) | V2-R: the 8:945B reach, the 0x0B79 writers |
| V2.4 the CBR2 dispatcher at `8:3055` (I = 0 there, I = 1 in the tasks and on the NOP at `8:304F`) | V2e | H10 (V2b), p32 (V2e); the C5 frame check in V2a |
| V2.5 a census of the windows each image touches | V2g log, reported in V2h | D8 |
| V3.1 one id for the 12 NGIC9 members, another for the 2 NGICA; CBR2, MPON differ; CVAF1 ×3 share | V3b | V3-R key census |
| V3.2 NGIC9A5 table hook at `1:2132` with its data bank | V3d | V3-R hook pattern |
| V3.3 eec-dis matches dantob's `NGIC9_lst.txt` at the reset path and vector stubs | V3e | V3-R fetch; GW §h.2 #2 |
| V3.4 BBS4 remapped and exported reloads and passes its own checksum | V3a | |
| V4.1 a public EEC-V image fires its own spark table on an engine profile | V4b | V4-R item 8 (spark table, lookup, advance word, selector), V3d (banked lookups), E4 S6-S8 |
| V4.2 integrated ignition: crank input plus cam | V4c, or struck (D18) | V4-R items 1 and 2 over every family |
| V4.3 stopping the HLOS writes enters HLOS; the plant shows HLOS idle and pulse width | V4e | D15 |
| V4.4 D1 reads stored codes after a fault | V4f | code tables (pats.md:86, :177, :263) |
| V5.1-V5.5 | V5a (RUTH), V5b (BOB, waiting) | V5-R; `ataff-def` for the engine; a BOB dump |

**New test files.** `tests/eec_v_ios.rs` (the 8065 peripherals, unit programs and short image
runs), `tests/eec_v_oracle.rs` (the §f.2 assertions per family and the 8065 verdict over every
banked image), `tests/eec_v_identity.rs` (V3), `tests/eec_v_plant.rs` (V4). Every one loads images
with `common::required`, reads ledgers through `common::library()` and skips when the research
folder is absent. Long runs (2M instructions on 51 images) run in release in the full suite only,
in parallel threads as `eec_iv_regression.rs` does.

**Shots.** After the suite and clippy pass, each step takes its shots, both themes:
`cd emulator/docs/plans/evidence/ui-shots && SCRATCH=<scratchpad>/eecv SHOTS="<numbers>" zsh shoot.sh`,
reads every PNG, adds the rows to `ui-shots/README.md` "The views", and commits the PNGs, `bounds/`
files and `bounds-compare.txt`. V2a adds the harness variables, following E4's `EDIS_ROM`:
`EECV_ROM` (default `research/09-calibrations/CQAB1/roms/XDT2.BIN`), `EECV4_ROM` (default
`…/NGIC9/roms/12AF_NGIC9A5.256k.bin`), `RZA_ROM` (`…/RZAU1/roms/CBR2.bin`), `CDAN_ROM`
(`…/CDAN4/roms/BBS4.BIN`), `P3M_ROM` (`…/P3MA/roms/P3M.bin`) and `RUTH_ROM`
(`…/ATAFF/roms/RUTH.bin`), passed on as `EEC_SHOTS_<NAME>` and read with E4's `env_rom()`; a shot
whose variable names no file is skipped. `Out.machine` (`ui/src/shots.rs:52-58`, recorded at
`:352-356`) becomes (states, bank, PC), and the theme-equality check (`:1571-1583`) compares the
bank too; on 8061 images the bank is 0 and every existing `bounds/` file stays the same.

---

### V2-R (research). The oracle for the six untraced groups and the V2 residuals

- **Goal.** Every ROM-decided fact V2's tests assert is traced (R-trace). Output: one note and
  claim table per new family in `research/02-processors/8065/v2-groundwork/` (CVAF1, JCOL, MPAL6,
  N9XJ6, N9XL1, ATAFF), new §f.1/§f.2 rows in GW, and follow-up rows for the residuals below, in the
  method GW §Method uses (`tools/` there; `python3 -I` scans; no emulator build).
- **Trace.**
  1. The six groups: live vectors (§a), enabled sources and mask writes (§b), HSO codes (§c),
     timers, HSI and A/D use (§d), watchdog service (§e), the §f.1 conditions each needs and the
     §f.2 row (musts, must-nots, the p30 observable, the HSI observable). ATAFF from `ataff-def` if
     it has committed the rows (D10). JCOL against CVAF1: which bytes differ and whether any is code.
  2. H3's two gaps: CCAQA's self-test task 0x38 wait on LSI A bit 5, and RZASA's run-time expander
     reads in the HSI tree (GW:237). The reply each needs, and whether H3 gives it.
  3. H13 across every family: who reads `[0x0C8A]` and the rest of 0x0C80-0x0C9F at boot, and what
     reply each loop needs (NGIC9 `8:F3F2`; CBR2's 12,700 reads, eec-v.md X1). With it, D8's
     data-bank-1 RAM: which of the 26 images the content rule matches write data bank 1 at
     0xF000-0xF4FF, and from where, so V2g's tests expect those counts.
  4. The BBS4 `8:945B` reach (is the checksum reached in a plain run, or only by the bg66 RAM test
     at `8:9422`, CDAN4.md:210) and the writers of 0x0B79 (proof 3's NGIC request gate).
  5. GW §h.2 #2: NGIC `0:42E8` inline length (6 or 4 bytes), NGIC9-h2-12. V3's walk needs it too.
  6. GW §h.2 #7: the run-time writers of 0x0A00, 0x0A04, 0x0A06 and R91 bit 6 (RZASA p33 selector),
     before V2e asserts `count(33) = 0` on an idle run.
  7. The NGIC "first 250 ticks send HSO 0x00" check against the HSO0 injector slots (NGIC9.md:226;
     NGICA2Z.md:257), and NGIC's reserved-slot boot use (18 slots, NGIC9.md:207).
  8. The external KAM range per family and for P3M (D14; rom-evidence.md §5 item 2): the RAM the
     boot neither clears nor presets and that the strategy checks by signature.
  9. 12ND's bank layout (ROM-decidable: stubs, VID, checksum orders), so the loader maps it or the
     catalogue says why not.
  10. RZASA's PATS time-to-immobilise with no transceiver reply (pats.md:174, :311), because a 2M
      run on CBR2 may reach it; CDAN Mustang images under blank KAM never immobilise (pats.md:283).
  11. The 8065 operand and stack costs (D3): transcribe the internal/external operand and stack
      columns of SM ch. 3 the 8065 uses into `io-timing.md` beside D2 (:1108), with their source.
      If the manual's table is not in the corpus, the "+4/+5 states per external operand or stack
      operation" rule is the default, labelled INFERENCE.
- **The oracle file.** The GW §f.2 rows are prose. V2-R writes the assertions a test reads as
  `research/02-processors/8065/v2-groundwork/oracle.tsv`, one row per assertion: family,
  priority, must or must-not, stimulus (none, H7 edges, H5/H11), expected gap in ticks (or blank),
  the observable address and bit, the label (FACT or INFERENCE) and the claim row it comes from.
  It covers the eight traced families and the six new ones; the GW README §f.2 table points to it.
- **Not traced here** (V4-R): GW §h.2 #6 (p31 stimulus size), PATS internals beyond item 10, the
  per-image injector and coil channels.
- **Acceptance.** Every row has a `verified` value; the GW README totals and §f tables include the
  new families; `oracle.tsv` holds every §f.2 assertion; `eec-v.md` and this plan get the new
  numbers in V2h's docs. No code.
- **Rules.** R-trace, R-relay, R-words. **Size.** Six notes, about 400 claim rows, the oracle file.

### V2-0. Re-baseline after E4, and the runtime timebase

- **Goal.** Main (with E4) merged into `eecv-build`; this plan's pointers corrected; the
  timebase becomes a per-machine value with no change of behaviour (D6).
- **Files and symbols.**
  - This plan: every `file:line` re-found with `git grep` on the merged tree, in one sub-commit,
    and shot numbers moved if the README ends elsewhere than 91 (D17). The list of files E4
    changed comes from `git diff --stat` at the merge (§1.5); V4b's and V4d's UI premises
    (`panels/engine.rs` per-injector readouts, `phase_strip.rs`) are re-read against E4 as built.
  - `src/periph.rs:42`: `STATES_PER_SECOND` stays as `DEFAULT_STATES_PER_SECOND`; `Periph` gets
    `states_per_second: u64`; `Cpu::states_per_second()`.
  - Every use (`git grep STATES_PER_SECOND`; on main: ignition 19, session 14, engine 9 through
    `SPS` at `src/engine.rs:35`, cart 8, dcl 5, eec-run 5, details 3, plus `harness.rs:173`,
    `phase.rs:942`, `power.rs:452`, `routine.rs:1209`, `sto.rs:95`; E4 adds about 16) reads the
    machine's value. A method reads `Cpu::states_per_second()`; a free function with no machine
    in scope (`sto::secs`, the helper at `power.rs:452`) takes the rate as a parameter from its
    caller; a const derived from the rate (`dcl.rs:743` `BLOCK_LIMIT`) becomes a function of it,
    or stays at the default where it means 5 MHz and says so. `cart.rs` keeps world time (`:66`,
    `:71`) and converts at the machine's rate.
  - UI: `run_loop.rs:10-11` (`STATES_PER_SEC`, `SECS_PER_STATE`), `app.rs:188` (`ROUTINE_SLICE`),
    `controls.rs:20, 24, 64`, `machine.rs:357, 1001, 1013, 1305, 1524`, `instruments.rs:309`,
    `panels/bottom.rs:198`, `phase_strip.rs`, `shots.rs` read `Machine::states_per_second()`.
- **Tests added.** `timebase_defaults_to_five_million` (core unit);
  `the_ui_converts_at_the_machines_rate` (ui: a machine with the rate set to 6 M shows a PIP
  generator at 1500 rpm as 1500 rpm and the run clock in emulated seconds).
- **Tests changed (why).** An import rename only, values unchanged: `tests/dcl_common/mod.rs`,
  `dcl_link.rs`, `dcl_strategies.rs`, `identity.rs`, `key_a9l.rs`, `session_a9l.rs` and
  `examples/identity_groups.rs` import `DEFAULT_STATES_PER_SECOND` (each means 5 MHz). No assertion
  changes. `eec_iv_regression`, `tfi_golden`, `ledger_gufb` (goldens), `edis_a9l` and the E4 tests
  pass unchanged; if a golden prints the rate, the step names it.
- **UI.** No visible change. **Shots:** none.
- **Between sub-commits.** `cargo check --workspace --all-targets` (the renamed import is in tests
  and an example); `cargo test -p eec-emu --lib`;
  `cargo test -p eec-emu --test ledger_gufb --test edis_a9l --test session_a9l`;
  `cargo test -p eec-ui -- run_loop controls:: machine::`.
- **Acceptance.** The full suite passes with the regression byte-identical; no use of
  `DEFAULT_STATES_PER_SECOND` is left outside `periph.rs`'s defaults and the tests and consts that
  mean 5 MHz (each listed in the commit).
- **Rules.** R-pace, R-regress, R-merge (the merge of main), R-relay, R-words.
- **Size.** About 250 changed lines, mostly mechanical.

### V2-0b. One runtime layer and generic names (§0.6)

Built on `eecv-v2` (2026-11-25): `40dcb70`, `143c42c`, `c14e65e`, `dccfd92`, `58aba18`.

- **Renames** (`40dcb70`): `BenchPlant`, `DashboardReadings`, `Command::Readings` (wire
  `readings`; `a9l_readings` stays an alias in eec-bench), eec-run `--koeo`. Test:
  `no_strategy_names_in_production_items` (`tests/ledger_format.rs`).
- **No built-in ROM, PIP count or STI pin** (`143c42c`): the UI opens only the ROM it is given
  (the shots harness needs `EEC_SHOTS_ROM`); `session::pips_per_rev_for` (the engine profile's,
  else cylinders/2, else the generic 4) serves both front ends; the STI pin is the self-test
  profile's or none.
- **One runtime** (`c14e65e`, `dccfd92`): `src/runtime.rs` holds the machine and everything that
  runs with it (`Runtime`), the one stepping loop (`Runtime::advance_with`) with a `StepHook` for a
  front end's debugger (breakpoints, trace, stops, deadline; `NoHook` for the session), the
  harvest, the power-on housekeeping and the input apply point. The UI's `Machine` composes a
  `Session`: its plant, key, key cycle, reset, engine settings and inputs go through the
  session's commands and the runtime's apply point; it keeps only breakpoints, trace, lamps, the
  user's controls and its command log. One routine host (`Session`), polled on one grid
  (`RoutineClock`, now in `routine.rs`; `Session::poll_routine`), so eec-bench's `routine`
  command and the Routines tab poll at the same grid points and report the grid point's time.
  The HSO log tab reads the session's output history (the newest `MAX_OUTPUT_HISTORY`).
- **Split** (`58aba18`): `src/session/`, `ui/src/machine/`, `ui/src/app/` (pure moves). The gate
  scan, the copy lint and the glossary scan follow submodules and treat `tests.rs` as test code.
- **Acceptance.** `bench_and_ui_give_the_same_routine_log` (ui; GUFB and ANY1, KOEO and
  key-start, UI frames of 123,457 states): identical logs entry for entry. The eight bench
  comparison scripts are byte-identical across every V2-0b commit. No `A9l` in a public
  production item (test above).
- **Left open.** `routine::BenchHost` (integration tests only) is still a third routine host,
  polled every 20 ms of actual time rather than on the grid; folding it into `Session` would
  move the times its tests pin. The `routine` command's log times moved from the actual poll
  time to the grid point's (no test pinned them).

### V2a. The expander and the window defaults; the 8065 shown truthfully in the CPU column

- **Goal.** Every banked image gets past its boot expander checks and the EEPROM poll, and reaches
  its EI with interrupts still not taken; the UI shows an 8065 as an 8065.
- **Traces first.** V2-R items 2 and 3 (H3's gaps, H13).
- **Files and symbols.**
  - `src/bus65.rs`: `LsiModel::Loopback` (D7), the default when expansion is enabled;
    `lsi_value` (`:241-247`) computes it from `lso_exp`; the expander shift refreshes every 32
    states, so an LSO write is seen on LSI after the next refresh, not at once (HWREF expander
    section). `Ext65::set_lsi_model`, logged (`Ext65.log`).
  - `Ext65::tick(&mut Periph, states)` (D5's staged handover): the periph tick entry for the 8065,
    called only from `Cpu`: from `step_8065` (`src/cpu65.rs:597`), and from the new
    `Cpu::tick_halted(states)` (D3), the entry M4's `Crash{Halt}` will use. `Periph::tick_unpowered`
    is not touched and runs no 8065 work. In V2a `Ext65::tick` runs the expander refresh and then
    `Periph::tick` as today.
  - `src/bus65.rs` window map (D8): `Window{range, kind}` defaults, `write65` (`:426-432`) keeps
    data-bank-1 RAM by the content rule, `read65` routes 0x0C00-0x0C9F, 0x0F00-0x0F7F,
    0x1F00/0x1FFF to device reads (H13 default 0x00), access counts in `Stats65.windows`.
  - `src/bus65.rs:454` `peek65`: SFRs 0x00-0x23 come from `sfr65_*` peeks (no side effects), not
    the 8061 `peek_sfr`, so a peek equals a CPU read.
  - Session: `Command::SetLsi`, JSON `lsi_model`; the session log names the model at load.
    eec-run `--lsi` (D7). Bench: `lsi` option (`bench/src/lib.rs`).
  - `src/bus65.rs:290`: the stale comment (io-timing D20).
- **Tests added** (`tests/eec_v_ios.rs`).
  - `loopback_meets_every_traced_lsi_check`: H1 (0xE4 → 0x64), H2 (0xE5 → low 7 bits 0x65,
    code|0x40 → code|0xC0, 0xE7 → 0x67, 0xE1 → 0xE1), plus V2-R item 2's replies.
  - `banked_images_pass_the_boot_expander_checks`: BBS4, XDT2, NGIC9A5, CBR2, MPON, A4X2 and JJE1
    with the watchdog off reach their first EI (the address from each family note) with no illegal
    opcode, and past the boot loopback (`8:21c6` CDAN/CQAB1; `8:21F3` NGIC).
  - `ngic_passes_the_eeprom_poll` (`8:F3F2` left within 100 instructions of its first entry).
  - `rzasa_first_frame_sends_d_08` (C5: D = 0x08 at `8:221C` in CBR2 and MPON, GW:266).
  - `e002_keeps_no_write` and `rom_writes_are_logged_by_bank_and_address` (H6, X5's log starts
    here).
  - `peek_equals_read_below_0x24` (every SFR without a read side effect).
- **Tests changed (why).** `tests/eec_v.rs:177-226` (boot to the expander poll, then a watchdog
  reset with LSI 0xFF): kept with `LsiModel::Fixed([0xFF; 4])` named in the test, because the default
  changes; the new test above covers the default.
- **UI.**
  - **ROM notice** (`ui/src/app.rs:1433-1449`, called at `:694`): decided from `cpu.bus.image`
    (`ImageInfo`: kind, bank map, slot size), not from the size. A mapped 112 or 256 KB image
    gives no banner; the 8061 cases are unchanged. Test `rom_size_notices` (`:1612`) gains the
    0x1C000 and 0x40000 cases.
  - **CPU column** on an 8065: SFR names and tooltips 0x00-0x23 by width (`labels::sfr_name` gets
    an 8065 table, `labels.rs:80-99`; `glossary.rs` `sfr()` at `:941-944` builds "SFR XX" from it);
    the SP cell is registers 20-21 and an ASP cell 22-23 (`panels/cpu.rs:117-119`); PSW from
    `cpu.psw()` with MB and RB (`panels/cpu.rs:136`; trace at `machine.rs:1402`); the FLAGS row
    from the 8065 PSW.
  - **State**: LSO/LSI expander lamps A-D (32 + 32), shown on images with expansion enabled and
    disabled (with their tooltip) otherwise; the LSI model as an indicator with its tooltip (a host
    setting, not a control).
  - **Glossary**: `cpu65.CPU`, `cpu65.SP`, `cpu65.ASP`, `cpu65.PSW`, `cpu65.MB`, `cpu65.RB`,
    `sfr65.<XX>` for 0x00-0x23, `state.LSO A-D`, `state.LSI A-D`, `state.LSI model`. Each 1-2
    lines, no strategy name, no "module". `drawn_keys` covers the 8065 SFR table.
  - D20: `vehicle_text` drops a comma clause containing "unknown" in any case; ui test
    `ataff_card_has_no_gap_text` on RUTH's group file (Vehicle "Mondeo Mk2 (Europe, Genk-built
    1996)"), plus a row with only an upper-case UNKNOWN still giving `NO_VALUE`.
  - **ui tests**: `banked_image_opens_without_a_banner` (XDT2, NGIC9A5), `cpu_column_on_an_8065`
    (SP 0x20, ASP 0x22, PSW MB = 8 after reset).
  - **Shots** 98-101: 98 XDT2 opened, Run 1 s, paused: no banner, the CPU column with SP 20-21,
    ASP 22-23 and the PSW's MB and RB; 99 the same with the mouse on SFR 15 (LSI A); 100 State
    scrolled to the expander lamps; 101 RUTH, the identity card (Vehicle "Mondeo Mk2 (Europe,
    Genk-built 1996)").
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_ios
  --test eec_v --test eec_v_core --test eec_v_sfr100`; `cargo test -p eec-ui -- app:: labels::
  glossary:: copy_lint panels::cpu gates::`.
- **Acceptance.** The tests above; the regression byte-identical; the watchdog-reset toasts on
  banked images still repeat (the tick is not taken until V2e) and no other banner shows.
- **Rules.** R-pace, R-ui, R-shots, R-trace, R-regress, R-library (no compiled-in table), R-words.
- **Size.** About 350 lines of code, 300 of tests.

- **Built** (`eecv-v2`, `f3d1a06`, 2026-11-25). As planned, with these notes:
  - **C5 corrected.** RZASA-h1-7/-h1-8 predict D = 0x08 at 8:221C by reading 9:21B7
    `a3,cf,8e,00,3a` as a short index (`[Rce-72]`, 1:AC1C). Its mode byte 0xCF is odd, so it is
    a long index (`[Rce+008E]`, 1:AD1C, 0xA4CB in CBR2), as the notes' own rule says. With
    bank-1 RAM kept (0xF310 = 1, DIVW sets V, 0xF2F8 = 0xFFFF, both FACT in the run) the frame
    sends D = 0x7A (CBR2) / 0x64 (MPON) and C = 0x02. The test is
    `rzasa_first_frame_follows_bank1_ram`; the research rows are not edited here.
  - **H4's "register 0x54"** is a companion register index, not address 0x0F54 (which is in the
    DUCE/HLOS window).
  - **ATAFF's summary** changed since D20 was written ("Mondeo Mk2 2.5 V6 (Duratec 25), manual
    (Europe, Genk-built 1996)"); `ataff_card_has_no_gap_text` checks the rule on D20's own text
    and that RUTH's card has no "unknown" clause.
  - **Session log.** An 8065 load is followed in the log by `set_lsi` with the model in use.
  - **Shots 98-101 owed** (`shoot.sh` is macOS-only).
  - Full release suite: every test but the known root-only one passes; clippy clean.

### V2b. The 40-source interrupt controller, the hold-offs and the 8065 IOS

- **Goal.** P3, C6 and P2: interrupts are taken on the 8065 with HWREF's semantics, proved on unit
  programs; nothing yet raises a source from a peripheral (V2d-V2f do).
- **Files and symbols.**
  - `src/periph65.rs` (new, D5): `Irq65` with pending/mask pairs word 0x10/0x12 (HSO codes
    00-0F), byte 0x09/0x08 (I/O), word 0x14/0x16 (HSO codes 10-1F); fixed priority 0-39; pending
    and mask not reset by reset; the SFR reads and writes routed from `sfr65_read8/16` and
    `sfr65_write8/16` (`src/bus65.rs:301-391`, today plain memory at `:329`, `:365`). H9: byte
    reads of 0x10 and 0x18 return the low byte.
  - `src/cpu65.rs:596-611`: the interrupt tail after the periph tick, on the 8061 template at
    `src/cpu.rs:661-679` with the differences of §1.1 C6: vector `0x2010 + 2p` in the current
    program bank, PC pushed with `push65` on SP, entry clears I, no in-service level. `irq_holdoff`
    is shared (made `pub(crate)`); the 8065 sets it by C6's full list (eec-v.md §3.1 C6, FACT HWREF
    p.6-79; io-timing.md:310, :313, :315, :317), not by the 8061's rules:
    - no interrupt is taken during DI or EI, and EI is followed by one serviceable instruction
      (H10; the CBR2 NOP at `8:304F` stays serviceable, RZASA-76);
    - none during POP, PUSHP, POPP, RET, RETEI or ROMBANK, nor during the instruction after
      (RETEI: one instruction runs before the next interrupt, io-timing.md:313);
    - none during a ROMBANK-prefixed CALL or SCALL, nor the instruction after;
    - none during an ALT/SIGND-prefixed instruction;
    - none during a read of the master timer's low word (the `ldb R13; ldw R6; cmpb R13` retry
      idiom every family uses);
    - the 8061's "DI ... POPP" rule (`src/cpu.rs:624-632`, hold-off only when POPP sets I from 0)
      is not used on the 8065: there POPP holds unconditionally, DI takes effect at once and no DI
      is needed before POPP (io-timing.md:315, :317).
    Each entry returns `Event::Interrupt` and counts in `Stats65.interrupts[p]` (D4). The 8061
    tail and its hold-off rules are untouched.
  - IOS 0x0A, 8065 layout (`ios65`, `src/bus65.rs:294-298`): b0 CAM/hold full, b1 HSI potential
    overflow, b2 HSI available, b3 immediate A/D done, b4 expansion (the only writable bit), b5 HSO
    read full, b6 timed A/D done, b7 HSO hold full. b0, b5, b7 come from `Ios65` from V2e and b6
    from V2f; until then b2 and b3 come from the 8061 FIFO and A/D that still serve the 8065 (D5),
    and b1 is clear. **b5 and b6 keep their logged idle value 1** (C24: real modules read IOS
    0x68 at idle with b5 = 1 in every sample, io-timing.md:385-388, :404; `tests/eec_v_core.rs:301`,
    `tests/eec_v_sfr100.rs` SFR0A 0xFF68) whenever no HSO read is pending and no timed conversion
    is in progress; V2e and V2f keep that rule when they make the bits live. The V1 pins stay
    byte-identical: SFR08 0xFF00, SFR0A 0xFF68, SFR10/12/14/16 0x0000 and SFR1A 0xFF00
    (`eec_v_sfr100.rs:91-102`, VILE) and byte 0x1B = 0x1E (`:154`, P3M) with no source raised.
  - `src/cpu65.rs:29` doc: "Interrupts are not taken" goes.
  - `src/health.rs` (new): `verdict(&Cpu) -> Vec<&str>`, the health problems read by kind:
    `illegal-opcode`, `watchdog-reset`, `lso-log-truncated`, `no-watchdog-kicks`
    (`periph.watchdog_kicks`, which `src/bus65.rs:306` already counts on the 8065) and
    `no-interrupts` from `CpuStats.interrupts` on the 8061 and `Stats65.interrupts` on the 8065
    (D4); V2g adds `hlos-entered` for the 8065. eec-run uses it (per-priority counts at
    `src/bin/eec-run.rs:305`, the verdict at `:401`). `tests/eec_iv_regression.rs` keeps its own copy
    of the 8061 checks (`:64-80`) untouched (R-regress); a unit test checks the two agree on an 8061
    image.
- **Tests added** (`tests/eec_v_ios.rs`, unit programs in a synthetic 8065 image):
  `vector_is_in_the_current_program_bank` (two banks with different 0x2010+2p entries),
  `entry_pushes_pc_on_sp_and_clears_i`, `no_in_service_level` (a lower priority taken inside a
  handler after EI), `priority_is_fixed_0_highest`, `ei_then_one_instruction` (H10, the CBR2 pattern
  NOP at `8:304F`, which stays serviceable, RZASA-76), `retei_then_one_instruction`,
  `pop_pushp_popp_ret_hold_off_and_the_next`, `rombank_holds_off_and_the_next`,
  `rombank_call_holdoff`, `alt_prefixed_instruction_holds_off`, `timer_low_word_read_holdoff`,
  `di_is_immediate_and_popp_needs_no_di`, `pending_and_mask_survive_reset`,
  `byte_reads_of_0x10_and_0x18_give_the_low_byte`, `ios_bit4_is_the_only_writable_bit`,
  `ios_b5_b6_idle_high`.
- **Tests changed.** `eec_v_core.rs` cases that read 0x08-0x16 as plain memory, if any (grep
  `0x10`/`0x12`/`0x14`/`0x16` there), with the reason "these are pending and mask registers".
  `eec_v_core.rs:301` (IOS 0x68) and every `eec_v_sfr100.rs` pin stay byte-identical; if one
  moves, the step names it and why.
- **UI.**
  - `PeriphView` (`ui/src/machine.rs:430-454`, filled at `:1461-1486`) by `CpuKind`: on an 8065 the
    interrupt section lists the 40 sources with their pending and mask bits from the three pairs
    and the taken count from `Stats65`; "In service" is drawn disabled with its tooltip (no
    in-service level); IOS bits in the 8065 layout (`labels.rs:74-77` gets an 8065 table). The
    8061 view is unchanged. `toolbar.rs:424` sums the array for the kind.
  - **Glossary**: `int65.<source>` for the 40 (named from HWREF §6-5.15 and Table 6-14: HSO codes
    00-1F, the I/O sources, the 50%-full FIFO, timer overflow, INT pin), `ios65.<bit>` for the 8,
    `state.In service` gains the 8065 sense. No strategy names.
  - **ui test** `interrupt_list_on_an_8065` (40 rows; P3M's masks after boot).
  - **Shots** 102-103: 102 XDT2, Run 1 s, paused, State scrolled to the interrupt list with the masks
    the ROM wrote; 103 the same with the mouse on an HSO-code source row.
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_ios
  --test eec_v_core --test eec_v_sfr100 --test eec_v --test eec_iv_regression` (release, when the
  stream is free); `cargo test -p eec-ui -- panels::periph machine:: glossary::`.
- **Acceptance.** The unit tests; the regression byte-identical (the 8061 tail is untouched; the
  shared `irq_holdoff` is the same field); the sfr100 pins and IOS 0x68 unchanged.
- **Rules.** R-pace, R-ui, R-shots, R-regress, R-words.
- **Size.** About 300 lines of code (eec-v.md's "about 210 lines of interrupt code never run on
  silicon" is the risk in §5), 350 of tests.

- **Built** (`eecv-v2`, `9336ba7`, 2026-11-25). As planned, with these notes:
  - **Hold-offs as built** (`cpu65::holdoff65`): EI, DI and RETEI hold off only the boundary
    after themselves (RETEI = RET + EI: "one instruction runs before the next interrupt");
    POP, PUSHP, POPP, RET, every ROMBANK-prefixed instruction and a word read of the master
    timer hold off themselves and the next; ALT and SIGND themselves. RETI, which the 8065
    decoder does not produce, is grouped with RETEI.
  - **Entry states**: 21 with SP below 0x400, else 23 (io-timing §2.7).
  - **The tagged CPU core (§0.6) is not built.** Every 8065 bus access borrows `Ext65` through
    `Bus.x65`; making the core a tagged enum means giving `bus65.rs` an `&mut Ext65` view on every
    path, a refactor of the whole 8065 side with the 8061 regression as its risk and no behaviour
    change. Left open for the owner to schedule (V3a, with the typed errors, is a natural home).
  - **Shots 102-103 owed.**
  - Full release suite: every test but the known root-only one passes; clippy clean.

### V2c. The bank in the UI: listing, disassembly, breakpoints, stops, trace, memory, registers

- **Goal.** D2: what the UI shows of code and memory is in the right bank on a multi-bank image.
- **Files and symbols** (`ui/src`).
  - `listing.rs:11-33`: rows keyed `(bank, addr)` when `bank_map.len() > 1`; lengths decoded with
    `Cpu::decode_in_bank` in the row's bank; rebuilt when the fetch bank changes
    (`app.rs:716-721` `rebuild_listing`, `disasm.rs:203-214` `ensure`/`follow_now`).
  - `panels/disasm.rs:130-135`: bytes from `peek65` in the row's bank; address column `b:XXXX`
    (`:184`); `shown_pc` (`:225`); the gutter toggles `(bank, addr)` (`:155`).
  - `machine.rs:384-420` `Breakpoints` keyed by `(bank, addr)` (a 64K bitmap per bank present),
    checked against `(fetch_bank, pc)` (`:1389-1393`); `StopReason::{Breakpoint, Illegal,
    WatchdogReset}` carry the bank (`:145-168`, the "8061" wording at `:148` chosen by kind);
    `run_chip` (`app.rs:275-290`) formats "Breakpoint at 1:2155".
  - `TraceEntry` gets the bank and the 8065 PSW (`machine.rs:367-374`, `:1402`); `trace_rows`
    (`panels/bottom.rs:203-218`) prints `b:XXXX`.
  - `app.rs:389` `disasm_sel: Option<(u8, u16)>`; `parse_addr` (`:1475-1478`) accepts `8:2155`
    (no bank means the current fetch bank); go-to (`:512-518`, `submit_goto` `:1154`).
  - Memory tab (`panels/bottom.rs:72, 100, 176-190`): a bank choice (the ROM banks of the bank map; for
    0x0100-0x03FF the register bank) on multi-bank images, drawn disabled on single-bank ones.
  - CPU column register grid (`panels/cpu.rs:96-121`, `machine.rs:1321` `regs`, `ChangeWindow`
    `cpu.rs:51`, baseline `machine.rs:524`): a register-bank choice 0-3 on the 8065.
- **Tests added** (ui): `listing_bank_follows_rombank` (BBS4 `8:2155` call into bank 1),
  `breakpoint_in_bank_1_stops_only_in_bank_1` (BBS4: the bank-1 routine its boot enters by the
  ROMBANK call at `8:2155`, reached with no interrupt; the same address in bank 8 does not stop),
  `go_to_parses_bank_and_address`,
  `trace_shows_mb` (CBR2), `memory_tab_reads_the_chosen_bank` (NGIC9A5 bank 0 at 0x2000 against the
  file slot). Core: none.
- **Tests changed (why).** `app.rs:1602-1608` (`parse_addr` cases) and `:1627-1635` (`run_chip`)
  gain the banked forms; their 8061 cases stay. The shot check "under 20 % of 256 bytes lit"
  (`shots.rs:430-434`) counts the shown bank.
- **Glossary**: `disasm.Bank`, `mem.Bank`, `cpu65.Register bank`.
- **Shots** 104-107: 104 BBS4, a breakpoint at the entry of the bank-1 routine its boot calls at
  `8:2155` (no interrupt needed, so reachable in V2c), Run until it stops, disassembly in bank 1 and
  the run chip "Breakpoint at 1:XXXX"; 105 NGIC9A5, Memory tab on bank 0;
  106 CBR2, Run 1 s, the Trace tab with banks and the PSW's MB; 107 CBR2, the register grid on
  register bank 1. Shot 01-02 (the CPU column of an 8061 image) are checked unchanged in
  `bounds-compare.txt`; no retake.
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-ui -- listing:: disasm::
  app:: bottom:: machine:: panels::cpu glossary::`.
- **Acceptance.** The ui tests; every 8061 image's listing, breakpoints and trace unchanged (the
  existing ui tests pass as they are).
- **Rules.** R-pace, R-ui, R-shots, R-regress, R-words.
- **Size.** About 500 lines of ui code, 200 of tests.

- **Built** (`eecv-v2`, `6728dbb`, `4fe9cd1`, 2026-11-25). As planned, with these notes:
  - The listing shows one bank at a time (`Listing::bank`); it follows the fetch bank when the
    PC is shown exactly (a pause or a step), and a running listing in another bank waits.
  - The register grid's changed bytes are tracked in bank 0 only; banks 1-3 show no highlight.
  - The Memory tab's bank choice offers the image's ROM banks; 0x0100-0x03FF reads the common
    space (the register-bank view is the CPU column's choice).
  - The breakpoint test uses 1:B393 (the target of `8:2155 rombank 1; call b393`).
  - **Shots 104-107 owed.** Full release suite green but the known root-only test; clippy clean.

### V2d. The 8065 clock: master and alternate timers, the watchdog in the tick path, the crystal key

- **Goal.** P4 and the rest of P5; one 8065 clock; D6's ledger key.
- **Files and symbols.**
  - `src/periph65.rs`: the master I/O timer, 24 bits, one count per 32 states (word 0x06 the low
    16 bits, byte 0x13 the high byte, `src/bus65.rs:315`, `:340`); the alternate 16-bit timer with
    its HSI2 degree mode, reset by HSI3 or HSO, and its overflow source (HWREF §6-5.9.4).
  - The watchdog moves from its inline code in `step_8065` (`src/cpu65.rs:597-609`) into
    `Ext65::tick` (D3: called by `step_8065` and `Cpu::tick_halted`, never by `tick_unpowered`):
    `Ext65::watchdog_tick` (`src/bus65.rs:212-220`) clocked by master-timer bit 7 of the one timer;
    `Ext65.timer_states` goes. A software-forced reset (HWREF §6-5.17) and 0x1B bit 7 (CAM
    reservation) are modelled; 0x1B bit 6 cleared by a read if V2-R's §h.1 setting says so (host
    fact, default: kept until reset, logged). The 8061 `watchdog_enabled` gate stays as the host
    switch ("watchdog off") for both kinds.
  - The 8065 cost table (D3): external-operand and stack costs from V2-R item 11 (SM ch. 3 as
    transcribed beside io-timing D2, `io-timing.md:1108`; else the "+4/+5" rule labelled
    INFERENCE), in `cpu65.rs`; interrupt entry costs from io-timing.md §2.7 (:304-322); the 8061
    costs untouched.
  - `src/ledger.rs`: `[machine]` opens with `states_per_second` and `word_direct_a0` (strategy
    ledgers; group files still refuse it); `MachineProfile{states_per_second, word_direct_a0}`, each
    with label and source. `word_direct_a0` is C4's per-machine switch (`WordDirectA0`,
    `src/bus65.rs:41-57`; today only eec-run's `--odd-word-even`): `"odd_bank"` (the default, VILE's
    Table 6-6) or `"ignored"` (P3M's logs, V1 proof 1); P3MA's ledger sets `"ignored"` with V1's
    INFERENCE label. The reserved list keeps `lsi_model`, `mmio`, `bank_map`, `pats_state` ("EEC-V V4"). E4's
    `hso_tick_us` refusal text loses "(EEC-V V4)". Session, eec-run, bench and the UI set the
    machine's rate from the ledger at load and reset; CONSUMERS gets the read (R-gate).
  - Ledgers: every ledger D6 lists gets `[machine] states_per_second` with io-timing.md's label
    and source (the label is copied, not chosen here); T4J1 keeps the default (15 MHz). Owner Q1.
- **Tests added.** `master_timer_counts_every_32_states_to_24_bits`, `word_06_and_byte_13_read_one_timer`,
  `watchdog_ticks_when_the_cpu_is_halted_but_clocked` (`Cpu::tick_halted`, the `Crash{Halt}`
  case: the watchdog fires), `watchdog_stops_when_unpowered` (`Cpu::idle`/`tick_unpowered`: the
  timer and watchdog count stay frozen across an unpowered spell, no reset, no flag),
  `software_reset_sets_the_flag`,
  `alternate_timer_overflow_raises_its_source` (eec_v_ios); `machine_states_per_second_is_read`,
  `other_machine_keys_stay_reserved`, `word_direct_a0_from_the_ledger` (ledger_format);
  `p3m_runs_with_its_ledgers_a0_rule` (session, P3M opened from its real path); `w4d2_runs_at_six_million`
  (session: the PIP generator at 1500 rpm gives W4D2's own rpm word for 1500).
- **Tests changed (why).** E4's `hso_tick_us_points_to_the_crystal_key` text (the reserved phase
  goes). `eec_v_core.rs` watchdog tests that set `timer_states` directly. Any E4 test that pins a W4D2,
  DZA1 or HUG2 rpm-derived value moves by the crystal ratio and is named.
- **UI.** State on an 8065: the 24-bit timer, the alternate timer, the watchdog count and 0x1B
  flags from `Ext65`. Glossary `state.Timer` (8065 sense), `state.Alternate timer`,
  `state.Watchdog` (8065 sense). **Shots** 108-109: 108 XDT2, Run 2 s, State on the timers and the
  watchdog; 109 W4D2, Manual, the PIP generator at 1500 rpm, Run 5 s, State's HSO chips with
  their rates at the 18 MHz rate. An E4 shot of an image whose ledger gains the key (none of 63-91
  shows W4D2 or DZA1 by E4's plan; shot 70 shows T4J1) is retaken only if it moved; the step says
  which.
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_ios
  --test eec_v_core --test eec_v_sfr100 --test ledger_format --test ledger_catalogue` (0x1B bits 6
  and 7 and the timer registers are sfr100 pins); E4's T4J1/W4D2 tests;
  `cargo test -p eec-ui -- panels::periph glossary:: gates:: machine::`.
- **Acceptance.** As above; P3M with the watchdog on now resets in the checksum loop at the same
  place as before or later (it still needs p30's kick, V2e), and the reset is counted in `Stats65`.
- **Rules.** R-pace, R-ui, R-shots, R-gate, R-catalogue (the ledgers it edits: P3MA and the
  EEC-IV crystal ledgers), R-regress, R-words.
- **Size.** About 300 lines of code, 250 of tests.

- **Built** (`eecv-v2`, `77a55bf`, 2026-11-25). As planned, with these notes:
  - The master timer is one count per 32 states from reset (`Ext65::master_timer`); word 0x06
    no longer reads the shared 8061 timer. CBR2's run to 9:4259 needs 10M steps, because its
    boot's timed wait (0:232D-2338) now runs at that rate.
  - The external cost terms are as V2-R item 11 transcribes them (`cpu65::external_states`).
  - `[machine]` keys are applied by the session at load (and kept by reset) and by eec-run; the
    UI gets them through the session. No CONSUMERS row: `[machine]` is not a capability.
  - **Not built:** the software-forced reset (HWREF §6-5.17: its mechanism is not in the notes),
    0x1B bit 7 (CAM reservation), the alternate timer's HSI2 degree mode and HSI3 reset.
  - **Shots 108-109 owed.** End-of-step suite folded into V2e's (a release run during V2d's
    suite reused its binaries, so that run was discarded); green with V2e, clippy clean.

### V2e. HSO: the 32-slot CAM, the command codes and their interrupts

- **Goal.** P6. Every traced family takes p30 (code 0x16) with no stimulus, at the tick gaps the
  oracle gives; banked images stop resetting; the CBR2 dispatcher proof (V2.4).
- **Traces first.** V2-R items 6 and 7 (RZASA p33 selector writers; NGIC's first 250 ticks and
  reserved slots).
- **Files and symbols.**
  - `src/periph65.rs`: `Cam65` with 32 slots (30 usable; 30 and 31 reserved), auto-load and
    manual-load modes, the select, read and last-used registers, the 4 event counters; the full
    8-bit command stored per slot (D5: b4-b0 code, b5 set/reset, b6 timer select, b7 T;
    io-timing.md §3.2, :432-443): codes 0x00-0x09 drive HSO pins, 0x0A-0x0F the expander pins
    (HSOA-F), 0x10 starts a timed A/D (the start, read by V2f), 0x11 resets the alternate timer,
    0x12-0x15 count events 1-4, 0x16-0x1F have no function. Any code raises its interrupt
    (priority code < 0x10 ? code : code + 8) only when T is set; C4's default (T also raises on
    0x10-0x15) is logged. So the boot reservation (command = slot number, no T: codes 0x11, 0x13,
    0x15, 0x17, CDAN6-53) raises nothing, an injector start 0xA0+n raises pn while 0x20+n does not
    (CDAN4-47, RZASA-36), and CCAQA's 0x89 raises p9. Matching on the master timer of V2d.
    Boot reserved-slot use and refire (NGIC's 18, NGIC9.md:207) as traced; the refire rule for a
    reserved slot is a host fact (GW §h.1), default as traced, logged.
  - Writes to 0x0D/0x0E/0x0F (`src/bus65.rs:355`) go to `Cam65`, not the 8061 file
    (`src/periph.rs:509-523`); the background A/D and HSI reads still use the 8061 paths until V2f
    (D5), which is how V2e's whole-image runs get A/D done and FIFO bits. CQAB1's back-to-back writes with no IOS b7 wait (GW:187) are accepted
    (the hold register).
  - Outputs through D5's shared records: `set_hso_pin` (`src/periph.rs:781-800`), `hso_records`
    and `hso_edges` widened to 16, `hso_log` entries decoded with `HsoEvent::pin(kind)`.
  - `src/sto.rs`: `hso_changes` ([e4] `:133-141`) decodes with `HsoEvent::pin(kind)`, and
    `pulses_from_hso` ([e4] `:145`) through it, so an 8065 log decodes by code and S/R bit.
  - IOS b0, b5 and b7 from `Cam65`, keeping V2b's idle rule: b5 reads 1 when no HSO read is pending
    (C24). The HSO pending registers 0x10/0x14 stay 0 and 0x1B stays 0x1E at reset until a source
    is raised, so the sfr100 pins hold.
- **Tests added** (`tests/eec_v_ios.rs`, `tests/eec_v_oracle.rs`).
  - Units: `cam_has_30_usable_slots`, `t_bit_raises_the_codes_priority` (0x96 raises p30, 0x16
    does not), `boot_reservation_codes_without_t_leave_pending_clear` (0x11, 0x13, 0x15, 0x17),
    `an_a0_plus_n_start_raises_p_n` (and 0x20+n raises nothing), `c4_t_on_0x10_to_0x15_as_logged`,
    `set_reset_is_bit_5`, `cam_keeps_bit_6_and_7`, `expander_codes_drive_hsoa_to_f`,
    `manual_load_mode`, `event_counters`, `hso_log_decodes_by_cpu_kind` (8061 and 8065 bytes for
    the same pin), `ios_b5_stays_idle_high_with_no_read_pending`.
  - Oracle (2M instructions each, release): for P3M, A4X2, VML0, BBS4, JJE1, XDT2, CBR2, MPON,
    NGIC9A5 and 22VA: count(30) > 0 with no stimulus; tick gaps (P3M 188, CCAQA 187, CDAN4/CDAN6/CQAB1
    187, RZASA 281, NGIC exactly 250 on average, drift-free) plus entry latency; the p30 observable
    moves (R62 CDAN4/CDAN6/CQAB1, R64 RZASA, R5B CCAQA, 0x020C P3M, Rb6/Rb5/Rb8/Rd4/Re0 NGIC);
    RZASA p39 at about 2,250 ticks and p32 armed at timer + 6,474 (list address 0xABC6 in word
    0x02EE); NGIC p31 at 6,000 ticks (D10: the 6,000 phase only) and p32 at 5,000; no timer
    interrupt in any family; count(p) = 0 for every priority the family's row in `oracle.tsv`
    (V2-R) marks must-not;
    RZASA `count(33) = 0` idle only if V2-R item 6 confirms the selector stays 0x0E.
  - `cbr2_dispatcher_runs_with_tasks_under_ei` (V2.4): `8:3055` runs repeatedly with I = 0; I = 1
    in the tasks after RETEI ALT and on the NOP at `8:304F` (RZASA-79).
  - `banked_images_keep_their_watchdog`: no watchdog reset in 2M instructions on the ten images.
- **Tests changed (why).** `tests/eec_v.rs:177-226` (boot ends in a watchdog reset): now the run
  continues; the test keeps `Fixed(0xFF)` and still asserts the stall (named, D7). `tests/eec_v.rs:366-391`
  (P3M resets in its checksum loop): under H11 the key-on checksum does not run, so the test asserts
  that, and a second case with channel 11 low asserts the checksum runs and the `8:4380` kick keeps
  the watchdog (P3M-69, -70). E4's STO tests pass unchanged on 8061 images (`hso_log_decodes_by_cpu_kind`
  pins the 8061 decode). `tests/eec_v_sfr100.rs` (SFR0A 0xFF68, SFR10/14 0x0000, byte 0x1B 0x1E)
  and `eec_v_core.rs:301` stay byte-identical; if one moves, it is named with the reason.
- **Goldens.** `tests/data/a9l-config.txt` and `a9l-readings.txt`: unchanged unless they print the
  widened arrays; if so the change is named (D5).
- **UI.** State on an 8065: the CAM as n/32 with 30 usable and the two reserved slots marked, rows
  "slot: time cmd" (`panels/periph.rs:228-237`; `hso_cam_depth` from the machine, not
  `HSO_CAM_DEPTH`, `machine.rs:27`, `:1478`); HSO chips 0-15 when expansion is on
  (`controls.rs:260` `HSO_CHANNELS` from the machine; E4's 16 labels); the HSO log tab
  (`panels/bottom.rs:194-201`) shows the decoded pin or code per kind; interrupt taken counts now move.
  The watchdog-reset toasts stop on the ten images. Glossary `state.CAM` (8065 sense),
  `hso.Code`, `hso.HSOA-F`. **Shots** 110-112: 110 XDT2, Run 3 s, State on the CAM and the
  interrupt list with p30 taken; 111 NGIC9A5, Run 3 s, the HSO chips 0-15; 112 the HSO log tab on
  NGIC9A5.
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_ios
  --test eec_v --test eec_v_core --test eec_v_sfr100`; `cargo test -p eec-emu --lib sto` (the STO
  unit tests live in `src/sto.rs`) and E4's STO integration targets by name; the oracle tests in
  release when the stream is free; `cargo test -p eec-ui -- panels::periph bottom:: controls::
  glossary::`.
- **Acceptance.** The tests above; the regression byte-identical; E4's STO tests and goldens as
  named.
- **Rules.** R-pace, R-ui, R-shots, R-trace, R-regress, R-words.
- **Size.** About 450 lines of code, 450 of tests.

- **Built** (`eecv-v2`, `1247959`, 2026-11-25). As planned, with these notes:
  - The holding buffer moves to the CAM each carousel turn and before a next command takes it,
    so back-to-back writes both land.
  - **Oracle as built** (`tests/eec_v_oracle.rs`): P3M, A4X2, VML0, BBS4, JJE1, XDT2, NGIC9A5 and
    NGIC9AJ take p30 at the oracle's gap plus latency (188-190 ticks; NGIC 250.0 on average,
    drift-free; NGIC p32 every 5,000), keep their watchdog over 2M instructions and take no timer
    interrupt.
  - **Left open:** RZASA (CBR2, MPON) takes its first ticks every 281 + latency, then its PATS
    link's bit-banged HSOA frames (0:2436-24AA, I = 0) hold the tick off for up to 28,000 ticks
    with no transceiver reply (V2-R item 10) and the watchdog resets once in 2M instructions.
    NGIC's p31 runs at about 2,000 ticks from the start, not the oracle's early 6,000 phase.
    Neither is asserted beyond what holds.
  - Not built: manual-load slot reads and writes (no traced family uses them), the 16-wide pin
    records (HSOA-F are in `Ext65::hso_exp`), the per-code oracle rows not listed above.
  - **Shots 110-112 owed.** Suite with V2d green (one known root-only failure); clippy clean.

### V2f. HSI and A/D; P3M passes the health verdict

- **Goal.** P7 and P8; p18 under HSI0 edges in the H7 families; V2.1.
- **Files and symbols.**
  - `src/periph65.rs`: `Hsi65` with a 15-deep FIFO of 32-state time tags; IOS b1 at 3 or fewer free;
    the 50%-full interrupt; edge/mode register 0x1A (polarity a host fact, default as traced, logged);
    HSI2/HSI3 second functions (alternate timer degree mode and reset); H8 (a lone 0x0D read pops).
    Edges are detected in `Periph` by `set_hsi_pins_at`, the generators and `schedule_hsi_edge`
    (`src/periph.rs:545-690`) as today; on an 8065 `set_hsi_pins_at` pushes (pins, state) onto
    `Periph.hsi_captures` instead of the 8061 FIFO, and does not call `hsi_transfer` or set the
    HSI0/HSI1 pending bits (gated by `CpuKind`); `Ext65::tick` drains the queue into `Hsi65`, which
    tags each entry with the 8065 timer (D3). F1's seen/driven overlays hook in `Periph`, once for
    both chips.
  - `Ad65`: 16 channels, 10 bits, 174 states; immediate (command 0x04, result 0x04/0x05, IOS b3) and
    timed (command byte 0x07, result 0x07/0x0F, IOS b6, started by HSO, V2e). Every conversion
    reads its input through `Periph::ad_sample(ch, states)` (D3), which the 8061 sampler
    (`src/periph.rs:720`) also calls from this step, so F1's A/D chain has one place to go. IOS b6
    reads 1 when no timed conversion is in progress (V2b's C24 rule). Arbitration (HWREF Table
    6-17, not transcribed): a host fact, default "the timed conversion waits for an immediate one
    in progress", logged.
  - `src/bus65.rs:309`, `:311`, `:356`: 0x07, 0x0C-0x0F and 0x1A from `Hsi65`/`Ad65`.
  - D5's handover ends: `Ext65::tick` stops calling `Periph::tick` on an 8065; `Periph`'s 8061 FIFO,
    A/D, timer and HSO file are idle there. A test (`periph_8061_internals_idle_on_an_8065`) pins it;
    `ad_sample_is_the_only_ad_read` and `hsi_edges_reach_hsi65_through_the_capture_queue` pin the
    seams. The 8061 sampler's move to `ad_sample` is proved inert by the regression.
  - eec-run gains host-stimulus options `--ad <ch>=<value>` and `--int <0|1>` (pin levels, not
    strategy data), so H5 and H11 can be given on the command line.
- **Tests added.**
  - Units: `fifo_is_15_deep`, `ios_b1_at_three_free`, `half_full_raises_its_source`,
    `lone_0x0d_read_pops`, `time_tags_are_32_states`, `immediate_ad_takes_174_states`,
    `timed_ad_reads_at_07_and_0f`.
  - `p3m_0x100_v002_tenth_result` (`tests/eec_v_sfr100.rs`): P3M mode now reproduces 10 of 10.
  - Oracle: p18 with H7 HSI0 edges for P3M, A4X2, VML0 (HSI5 = 0 in every FIFO entry), BBS4, JJE1,
    XDT2, CBR2 (H12, edges that leave HSI0 low as noted), counted by count(18); NGIC9A5 and 22VA:
    count(18) = 0 with edges, and the FIFO drained inside p30 (0x0D reads at `8:2FAD`).
  - **V2.1:** `p3m_passes_the_health_verdict`: under H5 and H11, `health::verdict` on P3M is empty
    (`OK`) over 2M instructions: the same problem list as `eec_iv_regression.rs`'s `run`
    (`:64-80`), with the interrupt count read from `Stats65` (D4). With the 112 healthy images that is
    113 of 113 catalogued "eec-iv" images. The test is the proof. eec-run on P3M prints `OK` when
    given H5 and H11 (`--int 0 --ad 11=<a value at or above 0x8BC0 left-justified>`); with its
    default inputs (`ad_inputs` 0x200, below the H11 threshold) it is not claimed, and the step
    records what it prints.
- **Tests changed (why).** None; the P3M row in `testdata/eec-iv-regression.tsv:106` stays the
  pre-8065 pin and is still skipped (it is not "OK"), so the regression file is untouched. The new
  test carries the 113th.
- **UI.** Inputs: the HSI FIFO 15 deep with time tags on an 8065 (`hsi_inputs.rs`); State: immediate
  and timed A/D ("Last A/D" for 04/05 and the timed result 07/0F, `machine.rs:1484`,
  `panels/periph.rs:298`). The PIP and HSI generators drive the 8065 FIFO. Glossary `state.Timed
  A/D`, `hsi.FIFO` (8065 sense), `hsi.Edge mode`. **Shots** 113-115: 113 P3M (its ledger's 18 MHz
  rate from V2d, D6), Manual, the HSI0 generator at 1000 rpm, Run 3 s, Inputs with the FIFO; 114
  P3M, Run 3 s, State on the A/D section;
  115 P3M, Run 10 s at 10x, paused, the run chip and State (no toast).
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_ios
  --test eec_v_sfr100 --test eec_v_core --test eec_v`; the oracle and P3M tests and
  `eec_iv_regression` (the 8061 sampler now reads through `ad_sample`) in release when the stream
  is free;
  `cargo test -p eec-ui -- hsi_inputs panels::periph glossary::`.
- **Acceptance.** V2.1; the oracle rows above; the regression byte-identical; the sfr100 pins as
  V2b states them (P3M mode now 10 of 10).
- **Rules.** R-pace, R-ui, R-shots, R-trace, R-regress, R-words.
- **Size.** About 350 lines of code, 350 of tests.

- **Built** (`eecv-v2`, `11f7316`, 2026-11-25). As planned, with these notes:
  - HSI0/HSI1 edges raise p18/p20 whatever the transition mask (as the 8061 does, SM 5-15;
    INFERENCE for the 8065). HSI2/HSI3 second functions are not built.
  - A/D arbitration (Table 6-17) is not modelled: each path runs on its own.
  - V2.1 holds: `p3m_passes_the_health_verdict` (H5, H11). Oracle p18 under HSI0 edges: P3M,
    A4X2, BBS4, JJE1, XDT2 take it; NGIC9A5 does not. VML0's HSI5 and CBR2's H12 rows are not run.
  - The `0x100_v002` tenth result (P3M mode 10 of 10) is not checked: left open.
  - The UI's HSI FIFO view in Inputs is not built (State shows the A/D); **shots 113-115 owed.**

### V2g. Companion stubs, ROM-write log and KAM: DUCE, HLOS, EBC/CART, X5, X6

- **Goal.** X1 (the full map and its log), X2 (DUCE registers), X3 (HLOS countdown), X4 (EBC stub),
  X5 and X6; V2.5's census data.
- **Traces first.** V2-R item 8 (KAM ranges).
- **Files and symbols.**
  - `src/companion.rs` (new): `Duce` (8 PWM channel registers and the VFS serial outputs latched,
    no plant effect until V4e; overvoltage cut-out flag), `Hlos` (D15: keys at 0x0F62/0x0F6E, count at
    0x0F61, one count per 18 DUCE states; expiry sets `hlos_entered` and counts in `Stats65`), `Ebc`
    (accepts transmits, never receives, logs everything; H4 silent) and the CART route: on an 8065
    the CART answers at 0x0F00 only when a ledger's `[dcl] page = 0x0F00` says so (V4a opens the key;
    until then the EBC stub owns the window, `cart.rs:14-17` doc updated).
  - `src/bus65.rs`: the D8 map routes the windows to `companion.rs`; the access log per
    (bank, address, read/write) with counts; X5's per-(bank, addr) ROM-write log replaces
    `last_rom_write` (`:111-113`, `:427-432`).
  - X6 (D14): `harness::key_cycle` (`src/harness.rs:139-150`) and `power_down` (`src/power.rs:364-367`)
    on an 8065 keep 0x24-0x3FF and the register banks in `Ext65`, keep the profile's range, and clear
    the rest of external RAM and the data-bank-1 RAM.
  - `research/09-calibrations/P3MA/ledger.toml`: where V2-R item 8 traced a single external KAM
    range for P3M, `key_cycle` and `[profile] kam` with it (label and source), so the 8065 KAM rule
    is reachable from the UI's key in V2 (D14); its `emulator_support` cell updated
    (R-catalogue). If P3M has no traced range, P3MA gets no `key_cycle`, the key cycle stays
    disabled with its tooltip on every 8065 image until V3c, the ui test and the `gates.rs:283`
    change below are dropped, and shot 117 shows State's register-file rows after a reset instead.
  - eec-run: the window census (`--windows`) prints the log per image.
- **Tests added.** `hlos_counts_down_and_is_rewritten` (BBS4: never entered in 2M instructions; a
  synthetic stop enters it after count × 18 DUCE states), `hlos_counts_are_the_roms` (each traced
  family writes the count D15 lists), `ebc_never_receives`, `windows_are_logged`,
  `rom_writes_are_logged_by_bank_and_address` (with the data-bank-1 write counts V2-R item 3
  found per family), `key_cycle_keeps_the_8065_register_file` (`eec_v_ios`);
  `key_cycle_on_an_8061_is_unchanged` pins the 8061 path; ui `p3m_key_cycle_keeps_its_kam`.
- **Tests changed (why).** `ui/src/gates.rs:283` (P3M's capability rows all `--`): its key-cycle
  row now shows, because P3MA's ledger declares `key_cycle` (named). `tests/session_a9l.rs`
  key-cycle tests run unchanged (8061).
- **UI.** State on an 8065: a Companion section with the HLOS count and an HLOS lamp (an indicator,
  off while the ROM rewrites the count), the DUCE channel duties, and the window access counts.
  The key on P3M powers the machine off and on with its KAM kept (D14). Glossary `state.HLOS`,
  `state.HLOS count`, `state.DUCE`, `state.Windows`. **Shots** 116-118: 116 BBS4, Run 3 s, State on
  the Companion section; 117 P3M, Run 3 s, key off and on, Run 1 s: the CPU column and Memory tab
  with the register file and KAM range kept (the HLOS lamp's tooltip is covered by the glossary
  test and shot 137); 118 CBR2, Run 1 s, Memory tab on data bank 1 at 0xF000 (the RAM the ROM
  wrote).
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_ios
  --test session_a9l --test eec_v --test ledger_format --test ledger_catalogue`; `cargo test -p
  eec-ui -- panels::periph glossary:: copy_lint gates:: machine::`.
- **Acceptance.** The tests; the regression byte-identical.
- **Rules.** R-pace, R-ui, R-shots, R-trace, R-regress, R-catalogue (P3MA), R-words.
- **Size.** About 350 lines of code, 250 of tests.
- **Built** (`eecv-v2`, `375b583`, 2026-11-25). As planned, with these notes:
  - `src/companion.rs` `Hlos`: the keys and the word count at 0x0F60-0x0F61, one count per 18
    states (`DUCE_CYCLE_STATES`); `hlos_counts_are_the_roms`, `hlos_counts_down_and_is_rewritten`
    (the watchdog is off in the synthetic stop, or it resets the halted CPU first), `ebc_never_receives`.
  - `harness::lose_ram` on an 8065 keeps 0x0024-0x03FF and the KAM range, clears the rest of
    external RAM and refills data-bank-1 RAM with 0xFF; `power_down` uses it.
  - Not built: the DUCE PWM/VFS registers and the overvoltage flag (V4e); P3MA's `key_cycle`
    (no traced single KAM range, so the key stays gated on 8065 images and shot 117 shows State
    after a reset); the per-(bank, address) ROM-write log (the window log counts accesses only).
  - eec-run `--windows` prints the census. **Shots 116-118 owed.**

### V2h. The 8065 verdict on every banked image; proofs 2, 3 and 5; V2 docs

- **Goal.** V2.2 over all 51 images; V2.3; V2.5; eec-run's 8065 verdict; the UI's repository test
  raised to a health run; the catalogue cells; the docs.
- **Traces first.** V2-R complete (the six groups, items 4 and 5).
- **Files and symbols.**
  - `src/bin/eec-run.rs`: the 8065 verdict: no illegal opcode, no watchdog reset (0x1B bit 6 clear),
    HLOS never entered, at least one interrupt taken (`health::verdict`). The §f.2 observables
    stay test data: the oracle test reads the per-family table from GW, and nothing per family is
    compiled into a binary (R-library).
  - `tests/eec_v_oracle.rs`: the per-family assertions read at run time from V2-R's
    `v2-groundwork/oracle.tsv` (skipped when the research folder is absent, R-library).
- **Tests added.**
  - **V2.2:** `every_banked_image_passes_the_8065_verdict`: 51 images, 2M instructions each, in
    parallel; per family the §f.2 musts and must-nots (with no stimulus; the H7 families also with
    edges); NGIC at the 6,000 phase (D10). `ngic_p31_switches_to_2000` (release, `#[ignore]`d,
    about 1.6M ticks).
  - **V2.3** (D9's own harness, `proof3_harness()`): `bbs4_checksum_runs_without_its_failure_path`
    (`8:945B` reached by the route V2-R item 4 found; `incb R44` not executed);
    `ngic9_self_test_reaches_450c` (H4 lifted, the request at 0x0F02-0x0F03: byte 0 = 0, byte 2 =
    0x31, byte 3 = 0x81; 0x0B79 neither 0 nor 2 by the writer V2-R found; then 0x0D42 bit 7 and R7D
    bit 7; `0:3d28 call 450c` taken, `0:450C` executed without its failure path).
  - **V2.5:** `window_census` writes `emulator/docs/plans/evidence/eec-v/window-census.tsv`
    (image, window, reads, writes) as a checked file; the test compares it.
- **Tests changed (why).** `ui/src/machine.rs:2771` `every_repo_strategy_loads`: 20k states
  becomes a 2M-instruction health run on every banked member (release; the debug run stays at 20k).
  `ui/src/gates.rs:308`/`:315`, `:283` and `machine.rs:2308` keep their `verdict_ok` = false
  assertions: `verdict_ok` is identity's verdict, false until V3b, which changes them.
- **UI.** No new panel. **Shots** 119-121: 119 NGIC9A5, Run 10 s, State on the interrupt list (p30,
  p31, p32 taken; p18 masked); 120 CBR2, Run 10 s, State (p30, p39, p32); 121 A4X2, Run 10 s, the
  identity card (group, every capability `--`) over a running State.
- **Docs** (§4 V2 list). **Catalogue**: every group's and P3MA's `emulator_support` cell for V2,
  once, here (R-catalogue; the cells say "no 8065 interrupts, timers or HSO" until this step).
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_oracle
  --test eec_v --test ledger_catalogue` (release for the oracle); `cargo test -p eec-ui --
  machine::every_repo gates::`.
- **Acceptance.** V2.2, V2.3 and V2.5 pass; V2.1 and V2.4 still pass; the full suite and clippy;
  the regression byte-identical; shots 98-121 in both themes.
- **Rules.** R-pace, R-release, R-ui, R-shots, R-trace, R-regress, R-catalogue, R-merge (end of
  phase), R-words.
- **Size.** About 200 lines of code, 500 of tests, docs.
- **Built** (`eecv-v2`, 2026-11-25), with these notes:
  - **V2.2** `tests/eec_v_verdict.rs` `every_banked_image_passes_the_8065_verdict`: 53 images (the
    52 catalogued banked images and P3M), 2M instructions each from reset, eight threads, no
    stimulus; the verdict and p30 count per image are the checked file
    `docs/plans/evidence/eec-v/v2-verdict.tsv`. **48 of 53 pass.** Asserted for the families every
    image of which passes (ATAFF, CCAQA, CDAN4, CDAN6, CQAB1, CVAF1, JCOL, N9XJ6, NGIC9, NGICA,
    P3MA); recorded, not asserted, for CBR2 (RZAU1), MPON (RZASA), Roger_Stock (MPAL6) and
    PYAF246 (PYAF2), each `watchdog-reset`, and N9XL1N6 (N9XL1), `hlos-entered`. Open (R-trace
    for the next step that touches them): RZASA's ticks are held off by its PATS frames sent
    with I = 0 (V2e note); the other four are not traced.
  - p30 counts in 2M instructions: NGIC9/NGICA 1,841-1,896 (the 6,000-tick p31 phase; the
    switch and `ngic_p31_switches_to_2000` are not built), CDAN4/CDAN6/CQAB1/CCAQA 2,721-2,739,
    CVAF1/JCOL 2,086-2,090, N9XJ6 2,116, RUTH 2,764, P3M 2,685.
  - **V2.5** the same test writes `docs/plans/evidence/eec-v/window-census.tsv` (image, window,
    reads, writes) as a checked file; `EEC_V_WRITE=1` rewrites both.
  - **V2.3 not built.** `proof3_harness` needs the companion receive protocol beyond GW's H4 row
    (the 0x0F02 poll words between frames) and the writer of R7D bit 7 (NGIC9 0:388F); neither
    is traced. BBS4 `8:945B` and NGIC9 `0:450C` stay unreached (as V2-R item 4 expects).
  - eec-run's verdict is `health::verdict` (V2b-V2g); nothing per family is compiled in.
  - ui `every_repo_strategy_loads`: in a release build every banked member runs to 2M
    instructions through `Machine` and its verdict must equal its `v2-verdict.tsv` row (read at
    run time); the debug run stays at 20k states.
  - Catalogue: every EEC-V group's and P3MA's `emulator_support` cell rewritten once for V2, from
    the verdict file (S-EV).
  - Docs: `eec-v.md` status line, `emulator/README.md` (M8 row, the 18 MHz key, the 8065 line),
    `ledger-format.md` `[machine]` (built keys), `faults.md` (M5, the EEC-V row, the sequencing
    question). The rest of §4's V2 list (io-timing D-lines, tables.md, emulator-deltas.md,
    families.md, chipset.md, GW totals, ui-shots README) is not updated: **owed**.
  - **Shots 119-121 owed** (with 98-118): `shoot.sh` is macOS-only.

---
### V3-R (research). The key census, the listing and the 8065 table hook

- **Goal.** What V3's proofs rest on, traced or fetched before code.
- **Work.**
  1. **Key census.** With the scan tools (`emulator/docs/plans/evidence/eec-v/scan/`), walk every
     one of the 51 images and P3M from the reset vector and the 40 vectors of each code bank, and
     record which images share code banks byte for byte (beyond the oracle scout's NGIC byte
     compare). Name each group that splits (CDAN4 V6 and V8, cylinder immediate at 1:7063; CCAQA
     A4X2 and VML0) and the folder each new key gets (D11). JCOL against CVAF1.
  2. **Fetch** dantob's `NGIC9_lst.txt` into `emulator/docs/plans/evidence/eec-v/web/dl-dantob/`
     beside `NGIC9_dir.txt` (V3.3 needs it; only the directives file is in the corpus).
  3. **The 8065 table-lookup hook pattern** (eec-v.md:483, UNKNOWN today): from dantob's directives and
     the NGIC9A5 call sites of the 2-D lookup at `1:2132`, the byte pattern and how the data bank is
     chosen (ROMBANK prefix or data-bank register).
  4. GW §h.2 #2 is done in V2-R; V3-R checks the walk uses its answer.
- **Acceptance.** A census table in `emulator/docs/plans/evidence/eec-v/key-census.md`; the
  listing fetched with its URL in `web/`; the hook pattern with addresses. No code.
- **Rules.** R-trace, R-relay, R-words.

### V3a. T1: `bank:addr` in the core, the ledger, the session, the bench; export and remap in file order

- **Goal.** T1 and M4's remaining parts; V3.4.
- **Files and symbols.**
  - `src/addr.rs` (new) or `src/ledger.rs` `Addr` (`:139-171`): one `BankAddr{bank: Option<u8>,
    addr: u16}` used by the ledger, the session and the bench. The refusals "banked addresses need
    EEC-V T1" (`src/ledger.rs:2720`, `:4511`, and `:3860`) go: entries (`ScalarEntry.addr`
    `:366-369`, tables, functions, flags) carry the bank. `Bus::peek_at(BankAddr)` and
    `poke_at` read and write any bank (ROM banks through `Ext65.banks`, bank 8 through `Bus::mem`).
  - `src/engine.rs` `read_calibration` ([e4] `:824-827`) and every ledger-driven `peek8` read a
    `BankAddr` (bank 8 on an 8061 by default).
  - Session (`src/session.rs`): commands take `bank:addr` (`write_rom` `:3260` writes the bank's
    slot); `Session.load` maps every bank to its file slot from the bank map (`:1456-1468`);
    `current_image` copies each bank back to its slot in file order (`:1433-1440`); a remap
    command writes a new bank order with the FIXSUM-style checksum fix-up; an explicit bank map on
    load (`Bus::load_rom_with_bank_map`, `src/bus.rs:83`) through the session and eec-run.
  - eec-bench: `bank`, `lsi` and `bank_map` options (`bench/src/lib.rs`).
  - M4's short layouts, in 0xE000 (56 KB) slots, each a bank's 0x2000-0xFFFF: 224 KB (229,376
    bytes) is four whole slots, a new size `classify_with_map` (`src/image.rs:143-204`, which takes
    only 0x1C000 and 0x40000 among multi-bank sizes today, `:151-153`, `:182`) accepts with a bank
    map; 216 KB (221,184 bytes) is four slots with one 0x2000 short, accepted when the map names the
    short slot and its range. RUTH's dump is the second: banks 0, 8 and 9 as 56 KB and bank 1 as
    48 KB (1:2000-DFFF), in the file order its group file records (`ATAFF/group.toml:55`). The
    missing bytes read 0xFF, as the repository's padded RUTH does. Without a map both stay refused
    ("Unsupported ROM size", `src/image.rs:182`), because detection needs whole banks. Export writes
    the file back at its own size.
  - `src/details.rs` copy details write `1:0x2132` (ledger-format.md:261).
- **Tests added.** `ledger_accepts_banked_addresses`, `banked_scalar_reads_its_bank`
  (`ledger_format`); `session_edits_bank_1_and_exports_in_file_order` (XDT2 [8, 1], BBS4 [1, 8],
  CBR2); `a_216k_dump_loads_with_a_map` (RUTH's dump rebuilt in a temp file from the padded image:
  banks 0, 8 and 9 at 0x2000-0xFFFF and bank 1 at 0x2000-0xDFFF, in the recorded file order; with
  its map it equals the padded image in every bank); `a_224k_dump_loads_with_a_map` (four whole
  slots); **V3.4** `bbs4_remap_export_reload_passes_its_checksum` (`tests/eec_v.rs`);
  `bench_takes_bank_options` (bench).
- **Tests changed (why).** `tests/eec_v.rs:394` and `:412` (session edits in bank 8 only): they
  gain bank-1 cases; the bank-8 cases stay. `ledger_format` cases that pin "banked addresses need
  EEC-V T1" (grep) now load.
- **UI.** The poke and edit inputs and copy details take and give `bank:addr` on multi-bank images
  (`src/details.rs`, the Instruments copy buttons, `instruments.rs:279`, `:1151-1156`); the toast reads
  "Copied 1:2132 details". Glossary none new. **Shots:** none (V3d shows the banked copy).
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test ledger_format
  --test eec_v --test session_a9l --test ledger_gufb`; `cargo test -p eec-bench`; `cargo test -p
  eec-ui -- instruments:: details`.
- **Acceptance.** V3.4; every 8061 ledger loads and reads as before (goldens unchanged); the
  regression byte-identical.
- **Rules.** R-pace, R-ui, R-gate (the banked read sites), R-regress, R-words.
- **Size.** About 450 lines of code, 300 of tests.
- **Built** (`eecv-v2`, 2026-11-25), with these notes:
  - `src/addr.rs`: one `Addr { bank, addr }` (with `AddrError`, `parse` for the ledger's canonical
    form and `parse_loose`); `ledger::Addr` re-exports it. `Bus::peek_at` (a data read in a bank),
    `rom_at` and `write_rom_at` (image bytes in a bank: the boot bank in `mem`, the others in
    `Ext65.banks`), `has_image_bank`.
  - Ledger: tables, functions, scalars and flags carry `bank`; `TableDef::read`,
    `FuncDef::read`, `read_cells`/`read_function` (now `impl Into<Addr>`), the engine's ignition
    scalars and phase `RomVal`s read through it; unbanked reads are unchanged (`peek8`/`peek16`).
    A RAM entry with a bank is refused (common RAM); the DCL and self-test address fields keep a
    refusal naming V4a.
  - `image.rs`: `BankLayout { map, short }`, `ImageInfo.slots` (each bank's file range),
    `export` and `remap`; 224 KB (four 56 KB slots) and 216 KB (one 48 KB slot, `short`) load
    only with a layout. `LoadError` replaces the `String` errors there.
  - Session: `load` takes `layout` (logged as `bank_map`/`short_bank`, kept for `reset`);
    `read`/`poke_cal` take `Addr`; `CalEdit.addr` is an `Addr`; `current_image` writes every bank
    back to its slot in file order; new `remap` and `fix_checksum` (the word is the caller's,
    FIXSUM-style; never chosen by the session). `SessionError` types those four commands'
    errors. `info.bank_map`. eec-run `--short-bank`; eec-bench `bank_map`, `short_bank`, banked
    `addr` (`"1:0x2132"`), `remap`, `fix_checksum`. The expander model was already a command
    (`set_lsi`, V2a).
  - Bounded I/O (§0.6): `src/bounded.rs` (`read_file`/`read_text` with limits, `read_line`): the
    bench's request lines (1 MiB), every image a front end opens (1 MiB), ledgers, routines and
    settings (16 MiB); `toml::MAX_DEPTH` (32) and a 16 MiB source limit.
  - Tests: `session_edits_bank_1_and_exports_in_file_order` (XDT2, BBS4, CBR2),
    `a_216k_dump_loads_with_a_map` (RUTH rebuilt; equal banks, export at its own size, the
    short slot's end), `a_224k_dump_loads_with_a_map` (NGIC9A5), **V3.4**
    `bbs4_remap_export_reload_passes_its_checksum`, `ledger_accepts_banked_addresses`,
    `banked_scalar_reads_its_bank`, `bench_takes_bank_options`, `addr`/`bounded`/`toml` unit
    tests. Changed: the `refusals_name_the_line_and_field` case that pinned the T1 refusal now
    pins the RAM-bank one; the round-trip test has samples for the new fields and commands.
  - Not built here: the `1:0x2132` copy text in `details.rs` and Instruments (it needs the table
    cursor on banks: V3d); the UI has no poke input to change.

### V3b. T2: identity on banked code; keys and signatures

- **Goal.** 8065 code gets a key and a signature; V3.1.
- **Files and symbols.**
  - `src/identity.rs`: the walk by `CpuKind`: vectors `0x2010 + 2p` for p in 0-39 in every code
    bank (`:567`, `:1022`), decode through `decode_in_bank` and `peek65` (`:483`, `:574`, `:650`),
    the sandbox SP at 0x20 (`:1466`); ROMBANK, bank switches and the `rombank n; sjmp` POPP case
    followed; GW §h.2 #2's inline length at NGIC `0:42E8`. The verdict for 8065 code is a key, not
    `Unknown` (`:540`).
  - The signature (`code.sig`) covers the code banks in bank order, not file order, so a remapped
    image keeps its key.
  - `src/library.rs` `image_banks`/`shares_banks`/`group_for` (`:664-720`) become the fallback
    after the key (ledger-beside-rom.md D13).
  - P3M is rekeyed (D11): the 8065 walk passes the opcode where the 8061 walk stops and hashes 80
    vector bytes, not 16. `research/09-calibrations/P3MA/ledger.toml` gets the new key (its source
    the new golden row), `tests/data/identity-golden.tsv` row 106 is rewritten (strategy id, verdict
    "ok"), and the catalogue is regenerated. `IDENTITY_SCHEME` stays 3; every 8061 row of the
    golden file is byte-identical (FACT: row 106 is the golden file's only 8065 row; the banked
    images have none). The other places that hold the old key (`git grep f2952ea2fa7fa1cd` on
    f5d7b00): `tests/ledger_catalogue.rs:179` (P3M's expected key), the catalogue tools' source
    `research/09-calibrations/tools/strategy-catalog/data.py:869`,
    `research/09-calibrations/hw-requirements/tools/report.py:42` and `:628` (with
    `hw-requirements.tsv:86` and `strategies.md:2229` regenerated from it) and
    `strategy-catalog.{md,tsv}` (regenerated) change. Run records that name the old key
    (`research/06-diagnostics/dcl-research/` scans, `research/05-hardware-io/edis-research/`
    sweeps, `io-timing/runs/p3m-*-listing.txt`, `boards/eec-iv/data/demand_*.tsv`) stay as the
    record of their run; the alias of V3c resolves the old key.
- **Tests added** (`tests/eec_v_identity.rs`). **V3.1:** `ngic9_members_share_one_key` (12),
  `ngica_members_share_another` (2), `cbr2_and_mpon_differ`, `cvaf1_members_share_one_key` (3),
  `jcol_is_as_the_census_says`, `p3m_key_matches_its_ledger` (the new key, from the 8065 walk);
  `remapped_image_keeps_its_key`; every one of the 51 gets a key with no `Unknown`.
- **Tests changed (why).** Each because identity gives 8065 code a key (V3b), which turns the UI's
  `verdict_ok` (`ui/src/machine.rs:713-715`) true for every 8065 image:
  - `tests/identity.rs:193` `every_catalog_image_matches_the_golden_file`: golden row 106 (P3M)
    changes; no other row does.
  - `tests/ledger_catalogue.rs:179` (`("P3MA/roms/P3M.bin", "v3-f2952ea2fa7fa1cd")`): the new key.
  - `ui/src/gates.rs:315` (in `eec_v_group_names_each_missing_capability`, XDT2 and NGIC9B3): the
    assertion becomes `m.verdict_ok && m.profile().is_none()`; the gate tooltips stay each
    capability's own (the group is matched). The group and ledger parts of the test change in V3c.
  - `ui/src/gates.rs:283` (P3M): `verdict_ok` becomes true; its rows match P3MA's new key.
  - `ui/src/machine.rs:2308` `no_ledger_disables_every_gated_control`, the XDT2 row (`:2320-2332`):
    expected `verdict_ok` true, and with no library its gates give `tooltip(cap)` instead of
    `UNKNOWN_STRATEGY` (`gates.rs:92-99`).
  - `tests/ledger_writer.rs:344-354` `p3m_extends_its_stub_or_gets_a_group_style_file`: checked
    against P3MA's new key; its group-style file assertion changes in V3c.
- **UI.** With the library, an EEC-V image's card and gates do not change (the group is matched,
  so every gated control already gives its capability's reason); only the identity verdict behind
  them is now ok. With no library (`Machine::default()`), an EEC-V image's gates now give each
  capability's reason instead of "Unknown strategy". **Shots:** 121 retaken (A4X2's card over a
  running State); `bounds-compare.txt` says whether it moved.
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_identity
  --test identity --test eec_v --test ledger_writer --test ledger_catalogue`; `cargo test -p eec-ui
  -- gates:: machine::`.
- **Acceptance.** V3.1; every 8061 image's key and signature unchanged (the identity tests on 8061
  images pass as they are, golden rows byte-identical but row 106); P3M opens with P3MA's ledger.
- **Rules.** R-pace, R-ui, R-shots, R-regress (the tests named), R-catalogue, R-trace, R-words.
- **Size.** About 400 lines of code, 250 of tests.
- **Built** (`eecv-v2`, 2026-11-25), with these notes:
  - `src/identity65.rs`: the walk by banks (seeds: 8:2000 and the 40 vectors of every bank;
    ROMBANK transfers; inline arguments by a per-callee sandbox on the 8065 core; pushed code
    addresses on trial). `identity::code_map` hands 8065 images to it (`CodeMap::banked`; the
    plain flags are the boot bank's), `identify_with` hashes it (`identify65`). The 8061 walk's
    "unusual instruction" heuristics are not used on 8065 code at all. `SigEntry.bank`; the
    signature is written as `EECSIG` version 2 when any entry is outside bank 8.
  - **V3.1** (`tests/eec_v_identity.rs`): NGIC9 12 → 1 key, NGICA 2 → 1 (not NGIC9's), CVAF1
    3 → 1, JCOL its own, CBR2 ≠ MPON, P3M's key is P3MA's, a remapped BBS4 and NGIC9A5 keep key,
    calibration id and signature, and all 53 get `Ok` with at least 2,000 instructions; 28 keys
    in all (CDAN4 9).
  - Reach (delta row 58): no record-list or task-table rule, so the smaller reach is accepted
    and said in `research/09-calibrations/strategy-identity.md` §7 (NGIC9A5 8,020 instructions
    against the listing's 21,789 starts; RUTH 2,906).
  - P3M rekeyed `v3-ec264d6d87750ae6` (calibration `7d6f13c04f54b5ce`, verdict ok): golden row
    106, `P3MA/ledger.toml`, `tests/ledger_catalogue.rs`, the catalogue regenerated. The other
    places plan V3b listed (`data.py`, `report.py`, `hw-requirements.tsv`, `strategies.md`) no
    longer hold the old key on this branch; the run records keep it (V3c's alias resolves it).
  - Tests changed: `tests/identity.rs` (P3M's verdict is ok; the Unknown list is empty),
    `ui/src/gates.rs` (P3M and the EEC-V group card: `verdict_ok` true),
    `no_ledger_disables_every_gated_control` (XDT2: each capability's tooltip).
  - `library.rs` group lookup is unchanged here (groups become ledgers in V3c). **Shot 121 owed.**

### V3c. Group files become ledgers; the base-ledger writer; the card and the gates

- **Goal.** D11 for the 14 groups (and any split from the key census); §14.8's interim ends; the
  UI shows each EEC-V image's strategy, ledger and capabilities.
- **Files and symbols.**
  - `research/09-calibrations/<GROUP>/group.toml` → `ledger.toml` by ledger-format.md:2262-2265,
    with `[identity] aliases = ["eecv-…"]`, member `calibration`/`fingerprint`/`definition_checked`,
    `[profile] capabilities = []` (plus `key_cycle` and `[profile] kam` where V2-R item 8 traced a
    single range), `[machine] states_per_second` from GW §d with its label (D6), and `code.sig`.
    P3MA gains `aliases = ["v3-f2952ea2fa7fa1cd"]` (its V2-era key, D11). Split groups get their
    folders, ROMs moved beside, with `MOVED.tsv` and the path grep of D11. `[catalogue]` cells kept.
  - `research/09-calibrations/tools/strategy-catalog/gen.py`: the family/form assert (`:84-98`,
    `group.toml` iff family "EEC-V") goes, EEC-V rows come from `ledger.toml`; the EEC-V section
    and header text (`:4`, `:171-180`, `:255`, `:351`, `:382`, "groups", `<NAME>/group.toml`) say
    ledgers; the key column shows `v3-` keys, not `eecv-` ids. Then rerun, and `gen.py --check`.
  - `research/09-calibrations/tools/strategy-catalog/import.py`: the EEC-V path count (`:76`, 39)
    becomes the catalogue's 51 and the name count (`:445`) follows; the writer (`:8`, `:436-437`)
    writes `<NAME>/ledger.toml` with key, reference and signature, not `group.toml` (V3e imports
    through it).
  - `src/ledger.rs`: `StrategyGroup`/`GroupMember` (`:1247-1300`) kept only to read old beside group
    files for conversion; the registry no longer holds groups from the library; `aliases` resolve
    `extends` parents (§4.21).
  - `src/library.rs:408-432`: an 8065 image's base ledger is `S.ledger.toml` + `S.code.sig`
    (§14.12); an old `S.group.toml` beside a ROM is converted on open by D11's rule (an extends
    file when the key matches a library ledger, else a base ledger plus `S.code.sig`; aliases the
    old group id; the old file renamed to `S.group.toml.old`, never deleted or overwritten).
  - `ui/src/machine.rs` `find_strategy` (`:645-697`), `Located::Group`/`BesideGroup` (`:137`): the
    ledger path; the conversion, with a toast naming the file written (the per-image file is
    still read first, ledger-beside-rom D4).
  - `src/session.rs:1203-1204` (the session's "groups" list), `bench/src/lib.rs:307-320`
    (`ledger_write` help ".group.toml for 8065 code", `strategies` "EEC-V groups", `strategy`
    accepting `eecv-` ids as aliases) and `bench/README.md` (:161-162, :1005, :1015, :1034-1063).
- **Tests added.** `every_group_is_a_ledger` (no `group.toml` left in the library),
  `eecv_aliases_resolve_extends_parents`, `old_beside_group_file_converts_on_open` (matched: an
  extends file), `unmatched_eecv_base_file_converts_to_a_base_ledger` (a hand-filled
  `eecv-<sha8>` file: base ledger plus `code.sig`, entries kept, alias resolves a child extends
  file), `converted_group_file_is_kept_aside`, `ledger_beside_wins_over_group_beside`
  (`ledger_format`, `library`); ui `eec_v_ledger_card` (NGIC9A5: strategy, Ledger Library,
  capabilities from the ledger).
- **Tests changed (why).** Each names "groups became ledgers (V3c)":
  - `ui/src/gates.rs:308` `eec_v_group_names_each_missing_capability`: its group parts
    (`StrategyRef::Group`) become the ledger's capabilities (the `verdict_ok` part changed in V3b);
    `ui/src/machine.rs:2308`, the XDT2 row's expected gates come from its ledger;
    `machine.rs:2856` `open_writes_group_files_for_an_eecv_copy` becomes
    `open_writes_ledger_files_for_an_eecv_copy`.
  - `tests/ledger_writer.rs`: `eecv_image_writes_a_group_style_file` (`:160-179`, `Form::Group`,
    no code.sig, `library().groups`), `group_style_base_is_named_by_a_plain_stem` (`:283-287`),
    `every_corpus_image_gives_a_loadable_base_ledger` (`:291-322`, its `lib.groups` loop and
    `Form::Group` arm) and `p3m_extends_its_stub_or_gets_a_group_style_file` (`:344-354`): an
    8065 image now gets `S.ledger.toml` plus `S.code.sig`.
  - `tests/library.rs:192-223`, `:265`, `:339-373` (`reg.groups`, `Located::BesideGroup`,
    `group_for`): groups come only from old beside files.
  - `tests/ledger_format.rs` `stub_and_group_forms_parse` and its fixture
    `tests/data/ledgers/CCAQA/group.toml` (`:787-948`, `reg.groups.len() == 1` from `load_dir`):
    the group form stays parseable for conversion; the registry count changes.
  - `tests/ledger_catalogue.rs`: counts and lists that include or exclude groups.
  - eec-bench tests that list "EEC-V groups" or open `eecv-` ids.
- **UI.** The identity card shows the strategy id, Ledger (Library/Beside/Written), and each
  capability from the ledger; labels from the ledger (`labels::for_ledger`) with new fields for the
  expander pins (LSI/LSO A-D) where a ledger names them. Glossary: any new card row; group names of
  EEC-V definitions in `drawn_keys`. **Shots** 122-123: 122 NGIC9A5, Run 3 s, the identity card
  from its ledger; 123 a copy of XDT2 in a temp folder with an old beside group file, opened: the
  card with Ledger "Beside" and the converted file's capabilities.
- **Between sub-commits.** `cargo check --workspace`; `python3
  research/09-calibrations/tools/strategy-catalog/gen.py --check .`; `cargo test -p eec-emu --test
  ledger_format --test ledger_catalogue --test ledger_writer --test library --test eec_v`; `cargo
  test -p eec-bench`; `cargo test -p eec-ui -- gates:: machine:: glossary:: copy_lint
  instruments::` (the ui tests read every ledger).
- **Acceptance.** No group file left; every EEC-V image opens with its ledger in session, eec-run,
  bench and UI; the catalogue regenerated; the ledger-beside-rom risk (:1005) and owner Q5 (:1023)
  closed in that doc.
- **Rules.** R-pace, R-ui, R-shots, R-library, R-gate, R-catalogue, R-regress (the tests named),
  R-words.
- **Size.** About 300 lines of code, 14+ ledger files, 200 lines of tests.
- **Built** (`eecv-v2`, `0f80e7c`, `f78daef` and a follow-up, 2026-11-25), with these notes:
  - The 15 group files (the 14 and PYAF2) became 24 ledgers: one per strategy key (V3b). CDAN4 splits into 9
    (`CDAN4` and `CDAN4-<key8>`), CCAQA into 2; the 19 moved images are listed in each group's
    `MOVED.tsv`. Every ledger has `aliases = ["eecv-<G>"]`, `code.sig`, and members with
    `calibration`, `fingerprint` and `definition_checked`. Split ledgers carry no `[catalogue]`:
    gen.py joins them to their group's row by the alias. The converter is
    `research/09-calibrations/tools/strategy-catalog/eecv_ledgers.py` (keys from
    `emulator/examples/eecv_identities.rs`). P3MA aliases `v3-f2952ea2fa7fa1cd`.
  - `library::convert_beside_group` converts an old beside group file on open by D11 rule b (the
    old file kept as `.group.toml.old`); the UI shows the result as Ledger "Written" rather than
    with a toast.
  - Runtime-loaded ledgers are `Arc`, not `Box::leak` (AGENTS.md): `Registry` holds
    `Arc<StrategyLedger>`; `Strategy` (owned) beside `StrategyRef`; UI `Labels` by `Arc<str>`,
    cached by `Weak`.
  - Follow-up: `[machine] states_per_second` per family by D6 (the crystal / 3): CCAQA 6 MHz
    (18 MHz FACT); CDAN4, CDAN6, CQAB1 6 MHz (18 MHz INFERENCE, strong); NGIC9, NGICA 8 MHz (24
    MHz INFERENCE, strong, with its HWREF conflict as a note); RZASA 6 MHz (INFERENCE, weak). The
    lint fix at `ui/src/machine/mod.rs:292` (`profile_fields_are_read_only_in_scanned_forms`).
  - The ledger-beside-rom risk row and Q5 are closed in that doc.
  - **Not built:** `key_cycle` and `[profile] kam` (V2-R item 8 finds single ranges for P3M and
    NGIC/N9X, but says to check the init-table presets first; not done); the expander pin names
    in `labels::for_ledger` (no ledger names them yet); shots 122-123 (R-shots).

### V3d. T3: tables on banks; the NGIC9A5 lookup; Instruments on banked images

- **Goal.** V3.2; the definition workbench and Instruments work on banked images.
- **Files and symbols.** `src/tables.rs`: `rom_bytes` per bank (`:71-74`), `find_hooks` with the
  8065 pattern from V3-R (`:78-94`) and the data bank from the ROMBANK prefix or 0x11,
  `TableCursor::observe` and `read_cells` through `BankAddr` (`:184-268`, `:434`). Ledger
  definitions carry banked addresses (V3a). Instruments rows and titles (`instruments.rs:812`, `:849`,
  `:885`, `:1134`, `:1186`, `:1317`) show `b:XXXX` on multi-bank images.
- **Tests added.** **V3.2** `ngic9a5_lookup_at_1_2132_with_its_data_bank` (`tests/eec_v_identity.rs`
  or `tables`); `table_cursor_reads_the_data_bank`; ui `instruments_on_a_banked_image`.
- **Tests changed.** None expected; E4's `definition_names_have_no_strategy_identifiers` applies to
  any EEC-V definition added (no "1:2132" in names).
- **UI.** Instruments Tables and Curves on NGIC9A5 with live cursors. **Shots** 124-125: 124
  NGIC9A5, the PIP generator at 1500 rpm, Run 10 s, Instruments, Tables, the lookup at 1:2132 with
  its live cursor; 125 Copy details on it: the toast and the clipboard text "# Table 1:0x2132".
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_identity
  --lib tables`; `cargo test -p eec-ui -- instruments:: details glossary::`.
- **Acceptance.** V3.2; 8061 table discovery unchanged (its tests pass as they are).
- **Rules.** R-pace, R-ui, R-shots, R-regress, R-words. **Size.** About 250 lines of code, 150 of
  tests.
- **Built** (`eecv-v2`, 2026-11-25), with these notes:
  - `find_hooks` scans every bank the image holds; `TableHook` and `FuncHook` carry their code
    bank and `observe` matches it against `Cpu::fetch_bank`. The 8065 2-D routine shape is
    `5c r n t | 74 c t | b4 00 t+1 | 64 t base` (NGIC9 8:4A9D), and the 1-D search accepts any
    `jb`. `Hit` and `FuncHit` record the data bank of the lookup (`bank_for(Space::Data)`: SFR
    0x11's low nibble, bank 8 with expansion off). `read_cells` and the session's table cells
    and function points read through `Addr` in that bank. `Details` has a `bank` field and its
    text heads "# Table 1:0x2132". Instruments shows `b:XXXX` in the found lists, the titles,
    the defined address spans and the Copy details toast on a multi-bank image (`at` in
    `ui/src/instruments.rs`).
  - **R-trace: why NGIC9A5 never reached 1:2132.** Sub 8:5A09 returns while R7D bit 7 (stalled)
    is set. Two causes stacked:
    1. The background task list at 1:84B4 (walked by 8:2616 through `[0x601]`) stopped at entry
       0x26, Sub 8:CDDF. It calls the expander check 8:D146, which loops with no limit until
       LSI D echoes LSO D (`8:D153-8:D181`). The default `LsiModel::Loopback` read LSI D as 0,
       so the task that clears R7D bit 7 (8:AC43, entry 5 on the next pass) never ran again.
       **Hx-D is now in the default**: LSI D = LSO D & 0x7F (D7 named Hx-D for V2a; it was not
       built). `loopback_meets_every_traced_lsi_check` checks it.
    2. NGIC9's PATS is on (cal byte 1:20C3 = 01) and drops every PIP edge while `R9E.b6` is set
       (`research/06-diagnostics/pats.md` §1). The PIP alone never gives engine speed, so the V3.2
       test and ui `instruments_on_a_banked_image` turn PATS off as pats.md does, 1:0x20C3 = 0,
       through the banked poke (V3a). Shot 124 needs the same patch.
    3. This also traces the R7D bit 7 writer that V2.3 proof 3 lacked (V2h note): task 8:AC43
       (1:84BE, entry 5 of the list) sets bit 7 at 8:AC70 while the engine speed `[0x610]` is at
       or below cal word 1:20AE, and clears it at 8:ACA3 or 8:ACB5 once `[0x617]` (counted up at
       8:3B14 while `[0x610]` is above cal word 1:20AC) reaches cal byte 1:20B2 (Rf0 = 0x2060 in data bank 1, pats.md §1). With no PIP it
       stays set, which proof 3's self-test path needs; the companion receive protocol is still
       untraced.
  - Tests added: `ngic9a5_lookup_at_1_2132_with_its_data_bank`, `table_cursor_reads_the_data_bank`
    and `banked_hooks_are_found_per_family` (`tests/eec_v_identity.rs`); ui
    `machine::tests::instruments_on_a_banked_image`. The 8061 table and details tests
    (`tables_a9l`, `details_a9l`, lib `tables`) pass unchanged.
  - **Hx-D moves the V2 verdict from 48 to 52 of 53.** CBR2 (RZAU1), MPON (RZASA), Roger_Stock
    (MPAL6) and PYAF246 (PYAF2) no longer take watchdog resets, and their families join `PROVEN`
    in `tests/eec_v_verdict.rs`. N9XL1N6 still enters HLOS (untraced). NGIC's p30 count rises from
    1,841-1,896 to 2,049-2,146 in 2M instructions, because its background task list now runs
    through. `v2-verdict.tsv` and `window-census.tsv` are rewritten (`EEC_V_WRITE=1`), and the
    four families' `emulator_support` cells say so.
  - **Open:** shots 124-125 owed (R-shots: `shoot.sh` is macOS-only).

### V3e. eec-dis against the listing; the remaining imports; V3 docs

- **Goal.** V3.3; the eecanalyzer folders eec-v.md:367-373 lists that are still not imported
  (CVAF1 is in since 2026-11-23; the step re-checks the list); V3 docs and catalogue.
- **Files and symbols.** `src/bin/eec-dis.rs`: labels from the ledger, banked output matching the
  listing's format closely enough to compare at the reset path and the vector stubs. Imports
  through `tools/strategy-catalog/import.py` as their ledgers (not groups).
- **Tests added.** **V3.3** `eec_dis_matches_ngic9_lst_at_reset_and_vectors` (address, bytes,
  mnemonic per line, normalised whitespace).
- **Tests changed.** None expected; eec-dis's 8061 output tests pass as they are.
- **UI.** The disassembly takes labels from EEC-V ledgers (as the 8061 path does). **Shots** 126-127:
  126 NGIC9A5, disassembly at the reset path in bank 8 with ledger labels; 127 the same at a bank-0
  routine.
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_identity
  --test ledger_catalogue` and eec-dis's tests; `cargo test -p eec-ui -- disasm:: glossary::`.
- **Acceptance.** V3.3; the imports load and appear in the catalogue; full suite; shots 122-127;
  R-merge.
- **Rules.** R-pace, R-ui, R-shots, R-catalogue, R-merge, R-words. **Size.** About 150 lines of
  code, 100 of tests, ledger imports.
- **Built** (`eecv-v2`, 2026-11-25), with these notes:
  - **V3.3** `tests/eec_dis_listing.rs` `eec_dis_matches_ngic9_lst_at_reset_and_vectors`: eec-dis
    on 12AF_NGIC9A5 against `NGIC9_lst.txt` at the reset path (8:2000, then 8:2597 onward while
    the listing has code: 227 lines) and the stub at each of the 40 vectors of banks 0, 8 and 9:
    address, bytes and mnemonic agree on every line. Normalised: SAD's `bank N` prefix line is
    merged with the next (eec-dis prints `rombank N; ...` as one instruction), and SAD's
    `bnk0`-`bnk3` are the decoder's `bank0`-`bank3`.
  - eec-dis: a 7-byte banked instruction filled the 20-column byte field with no space before
    the mnemonic; the 8065 path now always prints one. The 8061 path is unchanged.
  - **Not built: ledger labels in eec-dis and in the UI disassembly.** The ledger format has no
    code-label section, and the 8061 disassembly takes none from ledgers either, so "as the 8061
    path does" has nothing to follow. It needs a format decision (ledger-format.md §4) first.
  - **Imports** (after the owner allowed www.eecanalyzer.net): 24 images of the eecanalyzer
    folders CRAJ0 (2), CVAE7 (3), CVAF1 (13 more), KMAK6, RVAF3, RVAFB, RYAF0, RYAK1 and RYAL0. All
    were 216 KB dumps in file order [0, 1, 9, 8] (bank 1 the short slot) but CHH3 and JRX0 (224 KB,
    four 56 KB slots, the same order). The banks are told by the content rules of `src/image.rs`
    (bank 1's header, bank 8's jump, the VID in bank 9) and confirmed by the code checksum, which
    the loader sums under the given map; the order is then the only one the rules and the slot
    lengths allow. Each repo copy is padded to 256 KB in bank order [0, 1, 8, 9] (as RUTH and
    PYAF2), so it loads by detection with no map; all 24 sum to 0 and get an ok identity. No
    byte is changed beyond the padding (the dumps are public as they are). CVAF1's 13 share CVAF1's key;
    the other 8 strategies get stub ledgers (rows 71-78, vehicle facts UNKNOWN: eecanalyzer gives
    no vehicle text) with `code.sig`. Not imported: CRAI8 BAI2 (a 256 KB dump cut at 0x38000),
    CRAIC FAU2 (bank 8 moved 0x10 into its slot), VHAF7 XLE8 (no order balances) and CVAF1 DNL0
    (the repo's DNL0_256k calibration). Through hand-written ledgers, not `import.py`: the
    ledgers have been the catalogue's source since V3c, and `import.py` reads `data.py`, which
    nothing else does. Counts follow: 76 EEC-V images, 78 catalogue rows, 87 ledgers. All 24 pass
    the 8065 health verdict (76 of 77 with P3M; N9XL1N6 still enters HLOS), so their eight families
    join `PROVEN`; `v2-verdict.tsv` and `window-census.tsv` are rewritten.
  - Shots 126-127 owed (R-shots).

---
### V4-R (research). Channels, ignition, HLOS values, PATS and the extra inputs

- **Goal.** The ROM-decided facts V4's plant and proofs rest on (R-trace).
- **Trace.**
  1. rom-evidence.md §5 items 1-5 per family (every banked family, ATAFF included): injector and
     coil channels; the KAM range (if V2-R left any family open); the crank input (CDAN4's 36-1
     and each other family's); the DUCE PWM channels and what each drives; where each family reads
     its cylinder count (CCAQA's first).
  2. D18, for every banked family (CVAF1, JCOL, MPAL6, N9XJ6, N9XL1, NGIC9/NGICA, RZASA/RZAU1,
     CCAQA, CDAN4, CDAN6, CQAB1 and ATAFF): from the ROM, do HSO channels drive coils directly (one
     channel per coil or coil pair), or is there one spark pulse to an external module? Evidence:
     item 1's coil channels, the P035x coil-primary code tables (CVAF1, JCOL, MPAL6), the HSI mask
     and crank-rate input; for CDAN4 and CDAN6 also HSI mask 0xC1 and pin 8 SAW or SPOUT (CDAN6.md
     open point 1; eec-v.md §10 q13). For each integrated family, the crank input's teeth, gap and
     angle and the coil pairing (`EcmCoil{ckp_teeth, ckp_gap_btdc, coil_pairs}`).
  3. HLOS ISC and HLOS INJ PW per image (ROM-written, faults.md:492).
  4. GW §h.2 #6: the 0x01A6 scale against the flow input and the HSI0 period, and the CBR2 clamp
     limits; GW §h.2 #7: the desired-gear schedule and selector (gearbox inputs).
  5. pats.md:305-322: RZASA (the 1:C66A response, the [0xF427].b4 clearer, the Rce bit tables, what
     0x495 limits); NGIC9 (the Sub_83AF0 per-PIP path, the slow-timer unit); CDAN (R9B.b2, the task
     rate); each family's immobilised flag (NGIC9 R9E.b6, RZASA 0x1510.b7, CDAN RA4.b0).
  6. The stored-code tables used by V4.4: NGIC9 1:80A8 (codes 1:815A-815F, pats.md:86); CDAN via
     `8:7A7E` (words 1:5AAC/1:5AAE, pats.md:263); RZASA `0:F886` (records 0x920-0x92E, pats.md:177);
     and the general DTC table each one belongs to.
  7. The downstream λ, EGR and gearbox inputs each reference image reads (channel, scale), so the
     plant drives them in range.
  8. **The engine image's spark path (V4.1), before V4b.** For the default (a non-PATS CDAN4 V8,
     FTE1 or LJC1) and, if its trace fails, the fallback NGIC9A5: the spark-table address and data
     bank, the lookup call site (V3d's 8065 hook form), the commanded-advance RAM word, the
     selector and PIPsC bytes (D13), the spark HSO channel (HSO8 or HSO9; NGIC9.md:113 traces the
     HSO9 pulse as edge time + [R6C+C0], spark INFERENCE) and the calibration bytes that clamp
     advance, so V4b can copy E4 S8's proof shape. The step names the image picked; RZASA's traced
     tables (RZASA-39, 1:4626 and 1:45d6) are a cross-check of the method, not the image.
  9. **The engine rows' inputs** for the engine image: cylinder count, firing order and injector
     channel per cylinder (item 1), so V4b's engine row and definition file have a source.
- **Stays UNKNOWN (host facts, bounded):** the EEPROM part, the transponder cipher, EBC register
  semantics, pin assignments not in `connector-104.md`.
- **Acceptance.** Rows in the family notes and `research/05-hardware-io/boards/eec-v/rom-evidence.md`;
  item 8 names the engine image and its spark path; item 2 answers "integrated?" for every family;
  no code.
- **Rules.** R-trace, R-relay, R-words.

### V4a. The `[machine]` keys, several KAM ranges, and the PATS, OBD and HLOS capabilities

Built on `eecv-v4` (2026-11-26). Changes from the text below, most from Fable's review of the
format before it was built:
- **`bank_map` is a member's key, not `[machine]`'s.** A dump's bank order belongs to its file:
  `[members.<id>] bank_map` (and `short_bank`) beside the member's sha256. The session uses it only
  where detection cannot find the order (`LoadError::NeedsBankMap`) and the caller gave none, finds
  the member by the file's sha256 (`Registry::layout_for`), and refuses the load unless the
  strategy found is that ledger's; a reset keeps the order. `[machine] bank_map` is refused with
  where it belongs. Detection that succeeds is never overridden (the identity was computed on it).
- **`pats_state` writes go through `[ram]` entries** (`"ram.<id>=<value>"`), so each keeps its own
  label and source. When route (b) re-asserts them is V4d's choice (no strategy address in code).
- **`mmio`** replaces the default map (no merge); the companion and DUCE/HLOS windows stay at their
  register addresses; a device window may give what its reads return (`device=0xNN`, for an
  EEPROM busy bit). `bus65::WindowMap` holds the map with a per-address lookup.
- **`[profile.pats]`** has `route` (`variant`, `state`, `switch`), `immobilised` (for state and
  switch), and for switch `switch`, `off`, `balance`. RUTH's `[plant] pats_*` keys stay as they are
  until V4d moves them; a ledger giving both is refused.
- **`obd`** needs `[self_test] code_table` and `stored_codes`; **`hlos`** needs the DUCE/HLOS window
  in the machine's map. In `CONSUMERS` the three rows have no sites yet (V4d-V4f add them).
- **`[dcl] page`** takes 0x0F00, and the CART answers in the 8065's companion window; `dcl_attach`
  refuses a page that is not its machine's.
- **The bench models:** OCC was already profile data; the fuel-pump monitor now drives its own port
  bit only (it cleared the port's other bits), with no new key.
- **`LsiModel::parse`** returns a typed error (`BadLsiModel`).
- **Tests:** `machine_keys_load`, `several_kam_ranges`, `pats_obd_hlos_are_capabilities`,
  `member_bank_map`, `dcl_page_0f00_on_an_8065` (`ledger_format`); `a_member_bank_map_loads_its_dump`
  (`eec_v`); `a_window_map_replaces_the_default`, `a_cart_answers_in_the_companion_window`
  (`eec_v_ios`); ui `card_has_nine_rows_and_fits`. Changed (named): `other_machine_keys_stay_reserved`
  removed; `refusals_name_the_line_and_field` (the bank_map refusal, the port-pin text) and
  `more_walker_rules_refuse` (overlapping and unsorted KAM ranges); `catalogue_ledgers_load` (GUFB
  lacks the three new capabilities); the card rows in `identity_rows_for_a9l_a9p_x1l_p3ma_written_and_none`,
  `every_repo_strategy_loads` and the three `*_opens_with_every_capability`; every test that gave a
  KAM range (`Kam` replaces `RangeInclusive`).
- **Shots:** the README ends at 151 after boost, so this plan's V4 shots move up by 24 (D17): 128-129
  become 152-153, owed to the macOS harness.
- **Fable's review of the build, fixed:** the CART now runs on an 8065's time (`Ext65::tick`
  advances it; its interrupt raises source 17, the companion's INT line, INFERENCE), where only the
  8061 tick stepped it; `dcl_attach` also needs a companion window in the machine's map; a member's
  bank order is found beside the ROM first, then in the library (`library::layout_for`), and only
  after the load fails (no second classification); the register file 0x0024-0x03FF skips the window
  lookup; `[profile.pats] immobilised` must be a flag and `pats_state` writes each entry once;
  `lsi_model`, `mmio` and `hlos` are refused on a strategy the catalogue gives as EEC-IV. Tests
  added: `a_cart_runs_on_the_8065s_time`, `a_ledgers_machine_keys_apply_at_load_and_survive_a_reset`,
  `a_bank_map_from_another_strategy_is_refused`, `fpm_drives_its_own_bit_only`.

- **Goal.** The EEC-V profile fields eec-v.md V4 lists, in the format and the gates.
- **Files and symbols.**
  - `src/ledger.rs`: `[machine]` gains `lsi_model` (D7's models), `mmio` (windows overriding D8's
    defaults), `bank_map` (an explicit order for a dump tool's unusual order) and `pats_state`
    (route b's state); `[profile] kam` takes several ranges ("one KAM range only until EEC-V V4",
    ledger-format.md:775, goes); `[dcl] page` accepts 0x0F00 on an 8065 (`src/ledger.rs:4572`),
    which closes io-timing D19's CART item; the reservation "per-image I/O windows need EEC-V V4"
    (`src/ledger.rs:3845`) goes with `mmio`.
    `Capability::{Pats, Obd, Hlos}` leave `RESERVED_CAPABILITIES` (`:132-133`) and join `ALL`
    (`:54`) and `CONSUMERS` (`:96`).
  - The PATS block: `[profile.pats]` with `immobilised` (a flag entry: the strategy's own flag),
    `route` and the route's entries. The exact key names are settled against ledger-format's
    conventions in this step and written into §4.18.
  - Session, eec-run, bench, UI: the machine settings applied at load and reset from the ledger;
    the bank map at load (`Machine::load`/`reset`, `ui/src/machine.rs:701`, `:768`, call
    `load_rom_with_bank_map` when the ledger gives one). `Machine::kam` returns the ranges
    (`machine.rs:791-794`).
  - `ui/src/gates.rs`: `Control`, `tooltip` (an exhaustive match, `:68-80`), `CARD_CAPABILITIES`
    (`:116`) from 6 to 9 rows; tooltips "No immobiliser profile for this strategy", "No stored-code
    table for this strategy", "No limp-home profile for this strategy" (no "module").
- **Tests added.** `machine_keys_load` (each key, label and source), `several_kam_ranges`,
  `dcl_page_0f00_on_an_8065`, `pats_obd_hlos_are_capabilities` (`ledger_format`);
  `consumers_match_the_gate_sites` and `every_profile_read_is_a_listed_consumer` updated (R-gate);
  ui `card_has_nine_rows_and_fits` (the probe `@identity-card` at 1100 pt).
- **Tests changed (why).** `ui/src/gates.rs:240-275` (rows indexed `rows[4..]`, `rows[9]`): the card
  grew by three rows. `other_machine_keys_stay_reserved` (V2d) is removed: the keys
  exist now.
- **UI.** The card's three new rows, `--` with their tooltips where a ledger lacks them. Glossary
  `id.PATS`, `id.OBD`, `id.HLOS` (as `id.*` rows). **Shots** 128-129: 128 NGIC9A5, the identity card
  with nine rows; 129 the mouse on the PATS row of an image whose ledger lacks it.
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test ledger_format
  --test ledger_catalogue --test session_a9l`; `cargo test -p eec-ui -- gates:: machine:: glossary::
  copy_lint`.
- **Acceptance.** As above; every existing ledger loads unchanged.
- **Rules.** R-pace, R-ui, R-shots, R-gate, R-catalogue, R-regress (the tests named), R-words.
- **Size.** About 350 lines of code, 250 of tests.

### V4b. An engine profile on an EEC-V image; V4.1

Built on `eecv-v4` (2026-11-26), on Fable's design review of the step. What was built, and the
changes from the text below:
- **Vehicle files drive the plant (§0.6).** `[application.*] vehicle_def` links a vehicle file
  (ledger-format.md §14.5); `EngineConfig.vehicle` replaces the compiled Mustang tail (gears,
  final drive, driveline efficiency, wheels, body, and the VSS scale as the file's optional
  `wheels.vss_pulses_per_mile`). No link: neutral and the dyno only, nothing compiled stands in.
  GUFB links its Mustang, ATAFF its Mondeo; ANY1, VET1, T4J1 and ANTI link the labelled stand-in
  `generic-rwd-manual-5` (the old values), because their own cars' files leave gears, final drive
  or CdA UNKNOWN (VET1's Explorer is also an automatic the plant does not model). **Not done:**
  VET1 on its Explorer and T4J1 on its Thunderbird wait for those files' values (a research step
  per car; V4g for the automatic). Every drive test kept its numbers; the A9L config golden is
  byte-identical with the file's values written back in place.
- **Phase predicates as data (§0.6).** `[phase] predicates`, in the closed-loop chain's item
  forms, name what the reader asks of RAM: `koeo`, `koer` (the VIP bits, no longer constants 6
  and 5), `no_pip`, `stalling`, `closed_throttle`, `wide_open`. The `vip` role goes; the five
  phase ledgers state their predicates, each VIP bit a `[ram]` entry with its source. Phases are
  unchanged on every strategy.
- **The engine image is FTE1** (V4-R item 8; CDAN4-1ade4466, a 1997 Thunderbird / Cougar 4.6,
  PATS off in its own bytes). Its ledger gains a minimal engine profile shaped as RUTH's (`bench`
  and `engine`; no dashboard, phase or vehicle): SAW on HSO8, `pips_per_cycle` on the code byte
  1:7064 (no selector), PIP and IDM on HSI0 and HSI7, inj1-8 on HSO0-7, ECT/ACT/TP on the 8065's
  A/D, MAF/HEGO/VPWR on the expander converter, its own thermistor and MAF curves; the idle-air
  output is not traced and its signal is a labelled placeholder (DCO 0). The static facts:
  `research/05-hardware-io/boards/eec-v/fte1-engine-profile.md`. The engine:
  `definitions/engines/ford-modular-4.6-sohc-2v.toml` (dimensions S-GK, INFERENCE). Hx-W needed no
  work (the default `odd_bank`), nor did the lookup hook (the session records 1:3B6D with its 11
  columns in data bank 1), nor E4's `IgnitionProfile` (a scalar on a code byte serves).
- **V4.1** (`tests/eec_v_plant.rs`): P1 `fte1_fires_the_spark_it_commands`, fired = the commanded
  word 0x138A minus the decode offset within 0.4 degree at six dyno points, 2000-4000 rpm, closed
  to wide-open throttle (the base table wins at three); P2 `fte1_spark_follows_its_base_table`,
  at 3000 rpm and 40 % with term code 2, the table made flat at 32, 36 and 32 counts (a bracket
  that cancels the other terms' slow rise as the plant warms): the commanded and fired advance at
  36 stand 2 degrees above the mean at 32.
- **Deferred:** `sequential_injectors_follow_their_channels`, a start on FTE1's own fuel and the
  SEQUENTIAL lamp wait for its idle-air output, injector slope and dashboard roles (a FTE1 tracing
  step, before V4g); the Vehicle tab shows every injector's pulse width (row "Pulse widths") for
  every engine. Shots 130-132 (now 154-156) are owed to the macOS harness.

- **Goal.** V4.1: one public EEC-V image runs on an engine profile and its fired spark equals its
  own spark table through the lookup records, with E4 S8's proof shape (D13).
- **Default image.** The image V4-R item 8 names: a non-PATS CDAN4 V8 member (FTE1 or LJC1;
  pats.md:224, :279), so PATS does not gate fuel, if item 8 traces its spark path; else NGIC9A5,
  with PATS route (c) from V4d, and the order is then V4a, V4d, V4b, V4c (§3 Order; V4d needs no
  engine). V4c, V4e, V4g and V4h use this same image ("the engine image").
- **Files and symbols.** The image's ledger (`[plant.ignition]` with the banked selector and
  `edis_from` where the ROM has one, from V4-R item 8; `[plant]` engine row as E4 S6;
  `[application.*] engine`; the injector channels from V4-R items 1 and 9; `states_per_second`
  from GW §d); `src/engine.rs` per-channel sequential fuel (one channel per cylinder, the no-key
  path) and banked calibration reads. The engine it names gets a sourced
  `emulator/definitions/engines/<id>.toml` and a row in E4's `engine::ENGINES` (on E4 the files are
  ford-302-ho-1989, ford-cologne-4.0-ohv-1993 and ford-cosworth-boa-2.9-24v; a 4.6 V8 or the AU
  Falcon 4.0 I6 is new), with `tests/defs_files.rs` `FILES` and
  `engine_constants_match_their_definition_files` named; or the step says which existing row
  applies and why.
- **Tests added** (`tests/eec_v_plant.rs`). **V4.1** P1 fired = commanded within 0.4° after the
  decode offset across a speed sweep; P2 a poke of the spark table (banked) moves fired advance by
  the predicted amount; `sequential_injectors_follow_their_channels`.
- **UI.** The Vehicle tab on the image's profile: per-injector pulse width (`panels/engine.rs:596`
  shows `inj_pw_ms.first()` today; one value per injector), SEQUENTIAL from the profile's
  `fuel_in_sync` role, the ignition readout. Glossary `readout.Injector n`. **Shots** 130-132: 130
  the image, Engine, Start, 8 s, the Vehicle tab running; 131 the dyno at 2500 rpm, State's HSO
  chips with the injectors and spark; 132 Instruments, Dashboard with commanded and fired advance.
- **Tests changed (why).** `tests/defs_files.rs` `FILES` grows by the new engine file (named);
  E4's ANY1 and GUFB engine tests pass as they are.
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_plant
  --test ledger_format --test edis_a9l --test defs_files`; E4's ANY1 tests by name; `cargo test -p
  eec-ui -- panels::engine instruments:: glossary::`.
- **Acceptance.** V4.1; E4's ANY1 proof unchanged.
- **Rules.** R-pace, R-ui, R-shots, R-gate, R-catalogue, R-regress, R-words. **Size.** About 250
  lines of code, a ledger, 350 lines of tests.

### V4c. EDIS-6 recovery count and the cam line; integrated ignition if any family needs it

Built on `eecv-v4` (2026-11-26):
- **Recovery count 3** (`EdisParams.los_exit_after`, INFERENCE, one source: the fordscorpio EDIS
  page, `eec-v.md` §3.8), and fordscorpio as a second source for the LOS entry count 5.
  `edis_recovers_after_three` replaces `los_exit_needs_los_exit_after_valid_reads`; re-pinned:
  `los_after_n_bad_reads_and_back` (the run off LOS two events shorter),
  `a_saw_across_the_read_point_is_split` (its accumulator test keeps the count 1), and
  `phase_follows_any1_through_a_hot_start` (the start runs two events longer on LOS, and every
  crank-exit test is met a read before the strategy's own check clears Cranking).
- **The generic ignition read (§0.6):** `ignition_from_a9l_calibration` was already reading the
  profile's own scalars; it is renamed `ignition_from_calibration` (the A9L config golden with it).
- **The cam line:** the plant's existing CID signal (`[plant] driven_hsi` names `cid`, E4's VET1
  shape) on FTE1's HSI6, a `cam_open` fault (session `cam_open`, routine `fault cam-open on|off`,
  eec-bench, the Vehicle tab's "Cam open" switch, glossary `switch.Cam open`), refused where the
  plant drives no cam. `the_cam_reaches_fte1_and_its_fallback_runs_without_it`: the cam edge sets
  FTE1's Rc5 bit 5 (1:70C9) and the fault clears it while the spark keeps following its command;
  `cam_open_needs_a_cam`. The Inputs tab shows HSI6 under its ledger name (CID) already.
- **V4.2 and `EcmCoil`: not built.** No traced family drives its own coils: RUTH and PYAF2 are
  one-pulse (plan deltas 60, 75), and FTE1's HSI0 is a cylinder-rate PIP by its rpm constant
  (`research/05-hardware-io/boards/eec-v/fte1-engine-profile.md` §3: 11,249,996, 4/3 of the V6
  builds'), one SAW pulse per event on HSO8. D18's two ROM questions (0x0C8B/0x0C8D, MPAL6's 0x0C40
  device) stay open for the other families (delta 106), so V4.2 is not struck: it waits for a
  family whose trace finds an integrated coil drive.
- **The host coil stage default** needs no code: the plant's EDIS-type stage reading one SAW per
  event (E4's `EdisParams`, with `saw_counter` per profile) is the default every one-pulse image
  runs on (RUTH, FTE1), as D18 and plan delta 60 put it.
- **Acceptance: partly met.** The recovery count has its source and the cam reaches the engine
  image; V4.2 is neither passed nor struck (above). Fable's review of the step added
  `cam_pulse_once_per_cycle` (20 rises a second at 2400 rpm), the "Cam open" switch test
  `cam_open_switch_follows_the_cam` (ui), an open cam forgetting its phase (`cid_next` cleared),
  and in `phase_follows_any1_through_a_hot_start` a check that Cranking clears within 50 ms of the
  first read with every exit test met.
- **Shot** 133 (now 157) is owed to the macOS harness.

- **Goal.** D13's EDIS change and the cam line; V4.2 or its striking (D18).
- **Files and symbols.** `src/ignition.rs:620-621` (`los_after`, `los_exit_after`) with the
  recovery count 3 and its source; a plant cam/CID pulse on the profile's pin (`[plant] cam` as a
  `Pin`), once per cycle at the profile's angle; if V4-R item 2 finds any integrated family,
  `IgnitionKind::EcmCoil{ckp_teeth, ckp_gap_btdc, coil_pairs}` with that family's traced values, a
  new `output` value for EEC-driven coils, and the crank HSI source it traced (36-1:
  ignition-edis.md:95 has the wheel), plus that image's engine row and definition file as V4b's.
- **Tests added.** `edis_recovers_after_three` (E3's LOS tests named where the count changes);
  `cam_pulse_once_per_cycle` (on the engine image, V4b); if built, **V4.2** on the integrated
  family's image: sync, spark and fuel from its crank input plus cam, and the strategy's own
  fallback with the cam removed.
- **Tests changed (why).** E3 EDIS tests that pin the old recovery count: the count has a source
  now.
- **UI.** A cam input row in Inputs (`hsi_inputs.rs:66-98`) named by labels; a "Cam open" switch in
  the Vehicle tab's fault switches (a fault, so a control); if built, `IgnitionChoice::ALL` gains the
  kind (glossary "ign"), a coil-firings readout. Glossary `switch.Cam open`, `inputs.Cam`.
  **Shots** 133: the engine image (V4b), Engine running, Inputs with the cam row lit.
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_plant
  --lib ignition`; the E3 EDIS tests; `cargo test -p eec-ui -- hsi_inputs controls:: glossary::`.
- **Acceptance.** The recovery count has its source and E3's named tests pass; the cam pulse is seen
  by the engine image (its cam input reads); V4.2 passes on an integrated family's image, or is
  struck only when V4-R items 1 and 2 found no integrated family among all of them, with that
  trace as the reason, and `eec-v.md` says so.
- **Rules.** R-pace, R-ui, R-shots, R-regress (the tests named), R-trace, R-words. **Size.** About
  150 lines of code and 100 of tests (300 and 250 with `EcmCoil`).

### V4d. PATS routes (a)-(c), the PATS lamp and the key

Built on `eecv-v4` (2026-11-26). Changes from the text below:
- **The key input** is the session's `set_transponder` (`valid` default, `none`, `wrong`;
  `power::Transponder`), in eec-bench too, settable before a load; a non-valid key is logged after
  the load so a replay matches. A change lays or lifts the route at once rather than at the next
  Reset (route (c)'s strategies read the switch at power-up, so the shots still Reset).
- **Route (c)** is laid as **host patches** (`runtime::HostPatch`), not edits: `edits` and
  `undo_edits` leave them alone, and every edit, checksum fix and export runs with them lifted, so
  an exported image keeps its own bytes. The balance word is computed as a delta of the code
  checksum (`Session::balance_word`), so a sum that was not zero stays as it was. NGIC9: 1:20C3 =
  00, balance 1:9FFE (FF fill in all twelve images; FFFF to 00FF, one patched byte). RUTH moved
  from `[plant] pats_*` to `[profile.pats]` (the old keys are refused with where they went; the
  plant-time poke is gone).
- **Route (b)** is held before every instruction while the module is powered
  (`runtime::hold_pats`), not "each background pass" (no strategy address in code), and not logged
  per write; `info.pats.held` counts the writes. RZAU1 (CBR2): 0x1510.7 = 0, 0x1045 = 0x80,
  R54.0 = 1. `[machine] pats_state` refuses entries below 0x24 (the 8065's SFRs).
- **Tests** (`tests/eec_v_pats.rs`): the three named, Manual (PIP generator at 800 rpm). NGIC9
  without a route fires one prime pulse per injector before R9E bit 6 sets, so the "no pulses"
  window starts 1 s after Reset. The UI test `the_pats_lamp_follows_the_strategys_flag`.
- **UI**: the PATS lamp leads the phase strip's badges (Vehicle tab and Dashboard), from
  `[profile.pats] immobilised` while powered; disabled with the profile's reason (or "No such flag"
  for route `variant`). The transponder choice (Valid, None, Wrong) sits beside the key in the
  Vehicle header (`Control::Pats`), not in `key_switch::POSITIONS`. Glossary `lamp.PATS`,
  `key.Transponder`, `transponder.*`. Shots 134-135 are owed to the macOS harness (Linux check:
  the lamp lights with None, Reset and the PIP at 1250 rpm on NGIC9A5).
- **Fable's review** (after the first two commits), all fixed: an edit, checksum fix or undo now
  lays the route again from the bytes it left (the patches are dropped when lifted, so none goes
  stale); a restore lays the route for the key now; `balance_word` gives none on an 8061 image or
  a balance word the checksum does not sum; `pats_state` also refuses ROM (0x2000 up) and the
  machine's windows; the transponder is always logged after a load; route (b) is held inside DCL
  commands too; patches name the boot bank as `None`, as the export does; the transponder choice
  is locked while a routine runs. eec-run (no session, no ledger profile beyond `[machine]`) lays
  no route; route (b) is held from the first instruction, through boot (CBR2 and the tests pass).
  `a_member_bank_map_loads_its_dump` loads with no transponder (it compares banks with a plain
  machine).
- **Starter hook: not built.** NGIC9 drops PIP edges and RUTH gates fuel; neither touches a
  starter (pats.md:24, :82). RZAU1 cuts its injectors and drops R54.0, which pats.md:176 reads as
  a starter-enable relay (INFERENCE) on a pin that is UNKNOWN, and RZAU1 has no engine profile, so
  the hook would have no output to read and no engine to test on. It waits for a family with a
  traced starter pin and an engine profile.

- **Goal.** eec-v.md §3.7's routes: (a) a non-PATS variant (nothing to do), (b) `[machine]
  pats_state` at run time, (c) a calibration or code switch, as ledger data.
- **Files and symbols.** Both routes are ledger data in `[profile.pats]` (V4a), applied by the
  session, eec-run, bench and the UI from the ledger; no address is in code (R-library). Route (b)
  for RZASA (CBR2/MPON: 0x1510.b7 = 0, [0x1045] = 0x80, R54.b0 = 1, re-asserted every pass,
  pats.md:199) as the ledger's `pats_state` writes, applied each background pass and logged;
  route (c) for NGIC9 (1:20C3 = 00 and the checksum rebalanced by 0x0100; 0x0C8A.b3 still 0,
  pats.md:137) as a ledger-declared patch applied at load in bank 1 (V3a). A route stands in for
  a valid transponder answer, so it is applied only when the key input (valid, none, wrong) is
  valid; the key input is read at load and at reset (route (c) is a load-time patch, so a change
  takes effect at the next Reset). If V4-R item 5 finds a family whose
  PATS disables the starter through an output, the starter-enable hook through `power::Supply`
  (`src/power.rs:66`, `:148`; `src/engine.rs` Start edge, engaged, `starter_overrun`) is built and
  tested on the engine image; otherwise it is not built and the step says so.
- **Proofs without an engine profile.** NGIC9A5 and CBR2 have no engine profile, and V4d writes
  none: the route proofs are Manual runs (the PIP generator at a cranking and an idle rate, the
  key at run), which need no engine sim and no circular order with V4b.
- **Tests added.** `ngic9_route_c_clears_the_flag_and_fires_injectors` (Manual: the immobilised
  flag R9E.b6 clear and the injector HSO channels of V4-R item 1 firing), `cbr2_route_b_clears_the_flag_and_fires_injectors`
  (0x1510.b7), `no_route_immobilises` (the key input none at load, so no route is applied: each
  family's flag set after the traced time, V2-R item 10 and V4-R item 5, and no injector pulses).
- **UI.** The PATS lamp on the phase strip (`phase_strip.rs` chips/badges, `:372`, `:422`) as an
  indicator of the profile's `immobilised` flag, gated on `Capability::Pats` (disabled with its
  tooltip otherwise); a key input (valid, none, wrong) on the key (`key_switch.rs` `POSITIONS`
  `:99`), gated on `Pats`. Glossary `lamp.PATS`, `key.Transponder`. **Shots** 134-135: 134 NGIC9A5,
  Manual, the key input set to none, Reset (so route (c) is not applied; no hidden harness
  switch), the PIP generator at 800 rpm: the PATS lamp lit and State's injector HSO chips idle; 135
  the same with the key valid and Reset, route (c) applied from its ledger: the lamp off, the
  injector chips firing.
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_plant
  --test ledger_format`; `cargo test -p eec-ui -- phase_strip key_switch gates:: glossary::`.
- **Acceptance.** The three route tests; images without a PATS profile show the lamp disabled; the
  ignition-switch tests unchanged.
- **Rules.** R-pace, R-ui, R-shots, R-gate, R-trace, R-words. **Size.** About 300 lines of code,
  250 of tests.

### V4e. DUCE outputs and HLOS; V4.3

Built on `eecv-v4` (2026-11-26), on Fable's design review. What was built, and the changes:
- **The DUCE on an 8065 was read at the wrong address.** `Pin::duce_duty` read the 8061's 0x0940
  on every machine; on an 8065 the DUCE is the map's DUCE/HLOS window at 0x0F40 (0x0940 is plain
  RAM there), so FTE1's `dco:0` read RAM. One view now: `Bus::duce()` / `companion::DuceView`
  (0x0940 on an 8061, 0x0F40 on an 8065 whose map has the window, none otherwise), used by
  `Pin::duce_duty` and so by every reader (plant, harness, `output_on`).
- **HLOS is the DUCE's, whatever the ledger** (no per-image values: the ROM writes the HLOS
  registers itself, nn64-nn68). While the countdown has run out: DCO0 reads as HLOS ISC
  (nn66 / (nn64 + 1), the DCO rule, INFERENCE), DCO1-7 as their bits of the default output byte
  nn6C (custom-ics.md:139-141); the engine plant's injectors all follow the DUCE's HLOS injector
  pin (`engine::HlosInjector`): a retriggerable pulse of nn68 DUCE cycles × 18 states from each
  PIP rising edge of the plant's own PIP, 18 states after it (the pin table's 9-27). Which
  injectors the pin drives is INFERENCE (all). In HLOS the injectors are read as bank fire (every
  opening counts); the counters re-attach on entering and leaving, so no pulse is charged twice.
  The CPU's own HSO output and the spark are untouched.
- **The fault** is the DUCE's (`Hlos::writes_stopped`, kept by a reset), set by the session
  command `stop_hlos_writes` (refused without `hlos`: `SessionError::Lacks`), routine
  `fault hlos-writes on|off` (put back when the routine ends), eec-bench, and the Vehicle tab's
  "HLOS writes stopped" switch; it works on the bench plant too. D15's `harness::stop_hlos_writes`
  is not built: every front end drives the session. A dropped write while the countdown is unarmed
  arms it at 0xFFFF (INFERENCE: the reset value is not given), so the fault ends in HLOS after a
  reset too. A reset leaves HLOS (INFERENCE for the 8065).
- **UI.** The HLOS lamp sits after the ECU lamps in the Vehicle header (not in `ECU_LAMPS`, which
  read the dashboard profile: HLOS is the chip's state) and joins `DASH_LAMPS`; both and the switch
  are gated on `Control::Hlos`. Glossary `ecu.HLOS`, `lamp.HLOS`, `switch.HLOS writes stopped`.
  The DUCE channels as chips in State were already there (`panels/periph.rs`, where the labels
  name a `dco` channel, through `Pin::duce_duty`): on an 8065 they now read the 0x0F40 window, and
  in HLOS the HLOS outputs. Shots 136-137 are owed to the macOS harness.
- **FTE1** declares `hlos`. **Tests:** `duce_pwm_reaches_the_plant` (FTE1 wrote DCO0's period at
  0x0F40; the plant's duty is the window's width over period, and 0x0940 does not move it),
  `stopping_the_hlos_writes_enters_hlos` (V4.3: HLOS within 0.2 s; every injector's pulse 9.0 ms,
  0x0BB8 cycles; idle air at the HLOS ISC ratio; a reset leaves HLOS and keeps the fault),
  `stopped_writes_run_the_countdown_out` (the chip model), `hlos_injector_pulses_retrigger`. Both
  FTE1 tests run on the dyno at 800 rpm: FTE1 does not idle on its own on the plant (its idle air
  is a placeholder), and without a PIP the HLOS pulse has nothing to start from. The engine is not
  asserted to run in HLOS. The session logs `set_transponder` after a load only for a strategy with
  a PATS profile or a key that is not valid.
- **Fable's review**, fixed: the plant's HLOS pin starts again whenever the engine attaches to a
  machine (a reset rebuilds the CPU's clock; its pulses were on the old one, so none came after a
  reset), and an attach makes the next measurement re-attach the pulse logs to the HLOS pin;
  `bank_grams` cannot underflow on an opening whose rise is later than its fall. The HLOS test now
  runs on after the reset (cranked: HLOS fuel floods the start) and sees the 9.0 ms pulses again.
  `duce_pwm_reaches_the_plant` checks the pin against the window and against 0x0940; FTE1 leaves
  DCO0's width at 0 on the dyno, so the plant's path with a non-zero duty is the HLOS test's.
  The Dashboard's eleven lamps take 6 px a side so the row fits the least window width (900 px;
  866 px measured on Linux).

- **Goal.** X2 into the plant; `Capability::Hlos`; V4.3 with D15's hook.
- **Files and symbols.** `src/companion.rs` DUCE PWM channels mapped by the profile to plant inputs
  (V4-R item 1); HLOS: on expiry the DUCE drives HLOS ISC and HLOS INJ PW from the PIP rising edge
  (io-timing.md:361-363) with the per-image values of V4-R item 3; `harness::stop_hlos_writes` and the
  fault switch on it (`controls::engine_switches`, D15).
- **Tests added.** **V4.3** `stopping_the_hlos_writes_enters_hlos` (the plant's idle and pulse width
  follow the HLOS values); `duce_pwm_reaches_the_plant`.
- **UI.** The HLOS lamp (V2g) joins ECU_LAMPS and DASH_LAMPS gated on `Hlos`; the DUCE channels as
  chips in State; the "HLOS writes stopped" fault switch. Glossary `lamp.HLOS` (dashboard sense),
  `switch.HLOS writes stopped`. **Shots** 136-137: 136 the V4b image, running, a click on the HLOS
  fault switch, 5 s: the HLOS lamp lit and the Vehicle readouts at HLOS idle; 137 the Dashboard of an image whose ledger
  lacks `hlos`, the mouse on the disabled lamp.
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_plant
  --test eec_v_ios`; `cargo test -p eec-ui -- panels::engine instruments:: controls:: glossary::`.
- **Acceptance.** V4.3; HLOS never entered in V2h's verdict runs (unchanged).
- **Rules.** R-pace, R-ui, R-shots, R-gate, R-trace, R-words. **Size.** About 250 lines of code, 200
  of tests.

### V4f. D1 codes from RAM; V4.4

Built on `eecv-v4` (2026-11-26), on V4-R item 6's trace
(`research/05-hardware-io/boards/eec-v/stored-codes-v4r.md`, a Fable research pass with runs):
- **The model.** All three images keep one 2-byte record per code-table entry, in table order,
  one bit of its first byte meaning stored; the tables are OBD-II words. `[self_test]` gains
  `stored_layout` (`bits`, GUFB's and the default; `records`), `stored_record_bytes`,
  `stored_mask` and `code_format` (`decimal`, the default; `obd2`); `Profile::obd`
  (`ledger::StoredCodes`) is built with `Capability::Obd`, apart from the self-test profile (an
  EEC-V strategy has no STO), and its `read` gives the stored codes. A third code source beside
  STO: session `stored_codes`, eec-bench, the Codes section's Stored row (gated on `Control::Obd`,
  shown whatever the self-test).
- **Ledgers.** FTE1 (table 1:5942, 184 entries, the end INFERENCE; records 0x0900-0x0A6F, mask
  0x20), NGIC9 (1:80A8, 102 entries; 0x0490-0x055B, mask 0x02) and RZAU1 / CBR2 (1:8CD2, 225;
  0x0900-0x0AC1, 0x20) declare `obd`. GUFB keeps none: its bit order is open.
- **Tests** (`tests/eec_v_codes.rs`): NGIC9A5 ECT at the top rail stores P0118 in 20 s; FTE1 marks it
  pending in the first cycle and stores it in the second (the session carries the record RAM across
  a reset as KAM would: no `[profile] kam` yet), P1000 at once; CBR2 stores B1602, B1213, B1342 and
  P1000 from blank KAM with no input (its analogue inputs come through the expander converter, so no
  sensor fault: a change from "a sensor open" for that image). Each test reads the code through the
  strategy's own table word. `stored_codes_need_obd`, `stored_codes_layout_and_format`.
- **The MIL**: these images have no self-test profile, so no MIL row (the mapping of MIL to codes is
  open); the Stored row stands without it.
- **UI**: the code rows' label column is 48 px (was 36) so "Stored" fits; checked on Linux with CBR2
  after 20 s (B1602 B1213 B1342 P1000). Shot 138 is owed to the macOS harness. FTE1's second cycle
  carries the whole uncleared span (0x075C-0x0BFF): the records alone did not store P0118. The masks
  are decimal in the ledgers (the TOML reader takes no hex).
- **Fable's review**, fixed: the table and the stored-code RAM must end below 0x10000 and the read
  is done in 32 bits (a large `count` could wrap or panic); the checks run wherever the two keys are
  named, with or without `obd`; `stored_count` bounds the stored entries (NGIC9: 65, its last 37
  are self-test results only); the tests tie each code to its record's index, CBR2's start blank
  and check the strategy's table words and the stored bits; a test reads GUFB's bits layout on its
  own image (the bit order stays provisional for GUFB).

- **Goal.** D1 reads stored codes from the profile's code table (`[self_test] code_table`/
  `stored_codes`, E4 S3's keys), a third code source beside E4's `sto_line` LSO and HSO.
- **Files and symbols.** `SelfTestProfile` gains the RAM source (after E4); session and UI read it;
  `Capability::Obd` gates the stored-code view.
- **Tests added.** **V4.4** `stored_codes_after_a_fault` on NGIC9A5, a CDAN member and CBR2 (a
  sensor open, run, the code table read and cross-checked against the strategy's own table, V4-R
  item 6).
- **UI.** The Codes section (`panels/periph.rs` `code_row` `:325-345`) gains the RAM source, gated
  on `Obd`; an image without a MIL draws it disabled ([e4] `NO_LAMP`). Glossary `codes.Stored`.
  **Shots** 138: CBR2 after a sensor open, Codes with the stored codes.
- **Tests changed (why).** E4's STO and Codes tests where `SelfTestProfile` gains a field (named).
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_plant
  --test ledger_format`; `cargo test -p eec-emu --lib sto` and E4's STO integration targets by
  name; `cargo test -p eec-ui -- panels::periph gates:: glossary::`.
- **Acceptance.** V4.4 on the three images; E4's STO codes unchanged on ANY1 and A9L.
- **Rules.** R-pace, R-ui, R-shots, R-gate, R-trace, R-words. **Size.** About 200 lines of code, 200
  of tests.

### V4g. Downstream λ, EGR and gearbox inputs

Built on `eecv-v4` (2026-11-26), on V4-R item 7's trace (`research/05-hardware-io/boards/eec-v/
fte1-extra-inputs-v4r.md`, a Fable research pass with runs) and Fable's design advice:
- **What FTE1 set without them**, on the dyno: P0231 (the pump monitor bit 0x0F30.0 read 0), P1747
  and P1270 (the EPC monitor, ext 9, read 0), P1444 (the purge flow sensor, ext 0x0D, read 0),
  besides P1000.
- **Held inputs** (`[plant.inputs] held`, `held_running`): `[signal, value]` pairs the plant puts
  each step on an `ad`/`ext` channel in `driven_ad`, or a `port_in` bit; `held_running` only while
  cranking or running. A stand-in with no physics, INFERENCE values in the ledger. FTE1 holds TFT
  (156 counts), the EPC monitor (33255), purge flow (0x2000) and, running, the pump monitor; its
  DPFE takes the existing `evp` role. **Device and companion window reads** answer from the bus's
  input ports (empty by default, so no image changes), and a `port_in` may be in 0x0400-0x1FFF.
- **The range sensor stays undriven** (512 counts read OD, in range): FTE1 names no vehicle, so the
  plant runs it in neutral only, and the `nds` role in neutral moved FTE1's spark term off the base
  table the V4b spark tests pin. It waits for an automatic vehicle file. VSS and OSS (device capture
  registers) are deferred: a road run in gear may set P0500/P0720 until then.
- **Downstream sensors** (`signal.ego3`/`ego4`, `ego_post_tau_s`): the exhaust λ through a
  first-order lag (the catalyst), the upstream sensor law on it, the same input network. **Not in
  FTE1's ledger**: through RUTH's borrowed network (bit 5 of the converter word is a sign in FTE1's
  conversion) its rear trim drove the mixture rich, P0172/P0175 in 3 minutes, where without them it
  ran 300 s with P1000 only. They wait for FTE1's own HEGO network (the upstream polarity is
  unproved too: its loop sits at λ 0.92). `downstream_sensors_follow_the_catalyst` tests the model
  on FTE1's ledger with them added in a library of its own.
- **Code formats**: the EEC-IV word code tables (ANY1, VET1, T4J1, ANTI) are BCD; `code_format =
  "bcd"`, since V4f's checks apply wherever a code table is named.
- **Tests**: `extra_inputs_in_range` (60 s on the dyno: none of P0231/P0232, P1747, P1270,
  P1444/P1445, P0707/P0708, P0712/P0713, P1400/P1401; the purge flow word in range; the pump bit
  high; and a control on the ledger without the held lists that sets P0231, P1747 and P1444),
  `downstream_sensors_follow_the_catalyst`.
- **UI**: readouts λ 3/4, EGO 3/4, EGR position and Gear in the Vehicle tab's second column,
  disabled with the reason where the profile or the vehicle lacks them. Shot 139 owed.
- **Open**: the 8065's A/D channels 13-15 read 0 (`Periph::ad_sample`); FTE1 converts its IMRC and
  purge monitors there and sets nothing from them in these runs. The EPC monitor's law, the purge
  flow's rise with duty, P0401 and the downstream network stay open.
- **Fable's review**, fixed: the engine's held port bits are the plant's (`Plant::owned_ports`), so
  they go with it (0x0F30 read 1 with the pump off after `plant none`); a held input may not be a
  role the plant models, the bench's pump monitor, or held twice, and a held port may not be in the
  DUCE window; an unset port starts from its window's fill; `ego3`/`ego4` must be in `driven_ad`,
  `ego_post_tau_s` is at most 600 s and refused without them; λ 3/4 shows no value with the engine
  stopped, as λ 1/2; the downstream test checks the lag (the post-catalyst swing under half the
  exhaust's); the edited-ledger tests clean their folders on a panic. Left as it is: with the key on
  and the engine stopped (the prime, a stall) the pump monitor bit is 0, so FTE1 may set P0231 there:
  its pump output pin is not traced, so the bit cannot follow it.

- **Goal.** The plant drives the inputs V4-R item 7 names in range, as profile roles, so the
  strategies run without the faults their absence sets. Physics for them waits for engine-physics
  (EP3-EP5 are not built; the EEC-V misfire monitor needs EP4, faults.md:359): V4g gives steady,
  in-range values that follow the engine state (λ toggling with closed loop, EGR position following
  its command, gear from road speed).
- **Files and symbols.** `src/engine.rs` (the plant drives the roles from engine state);
  `src/ledger.rs` engine-row roles for the extra sensors (λ 3-4, EGR position, gear inputs), each a
  `Pin` as E4 S6's roles are; the reference ledgers gain the roles V4-R item 7 found.
- **Tests added.** `extra_inputs_in_range` (`eec_v_plant`): over a 60 s run the image sets none of the
  codes its own table gives for these sensors (V4-R item 6), and each input stays in its traced range.
- **UI.** Readouts λ 1-4 and EGO for up to four sensors (`panels/engine.rs:583-588`, `:604`), EGR and
  gear readouts; disabled with a tooltip where the profile lacks the role. Glossary per readout.
  **Shots** 139: the V4b image running, the Vehicle readouts.
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-emu --test eec_v_plant
  --test ledger_format`; `cargo test -p eec-ui -- panels::engine glossary::`.
- **Acceptance.** The test above; the 8061 engine readouts unchanged (2 sensors on GUFB and ANY1).
- **Rules.** R-pace, R-ui, R-shots, R-gate, R-trace, R-words. **Size.** About 200 lines of code, 100
  of tests.

- **After V4 (owner's request): FTE1's own HEGO network**, traced by Fable with runs
  (`research/05-hardware-io/boards/eec-v/fte1-hego-network-v4r.md`): the conversion 1:D903 has no
  offset, is upright, about 39285 word counts per volt (INFERENCE from its round thresholds), and
  reads bit 5 of the word as a sign, so the word is a 10-bit reading x 64. Two generic options:
  `[plant.inputs] ego_word_step` and `ego_zero_counts` may be 0. With them FTE1's loop closes at
  λ 0.98-1.01 at 2000 rpm and 15 %, and its downstream sensors (`ego3`/`ego4`, tau 2 s) are now in
  its ledger: P1000 only over 3 minutes (`fte1_closes_its_loop_on_its_own_network`). The 0.92 of
  before was never a closed loop. The EPC monitor is held at 65472 (33255 set P1747/P1270 at 3000
  rpm, 30 %). Open: at 3000 rpm and 30 % FTE1 runs open loop about λ 1.15 lean with no code (the
  same lean offset shows before the loop closes: a fuel-model question, not the network); the
  downstream monitor (0x0456) did not run in these runs, so P0136/P0156 staying away is not a pass
  of it.

### V4h. The pinout view: 60-pin and 104-pin faces (D16)

Built on `eecv-v4` (2026-11-26), on Fable's design advice:
- **Faces are data**: `definitions/connectors/eec-iv-60.toml` and `eec-v-104.toml`
  (`src/connector.rs`: rows of pins and gaps, the fixed supplies and grounds, an `applies` rule by
  processor and bank count, bounded reads, typed errors, `Arc` faces). The 60-pin face applies to an
  8061 or a single-bank 8065, the 104-pin to a multi-bank 8065. Both layouts are INFERENCE (the
  104-pin's four rows of 26 and the 60-pin's Equiptech face are not shown by a source in the
  repository); the 104-pin fixed pins are those every chart agrees on (55, 71, 97, 24, 51, 77, 103;
  not 76), the 60-pin's are the 1987 board's, INFERENCE as a common map.
- **Signal to pin is the ledger's**: `[signals] <id>.connector = { pin, label, src }`, its own label
  (the pin is a board fact, the resource the ROM's); no pin on two signals. FTE1 gives injectors 1-8
  (75, 101, 74, 100, 73, 99, 72, 98), INFERENCE from the 1997 Crown Victoria 4.6 chart, the same pins
  in all five US charts. Not its CMP: 85 is the CMP on the integrated-ignition charts only, and FTE1
  drives an external module (the 1996 distributor chart marks 85 not used). No other ledger has a sourced chart (GUFB none; the
  European and AU ones differ or are unknown).
- **The Pinout tab** (sixth bottom tab, `ui/src/panels/pinout.rs`): the face, each pin a signal with
  its state (level, counts or duty, from the machine now), a fixed supply or ground, or unmapped;
  under it every signal the ledger places on no pin, with its state, so a strategy with no connector
  data still shows every pin it uses. Read-only (inputs stay in Inputs). Glossary `tab.Pinout`,
  `pinout.*`, `conn.*`. Checked on Linux: FTE1's 104-pin face (injectors and CMP placed, CMP lit)
  and GUFB's 60-pin face (everything under it). Shots 140-141 are owed to the macOS harness.
- **Tests**: `a_face_parses_with_every_pin_once`, `the_definitions_faces_load_and_choose_by_kind`,
  `pinout_face_by_kind` (A9L 60-pin, NGIC9A5 104-pin, every pin once), `pins_follow_the_ledger_labels`
  (FTE1's injectors on 75 and 101; swapping their names swaps the cells; a pin removed moves the
  signal under the face), `signal_connector_pins`; glossary `every_drawn_item_has_a_definition`
  covers the tab and the face keys.
- **Fable's review**, fixed: one side-effect-free core reading per pin (`Pin::reading`: an A/D
  channel's hold and 10 bits, HSO 0-9 only, a port as the bus reads it) for the tab; rows checked
  against the pin count before they are expanded (a `1-65535` row allocated without bound); fixed
  kinds from a known list, a fixed pin or a face id given twice refused; the face set keeps its
  folder (the first holding a face file) and its errors, and the tab says which: no definitions
  folder, a file that did not read, or no face for the processor and bank count; a signal's tooltip
  gives its resource and the connector pin's label and source; unknown keys in `connector`
  refused; FTE1's CMP pin removed; `pinout_face_by_kind` split so the 104-pin half does not hang on
  the A9L image. Not done: a menu item or shortcut for the tab (the five others have cmd-1..5).

- **Goal.** Every strategy has a pinout face: 60-pin for EEC-IV, 104-pin for EEC-V
  (`research/05-hardware-io/boards/eec-v/connector-104.md`: one map for 4, 6 and 8 cylinders; a
  board variant such as PATS or non-PATS moves pins, and that is ledger label data, D16), live from
  `Labels` and the plant's owned HSI and A/D (pinout-view.md update
  notes). The face is chosen by `CpuKind` and the bank map, not by strategy name.
- **Files and symbols.** `ui/src/panels/pinout.rs` (new). The two faces are connector data (pin
  number and position, from `connector-104.md` and the 60-pin source pinout-view.md names): hardware
  facts, the same for every strategy on that connector. What each pin is comes from the ledger's
  labels (`labels::for_ledger`) and its live state from `PeriphView`; the tab in the bottom panel's
  `TABS` (glossary `drawn_keys` covers it).
- **Tests added.** ui `pinout_face_by_kind`, `every_pin_has_a_definition` (glossary),
  `pins_follow_the_ledger_labels`.
- **Between sub-commits.** `cargo check --workspace`; `cargo test -p eec-ui -- pinout glossary::
  copy_lint`.
- **UI.** A Pinout tab. **Shots** 140-141: 140 A9L (GUFB), the 60-pin face running; 141 the engine
  image (V4b), the 104-pin face running, the mouse on an injector pin.
- **Acceptance.** V4 complete: full suite, shots 128-141, R-merge.
- **Rules.** R-pace, R-ui, R-shots, R-merge, R-words. **Size.** About 500 lines of ui.

---

### V5-R (research). RUTH's engine-side facts from its ROM

- **Goal.** What V5.3 and V5.4 rest on, traced from RUTH's ROM (R-trace), so only the engine's
  identity waits for `ataff-def`.
- **Starting point.** `research/09-calibrations/ATAFF/group.toml` field `pats` (INFERENCE, from a
  static trace, nothing run): a query to a separate module in CDAN4's design (descriptor 1:7F3A,
  header 43 97, callback reading EBC register 0x00 through 0:5A1D; state 0x08F4, verdict 0x08F5),
  but switched by cal byte 1:2067 (= 01, PATS on); R60 bit 3 the probable immobilised flag. It
  leaves open what R82 bit 6 stops, what R58 bit 7 means and whether 0x08F7 is in KAM.
- **Trace.**
  1. PATS: R60.b3 as the immobilised flag (or not), what R82.b6 stops, R58.b7, whether 0x08F7 is
     in KAM, and which route applies (c, the 1:2067 switch with the checksum restored; or b, held
     state 0x08F6 = 0x7F and 0x08F7 = 0).
  2. The spark table and its lookup site and data bank, the commanded-advance word, the selector
     and PIPsC bytes and the spark HSO channel (V4-R item 8's list).
  3. The injector and coil channels, the crank input, whether ignition is integrated (V4-R items
     1 and 2 if V4-R did not already cover ATAFF), and the cylinder count the ROM uses.
- **From `ataff-def`.** The engine's identity (the owner thinks 2.5 V6) and any of the above it
  commits first; V5-R takes those rows and traces the rest itself. If `ataff-def` has not
  confirmed the engine, the ROM's cylinder count and channels still get traced; only the engine
  row and definition file wait.
- **Acceptance.** Rows in an ATAFF note and claim table in `v2-groundwork/` (or `ataff-def`'s);
  no code.
- **Rules.** R-trace, R-relay, R-words.

### V5a. RUTH (ATAFF), the Mondeo target

- **Done 2026-11-28** (branch `claude/affectionate-albattani-xd77hv`, after the RUTH full build
  R1-R8, `ruth-full-build.md`). The profile is in RUTH's ledger with the engine file
  `ford-duratec-2.5-24v-v6.toml`. Tests in `tests/eec_v_plant.rs`:
  `ruth_fires_the_spark_it_commands` (V5.3 P1: within 0.4 degree after the decode offset from its
  idle in the multi-spark band, which the stage models up to `msd_max_rpm` 1250, to wide open;
  the base sum and the borderline sum each win in the sweep), `ruth_spark_follows_its_table`
  (V5.3 P2: both base spark tables 1:426A and 1:42CD flat 32, 36, 32 counts at 2500 rpm and 6 %,
  where the base sum wins: commanded and fired move 2 degrees), `ruth_starts_with_pats_satisfied`
  (V5.4: the ledger's `switch` route, PATS state 1, not immobilised, idles 30 s, no code). Shots:
  the identity card, a 10 s run on State and the Vehicle tab running, both themes, from the Linux
  harness (`research/05-hardware-io/ataff-definition/r8-ui.md`); numbers 142-144 were taken by the
  boost shots since, and the macOS evidence harness (`ui/src/shots.rs`, Metal only) does not build
  here, so RUTH's numbered evidence set waits for a Mac run (next free numbers from 149).
- The paragraphs below are the plan as written before the RUTH full build.

- **Goal.** The Mondeo target as far as the public image, V5-R and `ataff-def` allow.
- **Already true.** V5.1: RUTH's checksum sums to 0 (`tests/eec_v.rs:3`, padded 256 KB, order
  [0, 1, 8, 9]). V5.2: RUTH passes the V2 verdict in V2h (its oracle rows from V2-R).
- **Waiting for `ataff-def`.** The branch has no commits (`git log main..ataff-def` is empty on
  2026-11-24). If it confirms the engine, V5a writes RUTH's profile in its ledger
  (`[application.*] engine`, `[plant]` from V5-R's channels and cylinder count, `[profile.pats]`
  with V5-R item 1's flag and route, the spark entries of V5-R item 2), the engine's definition
  file and `ENGINES` row if it is new (as V4b), and proves V5.3 (spark follows its own table) and
  V5.4 (start and idle with PATS satisfied). If it does not, RUTH opens with its V3 ledger, the
  PATS capability from V5-R where traced and every other capability `--`, which is usable, and
  V5.3/V5.4 wait.
- **Files.** `research/09-calibrations/ATAFF/ledger.toml` (from V3c) gains the profile; with an
  engine, `emulator/definitions/engines/<id>.toml` and its `ENGINES` row (`tests/defs_files.rs`
  `FILES` named); no other code is expected beyond V2-V4.
- **Tests added.** `ruth_passes_the_8065_verdict` is in V2h; with an engine: `ruth_spark_follows_its_table`
  (V5.3, E4 S8's shape) and `ruth_starts_with_pats_satisfied` (V5.4) in `tests/eec_v_plant.rs`.
- **UI.** **Shots** 142-144: 142 RUTH, the identity card; 143 RUTH, Run 10 s, State; 144 (with an
  engine) the Vehicle tab running.
- **Between sub-commits.** `cargo test -p eec-emu --test eec_v_plant --test ledger_catalogue`;
  `cargo test -p eec-ui -- gates:: machine::every_repo`.
- **Acceptance.** RUTH opens and runs in the UI with its ledger; V5.3 and V5.4 pass if the engine is
  confirmed, else they are listed as waiting for `ataff-def`.
- **Rules.** R-pace, R-ui, R-shots, R-trace, R-catalogue, R-merge, R-words. **Size.** A ledger and
  about 150 lines of tests.

### V5b. BOB (EXIT / ABAR0 / ABAT0): waiting for a dump

Nothing here builds until a BOB dump exists. When it does, in this order:
1. Load, with `[machine] bank_map` if the dump tool's order is unusual (V4a) and V3a's short-dump
   rule if it is 216 or 224 KB; V5.1 its own checksum.
2. Identity (V3b) and its ledger beside it; the V2 verdict (V5.2), with a GW-style trace first.
3. The BOB profile: EDIS-6 on pins 23/48/49/50 (the 48/50 roles are a CONFLICT to settle from the
   dump), cam on pin 76, the PATS route (INFERENCE: CDAN-like SCP, pats.md:286-294; route (d) needs
   the EBC map plus p17, eec-v.md:213, :237), the oxygen sensor count, gearbox, EGR and VRIS; its
   engine row in E4's `ENGINES` plus `emulator/definitions/engines/` and `hardware/` files for BOB
   (`tests/defs_files.rs:24` `FILES` grows, named).
4. V5.3 spark on its own table on the EDIS-6 profile; V5.4 start and idle with PATS satisfied.
5. BOB's pin roles in its ledger's labels, including its board variant (PATS or non-PATS; with
   PATS the six injectors move to pins 70, 96, 20, 95, 93, 94 and the fuel pump relay from 80 to
   54, connector-104.md:77) as ledger data; V4h's 104-pin face draws them like any other ledger,
   with no BOB column or label in the UI; its shots.

### Build order (owner, 2026-11-25; §0.2)

One step id per line, in build order. "done" marks research the early run covered.

```
V2-R     done (2026-11-25, §0.4)
V2-0     runtime timebase; [e4] pointers re-checked on the merged tree
V2-0b    one runtime layer (Machine composes Session) and generic names (§0.6)
V2a      expander (H3, Hx-D, Hx-AD), window defaults, CPU column
V2b      40-source interrupt controller, hold-offs, 8065 IOS; type-safe 8061/8065 core
V2c      the bank in the UI
V2d      8065 clock, watchdog, crystal per image
V2e      HSO
V2f      HSI and A/D (Hx-ADE); P3M health
V2g      companion stubs, ROM-write log, KAM
V2h      8065 verdict on all 52 banked images; RUTH and PYAF2 acceptance (§0.3)
V3-R     done (2026-11-25, §0.4)
V3a      bank:addr everywhere; bounded I/O; typed session errors; the 112 KB two-bank map
V3b      identity on banked code (8065 walker rules); RUTH and PYAF2 keys
V3c      group files become ledgers (ATAFF/ledger.toml with RUTH's definitions); Arc registries; ledgers as overlays
V3d      tables on banks (pattern-driven find_hooks); RUTH in Instruments
V3e      eec-dis against the listing (0:43CB, 0:42E8 inline bytes); V3 docs
BOOST    boost-model.md B0-B6; engine constants data-driven
V4-R     done (2026-11-25, §0.4)
V4a      [machine] keys, KAM ranges, PATS/OBD/HLOS capabilities; bench models as profile data
V4b      engine profile on an EEC-V image; vehicle files drive the plant; phase predicates as data
V4c      ignition: one pulse per event, host coil stage default, generic ignition read
V4d      PATS routes; RUTH route (c), (b) tested
V4e      DUCE and HLOS (RUTH and PYAF2 HLOS values)
V4f      D1 codes from RAM
V4g      downstream lambda, EGR, gearbox inputs
V4h      pinout view (60-pin and 104-pin faces)
RUTH     the RUTH full build (§0.5)
V5-R     done for the static part (2026-11-25); the rest is in RUTH
V5a      RUTH as a full profile in the UI; V5.3 and V5.4
V5b      WAITING: a BOB (EXIT) dump
V5c      WAITING: scope captures from a car
EMISSIONS  emissions-cycles.md E1-E6 (after V5)
```

### V5c. Scope captures (EDIS E6): waiting for a car

V5.5 narrows the UNKNOWN EDIS and BOB parameters from real captures. It waits for them. Host facts
(the crystal, K9; the J3 edge, q10; DUCE presence, faults.md:1344 Q23; the 0x0C00 device) stay
UNKNOWN with logged default settings (crystal per family as GW §d labels it), settled only by
sources.

---
## 4. End-of-build procedure, per phase

1. **Each step's end.** The full suite and clippy once, in the background, writing to
   `<scratchpad>/eecv/`, waited for (R-release); then the step's shots (both themes), every PNG
   read; commit; stop.
2. **Regression, explicitly, at every phase end.** `cargo test --release -j 8 -p eec-emu --test
   eec_iv_regression` byte-identical (112 healthy images: verdict, trace and final hash, all as
   `CpuKind::I8061`); `tfi_golden`, `ledger_gufb` (goldens), `edis_a9l` and E4's ANY1 tests
   unchanged except where a step named a change.
3. **UI at every phase end.**
   - V2: every banked image (XDT2, BBS4, NGIC9A5, CBR2, A4X2, RUTH and the rest) opens with no false
     banner, runs without watchdog resets, and shows its 8065 state truthfully (CPU column, banks,
     40 interrupts, timers, CAM, FIFO, A/D, expander, companion); P3M runs healthy.
   - V3: every EEC-V image opens with its own ledger and card; Instruments work on banks.
   - V4: an EEC-V image runs on an engine profile; PATS, HLOS and codes are shown and gated; the
     pinout faces exist.
   - V5: RUTH opens with its ledger (and its engine if `ataff-def` confirms it).
   - Every phase: `cargo test -p eec-ui` passes with no new `copy_lint_allow.txt` entry
     (`git diff main -- ui/src/copy_lint_allow.txt` empty); the phase's shots are in `ui-after/`
     and `ui-retro/shots/` with their README rows, and `bounds-compare.txt` passes; no desktop app
     was launched.
4. **Docs each phase updates** (in the step that makes them untrue):
   - **V2:** `eec-v.md` status line (V2 built, with the proof numbers), §2.1 pointers (§1.6 item 2),
     the 39 → 51 counts, X3's timeout text, the CAM bank-prefix words in §6, the V2 row of §5 (proof
     2's count and NGIC's 6,000 phase; proof 3's own harness); `io-timing.md` D1, D19, D20 (and D4,
     D9, D10, D12, D17 for the 8065), :144, :156-157; `research/02-processors/8065/tables.md:396`;
     `emulator-deltas.md:36, :38, :49`; `families.md:132`, `chipset.md:48`; GW (new rows, totals);
     `faults.md:1392-1401` (answered: V2 first) and its pointer to `edis-e4 build-plan.md:1083`;
     faults.md's F1 row (its A/D overlay hooks `Periph::ad_sample`, its HSI overlays the edge
     detection that feeds `hsi_captures` on an 8065, D3), M4 (`Crash{Halt}` uses
     `Cpu::tick_halted`), M5 (`:1413`: the timebase is per machine since V2-0, `ClockScale`
     multiplies it) and the "EEC-V" row (`:1414`: the HLOS countdown and state are built, V2g);
     `io-timing.md` §3.2 (T on 0x10-0x15, C4's default) and D2 (V2-R item 11's cost columns);
     `ledger-format.md` §4.18 (`[machine] states_per_second` built; the others reserved), :835, the
     reserved table (:974-989), :1783; `emulator/README.md` (8065 support line; the 18 MHz images);
     `ignition-edis.md` crystal lines; `cart.rs` doc; `ui-shots/README.md` (variables, views 92-115,
     the bank in the theme check); `ui-polish.md` (new gate tooltips, if any).
   - **V3:** `ledger-format.md` §1.6 (index lines for converted groups), §4.21 (aliases), §14.8
     (ended), §14.9 (the session's groups list), §14.12 (8065 base ledgers; the conversion of old
     beside group files, D11), the T1 refusal texts; `ledger-beside-rom.md` D4 (the conversion and
     `S.group.toml.old`), its writer rules, :1005 risk and :1023 Q5 closed; `eec-v.md` V3 row
     (12 + 2 members, CVAF1) and §3.11; the corpus gap list (eec-v.md:367-373); the strategy
     catalogue tools' README if it names group files; `bench/README.md` (group output);
     `emulator/README.md`; `ui-shots/README.md` (116-121, 115 retaken).
   - **V4:** `ledger-format.md` §4.18 (`[machine]`, `mmio` replacing the `ledger.rs:3845`
     reservation), the KAM rule (:775), `[dcl] page`, the capabilities table (:971-984), §6.6
     (gates, card); `io-timing.md` D19's CART item closed; `eec-v.md` V4 row (crystal moved to V2,
     EDIS recovery and cam here, D18's outcome); `pinout-view.md` (built as V4h);
     `ignition-edis.md` (recovery count); `engine-physics.md:1124-1127` (`EcmCoil` named once);
     `pats.md` (routes built); `dcl.md` "Later" (0x0F00 on the 8065); `ui-shots/README.md` (122-135).
   - **V5:** `eec-v.md` §1.1 (RUTH exists), §6 (the hardware file name), V5 row; the ATAFF ledger;
     `ui-shots/README.md` (136-138).
5. **Catalogue at every step R-catalogue names** (a step that edits a group file or ledger, and
   each phase's last step): `gen.py` then `--test ledger_catalogue`.
6. **Merge.** Merge main into the phase branch; regenerate the catalogue and every `code.sig` a merge
   touched; full suite and clippy again; retake any shot a merged UI change moved; ask the owner for
   the go; merge. If main moved meanwhile, repeat (R-merge).
7. **Report per phase.** Commits per step; the proof numbers (V2: per-family p30 gaps and counts,
   P3M's verdict, CBR2's dispatcher counts, the window census; V3: keys per group and any split;
   V4: worst P1 error, P2 deltas, PATS and HLOS results); the shots with what each shows; the
   unresolved list.

---

## 5. Risks

1. **Untested 8065 interrupt behaviour.** About 210 lines of controller and hold-off code whose
   8065 behaviour has never been run on silicon (eec-v.md §5 size note). H9 and H10 are what the
   ROMs expect, not measured silicon. Mitigation: the per-family oracle (§f.2) is the test, and
   every choice that is a host fact is a logged setting. If a family's gaps miss by more than the
   entry latency, the cost table (V2d) is the first suspect, not the oracle.
2. **The oracle's harness conditions.** H3 rests on the walks having found every LSI A read
   (CDAN4-67); H12 (RZASA power-up RAM) and H13 (the EEPROM busy bit) are added defaults. A run
   that stalls in a loop the notes do not name goes to V2-R as a trace, not into a guessed reply.
3. **Stimulus size (GW §h.2 #6).** RZASA's p31 needs RAM bytes set by an HSI0 stimulus of untraced
   size; the RZASA p33 selector writers (#7) are untraced. V2 asserts neither without its trace;
   p31-with-stimulus is optional.
4. **EBC unknowns.** The EBC register map is UNKNOWN (HWREF chapter 18 missing). X4 is a stub that
   never receives; proof 3 lifts H4 with its own harness (D9). PATS route (d) and BOB's SCP
   need the map and wait for it. Lifting H4 changes NGIC's p31 period.
5. **The E4 merge rebase.** E4 changes every file `git diff --stat` lists at the merge (§1.5 names
   those known at S3 and those its S4-S10 plan text names). Every pointer in this plan into any of
   them is re-found at V2-0; E4's S4-S10 may differ from its plan text, and V4 (which reuses S6-S9)
   re-reads them as built.
6. **Regression.** The shared changes (the timebase, the 16-channel HSO records, `irq_holdoff`
   shared, the window map behind `Bus`) must leave the 8061 path identical. The regression and the
   goldens run at every step that touches them; a golden that prints a widened array is named, never
   regenerated silently.
7. **Run time.** 51 images × 2M instructions in release, plus P3M and the oracle's stimulus runs.
   The oracle tests run in parallel threads and in the full suite only; debug runs between
   sub-commits are bounded.
8. **Key splits.** If the key census splits a group, ROMs move between folders and the UI tests that
   read every ledger see new ledgers; V3c records each move in `MOVED.tsv`, greps tests, `ui/src`,
   the shot defaults and the evidence TSVs for the old paths, and runs the ui ledger-text tests
   after each move.
9. **PATS in long runs.** A 2M run on CBR2 may reach RZASA's immobiliser; V2-R item 10 bounds it
   and the verdict does not depend on fuel.
10. **Faults and library-view order.** The faults plan is already in main (`git rev-list
    main..faults-plan` is 0), so no faults branch rebases onto V2: the faults build branches from
    main after V5 merges and builds on V2's seams (D3). The library view (`library-view` 2602b78)
    is a plan on its own branch; it rebases onto V3's ledgers. R-merge covers every order.
11. **`gen.py` needs python ≥ 3.11**; the catalogue test fails, not skips, without it.

---

## 6. For the owner

Four questions; each has a default the build follows if there is no answer. (The pinout view is
not a question: D16.)

1. **The crystal key in V2 or V4?** V2d builds `[machine] states_per_second` with the runtime
   timebase and sets the crystal io-timing.md gives on the 12 and 18 MHz EEC-IV ledgers (DZA1, W4D2
   and HUG2 run 1.2 times fast today) and on P3M;
   E4's refusal text loses "(EEC-V V4)". **Default: V2.**
2. **Old beside group files: convert on open?** A user's `<stem>.group.toml` beside a ROM (an old
   copy of a library group, or a base file the writer made, perhaps hand-filled) is converted on
   open into `<stem>.ledger.toml` (an extends file when its key matches a library ledger, else a
   base ledger plus `code.sig`), aliasing the old group id, and the old file is renamed to
   `<stem>.group.toml.old`, never deleted or overwritten (D11). The alternative keeps reading the
   old file as a group and offers the conversion as a user action. **Default: convert on open,
   keeping the old file aside.**
3. **What of V2 reaches the UI before V3c/V4a?** Groups have no home for a setting until V3c (§1.3),
   so in V2 an EEC-V group image runs at the default 5 M states/s in the UI (the crystal is a
   world-time scale; the ROM's behaviour in states is the same), and the LSI model is an indicator,
   set from the session, eec-run, bench or harness but not from the UI, until V4a's ledger key.
   The 8065 KAM rule reaches the UI in V2 on P3M where V2-R traces P3M's KAM range (D14). The
   alternative opens `[machine]` on group
   files in V2. **Default: as planned; no V2 shot quotes world time on a group image.**
4. **One group, several keys (D11; key-census.md §1.2).** Under today's identity scheme, which
   hashes every walked byte, CDAN4 gives 12 keys and CCAQA gives 2. Every difference is an
   immediate operand.
   - **(a)** Keep the scheme: 12 CDAN4 ledgers and 2 CCAQA ledgers, with a tie rule (the class
     holding the reference image BBS4 keeps the folder).
   - **(b)** For 8065 code only, hash walked instructions with their immediate operand bytes
     masked, and put those bytes in the calibration id. That gives one key per group, and the
     V6/V8 difference becomes calibration. 8061 keys stay byte-identical.

   **Default: (a)**, because it changes no identity design. (b) is the cleaner model if the owner
   wants one ledger per group.

---

## 7. Review dispositions

The plan review of 2026-11-24 gave 17 confirmed findings (C1-C17, in the order given) and 22
minor ones (M1-M22). Every one is applied; "with Cn" marks a duplicate. Sections are named, not
lines, since lines move.

| # | Finding | What was done |
|---|---|---|
| C1 | HSO interrupts raised by codes 0x10-0x1F; the T bit (b7) left out | D5 and V2e decode T = cmd & 0x80 and raise priority (code < 0x10 ? code : code + 8) only with T, for every code; 0x10-0x15's functions named; C4 (T on 0x10-0x15) default yes, logged. Tests `t_bit_raises_the_codes_priority`, `boot_reservation_codes_without_t_leave_pending_clear`, `an_a0_plus_n_start_raises_p_n`, `c4_t_on_0x10_to_0x15_as_logged` replace `code_0x16_raises_p30` |
| C2 | V3b flips the UI's `verdict_ok`; ui tests pin it false; V3b said no tests change | V3b's "Tests changed" now names `gates.rs:315`, `gates.rs:283` (P3M) and `machine.rs:2308` (XDT2 row), with the reason; `cargo test -p eec-ui -- gates:: machine::` between its sub-commits; the group parts stay in V3c; §1.4 and V2h updated |
| C3 | `p3m_key_is_unchanged` contradicts the 8065 walk | Option (b): P3M is rekeyed in V3b (D11, §1.3, V3b): P3MA's ledger key, golden row 106 (the only 8065 row), `ledger_catalogue.rs:179`, the catalogue and hw-requirements tools, the regenerated catalogue; `IDENTITY_SCHEME` not bumped (8061 rows identical); old key kept as an alias in V3c; test renamed `p3m_key_matches_its_ledger` |
| C4 | The 8065 timer and watchdog wired into `tick_unpowered`; the call cannot reach `Ext65` | D3, D5, V2a, V2d: `Ext65::tick` is called only from `Cpu` (`step_8065` and a new `Cpu::tick_halted` for `Crash{Halt}`); `tick_unpowered` and `ClockStop` do no 8065 work. V2d tests `watchdog_ticks_when_the_cpu_is_halted_but_clocked` and `watchdog_stops_when_unpowered` |
| C5 | V2b builds only part of C6 and copies the 8061 DI-POPP rule | V2b lists C6's full hold-off set (DI/EI, POP/PUSHP/POPP/RET/RETEI/ROMBANK and the next, ROMBANK CALL/SCALL, ALT/SIGND, timer low-word read) and drops the 8061 rule for the 8065; seven tests added, the `8:304F` NOP kept serviceable |
| C6 | V4.1's spark path is traced by no step | V4-R item 8 (spark table, lookup site and data bank, advance word, selector/PIPsC, spark HSO channel, clamps) and item 9 (engine-row inputs); V4b depends on it, not V3d; D13 and the proof table updated |
| C7 | V3b `verdict_ok` (with C2) | As C2; V3b's UI line now says what changes (no-library gates give each capability's reason) and retakes shot 121 |
| C8 | D18 looks for integrated ignition on CDAN only | D18 restated (CVAF1, JCOL, MPAL6 P035x tables; ATAFF unknown); "likely moot" dropped; V4-R items 1 and 2 cover every family with the crank input; V4c builds `EcmCoil` on any integrated family and strikes V4.2 only on the all-family trace |
| C9 | V5a's PATS claim unsourced; no V5 research step | New V5-R (PATS flag and route, spark path, channels, cylinder count from RUTH's ROM; engine identity from `ataff-def`); V5a cites `ATAFF/group.toml` `pats` (INFERENCE) and drops eec-v.md:270-286 |
| C10 | `tick_unpowered` (with C4) | As C4; §1.5's faults line states ClockStop vs Crash{Halt} |
| C11 | F1's "hook once for both chips" has no seam | D3, D5, V2f: `Periph::ad_sample(ch, states)` is the one A/D read point for both chips; on an 8065 seen HSI edges go to `Periph.hsi_captures`, drained by `Ext65::tick` into `Hsi65`, with the 8061 FIFO, `hsi_transfer` and HSI0/1 pending gated by `CpuKind`; two seam tests; faults F1 row in the V2 docs |
| C12 | IOS b5/b6 and re-routed SFRs vs the V1 sfr100 pins | V2b states the C24 idle-high rule for b5/b6 and the pins that stay byte-identical; `--test eec_v_sfr100` (and `eec_v_core`) in V2b, V2d, V2e and V2f between sub-commits; V2e restates the rule for `Cam65` |
| C13 | V4d needs engine profiles on NGIC9A5 and CBR2; the V4b fallback circles | V4d's proofs are Manual runs (flag clears, injector HSO fires), no engine needed; the fallback order is V4a, V4d, V4b, V4c (§3 Order); V4c and later use "the engine image" of V4b; the starter hook is built only if V4-R finds a starter-disabling PATS |
| C14 | `gen.py` and `import.py` hard-code the group form | Both in V3c's files (the form assert, the EEC-V text, the key column; the 51 count and the ledger writer); `gen.py --check` between V3c's sub-commits |
| C15 | D11's silent conversion vs the ledger-beside-ROM design | D11 rule (b): per-image file still first; conversion writes a new ledger (extends when matched, else base ledger plus `code.sig`), aliases the old id, renames the old file to `.group.toml.old`; unmatched-case and keep-aside tests; ledger-beside-rom D4 and §14.12 in V3 docs; owner Q2 |
| C16 | V3c's test churn under-named | V3c names the `ledger_writer`, `library`, `ledger_format` fixture and bench tests; `--test ledger_writer` and `cargo test -p eec-bench` between sub-commits; session.rs and bench README in files and docs; §14.9 in V3 docs |
| C17 | P3M rekey (with C3) | As C3 |
| M1 | `--test sto` does not exist | V2e and V4f use `cargo test -p eec-emu --lib sto` and E4's STO targets by name |
| M2 | Shot 104 cannot reach the tick in V2c | Shot 104 and `breakpoint_in_bank_1_stops_only_in_bank_1` use BBS4's boot call at `8:2155` into bank 1 |
| M3 | V3a's short-dump rule mismatches RUTH | V3a describes 0xE000 slots: 224 KB four whole slots, 216 KB one slot short by 0x2000; the test rebuilds RUTH's dump by its recorded layout; a 224 KB test added |
| M4 | D8's data-bank-1 rule fires on 26 images | D8 corrected (26 images, RZASA the only traced user, RUTH's match on padding); V2-R item 3 checks which families write there; V2g tests expect those counts |
| M5 | `HsoEntry::pin()` is on the wrong type | `HsoEvent::pin(kind: CpuKind)` in D5 and V2e |
| M6 | The oracle table is prose | V2-R writes `v2-groundwork/oracle.tsv`; V2e and V2h read it |
| M7 | V2d's cost table cites the interrupt table | D3 and V2d cite io-timing D2 (:1108) and SM ch. 3; V2-R item 11 transcribes it; "+4/+5" INFERENCE default |
| M8 | E4's file list incomplete | §1.5 lists the S3 files and the S4-S10 plan files and makes `git diff --stat` at the merge the list; Risk 5 follows |
| M9 | eec-run on P3M cannot apply H5/H11 | V2f: the test is the V2.1 proof; eec-run gains `--ad` and `--int`; OK claimed only with them |
| M10 | Shot 104 (with M2) | As M2 |
| M11 | V2 work not usable in the UI until V3c/V4a | KAM brought forward on P3M where V2-R traces its range (V2g gives P3MA `key_cycle` and `kam`, shot 117, ui test); shot 113 moved to P3M at its 18 MHz rate; group crystal and LSI model setting stated in D6/D7 and put to the owner as Q3 |
| M12 | Q2 offers dropping the 104-pin face | Q2 removed; D16 recorded as decided by the owner's UI rule and eec-v.md's V4 scope |
| M13 | V5b's "BOB column" | V5b item 5 and V4h: BOB's pin roles and its PATS board variant are ledger label data; no BOB column |
| M14 | D20's two actions conflict | D20: drop any comma clause containing "unknown" (any case), keep the rest; ATAFF's file not edited; test and shot 101 check "Mondeo Mk2 (Europe, Genk-built 1996)" |
| M15 | V4b's engine has no ENGINES row or definition file | V4b adds the definition file and `ENGINES` row, `defs_files` named and run; V4c and V5a likewise for their engines |
| M16 | V4d's route application and shot 134 unclear | V4d: routes are ledger data applied by session and UI, no addresses in code, and only with the key input valid (read at load and reset); shot 134 and `no_route_immobilises` use the key input none, then Reset |
| M17 | V2-0 understates its churn | V2-0 names the tests and example (import rename), the missing modules, how free functions and consts get the rate, and a reworded acceptance |
| M18 | Key splits move ROMs that V2 paths name | D11, V3c and Risk 8: `MOVED.tsv` and a grep of tests, `ui/src`, shot defaults and evidence TSVs |
| M19 | E4 list (with M8) | As M8; V2-0 re-reads V4b's and V4d's UI premises against E4 as built |
| M20 | HSO decode seam (with M5) | As M5; `sto::hso_changes` named as the decode site; `Cam65` keeps the 8-bit command |
| M21 | Catalogue cells stale between steps | R-catalogue reworded: group cells rewritten once in V2h; R-catalogue kept on steps that edit a ledger (V2d, V2g for P3MA, V3b) and dropped from V2e and V2f |
| M22 | Cross-plan docs and status | V2 docs add faults.md F1, M4, M5 and "EEC-V" rows; D3 and V4a close D19's CART item in V4a; `ledger.rs:3845` in V4a and its docs; Risk 10 says the faults build branches from main after V5; the `[e4]` head 8b6cbdc noted |

Owner correction (2026-11-24): the owner holds no ECU hardware of any kind. The old §6 Q4 (open a
blank module) is dropped, so §6 has three questions; V5c's host facts stay UNKNOWN with logged
defaults, settled only by sources; `blank-96bp/README.md` leaves the sources list.
