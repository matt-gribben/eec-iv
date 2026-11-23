# Plan: strategy compare (two images side by side)

**Status:** planned, 2026-11-22; decisions agreed with the owner the same day. **CMP1 built**
the same day (branch `claude/youthful-pascal-u5s7u8`), with analysis-workbench HX1: `src/compare.rs`,
the session's `compare_load`, `compare_bytes` and `compare_regions`, and the UI's Compare window
(File > Compare with…); see "CMP1 as built" under Phases. **CMP2 built** 2026-11-23:
`src/codediff.rs`, the session's `compare_functions` and `compare_function`, and the Compare
window's Functions view; see "CMP2 as built". **CMP3 built** the same day, without export:
`src/caldiff.rs`, the session's `compare_cal`, `compare_entry` and `compare_copy`, and the Compare
window's Calibration view; see "CMP3 as built". Nothing else below is implemented except what
"Already in place" lists.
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

### CMP2 as built (2026-11-23)

- **Matching** (`src/codediff.rs`) runs the six rounds of §4 over the two program databases. A
  function's bytes and shape are hashed over its blocks in address order; the shape sets aside
  immediates, 16-bit displacements (addresses) and branch and call targets, so a function that
  moved, or calls one that moved, keeps its shape. Rounds 2 and 3 pair a hash that is unique on
  each side, or equal at the same address (so two identical stubs in two catch codes still pair).
  Round 4 walks matched pairs' callees and callers in call order: index for index when the
  unmatched lists are the same length, else mutual best; both need half their instructions in
  common (by shape). Round 5 pairs functions that make the same calls to matched functions (two
  or more), unique on each side. Round 6 pairs mutual best partners with at least 70 % in common
  and at least 4 instructions. Rounds 4-6 then run once more.
- **Aligned disassembly.** A pair is aligned on shape by a heaviest common subsequence, where an
  identical instruction outweighs one equal only in shape: plain LCS paired A9L2's 0x5A7D with a
  changed instruction while an identical one stood at the same address. A paired line is the same
  when its operand is: the same constant, an address the byte alignment pairs, a call to the
  matched function, a jump to the line its target aligned with. Else it is changed, with what
  changed (constant, address, call, target).
- **Commands:** `compare_functions` (counts per round, pairs with similarity, functions on one
  side; filter all, changed, same, only) and `compare_function` (the aligned lines, for an entry or
  any address inside a function). 60 ms for two GUFB images, 300 ms for T4J1 against VET1.
- **Proofs** (`tests/codediff_cmp2.rs`):
  - Three GUFB catch-code pairs: all 257 functions matched, 6 by root and 251 by bytes, all
    identical.
  - A9L2 against A9L: the by-address compare (`identity::compare`) counts 49 changed instructions,
    134 only in A9L2 and 12 only in A9L. Every one of the 49 is a changed or A9L2-only line,
    except the call at 0x4B33. A9L2 sends that call to 0x8800, a new entry it put in front of
    A9L's 0x452C: 30 new instructions, then a jump into the unchanged code. The matcher pairs
    0x8800 with 0x452C (call graph; 137 same lines, 30 only in A9L2). Every line the diff marks
    also differs by address. 256 pairs, 22 of them changed.
  - A9L against a copy with a function moved into fill (0x2C91 to 0x86EA, its callers' call
    displacements repatched): all 257 matched, none changed; the moved function pairs by bytes,
    every line "same" at another address, and its caller pairs by shape.
  - Related strategies: GUFA (A9S) and GUF1 (A9P) match every A9L function (15 and 24 changed).
    T4J1 against VET1 (unrelated) matches 175 of 379 and 325.
- **UI:** the Compare window has a Bytes and Functions switch. Functions lists changed pairs,
  all, or one-sided functions with similarity, and its tooltip says how each pair was matched.
  The selected pair's aligned disassembly opens on its first difference, in the diff colours of
  the Bytes view. Previous and Next step through the list. Clicking a line selects its bytes for
  the Bytes view. Seen on screen with `ui/shoot-linux.sh`
  (`EEC_UI_OPEN=compare:PATH`), which also showed CMP1's top bar overflowing a 1360 px window
  (now two rows).
- **Not in CMP2:** a pseudo-C diff (after DC2); calibration mapping through matched call sites
  (CMP3 uses the byte alignment and the matched functions); RAM variables compared by address
  only, so two strategies that put the same variable at different registers show it as changed.

