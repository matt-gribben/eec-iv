# Plan: calibration editor (scalars, flags, tables, curves and raw bytes; save the edited image)

**Status:** planned 2026-11-30. Nothing here is built. Two requirements are decided by the owner
(2026-11-30) and are not open questions:

1. **Any value is editable:** ledger scalars and flags, tables and curves, and calibration bytes
   or words with no ledger entry, edited raw from the Hex window.
2. **File > Save and File > Save As…** write the edited image (§7).

**Scope:** `eec-emu` core (a typed edit layer over `PokeCal`), `eec-bench` (the same commands),
`eec-ui` (Instruments, the Hex window, the File menu). It is the UI half of
[definition-workbench.md](./definition-workbench.md) phase 5 (Remap) and supplies the "edits
through the remap layer" that [analysis-workbench.md](./analysis-workbench.md) HX1 left out.
[strategy-compare.md](./strategy-compare.md) CMP3 (copy across two images) builds on it.

## Goal

The owner asked: "Where can I change a loaded strategy's constants, like the number of
cylinders, PATS, auto gearbox on/off?" Today the answer is "only with `poke_cal` in
`eec-bench`". After this plan:

- Every calibration value the ledger defines can be changed in engineering units in Instruments,
  and every other byte of the image can be changed raw in the Hex window.
- The running module is seen to follow the edit, and the tool says whether the strategy has read
  the changed bytes yet.
- Every change is listed, can be undone or reverted, and is saved to a `.bin` with its checksum
  handled.

Under AGENTS.md's simulation rule this is the allowed kind of calibration edit: the edit is the
subject, a tuner's change that the module is then seen to follow. Nothing in this plan edits the
image to make a check pass.

## The three places a "constant" lives

The owner's three examples sit in three different places. The UI must keep them apart, because
changing one does not change the others.

| What | Where it is | Changed in |
|---|---|---|
| The strategy's own constant (PATS switch, gearbox type, PIPs per cycle) | A byte or word of the image | This editor |
| The simulated engine and car (cylinders, gearbox, the key's transponder) | The plant's engine and vehicle files, the key | Vehicle tab (as today) |
| A host route that stands in for missing hardware (PATS route "switch") | Host patches the session lays over the ROM | Vehicle tab (as today) |

Consequences:

- Editing the strategy's cylinder or gearbox constant does not change the plant. A module told
  it has six cylinders on an eight-cylinder plant misbehaves, as it would in a car. That is
  correct and is not smoothed over.
- FACT (`src/session/mod.rs` `lay_pats_route`, `current_image`): the PATS "switch" route patches
  the switch byte on the bus and the export writes the image's own byte under it. The editor
  shows and edits **the image's byte** (edits already run with the patches lifted,
  `patches_lifted`), and marks the row when a host patch is laid over it, so the user sees both
  "the tune says 1" and "the host route holds it at 0".
- Not every strategy has the constant asked for. FACT (ledgers, 2026-11-30): RUTH defines
  `pats_enable` (1:0x2067) and `gearbox_type` (1:0x36F4); GUFB has `pipsc` (PIPs per cycle,
  0x9E61) and no separate cylinder-count scalar; stub ledgers define none. The editor never
  invents a row: what the ledger does not define is reachable raw in the Hex window, and
  defining it is ledger work under the research rule.

## Already in place (2026-11-30)

- FACT (`src/session/command.rs`, `src/session/inspect.rs`): `PokeCal { addr, bytes }` writes ROM
  bytes and records a `CalEdit { addr, old, new }`; `Edits` lists them; `UndoEdits { last }` pops
  them; edits are carried across rebuilds and are part of a snapshot's state.
- FACT (`src/session/mod.rs` `current_image`): the image as loaded with the edits applied, in the
  loaded file's layout or the `Remap` order, byte-identical to the file when nothing was edited,
  with host patches left out.
- FACT (`src/session/inspect.rs` `fix_checksum`): `FixChecksum { at }` sets a word so the code
  checksum sums to zero. It refuses an 8061 image (`Not8065`): it knows only the 8065 sum loops.
- FACT (`src/session/data.rs` `image_checksum`): the image's own checksum is computed for both
  families (an 8061's `2000, end` table found at load; an 8065's sum loops), with the sum at
  load.
- FACT (`src/regions.rs`, analysis-workbench HX1): the region map classes every byte (code,
  inline arguments, vectors, header, jump cells, table, curve, scalar, flag, fill, unknown).
- FACT (`src/session/debugging.rs`): read heat counts reads per location while the tap is on.
- FACT (`src/ledger.rs`): `ScalarEntry` (addr, bank, region, width, signed, count, scale, unit,
  reference, fixed `value`, `xdf_title`, meta), `FlagEntry` (addr, bank, bit, reference),
  `TableDef` and `FuncDef` (group, scale, unit, decimals, axes). Scale is a single multiplier:
  there is no offset.
