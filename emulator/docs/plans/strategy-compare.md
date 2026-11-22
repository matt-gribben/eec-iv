# Plan: strategy compare (two images side by side)

**Status:** planned, 2026-11-22; decisions agreed with the owner the same day. **CMP1 built**
the same day (branch `claude/youthful-pascal-u5s7u8`), with analysis-workbench HX1: `src/compare.rs`,
the session's `compare_load`, `compare_bytes` and `compare_regions`, and the UI's Compare window
(File > Compare with…); see "CMP1 as built" under Phases. Nothing else below is implemented
except what "Already in place" lists.
**Scope:** `eec-emu` core (new `src/compare.rs`), the command layer, `eec-ui` (a Compare window).
**Builds on:** [analysis-workbench.md](./analysis-workbench.md) (program database, hex view,
debugger), [definition-workbench.md](./definition-workbench.md) (identity, remap),
[ledger-format.md](./ledger-format.md).

## Goal

Load two images and see, at every level, what is the same and what differs, in the way ImHex's
diff view shows two files side by side, but knowing what the bytes are:

- **Bytes:** two hex panes, scrolled together, differences coloured, an overview strip of the
  whole map.
- **Regions:** which code, tables, curves, scalars and fill differ.
- **Code:** which functions match, which changed, which exist on one side only, with an aligned
  disassembly of a matched pair.
- **Calibration:** table and curve differences in units, as heat maps and overlaid curves.
- **Behaviour:** both images run with the same inputs, and the tool shows where their RAM,
  outputs and lookups part, and which calibration change caused it.

Then act on it: copy chosen entries from one side to the other, port a definition, export.

## Use cases, from the corpus

FACT (`tests/data/identity-golden.tsv`): the 113 public EEC-IV images form 53 strategy ids, and
21 of those ids have more than one image (GUFB has 10, with 7 calibration ids).

| Case | Example | What matters |
|---|---|---|
| Same strategy, two calibrations | Two GUFB catch codes; stock against a tune | Calibration diff in units; code identical |
| Patched copy of a strategy | A9L2 against GUFB ("49 instructions changed", README) | Which instructions changed and why; calibration alignment |
| Related strategies | GUFB against GUFA or GUF1; the two CZAW0 keys; the two CBAZ0 keys; the two AHACA keys | Function matching with moved addresses; porting ledger entries |
| Unrelated strategies | T4J1 against VET1; ANY1 against GUFB | Matching the shared library code (lookup stubs, A/D, checksum), propagating names |
| Stock against our patch | strategy-engineering Track B | "With the feature inactive, the runs match byte for byte" |
| Two emulator builds | Regression hunting | Same image, different results: first divergence |

## Already in place (2026-11-22)

- `identity::compare` and `compare_signatures` give `CodeDiff` counts (same, changed,
  changed only in a constant, only on one side) **by address**: an instruction that moved counts
  as removed and added. Used for "nearest verified" in `tables::match_definition`.
- `CodeSignature` keeps a bytes hash and a shape hash (immediate zeroed) per reached instruction,
  so an image's code can be compared without the image.
- The session's `Diff` compares RAM (0x0000-0x1FFF) between two snapshots of **one** session.
- A `Session` is self-contained (`src/session.rs`), so two can run side by side; command logs
  replay deterministically, so both can be driven with the same inputs.
- `image.rs` classifies 8061 and 8065 images and maps each file slot to its bank.

## Design

### 1. Two sessions, one compare

- The core gets a `Compare` holding two `Session`s (A and B) and the compare results, which are
  plain data computed lazily per level and cached until either side changes.
- Commands: `compare_load a b`, then `compare_bytes`, `compare_regions`, `compare_functions`,
  `compare_function a_entry`, `compare_cal`, `compare_run`, `compare_bisect`, `compare_copy`. In
  `eec-bench`, a second positional ROM (or `compare_load`) opens a compare; requests carry
  `"side":"a"|"b"` where they act on one session.
- 8065 images compare per bank at the byte and region levels. Code levels follow the 8065 PDB
  (eec-v.md V3).

### 2. Bytes (CMP1)

- **Alignment.** Same size and layout: by address. Otherwise, or when the code has moved (A9L2,
  related strategies): anchor on unique blocks common to both (rolling hash over 16-byte windows,
  extended both ways), then a byte diff (Myers) between anchors. Each range is same, changed,
  only in A, or only in B, with the offset between the two sides.
- **Two hex panes** (the hex view of analysis-workbench Part 5), scrolled together through the
  alignment: a row in A faces its aligned row in B, with gap rows where one side has bytes the
  other lacks. Scroll lock can be released to scroll one side alone.
- **Overview strip:** the whole 64 KB of each side as a column, coloured by diff state and by
  region kind, with the viewport marked; click to jump. Next and previous difference keys.
