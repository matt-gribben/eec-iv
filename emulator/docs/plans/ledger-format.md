# Strategy ledger format (definition workbench phase 4a)

**Status:** implemented, 2026-11-20, on branch `ledger-4a` from main `ecfc395`, in two steps.
Step 1: `src/toml.rs`, `src/ledger.rs`, `build.rs`, the GUFB ledger and its tests
(`tests/ledger_gufb.rs`, `tests/ledger_format.rs`), with `defs::A9L_LEDGER` generated from the
file. Step 2: the consumers read the matched ledger's profile (§10.4-§10.7), the hand-written A9L
Rust is deleted, the session `ledger` and `ledgers` requests (§8, §1.3), the UI gates (§6.6), and
the tests P5, P6, N1, U1, the session half of J1 and `consumers_match_the_gate_sites`. Where step
2 differs from the text below, the text says so in a "Step 2:" note. Merged to main `5287289`.
Later additions, each merged: §14 (`ledger-ext`, `8f1fc90`), §4.19 (`dcl-2`, `28cc065`), and §4.20,
§11 item 4 and the full GUFB definition (`a9l-def`, `f11f35f`).
**Parent plan:** [definition-workbench.md](./definition-workbench.md), the 4a row of the Phases table,
component 4 and open decisions 1 and 3.
**Readers:** the people (and agents) building 4a. Follow this document exactly. Where it leaves
a choice to you, it says so.

Line numbers below are from `ecfc395`.

Labels in this document:
- **FACT (code)**: the code on `ecfc395` does this today.
- **FACT (plan)**: a plan document says so.
- **FACT / INFERENCE / UNKNOWN** on a value: the label of the research claim, as the ledger will
  carry it.

---

## 0. Decisions in brief

1. **One ledger per strategy.** It lives at `research/09-calibrations/<STRATEGY>/ledger.toml`,
   next to the research, and is TOML on disk (§1, §2). The A9L/GUFB ledger is
   `research/09-calibrations/GUFB/ledger.toml`.
2. **Ledgers are looked up by the versioned strategy key.** The key is in the file
   (`[identity] key = "v3-2c550ab8f545f046"`), not in the file name. The file name stays the
   same when the identity scheme changes, so its history survives a scheme bump (§1.5).
3. **The core reads the same TOML subset as the engine definitions.** Layer 1 of `src/defs.rs`
   moves unchanged into `src/toml.rs`, and `defs.rs` re-exports it. The ledger has its own
   walker (`src/ledger.rs`). It does not use `Doc` or `section()`, because `Doc` treats any
   sub-table with a `label` string as a curve.
4. **No ledger is compiled in** (2026-11-23, `ledger-beside-rom.md` D7). Every ledger, GUFB's
   included, is read from a library folder at run time (§1.2, §1.3). A plain session or UI
   machine has no ledgers until one is loaded.
5. **No constant is generated from a ledger.** The `build.rs` that generated GUFB items for the
   tests is gone (§1.4). Tests read the GUFB ledger at run time and compare it with frozen
   literals; production code reads the parsed ledger.
6. **Capabilities are declared and checked.**
   - The file lists `capabilities = [...]`.
   - The loader refuses a declared capability whose required entries are missing, naming each
     missing one.
   - In Rust, each capability's data is an `Option` that is `Some` exactly when the capability
     is declared, so a consumer cannot read data for a capability the ledger lacks (§6).
7. **Behaviour is preserved.**
   - The plant keeps using the reference image's curve bytes (now the ledger's `reference`
     arrays), as it does today.
   - Every A9L test passes unchanged.
   - Some `ecfc395` outputs are frozen as golden files before the migration and compared after
     it (§12.1).
8. **Conflicts are labelled, not resolved.** Three are recorded: AM1/AM2, the Fmem bit names and
   Ectcnt (§11).
9. **An image's own ledger may extend its strategy's** (2026-11-23, `ledger-beside-rom.md` U3).
   An extends file beside a ROM names its parent by key (`extends = "v3-…"` or `"eecv-…"`) and
   holds only that image's members, sources and vehicles. Everything else comes from the parent,
   so a later fix to the parent reaches every child (§4.21).

10. **A ledger can be written beside a ROM** (2026-11-23, `ledger-beside-rom.md` U4). eec-bench's
    `ledger_write` and `eec-run --write-ledger` write `<stem>.ledger.toml` beside the image: an
    extends file when the library knows its strategy, else a base ledger computed from the
    image's bytes, with its `<stem>.code.sig` (§14.12).

11. **A ROM's ledger is looked for beside it first** (2026-11-23, `ledger-beside-rom.md` U5).
    `library::locate` reads the ledger beside the image's file, then the library's ledger of its
    key (or EEC-V group), for the session, eec-bench and eec-run alike (§5.1). The UI keeps a
    user index of every ledger it has read, by key (§1.6).

---

## 1. Files

### 1.1 Location and naming

- **Path:** `research/09-calibrations/<STRATEGY>/ledger.toml`.
  - `<STRATEGY>` is the strategy's name (`GUFB`, `CBAZA`). If a strategy has no name, use the
    first 8 hex digits of its id (`2c550ab8`). §14.7 gives the full rule, for labelled and shared
    names. It is not the corpus folder: the images of the corpus folder `LA3` are members of
    `T23B/` and `179893db/`.
  - The folder name must equal `[identity] strategy`. The loader refuses a mismatch.
- **One file per strategy.** A related strategy is a different strategy and gets its own
  folder. For example, A9L2 is a patched GUFB with a different key.
- **The code signature** sits next to the file as `research/09-calibrations/<STRATEGY>/code.sig`.
  - The ledger names it in `[identity] signature = "code.sig"`.
  - A ledger that declares no capability (a stub, §14.7) may have no signature and no
    `code.sig`.
  - For GUFB, `git mv emulator/src/signatures/gufb.sig research/09-calibrations/GUFB/code.sig`.
    It is the same bytes.
- **Member images** sit in the folder's `roms/` subfolder, as `research/09-calibrations/<STRATEGY>/roms/<file>`,
  and the members name them relative to the folder (§4.2). A group file's folder (§14.8) holds its
  images the same way.
- No other file in the folder is read by the core. The folder may also hold research notes, as
  the other strategy folders do.

### 1.2 No built-in ledger

No ledger text and no `code.sig` is compiled into any binary (the owner's design of 2026-11-23,
`ledger-beside-rom.md` D7 and D15): a `code.sig` holds the strategy's code bytes, and the
program does not ship the corpus. `Registry::empty()` is the registry of a plain session
(`Session::new()`) and of the UI before its library folders are read. The test
`no_embedded_ledgers` (and its bench and UI copies) checks that no shipped binary holds a
corpus key, member hash or code-signature slice.

### 1.3 Ledgers from a directory

- `Registry::load_dir(root: &Path) -> Result<&'static Registry, Vec<Refusal>>`:
  1. Read every `root/*/ledger.toml` (one level deep), sorted by folder name so the order is
     deterministic.
  2. Read each folder's `code.sig`.
  3. Two directory ledgers with the same key are refused, naming both paths.
  4. (Step 3 before 2026-11-23 started from the built-in ledgers; there are none now.)
  5. Refusals are collected per file. One bad file refuses the whole call, and every problem
     in every file is listed.
  6. (ledger-ext, §14.8) Read every `root/*/group.toml` into `Registry::groups`, apart from the
     ledgers. A folder may hold one of the two files, not both.
  7. An extends file (§4.21) as `ledger.toml` or `group.toml` is refused with "an extends
     ledger lives beside its ROM".
- `Registry::scan_dirs(roots) -> (&'static Registry, Vec<Refusal>)` reads several roots the same
  way, in the order given, but skips and reports what does not load: a bad file, and a key (or
  group id) already taken from an earlier root, which keeps the first. The UI's library folders
  and the default folder of `eec-bench` and `eec-run` load this way; an explicit `--ledgers`, the
  `ledgers` command and the tests use the strict `load_dir`.
- The result is leaked (`Box::leak`) so that sessions, engines and the UI can hold
  `&'static Registry` and `&'static StrategyLedger`. These are `Copy`, so snapshots stay cheap.
  A registry is loaded at most once per command, so the leak is bounded.
- `source` for a directory ledger is the path as given, joined with `<folder>/ledger.toml`.
- **Front ends:**
  - Session: a new command `ledgers` with `{ "dir": "<path>" }` or `{ "dir": null }` (no
    ledgers). It is state-changing and logged, so `--replay` reloads the same set. It is allowed
    only before `load`; afterwards it is refused with "load ledgers before the image".
  - `eec-bench`: `--ledgers DIR` sends that command first. Without it the default folder is
    read (`library::default_folder`: `EEC_LEDGERS_DIR`, where an empty value means none, else
    the first `research/09-calibrations` holding a strategy ledger above the current directory or
    the executable) and logged as an absolute `ledgers` request, with no response line.
    `--no-ledgers` reads none. A `load` still reads the ledger beside the image (§5.1).
  - Step 2: `ledgers` and `ledger` are not `session::Command` variants. The unchanged test
    `bench/tests/bench_a9l.rs` `every_command_round_trips_through_json` matches `Command` with no
    catch-all arm, counts 35 variants, and wants a sample for every `COMMANDS` row, so a new
    variant or row breaks it. They are `Session::load_ledgers(dir, base)` and
    `Session::ledger_value()`, and `eec-bench` answers them beside `help` from a second table,
    `LEDGER_COMMANDS` (`help` lists it under `ledger_commands`). `load` clears the log, so the
    session logs the `ledgers` request ahead of every `load` instead; `--replay` then loads the
    same set. `Session::with_registry` gives a session a registry directly (the tests use it).
  - `eec-run`: `--ledgers DIR`, `--no-ledgers`, and the same default folder.
  - UI: the library folders of its settings (`library = <path>` lines) and `EEC_LEDGERS_DIR`,
    read with `scan_dirs` at start-up and again when File > Add Library Folder… adds one or File
    > Library Folders removes one; a file that does not load gives one toast and a line on
    stderr. Each scan replaces the user index's library lines (§1.6). An open reads the ledger
    beside the ROM first and writes one where none is (§6.6).

### 1.4 Generated constants (deleted)

Until 2026-11-23 a `build.rs` generated GUFB items for the tests from the ledger file. It is
deleted with the built-in ledger (§1.2): tests read the ledger at run time
(`tests/common::{library, gufb, …}`) and compare it with frozen literals.

### 1.5 Identity scheme bump

When `identity::IDENTITY_SCHEME` changes:

1. Run `cargo run --release --example identity_groups -- --golden --signatures`.
   - The example now writes `research/09-calibrations/GUFB/code.sig`. Today it writes
     `src/signatures/gufb.sig`.
   - It prints the new key and the line to change.
2. Edit `[identity] key` in `research/09-calibrations/GUFB/ledger.toml`.
   - Nothing else is edited: no key is compiled in.
   - Nothing is renamed.
3. Tests that tie it together:
   - `tests/identity.rs:1298` and `:1334-1335` (existing): the key and the signature.
   - `signature_matches_ledger_identity` (new, §12): `code.sig`'s embedded key and name equal
     `[identity] key` and `strategy`.
   - The loader refuses any ledger whose key scheme is not `IDENTITY_SCHEME`, with
     "key is scheme N; this build computes scheme M; regenerate". So a stale directory ledger
     is refused, not silently ignored.

### 1.6 The user index (2026-11-23)

The UI records every ledger it reads or writes beside a ROM, and every ledger of its library
folders, in one small file: `library::Index` (`ledger-beside-rom.md` D17). It is a convenience,
not the source of truth.

- **Where.** `EEC_LEDGER_INDEX` when set (tests and shots set it), else `ledger-index` in the
  app folder (`library::app_dir`: `~/Library/Application Support/eec-emu/` on macOS,
  `$XDG_DATA_HOME/eec-emu/` elsewhere), next to the UI settings and the routines. The core takes
  the path as an argument; only the binaries read the environment.
- **Format.** A header line, then one tab-separated line per file:

  ```
  # eec-emu ledger index 1
  library	ledger	v3-2c550ab8f545f046	/abs/…/GUFB/ledger.toml
  library	group	eecv-NGIC9	/abs/…/NGIC9/group.toml	0=<sha256>,8=<sha256>
  beside	ledger	v3-…	/abs/…/MyRoms/A9X.ledger.toml
  beside	extends	v3-2c550ab8f545f046	/abs/…/MyRoms/A9L-copy.ledger.toml
  ```

  The fields are the scope (`library` or `beside`), the kind (`ledger`, `group` or `extends`),
  the key (the strategy key, the EEC-V group id, or for an extends file the parent it names), the
  absolute path, and for a library group its shared banks (bank in hex, then the sha256 of its
  mapped 64 KB; §5.1).
- **Updates.** `record_library` replaces every library line after a scan of the library
  folders; `record_beside` adds (or moves to the end) the line of a file read or written beside a
  ROM. `save` writes a temporary file and renames it into place; a failed write is ignored.
- **Stale lines** are skipped on read and dropped on the next save: a missing file, a file that no
  longer names the line's key, and a malformed line.
