# Agent guide: investigating and defining a strategy with the tools

This guide is for AI agents (and people) doing research on an EEC-IV or EEC-V image. It says
which tool answers which question, in what order to use them, and how each one fits the rules
in [`AGENTS.md`](../../AGENTS.md). Field-by-field reference for every command is in
[`bench/README.md`](../bench/README.md); this guide links to its sections and does not repeat
them.

The tools are commands of the one session layer (`src/session/`), so `eec-bench` (JSON lines on
stdin/stdout), the UI and any future MCP server answer them the same way. Prefer them to ad-hoc
scripts. The Python probe scripts under `research/05-hardware-io/*-definition/probes/` are how
the A9L, T4J1 and VET1 censuses were first made by hand; `census`, `probe`, `sweep` and `axis`
replace them.

## 1. Getting started

```bash
cd emulator
cargo build --release -p eec-bench eec-dis
ROM=../research/09-calibrations/GUFB/roms/A9L.bin
./target/release/eec-bench $ROM --script experiment.jsonl   # one request per line
```

- One JSON request per line, one response per line; `{"cmd":"help"}` lists every command and
  its fields ([Protocol](../bench/README.md#protocol)).
- Write experiments as `--script` files and keep them: a session is deterministic, and the
  command log (`{"cmd":"log"}`) replays exactly with `--replay`
  ([Command log and replay](../bench/README.md#command-log-and-replay)). A replayable log is
  the evidence a ledger can carry.
- **8065 (EEC-V) addresses are banked:** write `1:0x2132`, `8:0xE98F`. An unbanked address at
  0x2000 or above means the boot bank (8); below 0x2000 (registers, RAM, windows) nothing is
  banked. Responses print locations the same way.
- `eec-dis <rom> [bank:]addr count` gives a quick listing; `--asm` gives assembler source.

## 2. Which tool for which question

| Question | Tool | Reference |
|---|---|---|
| What image is this, and which ledger matches it? | `load`, `info`, `strategies`, `strategy`, `ledger` | [load](../bench/README.md#load), [info](../bench/README.md#info), [ledgers](../bench/README.md#ledgers-ledger-ledger_write) |
| What code is there, how is it organised? Who calls this routine? What reads this address? | `program`, `functions`, `function`, `xrefs`, `ram_vars`, `cal_reads`, `disassemble` | [program database](../bench/README.md#program-functions-function-xrefs-ram_vars-cal_reads-coverage) |
| How much of the code did my run execute? | `coverage` (after a `run` or `routine`) | same section |
| A watch stopped at a site missing from the walk. What operands does that instruction name? | `operands` on the banked writer or reader PC, then confirm with a watch. Separate the static estimate from the execution count. | [single-site operands](../bench/README.md#operands) |
| Who calls this function, and whom does it call, levels deep (across banks on an 8065)? | `callgraph` | [analysis](../bench/README.md#analysis-slice-find_value-callgraph) |
| What code and which calibration feed this RAM variable or register? | `slice` (static; then confirm with `watch` or `probe`) | same section |
| Where in RAM is the value I can change (RPM, a timer, a counter) kept? | `find_value` (`start`, change the input, then `ratio`, `changed`, `equals`, ...) | same section |
| What is this byte (table cell, code, argument, fill)? Where is the data nothing defines? | `regions`, `inspect`, `track_reads` + `read_heat`, `data_info`, `find`, `checksum` | [hex workspace](../bench/README.md#hex-workspace-regions-inspect-bookmark-unbookmark-bookmarks-notes-track_reads-read_heat-data_info-find-checksum) |
| Who writes this RAM byte? What runs when X happens? What is on the stack? | `watch`, `break`, `run`, `last_writer` (with `track_writes`), `step`, `step_over`, `step_out`, `run_to`, `stack`, `eval` | [debugging](../bench/README.md#debugging-break-unbreak-watch-unwatch-break_on-breakpoints-step-step_over-step_out-run_to-stack-eval-last_writer-debug_log-track_writes) |
| Which tables and curves does the strategy read, under which conditions? Which are gated? | `census` | [defining a strategy](../bench/README.md#defining-a-strategy-census-probe-sweep-axis) |
| Which 8065 external converter channel reaches a calculation? | [set_ext](../bench/README.md#set_ext), `inputs`, then a watch on the sampled word. Use `set_ad` only for the on-chip converter. | [inputs](../bench/README.md#inputs) |
| What are a table's row and column axes, in units? | `axis` (on a table the run has read) | same section |
| Does this cell or input move that output, and by how much? What is its scale? | `probe` (A/B from one state), `sweep` (an A/D channel stepped, fitted to a line) | same section; [recipe](../bench/README.md#does-a-table-cell-move-an-output-a-probe) |
| Write what I found into the ledger, with its evidence | `draft_open`, `define_lookup`, `define`, `set_label`, `attach_evidence` (`measured: true`), `draft_diff`, `draft_write` | [writing the ledger](../bench/README.md#writing-the-ledger-draft-define-evidence-reverify) |
| Is the ledger still true of its image? | `reverify` | same section |
| How does the strategy behave on an engine and car? | `plant`, `engine`, `plant_files`, `routine`, `readings`, `codes`, `stored_codes`, `phase` | [plant](../bench/README.md#plant), [engine](../bench/README.md#engine), [routine](../bench/README.md#routine) |
| Its self-test and codes the way a technician reads them | `scan_*` (OBD/SCP strategies), `dcl_*` (DCL strategies), routines `koeo`/`koer` (STO strategies) | [scan](../bench/README.md#scan_links-scan_state-scan_connect-scan_disconnect-scan_live-scan_codes-scan_clear-scan_freeze-scan_self_test-scan_stop), [DCL](../bench/README.md#dcl_attach-dcl_detach-dcl_handshake-dcl_send-dcl_command-dcl_baud-dcl_pids-dcl_faults-dcl_koeo-dcl_frames) |
| A strategy nobody has defined yet | `ledger_write` (a base ledger from the image), then the census loop below | [recipe](../bench/README.md#a-base-ledger-for-an-unknown-strategy) |

## 3. Workflows

### 3.1 Trace a behaviour to its code (the research rule's "trace first")

1. `program` for the overview (functions, lookup routines, base registers, data bank on an 8065).
2. Find the RAM or calibration involved: `ram_vars`, `cal_reads`, or `xrefs` on an address you
   already know (it lists readers, writers and base+offset table addresses). When you know the
   quantity but not its address, `find_value` finds it: `start`, change the input that moves it
   (`set_pip_rpm`, `set_ad`, `engine`), run, and keep the candidates that moved as it should
   (`ratio` when it doubles with the input). From a RAM variable, `slice` lists the code and the
   tables and curves that can feed it: the candidates to confirm in step 4.
3. Read the code: `function` (blocks, calls, callers, what it reads and writes),
   `callgraph` for the routines around it (callers and callees, levels deep, across banks), and
   `disassemble` / `eec-dis` around it.
4. Confirm at run time, under a real condition: put the engine where the behaviour happens
   (`plant` + `engine` or a `routine`), then `watch` the RAM (it stops at the writer and reports
   it), or `break` at the routine and `stack` / `eval` there. `step_over` handles calls with
   inline arguments and cross-bank calls.
5. Record `bank:addr` evidence and run numbers in a research note with FACT / INFERENCE /
   UNKNOWN labels. The B5 and 8525 notes in `research/05-hardware-io/ataff-definition/` are
   worked examples.

### 3.2 Define a strategy's tables and curves (the LW loop)

1. **Census.** `census` (8061: the bench conditions with raw inputs, or `plant: "engine"`; 8065:
   `plant: "engine"` only) lists every lookup read, the conditions that read it, its call sites,
   and the gated lookups no condition reached, with their addresses where a verified rule decodes
   them. `heat: true` adds read heat for the Hex window. Its `tsv` has the hand-made census
   columns. Give `wiring` when the image has no ledger `[signals]`.
2. **Axes.** `axis` on each table read gives the curves that feed its rows and columns,
   inverted to breakpoints in units. `ambiguous: true` means a probe of the candidate curve
   decides it.
3. **Scales and meaning.** `probe` with a `poke_cal` on one cell (a tuner's edit, the subject of
   the experiment) and `watch` on the RAM it should move gives base, changed and delta: the
   cell's scale. `sweep` an A/D channel to fit a sensor's transfer to a line.
4. **Draft.** `draft_open` on the ledger, `define_lookup` for each new table or curve (address,
   call sites, pairs from the run, labelled by `lookup` evidence), `define` for names, units,
   axes and scales, `attach_evidence` with `measured: true` straight after the probe or sweep
   that measured it (the replayable log is written beside the ledger), `set_label` to FACT only
   with FACT-kind evidence (the draft refuses otherwise).
5. **Check and write.** `draft_diff`, then `draft_write`, then `reverify` (it replays every
   evidence log against the reference image).

### 3.3 Find what nobody has defined yet

`track_reads` on, run a `routine` (or `census` with `heat: true`), then `read_heat`: the read
runs no ledger entry covers are the next things to define. `data_info` and `find` (bytes, values
with a scale, instruction patterns) help place them; `regions` and `inspect` say what each byte
already is.

## 4. Rules the tools serve (AGENTS.md)

- **Experiments are not fixes.** `probe`, `sweep`, `poke_cal`, `write_ram` and input holds are
  diagnostic experiments: label them as experiments in notes, and never make one the method of a
  test or a fix. A calibration edit is allowed only when the edit is the subject (a tuner's
  change, then the module seen to follow it).
- **Observe like a datalogger.** Wait for the state you mean to test (`wait until` in routines,
  a watchpoint, the loop closed) rather than reading at an arbitrary instant. Use only conditions
  a real car, bench or dyno could give, and name them (warm idle, the dyno held at 3500 rpm, a
  cold-soaked start, a connector unplugged with `engine` faults).
- **Labels follow evidence.** What the census or a probe shows on the reference image is FACT
  for that image; what it implies for other members is INFERENCE until `reverify` or a run shows
  it. The draft enforces this for FACT labels.
- **Write only what you mean to.** The draft writes only the ledger file it was opened on and
  its `evidence/` logs. In tests, work on a temporary copy, never the repository's ledgers.
- **General-purpose.** Nothing in production code may name a ROM or strategy; findings go into
  ledgers, engine and vehicle files, and research notes.

## 5. Pitfalls

- **8065 images:**
  - Always give banked addresses.
  - The bench census conditions are refused; use `plant: "engine"`.
  - The data bank (usually 1) is where calibration lives; `program` reports it.
- **A slice is what can feed a variable, not what does.** It follows every writer and every
  register path the code allows, so it is wide (hundreds of tables on RUTH's spark word); a
  lookup call whose table address its callers pass in a register is listed in
  `unresolved_lookups`, not guessed. Confirm a slice's candidates with a run (`watch`, `probe`).
- **`find_value` reads raw values.** Change one input at a time and run long enough for the
  strategy to follow it (filters lag); a ratio test wants an input the value is proportional to.
- **Not run is not absent.** A routine the run never executed shows no lookups and no coverage.
  The census's gated rows and `coverage` with `details` list what a run did not reach.
- **Coverage, read heat and last writers are counted since the load** (a `restore` does not
  take them back). Reload for a clean count.
- **Debugger cost:** a watchpoint costs about 10-15 % of run speed, read heat about 5-8 %, and
  nothing armed costs nothing. Remove what you no longer need (`unwatch`, `track_reads` off).
- **Long runs:** use release builds. Engine routines run at roughly 20x real time on A9L.

## 6. A complete ledger: the definition of done

A "full" or "complete" ledger means every item below holds on its reference image, and each is
proved by a test. An agent asked for a full ledger does not stop at a port of a sibling's entries
or at the entries one drive happened to read: it works this list to the end. An item it cannot
close is a **blocker**: listed in its report with what was tried, never reported as done.
(Owner, 2026-12-01.)

### 6.1 Every table, curve, scalar and flag the code reads is defined

1. **Read everything.** Run the census on every condition the strategy has:
   - 8061: `census` on its bench conditions and with `plant: "engine"`;
   - 8065: `census` with `plant: "engine"`;
   - then each built-in routine that applies, from a fresh load each time: `koeo`, `key-start`,
     `cold-start`, `hot-restart`, `city-drive`, `highway`, `wot-pull`, `zero-to-sixty`,
     `dyno-sweep`, `koer`, `stall` and `flood-clear`. Use `wire-fault-koeo` where the
     strategy has faults.
   - After each, `{"cmd":"undefined"}` must list nothing. A lookup it lists is defined, not
     skipped.
2. **Gated lookups.** The census's gated rows (lookups no condition reached) are defined too:
   trace the gate (`xrefs`, `function`), put the engine where the gate opens (a cold start, an
   overheat the plant can really reach, a fault, KOER), and define what it reads. One the plant
   cannot reach physically is defined statically from the code, with the gate's reason in its
   `src`.
3. **Every byte read.** `track_reads` on through the runs above, then
   `{"cmd":"read_heat","undefined":true}`: every calibration run it lists becomes a table, curve,
   scalar or flag. `cal_reads` gives the static list of calibration reads for the same check.
4. **Each entry is traced, not placeholder-named.**
   - A name from what the code does with it, never "Unidentified", "Table 1:213C" or
     "Input at 0x0024".
   - A group.
   - Each axis's input traced to its RAM variable (a `[ram]` entry with its own name, unit and
     scale), with the axis in units (`axis`).
   - The output's unit and scale from the code's use of it, or a `probe` / `sweep` measurement
     attached with `attach_evidence`.
   - A sibling strategy's ledger or a third-party definition (XDF, spreadsheet, SAD file) may
     propose a name; the trace confirms it. A role the trace cannot settle is a blocker, labelled
     UNKNOWN in the ledger and listed in the report.
5. **Copy rules.** No address, register, run name or strategy name in any name, axis name or
   `used_when`; every axis name has a glossary definition. `cargo test --release -p eec-ui --
   copy_lint glossary` passes.

### 6.2 Every pin is a wired signal, and every input can take a fault

1. **Every pin the code uses has a `[signals]` entry** (ledger-format.md §4.11). That means
   every A/D channel it reads, every HSI input, every output (LSO, HSO, DCO, port, device and
   expander bits) and every switch input, each traced to the code that reads or drives it (the
   A/D list, the HSI mask and handlers, the output writers).
2. **Every analogue input carries its wiring** for the faults framework (`faults.md` §1.1,
   §2.3):
   - its `class` (thermistor, ratiometric, absolute);
   - its `open`, `short_ground` and `short_vref` levels, traced from the module's input
     network where the code shows it (a range test's thresholds) or labelled;
   - `expect`, the code its range test sets, from the code.
   - `{"cmd":"fault_targets"}` lists every input. `fault_add` of an open and a short on each one
     makes the strategy set the `expect` code, shown by a test (RUTH's `r13-sensor-faults.md`
     and EXIT's `wire_faults_on_the_thermistors_record_their_codes` are the pattern).
3. **Every output has its load and monitor** where the module watches it: the OCC models on an
   8061 bench, `[plant.inputs] monitors` on an 8065 expander. The connector-unplugged condition
   (`automatics.md` §6) is listed for every gearbox signal.
4. **The plant drives every input** the engine and vehicle give (`driven_ad`, `driven_hsi`, the
   gearbox roles), or the ledger says in `src` why an input is held and which real condition
   holds it.

### 6.3 Every profile the strategy has is declared and proved

Declare each capability the code supports, and prove each with a test, as GUFB, ANY1, RUTH and
EXIT were:
- definition, cal and labels;
- key cycle and KAM;
- self-test (KOEO and KOER on the bench and the engine), or stored codes with the scan link; a
  self-test that prompts the operator to work a control (a slow pulse, then a wait for a switch)
  declares its prompt (`[self_test] prompt`, ledger-format.md §4.14), so the built-in routines
  answer it (`answer prompts`) as a technician would;
- dashboard, with every reading role;
- bench, engine and phase;
- PATS, DCL, scan, faults, transmission and HLOS where the strategy has them;
- code descriptions (`[codes]`).

The plant files (engine, vehicle, transmission) the profile links are written or corrected with
sources, never tuned to pass.

### 6.4 The tests that prove it

A complete ledger's test file asserts at least:
- `undefined` is empty after each routine of §6.1;
- every analogue input has `class` and its three levels;
- each wire fault sets its `expect` code;
- the profile tests of §6.3;
- `reverify` passes.

The UI suite (`cargo test --release -p eec-ui`) passes with the ledger loaded, as well as the core
and bench suites.