- **Data inspector** for the selected byte on both sides at once.
- **Overlays** from each side's PDB and ledger, so a changed byte shows as "table.spark_base, row
  4, column 7" and not just 0x95A3.
- **Masks:** hide differences that do not matter: the checksum correction word, fill, a chosen
  region.

### 3. Regions (CMP1)

Each side is cut into regions from its PDB and ledger (code, inline arguments, jump table,
table, curve, scalar, flag, vectors, fill, unknown data). The region list pairs them (by address
when the strategy matches, by the matched call sites otherwise, §4) and summarises each pair:
"table.spark_base: 14 of 120 cells changed, largest +6 (+1.5 °)", "fn 0x7844: same", "only in B:
0xD000-0xD3FF (code, 212 instructions)". Click a row to jump all panes.

### 4. Code: function matching (CMP2)

Matching in rounds, most certain first, as binary diff tools do:

1. Vectors and the reset path (the same role on both sides).
2. Functions whose instruction bytes hash equal and are unique on each side.
3. Functions whose shape hash equals (`SigEntry::shape`: same code, other constants or addresses)
   and are unique.
4. Call-graph propagation: callees and callers of a matched pair, in call order, whose shapes
   are close.
5. Calls to matched lookup stubs with the same inline argument shape.
6. Mnemonic-histogram and CFG-shape scores for what is left, above a threshold.

Each match keeps its round and score; rounds 1-3 are FACT (equal bytes or shapes), 4-6 are
INFERENCE.

- **Address-insensitive comparison:** an operand that refers to a matched function, a matched
  calibration item or the same RAM variable compares equal even when its address differs, so
  moved code does not show as changed.
- **Function list:** matched (with similarity), changed, only in A, only in B; filter and sort.
- **Aligned disassembly** of a matched pair: instructions aligned on shape (LCS), equal lines
  plain, changed operands highlighted, inserted and removed lines marked; linked cursor to the
  hex panes and, after DC2, a side-by-side pseudo-C diff.
- **Calibration mapping** falls out of it: a table read from matched call sites with the same
  argument roles is the same table, at whatever address.

### 5. Calibration (CMP3)

With a ledger on either side (or the lookups a run discovered):

- **Entry list:** every table, curve, scalar and flag with its value on both sides, in units,
  and the change; filter to changed ones.
- **Table diff:** both heat maps and a delta heat map, with the axes from each side (axes can
  differ: then cells are compared by axis value with interpolation, and the panel says so).
- **Curve diff:** both curves overlaid on one plot.
- **Copy across:** select entries and copy B's values into A (or back), as remap edits on A,
  recorded in A's command log; relocated through the mapping (§4) when the strategies differ.
  Export A as a new image (workbench phase 5).
- **Ledger port:** propose B's ledger entries from A's (analysis-workbench LW3).

### 6. Behaviour (CMP4)

- **Lockstep run:** both sessions get the same command log: a routine when both have a plant
  profile, otherwise raw inputs (`set_ad`, `set_pip_rpm`, `set_hsi_wave`), which every strategy
  accepts. At each sample both are compared on:
  - RAM variables, by ledger name or by matched address;
  - outputs: HSO commands and LSO changes, spark advance and pulse width measured by the plant;
  - lookups made: which tables were read and at which positions;
  - trouble codes.
- **Charts:** chosen variables from both sides on one time axis, with the difference.
- **First divergence** (same strategy, or two emulator builds): step both one instruction at a
  time from the same snapshot until the PC sequence or a write differs, and report the
  instruction and, with the last-writer table and `slice` (analysis-workbench §1.2, §2.3), the
  calibration byte or input that fed the branch.
- **Bisect a calibration difference:** given the set of differing calibration entries and an
  output that differs (spark at idle, a code), find the smallest subset that reproduces it by
  delta debugging (ddmin): apply a subset of B's values to A, rerun from the snapshot, keep or
  drop. Each trial is one short run (about 0.1 s for 2 s of emulated time on A9L), so a 50-entry
  difference resolves in seconds.
- **Trace diff:** two filtered traces (analysis-workbench §2.3) aligned and shown like the
  disassembly diff.

### 7. UI

A **Compare window** (as Instruments is a window), opened from File > Compare with… or with two
images on the command line. Layout:

- Top: both images' identity chips (strategy key, calibration id, ledger), a swap button, and
  the summary line ("same strategy, 312 bytes differ in 9 regions" / "related: 94 % of functions
  matched").
- Left sidebar: tabs **Regions**, **Functions**, **Calibration**, **Run**, each a list whose row
  drives the main area.
- Main area: the two hex panes with the overview strips between them (Bytes), or the aligned
  disassembly (Functions), or the table and curve diff (Calibration), or the charts (Run).
- Bottom: data inspector for both sides.
- From the hex workspace (analysis-workbench Part 5), each with both images:
  - the **ledger tree** with an A value, a B value and a delta column, filterable to changed
    entries (ImHex's pattern data tree, for two images);
  - **data information** plots (entropy, classes, read heat) with both images on one axis;
  - **find** over both sides at once, results in two columns;
  - **bookmarks** shared by the two panes, placed in B through the alignment.

Colours follow ui-polish §1: one diff palette (changed, only in A, only in B) used in every view
and in the overview strip, and nothing decorative.

## Phases

| Phase | Delivers | Needs | Proof |
|---|---|---|---|
| **CMP1** Bytes and regions | `Compare` with two sessions; byte alignment with anchors; region pairing by address; hex panes with scroll lock, overview strip, masks; `compare_bytes`, `compare_regions` | analysis-workbench HX1 hex view (built alongside) | An image against itself: no difference. A9L with one cell poked: that cell and nothing else once the checksum word is masked. Two GUFB catch codes: every differing byte falls inside a GUFB ledger entry or the checksum word, or is listed |
| **CMP2** Function matching and code diff | Matching rounds, address-insensitive compare, function list, aligned disassembly | AN0 | GUFB catch codes: every function matched in round 2. A9L2 against GUFB: each of the 49 instructions `match_definition` counts is in the changed, inserted or removed set, and any other difference is a move the alignment explains. Matching an image against a copy with a block of code moved: every function still matched |
| **CMP3** Calibration diff and copy | Entry list in units, table and curve diffs, copy across with relocation, export | CMP2; workbench phase 5 | Copying every differing entry of GUFB catch code B into A gives B's calibration bytes exactly (checksum word aside); a table copied GUFB to GUFA lands at the address GUFA's own census reads |
| **CMP4** Behaviour | Lockstep runs, charts, first divergence, ddmin bisect, trace diff | DBG1 (last writer), AN1 (`slice`) | Two GUFB catch codes at idle: the bisect names the entries behind their spark difference, and setting just those in A reproduces B's spark |
| **CMP5** Three-way and more (later) | Stock, tune 1, tune 2; a strategy family overview (all members of an id against its reference) | CMP3 | The 10 GUFB images as one family view: per entry, which members differ from the reference |

### CMP1 as built (2026-11-22)

- **Alignment.** Unique 16-byte windows as anchors, the longest chain in order, each extended to
  a maximal block, and the gaps compared byte for byte (equal lengths) or by a bounded Myers diff.
  For two images of one base and length the address-for-address diff is kept unless the anchors
  at least halve the bytes left unexplained: D3D against X3Z (GUFB catch codes whose calibrations
  differ in 1,371 bytes) read 24 bytes as "moved" through a coincidental match until this rule.
- **Each side over the bytes its file maps**, so a 32 KB and a 56 KB copy compare over the 32 KB
  they share plus what only the longer has; the junk some 56 KB copies carry above the
  checksummed range is fill (`regions.rs`), masked by default.
- **Proofs** (`tests/hex_compare_a9l.rs`): an image against itself has no difference; A9L with one
  cell poked differs in that cell alone (`table.spark_base row 1 col 2`); three GUFB catch-code
  pairs differ only in calibration, never in code, arguments, vectors or jump cells. In the two
  A9L pairs every differing byte is in a ledger entry or one of seven listed undefined bytes (a
  curve's sentinel padding at 0x9CBC-0x9CC7 and four self-test scalars SAD names); D3D against
  X3Z differs in 87 ranges the ledger does not define, 41 of them read by the code as scalars (a
  list of scalars to define).
- **The UI's Compare window** shows A (the main window's image as it is now) and B side by side
  with B's scroll locked to A's through the alignment, an overview strip each, the differing
  regions (tables in cells and the largest difference in units), next and previous difference,
  and the header and fill masks. Built and unit-tested on Linux (`hexmodel::tests`), not yet
  looked at (the screenshot harness needs macOS).

## Decisions (agreed with the owner, 2026-11-22)

1. **Hex view and compare are built together:** HX1 (analysis-workbench) and CMP1 at once, the hex
   view and overview strip first, so the single-image and two-image views are one component.
2. **Byte alignment** is on the CPU address map, not the file: for 8061 the 32 KB copy of a 56 KB
   strategy then lines up (as identity already shows); 8065 images align per bank.
3. **A compare is saved** as a small `.compare` file (TOML) naming both images by path and hash,
   with both command logs, masks and bookmarks, so it reopens to the same state.
4. **Matching across 8061 and 8065** is out of scope until the 8065 PDB exists (eec-v.md V3).

## Next step

CMP1 on GUFB: two catch codes side by side, bytes and regions, with the checksum word masked.