- **Lookup** (`library::IndexLibrary`, the UI's `Library`): the library folders' ledgers first,
  then the index's `beside` ledger and group lines, each file read on demand and cached by path,
  modification time and length. An `extends` line is never a parent.

---

## 2. Syntax

### 2.1 The TOML subset

The ledger uses exactly the subset of `parse_toml` (FACT (code): `defs.rs` l.426-464):

- `[a.b]` headers;
- bare keys `[A-Za-z0-9_-]+` and basic-string keys;
- basic strings with the escapes `\" \\ \n \t \r \uXXXX`;
- decimal integers and floats;
- booleans;
- arrays, which may span lines and may nest;
- single-line inline tables with no trailing comma;
- `#` comments.

The parser refuses:

- hex, octal and binary integers;
- dotted keys;
- arrays of tables `[[x]]`;
- multi-line and literal strings;
- dates.

FACT (checked 2026-11-20 by running the real `parse_toml` on a sample of every construct in
this document): non-ASCII strings (`"° BTDC"`, `"λ"`, `"Δλ"`, `"× λ"`), nested arrays of pairs,
an array of inline tables over several lines, a quoted header key `[members."8:2155"]`, and
four-level headers all parse.

**The ledger's own key rules:**

- **Entry ids** (the last header segment, for example `spark_base` in `[table.spark_base]`)
  match `[a-z][a-z0-9_]*`. Member ids (`[members.<id>]`) may also contain `-`, because the
  member ids of §4.2 (`openeec-a9l`) do; they are never named in a `<kind>.<id>` reference.
  - Ids are stable: renaming one is a breaking change, because references use them.
  - A tool-discovered entry with no name yet uses its kind initial and address, for example
    `t_9574` or `f_8de2`.
- **The schema line** is `schema = "ledger/1"`, the first key in the file. Any other value is
  refused.
- **Unknown keys and sections are refused**, with the line named. There are no free-form extras;
  free text goes in `src` or `note`.

### 2.2 Value conventions

| Kind | Written as | Example | Notes |
|---|---|---|---|
| Address | string `"0x" + 4 uppercase hex digits`, or `"<bank>:0x…"` | `"0x9574"`, `"8:0x2155"` | Canonical form only, so one address has one spelling and diffs stay clean. The CLI, session and UI listing write a banked address `8:2155` (eec-v T1); the ledger file, its JSON form and `cal:` origins in definition files (§9: `cal:<catch>@8:0x2155`) keep the `0x` form. The bank form is parsed into `Addr { bank: Some(8), addr }` (`src/addr.rs`). Since EEC-V V3a tables, functions, scalars and flags carry their bank and are read from it (`Bus::peek_at`); a RAM entry is in common RAM and is refused with a bank ("a RAM address is in common RAM, which every bank sees: write it with no bank"), and the DCL and self-test models still read the plain space ("... waits for EEC-V V4a"). |
| Address range | string `"<addr>..<addr>"`, inclusive | `"0x0700..0x07FF"` | |
| Bit | integer 0-7 in a `bit` key | `bit = 7` | |
| Pin | string `<space>:<n>` or `<space>:<addr>.<bit>` | `"hsi:0"`, `"ad:8"`, `"hso:6"`, `"lso:5"`, `"bidi:3"`, `"dco:0"`, `"port_in:0x0930.2"`, `"port_out:0x092F.1"` | `ad` 0-15, `hsi` 0-7, `hso` 0-15, `lso` 0-7, `bidi` 0-7, `dco` 0-7 (a DUCE duty-cycle output: channel n's period word at 0x0940 + 4n, written as the period less one, and its high-time word at 0x0942 + 4n; its duty is high time / (period word + 1), and it is on with a non-zero high time; FACT, VET1 run `duce_isc`); a port address is in the external I/O range 0x0900-0x09FF (`bus::EXT_IO`); a `port_in` may also be in an 8065 window, 0x0400-0x1FFF (V4g: FTE1's pump monitor at 0x0F30 bit 0), whose device or companion reads then return the host's input port there. The same spaces as `faults.md` `Pin`. `rail:` is reserved for faults. |
| Width | `"byte"` or `"word"` | | One enum (§7.1). |
| Scale | number, or the string `"a/b"` with decimal `a` and `b` | `0.25`, `"1/4096"`, `"100/32768"` | Engineering value = raw × scale. `"a/b"` is evaluated once as `a / b` in f64, which is exact for every scale in the GUFB ledger. Use it when the fraction is the evidence (`1/4096` V per count). |
| Display unit | any string, `""` allowed | `"° BTDC"`, `"λ"`, `"% duty"`, `"°F"` | What people see. Never parsed for meaning. |
| SI unit | a unit `defs::unit_si` knows | `"V"`, `"kg/h"`, `"degF"`, `"%"`, `"ms"` | Only where a consumer converts (§4.6 `x_si`/`y_si`, and field-form `unit`). |
| Reference | string `"<kind>.<id>"` | `"ram.rpmx4"`, `"scalar.hphidres"`, `"signal.sto"` | Must name an entry of that kind in the same file; the loader refuses a dangling reference. The kind is singular: `signal` resolves in `[signals]`, the others in `[<kind>.*]`. Every entry path (references, refusal fields, conflict paths) uses this form, for example `signal.am1`, `table.spark_base.scale`. |
| Machine quantity | integer, unit in the key name | `bp_half_period_states = …`, `koeo_ad_counts = …` | Counts, machine states and HSO ticks are not SI units, so the name carries them. |

### 2.3 Four forms

**Form A: entry.** A sub-table `[<kind>.<id>]` used for identity, members, axes, tables,
functions, scalars, flags, RAM variables and relations. It has plain keys, plus:

| Key | Type | Rule |
|---|---|---|
| `label` | `"FACT"`, `"INFERENCE"` or `"UNKNOWN"` | Required on every entry. It labels the entry's main claim: that this address holds this thing with this layout. |
| `src` | string | Required unless `label = "UNKNOWN"`. File and line, listing address, test name or probe. `S-…` tokens must be `[sources]` keys (the `check_sources` rule of `defs.rs`). |
| `field_labels` | inline table `{ <key> = "<LABEL>", … }` | Optional. Overrides the label for the keys it names (for example `{ y_unit = "INFERENCE" }`). The values must be FACT or INFERENCE: an unknown value is left out of the file, never written as a guess. Every named key must exist in the entry. |
| `evidence` | array of inline tables | Optional in 4a. Phases 2 and 3 write it. Each element has keys from `kind` (`listing`, `research`, `rom`, `lookup`, `probe`, `static`, `dynamic`, `xdf`, `test`), `src`, `label`, `log` (a command-log path: absolute, or relative to the ledger's folder, or for an older ledger to the nearest folder above it that has it), `result`, and `expect` (with `log` only: the result replaying the log must give, which `reverify` compares). `kind` and `src` are required. |
| `conflict` | string | Optional. The entry disagrees with other evidence: say with what. Consumers still use the entry's values. The value is never shown in the UI. |
| `note` | string | Optional free text, for the session and the file only. |

**Form B: field.** An inline table `{ v, unit, label, src }` used for single values in profile
sections. It is the engine-definition field form of `defs.rs`:

- `label` is required;
- UNKNOWN has no `v`, and FACT or INFERENCE must have one;
- `unit` is optional, and when present it must be a `unit_si` unit;
- the allowed keys are `v`, `unit`, `label`, `src`, `note` and `conflict`.

**Form D: catalogue fact.** An inline table `{ v, label, src, note }` with four labels (FACT,
INFERENCE, UNKNOWN, CONFLICT), used in `[application.*]`, `[features]` and `[catalogue]` (§14.2).

**Form C: signal.** An inline table in `[signals]`:
`{ pin, display, aliases, label, src, conflict, note }`. `pin` and `label` are required.

**Mapping lines.** In `[readings]`, `[phase]` and the reference keys of `[self_test]`, `[bench]`
and `[plant.ignition]`, a line is `role = "<kind>.<id>"`, a plain reference with no label. A flag
role of `[readings]` may also be written `"!ram.<id>"` (F11, §4.13); no other mapping line takes
the `!`.

- The claim's label is the label of the entry it names.
- A mapping line only says which entry plays the role.
- Mapping lines are the only unlabelled lines in a ledger.

### 2.4 Order

- **File order is significant.** The parser keeps it, and the loader keeps it.
  - `Definition.tables` and `Definition.functions` are in file order.
  - The GUFB ledger lists them in the order of `tables::a9l()` at `ecfc395` (§4.5, §4.6).
- **Signal order** sets the UI label order only where two signals share a pin. The first one
  with a `display` wins.
- No `HashMap` anywhere: `Vec` in file order, as `defs::Table` does.

---

## 3. Labels and evidence rules

1. Every entry, field and signal has a label (§2.3). Mapping lines inherit theirs.
2. **Where the GUFB labels come from:**
   - Copy each label from the research line that `src` cites (`a9l-tables-and-idle.md`,
     `engine-sim-a9l.md`, `ignition-switch.md`, `faults.md`, `ignition-by-strategy.md`).
   - Where the research gives no label for a value the code used, write `INFERENCE`, with
     `src` naming the `ecfc395` code line it came from.
   - Never write `FACT` because a value "has always been there".
3. **Reference data is FACT for one image only.** Raw curve pairs, scalar values and axis
   breakpoints are bytes of (or derived from) the reference member (`identity.reference`).
   - `reference` arrays are FACT: ROM bytes, checked by a test against the corpus (§12).
   - Axis breakpoints are INFERENCE: they come from the calibration's normalisers through the
     research, not from bytes that a test reads.
   - Other members may differ. GUFB has 7 calibration ids among its 10 images.
4. `conflict` records a disagreement and does not resolve it (§11).
5. **Provenance never reaches the UI.** `label`, `src`, `evidence`, `conflict`, `note` and the
   ledger's `source` path appear only in session output and in the file (ui-polish §1; K13).
   - `used_when` is shown in the UI today. So it must hold only the condition, with no
     provenance, no strategy name and no mention of what is not known.
   - It is plain words: no addresses, ledger ids, flag bits or RAM, scalar and flag names
     the glossary does not define. A copy lint test checks the built-in ledgers.
   - §10.1 step 0 fixes the three `used_when` strings that break this.

---

## 4. Sections

A ledger has these sections, in this order. Only `[identity]`, one `[members.*]` and
`[profile]` are required. Anything else is required only by a declared capability (§6).
`[application.*]`, `[features]` and `[catalogue]` (ledger-ext, §14) follow `[sources]`; they
describe the strategy and its vehicles and are never required. An extends ledger holds
`[identity]`, `[members.*]`, `[sources]` and `[application.*]` only (§4.21).

```
schema = "ledger/1"
[identity]  [members.*]  [sources]
[axis.*]  [table.*]  [function.*]  [scalar.*]  [flag.*]  [ram.*]  [relation.*]
[signals]  [profile]  [readings]  [self_test]  [bench]  [plant]  [plant.inputs]  [plant.transmission]  [plant.ignition]  [phase]  [dcl]  [dcl.pids]
```

The examples are GUFB content. They show the form; the builder fills in every entry from §10.

### 4.1 `[identity]` (Form A)

| Key | Type | Required | GUFB | Read by |
|---|---|---|---|---|
| `key` | string `v<scheme>-<16 hex>` (`StrategyKey::from_str`) | yes | `"v3-2c550ab8f545f046"` | matching (§5); `tables::GUFB` (generated) |
| `strategy` | string | yes | `"GUFB"` | folder-name check; `Definition` "nearest" text (through the signature name); `cal:` build strategy check (§9); refusal lists (§6.4) |
| `name` | string | with `definition` | `"A9L (GUFB family)"` | `Definition.name` (test-pinned: `tests/tables_a9l.rs:30`) |
| `short_name` | string | yes | `"A9L"` | UI `Labels.name` (test-pinned: `ui/src/labels.rs` tests, `machine.rs` tests); refusal lists |
| `signature` | file name, relative to the ledger | yes, unless `[profile] capabilities` is empty or holds only `dcl` (§14.7, §4.19) | `"code.sig"` | `match` related check; its key and name must equal `key` and `strategy` (the loader refuses a mismatch on `identity.signature`) |
| `reference` | member id | yes | `"openeec-a9l"` | the image whose bytes the `reference` values are |
| `label`, `src` | | yes | `FACT`, `"tests/data/identity-golden.tsv rows 5, 57-63, 92, 111; strategy-identity.md:136"` | |

```toml
schema = "ledger/1"

[identity]
key        = "v3-2c550ab8f545f046"
strategy   = "GUFB"
name       = "A9L (GUFB family)"
short_name = "A9L"
signature  = "code.sig"
reference  = "openeec-a9l"
label      = "FACT"
src        = "tests/data/identity-golden.tsv rows 5, 57-63, 92, 111; research/09-calibrations/strategy-identity.md:136"
```

### 4.2 `[members.<id>]` (Form A): the images known to run this strategy

| Key | Type | Required | Notes |
|---|---|---|---|
| `catch` | string, ASCII alphanumeric | no (§14.7); `cal` needs it on the reference member | The catch code, as written in `cal:<catch>` and in build files. Several members may share one (three A9L images). Left out when the file name is not a catch code. |
| `image` | string | yes | Path relative to the ledger's own folder, with no `..` component and no leading `/` (the loader refuses both). A repo image lives in the strategy folder's `roms/`, so it reads `roms/A9L.bin`. `research/09-calibrations/roms/MOVED.tsv` maps each image's earlier path under `roms/public/`. A ledger written beside its image (§14.12) sits in the image's folder, so its member reads just the file name (`image = "A9L-copy.bin"`). |
| `size` | integer | yes | Bytes. |
| `sha256` | string, 64 lowercase hex | yes for the reference member, else optional | |
| `calibration` | string, 16 hex | yes | `Identity.calibration` as displayed. |
| `fingerprint` | string | yes | `Identity.fingerprint` as displayed. Per image: S0Z and kvitek are `ck@none-…`. |
| `definition_checked` | bool | yes | True when a test has seen this image look up the definition's tables at their addresses with their column counts. |
| `definition_differs` | bool | no (default false) | True when the ledger's definition is known wrong for this image (its axes' normalisers differ from the reference image's: ANY1's KIP0, LAG0, M3Y and RAT1). Refused on the reference member and together with `definition_checked = true`. The session and the UI serve no definition to an image it marks (§5.2). |
| `bank_map`, `short_bank` | array of banks 0-15; integer | no (EEC-V V4a) | The file's own bank order, one CPU bank per file slot in file order (and the bank a 216 KB dump holds short): for a dump whose order detection cannot find (a 224 or 216 KB file). Needs the member's `sha256`: the session loads a file with no layout given in the order the member with its sha256 gives, and the strategy found must then be that ledger's. Refused on `[machine]`. |
| `label`, `src` | | yes | |

GUFB members (FACT, `tests/data/identity-golden.tsv`; sizes and hashes are for the builder to
compute from the corpus):

| id | catch | image | calibration | fingerprint | definition_checked |
|---|---|---|---|---|---|
| `openeec-a9l` | A9L | `roms/A9L.bin` (sha256 `b65e5384…7b42e`, 32768) | `74a5214be4686901` | `ck@786a-resete15f86ff41b9fc5a` | true (`tests/tables_a9l.rs`) |
| `dantob-a9l` | A9L | `roms/dantob-a9l.BIN` | `74a5214be4686901` | `ck@786a-…` | false |
| `kvitek-a9l` | A9L | `roms/kvitek-a9l.BIN` | `a76d7a790e34642e` | `ck@none-resete15f86ff41b9fc5a` | false |
| `a3m` | A3M | `roms/A3M.BIN` | `53f9894cb8c250bc` | `ck@786a-…` | false |
| `a3m1` | A3M1 | `roms/A3M1.BIN` | `53f9894cb8c250bc` | `ck@786a-…` | false |
| `a3m2` | A3M2 | `roms/A3M2.BIN` | `686dc0fdbe1a0d80` | `ck@786a-…` | false |
| `a9m` | A9M | `roms/A9M.BIN` | `9a48a93831c01cc3` | `ck@786a-…` | true (`tests/identity.rs:1381`) |
| `d3d` | D3D | `roms/D3D.BIN` | `33ab13b49e0283e0` | `ck@786a-…` | false |
| `s0z` | S0Z | `roms/S0Z.BIN` | `55405697fbc7415a` | `ck@none-…` | false |
| `x3z` | X3Z | `roms/X3Z.BIN` | `8a0ad6b53ca02462` | `ck@786a-…` | false |

The `…` in the table only shortens this document. Write the full strings in the file.

### 4.3 `[sources]` (optional)

This is the `defs.rs` form: `S-NAME = "citation"`. A `src` that names an `S-…` token must find
it here.

### 4.4 `[axis.<id>]` (Form A)

| Key | Type | Required |
|---|---|---|
| `name` | string | yes |
| `unit` | display unit | yes (may be `""`) |
| `values` | array of numbers, strictly ascending | yes, at least 2 |
| `source` | reference `function.<id>` or `ram.<id>` | optional (phase 2 writes the normaliser) |
| `label`, `src` | | yes |

There are 12 GUFB axes. Use the ids and values of `tables::a9l()` at `ecfc395` (`tables.rs`
l.646-657): `rpm`, `load`, `perload`, `ect_fuel`, `atmr1`, `ect_spark`, `ect_accel`, `tar`,
`ect_isc`, `atmr3`, `mfa_rpm`, `mfa_load`.

- Two axes with identical values stay two entries when the code has two (`ect_accel` and
  `ect_isc`). The definition golden test (§12.1) compares names and values, not identity.
- Label: INFERENCE (calibration-derived through the research; §3 rule 3).

```toml
[axis.rpm]
name   = "RPM"
unit   = "rpm"
values = [500, 700, 900, 1100, 1300, 1500, 2000, 2500, 3000, 4000]
label  = "INFERENCE"
src    = "a9l-tables-and-idle.md (normaliser fn8CDE); tables.rs:646 at ecfc395"
```

### 4.5 `[table.<id>]` (Form A): 2-D byte tables, row-major

| Key | Type | Required | Maps to `TableDef` |
|---|---|---|---|
| `addr` | address | yes | `addr` |
| `name` | string | yes | `name` |
| `group` | `"spark"`, `"fuel"`, `"air"`, `"sensor"`, `"transmission"` (an automatic gearbox: shift schedules, pressures, converter clutch) or `"diagnostics"` (on-board monitor and self-test limits; both added 2026-12-01) | yes | `group` |
| `signed` | bool | yes | `signed` |
| `scale` | scale | yes | `scale` |
| `unit` | display unit | yes | `unit` |
| `decimals` | integer 0-6 | yes | `decimals` |
| `rows`, `cols` | axis id | yes | `rows`, `cols` (cloned from the axis) |
| `used_when` | string | yes | `used_when` (condition only, §3 rule 5) |
| `xdf_title` | string | optional | phase 4b pairs entries with GUFB.xdf |
| `label`, `src`, … | | yes | not in `TableDef` |

There are 13 GUFB tables, in this order:

```
0x9574, 0x95C4, 0x9614, 0x9664, 0x9710, 0x9BF0, 0x9C40, 0x9160, 0x91CB, 0x96B4, 0x96C0, 0x9366, 0x9BA0
```

The values are from `tables.rs` l.671-694. The cell layout (address, rows × cols) is FACT: the
lookups are seen with the defined column count (`tests/tables_a9l.rs`). Take the scale and unit
labels from `a9l-tables-and-idle.md`. The accel-enrichment scale at 0x91CB gets
`field_labels = { scale = "INFERENCE" }`, with `src` stating the absolute scale is not traced.

Four table ids are fixed, because other entries refer to them:
- `spark_base` (0x9574);
- `spark_lom_sea` (0x95C4);
- `spark_lom_alt` (0x9614);
- `startup_enrichment` (0x9C40).

The builder chooses the other ids, following §2.1.

```toml
[table.spark_base]
addr      = "0x9574"
name      = "Base part-throttle spark"
group     = "spark"
signed    = false
scale     = 0.25
unit      = "° BTDC"
decimals  = 1
rows      = "load"
cols      = "rpm"
used_when = "Part throttle. Blended towards the load-management table by Lugtmr (0x145) / 32, which counts up whenever Load is above about 0.02 at 1600 RPM and over."
label     = "FACT"
src       = "a9l-tables-and-idle.md §…; lookups seen with 10 columns (tests/tables_a9l.rs)"
```

### 4.6 `[function.<id>]` (Form A): 1-D (X, Y) pair lists, X descending in the ROM

| Key | Type | Required | Maps to |
|---|---|---|---|
| `addr`, `name`, `group` | as in tables | yes | `FuncDef` |
| `width` | width | yes | `FuncDef.width`; `LedgerCurve.width` |
| `x_signed`, `y_signed` | bool | yes | `FuncDef` |
| `x_name` | string | yes | `FuncDef.x_name` |
| `x_scale`, `y_scale` | scale | yes | `FuncDef`; `LedgerCurve` |
| `x_unit`, `y_unit` | display unit | yes | `FuncDef` |
| `y_decimals` | integer | yes | `FuncDef.y_decimals` |
| `definition` | bool, default `true` | optional | `false` keeps the entry out of `Definition.functions` (a profile-only curve). In 4a BP 0x8C78 and fn018 0x8C90 used it, to keep the `Definition` of the time byte for byte; since the A9L definition traces (2026-11) both are in the definition and no GUFB entry sets it. |
| `role` | a `defs::CURVE_ROLES` path | optional | `LedgerCurve.role` (`cal:` resolution, §9) |
| `axes` | `"as_role"`, `"inverse"` or `"through_input_network"` | with `role` | `LedgerCurve.axes` |
| `x_si`, `y_si` | `unit_si` unit | with `role`, when the display unit is not a `unit_si` unit | `LedgerCurve.x_unit`/`y_unit`. They name the same scaled value in a unit the loader knows (`"°F"` → `"degF"`, `"% duty"` → `"%"`). |
| `reference` | array of `[x, y]` integer pairs | with `role`, or when the plant reads the curve | Raw stored values as unsigned integers (bytes 0-255, words 0-65535), X descending, ending at the X-minimum pair exactly where `read_function` stops. Signs come from `x_signed`/`y_signed`. Example: the thermistor Y `0xEC` is written `236`, not `-20`. |
| `label`, `src`, … | | yes | |

**GUFB functions.** There are 11 definition functions in the `tables.rs` l.711-723 order:

```
0x9504, 0x94AC, 0x9B80, 0x9B48, 0x987A, 0x9DE8, 0x9B30, 0x9C90, 0x9256, 0x8DE2, 0x8DB0
```

Then 2 functions that 4a kept out of the definition with `definition = false` (both are in the
definition since the A9L definition traces, 2026-11: a running strategy reads them on every pass,
so the UI must not list them as undefined):
- `bp_transfer` 0x8C78, from `A9L_CURVES`;
- `fn018` 0x8C90 (phase, §4.17). The builder takes its width and signs from `ignition-switch.md`
  §1.2 and the listing at 4582-458e, and labels it accordingly.

**Roles and references** (the values are FACT, `defs.rs` `A9L_CURVES` and `engine.rs`
`THERMISTOR`/`MAF_CURVE`/`INJ_OFFSET`):

| id | addr | role | axes | display units → `x_si`/`y_si` | reference |
|---|---|---|---|---|---|
| `maf` | 0x8DE2 | `maf.curve` | `as_role` | V → (V), kg/h → (kg/h); `field_labels = { y_unit = "INFERENCE" }` | the 27 pairs |
| `injector_offset` | 0x9B30 | `injectors.dead_time` | `as_role` | V, ms (`y_scale = 0.03125`) | 12 pairs |
| `isc_flow` | 0x9256 | `idle_air.curve` | `inverse` | lb/min; `% duty` → `y_si = "%"` | 11 pairs |
| `bp_transfer` | 0x8C78 | `bp.curve` | `inverse` | Hz; inHg (`field_labels = { y_unit = "INFERENCE" }`) | 5 pairs |
| (ANTI) `map_freq` | 0xD2D2 | `map.curve` (F2) | `as_role` | X raw × 1/256 = Hz, Y 1/512 inHg → Pa | 12 pairs; X falling, Y falling with it |
| `thermistor` | 0x8DB0 | `thermistor.curve` | `through_input_network` | `"A/D counts"`; `°F` → `y_si = "degF"` | 10 pairs |

**Units differ from the old stub.**
- The old stub wrote the injector offset as 31.25 µs per count; the ledger writes 0.03125 ms.
  - It is the same quantity, so after SI conversion the dead time is identical within f64
    rounding.
  - `tests/defs_files.rs:101` allows 1e-15.
- The old stub's `name` strings ("… (Pwofs)") give way to the definition names.
- FACT (code): `tests/defs_files.rs` and `src/defs.rs:2222-2255` read `LedgerCurve.name` only in
  failure messages. They check the injector curve only through SI values and unit dimensions
  (`ms` and `us` are both seconds).

```toml
[function.maf]
addr       = "0x8DE2"
name       = "MAF transfer"
group      = "sensor"
width      = "word"
x_signed   = false
y_signed   = false
x_name     = "MAF signal"
x_scale    = "1/4096"
x_unit     = "V"
y_scale    = 0.3168
y_unit     = "kg/h"
y_decimals = 1
role       = "maf.curve"
axes       = "as_role"
reference  = [
  [65535, 2637], [19530, 2637], [18199, 2195], [17109, 1881], [15917, 1577], [14516, 1260],
  # … all 27 pairs, as defs.rs A9L_CURVES …
  [2339, 43], [0, 43],
]
label        = "FACT"
field_labels = { y_scale = "INFERENCE", y_unit = "INFERENCE" }
src          = "engine-sim-a9l.md:332,367-374 (Cloud MAF 0x6DE2 = ROM 0x8DE2; 0.3168 Y kg/h)"
```

### 4.7 `[scalar.<id>]` (Form A): single calibration values, and constants in code

| Key | Type | Required |
|---|---|---|
| `name` | string | yes |
| `addr` | address | yes, unless `value` is given |
| `region` | `"calibration"` (default) or `"code"` | optional. `"code"` is an immediate inside an instruction. |
| `width` | width | with `addr` |
| `signed` | bool | with `addr` |
| `count` | integer ≥ 1, default 1 | optional, for a run of `count` values (Check_Timers: 5 bytes) |
| `scale`, `unit` | scale, display unit | with `addr` |
| `reference` | integer, or an array of `count` integers | optional: raw values in the reference member |
| `value` | number | optional: an engineering value with no single address (stoich) |
| `raw` | integer | with `value`, when the code holds it as a constant |
| `xdf_title` | string | optional: phase 4b pairs entries with GUFB.xdf |
| `label`, `src`, … | | yes |

GUFB scalars in 4a: the ones code reads today, plus the phase scalars of §4.17.

| id | addr | width | reference | read by | label |
|---|---|---|---|---|---|
| `hphidres` | 0x9449 | byte | 0 | ignition selector (§4.16) | FACT |
| `pipsc` | 0x9E61 | byte | 8 | PIPs per cycle (§4.16) | FACT |
| `stoich` | (none) | n/a | `value = 14.64`, `raw = 4476` (0x117C) | UI A/F display (§10) | FACT (`a9l-tables-and-idle.md:40,407`: 0x117C = 2¹⁶/14.64, an immediate in Sub21 4C68) |
| `code_table` | 0x7143 | byte, `count = 40` | (none) | none in 4a; optional `[self_test] code_table` | FACT address (`engine-sim-a9l.md:116,602`); `field_labels = { count = "INFERENCE" }` (5 KAM bytes × 8 bits) |
| phase scalars | see §4.17 | | | | |

### 4.8 `[flag.<id>]` (Form A): calibration bytes tested bit by bit

The keys are `name`, `addr`, `bit`, `reference` (0 or 1), `xdf_title` (optional, as on tables),
`label` and `src`. GUFB has none in
4a. Phase 2 writes them from `jb`/`jnb` sites.

### 4.9 `[ram.<id>]` (Form A): RAM variables

| Key | Type | Required |
|---|---|---|
| `name` | string (the strategy's variable name where known: `Rpmx4`, `Saftot`) | yes |
| `addr` | address | yes, unless `sum` |
| `bit` | 0-7 | optional: a one-bit flag |
| `width` | width | yes unless `bit` or `sum` |
| `signed` | bool | yes unless `bit` or `sum` |
| `count` | integer, default 1 | optional (stored codes: 5 bytes) |
| `flag` | bool, default false | optional: a byte or word read as true when non-zero (Clflg) |
| `scale`, `unit` | scale, display unit | yes unless `bit` or `flag` |
| `sum` | array of `["<ram id>", k]` | instead of `addr`: the value is `(Σ k × raw(id)) × scale` |
| `label`, `src`, … | | yes |

- **Evaluation is fixed, so results stay bit-identical to `ecfc395`.**
  - A plain value: `raw as f64 * scale`, where `raw` is `u8`/`i8`/`u16`/`i16` by width and
    sign.
  - A sum: the terms in written order, `k as f64 * raw as f64`, added left to right, then
    `* scale`.
  - FACT (arithmetic): every GUFB reading scale is a power of two, or the literal `0.0024`
    (2.4 µs in ms), so `× scale` equals the old `/ n` exactly.
- **GUFB RAM entries in 4a.**
  - The 16 dashboard readings of §4.13, with their addresses from `A9lReadings::read`
    (`engine.rs` l.1385-1406): `rpmx4` 0x00AE, `cranking` 0x00A1 b7, `underspeed` 0x00A1 b2,
    `synced` 0x002E b6, `fuel_in_sync` 0x002E b7, `ect` 0x00B0, `act` 0x00B1, `vbat` 0x0211,
    `bp` 0x01FE, `maf` 0x0250, `saftot` 0x029A, `fuelpw1` 0x0206, `pwoff` 0x018E,
    `pw_total` (sum), `lambse1` 0x020A, `clflg` 0x0210, `load` 0x025C and `lugtmr` 0x0145.
  - The phase variables (§4.17), `stored_codes` 0x07C4 (`count = 5`) and `vip` 0x002A.

```toml
[ram.saftot]
name   = "Saftot"
addr   = "0x029A"
width  = "word"
signed = true
scale  = 0.25
unit   = "° BTDC"
label  = "FACT"
src    = "engine-sim-a9l.md §5; engine.rs:1395 at ecfc395"

[ram.pw_total]
name  = "Fuel pulse width, bank 1"
sum   = [["fuelpw1", 2], ["pwoff", 1]]
scale = 0.0024
unit  = "ms"
label = "FACT"
src   = "(2 × Fuelpw1 + Pwoff) × 2.4 µs HSO tick (engine-sim-a9l.md §5.3)"

[ram.maf]
name   = "Maf"
addr   = "0x0250"
width  = "word"
signed = false
scale  = 0.3168
unit   = "kg/h"
label  = "FACT"
field_labels = { scale = "INFERENCE", unit = "INFERENCE" }
src    = "engine-sim-a9l.md:367-374 (Maf 0x250 from 0x8DE2; 0.3168 Y kg/h)"
```

### 4.10 `[relation.<id>]` (Form A): how entries combine

This section replaces strategy-name gates in the UI. 4a defines one kind.

| Key | Type | Notes |
|---|---|---|
| `kind` | `"blend"` | |
| `tables` | array of table ids | The tables the relation is shown on. |
| `a`, `b` | table ids | Weight 0 is all `a`; weight `full` is all `b`. |
| `weight` | `ram.<id>` | |
| `full` | integer | |

GUFB:

```toml
[relation.lom_blend]
kind   = "blend"
tables = ["spark_base", "spark_lom_sea", "spark_lom_alt"]
a      = "spark_base"
b      = "spark_lom_sea"
weight = "ram.lugtmr"
full   = 32
label  = "FACT"
src    = "a9l-tables-and-idle.md (Lugtmr blend); ui/src/instruments.rs:475-486 at ecfc395"
```

### 4.11 `[signals]` (Form C): every pin the strategy uses, by name

**Names come from a fixed vocabulary** shared with `faults.md`.
- The engine plant, bench and self-test read signals by these names (§6.1).
- Names outside the vocabulary are allowed, for display only.
- A signal name matches `[a-z][a-z0-9_]*`. Where `faults.md` uses another name for the same
  pin (`saw`, `mil`, `tps`, `fp-relay`), the ledger carries it in `aliases`. Aliases are not
  held to the name pattern, so a dashed `faults.md` name such as `fp-relay` is an alias.

**8065 pin kinds** (EEC-V, built with RUTH's engine profile):
- `ext:N` (0-31): a channel of the external converter an 8065 reads through the expander
  (Hx-AD, LSO A = 0x40 | N), the value a 16-bit word (a 10-bit reading × 64). RUTH's MAF is
  `ext:1`, its HEGOs `ext:2` and `ext:3`, its supply `ext:8`.
- `dev:0xHHHH.C`: channel C of a device behind the 8065's window 0x0C00-0x0C9F, the byte the
  strategy writes to it with C in the high byte (RUTH's idle air is `dev:0x0C82.2`), or, for a
  data word `[machine] device_select` names, while the select register holds the C-th code.
- `dev:0xHHHH.C.B` (automatics T2): bit B (0-7) of that channel's byte, an on/off output such as
  a shift solenoid. It is a level, never a duty: `isc` refuses it.
- `cap:0xHHHH` (automatics T3): a frequency input a device times, the base of a `[machine]
  captures` entry (a speed sensor); the plant sets its frequency and the registers follow.
- `port_in:0x0017.B` (RUTH R9): on an 8065, bit B of the switch inputs its I/O expander
  returns in LSI B (register 0x0017) for the machine's inputs command (`[machine] expander`
  `"inputs 0xNN"`, refused without it); the plant drives it (`[plant.inputs] switches`).
- `ad:13` to `ad:15` on an 8065 convert their input once the plant or the host drives it (an
  8061 reads analog ground there, FACT); RUTH's runner and purge monitors are on 13 and 15.
- `reg:0xHHHH` (automatics T3): a byte the module writes below 0x2000 (0x0024-0x1FFF), read as
  0-255 (a pressure control's command, such as a register in the DUCE window; in the device
  window, the byte last written there). A reset clears the device window's bytes and channels.
- `lso_x:<A-D>.<bit>` (EXIT gearbox, 2026-12-01): bit 0-7 of the byte the module last wrote to
  the I/O expander's output register A, B, C or D (0x15, 0x17, 0x19, 0x1D). A read of those
  addresses gives the expander's inputs, so a `port_out` cannot name an expander output; this
  pin reads the latch (`Ext65::lso_exp`). A level: an on/off output such as a shift solenoid,
  usable wherever an output pin is (a solenoid role, `follows`, `fpm_follows`, the monitors
  below). EXIT's shift solenoids A-C are `lso_x:A.5` to `lso_x:A.7` (R61 goes to LSO A every
  tick, 1:6419-1:6423, the only write of 0x15).
- `lsi_x:<A-D>.<bit>` (EXIT gearbox): bit 0-7 of the expander's input register A-D as its last
  refresh shifted it in. An input the plant may drive itself (`[plant.inputs] monitors`, `switches`, or `held` at a switch's rest level 0 or 1, 2026-12-01): the
  host's level replaces the input model's bit (the loopback's, or a fixed model's) at the next
  refresh (`Ext65::drive_lsi`); bits nobody drives keep the model's. On an 8061 it reads low (no
  expander).
- The plant's analogue signals (`maf`, `tp`, `ect`, `act`, `ego1`, `ego2`, `vpwr`) take an `ad`
  or an `ext` pin; `isc` may be a `dev` channel.

`connector` (EEC-V V4h, optional) is the connector pin the signal is on, with its own label and
source: `connector = { pin = 75, label = "INFERENCE", src = "..." }`, a pin 1-256, no pin on two
signals. The pin is a board fact, usually INFERENCE from a vehicle chart, where the signal's own
label is the ROM resource's. The Pinout tab places the signal there on the connector face of
`definitions/connectors/` its machine takes (by processor and bank count); a signal with none is
listed under the face. FTE1 gives its injectors and its CMP (connector-104.md section 2). Harness pins with no
traced signal are `[connector]` (§4.24).

`display` is the UI pin label.
- `Labels` takes, for each pin, the `display` of the first signal on that pin.
- A pin with no signal (or a signal with no `display`) gets the generic name (`AD13`, `HSI4`,
  `BIDI0`).
- This drops today's placeholders `"spare"`, `"-"` and `"?"`. No test reads them (FACT, grep of
  `ui/src` tests).

GUFB signals (FACT, `ui/src/labels.rs:34-43`, `engine.rs` `pins`, `harness.rs`, `faults.md:285-308`;
label FACT unless shown):

| name | pin | display | notes |
|---|---|---|---|
| `tar` | `ad:0` | TAR | |
| `vcal` | `ad:1` | VCAL | |
| `vpwr` | `ad:2` | VPWR | |
| `occ` | `ad:3` | OCC | |
| `sccs` | `ad:4` | SCCS | |
| `ego2` | `ad:5` | EGO2 | |
| `maf` | `ad:6` | MAF | |
| `tp` | `ad:7` | TP | `aliases = ["tps"]` (the `faults.md` name) |
| `ect` | `ad:8` | ECT | |
| `act` | `ad:9` | ACT | |
| `nds` | `ad:10` | NDS | |
| `ego1` | `ad:11` | EGO1 | |
| `evp` | `ad:12` | EVP | |
| `pip` | `hsi:0` | PIP | |
| `ki` | `hsi:1` | KI | unused on A9L |
| `bp` | `hsi:2` | BP | |
| `sti` | `hsi:3` | STI | FACT @3bf8-3bfe: Stiflg = NOT HSI3 |
| `cid` | `hsi:5` | CID | unused on A9L (Hpcid = 0) |
| `vss` | `hsi:6` | VSS | |
| `idm` | `hsi:7` | IDM | |
| `spout` | `hso:5` | (none) | `aliases = ["saw"]` |
| `inj1` … `inj8` | `hso:6`, `hso:7`, `hso:0`, `hso:1`, `hso:4`, `hso:2`, `hso:3`, `hso:8` | (none) | |
| `scvac` | `lso:0` | SCVAC | FACT (step 2 cites the listing: R46 bit 0 written @354b, @355a) |
| `dol` | `lso:1` | DOL | FACT (listing: `xorb R46,2` @3437) |
| `evr` | `lso:2` | EVR | |
| `isc` | `lso:3` | ISC | |
| `scvnt` | `lso:4` | SCVNT | FACT (listing: R46 bit 4 written @354e, @355f) |
| `sto` | `lso:5` | MIL | `aliases = ["mil"]`; FACT @3521 `orb R46,20`, port write @25fe. Lamp polarity UNKNOWN: `note` only, never UI text. |
| `acc_wd` | `lso:6` | ACC/WD | INFERENCE (step 2): the listing header says ACC/WD, its register map says WOT_AC; no write traced |
| `fp` | `lso:7` | FP | `aliases = ["fp-relay"]` (the `faults.md` name) |
| `canp` | `bidi:1` | CANP | |
| `shift` | `bidi:2` | SHIFT | INFERENCE (step 2): listing header and register map only |
| `am1` | `bidi:3` | AM1 | INFERENCE, `conflict` (§11.1) |
| `am2` | `bidi:4` | AM2 | INFERENCE, `conflict` |
| `fan` | `bidi:5` | FAN | INFERENCE (step 2): R47 bit 5 is written, but the listing's own comment says "Fan?" |
| `fanhi` | `bidi:6` | FANHI | INFERENCE (step 2): listing header and register map only |
| `fpm` | `port_in:0x0930.2` | (none) | FACT @26bd |
| `am1_port` | `port_out:0x092F.1` | (none) | INFERENCE, `conflict` |
| `am2_port` | `port_out:0x092F.2` | (none) | INFERENCE, `conflict` |

```toml
[signals]
pip   = { pin = "hsi:0", display = "PIP", label = "FACT", src = "listing header; engine-sim-a9l.md §5.2" }
spout = { pin = "hso:5", aliases = ["saw"], label = "FACT", src = "engine-sim-a9l.md §5.2; ignition-by-strategy.md" }
am1   = { pin = "bidi:3", display = "AM1", label = "INFERENCE", src = "engine-sim-a9l.md:537,589,624", conflict = "harness.rs OCC model and faults.md:308 put AM1 on port 0x092F bit 1 (signal am1_port)" }
```

### 4.12 `[profile]` (Form B fields, plus the capability list)

| Key | Form | Required | GUFB |
|---|---|---|---|
| `capabilities` | plain array of names (§6) | yes (may be empty) | `["definition", "cal", "labels", "key_cycle", "self_test", "dashboard", "bench", "engine", "phase"]` |
| `kam` | field, `v` = array of address ranges | with `key_cycle` | `{ v = ["0x0700..0x07FF"], label = "FACT", src = "A9L listing header" }` |

- `kam` takes one range or several (EEC-V V4a: an 8065's external KAM may be split, D14), at
  most 16, ascending and apart from each other (`ledger::Kam`); a power loss keeps every range
  and clears what lies between.
- **`[profile.pats]`** (EEC-V V4a; the routes of `eec-v.md` §3.7):

  | Key | Form | Required | Notes |
  |---|---|---|---|
  | `route` | field, `v` = `"variant"`, `"state"`, `"switch"` or `"module"` | yes | (a) a variant with PATS switched off; (b) the "PATS OK" state held in RAM, the writes in `[machine] pats_state`; (c) a calibration or code switch; (d) the PATS module on the SCP bus (RUTH R3) |
  | `immobilised` | mapping line, `ram.<id>` | with `state`, `switch` and `module` | the strategy's own immobilised flag (RUTH R60 bit 3, NGIC9 R9E.b6) |
  | `switch` | mapping line, a byte `scalar.<id>` with an address | with `switch`; allowed with `module` | the switch byte |
  | `off` | field, 0-255 | with `switch`; with `module` exactly when `switch` is given | the value that turns PATS off |
  | `balance` | field, an address | no, only with `switch` and `off` | the checksum word rebalanced after the poke |
  | `query` | field, `v` = array of 1-8 bytes (decimal) | with `module`; allowed with `switch` (then with `ok`) | the bytes the strategy's query frame starts with, as it writes them to the bus controller (RUTH `[67, 151]`, 43 97) |
  | `ok` | field, 0-255 | with `module`, and with `switch` when `query` is given | the module's in-frame response for a valid key (RUTH 127, 0x7F) |
  | `wrong` | field, 0-255 | no, only with `module` or with `switch` and `query` | its response for a wrong key; absent: no answer |
  | `none` | field, 0-255 | no, only with `module` or with `switch` and `query` | its response with no transponder; absent: no answer |

  `[machine] pats_state` is given exactly when the route is `state`.

  The session lays the route (EEC-V V4d, `Session::lay_pats_route`) only while the key's
  transponder is valid (`set_transponder`: `valid`, the default, `none` or `wrong`; set before a
  load or at any time). Route (c) pokes the switch to `off` and, with `balance`, sets that word
  so the code checksum stays as it was; both are **host patches**: not edits (`edits` does not
  list them, `undo_edits` keeps them), taken off for every edit, checksum fix and export (the
  exported image keeps its own bytes), laid again after. Route (b) holds the `pats_state` writes
  before each instruction while the module is powered. With `none` or `wrong` nothing is laid and
  the strategy's own logic runs; a change takes effect at once (a route (c) strategy reads its
  switch at power-up, so Reset to see it). `info` gives `pats`: the route, the transponder, the
  patches and the number of held writes. Ledgers: RUTH (ATAFF) route `switch` with the module's keys
  (owner, 2026-11-27: PATS mapped out of the tune by default, the module a choice), NGIC9 route
  `switch`, RZAU1 route `state`.

  Route (d), `module` (RUTH full build R3), changes nothing in the engine computer: it needs
  `[machine.scp]` (§4.18, `[machine]`), and the session puts the PATS module on that bus as a node
  (`ledger::PatsModule::node`, `scp::Node`) that answers a frame starting with `query` in-frame:
  `ok` for a valid key, `wrong` or `none` for the other two, and nothing where that key is absent.
  The strategy's own code sends the query and judges the answer, with every key. `info`'s `pats`
  adds `module` (`queries` sent, the last `answer`, `frames`) and `ledger_route`. A `module`
  profile may also give `switch`, `off` and `balance`: the PATS-delete tune, which a session
  chooses with `set_pats_route` (`switch`; `ledger` goes back; a load drops the choice). It is
  then laid as route (c) is, with a valid key. The other way round, a `switch` profile may give
  `query`, `ok`, `wrong` and `none` (with `[machine.scp]`): the PATS module, which a session
  chooses with `set_pats_route` (`module`). The module is on the bus whenever its keys are given,
  so with a key that is not valid, on either route, the strategy's own code queries it. `set_pats_route` refuses a route the profile has
  no data for. The `[plant] pats_*` keys of §4.16 are refused since V4d, with where they went.

### 4.13 `[readings]`: dashboard roles (mapping lines)

Each line is `role = "ram.<id>"`. The roles are fixed by the consumers. Every role is required
but `fuel_in_sync`, `lugtmr` (RUTH R4), `map`, `boost_duty` and `idle_rpm` (RUTH R13).

| Role | Kind | The entry must have | `A9lReadings` field | GUFB |
|---|---|---|---|---|
| `rpm` | number | unit `"rpm"` | `rpm` | `ram.rpmx4` |
| `cranking` | flag | `bit` or `flag` | `cranking` | `ram.cranking` |
| `underspeed` | flag | | `underspeed` | `ram.underspeed` |
| `synced` | flag | | `synced` | `ram.synced` |
| `fuel_in_sync` | flag, optional | | `fuel_in_sync` (false without the role) | `ram.fuel_in_sync` |
| `ect_f` | number | unit `"°F"` | `ect_f` | `ram.ect` |
| `act_f` | number | unit `"°F"` | `act_f` | `ram.act` |
| `vbat` | number | unit `"V"` | `vbat` | `ram.vbat` |
| `bp_inhg` | number | unit `"inHg"` | `bp_inhg` | `ram.bp` |
| `maf` | raw | width `word` | `maf` (u16 raw) | `ram.maf` |
| `spark_adv` | number | unit `"° BTDC"` | `spark_adv` | `ram.saftot` |
| `pw_ms` | number | unit `"ms"` | `pw_ms` | `ram.pw_total` |
| `lambse1` | number | unit `"λ"` | `lambse1` | `ram.lambse1` |
| `closed_loop` | flag | | `closed_loop` | `ram.clflg` |
| `load` | number | unit `""` | `load` | `ram.load` |
| `lugtmr` (optional, RUTH R4) | raw | width `byte` | `lugtmr` (`Option<u8>`, `None` without the role) | `ram.lugtmr` |
| `map` (optional, F3) | number | unit `"inHg"` | `map_inhg` (`None` without the role) | absent; ANTI `ram.map` (0x02F8) |
| `boost_duty` (optional, F3) | number | unit `"%"` | `boost_duty` (`None` without the role) | absent; ANTI `ram.boost_duty` (0x02E0) |
| `idle_rpm` (optional, RUTH R13) | number | unit `"rpm"` | `Profile::idle_rpm`, read with or without the dashboard capability | `ram.desired_idle` (Dsdrpm 0x0166, 16 rpm a count) |

- A `raw` role reads the stored integer and ignores `scale`.
- **Ratio learning (2026-12-02).** What a strategy learns of its automatic's ratios, read with or
  without the dashboard capability (`Profile::ratio_learning`), shown in the Vehicle tab's ECU
  column (Ratios learned, Ratio factor) and in the session's `readings` (`ratio_learning`, null
  without it). These lines are not mapping roles:
  - `gear_ratios = ["ram.<id>", ...]`: one word or byte value per forward gear, 1st first; it
    turns the others on.
  - `gear_ratio_unset = { v = <int>, label, src }`: required with `gear_ratios`; the stored value
    of a gear with no learned ratio yet, traced in the ROM. EXIT is 0, from 1:9D37-1:9D45.
  - `ratio_factor = "ram.<id>"` (a number) and `ratio_factor_kept = "ram.<id>"` (a flag),
    optional: the factor the strategy adopts from the learned ratios, and the flag set while it
    is kept.
  - EXIT maps 0x052C-0x0532, 0x0826 and 0x0842 bit 7 (trace/p15.md section 7).
- **Desired idle (RUTH R13).** `idle_rpm` is the strategy's own idle target, traced in its ROM
  (A9L 0x0166, ANY1 0x0176, VET1 and T4J1 0x015C, ANTI 0x015A, each a byte of 16 rpm; RUTH word
  0x118C in rpm x 16; FTE1 byte 0x1456). It is read whether or not the ledger declares the
  dashboard capability (FTE1 maps it alone), and the built-in routines check the idle against it
  (`idle-error`, `hold idle`, `rpm idle`) instead of one engine's numbers.