- FACT (UI): scalars and flags are shown read-only in Hex > Definition (`hexmodel::ledger_rows`).
  Instruments has Dashboard, Tables and Curves. The File menu has Open ROM… and the library
  items, no Save.
- FACT (grep, 2026-11-30): no ledger names a checksum correction word as such. RUTH's PATS
  profile names a `balance` word for its own patch; nothing else does.

## Binary Editor compared

EEC Analyzer's Binary Editor is the incumbent Ford tuning tool. What follows is read from its
product page and four screenshots (GUFB.xlsx on A9L.BIN), not from running it.

### Match it

| Binary Editor | Here |
|---|---|
| Scalar grid: PID, Parameter, Value, Units, sortable | The Constants tab's grid (§2), sortable and filterable |
| Category tree with scalars, functions and tables under each category | One group list shared by the Constants, Tables and Curves tabs (§2, §6 `group`) |
| Legend: units, max, min, resolution | The detail pane: unit, storage range, advisory range, resolution (the scale) |
| Description pane | The detail pane's `about` text (§6) |
| Compare against a second calibration | A compare column and overlay against a second image (§5) |
| Table axes link to their normalising functions | An axis label is a link to its curve (the ledger already holds the axis source) |
| Table and function graphs, base and compare overlay | The existing heat map and curve plot, with the saved image and the compare image overlaid |
| Import and export of a table or function | Copy and paste as tab-separated text (§3.4) |
| Counts (662 scalars, 97 functions, 27 tables) | Counts in each tab's header |

### Differ on purpose

| Binary Editor | Here | Why |
|---|---|---|
| Edits a file; the engine's reaction is seen only on a car with Quarterhorse or TwEECer hardware | Edits a running emulated module; the change is seen on the dashboard, plots and debugger at once | Our main strength, and the owner has no ECU hardware |
| A definition row is trusted as given | Every row carries its FACT / INFERENCE label and source; an INFERENCE name is marked | The research rule; a tuner should know which names are guesses |
| Lists every defined scalar, read or not | A Reads column from read heat: which constants the strategy reads in this run, and whether a changed one has been read since the edit | Tells the user why an edit "did nothing" (§4) |
| Fixed categories from the definition file's author | Optional `group` text per entry, from the ledger; ungrouped entries still listed | No category list in code |
| Definitions are Excel files or encrypted files | The ledger (TOML, in the open, beside the ROM); imports are labelled proposals | AGENTS.md; we never read or write encrypted definitions |
| Only what the definition names can be edited | Any calibration byte, raw, from the Hex window; code is never editable (the region map decides what is code) | Owner requirement 1; code is a programmer's job, done outside the application (owner, D9) |
| Saves the whole file | Also keeps the edit list: undo, revert per item, a patch that can be applied to another calibration of the same strategy (§5) | The edit list already exists in the core |
| Checksum handled inside the tool | Fixed only at a word the ledger names with evidence, proved by the strategy's own checksum routine; otherwise a clear warning | Research rule: no checksum fix by assumption |
| One address space | Banked 8065 addresses (`1:0x2067`) everywhere | EEC-V |
| "Auto Tune MAF" from datalogs | Not in this plan | It is a tuning method, not an editor; a later plan can build it on routines |

### Must not copy

- Its definition content (PIDs, descriptions, limits) compiled into the tool. A user may import a
  definition file they hold; nothing is shipped inside a binary.
- Encrypted or licensed definitions, and hardware-keyed features.
- A value range or category taken as true because a definition file says so. Imported metadata
  is INFERENCE with the file as its source until traced.
- Planning around live hardware.

## Design

### 1. One edit layer in the core

All front ends use one typed layer (AGENTS.md: single source of truth). The UI does not compute
bytes.

- **Module** `src/caledit.rs`, driven by session commands:
  - `SetCal { target, value }` resolves a target to bytes and applies them through `poke_cal`.
    It refuses code, with no override (D9).
  - `RevertCal { target }` writes the baseline bytes back over a target's range, as a new edit
    (the log stays linear and replays).
  - `Edits` gains a **net view**: the ranges where the ROM differs from the baseline, grouped by
    region and ledger entry, each with old and new raw and engineering values. The existing
    stack view stays.
  - `UndoEdits` works on **groups**: one user action (a paste of 30 cells) is one undo step.
    `CalEdit` gains a group number.
  - `Rebase` makes the current bytes the baseline after a save (§7.4).
- **Targets:** `Scalar { id, index }`, `Flag { id }`, `TableCell { id, row, col }` (and a
  rectangle of cells), `CurvePoint { id, index, x | y }`, `Raw { addr, width, signed, scale }`,
  `Bytes { addr, bytes }`. An undefined table or curve found by lookup is addressed by its
  address and the layout the lookup record holds.
- **Values:** `Eng(f64)`, `Raw(i64)`, `Named(String)` (an enumeration name, §6).
- **Errors** are a typed enum (`CalEditError`): out of storage range (with the range), no
  address (a `value`-only scalar), code (not editable here), order broken (curve X), unknown
  entry, not in the image. No `Result<_, String>`.
