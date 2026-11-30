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
| Who calls this function, and whom does it call, levels deep (across banks on an 8065)? | `callgraph` | [analysis](../bench/README.md#analysis-slice-find_value-callgraph) |
| What code and which calibration feed this RAM variable or register? | `slice` (static; then confirm with `watch` or `probe`) | same section |
| Where in RAM is the value I can change (RPM, a timer, a counter) kept? | `find_value` (`start`, change the input, then `ratio`, `changed`, `equals`, ...) | same section |
| What is this byte (table cell, code, argument, fill)? Where is the data nothing defines? | `regions`, `inspect`, `track_reads` + `read_heat`, `data_info`, `find`, `checksum` | [hex workspace](../bench/README.md#hex-workspace-regions-inspect-bookmark-unbookmark-bookmarks-notes-track_reads-read_heat-data_info-find-checksum) |
| Who writes this RAM byte? What runs when X happens? What is on the stack? | `watch`, `break`, `run`, `last_writer` (with `track_writes`), `step`, `step_over`, `step_out`, `run_to`, `stack`, `eval` | [debugging](../bench/README.md#debugging-break-unbreak-watch-unwatch-break_on-breakpoints-step-step_over-step_out-run_to-stack-eval-last_writer-debug_log-track_writes) |
| Which tables and curves does the strategy read, under which conditions? Which are gated? | `census` | [defining a strategy](../bench/README.md#defining-a-strategy-census-probe-sweep-axis) |
| What are a table's row and column axes, in units? | `axis` (on a table the run has read) | same section |
| Does this cell or input move that output, and by how much? What is its scale? | `probe` (A/B from one state), `sweep` (an A/D channel stepped, fitted to a line) | same section; [recipe](../bench/README.md#does-a-table-cell-move-an-output-a-probe) |
| What do these bytes look like as a table, a curve or words? How many columns has this table? | `view_as` (the column count from the run, the code or the bytes, with where it came from) | [live definitions and view as](../bench/README.md#live-definitions-and-view-as-draft_text-draft_preview-view_as) |
| Write what I found into the ledger, with its evidence | `draft_open`, `define_lookup`, `define`, `set_label`, `attach_evidence` (`measured: true`), `draft_diff`, `draft_write` | [writing the ledger](../bench/README.md#writing-the-ledger-draft-define-evidence-reverify) |
| Is the ledger still true of its image? | `reverify` | same section |
| Edit the whole ledger as text and see the image named by it at once | `draft_text` (the draft becomes the text; problems with their lines), `draft_preview` (the draft names the image's regions, lookups and definition) | [live definitions and view as](../bench/README.md#live-definitions-and-view-as-draft_text-draft_preview-view_as) |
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

Before step 4, `view_as` on an undefined range shows it as a table (`as: "table"`), a curve
(`as: "curve"`, byte or word pairs) or words, and guesses a table's column count. Read `guess.from`:
`run` (the count the strategy passed when it read the table) and `code` (a lookup call's constant
count with this table's address, or the row stride of code that indexes the table directly) are
evidence to cite in the entry's `src`; `bytes` (the width whose rows line up best) is only a
hint (from the bytes alone it is wrong on 4 of GUFB's 24 tables, and on 6 of the 23 RUTH
tables neither the run nor the code decides), and `flat` means every width fits (all
cells equal). Never define a table from a `bytes` guess alone; confirm it with `census` or `axis`.

To edit many entries at once, or an entry the define commands do not cover, `draft_text` takes the
whole ledger text: the draft becomes it (sections that did not change keep their bytes), and the
response lists every problem with its line. With `draft_preview` on, the draft (as it last
loaded) names the image in place of the verified ledger: `regions`, `inspect`, `lookups`,
`undefined`, `definition` and `lookup_details` answer from it at once, with no reload, so you can
check that a new entry covers the bytes and lookups you meant before writing. Gating (the
capabilities, the profile, the calibration editor's fields) stays with the verified ledger, and a
draft of another strategy previews nothing (`applies: false`). The Authoring window's Text mode
and Preview checkbox are the same commands.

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
  `draft_text` and `draft_preview` change only the draft in memory; nothing reaches the file
  before `draft_write`.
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
- **A preview is not a verification.** What `draft_preview` names comes from a draft nobody
  has checked against the image; it never gates a feature, and `reverify` is still the check.
- **Coverage, read heat and last writers are counted since the load** (a `restore` does not
  take them back). Reload for a clean count.
- **Debugger cost:** a watchpoint costs about 10-15 % of run speed, read heat about 5-8 %, and
  nothing armed costs nothing. Remove what you no longer need (`unwatch`, `track_reads` off).
- **Long runs:** use release builds. Engine routines run at roughly 20x real time on A9L.