### CMP3 as built (2026-11-23)

- **Entries** (`src/caldiff.rs`) are the ledger entries of the region map on each side (tables,
  curves, scalars, flags), each with its own extent: a curve ends at its own sentinel, so the
  same curve can be 6 bytes in one catch code and 8 in another. An entry is found on the other
  side, most certain first:
  - by the same entry in that side's ledger (two images of one strategy);
  - by the byte alignment, when it carries the entry's start and end across at the same length;
  - by the matched code: the instructions that form or read the entry's address
    (`addr` and `read` xrefs) are carried through CMP2's aligned lines. The aligned instructions
    must form or read a single address on the other side.

  This is §4's "calibration mapping" from matched call sites, generalised to any instruction
  that forms the address, not only lookup calls. Each entry counts the elements that differ:
  cells, curve points (points only one side has count as different), scalar elements, or the
  flag's bit. Tables and scalars also give the largest B − A in units.
- **Values** in units come from the definition of whichever side's ledger has the entry: a
  table's cells on both sides with its axes, a curve's points, a scalar's elements, a flag's
  bit. `tables::read_function_with` reads a curve from any byte source.
- **Copy across** writes B's bytes of an entry at A's address, as `poke_cal` edits. In the
  session each edit is logged as a `poke_cal`, not as `compare_copy`, so a replay needs no
  second image. A flag copies its bit only. When the two extents differ in length (a curve's
  sentinel moved), the longer is copied, so A ends as B does. A copy that would run into
  another entry is refused.
- **Proofs** (`tests/caldiff_cmp3.rs`):
  - A9L ← A9M and D3D ← X3Z (GUFB catch codes): every entry is found by name. Copying the 9
    (and 83) entries that differ leaves none differing, and no byte that still differs lies in
    a ledger entry. What remains is the header (the checksum fix) and the undefined bytes CMP1
    listed: 1 range and 84 ranges. The log holds the copies as `poke_cal`.
  - GUFB into GUFA (A9S, which has no ledger): 196 of 197 entries found (194 by alignment, 2 by
    code). GUFA's own bench census needs the wiring, taken from the GUFB ledger's signals.
    Every table and curve GUFB's census lists lands at an address GUFA's census lists, with the
    same lookup kind: 23 tables and 89 curves, none missing. The tables have the ledger's column
    count wherever a condition read them (16). `table.spark_base` copied into GUFA reads back
    as GUFB's cells.
  - `compare_entry` gives `table.spark_base` in ° BTDC with A9M's 6 changed cells; unknown
    entries are refused.
- **UI:** the Compare window's Calibration view lists the entries (changed, all, or found on one
  side only), with how each was found in its tooltip. The detail shows:
  - a table as A, B or the change, with its axes;
  - a curve as both curves on one plot, in the diff colours, with the points side by side;
  - a scalar's or flag's values.

  "Copy B to A" and "Copy all changed" write into the main window's machine
  (`Machine::poke_cal`, so the engine runs B's values); "Undo copies" puts A's bytes back. The
  UI had no calibration edit before. Seen on screen: A9L against A9M (9 differ, a copy of all
  leaves 0, undo brings back 9), and GUFA against A9L (19 differ, entries found by alignment).
- **Not in CMP3:**
  - Export of the edited image, and its checksum fix: workbench phase 5, not built.
  - Table cells compared by axis value when the two sides' axes differ: cells are compared by
    position, and the axes come from the side whose ledger has the entry.
  - Copy from A to B: the compared image is read-only; swap the images to copy the other way.
  - The ledger port (LW3).

## Decisions (agreed with the owner, 2026-11-22)

1. **Hex view and compare are built together:** HX1 (analysis-workbench) and CMP1 at once, the hex
   view and overview strip first, so the single-image and two-image views are one component.
2. **Byte alignment** is on the CPU address map, not the file: for 8061 the 32 KB copy of a 56 KB
   strategy then lines up (as identity already shows); 8065 images align per bank.
3. **A compare is saved** as a small `.compare` file (TOML) naming both images by path and hash,
   with both command logs, masks and bookmarks, so it reopens to the same state.
4. **Matching across 8061 and 8065** is out of scope until the 8065 PDB exists (eec-v.md V3).

## Next step

CMP4: lockstep runs of both images, first divergence and the calibration bisect. Export of an
edited image waits for workbench phase 5.