- **Baseline** is the image as loaded (`Image::bytes`), until a save rebases it.
- `PokeCal` itself is unchanged, so saved command logs replay.

### 2. Where it lives in the UI

> **Superseded (owner, 2026-11-30):** the editor's views are top-level tabs of the main window
> (Constants, Edits, Tables, Curves), not Instruments tabs; see D1 and `workspace-tabs.md`. The
> layouts below still describe each view.

**Recommendation: a Constants tab in Instruments, beside Tables and Curves, plus an Edits tab.**
Tables and Curves become editable in place. The Hex window gets raw editing. One window per job
is kept: Instruments is "the calibration in units", Hex is "the bytes".

Instruments tabs: Dashboard, **Constants**, Tables, Curves, **Edits**.

**Constants tab layout** (three panes, as Tables has a list and a view):

- **Left: groups.** "All", then each `group` the ledger's scalars and flags name, then
  "Ungrouped". Counts beside each. The same group names filter the Tables and Curves lists, so
  one group shows its scalars, tables and curves across the three tabs. (A single tree holding
  all three kinds, as Binary Editor has, is the alternative; see decision D1.)
- **Middle: the grid.** Columns: marker, Name, Value, Unit, Saved, Reference, Reads, Address,
  label. A filter field (name, id or address), "Changed only" and "Read only" toggles, sortable
  columns.
  - Value is the editable cell: a number field, a switch for a flag, a drop-down for an
    enumeration.
  - Saved is the value in the file (the baseline); Reference is the ledger's `reference` value
    of the reference member. Both are shown only where they differ from Value.
  - A scalar with `count` above 1 is one row that expands to its values.
  - A scalar with a fixed `value` and no address is listed read-only.
- **Right: detail.** Name and id, `about` text, storage ("byte, unsigned, ×0.25"), storage
  range, advisory range, resolution, enumeration names, the label and source (the source path in
  a tooltip only, per the UI rules), the readers when the ledger's `src` lists them, buttons
  Revert and "Show in Hex".

**Edits tab:** the net view. One row per changed entry or raw range: name or address, saved
value, value now, a Revert button; Revert all; Undo; the checksum state (§7.2); Save. This is
the tune as a diff, on one screen.

**Hex window:**

- Definition tab: values stay, with the same changed marker; a row's value is editable with the
  same control, so there is one editor component, used in both windows.
- Inspector tab: each reading of the selection (byte, signed byte, word, signed word, and the
  scaled value) becomes an edit field (§3.6).
- Changed bytes are drawn in the "changed" colour (ui-polish: yellow) in the hex and decoded
  columns and in the overview strip.

**Gates:** the Constants tab follows the `definition` capability like Tables. With no scalars and
flags in the ledger it is disabled with the standard tooltip; raw editing in Hex needs only a
loaded image. Nothing is gated by a strategy name.

### 3. Editing model

#### 3.1 Number entry

- Engineering value to raw: `raw = round(value / scale)`, half away from zero; a missing scale
  is 1. A field also accepts a raw entry (`0x1F` or `#31`).
- Storage range comes from width and sign: byte 0 to 255 or −128 to 127, word 0 to 65535 or
  −32768 to 32767, times the scale.
- **Outside the storage range: refused**, the field shows the limit, nothing is written. A
  silent clamp writes a value the user did not type (decision D3).
- Outside the advisory `min`/`max` (§6): accepted, the row is marked amber. The limits are a
  definition author's advice, often INFERENCE, and the tune is the user's.
- After a commit the field shows the value **read back from the ROM**, so 14.7 at ×0.25 reads
  14.75. What is shown is always what is stored.
- Words are little-endian (FACT: `ScalarEntry::value_in`).
- There is no offset in the ledger's scale. If a traced scalar needs one, `offset` is added to
  the ledger format then, generically; it is not added on speculation.

#### 3.2 Flags

A switch. The core reads the byte, changes the one bit and writes the byte, as one edit. A
calibration flag is state the user owns, so a switch is the right control under the "driven
values are indicators" rule.

#### 3.3 Enumerations

Where the ledger gives value names (§6 `values`), the cell is a drop-down of the names plus
"Other…" for a raw number. A value now in the ROM with no name is shown as its number. The
names of values are evidence like any other: each has its own label.

#### 3.4 Tables

In the existing heat map: click a cell and type; arrow keys move; a rectangle selection takes
"set to", "add", "multiply by" and "interpolate between the corners"; copy and paste as
tab-separated text. Cells are bytes (FACT: `TableDef`). The live position marker stays, so the
user edits the cell the engine is in. The saved and compare values are an overlay toggle.

The axes are not cells of the table: an axis label links to its normalising curve, where the
breakpoints are edited.

#### 3.5 Curves