- **Boost roles (F3, boost plan B4).** `map` and `boost_duty` are the module's own manifold
  pressure and boost solenoid duty, for a strategy that closes a boost loop. Both are optional;
  where they are absent the session's `readings` writes `null` and the Dashboard draws the MAP dial
  and the duty bar disabled ("No such reading in this strategy").
- **Units are fixed per role** (`bp_inhg` and `map` in inHg, `ect_f` and `act_f` in °F): a strategy
  that stores its MAP in kPa folds the factor into its RAM entry's `scale` (1 kPa = 0.2953 inHg)
  and declares `unit = "inHg"`. Unit-converting roles wait for the EEC-V role redesign (decision,
  boost B6: owner and Fable).
- The UI's MAF readout in kg/h is the scaled value of the same entry (`ram.maf`: × 0.3168,
  `"kg/h"`). This replaces the literal at `instruments.rs:296`.
- The loader checks each role's kind and unit, and names the role on a mismatch.
- **Optional role (F3).** `fuel_in_sync` may be left out: a strategy with no sequential-fuel flag
  (ANY1: nothing sets R2E.7, FACT) names none. `A9lReadings.fuel_in_sync` is then false, the
  session's `a9l_readings` writes `null`, and the UI draws the Sequential lamps disabled ("No such
  flag in this strategy"). A line that is present must still name a flag.
