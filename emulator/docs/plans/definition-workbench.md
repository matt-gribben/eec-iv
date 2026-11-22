# Plan: definition workbench (discover, define, probe, remap; drivable by people and agents)

**Status:** planned, 2026-11-19; updated 2026-11-21. Built: phase 1 (the `phase1-*` merges, last
`8ea69fc`) and phase 4a (branch `ledger-4a`, merged `5287289`; extended by `ledger-ext`, `8f1fc90`;
the format is [ledger-format.md](./ledger-format.md)). For A9L the work of phases 2 and 3 was done by
hand, with a patched census build of `eec-bench` rather than tool commands: every calibration
lookup traced, run and defined in the GUFB ledger (`f11f35f`;
`research/05-hardware-io/a9l-definition/`, census rows 137 of 139, the other two RAM). Built on
branch `copy-details` (2026-11-22): the "copy details" action (ledger-format.md §4.20) and the
phase 2 minimum below it. The lookup record keeps each lookup's call sites (the return address on
the stack, `TableCursor::callers`; every A9L call site a held run records is in the census);
`src/details.rs` builds one table's or curve's details (layout, raw cells, each call with the code
around it and where each argument comes from, the stores after it, a ledger entry template); the
session and `eec-bench` answer `lookup_details` and `undefined` (the lookups read that the
definition lacks, each with its details on request); the UI has a Copy button on each table and
curve. Not built: the rest of phase 2 (static call sites, coverage, axis breakpoints, scalars and
flags), and phases 3, 4b, 5 and 6 as tool features. Queued: the same census and definition for
other strategies, ANY1 next. Nothing else below is implemented except what "Already in place" and
this paragraph list.
**Scope:** `eec-emu` core (`src/`), a new front-end crate for the agent interface, `eec-ui`.

## Goal

The emulator becomes the tool that **builds calibration definitions from the strategy itself**,
instead of relying on public TunerPro XDFs (the corpus has one, `research/10-sources/GUFB.xdf`,
for the A9L family, and none exists for the target EMA-100 Cosworth strategies). It also lets you
**remap**: change calibration values, see the module react, and export a corrected image.

A person drives it from the UI. An agent (Claude or another AI) drives it through the same
commands from a command line or an MCP server. Every definition entry carries the evidence that
supports it, labelled FACT, INFERENCE or UNKNOWN as in the research corpus, so a reviewer (or
another agent) can rerun the evidence rather than trust the author.

## Already in place (2026-11-19)

- **Lookup hooks for any EEC-IV image** (`src/tables.rs`): the 2-D table routine is found by its
  instruction pattern in all 113 public EEC-IV images, the 1-D function routines in 96. Every
  lookup is recorded with the table address, column count, rows read, live position, and (for
  functions) the input and the signs the caller asked for.
- **Built-in A9L definition** (13 tables, 11 curves on 2026-11-19; since 4a it is the GUFB ledger,
  and since `f11f35f` 24 tables and 99 curves, every calibration lookup A9L makes); tables marked
  confirmed when the module reads them with the defined column count.
- **Strategy identity** (phase 1, `src/identity.rs`, scheme 3): strategy id = hash of the program a
  static walk reaches (instructions, vectors, call arguments), calibration id = hash of the rest
  (jump-table cells included); ids carry the scheme (`v3-...`), and a verdict
  marks images that are not 8061 programs. The UI's A9L labels and the command layer's A9L-only
  commands follow the same identity; `info` and `definition` show it, and report a patched copy
  (A9L2) as related to GUFB without applying the definition. Checked on the 113 public images
  (53 strategy ids, `research/09-calibrations/strategy-identity.md`). The A9L definition applies
  by strategy id, to GUFB only: GUF1 and GUFA, which the old code fingerprint also matched, keep
  their tables at other addresses.
- **Instruments window** with live tables and curves, and the raw "found by lookup" lists.
- **Routines** (`src/routine.rs`): scripted runs on emulated time with checks. These become the
  agent's way to put the strategy into the conditions an experiment needs.
- **Command layer and command log** (phase 1, `src/session.rs`, `bench/`): every state-changing
  command is logged as a request (`load` with the path as given and an image hash); `eec-bench
  --replay` runs a saved log in a fresh session. Proof: `bench/tests/bench_a9l.rs`,
  `a_replayed_log_gives_the_same_machine` (identical RAM, registers, ROM and outputs; a log with
  a different poke gives different RAM).
- **Function lookups at their start only**: the cursor tracks a 1-D search by the stack pointer,
  so an interrupt that returns into the search loop no longer records a new function a few bytes
  in (67 of 123 entries on a 21 s A9L run were such before).
- **Raw inputs and outputs** in the command layer: `inputs` reads back A/D, HSI levels and square
  waves (any pin, `set_hsi_wave`; PIP with pulses per revolution); `outputs` returns the recent
  LSO changes and HSO commands, for strategies with no engine model.

## Design principles

1. **One command layer in the core.** Load, run, set inputs, read RAM, list lookups, disassemble,
   edit a cell, snapshot, restore, compare. The CLI, the MCP server and the UI are front ends to
   it, so they cannot drift apart. The core stays dependency-free; JSON and MCP live in a new
   workspace crate (`eec-bench`, name to be decided).
