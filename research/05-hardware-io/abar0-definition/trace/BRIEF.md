# ABAR0 (EXIT) definition packages: how to trace and what to write

Working instructions for the trace packages of `research/09-calibrations/ABAR0/ledger.toml`
(owner's definition of done: `emulator/docs/agent-tools.md` §6; rules: `AGENTS.md`). Each package
`pNN` has `pNN-worklist.tsv` in this folder: every calibration item whose first read site lies in
its code range and that the ledger does not yet define with a traced role.

## The image and the tools

- Worktree: `/Users/matthew/Development/Personal/eec-iv/.claude/worktrees/agent-a712e5011105b2058`
  (all paths below are relative to it). Image `research/09-calibrations/ABAR0/roms/EXIT.bin`, an
  8065 with banks 1 (data bank, calibration) and 8 (boot bank, most code).
- `emulator/target/release/eec-bench <rom> --script x.jsonl` (one JSON request a line; field
  reference `emulator/bench/README.md`). Do not run `cargo build`: the binaries are built.
  `emulator/target/release/eec-dis <rom> 8:2A85 40` lists code.
- **Addresses are banked**: `8:0x4FC9`, `1:0x2374`. RAM below 0x2000 is unbanked (`0x1269`).
  Short-indexed offsets 0x80-0xFF are negative: `[R94+e9]` = 0x1280 - 0x17 = 0x1269. A word
  access to an odd register n is RAM 0x100 + (n - 1) (`Rd` word = 0x010C).
- RAM base registers: R82 0x0280, R84 0x0380, R86 0x0480, R88 0x0680, R8a 0x0880, R8c 0x0980,
  R8e 0x0A80, R90 0x1080, R92 0x1180, R94 0x1280, R96 0x1380, R98 0x1480, R9a 0x1580, R9c 0x1680.
  Calibration bases (bank 1): Rf0 0x2060, Rf2 0x2288, Rf4 0x24A0, Rf6 0x30C6, Rf8 0x35BC,
  Rfa 0x3B1E, Rfc 0x3F70, Rfe 0x55CE. The program database resolves both (`xrefs`, `function`,
  `ram_vars`, `cal_reads`, `slice`, `callgraph`).
- Lookups: byte curves 8:27AE (x signed) / 27B4 (both) / 27B9 (y signed) / 27BE (unsigned); word
  curves 8:2811 / 2817 / 281C / 2821 (same order); curve calls carry 4 inline bytes: the curve
  word (bits 15-13 pick Rf0 + 2n as the base, bits 12-0 the offset) and the input's RAM address.
  Tables 8:2901 (signed, 4.4 positions), 8:2906 (unsigned 4.4), 8:2913 (signed 8.8), 8:2918
  (unsigned 8.8), wrapper 8:514B; the row and column positions arrive in registers (R3a / R3c or
  as the caller sets them; read the caller).
- Run-time confirmation: `{"cmd":"plant","plant":"engine"}` then a routine (`{"cmd":"routine",
  "text":"ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 10\nthrottle 25\nwait 10\n"}` or a
  builtin: `cold-start`, `hot-restart`, `dyno-sweep`, `koeo`, `koer`), then `watch` (`on`:
  `write`, `read`, `change`; a banked data address for a calibration read), `break` with `log`,
  `eval`, `last_writer` with `track_writes`. The car is an automatic: drive it with `lever D`
  (see `emulator/tests/exit_trans.rs` for the routine lines it uses: `lever`, `brake`, `throttle`).
  Keep runs short: fifteen packages share the machine.
- What is already traced: `README.md`, `r-definition.md`, `r-obd.md`, `r-transmission.md` in
  `research/05-hardware-io/abar0-definition/`, and the ledger's `[ram]` entries. Proposals (to be
  confirmed in EXIT, never copied): RUTH's ledger `research/09-calibrations/ATAFF/ledger.toml`
  and its notes `research/05-hardware-io/ataff-definition/`; FTE1's notes
  `research/05-hardware-io/boards/eec-v/fte1-*.md` (EXIT is CDAN lineage, FTE1's family);
  the NGV forum definitions `research/09-calibrations/NGVB5/defs/*.txt`.

## What to do for each worklist row

1. Read the code at each site (`function` on the holding function, `eec-dis` around the site):
   what the value is compared with, added to, multiplied by, which RAM it ends up in, what that
   RAM drives. Follow to the consumer (`xrefs` on the RAM it writes, `callgraph`).
2. Name it by what the code does with it (a role), give its unit and scale from what it is
   compared with or how it is used (the RAM variable's scale, a timer's tick rate, a code's
   record). Confirm a scale or role at run time where the static trace leaves it open.
3. **Tables and curves** (`trace role`, `define new lookup`): name, group, the input of each axis
   traced to a named `[ram]` entry with its unit and scale, axis breakpoints in units, the output's
   unit and scale, `used_when` (plain words, below). For a table read through a normaliser curve
   the axis `source` is that curve and its values come from inverting it (`axis` on a read table
   does this); for a row or column taken straight from RAM the axis `source` is the `ram.` entry
   and its values are the RAM's values at each whole row or column. A curve's `x_name` names its
   input variable. Existing entries keep their id and must be rewritten whole (all keys), with
   their axis entries `<id>_rows` / `<id>_cols`. New lookups: id `t_<addr>` / `f_<addr>`
   (lower-case hex, `t_4818`), dimensions from the call (columns from the call site; rows traced
   or by the spacing, said so), pairs with `function_points` (`word`, signs as the stub).
4. **Scalars and flags** (`define scalar`, `define flag`): one `[scalar.s_<addr>]` (lower-case
   hex, `s_24ec`) per value; a run of values read as one array (a record list, a window table)
   is one scalar with `count`. A byte tested bit by bit is one `[flag.k_<addr>_b<bit>]` per bit
   tested. `reference` = the raw value(s) in the image (unsigned integers as stored; check with
   `inspect`).
5. **Heat runs** (`find the reader`): calibration bytes read at run time through a pointer. Find
   the reader (`watch` with `on: "read"` on the banked address under a run that reads it), then
   define as above.
6. **RAM.** Every axis input and every RAM a name relies on gets a `[ram.r_<addr>]` entry
   (`r_0102`; a bit `r_00dd_b7` with `bit`). Reuse the ledger's existing ids where the address is
   theirs: rpmx4 0x010C, desired_idle 0x0280, cranking 0x00DD b7, underspeed 0x00DD b2, synced
   0x0068 b4, pats_immobilised 0x0068 b1, ect 0x142E, act 0x1428, vbat 0x1144, bp 0x0257, maf
   0x114A, spark 0x0110, pw1 0x110E, lambse1 0x1112, cl_on 0x00CD b1, load 0x01A4, range_code
   0x1269, tot 0x1434, tss_period 0x129A, shift_solenoids 0x005A, kam_lost 0x0058 b7,
   stored_count 0x0820, mil_codes 0x081A; and `p00-common.toml`'s r_006a (coolant byte, 2 °F),
   r_006b (air temperature byte), r_0837 (kept BP). Do not redefine those in your fragment (say
   in your note if one is wrong). Another package may define the same RAM: that is fine, the
   merge keeps one.

## What to write (in this folder only; never edit the ledger, never commit)

- `pNN.toml`: whole ledger entries (`[axis.x]`, `[table.x]`, `[function.x]`, `[scalar.x]`,
  `[flag.x]`, `[ram.x]`) in the ledger's syntax (`emulator/docs/plans/ledger-format.md` §4.4-4.9;
  copy the shape of the entries in `ledger.toml`). Groups: `spark`, `fuel`, `air` (air, idle,
  throttle, EGR, purge), `sensor`, `transmission`, `diagnostics` (monitor and self-test limits).
  Every entry has `label` (FACT / INFERENCE / UNKNOWN), `field_labels` where a field's label
  differs, and `src` with the evidence: `bank:addr` of the reads, the instruction, what it is
  compared with, the run (script name in `pNN-probes/`), and `trace/pNN.md §n`.