- **Inverted flag (F11).** A flag role may be written `"!ram.<id>"`: the reading is the inverse of
  the entry's bit. ANY1 maps `closed_loop = "!ram.olflg"`, its open-loop flag R98.2.
  `ledger::split_invert` is the one parser of the form. `mapping` checks kind and existence on
  the text after the `!` and keeps the line's text; the role goes into
  `DashboardProfile.inverted`, and `A9lReadings::read_with` reads every flag through
  `DashboardProfile::flag`. The `!` on a number or raw role is refused at its line ("! only on a
  flag"), declared capability or not; `[phase]` takes no `!` ("no ! form in [phase]"): a chain item
  uses `clear` and `unless` instead (§4.17).
- **Closed loop from an open-loop flag (EDIS E4 branch review).** When `closed_loop` is the
  inverse of the same bit the `[phase]` profile names as `olflg`, and that profile has no `clflg`
  (`ClosedTest::NotOpen`, §4.17) and resolves, the reading is the phase's closed loop: the flag
  clear **and** every `[phase]` chain item passing (`PhaseProfile::closed_loop`,
  `PhaseProfile::dashboard_closed_loop`). The strategy clears the flag before its tests on every
  pass and sets it again when one fails (ANY1: 0x7323 and 0x7386), so the bit alone reads closed
  for a sample between the two. `A9lReadings::read_with` takes the phase profile for this; the
  session's `a9l_readings` and `RoutineHost::readings` (the routine signal `closed-loop`), the
  UI's lamps and status bar all read through it, so the dashboard and the phase agree on every
  sample. Any other mapping (GUFB's `ram.clflg`, a `!` on another bit, no phase profile) reads
  the flag alone.

### 4.14 `[self_test]`

| Key | Form | Required | GUFB |
|---|---|---|---|
| `sto` | `signal.<id>` on an `lso` or `hso` pin (F10); a `port_out` pin is refused ("self_test.sto on a port_out pin: no change record to decode from"): nothing records port writes | yes | `"signal.sto"` |
| `sti` | `signal.<id>` on an `hsi` pin (grounded = level 0), or on an `ad` pin with `sti_grounded_counts` (VET1: STI read on ad11, the EGO1 channel) | yes | `"signal.sti"` |
| `sti_grounded_counts` | field, integer 0-1023: the counts the `ad` STI line reads grounded; grounding holds the channel there over the plant (`Periph::ad_hold`), opening lets it go. Required with an `ad` STI, refused with an `hsi` one | with an `ad` STI | (absent) |
| `mil` | `signal.<id>` on an output pin (`lso`, `bidi`, `hso`, `port_out`, `dco`, `dev`, `reg`) | optional (lamp drawn when present, with `self_test` or `obd`) | `"signal.sto"`; RUTH `"signal.mil"` (a device bit) |
| `code_table` | `scalar.<id>`: an array with an address, bytes (decimal codes), words (`code_format = "obd2"`) or either (`"bcd"`) | with `obd` | `"scalar.code_table"` |
| `stored_codes` | `ram.<id>`: a byte or word array covering every table entry (a bit or a record each) | with `obd` | `"ram.stored_codes"` |
| `stored_layout` | field, `v` = `"bits"` or `"records"` (EEC-V V4f) | optional (absent: `"bits"`, entry n at bit n % 8 of byte n / 8; that order is provisional, GUFB's bit order not being traced) | absent. FTE1, CBR2, NGIC9: `"records"` |
| `stored_count` | field, 1 up to the table's count: how many entries, from the first, can be stored | optional (absent: the whole table) | NGIC9: 65 (entries 65-101 are self-test results only) |
| `stored_record_bytes`, `stored_mask` | fields, 1-8 and 1-255: each entry's record size, and the bits of its first byte that mean stored | both, exactly with `"records"` | FTE1 and CBR2: 2 and 0x20; NGIC9: 2 and 0x02 |
| `code_format` | field, `v` = `"decimal"` (a byte, the code in decimal), `"bcd"` (a byte or a word as the table is, its hex digits the code: 0x51 = 51, 0x0112 = 112; a digit above 9 is no code) or `"obd2"` (a word: bits 15-14 the letter P, C, B or U, then four hex digits, the first of two bits: 0x0117 = P0117) | optional (absent: `"decimal"`) | `"bcd"`. The EEC-IV ledgers: `"bcd"` (GUFB's byte table since 2026-11-28: A9L flashes the nibbles, 0x70C4-0x70FA); the EEC-V ones `"obd2"` |
| `vip` | `ram.<id>` | optional; nothing reads this key. The phase readout reads the VIP bits through `[phase] predicates` (`koeo`, `koer`; §4.17) | `"ram.vip"` |
| `fast_digit_order` | field, `v` = a permutation of `[1, 2, 3]` (F9): position i of a fast block's three-digit code carries digit `v[i]` (1 = hundreds) | optional (absent: `[1, 2, 3]`, as sent) | absent. ANY1: `[2, 3, 1]` (its digit sender, 0x250F-0x251A) |
| `prompt` | field, `v` = how the prompt shows on the STO line: `"slow_pulse"` (one slow pulse, a slow block that is one whole code of one pulse, read as 10, before any fast block carrying a code); with `control`, the driver's control that answers it (`"brake"`, `"ac"` or `"kickdown"`, as `[plant.inputs] switches` names them; it must be one `switches` maps to an input, or it is refused with "`<control>`: [plant.inputs] switches maps no input to it"), and `hold_s`, the seconds the operator holds it (above 0, at most 60). An `UNKNOWN` prompt (no `v`) declares none | optional (a self-test step that waits for the operator) | absent. GTAS4 and 7af4e252: `{ v = "slow_pulse", control = "kickdown", hold_s = 1.5 }` (the KOEO kickdown step: 576 when the switch is not worked, 577 when it is closed at the step's start) |
| `koer_switches` | field, `v` = the driver's controls the engine-running self-test wants worked on and off while it runs (`brake`, `ac`, `kickdown`, `steering`, `od_cancel`), each once and each one `[plant.inputs] switches` maps to an input, or it is refused with "`<control>`: [plant.inputs] switches maps no input to it" | optional (2026-12-02); read with or without an STO pin (`Profile::koer_switches`) | absent: none. EXIT: `["brake", "steering", "od_cancel"]` (P1703, P1650, P1780 at the test's end unless each was seen both ways). The routine step `work switches` works each on and off twice, a second at each; the built-in `scan-koer` routine runs it during the link's engine-running test, and the scan tool's Run KOER starts `koer-switches` (the same step) beside its request |
| `link` | `[self_test.link]`: `koeo`, `koer`, `results`, each a field whose `v` is the request's data bytes (1 to 7, a request mode 1 to 63 first, in `[scan] physical`); `started`, a field whose `v` is a byte; `deadline_s`, a field whose `v` is seconds (above 0, at most 600) | optional (RUTH full build R10, scan-tool SC6) | RUTH: `[49, 129]`, `[49, 130]`, `[51]`, `0`, `120`. A self-test started and read on the bus, for a strategy with no STI or STO pin: the scan tool learns the node from the module's answer to PID 00, sends `koeo` or `koer` to it (a negative answer `7F`.. ending in `started` means the test started; any other last byte is a refusal, shown as the module sent it), then asks `results` and the routine (the start's bytes after its mode) once a second until the module answers with the results mode + 0x40 and its codes, three a frame, or `deadline_s` passes |

- Wherever `code_table` and `stored_codes` are both named, with or without `obd`, the table must be
  an array of the format's width with an address, the RAM must cover every entry (a bit or a
  record each), and both must end below 0x10000 (Fable's V4f review).
- The STO pulse timing windows (`sto.rs` `PulseClass`) stay in Rust as the decoder default.
  FACT for the A9L encoder; INFERENCE that other strategies share it. ANY1 (EDIS E4) fits them.
- An LSO line is decoded from the LSO change log. An HSO line is decoded from its channel's
  commands in the HSO log, as `Periph::hso_fire` drives the pin (level = command bit 4), with
  commands that repeat the level collapsed (`sto::hso_changes`), from the last key-on (a reset
  does not empty the HSO log). Hosts that keep the HSO log for decoding raise its limit to
  1,000,000 commands (`harness::HSO_STO_LOG_LIMIT`); the session moves the channel's changes out
  at every harvest; the UI trims the log's oldest half before it fills.
- `fast_digit_order` applies to three-digit codes in fast blocks only (`sto::decode_ordered`);
  slow blocks and the one-pulse separator are as sent.
- `prompt` is answered by the routine step `answer prompts` (`routine.rs`), which the built-in
  `koeo` routine runs after grounding STI: from that step the operator watches the STO blocks for
  the prompt and works its control for `hold_s` (on the engine plant through the driver's
  controls, the kickdown being the pedal floored; on the bench, or with no plant, by closing the
  switch input `switches` maps to it), then lets go. A strategy with no `prompt` runs the routine
  as before. The prompt is read once whole (a code gap of quiet after the pulse), so the module's
  wait for the control must outlast the slow code gap (3 s) and `hold_s`.
- Without `mil` the lamp is drawn disabled in the UI ("No lamp output for this strategy").
- `mil` is read with either capability (RUTH R8): the self-test's lamp, or a stored-code-only
  strategy's (`Profile::mil`). An LSO lamp lights for a pulse since the last frame (the STO strategies
  flash it); any other output as the module drives it now. It was an `lso` pin under `self_test`
  only until RUTH R8.
- A per-ledger override is not part of 4a. It is added when a strategy is found to differ.

### 4.15 `[bench]` (Form B fields and mapping lines): the KOEO bench models

| Key | Form | GUFB | Label |
|---|---|---|---|
| `bp` | `signal.<id>` | `"signal.bp"` | (signal) |
| `bp_half_period_states` | field, integer | 15700 (3.14 ms per edge, 159 Hz; window 1200-1783 timer ticks) | FACT (window, `harness.rs:92-96`) |
| `koeo_ad_counts` | field, `v` = array of `["<signal id>", counts]` | `[["tp", 176], ["nds", 704], ["evp", 96]]` | FACT (windows TP 100-250, NDS 556-951, EVP 60-138; research §4.5) |
| `occ` | `signal.<id>` | `"signal.occ"` | |
| `occ_outputs` | field, `v` = array of signal ids on `lso`, `bidi`, `dco`, `hso` or port pins (an HSO pin counts while high, a DUCE channel with a non-zero high time) | `["fp", "evr", "canp", "am1_port", "am2_port"]` | INFERENCE (bench model; `conflict` on the AM pair, §11.1). T4J1 adds two fans on HSO 6 and 7 and one on DUCE 3 |
| `occ_base_counts` | field, integer | 256 (0x100) | INFERENCE |
| `occ_step_counts` | field, integer | 48 (0x30) | INFERENCE (code limit "moves < 30 counts" @0x8F86 is FACT) |
| `fpm` | `signal.<id>` on a `port_in` pin, or on an `ad` pin with `fpm_ad_counts`; optional, with `fpm_follows` (both or neither) | `"signal.fpm"` | VET1: `ad:4`, the EGO2 channel (KOEO 543 with it low and the pump on, 542 with it high and the pump off) |
| `fpm_follows` | field, signal id on an `lso`, `bidi`, `dco`, port, `dev` or `reg` pin; optional with `fpm` | `"fp"` | INFERENCE (mirror; other port bits held 0, UNKNOWN) |
| `fpm_ad_counts` | field, `v` = `[off, on]`, two counts 0-1023: the A/D pump monitor's level with the followed output off and on. Required with an `ad` monitor, refused with a port one. Under the engine plant a monitor on a channel the plant drives (`driven_ad`) is written by the plant: the `off` level with the followed output off; with it on, the plant's sensor when the channel is EGO2's (VET1 and T4J1), else the `on` level (ANTI, whose ad4 is the monitor alone) | with an `ad` `fpm` | (absent); VET1, T4J1 and ANTI `[480, 1000]` |
| `koeo_hsi_low` | field, `v` = array of signal ids, optional | (absent) | ANY1 `["acc"]`: FACT (539 with HSI 4 high, run `koeo_ac_on`) |
| `koeo_idm_half_period_states` | field, integer, optional | (absent) | ANY1 1250 (2 kHz): FACT (window 130 ± 127 µs, runs `koeo_pass`, `koeo_idm_1k`) |
| `koeo_idm_low_states` | field, integer, optional, with `koeo_idm_half_period_states` ("needs bench.koeo_idm_half_period_states") | (absent) | T4J1 320 (64 µs low, high 1310400 states: the EDIS key-on pulse every 262.144 ms). The heartbeat is then a pulse train, low for this long and high for the half period; T4J1's handler times only the low part, and a square wave fast enough for its window loses edges |

- `bp_half_period_states` is in machine states at 5,000,000 per second.
- `koeo_hsi_low` names signals on `hsi` pins ("signal.<id> is not on an hsi pin"). The bench
  (`A9lBench`) holds them low on every update and owns them (`owned_hsi`, `rest_low_hsi()`), so a
  front-end leaves their switches alone. The engine plant runs the bench models too, so the lines
  are also held low under the engine plant.
- `koeo_idm_half_period_states` is in machine states. It needs the `idm` signal on an `hsi` pin
  ("needs signal.idm on an hsi pin"), resolved into `BenchProfile.idm_hsi`. Under the bench plant
  the bench drives a square wave of that half period on the pin and owns it; it stops when the
  bench leaves. Under the engine plant the ignition model owns IDM, and the bench's heartbeat is
  off. The module's real heartbeat is a hardware fact (UNKNOWN); the strategy's window bounds it.
- GUFB sets neither key: no line is held low and no heartbeat runs, so GUFB's owned lines do not
  change.
- When EEC-V V4 makes the crystal a profile value, this key is replaced by a duration in
  seconds. The FACT label is on the window, not on the chosen point.

### 4.16 `[plant]`, `[plant.inputs]` and `[plant.ignition]` (Form B): the engine plant

**`[plant]`**

| Key | Form | GUFB | Label |
|---|---|---|---|
| `injector_banks` | field, `v` = array, one per `injN` signal | `[0, 0, 0, 0, 1, 1, 1, 1]` | FACT (fuel-side banks feeding the EGO sensors; `IoMap::a9l`) |
| `injector_cylinders` (optional) | field, `v` = array of 1-8, one per `injN` signal | absent (one cylinder each) | ANY1: `[3, 3]`, INFERENCE (bank fire: two channels for six cylinders) |
| `isc_flow` (optional) | field, `v` = array of `[duty, flow]` pairs | absent (flow in proportion to the duty) | VET1: the inverse of its transfer table 0xCEC2, INFERENCE; GUFB, ANY1, FTE1 and RUTH likewise from their own transfers since N1 (`na-breathing.md` section 5) |
| `driven_hsi` | field, array of signal ids | `["pip", "bp", "vss", "idm"]` | FACT (code: `pins::OWNED` = 0xC5) |
| `driven_ad` | field, array of signal ids | `["tar", "vcal", "vpwr", "occ", "sccs", "ego2", "maf", "tp", "ect", "act", "nds", "ego1", "evp"]` | FACT (code: `pins::OWNED_AD` = 0x1FFF) |
| `pips_per_rev` | field, integer | 4 | FACT (PIPsC 8 per cycle) |
| `boost_solenoid` (optional; F1, boost plan B2) | field, `v` = a signal id on an `lso`, `hso` or `dco` pin | absent (no solenoid) | T4J1: `"sbs"` (LSO 4, the supercharger bypass), ANTI: `"boost"` (HSO 6, WGCV), FACT |
| `map_input` (optional; F2, boost plan B4) | field, `v` = a signal id on an `hsi` pin named in `driven_hsi` | absent (the bench's fixed BP wave) | ANTI: `"bp"` (HSI2), FACT |
| `vss_pulse_us` (optional) | field, `v` = a pulse width 1-10000 µs | absent (a 50 % square wave) | none since 2026-12-01 (EXIT's 1 µs PLACEHOLDER removed, below) |

- The injector count is the number of `inj1`…`injN` signals, numbered from 1 with no gaps.
- `injector_cylinders` gives the cylinders each injector signal feeds, in `inj1`…`injN` order
  (EDIS E4 S6). Absent, each feeds one. Present, it has one entry per injector ("engine needs
  plant.injector_cylinders with one entry per injector"), each 1-8 ("v is an array of cylinder
  counts 1-8, one per injector"). `EngineProfile.inj_cylinders` holds it. The plant gives each
  signal that many intake ports and counts fuel by opening (cold-start plant, 2026-11-27,
  engine-physics §4.4): every opening of the pin delivers its two-slope fuel, less one dead
  time, into each of its ports as it flows, and each cylinder takes its port's fuel as its charge
  at its intake point. So bank fire, a pulse on every PIP while cranking, a top-up and an
  injector held open are one rule. `EngineSim::fuelled_cylinders` is
  the sum (or the signal count), and the session's `spark_only` compares it with the geometry's
  cylinders.
- `isc_flow` is the idle-air valve's flow against its duty (VET1 profile review): at least two
  `[duty, flow]` pairs, both within 0-1, duty rising strictly and flow not falling ("v is an
  array of at least two [duty, flow] pairs within 0-1, duty rising and flow not falling"). Flow
  is the share of the valve's full-open flow; the plant interpolates it and holds its ends
  (`EngineProfile::isc_flow_share`). Absent, the flow is the duty itself (a stand-in: T4J1, ANTI).
  The share is of the engine file's valve fully open (`[induction] idle_valve_area`, or `[boost]`'s).
- `driven_hsi` may name `cid` (VET1 profile review): the plant then drives the camshaft signal
  on its HSI pin, high for one crank revolution and low for the next, rising 20° after
  cylinder 1's compression TDC (`EngineProfile.cid_hsi`, `engine.rs` `cid_edges`; the position
  is INFERENCE, the cam sensor's place being hardware). Without it no CID is driven.
- **The immobiliser** (`pats_switch`, `pats_off`, `pats_balance`): refused since EEC-V V4d,
  which moved them to `[profile.pats]` (§4.12, route `switch`).
- `driven_ad` may name signals on `ext` pins; the plant writes those to the converter.
- `pips_per_rev` is also the session and UI default for `set_pip_rpm` on this strategy.
- `boost_solenoid` (F1) names the pin the module drives its boost solenoid on. The plant measures
  that pin's share of each step and feeds it to the engine file's `[boost]` parts (a Roots
  bypass on T4J1, the wastegate actuator's bleed on ANTI); the session's `engine_status` reports
  it as `boost_duty`. A signal on another pin space, or no such signal, is refused.
- `map_input` (F2) names a frequency MAP sensor the plant drives: it needs the strategy's own
  frequency-to-pressure curve, a function with role `map.curve` (§4.6), and the pin must be in
  `driven_hsi`. The plant then drives that pin's square wave from its manifold pressure through
  the curve inverted (held at the curve's ends), retuned each step without restarting the wave,
  and stops it while the `map_open` fault is on. An engine file's turbo `[boost]` is fitted only
  where the ledger names a `map_input` (a module that cannot see boost would not control it).
  Images with no engine profile keep 4 (§10.4).

**`[plant.inputs]`**: the module's input network and the resting values the plant drives.

| Key | GUFB | Label | Replaces |
|---|---|---|---|
| `tar_counts` (with `signal.tar` only) | 700 | FACT (< 654 arms accel enrichment) | `engine.rs:1287` |
| `vcal_counts` (with `signal.vcal` only) | 512 | FACT | `engine.rs:1288` |
| `vpwr_volts_per_count` (with `signal.vpwr` only) | `{ v = 0.02737, unit = "V" }` | FACT (engine-sim §6.4); RUTH `0.000427` on `ext:8`, INFERENCE (its MAF and monitor gates read as volts × 16) | `engine.rs:1289` |
| `sccs_counts` (with `signal.sccs` only) | 690 | INFERENCE | `engine.rs:1290` |
| `nds_neutral_counts`, `nds_in_gear_counts` | 704, 980 | FACT window 556-951, INFERENCE points | `engine.rs:1297-1298` |
| `maf_vcal_ratio` | 10240 (0x2800) | FACT (Vmaf = MAF_raw × 0x2800 / VCAL_raw) | the `/ 20.0` in `maf_counts` (10240 / 512) |
| `ego_inverted` | true | FACT direction (rich < 855 counts), INFERENCE polarity | `EngineConfig.ego_inverted` default |
| `maf_zero_flow_counts` (optional, 0-65535: an `ext` MAF reads the converter word) | absent: 117 | the MAF sensor's output with no flow; ANY1's KOEO posts 159 above 20 counts (FACT, ANY1.md §9.4) | the literal 117 in `maf_counts` |
| `ego_zero_counts`, `ego_counts_per_volt` (optional, both or neither) | absent: the stage line 1367 − 1137 × V | the EGO input network: counts at 0 V and counts per volt, falling with the voltage when `ego_inverted` (rising otherwise), clamped to 0-1000. VET1 `1071`, `480`: INFERENCE (the network is hardware), bounded by its ROM (trip 0.45 V at 855 counts; a rich sensor must stay above 559 counts, where ad11 is the self-test request) | `engine::ego_counts` |
| `ego_word_step` (optional, 1-1024) | absent: 1 | the step of the converter word the plant writes for an EGO input on an `ext` channel: the word is a whole number of steps (a 10-bit reading x 64 leaves its low six bits clear; FTE1 reads bit 5 as a sign, `fte1-hego-network-v4r.md`). `ego_zero_counts` may be 0 (an upright network with no offset) | none |
| `ego_post_tau_s` (with `signal.ego3` or `ego4`; EEC-V V4g) | absent: no downstream sensors | the downstream sensors' lag behind the exhaust mixture, seconds (the catalyst's oxygen storage, INFERENCE): the plant drives `ego3` (bank 1) and `ego4` (bank 2), signals on `ad` or `ext` pins named in `driven_ad`, with the upstream sensor law applied to the lagged λ, through the same input network | none: the plant has no downstream sensor |
| `held`, `held_running` (optional; EEC-V V4g) | absent: none | inputs the plant holds at a level with no traced law, `v` an array of at most 32 `[signal, value]` pairs: a signal on an `ad` or `ext` pin named in `driven_ad` (counts in its range), or on a `port_in` pin (0 or 1; on an 8065 a bit of a device or companion window, which the bus answers from its input ports). `held_running` holds its level only while the engine cranks or runs, 0 otherwise (a pump monitor whose output pin is not traced). A stand-in, not physics: FTE1's EPC monitor, purge flow sensor, fluid temperature and pump monitor (`fte1-extra-inputs-v4r.md`), INFERENCE | none |
| `follows` (optional; RUTH R9) | absent: none | inputs that follow one of the module's own outputs, `v` an array of at most 32 `[input signal, output signal, counts off, counts on]` rows: the input a signal on an `ad` or `ext` pin named in `driven_ad` that the plant does not drive already, the output a signal on an output pin (`lso`, `bidi`, `hso`, `dco`, `port_out`, `dev`, `reg`). The input reads `counts off` (0-1023) with the output at 0 and `counts on` with it full, linear between: a level reads 0 or 1, a duty its share, a `reg` byte its value over 255 (an `ext` input takes the 10-bit counts in the top of its word). RUTH's EGR pressure feedback, a rest level and a rise with the regulator duty (`r9-inputs.md` section 3), INFERENCE | none |
| `follows_supply` (optional; RUTH R9) | absent: none | the same, for the low side of a load fed from the battery and read through a divider: `v` an array of `[input signal, output signal, ratio]` rows, `ratio` above 0 and at most 1. The input reads `ratio` x battery volts with the output off and 0 V with it on, linear between (0-5 V over the 10-bit range). RUTH's purge-valve and intake-runner monitors, whose windows its ROM gives and whose divider is hardware (`r9-inputs.md` sections 1 and 2), INFERENCE | none |
| `states` (optional; RUTH R9; digital pins B1, 2026-12-01) | absent: none | inputs that read one of two levels by a state of the car, `v` an array of `[input signal, state, level off, level on]` rows: the input either as for `follows` with whole counts 0-1023, or a digital input the plant does not drive already with levels 0 or 1: a `port_in` pin outside the DUCE/HLOS window, an `lsi_x` pin, or an `hsi` pin that `driven_hsi` does not name (not the self-test input; the plant sets an HSI line with a timed edge); the state `ac_high_pressure` (the high-pressure switch of the vehicle file's `[ac]` is closed) or `steering` (the driver steers against a load, the engine control `steer`). RUTH's A/C pressure switch and power-steering pressure switch (`r9-inputs.md` sections 9 and 10), INFERENCE for the levels; EXIT's A/C pressure switch on LSI B bit 1, `[["fan_switch", "ac_high_pressure", 1, 0]]` (open reads 1) | `held` for those |
| `runner` (optional; RUTH R9) | absent: none | the module's side of an engine's switched intake runners, `v` one row `[feedback input signal, output signal, open-line counts]`: the plant moves the engine file's runners (`[induction] runner_kind`, `runner_travel`) after the output and puts the engine's position switch on the input (`runner_feedback_rest`, `runner_feedback_moved`, volts); on an engine with no switch the input rests at the open-line counts (0-1023). An output-only row `[output signal]` (B3b) is for a module that reads no position back; the output then drives the engine's runners or their vacuum chain (`runner_actuator`) alone | none |
| `egr` (optional; plan bob-plant-models.md piece 2) | absent: none | the module's side of an engine's exhaust gas recirculation, `v` one row `[feedback input signal, regulator output signal]`: the input a signal on an `ad` or `ext` pin named in `driven_ad` that the plant does not drive already, the output any output signal. The plant reads the output's duty each step (an LSO bit's or HSO channel's high time, a DUCE or device channel's duty), recirculates exhaust through the engine file's `[egr]` as that duty opens the valve, and puts the engine's feedback sensor on the input (`[egr] feedback`, `[egr.sensor]`). On an engine with no `[egr]` nothing flows and the input is not driven. ABAR0 `[["dpfe", "egr_vr"]]`, GTAS4 and 7af4e252 `[["pfe", "evr"]]` | none |
| `ac_clutch`, `fans` (optional; RUTH R9) | absent: none | the module's A/C clutch output and its cooling-fan outputs, `v` an array of `[output signal, level]` rows (`ac_clutch` one row), the level (0 or 1) at which the clutch is engaged or the fan runs. With the vehicle file's `[ac]` the engaged clutch loads the engine with the compressor and raises the refrigerant's high side, and a running fan cools the condenser. An `lso` output is read as its mean over the plant's step, as a relay follows it (a watchdog strobe of a few microseconds on the same bit does not move it) | none |
| `ac_cutout` (optional; B1, 2026-12-01) | absent: none | the module's A/C cut-out output, for a module with no clutch command of its own whose relay sits in series with the driver's request: `v` one row `[output signal, level]`, the level (0 or 1) at which it cuts the compressor. The clutch is engaged while the driver asks for A/C (the engine control `ac`), the output is not at its cutting level and the engine runs. Refused with `ac_clutch` (a module has one or the other) and without a `switches` row for the `ac` control (the cut-out follows the request it cuts). GTAS4's and BABY's LSO 6, `[["wac", 1]]`, which also carries the watchdog strobe (`boa-definition/runs/ac/wac_watchdog`) | none |
| `monitors` (optional; EXIT gearbox) | absent: none | digital inputs that read one of the module's output drivers, `v` an array of `[input signal, output signal, on level, open level]` rows: the input a signal on an `lsi_x` pin (or a `port_in` pin outside the DUCE/HLOS window and LSI B) the plant does not drive already; the output a signal on an output pin (as `follows`); the levels 0 or 1. With the driver on (a level, or a duty of at least half) the line reads `on level`, load or none; with it off the load pulls it to the other level, and with no load fitted it rests at `open level`. A load is fitted unless the output's signal name is a solenoid role of the automatics' vocabulary (`ss1`-`ss5`, `ccs`, `tcc`, `epc`) or of the car's transmission file and the car has no such gearbox (a manual car; a gearbox connector unplugged joins this condition). EXIT's shift solenoid monitors (LSI A bits 4, 3, 2, LSI D bit 0) and its converter clutch's (LSI A bit 5): `[[ "ss1_monitor", "ss1", 0, 0 ], ...]`, a low-side driver's line, INFERENCE | the loopback's bit |
| `switches` (optional; RUTH R9) | absent: none | switch inputs the driver works, `v` an array of `[input signal, control]` rows: the input a signal on a `port_in` pin the plant does not drive already, the control `brake` (on while the pedal is pressed at all), `ac` (the air-conditioning request, the engine control `ac`) or `kickdown` (a kickdown switch at the accelerator's end of travel, on with the throttle wide open; GTAS4's and BABY's port 0x0930 bit 3), or `steering` (a power-steering pressure switch, on while the engine control `steer` loads the pump; EXIT's 0x0F30 bit 0, 2026-12-01), or `od_cancel` (an automatic's overdrive cancel button, on while the engine control `od_cancel` holds it pressed; EXIT's 0x0F30 bit 1, 2026-12-02). On an 8065 a `port_in` at 0x0017 is a bit of the switch inputs the expander returns in LSI B for the machine's inputs command (`[machine] expander`). On an 8065 whose expander answers its inputs by the loopback (no inputs command: EXIT), the input is an `lsi_x` bit, which the plant drives as it drives a monitor line (2026-12-01). The input may also be an `hsi` pin that `driven_hsi` does not name and that is not the self-test input (B1, 2026-12-01): the plant sets the line with a timed edge, and the switch takes the line over from a bench `koeo_hsi_low` hold (which is the switch left off; on the bench an operator's switch holds it high). GTAS4's and BABY's A/C request on HSI 4. The `ac` control works the switch; the compressor follows `ac_clutch` or `ac_cutout`. RUTH's brake and A/C demand bits (`r9-inputs.md` section 6), INFERENCE for the polarity | none |

- **TAR and SCCS are optional** (EDIS E4 S6): ANY1 converts neither (FACT). `tar_counts` is
  required exactly with `signal.tar`, and `sccs_counts` with `signal.sccs`: "engine needs
  plant.inputs.tar_counts with signal.tar", "engine needs signal.tar with
  plant.inputs.tar_counts". Without both, `PlantAd.tar` and `PlantInputs.tar_counts` are `None`
  and the plant writes no TAR channel (likewise SCCS).
- **`maf_zero_flow_counts`** (F13): `EngineProfile::maf_counts` returns it below the MAF curve's
  floor. Without the key it is 117 counts (0.57 V), so GUFB's goldens do not move.
- **`ego_zero_counts` and `ego_counts_per_volt`** (VET1 profile): `PlantInputs::ego_counts` turns a
  sensor voltage into counts as `zero − gain × V` (inverted) or `zero + gain × V`. One without
  the other is refused ("engine needs plant.inputs.ego_zero_counts and
  plant.inputs.ego_counts_per_volt together, or neither"). Without both the plant keeps its stage
  line, so GUFB's and ANY1's goldens do not move. VET1 needs its own: it reads STI on ad11, the
  EGO1 channel, below 559 counts, where the stage line puts a rich sensor (about 400 counts).
- **VCAL and VPWR are optional** (EEC-V): RUTH has no VCAL (its MAF reads straight, no
  `maf_vcal_ratio`), and reads its supply on `ext:8`. Each scale or count goes with its signal.
  The plant writes VPWR as the battery volts over `vpwr_volts_per_count`, clamped to the pin's
  range (1023 on `ad`, 65535 on `ext`). Through `ext`, the EGO network's line is clamped to the
  converter word instead of 0-1000.
- **EGO2 and NDS are optional** (ANTI profile): ANTI has one HEGO ([0xCF4B] = 1) and no neutral-drive input ([0xCF43] = 0), so it names neither signal; without `nds` the two NDS levels are left out too (refused when present without it), and the plant writes neither channel.

The plant curves are not keys here. The engine reads the `reference` of the functions whose
roles are `maf.curve`, `thermistor.curve` and `injectors.dead_time`. The dead time is optional:
with no function in that role (RUTH) the plant takes none.

**The engine's pins** (EDIS E4 S6).
- **The spark output** is the signal `[plant.ignition] output` names, `spout` or `saw`, matched
  by its name or an alias, on an `hso` pin ("engine needs signal.saw on an hso pin"). GUFB's
  `spout` carries the alias `saw` (A9L's SAW is the SPOUT pin); ANY1's `saw` is HSO 5.
- **`isc`** is an `lso` bit, an `hso` channel (ANY1: HSO 8 at 160 Hz) or a `dco` channel (VET1:
  DCO 0, read from the DUCE registers), held as `EngineProfile.isc: Pin`; any other space is
  refused ("signal.isc on an lso, hso or dco pin").
- **`am1` and `am2`** are each an `lso`, `bidi` or `port_out` bit (ANY1: LSO 0 and port 0x092F
  bit 4), held as `EngineProfile.am1`/`am2: Option<Pin>` ("signal.am1 on an lso, bidi or
  port_out pin"). They are optional together: a strategy with neither (VET1) has no thermactor
  air; one without the other is refused ("signal.am1 and signal.am2 together, or neither").
- **`evr`** is an `lso` bit or a `dco` channel (VET1: DCO 1), `EngineProfile.evr: Pin`.
- **`vss`** is an `hsi` pin, or (automatics T4) a `cap:` capture the device times
  (`EngineProfile.vss_cap`; "signal.vss on an hsi or cap pin").
- **`vss_pulse_us`** (EXIT gearbox): the road speed sensor reaches its HSI pin as a pulse this long
  once a cycle, resting low, in place of a square wave; the plant retunes the train without
  restarting it as the speed changes (`Periph::retune_hsi_pulse_wave`) and holds the line low
  while the car stands. For a sensor whose conditioned signal is such a pulse. EXIT used it (1 µs,
  a PLACEHOLDER) while the emulator's 8065 HSI stored the pin levels in every capture, so its
  handler (1:616E-1:61A2, which counts captures with HSI5's bit set) counted other pins' edges
  inside a long high time; the 8065 stores a rising-edge channel's 1 only in the capture of its
  own rise (HWREF 6-5.8.2, Table 6-9), modelled since 2026-12-01, and EXIT's road speed is the
  square wave again. A pulse shorter than 32 states is not seen by a real 8065 (HWREF 6-5.8.7).
  The bench's `koeo_hsi_low` no longer holds low a speed
  sensor line (`vss`, `tss`, `oss` on an `hsi` pin) the engine plant drives itself.

**`[plant.transmission]`** (automatics T4, optional): the module's networks under an automatic's
sensors. The transmission file (`definitions/transmissions/<id>.toml`, named by the vehicle's
`driveline.transmission`) gives the gearbox; the strategy maps it through signals named after its
roles: each solenoid's role (`ss1`, `ss2`, `tcc`, `epc`, ...: on/off solenoids on level pins such
as `dev:0xHHHH.C.B`, `lso`, `bidi` or `port_out`; a PWM clutch on `dco`, `dev` or a level pin; a
pressure control on `reg:`, `dco` or `dev`), and the inputs `range`, `tft` (`ad` or `ext`), `oss`,
`tss` (`cap:` or `hsi`: on a capture the plant sets its frequency, on an HSI pin it drives a
square wave of the shaft's speed times the file's `pulses_per_rev`, retuned without restarting;
EXIT's TSS on HSI3). Solenoid roles may be `lso_x` bits. Keys, each a field with its label and source:

| Key | Meaning |
|---|---|
| `range_pull_up` | the pull-up (ohm, 1-1000000) above the range sensor's ladder; the plant drives `range` at ladder / (ladder + pull-up) of full scale |
| `tft_pull_up` | the pull-up (ohm) above the fluid temperature thermistor |
| `tft_pull_down` | a resistor (ohm) from the fluid temperature pin to signal return, in parallel with the thermistor (none without the key); the plant reads the transmission file's thermistor table by log-resistance interpolation |
| `reference_volts` | the networks' reference, V (1-15; 5 without the key) |
| `pressure_sense_gain`, `pressure_amps_per_count` | a variable-force solenoid's sense feedback: with both, the plant drives the signal `<role>_monitor` (the role of the transmission file's `vfs` solenoid) at gain x (battery - command x amps per count x the solenoid's resistance), the command read from the solenoid's own pin |
| `connector` | the signals that run through the gearbox's own connector, `v` an array of at most 32 signal names (each a signal of the ledger): what the plant opens while the session's `gearbox_unplugged` is on (automatics plan §6, `src/trans_connector.rs`). Without the key, the signals named by the gearbox roles (`ss1`-`ss4`, `ccs`, `tcc`, `epc`, `range`, `range1`-`range4`, `tft`, `oss`, `tss`, `epc_monitor`) and by the car's transmission file's solenoid roles. GTAS4 and BABY: `["tcc", "ss34"]` (the A4LD's solenoid connector; NDS and VSS are the car's) |

The key may stand alone (a manual car's strategy whose module drives gearbox solenoids, as the BOA
modules in an MT-75 Scorpio): the condition then opens those pins on any vehicle.

**`[plant.ignition]`**

| Key | Form | Required | GUFB | Label |
|---|---|---|---|---|
| `output` | field, `"spout"` or `"saw"` | yes | `"spout"` | FACT |
| `selector` | `scalar.<id>` (mapping), a byte scalar with an address and a `reference` | no | `"scalar.hphidres"` | FACT |
| `edis_from` | field, integer 1-255 | with `selector` only | 1 (A9L listing 0x2AE6: `cmpb R0,[Rf8+19]; je 2b4e`, any non-zero Hphidres takes the SAW path) | FACT |
| `pips_per_cycle` | `scalar.<id>` (mapping) | yes | `"scalar.pipsc"`: 4, 6 or 8 give EDIS-4/6/8; any other value gives 8 | FACT |
| `saw_counter` | field, `"accumulate"` or `"restart"` | no (absent: `"accumulate"`) | (absent): the EDIS SAW accumulator sums the high time between reads (FACT [P874]). RUTH `"restart"`: it sends a SAW after both PIP edges while cranking (the 2048 µs multi-spark code included), so the stage it drives must read the last pulse, or the code never registers | INFERENCE (emulator run; RUTH's stage is in the module) |
| `idm_inverted` | field, `true` or `false` | no (absent: false) | (absent): the EDIS model's IDM line rests low and pulses high. T4J1 `true`: its IDM handler times the low part of each pulse (512 µs running, 64 µs at key-on), so the line rests high and pulses low | FACT (T4J1's handler 0x51F6 and table 0xFDEA) |
| `msd_max_rpm` | field, an engine speed 300-10000 rpm | no (absent: the stage model's 1200 rpm, [P676]) | (absent) | RUTH 1250: it adds the multi-spark offset to its SAW until R77 reaches 1:3EEE = 5000 (rpm x 4), and its stage is inside the module, so the stage takes multi-spark up to there (INFERENCE; r2-spark.md section 2.2) |
| `stage` | field, `"module"` or `"ecu"` | no (absent: `"module"`) | (absent): the ignition stage (crank decode, coil drivers) is a module beside the ECU, an EDIS or TFI module. RUTH `"ecu"`: the PCM triggers the coil pairs itself, no separate module (the Mondeo workshop manual; `ignition-hardware.md`). Display only: the engine bay draws the module's box or not | FACT for RUTH (manual) |

- **The kind.** `output` is what the reference member's calibration drives. With a `selector`,
  the simulator takes EDIS when the selector byte, read unsigned, is at least `edis_from` (A9L's
  "non-zero" is `edis_from = 1`; the native EDIS type bytes are 4), and TFI below it. With no
  `selector`, `output` is the only kind: `"saw"` is EDIS-N, with N from `pips_per_cycle`, and
  `"spout"` is TFI.
- **Checks, whatever the capabilities.**
  - `selector` and `edis_from` come together: "edis_from needs a selector" at
    `plant.ignition.edis_from`, "a selector needs edis_from" at `plant.ignition.selector`.
  - The selector scalar must carry a `reference` (§4.7 makes it optional on scalars in general):
    "scalar.<id> has no reference".
  - That reference, as an unsigned byte, is at least `edis_from` exactly when `output` is
    `"saw"`; a mismatch is refused naming both, which catches a wrong predicate or a wrong byte.
  - `"coil"` is refused: no surveyed strategy fires coils from the EEC (FACT for the six families
    of ignition-edis.md, GUFB included), so there is no kind for it to select.
- **Reserved.** `hso_tick_us` is refused with "'hso_tick_us' is reserved: the crystal is [machine]
  states_per_second" (built in EEC-V V2d): the HSO tick is 12 states, so a 2.0 µs tick is an 18 MHz
  crystal, a machine-wide quantity (§4.18). `expected_cylinders` and `saw_formula` stay reserved
  ("(EDIS E4)"); PIPsC is the cylinder count and the SAW arithmetic is the same in every family
  surveyed, so neither is needed.

The simulator reads `selector` and `pips_per_cycle` with a byte read, so `engine` requires
`pips_per_cycle`, and `selector` when either `selector` or `edis_from` is present, to name a byte
scalar with an address (§6.1).

### 4.17 `[phase]`: ignition-switch phase flags (mapping lines and the closed-loop chain)

`[phase]` holds the mapping lines of the roles and one `chain`, the closed-loop tests in the
strategy's own order. `PhaseProfile::from_ledger` resolves both. The roles are the fields of
`ignition-switch.md` §3.2 `PhaseProfile`: 24 required (`ledger::PHASE_ROLES`; `vip` left in EEC-V V4b,
its bits became predicates) and 6 optional
(`ledger::PHASE_OPTIONAL_ROLES`, EDIS E4 S10 and RUTH R4):

- `clflg`, a closed-loop flag. Without it, closed loop is `olflg` clear with every chain item
  passing (`ClosedTest::NotOpen`). The second condition is there because a strategy clears its
  open-loop flag before its tests and sets it again when one fails, so a sample taken during
  the pass can read it clear. ANY1 does this at 0x7323 and 0x7386.
- `tkyon2`, `chkair` and `ectcnt` (RUTH R4): a power-up delay (without it there is no power-up
  phase), a thermactor air flag (without it the warm-up checklist has no air item) and a
  counter nothing reads beyond the profile. RUTH has `tkyon2` (1:4868 against the power-up timer
  0x16CA) and `ectcnt` (0x14CE), traced in R7 (`r7-phases.md`); it has no air flag.
- `egosss` and `egocl1`, the EGO switch count the warm-up latch needs and its limit. They come
  together; either one alone is refused ("phase needs phase.egosss and phase.egocl1 together").
  Without them `PhaseProfile.ego` is `None`: the warm-up latch counts no switches, and the UI's
  warm-up checklist draws its EGO item disabled.

GUFB has all 31. ANY1 (58665f2f) has the 28: R98.2 is its only closed-loop flag, and Wrmego is
set straight after Check_Timers with no switch count (`research/05-hardware-io/edis-native/
ANY1.md` §9.5). The GUFB targets come from the `ignition-switch.md` table (FACT, listing plus
probe; widths from the same plan):

| Role | Target | GUFB entry |
|---|---|---|
| `cranking`, `underspeed` | ram | 0x00A1 b7, b2 (shared with readings) |
| `rpmx4` | ram | 0x00AE |
| `putmr` | ram | 0x0134, word, 1/1024 s |
| `tkyon2` | scalar | 0x9482 |
| `tslpip` | ram | 0x013E, word, 1/1024 s |
| `pump_timeout` | scalar, `region = "code"` | 0x50F6, word, reference 0x0400 |
| `pump` | ram | 0x0046 b7 |
| `vpiptm` | scalar | 0x8ED6 |
| `apt` | ram | 0x00D0, byte signed |
| `wot` | ram | 0x0024 b0 |
| `atmr1`, `atmr2` | ram | 0x00C8, 0x00C9, byte |
| `tcstrt` | ram | 0x00AD, byte signed, × 2 °F |
| `clflg` (optional) | ram | 0x0210 (shared) |
| `olflg`, `wrmego` | ram | 0x00EE b2, 0x00EF b2 |
| `egosss` (optional, with `egocl1`) | ram | 0x02A4 |
| `egocl1` (optional, with `egosss`) | scalar | 0x9A98 |
| `chkair` | ram | 0x0025 b6 |
| `cthigh`, `ctlow` | scalar | 0x9E5E, 0x9E5F |
| `cl_timers` | scalar, `count = 5` | 0x9A8C |
| `fn018` | function | 0x8C90 |
| `startup_table` | table | 0x9C40 (`table.startup_enrichment`, already in the definition) |
| `iscflg` | ram | 0x0157, byte signed |
| `fmem` | ram | 0x00C5 (`conflict`, §11.2) |
| `warm_up`, `kam_error` | ram | 0x0025 b1, 0x0028 b7 |
| `ectcnt` | ram | 0x0265 (`conflict`, §11.3) |

- `PhaseProfile.pump_timeout_imm` is named `pump_timeout` here, because the `region` key carries
  "immediate".
- `wrmego` and `chkair` stay roles although the chain tests them too, because the warm-up
  checklist shows them.

**`predicates`: what the phase reader asks of RAM (EEC-V V4b).** An array of items with the
chain's test forms (`need`, `clear`, or `a`, `cmp`, `b`, and an optional `when` or `unless`),
each named by `test` instead of `reason`: `koeo` and `koer` (the self-test phases), `no_pip` (no
PIP yet: the key-on and prime phases), `stalling`, `closed_throttle` and `wide_open` (the region;
part throttle otherwise), and `after_start` (optional, RUTH R7): the strategy's own after-start
state. With one or more `after_start` items the reader shows after-start (step 9) while any of
them holds; `after_start_left_s` is still the table's end where `fn018` and `startup_table` give
one, else none. Without an item, after-start is Atmr1 below the first time the curve reaches an
all-zero row of `startup_table`, as before; a strategy whose table has no such row (RUTH, ANY1,
VET1, ANTI) then never shows after-start. RUTH's two items are its after-start path select
(9:7972-9:7978: the path runs while R69 bit 5 or R56 bit 2 is clear). Several items with one name hold when any does (A9L's `no_pip` is Rpmx4
0, or no PIP within Vpiptm); a name with no item never holds. The reader keeps the phase order of
§3.2; the strategy-specific tests (A9L's VIP bits 6 and 5, the sign of Apt) are the ledger's.

**`chain`: the closed-loop tests, in the ROM's order.** An array of single-line inline tables,
one per test, in the order the strategy runs them. The first item that fails is the reason the
strategy takes for open loop (`PhaseReadout.open_reason`), so the order is FACT data from the
strategy's own listing, not a choice. Keys of an item:

| Key | Value | Meaning |
|---|---|---|
| `reason` | one of `low_load`, `throttle`, `warm_up`, `pips`, `air`, `limiter`, `lugging`, `closed_throttle`, `economy`, `high_load`, `other` | the open-loop reason when the item fails; `other` (EDIS E4 S10) for a test whose role is none of the rest |
| `need` | `"ram.<id>"` | passes while the bit is set (a value entry counts as set when non-zero) |
| `clear` | `"ram.<id>"` | passes while the bit is clear |
| `a`, `cmp`, `b` | `a` and `b`: `"ram.<id>"`, `"scalar.<id>"` or an integer; `cmp`: `eq`, `ne`, `lt`, `le`, `gt`, `ge` | passes while `a cmp b` holds (the condition that keeps the loop closed). Each side is read raw, with its entry's width and sign |
| `when` | `"ram.<id>"` | the item is tested only while the bit is set (it passes otherwise) |
| `unless` | `"ram.<id>"` | the item is tested only while the bit is clear |

- An item has exactly one test (`need`, `clear`, or `a`/`cmp`/`b`) and at most one guard.
- The loader refuses an unknown reason, an unknown `cmp`, both `when` and `unless`, a target of
  the wrong kind, an unknown key, and (with the `phase` capability) a missing or empty `chain`.
  Each refusal names `phase.chain[<i>]` and the `chain` line.
- `PhaseProfile::from_ledger` refuses what has no single address (a scalar with no `addr`, a
  `sum` RAM entry), a bit where a value is compared, and a compare whose two entry sides differ
  in sign. Its error names the role or `phase.chain[<i>].<key>`.
- GUFB's chain (`A9L_lst.txt` 4267-42b6; 42b3 is Olflg's only writer):

| # | ROM | reason | test |
|---|---|---|---|
| 0 | 4267 | `low_load` | `need = "ram.qclol"` (0x00EE b3) |
| 1 | 426a | `throttle` | `need = "ram.qtpclol"` (0x0029 b2) |
| 2 | 426d | `warm_up` | `need = "ram.wrmego"` (0x00EF b2) |
| 3 | 4270-4274 | `pips` | `ram.ppctr` (0x00B3) `eq` `scalar.pipnum` (0x9AD1, reference 4) |
| 4 | 4276 | `air` | `need = "ram.chkair"` (0x0025 b6) |
| 5 | 4279 | `limiter` | `clear = "ram.hspflg"` (0x00E7 b2) |
| 6 | 427c | `lugging` | `clear = "ram.ldflg"` (0x00E9 b1) |
| 7 | 427f-428a | `closed_throttle` | `when = "ram.apt_b0"` (0x00D0 b0): `ram.ctntmr` (0x0144) `le` `scalar.niold` (0x9048, reference 0xFF; `jgtu`, unsigned) |
| 8 | 428c-4293 | `economy` | `when = "ram.mfa_on"` (0x00EC b0): `scalar.mfasw` (0x8FDD, reference 1) `eq` 0 |
| 9 | 4295-42a0 | `high_load` | `unless = "ram.hltmr_off"` (0x0029 b0): `ram.hltmr` (0x014C, 1/8 s) `le` `scalar.ol_time` (0x9AA0, reference 16 = 2 s; `jgtu`, unsigned) |

- `ram.apt_b0`, `scalar.niold` and `scalar.mfasw` were added for the chain (FACT, listing 427f,
  12508 and 12414). The ROM tests APT's bit 0 at 427f, so the guard names that bit, not APT.
- ANY1's chain (0x7323-0x7386, `ANY1.md` §11.12) has 14 items: WOT (`throttle`), Wrmego, Chkair,
  Hspflg and Fofflg (both `limiter`), Ldflg, two flags with reason `other`, then three load
  windows on one timer. The windows are Re5.7 and Re5.6 (`high_load`) and Re5.5 (`low_load`),
  each guarded by its flag and compared `lt` its own limit (`jc`: the loop opens when the timer
  reaches the limit). After them come Ppctr `ge` Pipnum, Ctntmr (`closed_throttle`) and 0x0154
  (`other`). The ROM's test at 0x7371 compares a scratch register loaded from a table lookup
  just before the chain. A chain item compares stored values, so that test is not declared; it
  cannot fail on seven of ANY1's eight members.
- The builder takes any width the table above does not give from `ignition-switch.md` §1.2.
  Where that plan gives none, label the entry INFERENCE and say so in `src`.

### 4.18 Reserved names (refused in 4a, listed so no one invents others)

- **Sections:**
  - `[machine]` is **built** (`MachineProfile`, applied at load and kept by a reset), each key a
    field with its label and source:
    - `states_per_second` (3-30 MHz crystal at three clocks per state) and `word_direct_a0`
      (`odd_bank` or `ignored`), EEC-V V2d;
    - `lsi_model` (EEC-V V4a): the expander's input model, as eec-run's `--lsi` spells it
      (`loopback`, `echo`, `fixed:AA,BB,CC,DD`); a session `set_lsi` still overrides it;
    - `mmio` (V4a): the 8065's device windows, replacing the default map of build plan D8:
      `v` is an array of `"0xHHHH..0xHHHH kind"` (or `"0xHHHH kind"`), the kind `device`
      (`device=0xNN` for what its reads return, default 0x00), `companion` or `duce_hlos`. Windows
      lie in 0x0400-0x1FFF, do not overlap, at most 32; the companion (0x0F00-0x0F3F) and DUCE /
      HLOS (0x0F40-0x0F7F) windows only at their registers, once each (`bus65::WindowMap`);
    - `pats_state` (V4a): PATS route (b)'s held writes, `v` an array of `"ram.<id>=<value>"`
      (at most 16), each through a `[ram]` entry so each write keeps that entry's label and source:
      a bit entry takes 0 or 1, a byte or word entry a value that fits; an entry below 0x24 (the
      8065's SFRs, whose writes have side effects) is refused (V4d);
    - `[machine.scp]` (RUTH R3): the SCP bus controller in the companion window, a section:
      `controller` (field, `v` = `"ebc"`, the one chip modelled: `scp.rs` holds its registers as
      traced from the strategies' code, r3-ebc-pats.md), `interrupt` (field, 0-39, the 8065
      source its INT line raises; default 17, the external INT pin) and `bit_rate` (field,
      1,000-1,000,000 bits per second; default 41,600). The machine's map must have the companion
      window. Without the section the window stays silent (reads 0x00), as before, and the
      strategy's probe of the chip fails. With it the probe passes and the strategy unmasks the
      interrupt itself. An EEC-IV catalogue entry refuses it. With the section the session can
      put a tester on the bus: `scp_request` (a diagnostic mode and its arguments to a function
      or a node address; the response lists the frames the strategy sent the tester),
      `scp_frames` (the bus as a monitor lists it) and the routine steps `tester`, `scan` and
      `expect scan`; the addresses and modes are the request's, no ledger key names them
      (r3-obd-runs.md);
    - `device_select` (automatics T2): device data words whose channel a select register picks,
      `v` an array (1-8) of `"0xHHHH select 0xHHHH codes 0xNN ..."`: the even data word, the
      select register (both in a `device` window of the machine's map) and each channel's select
      code in order (1-16, each once). A write of the data word goes to the channel whose code
      the register holds then, and to none while it holds no code; a word with no entry keeps the
      odd-byte rule. After the codes, `odd 0xNN ...` lists select codes under which the word's odd
      byte names the channel: a write goes to channel (number of codes) + the odd byte, after the
      listed codes' channels (FTE1's idle air under 0xDF with 2 in the odd byte is channel 8
      after its six codes);
    - `captures` (automatics T3): frequency inputs a device times, `v` an array (1-8) of
      `"0xHHHH periods N count_hz F [bits 16|24] [divider 0xHHHH]"`: at the base the stamp of the last edge, then
      N (1-4) periods between edges, newest first, each in counts of an F Hz clock
      (1000-100000000). Each register is a word at an even address and, with `bits 24` (the
      default), its bits 16-23 in a byte read of the odd address after it. The registers lie in
      a `device` window, apart from each other and from `device_select`. Stamp and periods follow
      from machine time and the frequency the plant sets on the `cap:` pin, so they do not
      depend on how often the plant runs. A period is in whole counts and saturates at the
      register's largest value; the stamp wraps. From a stop the first new edge comes one new
      period after the start (no edge from the start itself). A word read latches bits 16-23
      for the odd byte's read, so the two halves agree. `divider 0xHHHH` (RUTH R5) names the
      word register, a free word of a `device` window, that the module writes with the number
      of input edges one captured period spans (RUTH widens its road-speed measure as the car
      speeds up, register 0x0C14): the device then times every N-th edge, and a write restarts
      the measure, the stamp standing still and the periods reading 0 until every period
      register holds a full period on the new count;
    - `expander` (RUTH R9): the devices behind the 8065's I/O expander besides the external
      converter, `v` an array (1-3) of entries, each kind once. The loopback rule answers LSI A
      and LSI D as before; an entry adds a device's data:
      `"registers 0xNN ..."` (1-16 command codes, each the low 7 bits of an LSO A command, none a
      converter command 0x40-0x5F): a device that keeps a word per code and sub-address (LSO D).
      A write is LSO A = code | 0x80, the sub-address, the word in LSO C:B, then LSO A = code;
      a read is LSO A = code | 0x80 and the sub-address with no word written; LSI C:B carries
      the kept word either way, 0 for one never written. The words are lost with the module's
      power. `"inputs 0xNN"`: the command (the whole LSO A byte) whose answer carries the
      switch inputs in LSI B, each bit a `port_in:0x0017.<bit>` signal the plant drives
      (`[plant.inputs] switches`). `"soak_timer 0xNN rate R unit_s S"`: an engine-off timer
      that answers the command with the time the module was unpowered before this power-up,
      as an 11-bit count of S-second units (1-86400; bit 0 in LSI B bit 7, bits 1-8 in LSI C,
      bits 9-10 in LSI D bits 0-1) beside the rate R (0-127) in LSI B bits 0-6; 0 before the
      first key cycle. The layouts are the ones RUTH's code assembles (`r9-inputs.md` sections
      4 to 6); a strategy whose device differs needs its own entry kind, traced the same way;
    - `power_on_ram` (FTE1 fuel trace): what RAM holds at the first power-up, `v` an array (1-8)
      of `"0xHHHH..0xHHHH 0xNN"`, inclusive ranges in RAM (0x0024-0x1FFF, outside the machine's
      device windows), applied when the strategy is loaded. A battery-backed RAM's content at
      battery connect is undefined; a strategy that initialises a keep-alive table only when its
      checksum fails needs content that does not happen to checksum, which all zero (the default)
      does. Any machine, 8061 or 8065;
    - `lsi_model`, `mmio`, `device_select`, `captures` and `expander` touch only an 8065: on an 8061 they are not
      applied, and a ledger whose catalogue gives the strategy as EEC-IV is refused for them (and
      for `hlos`).
    - `bank_map` is refused here: a dump's bank order is its file's, so it is a member's (§4.2);
  - `[checksum]` (workbench phase 5);
  - `[knock]`.
  - `[engine]` (engine-physics EP1: `engine-physics.md:90,473` put the strategy's engine
    assumptions in an `[engine]` section).
- **Signal keys** (faults): `class`, `expect`.
- **Entry keys** on tables, functions and scalars (workbench phase 4b): `offset` and `equation`,
  for conversions other than raw × scale (XDF equations). 4a reads raw × `scale` only.
- **Capabilities:** `faults`, `checksum`, `knock` (`pats`, `obd` and `hlos` are built since
  EEC-V V4a, §6.1).

The loader refuses each with "`<name>` is reserved". The refusal names the plan that will define
it: EEC-V V4, workbench phase 5, workbench phase 4b, faults, engine-physics EP1 or
engine-physics knock. A port pin outside 0x0900-0x09FF is refused with "per-image I/O windows
need EEC-V V4" (`eec-v.md` X1, K2: the tested EEC-V images use windows at 0x0F00-0x0F7F).

### 4.19 `[dcl]`, `[dcl.commands]`, `[dcl.error_bits]` and `[dcl.pids]` (Form B): the DCL link (dcl part 2)

Added 2026-11-21 (branch `dcl-2`, plan [`dcl.md`](./dcl.md)); extended the same day with the
part-2 research (`research/06-diagnostics/dcl-research/resolved/`). What the session's DCL commands
need to talk to the strategy over its CART the way a tester does, and what the strategy does with
each command, word and bit. The evidence is
`research/06-diagnostics/dcl-research/cart-register-map.md` and the reports under `resolved/`
(`verify.md` overrides the others); each `src` names the image the value was read from.

| Key | Form | Required by `dcl` | X1L | Rule |
|---|---|---|---|---|
| `page` | field, `v` = address | yes | `"0x0900"` | `0x0900`, the CART page (mask option A) of every 8061 image in the corpus and the one the CART model is proven on; the session fits the CART there. `0x0F00` (option D) is the 8065's: since EEC-V V4a the CART answers in its companion window (`bus65.rs`), and `dcl_attach` refuses a page that is not its machine's. 0x1200 (option C) is refused until a strategy and a run need it |
| `uart_baud` | field, integer | no | 2400 | 2400, the UART phase (Echo Module ID, Go CART) of every handshake strategy. Leave it out, or UNKNOWN, for a strategy that starts in CART mode with no UART phase (CZAJL/DZA1, DC/LUX0: `window-scan.md`, research §10); no such strategy has a profile or a run. Reference only: the session's client sends the UART phase at 2400 |
| `cart_baud` | field, integer | yes | 19200 | 2400, 4800, 9600 or 19200: the rate Go CART selects |
| `go_cart_ccr` | field, integer 0-255 | yes | 147 (0x93) | the CCR value Go CART writes: CART mode (bit 3 clear) at `cart_baud` (bits 0-1), with the reset bit (bit 7: HWREF §16-4.2.2 allows bit 3 to change only with a reset) and the interrupt enable (bit 4: the strategies serve the frames from the CART interrupt). Reference only: the session sends the fixed Go CART message and checks the frame rate against `cart_baud`; the CART holds other CCR values once the frames run (0x33 on X1L after the handshake) |
| `row_limit` | field, integer 1-14 | yes | 13 | PIDs per frame row the strategy stores with command 41 |
| `command_table` | field, address | yes | `"0x452D"` | the 17-entry command table (code, handler), 3 bytes each |
| `status_table` | field, address | yes | `"0x4560"` | 16 words: the RAM address of the status byte of frames 0-F |
| `pid_table` | field, address | yes | `"0x459A"` | 3 bytes per PID from PID 1: address low, high, flags (bit 7 word, bits 0-3 shift) |
| `faults` | field, `v` = array of rates | no | `[19200, 9600, 4800, 2400]` | rates at which a code read (command 26) has a run behind it. Reference: the session reads codes at any rate (the handlers read no rate) |
| `koeo` | field, `v` = array of rates | no | `[19200, 9600, 4800, 2400]` | rates at which KOEO over DCL (command 25, engine stopped) has a run behind it; as `faults` |
| `koer` | field, `v` = array of rates | no | `[19200, 9600, 4800, 2400]` | the same for KOER (command 25 with the engine running) |
| `clear` | field, `"cNN"` naming a `[dcl.commands]` entry | no | `"c02"` | the command whose traced meaning is the stored-code clear; a scan tool's Clear is refused without it (scan-tool SC4) |
| `koeo_release` | field, `"restart"` or `"none"` | no | `"restart"` | what the module does once command 25 stops after the self-test started, with the self-test line open: re-initialise (the CART back in UART mode; the test then blocked until a power-on), or keep the link. A requested line holds the request, and the session then reports `held` |
| `sti` | field, `v` = `"hsi"` or `"ad"`, with `pin` 0-7 and `active` (`"low"`/`"high"`), or `channel` 0-12, `result` (address), `request_below` 1-1023 and `open` (counts, at least `request_below`) | no | `{ v = "hsi", pin = 3, active = "low" }` | the self-test input line command 25 stands in for. `dcl_attach` opens it (pin at its inactive level, channel at `open`) unless the user set that input |
| `test_flags`, `engine_flags` | field, address | together | `"0x002A"`, `"0x00E2"` | the self-test flags byte (bit 3 KOER blocked, 4 KOEO blocked, 5 KOER running, 6 KOEO running) and the engine flags byte (bit 7 stopped, bit 2 below the KOER speed), from which `dcl_koeo` tells KOEO, KOER, nothing or blocked before it sends |
| `test_index`, `koeo_steps`, `koer_steps`, `code_output` | field, address | together | `"0x01C7"`, `"0x2576"`, `"0x2588"`, `"0x239E"` | the self-test step byte, the two step tables (words indexed by the step) and the code-output routine: KOER output is taken as whole only once the step's routine is `code_output` |
| `pid_count` | field, integer 1-255 | no | 36 | entries in the PID table; `dcl_pids` refuses a PID past it and `[dcl.pids]` may not name one |
| `error_word` | field, address | no | `"0x0528"` | the error word (status frames 6/7); its bits are `[dcl.error_bits]` |
| `exec_lock_mask` | field, hex string | no | `"0x8C0F"` | error-word bits any of which locks RAM execution (43/45); responses report `exec_locked` |
| `override_gate_bit` | field, integer 0-15 | no | 4 | the error-word bit that turns the command-46 overrides off; responses report `overrides_gated` |
| `exec_address`, `override_table`, `override_targets` | field, address | no | `"0x052A"`, `"0x052E"`, `"0x4580"` | reference: command 45's latched address, command 46's table and the ROM table of the A/D words it overrides |
| `override_arm`, `override_arm_value` | field, address and hex byte | together | (CBAZA `"0x064E"`, `"0xB2"`) | reference: the byte command 46 must find armed |
| `override_silent_blocks` | field, integer 1-255 | no | (CBAZA 15) | reference: silent blocks after which the arm byte is cleared |
| `uart_commands` | field, array of hex bytes | no | `["0x82", "0x80", "0x04"]` | reference: UART-phase messages the strategy accepts |
| `uart05` | field, two addresses | no | (CBAZA `["0x08B9", "0x08BA"]`) | reference: the Keep-Alive Memory pair UART command 05 writes |
| `pause` | field, array of `"power-on"`, `"sti"` | no | `["power-on", "sti"]` | how a link paused by command 80 comes back; `"sti"` needs `sti`, and works only through the self-test a request starts (the session names it only while one would start) |
| `frame1_enable` | field, hex string up to 0xFFF | no | `"0x0FFF"` | reference: the frame-1 word that enables the data slots |
| `koeo_list` | field, address | no | `"0x0382"` | where the self-test list is in RAM |
| `koeo_end` | field, address | with `koeo_list` | `"0x0396"` | the end (exclusive) the strategy's sending loop bounds the list with (X1L `44ad`, ZA0 `5c88`); after `koeo_list`, a whole number of entries |
| `koeo_width` | field, `"byte"` or `"word"` | with `koeo_list` | `"byte"` | |

`[dcl.commands]`: `c<two lowercase hex digits> = { v = "<what it does>", args = "<what the host
sends>", reply = "<kind>", label, src }`, one per command of the table. `reply` is what the data
slots of the block that runs it carry: `status` (status bytes only), `codes`, `pid_values`,
`dmr_bytes`, `mixed` (27), `map` (23/24) or `none` (80, 81); `dcl_command` decodes the reply by it.

`[dcl.error_bits]`: `b<0-15> = { v = "<what sets the bit>", label, src }`; `dcl_*` responses name
the set bits of each block's error word.

`[dcl.pids]`: `p<two hex digits> = { v = "<name>", label, src, unit, scale, offset, scale_label,
signed, bits, note }`. `label` labels the name; `scale_label` the unit and scale. The value is
`sent × scale + offset`, with `sent` the 12-bit value as a two's complement of `signed` bits (8: a
signed byte sent zero-extended; 12: a signed word's low 12 bits) when `signed` is given. `bits`
names the bits of a bitmap PID: `{ b5 = "<name>", … }`, b0-b11.

- `unit` and `scale` come together; a scale needs its `scale_label`; `offset` and `signed` need a
  scale; a bitmap PID (`bits`) has no scale.
- `unit` is a `unit_si` spelling (`mph` added for vehicle speed).
- With `pid_count`, a PID past it is refused.

- Every required key is FACT or INFERENCE; the loader refuses an UNKNOWN one when `dcl` is
  declared, naming it.
- A rate list holds only the four CART rates, each once.
- `koeo_list`, `koeo_end` and `koeo_width` come together or not at all; so do `test_flags` and
  `engine_flags`; `test_index`, `koeo_steps`, `koer_steps` and `code_output`; and `override_arm`
  and `override_arm_value`.
- `sti`: an `"hsi"` line takes `pin` and `active` only, an `"ad"` line `channel`, `result`,
  `request_below` and `open` only; `open` below `request_below` is refused (it would request the
  self-test).
- With `dcl` declared and no `[dcl]` section, the loader refuses `capability.dcl` ("dcl needs
  [dcl] (§4.19)").
- The section may be present without the capability (§6.1: an undeclared capability is absent).
- **Signature.** A ledger whose only capability is `dcl` may leave out `identity.signature`, as a
  stub does (§14.7). The signature serves the related search; the DCL gate reads only the verified
  ledger, and a signature would make the profiled stub a related candidate for other strategies'
  images, changing their definition match.

### 4.20 Lookups with no entry: not a ledger section (decision, 2026-11)

A ledger holds definitions only. There is no section for a calibration lookup the strategy makes
but the ledger does not define, and none will be added: the loader refuses unknown sections
(§2.1), and an entry with no layout would be a guess in the file the UI trusts.

- **The target is an empty list.** The strategy decides every lookup's layout and inputs, so a
  lookup with no entry is work to do, not a state to record: trace it in the listing, run it with
  its gate opened, and write the entry. For GUFB every calibration lookup has an entry
  (`research/05-hardware-io/a9l-definition/`: census rows 137 of 139; the other two are RAM,
  which the lookup record skips).
- **While one is open, its research lives in the strategy's census**, not the ledger: for GUFB
  `research/05-hardware-io/a9l-definition/census.tsv`, one row per lookup target with the call
  site, routine, signs, input, XDF title, gate and `undefined_reason`.
- **What the running emulator knows comes from the lookup record**, which needs no ledger:
  `lookups` gives each address with `definition` unset, its width, signs and last input (curves)
  or column count, rows seen and cursor (tables), and its read count and last time; since
  `copy-details` (2026-11-22) `lookup_details` and `undefined` also give the return addresses
  of the calls that made it. The "copy details" action builds its text from that record plus
  the image's strategy key, calibration id and the code around each call (`src/details.rs`: the
  session's `lookup_details` and `undefined`, the UI's Copy button on each table and curve). Its
  entry template is in this format: the ledger's own entry when there is one, otherwise every
  value the record does not give left as a commented line for the author; it writes nothing to
  the ledger. That action is UI and session code (§6.6, §8), outside this format.

### 4.21 Extends ledgers (2026-11-23)

An extends ledger names a strategy ledger (or an EEC-V group file) as its parent and adds one
image's member entry, or a few. The parent may be named by its key or by one of its
`[identity] aliases` (EEC-V V3c): an old group id a ledger replaced (`eecv-NGIC9`) or an earlier
key of its strategy (P3MA's 8061-walk key). `Registry::strategy` resolves both; an alias must be
a `v3-` key or an `eecv-` id and must not be the ledger's own key. It lives beside its ROM, never in a library folder. The
beside-ROM lookup writes it when the library already knows the image's strategy
(`ledger-beside-rom.md` D4, D5).

```toml
schema = "ledger/1"

[identity]
extends = "v3-2c550ab8f545f046"      # or "eecv-NGIC9" in a group-style file
label   = "FACT"
src     = "the image's identity scheme 3 key equals the parent's (computed by eec-emu)"

[members.a9l-copy]
image              = "A9L-copy.bin"
size               = 32768
sha256             = "…"
calibration        = "74a5214be4686901"
fingerprint        = "ck@786a-resete15f86ff41b9fc5a"
definition_checked = false
label              = "FACT"
src                = "computed from the image by eec-emu"
```

**The file** (`ExtendsFile::parse(text, source)`):
- **Sections.** `[identity]`, `[members.*]`, `[sources]` and `[application.*]` only. Every other
  known section is refused at its line with "an extends ledger takes [<section>] from its parent".
  This covers `[profile]`, `[signals]`, every definition section, `[plant*]`, `[self_test]`,
  `[bench]`, `[readings]`, `[phase]`, `[dcl*]`, `[features]` and `[catalogue]`. A reserved section
  (§4.18) and an unknown one are refused as in a ledger.
- **Identity.** `extends`, plus the Form A keys (`label` and `src` required as in §4.1).
  - `key`, `group`, `strategy`, `name`, `short_name`, `signature` and `reference` are refused
    with "an extends ledger takes its identity from <extends>".
  - `extends` is a strategy key of this build's scheme (another scheme is refused as
    `identity.key` is, §1.5) or an EEC-V group id `eecv-<strategy>`.
- **Members.** At least one. Under a strategy key they take the §4.2 form, so `calibration`,
  `fingerprint` and `definition_checked` are required. Under a group id they take the §14.8
  form, where those three are refused. `image` is relative to the extends file's own folder.
  `definition_differs` (§4.2) is accepted on an extends member and means the same: the parent's
  definition is withheld from that image (§5.2).
- **Sources and `src`.** Every `S-…` token in a `src` names an entry of this file's own
  `[sources]`. The parent is not read when the file is checked.
- **Applications.** An application's `members` may name this file's members only.
- **Read alone.** `StrategyLedger::parse` and `StrategyGroup::parse` refuse an extends file with
  one problem at `identity.extends`. In a library folder (`load_dir`, `scan_dirs`) the problem
  reads "an extends ledger lives beside its ROM". `ledger::extends_of(text)` tells an extends
  file apart without walking it.

**The merge** (`StrategyLedger::with_parent(&child, &parent)`, and
`StrategyGroup::with_parent` for a group-style child):

| What | Merged value |
|---|---|
| Key (or group id), `strategy`, `name`, `short_name`, signature, identity label and `src` | the parent's |
| Definition, every entry, `[profile]` and its capabilities, `[features]`, `[catalogue]` | the parent's |
| Members | the child's, then the parent's. The reference member stays the parent's, so `member_for` (§5.2) finds the child's member first for an image both list |
| `[sources]` | the parent's, then the child's tokens the parent lacks |
| Applications | the parent's, then the child's. One with no `members` is given its own file's members, so neither file's vehicle facts claim the other's images |
| Conflicts | the child members', then the parent's |
| `source`, `origin`, the file (`file()`, the `file` JSON) | the child's |

`tree` stays the parent's parsed file, where the entries are, for copy-details. A member's `image`
stays relative to the folder of the file that lists it: a child member's to the extends file's
folder, a parent member's to the folder of `extends.parent`'s source. The merged ledger's
`extends` is `Some(Extension { key, parent: ParentState::Found(<parent source>), file })`.

**Refused merges**, each naming the child file and the parent's:
- The parent is not the strategy `extends` names.
- The parent is an extends ledger itself: "extends is one level".
- The kinds differ: a strategy key needs a ledger and a group id needs a group file.
- A child member id is also a parent member id. A child member may repeat a parent member's
  `sha256`.
- An application id is in both files.
- A source token is in both files with different texts.

**No overrides.** A child changes nothing the parent defines, so a later fix to the parent reaches
every child.

**Orphan** (`StrategyLedger::orphan(&child)`, `StrategyGroup::orphan`, used when no parent is
found):
- A ledger orphan has the key from `extends`, and its `strategy` and `short_name` are the key's
  first 8 hex digits.
- A group orphan has the group id, with the group's name as `strategy` and `short_name`.
- It holds the child's members (the first is the reference), its sources and its applications.
- It has no signature, definition, entry, features or catalogue, and no capability.
- `extends.parent` is `ParentState::Missing`.

**JSON.** The `ledger` response (§8) gains `"extends": { "key", "parent_source" }` after `origin`,
only for an extends ledger. `parent_source` is `null` for an orphan. Every other ledger's
response keeps its keys.

---

### 4.22 `[scan]` (Form B): what a scan tool may ask on the bus (scan-tool plan SC3, 2026-11-28)

The requests a strategy answers on the machine's bus controller, each with the run behind it,
for the scan tool (`session/scan.rs`). Capability `scan`; the section is checked whether or not
the capability is declared.

| Key | Form | Meaning |
|---|---|---|
| `bus` | plain string | `"scp"`: the `[machine.scp]` bus controller. Refused without `[machine.scp]` |
| `protocol` | labelled string | The framing the reader uses: `"j1979-pwm"` (SAE J1979 on J1850 PWM: functional requests to 0x6A, answers on 0x6B, P2 = 100 ms) |
| `pid_file` | labelled string | The PID file the answers are read with: `emulator/definitions/obd/<pid_file>.toml` (schema `obd-pids`), found beside the ledger or the working folder as the engine files are |
| `modes` | labelled list, 1-15 | The functional modes the strategy answers, each with a run (`src`); a mode in the dispatch with no run is left out |
| `physical` | labelled list, 1-255, optional | The physical modes asked of the module's own node, each with a run |

The node address comes from the answers, not the ledger. Unknown keys are refused. RUTH's
section: `research/06-diagnostics/scan-tool-links.md` §2-§4.

### 4.23 `[codes]`: where the code descriptions come from (scan-tool plan §3.5, 2026-11-28)

Every code the UI shows carries its human description, from data with a source. A description
file is a code family, `emulator/definitions/codes/<family>.toml` (schema `codes`: `[file]` with
`family`, `title`, `format` `"decimal"` or `"obd2"`, `source`; one `[code."<code>"]` a code with
`text`, `label` FACT or INFERENCE, `src`), found beside the ledger or the working folder. Not a
capability: the section is an overlay any ledger may carry.

| Key | Form | Meaning |
|---|---|---|
| `families` | labelled list of family stems | looked up in order: `["ford-obd2", "sae-obd2-generic"]` (Ford's words first, then SAE's). Labelled INFERENCE when the family is another line's words (a European car, another engine's book): each family description then reads as INFERENCE for this strategy, whatever its file says |
| `[codes.text]` | `"<code>" = { v, label, src }` | the strategy's own words, first; `{ label = "UNKNOWN", src }` with no `v` says no family's words apply to this strategy, and the code shows bare |

The code as the strategy writes it (`112`, `P0340`). Families and the per-strategy entries:
`research/06-diagnostics/code-descriptions.md`; `tests/code_descriptions.rs` holds every code
each ledger's table holds to a description or a named gap.

### 4.24 `[connector]`: harness pins with no traced signal (2026-11-29)

A pin of the module's connector that the vehicle's harness uses, where no `[signals]` entry is
traced to it: a sensor return, the reference supply, a bus line, a coil an ignition stage inside
the module drives, or a pin whose resource is not traced yet. It is not a capability: any ledger
may carry it, and the Pinout tab shows each one on the face (a dashed cell, its function and its
label in the tooltip) beside the signals' own `connector` pins (§4.11).

```toml
[connector]
21 = { function = "CKP + (8-PC19), into the ignition stage", label = "INFERENCE", src = "..." }
15 = { function = "SCP bus - (5-PC28) to DLC 10", label = "FACT", src = "..." }
```

| Key | Meaning |
|---|---|
| the key | the pin number, 1-256 |
| `function` | what the pin carries, in the chart's words: one line of 1 to 80 characters |
| `label`, `src` | required; an UNKNOWN pin (a circuit a chart shows with no function) needs its `src` too |
| `note`, `conflict` | optional |

A pin a signal's `connector` holds is refused: a traced signal names the pin itself. On the face a
signal wins over a harness pin, and a harness pin over the face's fixed supply or ground. RUTH
(ATAFF) is the first user: `research/05-hardware-io/ataff-definition/connector-c421.md`.

### 4.25 `[checksum]`: the word a save balances the checksum with (constants-editor.md CE2, 2026-11-30)

The word the calibration editor's save may set so the image's own checksum holds again after
edits (`save_image` with `fix_checksum`, `FixChecksum`). It is traced in the ROM:
- the strategy's checksum routine sums it;
- no code reads it for any other purpose (static references and read heat over real runs).

The session never chooses the word. Without the section, a save that changes the sum warns that the
module's own ROM check will fail on the file. It is not a capability: any ledger may carry it, and
an extends ledger takes its parent's.

```toml
[checksum]
fix   = "0x200A"
label = "FACT"
src   = "research/08-emulator-notes/checksum-fix-words.md (GUFB): ..."
```

| Key | Meaning |
|---|---|
| `fix` | the word: an even ROM address, 0x2000 and up, banked on an 8065 (`"1:0x2004"`) |
| `label` | FACT or INFERENCE. A word not traced is left out (no UNKNOWN placeholder) |
| `src` | required: the trace |
| `note`, `conflict`, `evidence` | optional |

At a save the session also checks that the word is inside a range the image's checksum sums (an
8061's checksum table, an 8065's summing loops), and that the sum after the fix equals the sum at
load. GUFB (A9L) is the first user: `research/08-emulator-notes/checksum-fix-words.md`.

## 5. Identity and matching

### 5.1 Matching an image to a ledger

**The ledger beside the ROM comes first** (2026-11-23, `ledger-beside-rom.md` D4, D13, U5).
`library::locate(rom_path, image, lib) -> Located` (and `locate_probe`, for an image already
walked) reads only, and the session's `load`, eec-bench (through the session), eec-run and the UI
all call it:

1. **Beside the ROM** (only when a path is given): the first of these files that exists is "the
   ledger beside the ROM":
   1. `<stem>.ledger.toml` or `<stem>.group.toml` in the ROM's folder: the image's own file;
   2. `ledger.toml` or `group.toml` in the ROM's folder;
   3. `../ledger.toml` or `../group.toml`, only when the ROM's folder is named `roms`: the
      strategy folder's own file, read with the folder check of a library (§1.1).

   It is used when it loads and **verifies** against the image: a ledger when the image's key
   is its key; a group file when the image's sha256 is a member's, or the image holds the group's
   shared banks (below). An extends file (§4.21) is merged with its parent from `lib`, or is an
   orphan when the parent is not there. A file the library also holds is the library's own
   ledger, not a second copy. A file that does not verify, or does not load, is a **mismatch**:
   the image's own file (1) stops the lookup (`MismatchStop`), because the file names this
   image and the user decides; a shared file (2 or 3) is passed over (`Mismatch`, with what the
   lookup found next).
2. **The library:** the ledger whose key is the image's, else an EEC-V group of which the image
   is a member (tier 1, by sha256), else a group whose shared banks the image holds (tier 2).
   A group's **shared banks** are the banks (by `image::classify`) whose bytes are identical in
   every member image found under the group's folder, computed when the folder is read; a group
   with fewer than two such images has none. In the repository only NGIC9, NGICA and CVAF1 have
   shared banks: CDAN4 and CCAQA mix code and calibration in bank 1, so a new calibration of
   those groups is not found until 8065 code has a key.
3. **Unknown** otherwise.

An 8065 image keeps its walk's key in the lookup: P3MA's ledger is keyed on P3M's walk.

The ledger found gives the profile. The definition side is then as below: a found ledger with a
`definition` is the Verified match, and `Registry::related` over the session's ledgers covers an
image with no ledger or a stub.

`Registry::match_image(bus, map, id) -> LedgerMatch` (the key half of the library step, plus
the related search) is what the UI and the definition helpers below still call. It is the same logic as
`tables::match_definition` today (FACT (code), `tables.rs:602-622`), over ledgers:

1. **Verified:** a ledger whose `identity.key` equals `id.key()`, with the same scheme and id.
2. **None:** the identity verdict is not ok.
3. **Related:** the image's code signature, compared with each ledger signature of the same
   scheme, reaches `RELATED_SIMILARITY` (0.9). The highest similarity wins. A ledger with no
   signature (a stub, §14.7) is skipped, so it is never Related.
4. **None** otherwise.

- **A Verified stub (§14.7).** When the Verified ledger has no `definition`, the session
  computes the definition side as if that ledger were absent: `Registry::related`, the step-3
  search over the other ledgers. So A9L2, verified to its stub, still reads "nearest verified:
  GUFB …". `info.ledger` names the stub.

- **Only a Verified match gives a profile.** A Related ledger is reported (`nearest` = the
  signature name, which is `identity.strategy`) and nothing else. A9L2 stays refused, as
  today.
- **`tables::match_definition(reg, …)`** is a thin wrapper:
  `reg.match_image(...)` mapped to `DefinitionMatch`, over the registry it is given. A Related ledger with no
  `definition` capability is not reported as a related *definition*.
  - Its signature and its text (`describe()`) are unchanged. Tests pin them:
    `tests/identity.rs:917,965,1316`; `tests/session_a9l.rs:363-380`.
- **`definition_for(reg, bus)` and `definition_for_identity(reg, id)`** return the Verified
  ledger's `Definition`.
- **`definitions(reg)`** returns the registry's definitions, in registry order.

### 5.2 Members are evidence, not a match

- A member row says "this image was seen to run this strategy". Matching uses the key only.
- An image of the strategy that no member lists still matches. Its `calibration` simply appears
  in no member.
- The session reports the member the loaded file is as `ledger.member` (§8), chosen in this
  order (`StrategyLedger::member_for`):
  1. the member whose `sha256` equals the file's SHA-256;
  2. else the members whose `calibration` equals the image's: one is the answer; several are
     narrowed to those whose `size` equals the file's, and one left is the answer;
  3. else `null` (no member, or a tie the ledger cannot break).
  FACT: GUFB needs this rule. openeec-a9l and dantob-a9l share calibration `74a5214be4686901`
  (sizes 32768 and 57344), and a3m and a3m1 share `53f9894cb8c250bc` (both 57344; only the
  `sha256` tells them apart).
- **A child's members** (§4.21). An extends ledger's members are its own, then its parent's, so
  rule 1 finds the child's member for an image both list. The child member carries the image's
  own `calibration`, and the parent's definition applies by key, as for every member.
  `definition_checked = false` says no test has seen that image look the tables up.
- **Withholding the definition** (`definition_differs`, F14, EDIS E4). A ledger with a definition
  withholds it from an image when a member marked `definition_differs = true` is that image: by
  its `sha256`, or as `member_for` picks it (`StrategyLedger::withholds_definition`). The sha256
  clause covers an extends ledger written beside a copy: its own member repeats the image's
  sha256 without the mark and is found first by rule 1, while the parent's marked member still
  names the same sha256. Such an image is treated as a stub's image on the definition side: its
  match is the related search, which skips its own key, so it is related to another ledger or
  none. `info.definition` is `null`, `info.capabilities` leaves `definition` out, and `lookups`,
  `definition`, `lookup_details` and `undefined` answer without a definition (`lookup_details`
  and the UI's Copy bundle leave out the ledger's tables and curves: no entry, no `table.<id>` or
  `function.<id>` name, the template pre-filled from the lookup record; its RAM names stay); the
  `ledger` response's `capabilities` keeps the ledger's own list, since it describes the ledger. The other
  capabilities still apply. `definition_checked = false` alone does not withhold.
  `tables::definition_for` and `definition_for_identity` are key-level (no file to pick a member
  by) and do not apply it. The UI decides its definition with the same call (§6.6).

### 5.3 `Definition` from a ledger

| `Definition` field | From |
|---|---|
| `name` | `identity.name` |
| `source` | the ledger's `source` path (`"research/09-calibrations/GUFB/ledger.toml"`) |
| `tables`, `functions` | §4.5, §4.6, in file order |
| `strategies` | `[identity.key]` |
| `references` | `[signature]` |

- `tests/session_a9l.rs:409` compares the `definition` response's `source` with
  `tables::a9l().source`, so the new value passes unchanged.
- The UI stops showing `source` (§10.6).

---

## 6. Capabilities

### 6.1 The list

| Name | Requires (refused, by name, when declared and missing) | Consumers (gate site) | When absent | UI tooltip |
|---|---|---|---|---|
| `definition` | `identity.name`; at least one `[table.*]` or `[function.*]` with `definition` ≠ false; every axis reference resolves | `tables::match_definition`/`definition_for*`; session `info.definition`, `definition`, `lookups`; UI Instruments tables and curves | no definition; the raw "found by lookup" lists still work | none (not a disabled control) |
| `cal` | the reference member has a `catch`; at least one function with `role`, `axes` and `reference`; `x_si`/`y_si` wherever the display unit is not a `unit_si` unit | `defs::DefSet::build` through `Registry::cal_ledgers()` (§9) | "no ledger for `<catch>`" (today's text) | none |
| `labels` | at least one signal with `display` | UI `Labels` (pin names in periph, HSI switches, A/D) | generic names | none |
| `key_cycle` | `[profile] kam` | session `kam()`/`key_cycle`, and `key` with `off` or `acc`; routine `key cycle` (`RoutineHost::key_cycle`) and `key off`/`key acc` (`RoutineHost::set_key`) in every `RoutineHost` (session, UI `Machine`, `BenchHost`); UI toolbar Key cycle and ⌘K, routine key cycle, and the key switch's Off and Acc (toolbar, Run menu, rotary, `[`; site "ui key switch"); `eec-run --prerun` | refused; the key's On and Start need no KAM and stay available | `No key-cycle profile for this strategy` |
| `self_test` | `[self_test] sto` naming a signal on an `lso` or `hso` pin and `sti` naming a signal on an `hsi` pin | session `codes`, `sto_blocks`, STO `harvest`; `RoutineHost::set_sti` and `codes` (all hosts); routine `sti` and `expect codes`; UI codes section, Run KOEO and KOER, STI switch, CHECK ENGINE lamp (`mil`); `eec-run --sto-bit` default and `--a9l-koeo` | refused / empty / switch disabled | `No self-test profile for this strategy` |
| `dashboard` | `[readings]` with every required role of §4.13 (all but `fuel_in_sync`), each passing its kind and unit check | session `a9l_readings`; `RoutineHost::readings` (module-only routine signals); UI Dashboard tab, readouts, engine-panel ECU column, relation lines (§4.10; `Machine::blend_line`, site "ui relation lines") | refused / `None` ("not available") / tab disabled / `--` | `No dashboard profile for this strategy` |
| `bench` | `[bench]` every key of §4.15 but the two optional ones; signals `bp`, `occ`, `fpm` and every `occ_outputs` and `koeo_ad_counts` signal; every `koeo_hsi_low` signal on an `hsi` pin, and `idm` on an `hsi` pin with `koeo_idm_half_period_states`; every `occ_outputs` signal and the `fpm_follows` signal on an `lso`, `bidi`, `dco`, port, `dev` or `reg` pin (the bench reads them through `Pin::output_on`); `fpm` and `fpm_follows` both or neither | session `plant bench`; UI Vehicle: Bench; `eec-run --a9l-koeo` (also needs `self_test`) | refused / segment disabled | `No engine profile for this strategy` (ui-polish §1.1 groups Bench under the engine profile) |
| `engine` | `bench`, `dashboard`; `[plant]`, `[plant.inputs]` and `[plant.ignition]`, every key but the optional ones (`injector_cylinders`, with one entry per injector when present; `maf_zero_flow_counts`; `tar_counts` and `sccs_counts`, each exactly with its signal; `nds_neutral_counts` and `nds_in_gear_counts`, exactly with signal `nds`; `selector`, `edis_from`, `idm_inverted`); signals `pip`, `idm`, `vss`, `bp` on `hsi` pins; the spark signal `output` names (by name or alias) on an `hso` pin; `inj1`… on `hso` pins; `isc` on an `lso`, `hso` or `dco` pin; `evr` on an `lso` or `dco` pin; `am1` and `am2` (both or neither) on `lso`, `bidi` or `port_out` pins; `vcal`, `vpwr`, `maf`, `tp`, `ect`, `act`, `ego1`, `evp` (and `tar`, `sccs`, `ego2`, `nds` when present) on `ad` pins; every `driven_*` signal; functions with roles `maf.curve`, `thermistor.curve` and `injectors.dead_time`, each with at least two `reference` pairs whose X falls strictly (the plant inverts the curves by scanning them that way); `[plant.ignition] pips_per_cycle` naming a byte scalar with an address, and `selector` (optional) likewise with `edis_from`, when either is present | session `plant engine` (the gate). The `engine` command and `ignition_status` keep today's "the plant is not the engine" check first (`session.rs:1286-1287`; pinned by `src/session.rs:2123`), and then read the profile through the engine's own `cfg.ledger`. `EngineSim::for_ledger`; UI Vehicle: Engine, Start, and routine Run when `needs_engine()` | refused / disabled | `No engine profile for this strategy` |
| `phase` | `[phase]` with every required role of §4.17 (the optional `clflg`, and `egosss` with `egocl1`, when present) and its `chain`, each target of the right kind | `PhaseProfile::from_ledger`, and through it session `phase`, `RoutineHost::phase` (routine `expect phase`, `wait until phase`, `expect phases` and the phase signals, every host) and the UI phase strip (Vehicle tab, dashboard, status bar; site "ui phase strip") | estimated, not disabled: the phase comes from the engine plant or the module's power alone (`source` `plant` or `power`, `estimated:true`) | `Estimated` on the strip |
| `pats` | `[profile.pats]` (§4.12): a `route`; `immobilised` for `state`, `switch` and `module`; `switch` and `off` for `switch`; `query`, `ok` and `[machine.scp]` for `module`; `[machine] pats_state` exactly for `state` | V4d: the route, the PATS lamp and the key's transponder input | no route applied | `No immobiliser profile for this strategy` |
| `obd` | `[self_test] code_table` and `stored_codes` (with `stored_layout`, `code_format`; §4.14) | V4f: session `stored_codes` (eec-bench too) and the Codes section's Stored row; the CHECK ENGINE lamp where `mil` names one (RUTH R8); not the self-test profile: an EEC-V strategy declares it without one | no Stored row, `stored_codes` refused | `No stored-code table for this strategy` |
| `hlos` | the DUCE and HLOS window in the machine's map (the default map has it; an `mmio` map must keep it) | V4e: the HLOS lamps (Vehicle header and Dashboard) and the "HLOS writes stopped" fault (session `stop_hlos_writes`, routine `fault hlos-writes on|off`, eec-bench, the Vehicle switch). The plant's limp-home idle and pulse width are the DUCE's own and need no capability | no HLOS lamp, no fault | `No limp-home profile for this strategy` |
| `scan` | `[scan]` (§4.22) and `[machine.scp]` | scan-tool SC3: the scan tool's live data on the bus (session `scan_links`, `scan_start`, `scan_live`), decoded with the PID file | the SCP link's live data refused | `No scan profile for this strategy` |
| `dcl` | `[dcl]` with every required key of §4.19, each FACT or INFERENCE; `go_cart_ccr` selecting CART mode at `cart_baud` with the reset and interrupt bits | session `dcl_attach`, `dcl_detach`, `dcl_handshake`, `dcl_send`, `dcl_command`, `dcl_baud`, `dcl_pids`, `dcl_faults`, `dcl_koeo`, `dcl_frames` ([`dcl.md`](./dcl.md) §5) | refused | `No DCL profile for this strategy` |

Notes:
- `engine` requires `bench` and `dashboard`.
  - `EngineSim` always runs the bench models (FACT (code): `EngineSim.bench` is
    `A9lBench::new()`, `engine.rs:796`).
  - The engine status reports the commanded spark from the `spark_adv` reading
    (`session.rs:1355-1356`).
  - Declaring `engine` without them is refused, naming the missing capability.
- **`self_test` does not require the code table.** FACT (code): decoding STO needs only the STO
  bit (`sto::pulses`, `sto::decode`), and nothing reads 0x7143 today. The code table, stored
  codes and VIP are optional keys for the faults plan and EEC-V D1.
- **Capabilities with no "disabled" state.** `definition`, `cal`, `labels` and `phase` are not
  profile-gated controls. They are left out of the no-ledger proof (§12, P6), as are the planned
  faults (raw targets only) and knock (`--`) behaviours.
- **Unknown strategy.** When the identity verdict is not ok, every gated control is disabled
  with `Unknown strategy`. That tooltip takes precedence over the capability tooltips.
- An undeclared capability is absent even when its sections are present. This lets phase 4b
  fill a profile in steps without enabling controls early.

### 6.2 Rust shape

```rust
pub enum Capability { Definition, Cal, Labels, KeyCycle, SelfTest, Dashboard, Bench, Engine, Phase, Dcl }
impl Capability { pub fn name(self) -> &'static str /* "key_cycle", … */; pub const ALL: [Capability; 10]; }

pub struct Profile {
    pub capabilities: Vec<Capability>,          // file order
    pub key_cycle: Option<KeyCycleProfile>,     // Some iff KeyCycle declared (and so on)
    pub self_test: Option<SelfTestProfile>,
    pub dashboard: Option<DashboardProfile>,
    pub bench: Option<BenchProfile>,
    pub engine: Option<EngineProfile>,
    pub phase: Option<PhaseMap>,
    pub labels: Option<PinNames>,
    pub dcl: Option<DclProfile>,                // dcl part 2 (§4.19)
}
impl Profile { pub fn has(&self, c: Capability) -> bool; }
```

- **Consumers reach strategy data only through these `Option`s,** never through the raw tree.
  The builder chooses the names inside each `*Profile`. The rule that is fixed: a profile struct
  holds exactly the fields its capability requires (§6.1), plus the optional keys of the same
  section.
- **One table of consumers in `ledger.rs`:**
  `pub const CONSUMERS: &[(Capability, &[&str])]`, mapping each capability to the names of its
  gate sites in §6.1.
  - It is documentation that the test P5 (§12) iterates.
  - Each gate site's code carries a comment naming its row.
  - Step 2: one name per gate site (the UI rows are split: `ui Codes`, `ui Run KOEO`, `ui Run
    KOER`, `ui STI switch`, `ui CHECK ENGINE lamp`, `ui Dashboard`, `ui Vehicle: Engine`, `ui
    Start`, `ui routine Run`, `ui routine key cycle`). Each site's comment is written `Gate: CONSUMERS[<capability>]
    "<site>"`, and `consumers_match_the_gate_sites` (`tests/ledger_format.rs`) requires the set of
    those comments in production code to equal the table.
  - Step 2: the table also lists the sites that read a profile and fall back to a generic value
    without it: `session set_pip_rpm default` and `ui PIP pulses per revolution` (engine; 4 PIPs
    per revolution without one, tested by `set_pip_rpm_defaults_to_the_engine_profile`), `ui
    tachometer red zone` (engine: the strategy's rev limit from `scalar.rev_half_period`, else
    `scalar.rev_cut_period`, at the profile's PIPs per revolution, else `scalar.rev_cut_rpm` in rpm
    (RUTH R8); 6000 rpm without one; the dial's scale reaches 500 rpm past it) and `ui
    bench plant` (the KOEO presets, the bench model and its BP wave).
  - Step 2: `every_profile_read_is_a_listed_consumer` (`tests/ledger_format.rs`) checks the other
    direction. Every production line that reads a profile `Option`, a `LedgerRef` accessor, or
    asks for a capability's gate (`Capability::…`, a UI `Control::…`) must sit in a function
    whose gate comment names that capability. The exceptions are listed in the test by file,
    function and capability, with the reason: code inside an `EngineSim` (it exists only through
    `EngineSim::for_ledger`), the GUFB test wrapper `a9l_koeo_inputs`, the session's `sto_line`
    helper, `info`'s capability report, and the dashboard snapshot's own `engine` field.

### 6.3 Session gates

`Image` keeps `ledger: Option<&'static StrategyLedger>`, set only for a Verified match. It
replaces `Image::a9l` (`session.rs:783-791`).

- `fn need(&self, c: Capability, what: &str, hint: &str) -> Result<&'static Profile, String>`.
- Every gate in §6.1 goes through it.

### 6.4 Refusal text (session, CLI): one template

The text is built from ledger data. It must contain "A9L" on the synthetic 0xFF image and
"not GUFB" on LA3 and A9L2, which unchanged tests check (`src/session.rs:2117-2125`;
`tests/session_a9l.rs:290,320,323`).

```
{what} needs {a noun} profile, and this image's strategy is not {list} ({describe}){hint}
{what} needs {a noun} profile, and no strategy has one ({describe}){hint}          (list empty)
```

- `{list}` names every ledger in the session's registry that declares the capability. Each is
  written `{identity.strategy} ({identity.short_name})`, in registry order, joined with ", ",
  with " or " before the last. With the repository's ledgers it is `GUFB (A9L)`. A plain session
  has no ledgers, so its refusals take the list-empty form: that is the default.
- `{a noun}`:
  - `an engine` for `plant engine`;
  - `a bench` for `plant bench`;
  - `a dashboard` for `a9l_readings`;
  - `a key-cycle` for `key_cycle`;
  - `a self-test` for `codes`;
  - `a DCL` for the `dcl_*` commands (dcl part 2).
- `{describe}` is `DefinitionMatch::describe()`, as today.
- `{hint}`:
  - plant commands: `; use set_ad, set_hsi, set_pip_rpm and set_hsi_wave instead`;
  - `key_cycle`: `; use reset`;
  - others: empty.
- Example (LA3, `plant engine`):
  `plant engine needs an engine profile, and this image's strategy is not GUFB (A9L) (no verified definition); use set_ad, set_hsi, set_pip_rpm and set_hsi_wave instead`.

### 6.5 Session `info`

- **`a9l_features`** (key kept, test-pinned) is `true` exactly when the image has a Verified
  ledger declaring all of `key_cycle`, `self_test`, `dashboard`, `bench` and `engine`.
- **New keys:**
  - `ledger`: the Verified ledger's key, or `null`;
  - `capabilities`: names in `Capability::ALL` order; empty when there is no Verified ledger.
  - `ledger_source` (2026-11-23, §5.1): the file that decided where the ledger came from: the
    file beside the image (also when it did not match), or the library ledger's source; `null`
    when nothing was found.
  - `ledger_state`: `"beside"`, `"library"`, `"mismatch"`, `"orphan"` (an extends file beside the
    image whose parent is not in the session's ledgers) or `"none"`. For an EEC-V group both keys
    are set and `ledger` stays `null`.

### 6.6 UI gates

- `ui/src/gates.rs` (new) holds a pure function:

  ```rust
  pub enum Control { VehicleBench, VehicleEngine, Start, RoutineRunEngine, Dashboard, KeyCycle, Codes, RunKoeo, RunKoer, StiSwitch, KeySwitch }
  pub fn gate(c: Control, verdict_ok: bool, matched: bool, profile: Option<&Profile>) -> Result<(), &'static str>
  ```

  It returns the tooltip on refusal. A matched profile that lacks the capability gives that
  capability's tooltip from §6.1, even when the identity walk failed (P3MA, a stub matched by its
  key), and so does a matched strategy with no profile (`matched`: an EEC-V group, whose 8065
  code the identity walk cannot follow); otherwise a failed walk gives `Unknown strategy`, and no
  profile the capability's tooltip (`gates::lacks`, 2026-11-23; before, `Unknown strategy` came
  first).
- **Every control in the list renders disabled with that tooltip.** Each one stays visible: the
  Vehicle selector is shown always, with Bench and Engine disabled.
- Step 2: every render site asks `Machine::gate(c)` (the verified ledger and the identity
  verdict); `Machine::routine_gate` gates Run by the routine's steps (`RoutineRunEngine` for one
  that drives the engine, `RunKoeo`/`RunKoer` for STI and `expect codes` steps without/with the
  engine, `KeyCycle` for `key cycle`, `key off` and `key acc`). `KeySwitch` (ignition-switch) gates the key's Off and Acc on the same capability; its Start reuses `Start`. The Dashboard tab is disabled without a dashboard profile
  and carries the tooltip. FACT (source): gpui-component 0.8.1's `Tab` implements
  `StatefulInteractiveElement` (`tab/tab.rs`), and gpui-base's `Tab` gates only `on_click` on
  `disabled` (`tabs.rs:173-175`). INFERENCE: a disabled tab still shows the tooltip on hover;
  not yet seen on screen. ⌘K does nothing while Key cycle is disabled or no ROM is
  loaded (`Machine::can_key_cycle`): no banner, no cancelled routine. Without a self-test
  profile the Trouble codes section stays, its MIL and code fields show `--`, and its header
  carries the tooltip. Without a self-test
  profile the STI switch is disabled and a routine's `sti` step does nothing, but a grounded STI
  set in `Inputs` still pulls HSI3 low: the unchanged UI test
  `inputs_survive_reset_and_pip_follows_rpm` grounds it on a generic image.
- **Scan tool** (scan-tool SC5, 2026-11-28): `gates::scan_gate(op, offer, connected, powered)`
  gives each scan-tool control its reason: no scan link, not connected, the ECU unpowered, or
  the link's own refusal (`ScanRefusal`: flash codes only, no PIDs, no scan profile, a mode not
  traced, no pending codes, no freeze frame, no clear command, no self-test). The Scan tool tab
  is disabled without a link; the Flash codes tab without a self-test profile.
- **No UI string names a strategy.** These come from the ledger:
  - the toolbar's identity text uses `short_name` only where it is the strategy's name;
  - the ignition reason shows the scalar `name`s (`Hphidres`, `PIPsC`) and values;
  - the engine panel's column header becomes `ECU` (ui-polish §3.1).
- These texts are deleted:
  - "simulate an A9L Mustang …";
  - "models the A9L …";
  - "this strategy has neither yet …";
  - "The STO output is not known …";
  - "(raw bit, polarity unknown)";
  - the KOEO how-to prose;
  - the PIP note's prose;
  - the `Definition: {name} ({source})` line, and its fallback "No built-in definition matches
    …". The ✓ and ✗ badges carry its meaning as tooltips (`Read with defined size`,
    `Read with {n} columns`).

  None of these is replaced by other prose. ui-polish §1 is the rule; 4a removes only the
  strings tied to the gates it moves, and §10.6 lists them.

- **Opening a ROM (2026-11-23, `ledger-beside-rom.md` U6).** `Machine::load` finds the strategy
  with `library::locate` (§5.1), through the library folders and then the user index
  (`IndexLibrary`, §1.6). The app gives the machine the index (`Machine::set_index`); with it an
  open also writes:
  - nothing when a ledger is beside the ROM, or when the image's own `S.ledger.toml` does not
    match it (the user decides);
  - otherwise `library::ledger_to_write`: an extends ledger (§4.21) of the strategy the library
    or the index holds, else a base ledger (§14.12), as `S.ledger.toml` beside the ROM. A shared
    `ledger.toml` of another strategy is passed over: the written file is used, and the open keeps
    the mismatch mark (the next open reads the written file);
  - a folder that cannot be written keeps the ledger in memory (`library::in_memory`, origin
    `memory`) and gives one Info toast per folder, "Ledger kept for this session", the folder on
    stderr;
  - nothing for an image whose ledger is refused (it does not load, or a base ledger of an image
    whose identity verdict is not ok): the ROM runs with what the lookup found.

  What was read or written beside a ROM is recorded in the index. A machine with no index (every
  unit test) only reads. Nothing here fails a load.
- **The identity card.** A click on the ROM chip opens a popover. `gates::identity_rows` builds
  its rows: Strategy (`short_name`, then the strategy in brackets when it differs), Vehicle (the
  summary of the application covering the image's member, else the strategy's first, cut at its
  first `;`; `--` when it holds UNKNOWN), Ledger ("Beside ROM", "Library", "Written", "This
  session", "Does not match", "Parent not found"; the file in the tooltip), Library (the folder
  count; the paths in the tooltip), then Definition, Dashboard, Self-test, Key cycle, Engine and
  DCL: a tick when declared, else `--` with the capability's tooltip (`gates::lacks`). The rows
  are text, never controls. For an image its ledger withholds the definition from (§5.2), the
  Definition row is `--` with "No definition for this ROM" (`gates::NO_DEFINITION_FOR_ROM`), and
  the Instruments window reads its tables raw, as for a stub. The chip carries a mark only when the file beside the ROM does not
  match it ("Ledger does not match this ROM") or extends a strategy the app does not hold
  ("Parent ledger not found").

---

## 7. Core API

### 7.1 New and moved modules

- **`src/toml.rs`.** The `defs.rs` layer 1, moved verbatim: `Value`, `Table`, `Entry`,
  `ParseError`, `parse_toml`.
  - `defs.rs` adds `pub use crate::toml::{…}`, so `defs::parse_toml` and the other paths still
    work.
  - The module uses only `std` (a `build.rs` once included it; it is deleted, §1.4).
- **`src/ledger.rs`.** It holds:
  - the walker;
  - `StrategyLedger`, `Registry`, `LedgerMatch`, `Capability`, `Profile`, `Addr` and `Pin`;
  - the profile structs;
  - `CONSUMERS`;
  - `read_ram(&RamEntry, &Cpu) -> f64` and the readings evaluation.
  - It reuses `defs::{Label, unit_si, Refusal, Problem}`. Refusals use layer `"ledger"`, and
    `Problem.field` is the entry path (`table.spark_base.scale`, `profile.kam`,
    `capability.engine`).
- **One `Width`.** `tables::Width` stays the enum, and `defs::Width` becomes
  `pub use crate::tables::Width`. `tests/defs_files.rs` uses `Width::Byte`/`Word` through
  `defs`, and the variants are the same.
- **`src/library.rs`** (2026-11-23): where ledgers are found at run time (the repository
  folder, `EEC_LEDGERS_DIR`, the app folder) and the needles of the no-embedded test.
- `src/signatures/` is deleted after the `git mv`.

### 7.2 `StrategyLedger`

```rust
pub struct StrategyLedger {
    pub source: String, pub origin: Origin,     // library, beside, written, memory
    pub key: StrategyKey, pub strategy: String, pub name: Option<String>, pub short_name: String,
    pub signature: Option<CodeSignature>,         // None only with no capability (§14.7)
    pub members: Vec<Member>, pub reference: usize,
    pub identity: Meta, pub sources: Vec<(String, String)>,
    pub definition: Option<Definition>,           // Some iff `definition` declared
    pub axes: Vec<AxisEntry>, pub tables: Vec<TableEntry>,
    pub functions: Vec<FunctionEntry>,            // all, incl. definition = false, with role/axes/reference
    pub scalars: Vec<ScalarEntry>, pub flags: Vec<FlagEntry>, pub ram: Vec<RamEntry>,
    pub relations: Vec<Relation>, pub signals: Vec<Signal>,
    pub profile: Profile,
    pub conflicts: Vec<(String, String)>,         // (entry path, text), file order
    pub description: Description,                 // vehicles, features, catalogue (§14)
    pub tree: toml::Table,                        // the parsed file of the entries (the parent's for an extends ledger)
    pub extends: Option<Extension>,               // Some for an extends ledger (§4.21): key, parent state, its own file
}

pub struct Registry {
    pub ledgers: Vec<StrategyLedger>,
    pub groups: Vec<StrategyGroup>,               // EEC-V group files (§14.8); never matched
    /* private: the cal: curve cache */
}
```

- It is `Clone` and `Debug`. Holders keep `&'static StrategyLedger`.
- `EngineConfig` gains a field `ledger: LedgerRef`.
  - Step 2: `LedgerRef::new(&'static StrategyLedger) -> Option<LedgerRef>` is `None` unless
    the ledger declares `engine`, so `LedgerRef::engine()`, `bench()` and `dashboard()` always
    have their profile; `EngineSim::for_ledger` returns `Option<EngineSim>`.
  - `LedgerRef(&'static StrategyLedger)` is `Copy`. Its `Debug` prints
    `LedgerRef(v3-2c550ab8f545f046)`, so `EngineConfig`'s `Debug` stays short and comparable
    (§12, G4).
  - There is no default ledger: `EngineConfig::for_ledger(l)` and `EngineSim::for_ledger(l)` take
    one.

### 7.3 Generated compatibility items (deleted)

The items once generated from the GUFB ledger (`tables::GUFB`, `defs::A9L_LEDGER`, the plant
curves, pins, KAM range and bench values) and the wrappers over a built-in GUFB
(`tables::a9l`, `EngineSim::a9l`, `EngineConfig::default`, `A9lBench::new`,
`A9lReadings::read`, `a9l_koeo_inputs` and the curve helpers) are deleted with the built-in
ledger (§1.2). Tests read the ledger at run time; production code calls the profile-taking
forms (`EngineSim::for_ledger`, `A9lReadings::read_with`, `A9lBench::from_profile`, the
`EngineProfile` curve helpers). Names that say A9L (`A9lReadings`, `A9lBench`, the
`a9l_readings` command) stay.

---

## 8. JSON over the session interface

- **New command `ledger`** (bench CLI `ledger`). It is not state-changing. Response:

  ```json
  {
    "key": "v3-2c550ab8f545f046",
    "strategy": "GUFB",
    "short_name": "A9L",
    "source": "/…/research/09-calibrations/GUFB/ledger.toml",
    "origin": "library",
    "match": { …match_value as in info.definition_match… },
    "member": "openeec-a9l",
    "capabilities": ["definition", "cal", "labels", "key_cycle", "self_test", "dashboard", "bench", "engine", "phase"],
    "conflicts": [["signal.am1", "…"], …],
    "file": { …the TOML tree… }
  }
  ```

  - With no Verified ledger, every field is `null` except `match`, and `capabilities` is `[]`.
  - With a Related ledger, `key` is still `null`, and `related` gives that ledger's key.
  - ledger-ext (§14.7): when the Verified ledger has no `definition` (a stub), `match` and
    `related` describe the related search over the other ledgers, so `key` and `related` can both
    be set (A9L2 with the research ledgers loaded: its stub's key, and GUFB's).
  - Step 2: `related` is always present (after `match`; `null` unless a related ledger), so the
    keys are the same in every response.
  - An extends ledger (§4.21) adds `"extends": { "key", "parent_source" }` after `origin`.
    `parent_source` is `null` for an orphan, and `file` is the extends file itself. No other
    ledger has the key.
- **Tree mapping** (lossless, file order):

  | TOML | JSON |
  |---|---|
  | Table and inline table | `Value::Map` |
  | Array | `List` |
  | Str | `Str` |
  | Int | `Int` |
  | Float | `Num` |
  | Bool | `Bool` |

  - Addresses and `"a/b"` scales stay strings, exactly as written.
  - The tree is the file, not the interpreted ledger. The typed views are `definition` (as
    today) and the profile-backed commands.
- **`info`** gains `ledger` and `capabilities` (§6.5).
- **`strategies`** and **`strategy {key}`** (ledger-ext): the registry's strategies with their
  vehicles and features, for the strategy browser (§14.9).
- **`ledgers {dir}`** responds with `{ "ledgers": [{ "key", "strategy", "source", "origin" }, …] }`
  or the refusal list. ledger-ext: it also gives `"groups": [{ "group", "strategy", "source" }, …]`,
  the EEC-V group files (§14.8), `[]` when there are none.
- **Writing a ledger from JSON** (`define`, `export definition`) is phases 4b and 6. 4a defines
  the mapping so those phases write the same tree. A canonical TOML writer is not part of 4a.

---

## 9. `cal:` resolution through the ledger

- **`defs::Ledger` and `LedgerCurve` stay as they are** (`Copy`, `&'static` fields). They are the
  per-catch view, and `DefSet::build(id, &[&Ledger])` keeps its signature.
- **`Registry::cal_ledgers(&'static self) -> Vec<Ledger>`.** There is one view per ledger that
  declares `cal`. Its fields:

  | `Ledger` / `LedgerCurve` field | From |
  |---|---|
  | `catch` | the reference member's `catch` |
  | `strategy` | `identity.strategy` |
  | `curves` | every function with `role`, in file order |
  | `addr` | `addr` |
  | `role`, `axes` | `role`, `axes` |
  | `name` | `name` |
  | `width` | `width` |
  | `y_signed` | `y_signed` |
  | `raw` | `reference` |
  | `x_scale`, `y_scale` | the evaluated scales |
  | `x_unit`, `y_unit` | `x_si`/`y_si` when present, else `x_unit`/`y_unit` |

  The `&'static` slices point into the leaked registry.
- **Catch codes of other members** (A9M, A3M, …) are not resolved in 4a: the ledger holds only
  the reference image's bytes. `cal:A9M` is refused with "no ledger for A9M", as today. A later
  phase may add per-member reference data.
- **Build strategy check (new).** `strategy = "GUFB/A9L"`:
  - the last segment picks the view by catch, as today (`defs.rs:1976-1981`);
  - the first segment must equal that view's `strategy`. Otherwise the build is refused on field
    `strategy` with "the ledger for A9L is strategy GUFB, not GUFX".
  - A `strategy` with no `/` names only the catch, and is not checked against a strategy.
- **GUFB's `cal:` view** is `Registry::cal_ledgers()` of a registry holding the GUFB ledger
  (the generated `defs::A9L_LEDGER` is deleted, §7.3).
- **Bank form (EEC-V T1):** `cal:<catch>@8:0x2155`. `Origin::Cal.addr` becomes `Addr` then; not
  in 4a.

---

## 10. Migration of every hard-coded A9L item

Key to the classes in the tables below:
- **Ledger** = moves to the named ledger key.
- **Stays (M)** = mechanism.
- **Stays (EHV)** = engine, hardware, vehicle or environment, which engine-physics EP1 moves to
  `definitions/`.
- **Stays (PM)** = fitted plant model.
- **Gate** = replaced by a capability gate.

The survey's references are `file:line` at `ecfc395`. Since 2026-11-23 nothing in this section
is compiled in: the wrappers and generated items it names are deleted (§1.4, §7.3).

### 10.1 Order of work

0. **Fix the `used_when` strings, then freeze the goldens.**
   - Fix the three `used_when` strings that carry provenance or a known gap. Edit them in
     `tables.rs`, in their own commit:
     - 0x91CB: `"Throttle opening faster than Aetar (Tar 20)."`
     - 0x96C0: `"Subtracted when stationary or above 510 RPM per MPH."`
     - 0x9366: `"Idle logic, running: multiplies the desired idle air."`

     The removed words go into those entries' `src`.
   - Then, from that commit, write the golden files G2-G4 (§12.1).
1. Move `toml.rs`, merge `Width`, write `ledger.rs` (walker and refusals) and its unit tests.
2. Write `research/09-calibrations/GUFB/ledger.toml` and `git mv` the signature.
3. Add `build.rs` and the generated items. Delete the hand-written constants they replace.
   - 4a is built in two steps. Step 1 generates every §7.3 item but switches only
     `defs::A9L_LEDGER` to the generated static (the Rust stub is deleted). The other
     hand-written constants stay until step 2, so step 1's equivalence tests
     (`tests/ledger_gufb.rs`) compare the ledger with Rust that was not generated from it.
     Step 2 re-exports the generated items over the old paths and deletes the hand-written
     ones.
   - The old stub is frozen as a test-only copy in `tests/ledger_gufb.rs` (`old_stub`), so the
     `cal:` curves stay compared with it after the stub is deleted.
4. Rewire the consumers, one capability at a time: definition, cal, labels, key_cycle,
   self_test, dashboard, bench, engine.
5. Change the UI gates and text.
6. Add the proof tests (§12), spot-check each by mutation, and run the full suite and clippy.

### 10.2 `src/tables.rs`

| Item | Destination |
|---|---|
| `GUFB` (637) | ledger `identity.key`; the generated const |
| `gufb_signature()` (640) | `identity.signature` file; the wrapper reads `BUILTIN[0].signature` |
| `RELATED_SIMILARITY` (557) | Stays (M): a threshold for every ledger |
| `builtin()`, `definition_for`, `definition_for_identity`, `match_definition` (539-622) | wrappers over `Registry::builtin()` (§5.1) |
| `a9l()` (645-733): name, source, 12 axes, 13 tables, 11 functions | ledger `identity.name`, `[axis.*]`, `[table.*]`, `[function.*]`; `source` = the ledger path; `a9l()` = the built-in GUFB definition |
| `Group` names, `Axis`, `TableDef`, `FuncDef`, `read_cells`, `read_function`, `interpolate`, `confirmed`, `find_hooks`, `TableCursor` | Stays (M) |
| `Width` (405) | Stays (M), now the only `Width` |
| hook comments naming A9L bytes (30-108, 216) | Stays (doc) |

### 10.3 `src/defs.rs`

| Item | Destination |
|---|---|
| Layer 1 parser (36-465) | `src/toml.rs`, re-exported |
| `Width` (1726) | `pub use tables::Width` |
| `Axes`, `LedgerCurve`, `Ledger` (1731-1799) | Stays (M), as the per-catch `cal` view |
| `A9L_LEDGER`, `A9L_CURVES` (1805-1881) | generated from the functions with roles (§7.3); hand-written data deleted |
| the curve that only the stub had: BP 0x8C78 | ledger `function.bp_transfer` (`definition = false` in 4a; in the definition since 2026-11) |
| `Fuel::default()` stoich 14.64 (1645-1649) | Stays (EHV): the environment's real fuel. The strategy's belief is `scalar.stoich`. |
| `DefSet::build` strategy split (1976-1981) | adds the strategy-name check (§9) |
| `definitions/builds/a9l-stock.toml`, `hardware/mustang-50-sefi-maf-1989.toml` `cal:A9L@…` | unchanged files; they resolve through the generated `A9L_LEDGER` in tests and `cal_ledgers()` in production |

### 10.4 `src/engine.rs`

| Item | Destination |
|---|---|
| `IoMap::a9l()` (149-152) | `IoMap::from_profile(&EngineProfile)`: `pip`/`idm`/`spout` signals, `inj1`…, `[plant] injector_banks`. `a9l()` wraps the built-in one. |
| `pub mod pins` (166-198) | generated (§7.3); production reads signals |
| `THERMISTOR`, `MAF_CURVE`, `INJ_OFFSET` (202-270) | the functions' `reference`; constants generated |
| `thermistor_counts`, `maf_counts`, `injector_dead_time`, `ego_counts` (239-292) | Stays (M): the inversion code moves onto `EngineProfile` with the curve data from the ledger. The `/20` becomes `maf_vcal_ratio / vcal_counts`. The 43-unit floor is the curve's last Y. The 117-count fallback is `[plant.inputs] maf_zero_flow_counts`, 117 without the key (EDIS E4 S6, F13). The 977 count fallback and the EGO stage line `1367 − 1137·V` stay (PM/EHV: the sensor's full-scale output and the stage model). |
| `a9l_cal::{HPHIDRES, PIPSC}` (314-317) | `scalar.hphidres`, `scalar.pipsc`; consts generated |
| `read_calibration` rule (908-924) | Stays (M), reading the `[plant.ignition]` scalars; EDIS when the selector byte is at least `edis_from`, or with no selector from `output` (EDIS E4 S2) |
| `IgnitionSource` field and JSON names `hphidres`, `pipsc`, `pipsc_ignored` | `pipsc` and `pipsc_ignored` stay (test-pinned keys). The field `hphidres` is `selector` (EDIS E4 S2); the JSON gains `selector` (absent with no selector) and keeps `hphidres`, with the same value, when the selector scalar is `hphidres` |
| `EngineConfig::default()` (479-522): `io` | ledger `[plant]` and signals |
| `EngineConfig::default()`: `maf_kgh_per_unit` 0.3168 | `function.maf.y_scale` |
| `EngineConfig::default()`: `ego_inverted` | `[plant.inputs] ego_inverted` |
| `EngineConfig::default()`: `geometry` (`v8_a9l`), `tfi`, `crank_rpm` (gone: the engine file's starter, engine-physics §6.1), `ve`, `manifold_l`, `heat_capacity`, thermostat, `vss_mph_per_hz`, `baro_kpa`, `vbat_*`, `tp_closed`/`tp_wot`, `inertia`, gears and vehicle | Stays (EHV): EP1 moves `EngineConfig` to `definitions/` |
| `EngineConfig::default()`: injector slopes, breakpoint, `stoich` | Stays (EHV): the plant's injector and fuel. The strategy's own values are evidence (ALOSL/AHISL 0x901C/0x901E; `scalar.stoich`) for EP1. |
| `EngineConfig::default()`: `max_rpm` 6400, `air_injection` and the other INFERENCE model constants | Stays (PM) |
| `EngineSim.bench` (718, 796) | `A9lBench::from_profile(bench profile)` |
| `EngineSim::a9l()` (818) | wrapper (§7.3) |
| `attach`: BP wave always (845-869) | the `[bench] bp` signal and `bp_half_period_states` |
| `select_ignition` (874-904): fuel side keeps the profile's injectors | Stays (M), with injectors from the profile |
| ISC/EVR LSO bits (1081-1082) | signals `isc`, `evr`. `isc` is a `Pin` (EDIS E4 S6): an LSO bit is read as today; an HSO channel's duty is read over the whole cycles of the last 50 ms from its edge ring, or its level when no cycle lies in the window (EDIS E4 S7, D11) |
| air injection BIDI b3/b4 (1162) | signals `am1`, `am2` (`conflict`, §11.1). Each is a `Pin` (EDIS E4 S6): the plant samples both at each step wherever they are (`Pin::output_on`; a BIDI bit as before), and thermactor air is on when both are (EDIS E4 S7) |
| `drive_inputs` literals (1282-1312): TAR, VCAL, VPWR, SCCS, NDS | `[plant.inputs]`; TAR, SCCS and NDS are written only when the profile has the channel and its count (EDIS E4 S6; NDS for ANTI), EGO2 only when it has the channel |
| `drive_inputs`: EVP formula `96 + 400·…` | Stays (PM) |
| `drive_inputs`: VSS wave pin | signal `vss` |
| `owned_ad`, `owned_hsi` (1337-1343) | `[plant] driven_ad`, `driven_hsi`, plus `pip`/`idm` |
| `A9lReadings` and `::read` (1346-1408) | `[ram.*]` + `[readings]`; `read_with(&DashboardProfile, &Cpu)`; `read` wraps the built-in one |
| module doc (15-22) | rewritten to describe profiles |

### 10.5 `src/harness.rs`, `src/sto.rs`, `src/ignition.rs`, `src/cycle.rs`, `src/periph.rs`, `src/bus.rs`, `src/identity.rs`, `src/lib.rs`

| Item | Destination |
|---|---|
| `A9lBench { occ, fpm }`, OCC formula (66-75), FPM (76-82), `owned_ad` | `BenchProfile`: `occ`, `occ_outputs`, `occ_base_counts`, `occ_step_counts`, `fpm`, `fpm_follows`. The struct keeps the `occ` and `fpm` bools and gains the profile. |
| `PORT_0930`, `PORT_092F` | signals `fpm`, `am1_port`/`am2_port`; consts generated |
| `A9L_KAM` (91) | `[profile] kam` |
| `A9L_BP_HALF_PERIOD` (96) | `[bench] bp_half_period_states` |
| `A9L_KOEO_AD` (100) | `[bench] koeo_ad_counts` |
| `key_cycle(cpu, kam)`, `run_seconds`, `sto_blocks(cpu, bit)` | Stays (M) |
| `a9l_pins` (116-122) | generated (§7.3) |
| `a9l_koeo_inputs` (127-134) | wrapper over `koeo_inputs(&BenchProfile, &SelfTestProfile, cpu)` |
| `sto.rs` `PulseClass` windows, separator 10 | Stays (M): the decoder default (§4.14) |
| `sto.rs:3-4` doc "On A9L, STO is LSO bit 5" | doc: "the self-test profile names the STO line" |
| `ignition.rs` `EngineGeometry::v8_a9l`, `standard`, `TfiParams`, EDIS params and the TFI `Param` sources | Stays (EHV: engine and module hardware). `IoMap` no longer reads `v8_a9l().bank_of`. |
| `cycle.rs` `knock_tau` (42-57) | Stays (PM, fitted against A9L) |
| `cycle.rs` `FuelProps::GASOLINE.stoich` (251-253) | Stays (EHV) |
| `periph.rs` `TIMER_PRESCALE`, `STATES_PER_SECOND` | `STATES_PER_SECOND` is the default of `[machine] states_per_second` (EEC-V V2d); `TIMER_PRESCALE` stays (M) |
| `bus.rs` `EXT_IO`, `input_ports` | Stays (M); ports registered from the bench profile |
| `identity.rs` comments; "A9L-style" checksum search | Stays (M, doc) |
| `lib.rs:10` doc "an A9L-specific bench harness" | doc: "a profile-driven bench harness" |

### 10.6 `src/session.rs`, `src/routine.rs`, bins, examples, `bench/`

| Item | Destination |
|---|---|
| `Image::a9l` (783-791, 976) | `Image::ledger` (§6.3) |
| `kam()` (1011-1018) | gate `key_cycle`; template text |
| `info.a9l_features` (1052) | §6.5 |
| `harvest(st, a9l)`, `A9L_STO_BIT` (601-602, 1068-1096, 1224-1226, 1858-1885) | gate `self_test`; bit from `[self_test] sto` |
| `set_plant` (1249-1273) | gates `bench` / `engine`; KOEO A/D from `[bench]`; `EngineSim::for_ledger` |
| `set_plant`: VSS stop (1259) | signal `vss` |
| `driven_hsi` bench BP (674) | `[bench] bp` |
| `owned_ports` (685) | `[bench] fpm` port |
| `default_pips_per_rev()` (583-589) | `[plant] pips_per_rev` of the loaded image's engine profile. Stays 4 when there is none (M: the generic default for raw PIP input; not strategy data). |
| `engine_cmd` commanded spark (1355-1356) | `dashboard` `spark_adv` through the engine's ledger |
| `a9l_guard`, `a9l_readings` (1632-1659) | gate `dashboard`; `read_with` |
| `sto_blocks`, `codes_cmd` (1661-1680) | gate `self_test` |
| RoutineHost `readings` (1763-1766) | `dashboard` or `None` |
| RoutineHost `set_sti` (1767-1772, **ungated**) | gate `self_test`: a no-op without it (the routine's later `expect codes` then reports "none sent", as the LA3 test expects) |
| `apply_inputs` bench BP (1830-1832) | `[bench]` |
| docs naming A9L (30-37, 181-185, 220-290, 604, 1888) | rewritten in capability terms |
| `routine.rs` `BenchHost` (963-992, **ungated**): readings, STI mask, `A9L_KAM`, STO bit 5 literal | reads `self.engine.cfg.ledger`; gated like the session host |
| `routine.rs` module doc "A9L Saftot" (40) | doc |
| `routines/*.routine` expectations | Stays: they are A9L behaviour tests. No ledger key in 4a (INFERENCE: a later phase may let a ledger list the routines that apply). |
| `eec-run` `--sto-bit` default 5 (46-47, 72) | default from the self-test profile of the image's Verified ledger (identity walk, 8061 images only; 8065 images have no ledger in 4a). With no profile and no `--sto-bit`, the run continues and the STO summary prints `STO: no self-test profile for this strategy (give --sto-bit N)` and decodes nothing, as the session does. FACT (code): no test runs the `eec-run` binary (`CARGO_BIN_EXE` appears only in `bench/tests/bench_a9l.rs`), and `tests/eec_iv_regression.rs` applies its own rules. |
| `eec-run` `--prerun` KAM literal (140) | the `key_cycle` profile. Without one, exit 2 at argument time with "--prerun needs a key-cycle profile". The flag is only used with `--a9l-koeo`. |
| `eec-run` `--a9l-koeo` (149-152) | the `bench` and `self_test` profiles. Without them, exit 2 with "--a9l-koeo needs a bench and a self-test profile". The flag name is kept. |
| `eec-run` usage text (10-13) | capability wording |
| `examples/identity_groups.rs` (213-232) | writes `research/09-calibrations/GUFB/code.sig`; prints the `identity.key` line |
| `bench/src/lib.rs` help (101, 117, 129, 144, 181, 207-208) | capability wording, for example "key_cycle (needs a key-cycle profile)" and "auto: from the strategy's ignition selector". No A9L addresses. |
| `bench/src/main.rs:21` example path | Stays (doc example) |
| `tests/common/mod.rs` | unchanged (test files only gain tests) |

### 10.7 UI (`emulator/ui`)

| Site (`ecfc395`) | Change |
|---|---|
| `labels.rs` `A9L`/`GENERIC` presets, `for_strategy` (34-60) | `Labels` built from the Verified ledger (`short_name`, signals); `GENERIC` stays for no ledger. `for_strategy(key) -> &'static Labels` keeps its signature, with labels built once per ledger and cached. `kam`, `mil_bit` and `a9l_bench` are replaced by the profile. |
| `machine.rs:91-96` `pips_per_rev()` | `[plant] pips_per_rev`; without an engine profile half the ledger's `[features] cylinders` when it is a single count of 4, 6 or 8 (one PIP per cylinder per cycle); else 4 |
| `machine.rs:103-104` `STI_PIN = 3` | `[self_test] sti`; STI switch gated |
| `machine.rs:368-374` labels and definition | `Registry::builtin().match_image` |
| `machine.rs:396` key cycle | gate `key_cycle` |
| `machine.rs:431` `plant()` | gates `bench`/`engine` |
| `machine.rs:464-468`, `478-480`, `503-519` | `[bench]`, signals, `EngineSim::for_ledger` |
| `machine.rs:541-573` STO harvest | `self_test` |
| `machine.rs:742-745` readings | `dashboard` |
| `hsi_inputs.rs:81-114` Vehicle selector (hidden) and notes | always shown; Bench and Engine disabled through `gate()`; notes deleted |
| `hsi_inputs.rs:37-38, 52-63` STI fixed on HSI3, ungated | profile `sti`; disabled through `gate()` |
| `hsi_inputs.rs:72-80` PIP note | deleted |
| `panels/engine.rs:30-37` prose | disabled "Use the engine simulator" with the `engine` tooltip |
| `panels/engine.rs:50` ungated `A9lReadings::read` | `read_with` when `dashboard`, else `--` |
| `panels/engine.rs:278-289` "Hphidres {h}, PIPsC {p}" | scalar `name`s from the ledger |
| `panels/engine.rs:376` "29.9 inHg" literal | `baro_kpa` in inHg (a mechanism fix; not ledger data) |
| `panels/engine.rs:389` "module (A9L RAM)" | `ECU` |
| `panels/toolbar.rs:20` "labels: A9L/generic" | strategy `short_name`, or nothing |
| `panels/toolbar.rs:89-96` Key cycle | `gate(KeyCycle)` tooltip |
| `panels/periph.rs:85-87, 99-100, 124-133` codes prose, KOEO how-to, MIL "(raw bit, polarity unknown)" | `gate(Codes)`; prose deleted; lamp from `[self_test] mil` |
| `instruments.rs:23` `STOICH` | `scalar.stoich` `value`; when absent the Target AFR readout and the λ tables' λ/AFR toggle are drawn disabled ("No stoichiometric ratio for this strategy") |
| `instruments.rs:147-149` module readings, MIL | `dashboard`, `self_test` |
| `instruments.rs:296` `× 0.3168` | `ram.maf` scaled value |
| `instruments.rs:300-306` dashboard prose | `gate(Dashboard)` |
| `instruments.rs:409, 441` λ toggle on `unit == "λ"` | Stays: display unit match (no strategy name involved) |
| `instruments.rs:475-486` LOM blend by name and address | `[relation.*]` of kind `blend`; text built from the entry names and the weight's `name` |
| `instruments.rs:519-522` "Definition: {name} ({source})" | the `({source})` part is removed |
| `app.rs:34-36` default ROM path | Stays (developer default) |
| `app.rs:486-490` banner | `gate(RoutineRunEngine)` |
| `panels/routines.rs:112-113` Run | gates for `needs_engine()` (engine) and for routines using `sti`/`expect codes` (self_test) and `key cycle` (key_cycle) |

---

## 11. Conflicts recorded in the GUFB ledger (not resolved in 4a)

Each is a `conflict` string on the entries named. The test C1 (§12) lists the expected set, so a
new conflict, or one that disappears, is noticed.

1. **AM1/AM2 outputs.**
   - The engine's air injection (`engine.rs:1162`), the UI labels (`labels.rs:38`) and the
     research (`engine-sim-a9l.md:537,589,624`) put them on BIDI b3/b4.
   - The bench OCC model (`harness.rs:69-73`) and `faults.md:308` put them on port 0x092F b1/b2.
   - Entries: `signal.am1`, `am2`, `am1_port` and `am2_port`, all INFERENCE. Today's behaviour
     is kept: the engine reads `am1`/`am2`, and `[bench] occ_outputs` reads the `*_port` pair.
   - Settle by a probe.
2. **`Fmem_flags` (0x00C5) bit names.**
   - `ignition-switch.md` §1.2: b6 Efm (ECT), b7 Cfm.
   - `faults.md` §1.2: b6 Efm (EGR), b7 Cfm (ECT), with a measurement (ECT open → 0x80).
   - Entry: `ram.fmem`. INFERENCE favours faults.md (it has the measurement). The ledger names
     no bits in 4a.
3. **Ectcnt.** Entry `ram.ectcnt` at 0x0265, FACT (probe, `ignition-switch.md:36`).
   `engine-sim-a9l.md` §1.5 says 0x0365. The conflict text names the research line to correct.
4. **A9L definition traces (2026-11).** The traced definition entries
   (`research/05-hardware-io/a9l-definition/`) record where the code disagrees with the
   community XDF (`GUFB.xdf`) or with a listing comment. In every case the code and a poke run
   decide the entry's values; the `conflict` string names the other source. Entries:
   `table.tf_surface_fuel`, `hego_delay`, `egr_sea`, `egr_alt`, `fuel_mfa`, `egr_mfa`;
   `function.dwell_low_temp`, `dwell_high_temp`, `knock_retard_step`, `tar_scale`, `accel_tp`,
   `lammul_step_time`, `tp_maf_scale`, `inj_breakpoint`, `isc_row_atmr3`, `isc_duty_load`,
   `isc_gain_rpm`, `isc_update_passes`, `ac_wot_cutout`, `purge_duty_am`, `drive_engage_fuel`,
   `knock_advance_rate`, `hs_spark_retard`, `hs_fuel_mult`; `scalar.ttnov`.

---

## 12. Proofs and tests

Every new test must fail when the behaviour it names breaks. Spot-check each by the mutation in
its row: make the mutation, see the test fail, restore it, and note that in the commit message.
Existing test files only gain tests.

### 12.1 Goldens written before the migration (from the step-0 commit)

`EEC_WRITE_GOLDEN=1 cargo test --test ledger_gufb` rewrites them; that is for a deliberate change
of behaviour only, never to make the migration pass.

| File | Content | Test | Mutation that must fail it |
|---|---|---|---|
| `tests/data/a9l-definition.txt` | the session `definition` response for openeec A9L, with `match`, `confirmed` and `source` removed, one `{:?}` line per table and function (the core has no JSON writer; `source` becomes the ledger path in §5.3) | **G2** `definition_from_the_ledger_matches_the_golden` | change one table `scale`, one axis value or one `used_when` in `ledger.toml` |
| `tests/data/a9l-readings.txt` | `format!("{:?}", A9lReadings::read(&cpu))` after a fixed 12 s engine run (crank, 1500 RPM held, 0.2 throttle), plus `{:?}` of the outputs of the `ecfc395` `thermistor_counts`, `maf_counts` and `injector_dead_time` over a fixed input grid | **G3** `plant_and_readings_match_the_golden` | change a RAM `scale`, a `sum` term, or one `reference` pair |
| `tests/data/a9l-config.txt` | `format!("{:?}", EngineConfig::default())` and `{:?}` of `IoMap::a9l()` | **G4** `engine_config_matches_the_golden`: compare after deleting the substring `ledger: LedgerRef(…), ` | change `injector_banks` or a `driven_ad` signal |

### 12.2 New tests

The test files are `tests/ledger_gufb.rs` (needs the corpus where noted, using the `required()`
pattern) and `tests/ledger_format.rs` (no corpus). Since 2026-11-23 (nothing compiled in) L1 is
`repo_library_loads`, G1 is deleted, and the tests read GUFB through `tests/common` at run time
(`ledger-beside-rom.md` U2).

| Id | Test | What it proves | Mutation that must fail it |
|---|---|---|---|
| L1 | `builtin_ledgers_load` | every `BUILTIN` entry loads; GUFB's capability list is exactly the §4.12 list | remove `phase` from the file's list |
| L2 | `refusals_name_the_line_and_field` | table-driven, one case each: unknown key; unknown section; missing `label`; bad label; FACT without `src`; UNKNOWN field with `v`; `field_labels` naming a missing key or using UNKNOWN; hex integer; non-canonical address (`"0x9b30"`); banked address; bad pin; dangling reference; `rows` naming a missing axis; two tables at one address; `inj` gap; `schema` wrong; folder ≠ `strategy`; key from another scheme; reserved section and reserved capability. Each refusal names the field path and line. | drop one rule from the walker |
| L3 | `declared_capability_needs_its_fields` | for each capability, and for each required entry in §6.1, removing that entry from the GUFB text refuses with `capability.<name>` and the entry path; removing `bench` while `engine` is declared names `bench` | make the walker skip one requirement |
| G1 | `generated_items_equal_the_ledger` | every item of §7.3 equals the value from the parsed built-in ledger (`A9L_LEDGER == cal_ledgers()[0]` included) | edit `build.rs` to emit one wrong value |
| R1 | `ledger_reference_data_matches_the_rom` (corpus) | every function `reference` equals `read_function`'s raw pairs on the reference image; every scalar `reference` equals its bytes; every member's `size`, `sha256` (where given), `calibration` and `fingerprint` equal those computed from its image | change one reference pair, or one member's calibration |
| S1 | `signature_matches_ledger_identity` | `code.sig` decodes; its key and name equal `identity.key` and `strategy` | edit `identity.key` |
| M1 | `match_uses_the_registry` (corpus) | openeec A9L is Verified to the GUFB ledger; A9L2 is Related with `nearest == "GUFB"`; LA3 is None; a registry loaded from a temp copy of the GUFB folder with `short_name = "A9X"` replaces the built-in one, and `Labels.name` follows | make `load_dir` keep the built-in on a duplicate key |
| P5 | `each_capability_gates_exactly_its_consumers` (corpus) | for each capability in {`key_cycle`, `self_test`, `dashboard`, `bench`, `engine`}, a registry made from the GUFB text with that capability (and those requiring it) removed from the list is used with openeec A9L. The consumers of that capability (`CONSUMERS`) are refused with the §6.4 template ("no strategy has one"); every consumer of the remaining capabilities still works. Session commands are checked, plus `BenchHost` hooks (`key_cycle`, `readings`, `codes`). | gate `codes` on `dashboard` instead of `self_test` |
| P6 | `no_ledger_disables_every_gated_control` (step 2: also A9P (GUF1), A9L2 and the EEC-V XDT2, in the session and through `Machine::gate` on loaded images in `ui/src/machine.rs`) | session: LA3 (corpus) and the synthetic 0xFF image refuse every gated command (`key_cycle`, `a9l_readings`, `codes`, `plant engine`, `plant bench`) with the §6.4 text, `info.capabilities == []`, `a9l_features == false`. UI (in-source test in `gates.rs`): `gate(c, true, None)` gives exactly the §6.1 tooltip for every `Control`, and `gate(c, false, _)` gives `Unknown strategy`. | change one tooltip string, or let `StiSwitch` through with no profile |
| J1 | `ledger_command_returns_the_file` | the `ledger` response's `file` has every top-level section and entry of the parsed file, in file order, with addresses as written; `null`s for LA3 | drop `[relation.*]` from the JSON mapping |
| D1 | `cal_resolves_through_the_registry` | `set().build("a9l-stock", &refs(cal_ledgers()))` equals the build with `&A9L_LEDGER`; `strategy = "GUFX/A9L"` is refused on `strategy` | remove the strategy-name check |
| C1 | `gufb_conflicts_are_the_known_three` | `conflicts` paths are exactly `signal.am1`, `signal.am2`, `signal.am1_port`, `signal.am2_port`, `ram.fmem` and `ram.ectcnt` | delete one `conflict` line |
| N1 | `no_hard_coded_a9l_in_production` (step 2: the scan stops at each file's `mod tests`, because some files now have `#[cfg(test)] use` lines that keep unchanged in-source tests compiling; it also forbids `builtin_gufb(`, `LedgerRef::gufb(`, `BUILTIN[0]`, `gufb::GUFB` and `PORT_0930` outside the wrappers, which it names by file and function) | a source scan of `src/**/*.rs` (except `builtin.rs` and the re-export and wrapper lines), `bench/src` and `ui/src` up to each file's `#[cfg(test)]` line finds none of: `A9L_KAM`, `a9l_pins::`, `a9l_cal::`, `MAF_CURVE`, `THERMISTOR`, `INJ_OFFSET`, `A9L_KOEO_AD`, `A9L_BP_HALF_PERIOD`, `engine::pins::`, `pins::` inside `engine.rs` outside the wrapper, `A9L_LEDGER`, `tables::GUFB`, `IoMap::a9l(`, `EngineSim::a9l(`, `A9lBench::new(`, `A9lReadings::read(`, `tables::a9l(`, `a9l_koeo_inputs(`; and no string literal containing `A9L` in `ui/src`, except the developer default ROM path in `app.rs` (§10.7) | put `harness::A9L_KAM` back into `session.rs` |
| U1 | `labels_from_the_ledger` (UI, in-source) | `for_strategy(GUFB)` gives `name == "A9L"` and the §4.11 display names on their pins; a no-ledger key gives `"generic"` | swap two signals' pins |
| K1 | `consumers_match_the_gate_sites` (step 2) | the gate comments in production code are exactly `CONSUMERS` | remove one gate comment |
| K2 | `every_profile_read_is_a_listed_consumer` (step 2) | every profile read or gate request sits under a gate comment for its capability, or in a listed exception | remove the `ui bench plant` comment from `bench_presets`; drop one exception; add an uncommented `dashboard` read |
| K3 | `set_pip_rpm_defaults_to_the_engine_profile` (step 2, corpus) | `set_pip_rpm` without `pips_per_rev` uses the engine profile's value (3 in an edited ledger), else 4 | make the default ignore the profile |
| L2b | `values_the_consumers_cannot_use_are_refused` | refused at load: an `occ_outputs` or `fpm_follows` signal on an input pin; an ignition `selector` or `pips_per_cycle` that is not a byte scalar; `vcal_counts` 0 (`maf_counts` divides by it; the field is 1-1023); a relation `full` below 1; a relation `a` or `b` not in its `tables`; a member `size` below 1; a plant curve whose X does not fall strictly | drop one of these checks |
| L2c | `inference_needs_a_src_and_self_test_pins_their_space`, `more_walker_rules_refuse` | INFERENCE without `src` on an entry and on a signal; `sto` on an HSI signal and `sti` on an LSO signal; the reference member without `sha256`; a Form B unit the loader does not know; a role curve without `reference`; a capability listed twice; two KAM ranges; `self_test`, `bench` and `plant.ignition` references naming nothing; an unknown evidence kind | narrow the src rule to FACT; drop a pin-space filter |
| J1b | `file_value_keeps_array_order` | the JSON form's arrays (MAF reference pairs, capability list, relation tables) are in file order, compared with the walker's parsed values | reverse arrays in `value_of` |
| D1b | `cal_views_need_the_cal_capability` | a registry whose GUFB does not declare `cal` has no cal view, and `a9l-stock` is refused with "no ledger for A9L" | drop the `cal` filter in `cal_ledgers` |
| K2b | `profile_fields_are_read_only_in_scanned_forms` | no production line reads a capability's profile in a form K2 does not scan: a `Profile { dashboard: … }` pattern, or a bare field read such as `p.dashboard.is_some()` (a pattern split over lines is not seen) | add `matches!(img.profile(), Some(Profile { dashboard: Some(_), .. }))` to `Session::ledger_value` |
| P6b | `eec_run_refuses_koeo_and_prerun_without_their_profiles` (corpus) | `eec-run` on A9P (no ledger) with `--a9l-koeo` exits 2 with "--a9l-koeo needs a bench and a self-test profile", with `--prerun` exits 2 with "--prerun needs a key-cycle profile"; the verified A9L runs both | disable either refusal in `eec-run` |
| P5b | `each_capability_gates_exactly_its_controls` (UI, in-source, corpus) | `Machine::with_registry` over the GUFB text with one capability (and `engine` with `bench` or `dashboard`) removed, on openeec A9L: `Machine::gate` refuses exactly that capability's controls, and the plants, `can_key_cycle`, `sti_pin`, `mil_bit`, `readings`, `blend_line` and `routine_gate` follow | gate the routine `key cycle` step on `Codes`; drop the `blend_line` gate |

### 12.3 Unchanged

- Every existing test in `tests/`, `bench/tests/` and the in-source modules passes with no
  edit. That is the main proof that A9L loads from its ledger.
- From `emulator/`, `cargo test --workspace --release` and
  `cargo clippy --workspace --all-targets` must be clean. The `block` v0.1.6 future-incompat
  note is fine.
- The full suite takes about 5 minutes. Run it in the background and read its output file.

---

## 13. What 4a does not do

- **No ledger is filled by a tool.** Discovery and probes write ledgers in phase 4b. 4a writes
  GUFB by hand from the code and the research.
- **No XDF export.** That is 4b; `xdf_title` is only reserved.
- **No per-member reference data beyond the reference image,** so there is no `cal:A9M`.
- **No EEC-V fields** (§4.18) and no banked addresses in use.
- **No `PhaseProfile`, faults `IoMap` or knock consumer.** Their sections and capabilities are
  defined or reserved here so those plans read the same file.
- **No move of `EngineConfig`'s engine, hardware and vehicle values.** That is engine-physics EP1.
- **No canonical TOML writer.**

---

## 14. Strategy description: vehicles, features and the catalogue (ledger-ext)

**Status:** implemented 2026-11-21 on branch `ledger-ext` from main `5287289`, with branch
`strategy-catalog` merged, in four steps: this specification, the core and session support, the
import of the catalogue into the ledgers with the generator reading them, and the test over the
research tree (§14.11). The text below is what was built.

**Decision (owner).** The strategy ledger is the single source of what is known about a strategy
and the vehicles it runs: its identity, its member images, the vehicles, the engine and the ECU
features. The strategy catalogue (`research/09-calibrations/strategy-catalog.md` and `.tsv`) is
generated from the ledgers. Its old input, `tools/strategy-catalog/data.py`, was the import
source for the stub ledgers and is read by nothing else afterwards.

The strategy browser (a later UI phase: pick a strategy from a list, see engine information, ECU
features and vehicles) reads the ledgers through the session (§14.9). This section builds what it
needs on the core side only.

### 14.1 What is added

| Item | Where | Gives a capability? |
|---|---|---|
| Form D (catalogue fact) | `{ v, label, src, note }`, four labels (§14.2) | no |
| `[application.<id>]` | vehicles the strategy runs in, with an optional member list (§14.3) | no |
| `[features]` | the ECU features of the strategy (§14.4) | no |
| `engine` in an application | a plain reference to an engine definition id (§14.5) | no |
| `[catalogue]` | what the catalogue page needs that is not a vehicle or ECU fact (§14.6) | no |
| Stub ledgers | identity, members and the sections above, `capabilities = []`, no `code.sig` (§14.7) | no |
| EEC-V group files | `<NAME>/group.toml`, held apart from the ledgers until EEC-V V3 (§14.8) | no |
| Session `strategies`, `strategy` | the list and the detail the browser reads (§14.9) | no |

The new sections are optional in every ledger. In the file they come after `[sources]` and before
`[axis.*]`:

```
schema = "ledger/1"
[identity]  [members.*]  [sources]  [application.*]  [features]  [catalogue]
[axis.*]  …  (as §4)
```

No consumer of §6 reads them. A ledger's capabilities, profile, definition and `cal:` view do not
depend on them, and none of the §6.1 requirements names them.

### 14.2 Form D: a catalogue fact

An inline table `{ v, label, src, note }`, used for every value of `[application.*]`,
`[features]` and the labelled keys of `[catalogue]`.

| Key | Rule |
|---|---|
| `label` | Required. `"FACT"`, `"INFERENCE"`, `"UNKNOWN"` or `"CONFLICT"`, as the research corpus and the catalogue use them. |
| `v` | A string. Required for FACT, INFERENCE and CONFLICT. An UNKNOWN fact has no `v`. |
| `src` | Required unless the label is UNKNOWN. For UNKNOWN it names the places searched. `S-…` tokens must be `[sources]` keys, as for every `src`. |
| `note` | Optional free text. For an UNKNOWN fact it holds what was searched or why the value is not known, as the catalogue cell gives it. |

- **CONFLICT.** The sources disagree. `v` gives each side as `A [src] | B [src]`, so it must
  contain `" | "`. The loader refuses a CONFLICT `v` without it.
- **Not the entry `conflict` key.** A CONFLICT fact is a labelled value. It is not added to
  `StrategyLedger.conflicts`, which keeps listing only the Form A `conflict` keys (test C1 is
  unchanged). The session reports each fact with its label.
- **Why not Form B.** Form B has three labels, and its UNKNOWN field carries no text. The
  catalogue's CONFLICT cells hold both sides, and its UNKNOWN cells say what was searched.
  Dropping either would lose a labelled claim.
- **Values are text as the sources give them.** A cell such as `"E1X 8; W1M 6"` (cylinders per
  catch code) is kept as written. It is not parsed into per-member numbers. Splitting a strategy
  into one application per member group (§14.3) is a later research edit, made by hand.
- Any other key is refused. No `unit`: the values are text.

### 14.3 `[application.<id>]`: the vehicles a strategy runs in

**Decision: a new section, not keys on `[members.<id>]`.** A member is an image, evidence for the
identity, with its own hashes. An application is a vehicle. The relation between them is many to
many:
- the ten GUFB images share one vehicle text;
- one strategy covers several vehicles (CDAN4: Mustang, Thunderbird and Cougar; 3.8 V6, 4.6 2V and
  4.6 4V);
- a vehicle may be known for a catch code that has no image in the corpus (the ANTI siblings CARD,
  QUIK, COSY, TCA5).

Keys on the members would copy one labelled text into every image row, and a vehicle with no image
would have nowhere to go. An application names the members it covers instead.

| Key | Form | Required | Notes |
|---|---|---|---|
| `members` | array of member ids | no | The members this application covers. Absent means every member. Each id must name a `[members.<id>]` of the file, once; an empty array is refused. |
| `summary` | string | yes | A short vehicle text for lists (the catalogue's "Vehicle (short)" column). It is a shortened `vehicle` and has that fact's label. |
| `vehicle` | fact | yes | Make and model; per-member differences in the text. |
| `years` | fact | no | Model years. |
| `market` | fact | no | Country or region. |
| `engine_code` | fact | no | Ford engine code or family. |
| `displacement` | fact | no | Litres, as text (`"5.0"`, `"5.0/5.8"`, `"3.8 or 4.6, per catch code"`). |
| `valves` | fact | no | Valves per cylinder. |
| `aspiration` | fact | no | Naturally aspirated, turbocharged or supercharged. |
| `transmission` | fact | no | The vehicle's gearbox: manual or automatic, type where known. |
| `engine` | fact, `v` = an engine definition id | no | §14.5. |
| `note` | string | no | Free text. |

- **An application has no entry `label` or `src`.** Its claims are its facts, each labelled, as
  the fields of `[plant]` are. `members` and `summary` are unlabelled, like mapping lines (§2.3):
  `members` only says which images the facts are about, and `summary` carries `vehicle`'s label.
- The import (§14.10) writes one application per strategy, `[application.all]`, with no `members`
  key, because the catalogue grades each row as a whole and gives per-image differences inside the
  cell.

### 14.4 `[features]`: what the ECU does

Facts only (Form D). Every key is optional.

| Key | What | Catalogue column |
|---|---|---|
| `processor` | 8061 or 8065 | `processor` |
| `banks` | memory banks, image size or file bank order | `banks` |
| `checksum` | the checksum result (range at table address, or whole-bank sum) | `checksum` |
| `box_code` | the Ford 12A650 part number and module (hardware) type | `box_code` |
| `cylinders` | cylinder count, from PIPsC where the ROM has it | `cylinders` |
| `ignition` | TFI (SPOUT) or EDIS (SAW), the HSO channel and the calibration byte | `ignition` |
| `fuel_metering` | air metering (MAF, speed density, vane, Alpha-N, LPG) and the bench injector pattern | `fuel_metering` |
| `injection` | injection timing (sequential, bank fire, …) as a claim of its own | none |
| `dcl` | DCL/CART code: absent, present but off, or on (9600 or 19200 design, Go CART CCR) | `dcl` |
| `duce` | DUCE or HLOS window use | `duce` |
| `pats` | immobiliser evidence | `pats` |
| `transmission_control` | whether and how the ECU controls the gearbox | none |
| `lookups` | the table and function lookup routines found by their instruction pattern (`tables::find_hooks`): each routine's address and argument registers | none |

- `lookups` is written by the base-ledger writer (§14.12), FACT by pattern. It has no catalogue
  column; `gen.py` reads only the keys it shows and ignores it.
- `injection` and `transmission_control` have no catalogue column. The catalogue's
  `fuel_metering` cell holds the bench injector pattern, and its `transmission` column is the
  vehicle's gearbox (§14.3). So the import writes neither key, and a later survey fills them. An
  absent key means "not recorded", which is not a claim; an UNKNOWN fact means "searched, not
  found".
- These are the strategy's claims about itself and its module. What the emulator can do with the
  strategy is its capabilities (§6), not a feature.

### 14.5 The engine link (and the vehicle link)

**The vehicle link (EEC-V V4b).** `vehicle_def` in an application is a fact whose `v` is the id of
a vehicle definition, `emulator/definitions/vehicles/<id>.toml` (the same form check as `engine`;
`vehicle` stays the prose name of the car). The engine plant reads the first application's link
(`engine::vehicle_def_for`): gears, final drive, driveline efficiency, wheel radius, mass, CdA,
rolling resistance and, where the file gives `wheels.vss_pulses_per_mile`, the VSS scale. With no
link the plant has no vehicle: neutral and the dyno only (a gear is refused, no VSS is driven);
nothing compiled stands in. A link whose file is missing or refused leaves the strategy without
its engine. Until a strategy's own car file is complete its ledger may link the stand-in
`generic-rwd-manual-5` (the plant's old default car), labelled INFERENCE with that reason: ANY1,
VET1, T4J1 and ANTI do; GUFB links its Mustang and ATAFF its Mondeo.


`engine` in an application is a fact whose `v` is the id of an engine definition,
`emulator/definitions/engines/<id>.toml` (engine-physics §6.1).

- **It is a plain reference.** The loader checks only its form, `[a-z0-9][a-z0-9.-]*`
  (`ford-302-ho-1989`, `ford-cosworth-boa-2.9-24v`). It does not check that the file exists: the
  core does not read `definitions/` when it loads ledgers. Engine-physics will resolve the id when
  it builds from it.
- **The engine plant reads it (EDIS E4 S9).** `EngineConfig::for_ledger` takes the geometry,
  displacement and injector model from the first link it has constants for, in the compiled-in
  table `engine::ENGINES` (not ledger data; it stands in while `EngineDef::from_doc` refuses
  definition files with UNKNOWN fields, and the test `engine_constants_match_their_definition_files`
  keeps it equal to the files). A ledger with no such link runs on the first row, the 5.0 HO.
- **Per application, not per strategy,** because one strategy runs several engines (CDAN4).
- **Not `[engine]`.** That name stays reserved (§4.18) for engine-physics EP1, where it holds what
  the strategy's calibration believes about its engine. The link names the physical engine the
  vehicle is fitted with.
- The import writes one link, on GUFB:
  `engine = { v = "ford-302-ho-1989", label = "INFERENCE", src = "S-BLD" }`. The build file
  `a9l-stock.toml` pairs GUFB/A9L with that engine. No source names the engine code (the
  catalogue's `engine_code` cell for GUFB is UNKNOWN), so the link is INFERENCE.
- ANY1 (58665f2f) links `ford-cologne-4.0-ohv-1993` (FACT: the 4.0 of the 1993-94 Explorer and
  Ranger is the pushrod Cologne V6, `research/05-hardware-io/engine-4.0-ohv.md` §1).


**The engine file's `[plant]`** holds the numbers the engine plant runs the engine on
(engine-physics §6.1): displacement, injectors, thermostat, TP counts, stoich and RPM ceiling,
and, optional, the starter (`starter_stall_torque`, `starter_free_rpm`: both or neither; without
them the engine cannot be cranked) and the port fuel film (`[plant.fuel_vapour_share]`,
`[plant.fuel_film_tau]`, `[plant.fuel_film_unburned]`: all three curves or none; without them
every gram burns in the charge it was injected for). They are engine and fuel properties, not
the strategy's: the same curves serve every strategy that runs the engine.

**The plant's injectors.** An engine with a compiled row keeps that row's injectors. One without
(the Duratec 2.5 V6 of RUTH) gives them in its file's `[injectors]`: `low_flow` and `flow`
(g/s) and `breakpoint` (g), all three or none. The plant finds the file by walking up from the
ledger to `emulator/definitions/engines/<id>.toml` (bounded read; a missing or refused file
falls back to the first compiled row).

### 14.6 `[catalogue]`: the strategy's place on the catalogue page

| Key | Form | Required | Notes |
|---|---|---|---|
| `family` | `"EEC-IV"` or `"EEC-V"` | yes | The catalogue's family column. P3M is 8065 code in an EEC-IV row, so this is not derived from `processor`. |
| `row` | integer ≥ 1 | yes | The strategy's position in the catalogue's tables. The generator refuses two equal rows. |
| `section` | string `[a-z0-9]+` | yes | The catalogue section the strategy is listed under (`fox`, `truck`, `eecv`, …); the generator holds the section titles. |
| `strategy_name` | fact | yes | The Ford strategy name as the sources give it. `identity.strategy` is only the folder id (§14.7), so the labelled name lives here. |
| `catch_codes` | fact | yes | The catch codes of the images, with the catalogue's label (FACT when a list names them, INFERENCE when only a file stem gives them). |
| `emulator_support` | fact | yes | What eec-emu did with the strategy when the catalogue was surveyed. The capabilities say what it does now. |
| `census` | string | no | EEC-V census grouping text (free text with inline labels and source tags, as the catalogue writes it). |
| `notes` | array of strings | no | The catalogue's notes under the strategy, one string each, with inline source tags. |
| `per_catch` | array of strings | no | The catalogue's per-catch-code table, one markdown line per string (the TOML subset has no multi-line strings). |

- `family`, `row`, `section`, `census`, `notes` and `per_catch` are unlabelled. `census`, `notes`
  and `per_catch` are free text, like `note`, and carry their labels inline as the catalogue
  writes them.
- **The source table stays in the generator.** `[sources]` holds `S-<ID> = "<title>: <where>"`
  for every source id the ledger names, in a `src`, in an inline tag (`[MC]`) or in a note. The
  catalogue's four-column source table (kind, title, where, what it gives) describes the survey as a
  whole, not one strategy, so it stays in `tools/strategy-catalog/sources.py`. The generator
  refuses a ledger whose `S-<ID>` citation differs from that table's title and location.

### 14.7 Stub ledgers

A stub ledger is `[identity]`, `[members.*]`, `[sources]`, `[application.*]`, `[features]`,
`[catalogue]` and `[profile] capabilities = []`. The import writes one for every EEC-IV key of the
catalogue except GUFB, whose existing ledger gains the new sections instead.

(dcl part 2: the X1L and CBAZA ledgers keep this form and add `[dcl]` with the one capability
`dcl` (§4.19); everything below holds for them except the `dcl` gate itself.)

**Behaviour.** A stub gives zero capabilities, so every gate stays as it is for a strategy with no
ledger:
- Every gated command is refused with the §6.4 text, word for word as without the stub:
  - `{list}` names the ledgers declaring the capability, and a stub declares none;
  - `{describe}` is the definition match. For an image whose verified ledger has no `definition`,
    the session computes it as if that ledger were absent: the related search runs over the
    other ledgers. So the patched A9L2 still reads "nearest verified: GUFB …".
- `Registry::list_with`, `cal_ledgers` and `LedgerRef::new` never see a stub, because it declares
  nothing.
- **What changes:** with the directory loaded, the session names the strategy and shows its
  vehicle data. `info.ledger` is the stub's key, `ledger` returns its strategy, member and file,
  and `strategies` / `strategy` list it (§14.9). `info.capabilities` stays `[]` and
  `a9l_features` stays `false`.
- The UI reads the ledgers of its library folders (§1.3): a stub there names the strategy and
  gates nothing.

**Matching.** A stub is verified by key, as every ledger is (§5.1). That includes an image whose
identity verdict is not ok but whose key equals the stub's (P3M, 8065 code in an EEC-IV row).

**Rules that change for stubs (and for any ledger declaring no capability):**
- **`identity.signature` may be left out when `capabilities` is empty.** Such a ledger has no
  `code.sig` and is never reported as Related. Every ledger that declares a capability still
  needs its signature, except one whose only capability is `dcl` (dcl part 2, §4.19).
  - Reason: a signature lets an image of another strategy be reported as related to the stub,
    which has nothing to offer it. It would also add 52 generated files of about 80 KB each, all to
    be rewritten on every identity scheme bump.
- **`catch` is optional on every member** (§4.2 changes). It is written only when the file name is
  a catch code. The corpus has file names that are not catch codes (`A9L2_220405`, `PE MAF`,
  `LA3_MAF`, `BERTHA`, `KID2`, `MPON_200601b3b2`), and the catalogue says so. A file name is never
  rewritten into a catch code. The `cal` capability still needs the reference member's `catch`
  (§6.1).
  - The import takes the catch code from the file name up to its first `.`, when that is ASCII
    letters and digits, is not one of the file names above, and the strategy's `catch_codes` cell
    lists it as a code, case for case. The cell's codes are its comma- and semicolon-separated
    items, with the text in parentheses and brackets left out, up to the first `:` outside them;
    an item whose own note says it is a file name (`1DKD (file name only)`, `BERTHA (a file
    name, not a catch code)`) is not a code. So these give no catch code:
    - a stem named only in a note: CBAZA's `T4M02.bin` ("a further T4M0-named file"), ALT0's
      `LHBL0.bin` ("a second image");
    - a stem the cell gives as a file name only: `1DKD.56k.bin` under 91DA;
    - a lowercase stem of an uppercase code: `aa.bin` (AA), openeec `la3.bin` (LA3);
    - a stem that is not the cell's code: RZAU1's `CBR2.bin` (the cell reads its VID as MRA0
      and says CBR2's listed calibration is not this image).

    An INFERENCE cell that gives the stem as the code (`VET1 (file name)`) does list it. The
    import labels the catch code `field_labels = { catch = "INFERENCE" }` ("from the file
    name"). The catalogue's own `catch_codes` fact keeps its label. `gen.py` refuses a member
    `catch` that its cell does not list, so a hand edit keeps the rule (`tools/strategy-catalog/
    codes.py` holds it for both scripts).
- **Member ids** are `<collection>-<file stem>`, lowercased, with every run of characters other
  than `a-z0-9` written `-` (`dantob-0ddb-56k`, `eecanalyzer-a9p`). Where two images of one
  strategy would get the same id, both take every folder of their path instead
  (`eecanalyzer-dc-de`, `eecanalyzer-lux0-de`). GUFB keeps its own ids.

**Folder name (= `identity.strategy`).** §1.1 asks for the strategy's name, or the first 8 hex
digits of its key when it has none. The catalogue's names are labelled claims and some are shared,
so the rule is:
1. The short name is the catalogue's `strategy_name` up to the first ` (`, ` [`, ` |` or `;`.
2. If that cell is FACT, the short name is letters and digits only, and the cell does not
   describe a changed copy (it does not say "patched code", "changed code" or "different code"):
   - the folder is the short name when no other catalogue row has the same short name (`GHAJ0`,
     `CBAZA`, `P3MA`);
   - otherwise it is `<short name>-<8 hex>` (`CBAZ0-0435285a`, `AHACA-2ae6734f`). Every row
     counts here, whatever its label (`T23A-410aa15c`, because the INFERENCE rows `0fc4cf1a`
     and `48fad049` also start "T23A").
3. Otherwise (CONFLICT, INFERENCE, UNKNOWN, not a plain name, or a changed copy) the folder is
   the first 8 hex digits of the key (`d444a58c` for GUF1 | GUFC).
   - A changed copy is a different strategy from the one it was changed from (§1.1), so it does
     not take that strategy's name: the patched copies are `e449c592` ("GUFB with patched code
     (…)") and `b6cca376` ("AHACB (HOG0) with patched code; …"), whatever the punctuation of the
     cell.

A CONFLICT or INFERENCE name is thus never promoted into `[identity]`. The labelled name is
`[catalogue] strategy_name`.
- `identity.short_name` is the short name of rule 1 when rule 2 accepts it (so both CBAZ0 keys
  show `CBAZ0`), else the reference member's catch code, else the folder name (so AHACB, key
  `c5684ca9` with a CONFLICT name, shows its catch code `HOG0`, and its patched copy shows
  `b6cca376`, not `AHACB`). It is a display name only; the labelled name is `[catalogue] strategy_name`.
- `identity.reference` is the member whose image comes first, by path, in
  `identity-golden.tsv`.
- `identity.label` is FACT, with `src` naming the golden rows.

**Identity scheme bump (§1.5).** The loader refuses every stub whose key has the old scheme,
naming each file. Each stub's members list its images, so its new key is the
`identity-golden.tsv` row of its reference member. Edit each `[identity] key` from the
regenerated golden file. The folders are not renamed.

### 14.8 EEC-V groups (interim, until EEC-V V3)

**Ended in EEC-V V3c (2026-11-25).** 8065 code has a scheme-3 key since V3b (the walk by banks,
`research/09-calibrations/strategy-identity.md` §7), so each group became a stub ledger with
that key, its `code.sig` (`[identity] signature`) and its group id in `[identity] aliases`
(`research/09-calibrations/tools/strategy-catalog/eecv_ledgers.py`). Where a group's members give
several keys (CDAN4 9, CCAQA 2), each other key has its own `<GROUP>-<key8>` ledger with its
images moved beside it (the group's `MOVED.tsv`); those ledgers have no `[catalogue]`, and the
catalogue joins them to the group's row by the alias. A library holds no group file any more; the
parser keeps the form below to read an old `<stem>.group.toml` beside a ROM, which the app
converts on open (§14.12, D11 of the EEC-V build plan). The rest of this section is the record of
the interim form.

8065 code has no scheme-3 identity yet, so the EEC-V groups of the catalogue (8 at the import, 14
since 2026-11-23, 15 since 2026-11-25) have no key.
**Decision: an interim file the loader accepts but never matches to an image.**

- **File:** `research/09-calibrations/<NAME>/group.toml`, beside where the ledger will go. `<NAME>`
  is the group's strategy name (`CDAN4`, `NGICA`, `RZASA`, …), and it must equal
  `identity.strategy`. A folder with both `ledger.toml` and `group.toml` is refused.
- **Form:** `schema = "ledger/1"` and the ledger syntax, with these differences:
  - `[identity]` has `group = "eecv-<NAME>"` in place of `key`, plus `strategy`, `short_name`,
    `label` and `src`. It has no `name`, `signature` or `reference`.
  - A group has no key to fall back on, so its folder, `strategy` and `short_name` are the
    group's name even when `[catalogue] strategy_name` is INFERENCE (NGICA: the VID text
    `NGICA2Z.HEX` read as strategy NGICA plus calibration 2Z). The identity then takes that
    label: `label` is the `strategy_name` label (FACT or INFERENCE). The `src` names the census
    for the grouping (S-EVC, `emulator/docs/plans/evidence/eec-v/scan-all.txt`) and the VID text
    for the name (S-ROM), never the generated catalogue page.
  - `[members.<id>]` has `catch` (optional), `image`, `size`, `sha256` (required), `label` and
    `src`. `calibration`, `fingerprint` and `definition_checked` are refused, because identity on
    8065 code is EEC-V V3.
  - `[sources]`, `[application.*]`, `[features]` and `[catalogue]` are as in a ledger.
  - Every other section is refused, `[profile]` included, with "an EEC-V group file holds
    identity, members, sources, application, features and catalogue only (EEC-V V3 gives it a
    key)".
- **Held apart.** `Registry::load_dir` reads `<root>/*/group.toml` into `Registry::groups`, a
  separate list. `by_key`, `match_image`, `list_with`, `cal_ledgers` and the refusal texts read
  `ledgers` only, so a group cannot be matched or gate anything, by construction. Two groups with
  one `group` id are refused, naming both files. An empty registry has no groups.
- **When V3 gives keys:** rename the file to `ledger.toml`, replace `group` with `key`, add
  `reference`, add `calibration`, `fingerprint` and `definition_checked` to the members, and add
  `[profile] capabilities = []`.

### 14.9 Session commands: `strategies` and `strategy`

They are queries: they need no image, they are allowed before and after `load`, and they are not
logged.
- They are not `session::Command` variants, for the reason in §1.3 step 2.
- `eec-bench` answers them from a third table, `STRATEGY_COMMANDS`, which `help` lists under
  `strategy_commands`. `ledger_commands` stays `["ledgers", "ledger"]`.
- Both read the session's registry: the one `ledgers {dir}` (or a front end's default folder)
  loaded, else none.

**Fact JSON.** Every Form D fact is written `{ "v", "label", "src", "note" }`, with `null` for an
absent key.

**`strategies`** takes no fields. It responds with `{ "strategies": [ … ] }`: the ledgers in
registry order, then the groups. Each item:

| Field | Value |
|---|---|
| `key` | the strategy key (`"v3-…"`), or the group id (`"eecv-…"`) |
| `form` | `"ledger"` or `"group"` |
| `strategy`, `short_name` | `identity` |
| `family` | `[catalogue] family`, or `null` |
| `source`, `origin` | as in `ledgers` (`origin` is `"library"` for a group) |
| `capabilities` | names in `Capability::ALL` order (`[]` for a stub or a group) |
| `members` | the number of members |
| `summary` | the first application's `summary`, or `null` |
| `vehicle`, `years` | the first application's facts, or `null` |
| `cylinders`, `ignition` | `[features]` facts, or `null` |

**`strategy`** takes `key` (required: a strategy key or a group id). It refuses an unknown one with
"no strategy <key> in the session's ledgers". It responds with:

| Field | Value |
|---|---|
| `key`, `form`, `strategy`, `short_name`, `source`, `origin`, `capabilities` | as in `strategies` |
| `name` | `identity.name`, or `null` |
| `identity` | `{ "label", "src" }` |
| `reference` | the reference member's id, or `null` for a group |
| `members` | `[{ "id", "catch", "image", "size", "sha256", "calibration", "fingerprint", "definition_checked", "label", "src", "field_labels" }]`, file order; absent keys `null`; `"definition_differs": true` follows `definition_checked` only on a member that sets it (§4.2) |
| `applications` | `[{ "id", "members", "summary", "note", "facts": { "<key>": fact, … } }]`, file order. `members` is the list as written, or every member id when the key is absent. `facts` holds the keys of §14.3 present in the file, in file order, `engine` included. |
| `features` | `{ "<key>": fact }`, file order |
| `catalogue` | `{ "family", "row", "section", "strategy_name", "catch_codes", "emulator_support", "census", "notes", "per_catch" }` (facts as fact JSON, absent keys `null`) |
| `sources` | `[["S-ID", "citation"]]`, file order |
| `conflicts` | as in `ledger` |

### 14.10 Import and generation (`research/09-calibrations/tools/strategy-catalog/`)

- `import.py` reads `data.py`, `sources.py`, `identity-golden.tsv` and `roms/public/catalog.tsv`.
  It writes:
  - a stub ledger for each EEC-IV key except GUFB;
  - the new sections into the GUFB ledger, between two marker comments, leaving the rest of the
    file as it was;
  - a group file for each EEC-V group.

  It refuses to overwrite an existing stub, group file or GUFB block unless given `--force`. After
  the import the ledgers are the source, so `--force` is only for redoing the import itself.
- `gen.py` reads only the ledgers, the group files, `sources.py` (the source table), `codes.py`
  (the catch-code rule of §14.7) and `tail.md` (the closing sections). It writes
  `strategy-catalog.md` and `strategy-catalog.tsv`. The TSV is kept, with the same columns. It
  refuses a member `catch` that the strategy's `catch_codes` cell does not list.
- `gen.py <repo> --check` writes nothing. It exits 1, naming each file, when the committed
  `strategy-catalog.md` or `.tsv` differs from what the ledgers give. Test E8 runs it, so a ledger
  edit without regeneration fails `cargo test`.
- `check_tsv.py` is unchanged.

### 14.11 Tests

| Id | Test | What it proves | Mutation that must fail it |
|---|---|---|---|
| E1 | `stub_and_group_forms_parse` (`tests/ledger_format.rs`) | a hand-written stub parses with zero capabilities, every profile `Option` `None`, no definition and no signature; a group file parses into a group | make the walker require `signature` again |
| E2 | `description_refusals_name_the_line_and_field`, `load_dir_refuses_a_ledger_and_a_group_in_one_folder` (`tests/ledger_format.rs`) | one case each: bad fact label; FACT fact without `v` or `src`; a `src` naming no `[sources]` key; UNKNOWN fact with `v`; CONFLICT `v` without `" \| "`; unknown fact key; a bare value for a fact; application without `vehicle` or `summary`; unknown application key; application `members` naming no member, naming one twice, or empty; bad `engine` id; unknown `[features]` key; `[catalogue]` bad `family`, `row` or `section`, or no `strategy_name`; a capability declared with no `signature`; a catch code that is not letters and digits; a group file with `[profile]`, a definition section, `key`, a wrong `group` id, a member `calibration` or no member `sha256`; a ledger with `group`; a folder holding both files; two groups with one id | drop one rule |
| E3 | `stub_ledger_matches_the_golden` (`tests/ledger_format.rs`) | the `strategy` response for the stub fixture `tests/data/ledgers/CBAZA/ledger.toml` (a frozen copy of the imported CBAZA stub; `CCAQA/group.toml` beside it is the group fixture) equals `tests/data/strategy-cbaza.txt`, one `path = value` line per leaf | change one fact in the fixture |
| E4 | `strategy_commands_answer_without_an_image` (`tests/ledger_gufb.rs`) | `strategies` lists GUFB with its built-in registry, and the directory's stubs and groups when loaded; `strategy` gives the detail and refuses an unknown key | drop the groups from `strategies` |
| E5 | `catalogue_ledgers_load` (`tests/ledger_catalogue.rs`) | `Registry::load_dir("research/09-calibrations")` loads; it holds the 53 EEC-IV keys of `identity-golden.tsv` and the 15 groups; GUFB's capabilities and profile equal the built-in ledger's; no other ledger declares a capability, except `dcl` on X1L (`b35a6967`) and CBAZA (dcl part 2) | add a capability to one stub, or `dcl` to a third |
| E6 | `stubs_change_no_gate` (`tests/ledger_catalogue.rs`, corpus) | for A9L2, A9P, LA3 and P3M, `info.definition_match` and every gated command's refusal under the directory registry equal those under the built-in registry, and `info.ledger` names the stub (the `dcl_*` refusals differ by construction: the directory's list names X1L and CBAZA; `tests/dcl_session.rs` pins them) | let a verified stub suppress the related search |
| E7 | `strategy_requests_through_json` (`bench/tests/bench_a9l.rs`) | `help` lists `strategy_commands`; `strategies` and `strategy` answer over JSON before any `load` and are not logged | log `strategy` |
| E8 | `catalogue_is_generated_from_the_ledgers` (`tests/ledger_catalogue.rs`) | `gen.py --check` passes: the committed catalogue is what the ledgers give, and every member `catch` is a code its `catch_codes` cell lists. It needs python3 3.11 or later (tomllib); without it the test fails, it is not skipped | change one application fact (CBAZA `years`) or one member `catch` (CBAZA `ZA0` to `ZA1`) without regenerating |

### 14.12 Base ledgers written beside a ROM (2026-11-23)

`library::write_ledger_for` writes a ledger beside a ROM file, for an image the library does not
know or knows only by its strategy. eec-bench's `ledger_write` and `eec-run --write-ledger` call
it; nothing writes one without an explicit request (the UI's open-ROM flow is
`ledger-beside-rom.md` U6). `library::base_ledger` and `library::extends_ledger` make the text
(pure functions of the image's bytes and file name); `library::write_beside` writes it.

**Files.** For an image `S.bin`, in its own folder:
- `S.ledger.toml` and `S.code.sig`: a base ledger (of an 8065 image too since EEC-V V3c, keyed by
  the walk by banks);
- `S.ledger.toml`: an extends ledger (§4.21) of a library ledger with the image's key.

Before EEC-V V3c an 8065 image got `S.group.toml` (a group-style base file, or an extends file of
an EEC-V group). Such an old file is converted when the app opens the ROM
(`library::convert_beside_group`): when there is no `S.ledger.toml` and no `S.group.toml.old`, it
writes `S.ledger.toml` (an extends file when the image's key names a library ledger; else a base
ledger with `S.code.sig`, the old group id as an alias, and the old file's `[sources]`,
`[application.*]`, `[features]` and `[catalogue]` kept) and renames the old file
`S.group.toml.old`, never deleting or overwriting it. With `S.group.toml.old` already there,
nothing is converted and the group file is read as a group, as before.

The signature is written before the ledger, so a ledger never names a missing signature. A file
that is already there is never overwritten: nothing is written then. A ledger is "already beside"
the image when `S.ledger.toml` or `S.group.toml` exists, or a shared `ledger.toml` or `group.toml`
in its folder (or in the strategy folder above a `roms/` folder) names it by key or member sha256.
A shared file of another strategy is passed over. A folder that cannot be written is reported
(`WriteError::ReadOnly`).

**What a base ledger holds** (every value from the bytes, label FACT unless said):

| Entry | Source |
|---|---|
| `[identity] key` | `identity::identify` (scheme 3 for 8061 code, 4 for 8065 code since 2026-11-29: `strategy-identity.md` §7.1) |
| `strategy`, `short_name` | the key's first 8 hex digits (§14.7 rule 3) |
| `signature = "S.code.sig"` | `CodeSignature::of`, named after `strategy` |
| `reference` | the one member |
| member id | the file stem, lower case, other characters `-`, starting with a letter (`image-` is put before a digit); in an extends file, `-2`, `-3`… when the parent has the id |
| member `image`, `size`, `sha256`, `calibration`, `fingerprint` | the file and its identity; `definition_checked = false`; no `catch` (no catalogue confirms the stem) |
| `[application.all]` | `summary = "UNKNOWN"`, `vehicle` UNKNOWN: vehicle facts are not in the ROM |
| `[features] processor`, `banks` | `image::classify` (`banks = "1 (32 KB image)"`, as the catalogue writes it) |
| `[features] checksum` | 8061: the A9L-style table's range and address (`2000-9ffe @7826 sums to zero`) or `table not found`; 8065: `image::code_checksum` under the detected bank order, with its ranges |
| `[features] lookups` | `tables::find_hooks` (§14.4) |
| `[profile] capabilities = []` | |

- **No `ignition`.** The ignition selector byte is decided by the ROM, so it is never written
  UNKNOWN. No pattern finds it in every strategy without strategy-specific input: the
  2026-11-19 scan located each type byte by hand through a base register (`[Rf6+2]` on ANTI,
  `[Rfe+2]` on ANY1), the GUFB family has a different guard (`cmpb R0,[Rf8+19]`), and CZAW0 has
  none (`research/09-calibrations/ignition-by-strategy.md`). So the key is left out.
- **No table or curve entries** (§4.20 stands). A commented block at the end lists the 2-D table
  lookups the walk reaches, found without a run (`details::static_table_calls`): each call and
  the routine entry it calls, the table address and column count where the nearest instruction
  before the call that writes them loads an immediate (`ldw R38,9bf0`, `ldzbw R34,a`), and otherwise the instruction that forms the address from a base
  register (`ad3w R38,Rfc,172`), whose value is not known without a run. A table in RAM (A9L's
  KAM cells at 0x0040) is marked so.
- **No `[catalogue]`** (optional in the loader).

**An 8065 image** gets a group-style file (§14.8): `group = "eecv-<first 8 hex of sha256>"`,
`strategy` the same 8 hex, `short_name` the file stem when it is ASCII letters and digits (else
the 8 hex), one member (`image`, `size`, `sha256`), `[application.all]` as above, and
`[features] processor`, `banks` and `checksum`. 8065 code has no key, so there is no signature.

**An extends ledger** (§4.21) holds `extends` (the parent's key or group id), `label = "FACT"`, a
`src` saying how the image matched, and the image's one member in the parent's form.

**Refused (nothing is written):** an image that does not load, an 8061 image whose identity
verdict is not ok (an extends ledger is still written for one whose key a library ledger has, as
`match_image` matches P3M), and an image whose ledger is already beside it.

**Filling a base ledger.** The bench's `undefined` and `lookup_details` give the tables and
curves a run reads, with their call sites and a ledger entry template; `poke_cal` A/B runs show
what a cell drives. Entries go into the base ledger by hand (or by an agent), with their labels,
and a profile capability once its entries are there (§6). `bench/README.md` has a walk-through.