Edit X or Y of a point in the pair list, or drag a point's Y on the plot. FACT
(ledger-format.md §4.6): pairs are stored X descending. An edit that breaks the order is refused
(`OrderBroken`), because the lookup routine's search depends on it. UNKNOWN: what each family's
routine does with unordered or duplicate X, and whether the first or last pair is a required
sentinel; trace it in the lookup routines before CE4 relaxes or tightens this rule.

#### 3.6 Raw edits in the Hex window

- A one-byte or two-byte selection: edit as byte, signed byte, word or signed word, with an
  optional scale typed in the Inspector (the Find tab already takes scale, width and sign).
- A longer selection: "Fill with", and paste of hex bytes, bounded by the session's `MAX_BYTES`
  per edit.
- An edit inside a ledger entry marks that entry changed in Instruments: there is one ROM and
  one edit list.
- RAM is not calibration. `write_ram` stays a debugger action; it is not listed in Edits and is
  not saved.

#### 3.7 Markers

| Marker | Meaning | Source |
|---|---|---|
| Changed (yellow) | Differs from the file as loaded or last saved | ROM against baseline |
| Reference differs | Differs from the ledger's reference member | The entry's `reference`; tables have none today, so tables use the compare image |
| Over limits (amber) | Outside the advisory `min`/`max` | §6 |
| Not read since edit | The strategy has not read the changed bytes | Read heat, §4 |
| ~~INFERENCE~~ | Not shown: evidence is shown in the Authoring tab only (owner, 2026-11-30, the existing UI rule); the core's `ConstantRow::label` carries it for that tab | `label`, `field_labels` |
| Host patch | A host route holds this byte on the bus | `host_patches` |

#### 3.8 Undo and revert

- Undo (Cmd-Z in Instruments and Hex) undoes the last group. Redo is decision D6.
- Revert on a row writes the baseline bytes back; Revert all does so for every net change.
- Undo history survives a save (§7.4).

### 4. While the engine runs

**Edits apply at once, while running.** The bytes change in the ROM between two instructions.

What is realistic:

- FACT (the EEC-IV and EEC-V hardware in `research/`): the calibration is in ROM or flash; a
  stock module cannot have it changed while running.
- From the Binary Editor page (cited, not confirmed here): live tuning exists on real modules
  through a memory emulator on the service port (Quarterhorse, TwEECer). A live edit in this
  tool models that case. INFERENCE: such hardware changes bytes between the module's reads much
  as `PokeCal` does; whether it can tear a two-byte value is UNKNOWN. Ours cannot: an edit is
  whole between instructions.
- Whether the engine follows at once depends on the strategy, and the tool measures it instead
  of guessing: a constant read every background pass takes effect at once; one copied to RAM at
  start-up takes effect at the next key cycle. With read heat on, each changed entry shows
  whether it has been **read since the edit**. The Edits tab has a Key cycle button beside the
  entries not read. The tool never resets or cycles the key by itself.
- Read heat costs speed (the tap is installed only while it is on). It turns on with the first
  edit and can be turned off (decision D5).
- **Checksum while running:** a strategy that sums its ROM will see a changed sum and may set
  its ROM fault. That is what the module would do, and it is not hidden. "Fix checksum" (§7.2)
  is available at any time where the ledger names the word.
- Closed-loop fuel and adaptive trims can cancel a fuel edit (definition-workbench §3). The
  editor does not hide that either; it is visible on the dashboard.
- Snapshots carry the edits of their moment (FACT: `State.edits`). Restoring one brings its ROM
  back, and the markers follow because they are computed from ROM against baseline.

### 5. Compare and patches

- **Compare image:** File > Compare with… loads a second `.bin` as bytes (not a second running
  session). Where it has the same strategy key, every entry is compared by address: a Compare
  column in the grid, an overlay on tables and curves, "Changed against compare" as a filter,
  and "Copy from compare" per entry or selection, which is an ordinary edit. A different
  strategy key disables it with a tooltip; relocating entries between strategies is
  strategy-compare CMP2 and CMP3.
- **Patch file:** the net edits as text (`addr`, old bytes, new bytes, the entry id where
  there is one), written beside the ROM. Applying one checks the old bytes and lists the
  mismatches instead of writing over them. This carries a tune between calibrations of one
  strategy. Its format should be the one [ghost-cam-patch-lab.md](./ghost-cam-patch-lab.md)
  settles on, not a second format.

### 6. Ledger schema additions

All optional. All generic. Each is evidence under the research rule, so each can carry its own
label through the existing `field_labels`. A ledger with none of them works as today.

| Key | On | Type | Meaning |
|---|---|---|---|
| `group` | scalar, flag | string | Display group. Tables and curves have `group` today as a fixed four-value enum (`tables::Group`); widen it to the same free text in the same step |
| `about` | scalar, flag, table, function | string | What the strategy does with it, a sentence or two (the key `[ram].bits` already uses). `note` stays the long research note |
| `min`, `max` | scalar, table, function Y | number, engineering units | Advisory range. Never enforced; the storage range is |
| `decimals` | scalar | integer | Display digits (tables have it) |
| `values` | scalar | array of `{ raw, name, about, label, src }`, or `{ from, to, name, … }` for a range | Enumeration names. RUTH's `gearbox_type` needs ranges: its source gives 0, 1 to 2, up to 4, 6 and more |
| `on`, `off` | flag | string | What set and clear mean, when it is not obvious from the name |
| `[checksum] fix` | ledger | address, with `label` and `src` | The correction word (FIXSUM) that `FixChecksum` may set |