2. **Evidence primitives and a ledger, not an automatic namer.** The tool finds and measures;
   naming is a claim with evidence attached. The tool can propose ("this table is indexed by the
   variable fed by the RPM normaliser"), but the proposal is INFERENCE until an experiment
   confirms it.
3. **Reproducible.** Every experiment is a command log. Running the same log twice gives the same
   RAM, so an A/B probe compares like with like.
4. **Never touch the source image.** Remaps are edits recorded against the loaded image and
   exported as a new file.

## Components

### 1. Strategy identity

Definitions and labels attach to a **strategy** (the code), not a file name. Today's A9L
fingerprint is 52 bytes of spark-lookup code; it also matched GUF1 and GUFA images whose table
addresses have not been checked.

- **Identity = a hash of the code reachable from the reset and interrupt vectors**, with the
  calibration region (reached only as data) excluded. Check that it groups the 113 public images
  the way their strategy folders do (GUFB, CBAZA, LA3, …) before relying on it.
- **Calibration identity** (catch code) = a hash of the data region, so one strategy's definition
  serves every calibration of it, and remaps diff against the right stock image.
- The UI's A9L labels (`labels.rs`) follow the same identity (done in phase 1).

### 2. Discovery

**Static (no running needed):**
- Every call site of the lookup routines (A9L: 25 table sites, 114 function sites; FACT, the
  `call`/`scall` instructions to the seven function entries in `emulator/testdata/A9L_lst.txt`,
  53 byte and 61 word; the 2026-11-19 text said 112), with the
  arguments set up before the call traced back: table address as a base register plus offset
  (A9L: `ad3w R38,Rf8,194` with Rf8 = 0x9430), column count, and where the row and column
  positions come from (a RAM variable, or a normaliser's output).
- Base-register values (Rf8 and the others) are read at run time, not hard-coded, and the run
  checks that they never change.
- Scalars: every calibration read that is not a lookup (`ldb R34,[Rf8+n]`, `ldsbw`, word loads),
  with width and signedness from the instruction.
- Flags: calibration bytes tested bit by bit (`jb`/`jnb` on a calibration-loaded register).

**Dynamic (running):**
- At each hook, record the caller (the return address on the stack), so each lookup ties to its
  call site, and record the function outputs as well as the inputs.
- **Coverage:** call sites seen against call sites found. This tells an agent which tables the
  current conditions do not exercise and what to try next. It needs no plant model, which matters
  for strategies we cannot yet run as an engine.

**Axes:**
- Link a table's row or column position to the normaliser whose output equals it in the same
  background pass, then invert that normaliser at integer outputs to get the breakpoints (A9L:
  fn8CDE gives 500, 700, … 4000 RPM).
- Link the normaliser's input to its RAM variable, and that variable to its source (an A/D
  channel through a sensor transfer function, the PIP period, the MAF chain). The link is
  INFERENCE until a perturbation confirms it.

### 3. Experiments (probes)

- **Snapshot and restore** the whole machine (CPU, bus, peripherals, plant). This needs `Cpu`,
  `Bus`, `Periph` and `EngineSim` to be `Clone` (done in phase 1, `58b7585`; `tests/snapshot.rs`).
- **Sensitivity:** run from a snapshot twice, once with a cell, scalar or input changed, and
  report which RAM variables and outputs moved and by how much. For example: add 1 to a cell of
  0x9574 and Saftot moves by 0.25° at that operating point. That makes the table "spark advance,
  ° = cell/4" a FACT by experiment.
- **Input sweeps:** step an input (an A/D channel, the PIP rate) and record what follows, to
  identify which variable a normaliser reads and what units it carries.
- **Closed loop and adaptive trims cancel fuel edits.** Fuel probes run in open loop or read the
  commanded value (Lambse, the pulse width), never the closed-loop result.
- Raw inputs (A/D, HSI pins, PIP rate) are exposed directly, so probes work on a strategy with no
  engine model.

### 4. Definition ledger (our own format)

- One file per strategy: tables, functions, scalars, flags, RAM variables (with units, for the
  dashboard and data logging) and, later, the I/O map from the pinout plan.
- Each entry has a name, units and scaling, plus its evidence: the call site, the experiment's
  command log and result, and a FACT/INFERENCE/UNKNOWN label. Entries that disagree with an
  experiment are flagged, not overwritten.
- A text format that diffs well (TOML or JSON, see the open decisions), kept in the repo next to
  the research.
- **Export to TunerPro XDF** so the definitions are usable elsewhere. XDF import stays a
  cross-check only (GUFB.xdf against our A9L), never a source.
- The built-in A9L definition moves into this format and becomes the first ledger (done in 4a:
  `research/09-calibrations/GUFB/ledger.toml`).

### 5. Remap

- Edit cells, scalars and flags. The emulator runs the edited calibration live (the ROM is
  writable from the tool, never from the strategy).
- Show a diff against the stock calibration.
- **Checksum:** fix the correction word only where the ROM's own checksum routine (A9L: Do_Csum
  at 0x7844) then returns 0 in the emulator. Otherwise report the checksum as not handled.