- `pNN.md`: the research note, one section per area of code, FACT / INFERENCE / UNKNOWN with
  evidence; experiments labelled as experiments. End with **Blockers**: every row whose role the
  trace could not settle, with what was tried.
- `pNN-glossary.tsv`: `axis name<TAB>Definition line 1\nOne plain sentence.` for every axis
  name or curve `x_name` you use that `emulator/ui/src/glossary.rs` does not define (look for
  `("axis.<name>"`). Prefer an existing glossary axis name when it is exactly the same input.
- `pNN-probes/*.jsonl`: the scripts you ran that the evidence cites (outputs not kept).

## Copy rules (the UI suite enforces them)

- Names, axis names, `x_name`, units and `used_when` never hold an address, a register
  (`R94`), a bracket, a ledger id, `fnXXXX`, four hex digits with a letter, "...", an en or em
  dash, "(s)", or the words yet, todo, planned, not supported, not known, assumed, research,
  module, not modelled, no model. Never "Unidentified", "Row index", "Input at 0x...", and never
  the strategy or catch code (ABAR0, EXIT).
- `used_when`: plain words, the condition the table is used in. It must not contain any one-word
  RAM, scalar or flag name of the ledger, so keep your entries' names two words or more and say
  conditions in plain words.
- A role the trace cannot settle: describe what the code does (for example "Limit on the coolant
  rise rate in the fan test"), label `name` UNKNOWN in `field_labels`, and list it as a blocker.
  Never a placeholder name.

## Before you finish: check your fragment loads

```
S=<your scratch dir>; WT=<worktree>
mkdir -p $S/lib/ABAR0/roms && cp $WT/research/09-calibrations/ABAR0/code.sig $S/lib/ABAR0/ && cp $WT/research/09-calibrations/ABAR0/roms/EXIT.bin $S/lib/ABAR0/roms/
python3 $WT/research/05-hardware-io/abar0-definition/tools/merge.py $WT/research/09-calibrations/ABAR0/ledger.toml $S/lib/ABAR0/ledger.toml $WT/research/05-hardware-io/abar0-definition/trace/p00-common.toml $WT/research/05-hardware-io/abar0-definition/trace/pNN.toml
echo '{"cmd":"reverify","logs":false}' | $WT/emulator/target/release/eec-bench --ledgers $S/lib $S/lib/ABAR0/roms/EXIT.bin
```

The `ledgers` line must load (it lists every problem otherwise) and `reverify` must pass. Then
report: counts written (tables, curves, scalars, flags, RAM), the blockers, and any finding the
coordinator needs (a wrong existing entry, a pin, a profile fact: phase flags, a fault limit, a
range test's thresholds and its code).