Not added: a resolution key (it is the scale), a strategy-specific category list, an `offset`
(§3.1).

Before choosing key names, check ledger-format.md §4.18 (reserved names) and add these to §4.7,
§4.8 and the parser's bounded checks.

**How they are sourced, without hardcoding a strategy:**

1. **Traced** (the normal route): a value's meaning comes from the code that reads it. RUTH's
   `pats_enable` (01 = on; three readers) and `gearbox_type` are already traced in their `src`;
   writing their `values` is transcription of that evidence.
2. **Imported as a proposal:** an importer (a tool under `research/…/tools/`, and the
   definition-workbench phase 4b XDF path) reads a public TunerPro XDF, or a definition
   spreadsheet the user supplies, and proposes `group`, `about`, `min`, `max` and `values` for
   entries matched by address. Each imported field is labelled INFERENCE with the file as `src`.
   It never creates an address, width or scale as FACT: definition-workbench's rule stands (XDF
   is a cross-check, never a source).
3. **User ledger beside the ROM:** a user's own additions go in the ledger beside their image
   (ledger-beside-rom), through the Authoring window. Nothing is compiled in.

Third-party definition content may be kept anywhere, `research/` included, as an import source
(owner, Q3); the importer reads it from wherever it is.

### 7. Saving

#### 7.1 Menu

- **File > Save** (Cmd-S) and **File > Save As…** (Shift-Cmd-S), after Open ROM…. Both are
  disabled with no image; Save is disabled when nothing is unsaved.
- **Save** asks first: "Save the edits as a new file?" **Yes** (the default) opens the file
  picker and writes a new file; **No** overwrites the loaded file in place; Cancel writes
  nothing. When the loaded file's sha256 is a ledger member (a known stock image), the question
  says so. Overwrite writes to a temporary file and renames it over the original; no backup is
  kept (owner, D7).
- **Save As…** always opens the file picker and writes a new file.

Definition-workbench's principle "never touch the source image" becomes "never without asking,
and never by default": the question offers a new file first.

#### 7.2 What is written

- `Session::current_image`: the loaded bytes with the edits, in the loaded file's layout and
  size; for a multi-bank 8065 image, in the file's own bank order, or the `Remap` order in
  force. Bytes above the checksummed range are kept as loaded. Host patches are not written. An
  image with no edits saves byte-identical.
- **Checksum**, decided before the write and shown in the save dialog:

  | Case | Action |
  |---|---|
  | Sum unchanged from load | Nothing to do |
  | Sum changed, ledger names `[checksum] fix` | "Fix checksum" is ticked by default: `FixChecksum` at that word, as the last edit, then the sum is recomputed and must equal the sum at load |
  | Sum changed, no fix word | A warning: the module's own ROM check will fail on this file; where the ledger's code table names the code that check sets, it is named. Buttons: Save anyway, Cancel |
  | The image has no checksum rule found | No claim either way; the dialog shows `--` for the checksum |

- `FixChecksum` must first be extended to the 8061 table rule, which `image_checksum` already
  computes. The correction word of each strategy is traced in its ROM (where the word is, that
  the sum covers it, that no code reads it for another purpose) and written to `[checksum]`
  with evidence. The session never chooses the word.
- An expert can still fix at a word they select in Hex > Data. That is their choice and appears
  in Edits like any edit.
- **Code is never changed by the editor (D9),** so a saved image keeps its strategy id and its
  ledger still applies by key (FACT, identity scheme: the strategy id is a hash of the reached
  program). Whether the checksum word counts toward the id is Q2.

#### 7.3 Session side

The front end writes the file; the core stays free of the picker. A `save_image` command in the
session log records the path as given and the sha256 of the bytes written, then rebases. In
`eec-bench` the same command writes the file.

#### 7.4 After a save

- **Path:** the saved file becomes the loaded image's path, for Save As and for overwrite, as in
  any editor. The window title and the library's "open" mark follow.
- **Machine:** not reset. The engine keeps running on the same ROM bytes.
- **Baseline:** rebased to the bytes written. The net view is empty; every "Changed" marker
  clears. "Reference differs" markers stay, since the ledger's reference has not changed.
- **Undo history:** kept. Undoing past the save point makes the image differ from the new
  baseline, so it is unsaved again. No special case: markers are always ROM against baseline.
- **Identity:** the calibration id is recomputed for the new bytes. The strategy key is
  unchanged unless code was edited. The saved file is not a ledger member, and the identity card
  already shows a non-member calibration.
- **Ledger:** when the ledger was found beside the old file and the new file is in another
  folder, the running session keeps its ledger; the next load of the new file resolves by key
  from the library folders. Whether Save As also copies the beside-ROM ledger is Q5.