- Export in the loaded layout (32K, 56K or 64K), byte-identical when nothing was edited.
- Flashing a real module is out of scope (the J3 bridge work in `research/11-j3-interface/`).

### 6. Agent interface

- **CLI with JSON output** over the command layer, for scripts and agents that use a shell.
- **MCP server** (stdio) exposing the same commands as tools, with persistent sessions: load,
  run (seconds or a routine), set and read inputs and RAM, discovery report, coverage, table and
  function reads, probe, edit, snapshot and restore, define, export definition, export image,
  disassemble. An agent can then work a strategy end to end.
- A session is a project folder per image (definition ledger, command logs, experiments, edits).
- **Routine progress and cancel.** Today a `routine` request runs to its end (or `max_seconds`,
  at most 3600 emulated seconds, about 3 minutes of wall time) and answers once; the agent sees
  nothing until then and cannot stop it. For phase 6: report progress (the step and the emulated
  time) while it runs, and accept a cancel, which `RoutineRun::cancel` already supports. In the
  MCP server this is a progress notification and a cancellation request; in the CLI, progress
  lines before the response.

### 7. UI

- "Define" on a found table: name, units, scaling and axes, prefilled from the discovery's
  proposals, with its evidence shown.
- Edit cells in place (remap) and watch the module react; diff; export.
- Coverage view: which call sites have been exercised.

## Phases

| Phase | Delivers | Proof |
|---|---|---|
| 1. Foundations | `Clone` state, snapshot and restore, determinism test; strategy identity checked on the 113 images; command layer with JSON CLI | The same command log twice gives identical RAM; identity groups match the strategy folders |
| 2. Discovery report | Static call sites with resolved addresses, dynamic caller and output records, coverage, axis links, scalars and flags | **A tool-only run on A9L recovers the built-in definition's addresses, sizes and axis breakpoints** |
| 3. Probes | Sensitivity and sweeps from snapshots | On A9L, probes reproduce the research's units (spark ° = cell/4, open-loop λ = cell/128, injector offset in 31.25 µs) |
| 4a. Ledger format (brought forward, 2026-11-19) | One file per strategy keyed by the versioned strategy key in `research/09-calibrations/<strategy>/` (TOML on disk, JSON over the interface): identity (key, fingerprint, members), definition (tables, functions, scalars, flags, RAM variables), profile (`[plant]` I/O map and ignition, `[ram]` map, KAM range, STO line and code table, phase flags, capabilities), evidence and a FACT/INFERENCE/UNKNOWN label on every entry. Shares the core TOML-subset parser with the engine definitions (`src/defs.rs`, engine-physics EP0). The built-in A9L (tables.rs, labels.rs, engine.rs pins and readings, harness.rs bench, session gates) moves into the first ledger file and the hard-coded Rust is removed | Every A9L test passes unchanged with A9L loaded from its ledger; a strategy with no ledger gets every profile-gated control disabled; the capability list matches what each consumer reads (UI gates, EDIS E4, engine-physics `cal:` references, faults targets, ignition-switch phase flags, EEC-V V4 fields) |
| 4b. Ledger filled by the tool, and export | Discovery and probes (phases 2-3) write ledger entries with their evidence; XDF export | Exported XDF agrees with GUFB.xdf where both define a table (disagreements listed) |
| 5. Remap | Edit, diff, checksum, export image | An edited A9L passes its own checksum in the emulator; an unedited export is byte-identical |
| 6. MCP server and UI | Agent and human front ends | A fresh agent, given only the tool, defines the main tables of a strategy with no notes in the repo (e.g. CBAZA T4M0), checked afterwards against a public definition |

A rebuild of A9L by an agent proves little, because the listing comments and the research are in
the repo. The blind test (phase 6) is on a strategy with no notes.

## Open decisions (recommendation first)

1. **Ledger format:** TOML (readable, comments allowed, diffs well) or JSON (what agents and the
   MCP layer speak natively). Recommendation: TOML on disk, JSON over the interface.
2. **Agent interface first:** the MCP server (agents use it directly) or the JSON CLI (simpler;
   the MCP server wraps it later). Recommendation: the CLI in phase 1, MCP in phase 6, both over
   the same command layer.
3. **Where ledgers live:** in the repo next to the research (`research/09-calibrations/<strategy>/`)
   or in an app data folder. Recommendation: the repo, since they are research results.

## Related plans (2026-11-22)

[analysis-workbench.md](./analysis-workbench.md) plans the rest of phase 2 (static call sites,
coverage, axes, scalars and flags) as its program database (AN0), phase 3 as tool commands (LW1),
and the define UI of §7 as the ledger draft and Authoring window (LW2).
[strategy-compare.md](./strategy-compare.md) plans the two-image compare, including copying
calibration entries across and porting a definition between related strategies.

## Next step

Phase 1 and 4a are built, A9L is defined by hand, and the "copy details" action with the
`undefined` list is built (Status). Next: the census and definition of ANY1, driven from
`undefined` and `lookup_details`, and the rest of the phase 2 discovery report.