- **Compare image and patch file:** unchanged.

#### 7.5 Unsaved state

- The title shows the file name with the platform's edited-document state
  (`Window::set_window_edited`) and "name.bin, edited" as text.
- The Edits tab label carries the count of net changes in a fixed-width slot.
- Open ROM…, opening from the library, Close window and Quit with unsaved edits ask: Save /
  Discard / Cancel. The headless shot harness and `eec-bench` never prompt.
- Unsaved edits are not kept across a quit (Q6).

### 8. Safety and provenance

- **An edit is a FACT about the edited image:** the bytes are what they are. What is INFERENCE
  is what the bytes mean. So a row whose entry or name is INFERENCE shows the label in the grid,
  not only in a tooltip, and the detail pane gives its source. A user changing an INFERENCE-named
  constant knows the name is a reasoned guess.
- **Code is not editable in the application (owner, D9).** Changing the strategy's program is a
  programmer's job, done outside the application. `SetCal` refuses a target whose bytes are code,
  inline arguments, vectors, header or jump cells in the region map, and a scalar with
  `region = "code"` (an immediate inside an instruction), with no override. Such rows are shown
  read-only with the reason in their tooltip; the Hex Inspector shows code bytes without an edit
  field. (`eec-bench`'s raw `poke_cal` for research is outside the application and unchanged.)
- **Unknown bytes** (no ledger entry, not code) are editable raw: that is
  requirement 1. The Inspector shows the region class and the read count, so the user can see
  whether the strategy reads the byte at all.
- **Fill** is editable too; the checksum covers it.
- **Limits** on every boundary: `MAX_BYTES` per edit, a bounded paste, a bounded patch file and
  compare image size, bounded `values` arrays in the parser.
- **Nothing in the plant changes** when the calibration changes. If an edit stalls the engine,
  the engine stalls.

## Phases

Each phase ends with its tests green, the UI rules checked, and shots from the headless harness
read. Strategy fixtures (RUTH, A9L) are in test code only.

| Phase | Delivers | Needs | Proof |
|---|---|---|---|
| **CE0** Core edit layer | `caledit.rs`: targets, values, typed errors; `SetCal`, `RevertCal`; the net view and edit groups; the code refusal from the region map; `eec-bench` commands | none | Unit tests on generic fixtures: rounding at ×0.25, both signs and widths, refusal past the storage range, a flag changes one bit, a `count` scalar by index, a rectangle is one undo group, revert restores the baseline bytes, a code target is refused. A log with `set_cal` replays to the same ROM |
| **CE1** Constants and Edits tabs | The grid, groups pane (flat until CE3), detail pane, number and switch editors, markers for changed, reference, INFERENCE and host patch, Undo and Revert; Definition tab values share the editor | CE0 | RUTH: `pats_enable` set to 0, key cycle, and the module is seen to start with no transponder and no host route, where with 1 it cuts fuel (the edit is the subject of the test). A9L: a scalar edit shows in Edits and is undone. A stub ledger: the tab is disabled. Shots of the tab with one changed row |
| **CE2** Save | File > Save and Save As…, the dialogs, `save_image`, rebase, unsaved state in the title, the three prompts, the checksum warning; `FixChecksum` for the 8061 table rule; `[checksum] fix` in the ledger format | CE0 | An unedited save is byte-identical. An edited save reloads with the edit and an empty Edits tab. With a traced fix word the saved file's own checksum routine passes in the emulator (run it, do not just sum); without one the warning shows and the reloaded module is seen to fail its ROM check. An 8065 image remapped then saved reloads to the same banks. Undo after save marks the image unsaved |
| **CE3** Schema | `group`, `about`, `min`, `max`, `decimals`, `values`, `on`/`off`; drop-downs and amber limits; the groups pane filled; `tables::Group` widened to text; RUTH and GUFB entries filled from their existing traces | CE1 | Parser tests with bounds. RUTH's gearbox type shows its named values, each with its label; an unnamed raw value shows as a number. Ledgers without the keys load unchanged (goldens identical) |
| **CE4** Tables and curves | Cell and point editing, rectangle operations, copy and paste, the order rule for curve X (after its trace), saved overlay, axis links | CE0 | A spark cell under the live marker raised by 2°: the module's spark at that point follows by 2° on the dashboard (definition-workbench phase 3's probe, from the UI). Paste of a 10×8 block is one undo. An out-of-order X is refused |
| **CE5** Hex raw editing | Inspector edit fields, fill and paste, changed bytes drawn in hex and the overview strip; code shown without an edit field | CE0, CE2 | An undefined word edited raw appears in Edits by address. A byte inside a table edited in Hex marks that table's cell in Instruments. A code byte has no edit field and a `set_cal` on it is refused |
| **CE6** Read since edit | The Reads column and the "not read since edit" marker; Key cycle from Edits | CE1, read heat | A constant the strategy reads only at start-up shows "not read" until a key cycle, then read (pick it from a trace, in test data) |
| **CE7** Compare and patch | Compare image, compare column and overlays, copy from compare, patch export and apply | CE3, CE4 | Copying every differing entry from a second GUFB calibration gives its calibration bytes exactly, checksum word aside (CMP3's proof). A patch applied to another calibration lists mismatched old bytes and writes nothing over them |
| **CE8** Import of metadata | The proposal importer for XDF and user-supplied definition sheets | CE3, workbench 4b | Imported fields carry INFERENCE and the file as `src`; an import never changes an address, width or scale; disagreements with the ledger are listed |

CE0 to CE2 answer the owner's question end to end. CE3 to CE5 complete requirement 1.

## Owner decisions (2026-11-30)

| # | Decision | Decided |
|---|---|---|
| D1 | Where it lives | **Changed 2026-11-30:** not in Instruments, which stays as it is. The main window gets a tab strip above its toolbar: Emulator, Instruments, Tables, Curves, Constants, Edits, Hex, Authoring, each of which can be dragged out into a window of its own (`workspace-tabs.md`). Tables and Curves become tabs of their own, editable; Constants and Edits are new tabs. §2's Instruments placement is replaced by this |
| D2 | The tab's name | "Constants" (it lists the ledger's scalars and flags) |
| D3 | A value outside the storage range | Refuse and show the limit |
| D4 | Edits while running | Apply at once; show read-since-edit; never reset automatically |
| D5 | Read heat | Turns on with the first edit |
| D6 | Redo | Not in CE1; undo and revert only |
| D7 | Save | Save asks "save as a new file?": yes opens the picker, no overwrites the loaded file. No backup |
| D8 | Checksum fix | At save (and on demand) |
| D9 | Code bytes | Never editable in the application: a programmer changes code outside it. No unlock |
| D10 | Advisory limits | Warn only |
| Q6 | Unsaved edits across a quit | Not kept (the quit prompt asks to save) |

## Open questions

- **Q1 (trace):** each family's checksum correction word.
  - **GUFB: traced (2026-11-30), 0x200A.** `Do_Csum` (0x7844) sums 0x2000-0x9FFE. Nothing else
    reads the word, by static references or by read heat over KOEO, a start, a run, a WOT pull
    and KOER (`research/08-emulator-notes/checksum-fix-words.md`).
  - **RUTH:** open. Is the PATS profile's `balance` word fit to be the general fix word?
  - **Every other family:** open. Until a family is traced, saving warns.
- **Q2 (trace):** does the correction word count toward the strategy id or the calibration id?
  - **GUFB: answered (2026-11-30).** The strategy id is unchanged, so the ledger still applies;
    the calibration id changes (`tests/save_image.rs`).
  - **Other families:** to test when their word is traced.
- **Q3 (owner, answered):** third-party definition content may be kept anywhere, `research/`
  included.
- **Q4 (trace):** the lookup routines' behaviour on unordered curve X and their end sentinels
  (§3.5).
- **Q5 (owner):** should Save As copy a beside-ROM ledger next to the new file?
- **Q6 (owner, answered):** unsaved edits are not kept across a quit; the quit prompt asks to save.
- **Q7 (owner, answered):** the vehicle and engine definitions are independent of the strategy and
  never change with it. Editing the strategy's cylinder (or gearbox) constant leaves the plant's
  files and the Vehicle tab's choice as they are; the module then runs on a plant that differs
  from what it was told, as it would in a car (§ "The three places a constant lives").
- **Q8 (owner, answered):** a scalar with `region = "code"` is shown read-only; code is not
  editable in the application (D9).

## Status

**CE0 built (2026-11-30, branch `ce0-cal-edit`).**
- **Core:** `src/caledit.rs` turns targets into fields and fields into bytes: rounding, storage range, flag bits, curve order and end, and the request form the log and `eec-bench` share. `regions::program_kind` is the code test. It ignores ledger entries, so a ledger can never open code.
- **Session** (`src/session/caledit.rs`): `set_cal` and `revert_cal` run as one action each, all or none. `edits` gains `groups` and `net`, a net view against the bytes as loaded, by owning entry with each element's value before and after. `undo_edits` counts actions.
- **eec-bench:** the `set_cal` and `revert_cal` commands, documented in the README.
- **Views for front ends** (typed, so the UI computes nothing): `Session::constants()` lists every ledger scalar element and flag with its value now, as loaded and in the reference member, its label, a host-patch mark and why it is locked; `Session::net_changes()` is the net view as `NetChange` records with each run's revert targets.
- **Deviations from §1:**
  - Curves are named `function.<id>` (the ledger's and the region map's term); `curve.<id>` is taken too.
  - `Named` values wait for CE3's `values`; `Rebase` waits for CE2.
  - A lookup-found table with no ledger entry is edited raw until CE4.
- **Proof:**
  - Unit tests on fields: rounding at x0.25, every width and sign, flags, byte runs, curve order and end.
  - Session tests on a synthetic image: one undo step, all or none, code and outside the image refused, revert and the net view.
  - `tests/caledit_ledgers.rs`: A9L by name (a scaled word, an array element, a flag, a code scalar refused, a spark cell, a curve's order) and RUTH's banked `pats_enable` under its PATS host patch.
  - `eec-bench`: a `set_cal` log replays to the same machine.

**CE1 built (2026-11-30, branch `ce1-constants`, on the workspace tabs).**
- **Constants tab** (`ui/src/constants_view.rs`):
  - a filtered list of every scalar element and flag, each with its value and unit, a lit dot when changed and "patched" under a host route; locked rows are dimmed;
  - a detail pane: entry, address, how it is stored, its values now, as loaded and in the reference member, and a host-patch note;
  - the editor: a number field (Enter or Apply; `0x1F` or `#31` is raw) or a switch for a flag, refusals shown as the session words them, and Revert and Undo. A locked row says why.
- **Edits tab** (`ui/src/edits_view.rs`): the net change by entry, each value before and after (bytes for a raw run), Revert per row, Revert all and Undo.
- **Plumbing:**
  - Both views cache on `Session::edit_version`.
  - `Machine` gains `constants`, `net_changes`, `set_cal`, `revert_cal` and `undo_edits`.
  - The Constants tab is disabled where the definition names no scalar or flag.
  - Both tabs tear off like the others; Constants carries its selection and filter.
- **Proof:**
  - `tests/ruth_pats.rs::a_tune_with_pats_switched_off_runs_with_no_key`: on route (d) with no transponder RUTH cuts the fuel; after a `set_cal` of `pats_enable` to 0 and a key cycle it starts and runs, with no P1260.
  - The shots harness's `constants_and_edits` section, on A9L in both themes: −3.6 typed into `ct_spark_add` is stored as −3.5 and read back (183); `pump_timeout` is locked; Edits lists the change (184); Revert all and Undo.
- **Deviations from §2:** no groups pane until CE3 (it needs `group`); the Hex Definition tab's editor waits for CE5; no INFERENCE marker (owner decision); the reference value is shown in the detail pane, not as a list mark.

**CE2 built (2026-11-30, branch `ce2-save`, on CE1).**

**Core:**
- `[checksum]` in the ledger format (ledger-format.md §4.25). The section is no longer reserved.
- `fix_checksum` works on both rules (an 8061's checksum table, an 8065's summing loops) through
  `image_checksum`.
- `save_image { path, fix_checksum }` writes `current_image` through a temporary file renamed
  over the target. With `fix_checksum`, when the sum changed, it first fixes the checksum at the
  ledger's word and checks that the sum is the sum at load, else undoes the fix and refuses.
- After the save, the session rebases:
  - the bytes written are the baseline wherever an edit had touched;
  - the path and the file's sha256 are the new file's;
  - the calibration id is the new bytes';
  - the machine and the edit record are kept.
- `Session::save_check` (the path, unsaved, the stock member, the checksum, the fix word) and
  `Session::unsaved`.
- `edit_version` counts saves.

**eec-bench:** `save_image`, documented in its README.

**UI:**
- File > Save (Cmd-S, disabled until something differs from the file) and Save As…
  (Shift-Cmd-S).
- Save asks "Save the edits as a new file?" with New File (the default), Overwrite and Cancel. The
  question notes a stock image and the checksum word to be set.
- A changed sum with no word first warns that the file will fail its own ROM test (Save Anyway,
  Cancel).
- The title reads "name.bin, edited", with the platform's edited mark.
- The Edits tab carries the change count in a fixed-width slot.
- Open ROM…, Close window (Cmd-W and the close button) and Quit ask Save, Discard or Cancel with
  unsaved edits.

**Proof (`tests/save_image.rs`):**
- An unedited A9L saves byte-identical.
- A spark cell saved with the fix:
  - two bytes differ: the cell, and the fix word's high byte;
  - the session's net change is empty;
  - the file, loaded fresh, has the same strategy id;
  - run on the bench, it passes KOEO with the ROM-OK burst and codes 11-10-11.
- Without the fix, the reloaded file gives code 15 and no burst.
- An undo after a save marks the image unsaved, and Revert gets back to the file as saved.
- A fix with no word, and an unwritable path, write nothing.
- BBS4 remapped and saved reloads by detection in the new bank order, and passes its checksum.
- The shots harness's `constants_and_edits` section checks the UI: the unsaved mark and the
  count, a save with the fix (the word sum zero), and the mark back after an undo.

**Deviations from §7:**
- **Checksum fix:** with a traced word the fix is always made. The plan had a "Fix checksum"
  checkbox, ticked by default, but the platform's question dialog has buttons only. Saving
  without the fix stays possible in `eec-bench`.
- **Not done:** the question naming the code the ROM check sets, and Q5 (copying a beside-ROM
  ledger).

## Next step

CE3: the schema keys (`group`, `about`, limits, named values) and the groups pane.
