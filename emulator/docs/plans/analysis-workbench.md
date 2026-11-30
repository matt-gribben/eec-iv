# Plan: analysis workbench (program database, debugger, decompiler, interactive ledger)

**Status:** planned 2026-11-22, with decisions agreed with the owner the same day.

Built first on branch `claude/youthful-pascal-u5s7u8` (22-23 Nov): AN0, DBG1, HX1, LW1, LW2, HX2, HX3 and AN1 of this plan,
and CMP1-CMP3 of strategy-compare.md. That branch predates the restart of `main`'s history on
27 Nov, so it shares no history with `main` and cannot be merged. Each phase is being ported onto
current `main` in the plan's order, rebuilt against today's session layer, with the branch's code
as the guide.

On `main`:
- **AN0 ported 2026-11-29.** Covers `src/program.rs`, the identity walk's added outputs, the
  session and `eec-bench` commands `program`, `functions`, `function`, `xrefs`, `ram_vars`,
  `cal_reads` and `coverage`, and the proofs in `tests/program_a9l.rs` and
  `tests/program_corpus.rs` (see "AN0 as built" under Phases). Execution counts come from a
  counting hook in front of the session's one stepping loop (`Counting`, `src/session/mod.rs`).
  They are not part of a snapshot.
- **8065 images added 2026-11-29.** A location carries its bank on an 8065 (`program::Loc`,
  printed `8:0x2000`), and every command takes and gives banked addresses.
  - **Code.** It comes from `identity65::walk_wide`, the banked walk widened by jump tables:
    `push [..]` followed by a `ret`, with the table read in the push's prefix bank or the data
    bank, and the entries taken as code in the site's bank. Without the tables RUTH's walk
    reaches 7,610 instructions (2,906 before the key walk's sandbox fix); its background tasks
    run from the table at 1:84B2 (8:24F8). With them, the database holds 35,711 instructions and
    1,004 functions.
  - **The sandbox.** Both walks start their call sandbox as the module runs after start-up:
    memory expansion on, and the data bank the start-up selects
    (`identity65::data_bank_after_start`). The key's walk ran it from a fresh machine until
    2026-11-29. There, with expansion off, every access goes to bank 8, so a `rombank 0; call`
    was measured in the wrong routine (RUTH 8:EFDE, `rombank 0; call 8525`: five bytes of instruction, then three argument bytes). Fixing
    it moved the 8065 keys, now scheme 4, and every 8065 ledger was re-keyed
    (`research/09-calibrations/strategy-identity.md` §7.1).
  - **Roots and memory.** The roots are the reset address 8:2000 and the 40 vectors of every
    bank. A memory operand below 0x2000 is unbanked; above it, the access goes to the prefix bank,
    or else to the data bank after a sandbox run of the reset path (INFERENCE, as the base
    registers are).
  - **Coverage** counts executions by (fetch bank, address).
  - **Proofs.** `tests/program_corpus.rs` checks the 76 EEC-V images as well as the 115 EEC-IV
    ones. `tests/program_ruth.rs` pins RUTH against the B5 trace: data bank 1, the bases of
    census-method.md, the task table's entries, 1:47CE from 0:8CD0, 1:2362 at 8:EE7B, and 0x15C0
    at 8:EA01 and 8:ECDF.
  - **Where the walks differ.** Only in the jump tables and what they reach. The database holds
    every instruction of the key's walk on all 76 EEC-V images and P3M (`tests/program_corpus.rs`).
    Before the key's sandbox was fixed, 1-9 straight-line instructions on 8 images fell away.
- **DBG1 ported 2026-11-29.** Covers `src/debug.rs` (breakpoints, watchpoints and the bus tap,
  the stop events, step, step over and out, run to, the call stack, expressions), the session
  and `eec-bench` commands `break`, `unbreak`, `watch`, `unwatch`, `break_on`, `breakpoints`,
  `step`, `step_over`, `step_out`, `run_to`, `stack`, `eval`, `last_writer`, `debug_log` and
  `track_writes` (`src/session/debugging.rs`), the UI's machine on the core debugger, and the
  proofs in `tests/debug_a9l.rs` and `tests/debug_ruth.rs` (see "DBG1 as built" under Phases).
  The debugger is a hook (`DebugHook`) inside the coverage count on the session's one stepping
  loop; `StepHook::event` now gets the CPU, so it reads watch hits and SP after each instruction.
  - **8065.** Code locations are (fetch bank, address); a breakpoint matches both, and on an
    8065 every stop, the call stack and a run's `pc` print banked (`8:0xE98F`), as the program
    database does. The tap sees the 8065 data space through `read65`/`write65` (registers
    included), banked at 0x2000 and above (prefix bank or data bank), and `Cpu::step` passes the
    fetch bank; an interrupt entry's push is attributed to the vector cell in either CPU.
    `break_on` takes interrupt numbers 0-39 on an 8065.
  - **The tap only when needed.** It goes on while a watchpoint is set or after `track_writes`
    (on either CPU), not for breakpoints, the steps or interrupt stops, which need none; once on
    it stays until `track_writes` turns it off, so the last-writer record survives removing a
    watchpoint. The branch installed it whenever anything was armed and allowed `track_writes`
    on an 8061 only.
  - **Speed** (A9L, 5M instructions after a 3 s crank, best of 68 runs per mode over 7
    alternating rounds, a timing example kept outside the tree; the machine was shared with
    other builds, load 5-6, and one mode's best moved up to 25 % between rounds): 0.394 s on
    `main` (586bcad) and 0.397 s with DBG1 and nothing armed (+0.6 %, within the 3 % bar);
    0.415 s with `track_writes` (+4.5 %); 0.427 s with a breakpoint whose condition never holds
    (+7.6 %: its check runs before every instruction); 0.516 s with a watchpoint that never
    fires (+30 %: the range check on every access and the old value read on every write).
  - **Read heat (HX2)** is now in the tap: see "HX1 and HX2 ported" below.
  - **RUTH's `rombank 0; call 8525`.** The five bytes at 8:EFDE are the instruction (`10 00`
    ROMBANK prefix, `ef 42 95` call); its inline arguments are three (`44 09 01`), and the
    `sjmp` at 8:EFE6 is the block's next instruction, as the wide walk finds. Neither of those
    two sites can run as RUTH is calibrated. 8:EFDE's out-of-window timer 0x175B is cleared every
    pass, because the second runner monitor is not fitted. 8:EFC9's timer 0x175A needs the
    monitor's A/D word outside two windows that tile every 10-bit value
    (`research/05-hardware-io/ataff-definition/dbg-8525-trace.md` §2). The step over a
    `rombank 0; call 8525` is proved at run time at the cam sensor monitor's site 8:7156 instead,
    with the cam sensor unplugged at a warm idle: it lands at 8:715E, after the three argument
    bytes, and record 0x0918 (P0340) goes pending (`tests/debug_ruth_8525.rs`, the note's §3).
    `tests/debug_ruth.rs` also steps over 8:EC32 `rombank 0; call 43cb` with its 7 argument
    bytes.
  - **Not in DBG1 on main:** reverse execution (DBG3). The UI's watchpoint, step-over and
    step-out controls and read heat came with HX1 and HX2.
- **HX1 and HX2 ported 2026-11-29.** Covers `src/regions.rs` (the region map), `src/notes.rs`
  (bookmarks), `src/datainfo.rs` (entropy, classes and heat per window, histogram, read-heat
  runs, find, sums), the session and `eec-bench` commands `regions`, `inspect`, `bookmark`,
  `unbookmark`, `bookmarks`, `notes`, `track_reads`, `read_heat`, `data_info`, `find` and
  `checksum` (`src/session/hex.rs`, `src/session/data.rs`), the UI's Hex window and debugger
  controls, and the proofs in `tests/hex_compare_a9l.rs`, `tests/hex_data_a9l.rs` and
  `tests/hex_ruth.rs`. CMP1, the two-image compare the branch built with HX1, is not part of this
  port.
  - **8065.** Everything is in program-database locations: a region, a bookmark, a heat count, a
    find match and a checksum range name their bank (`1:0x2362`). The map has one segment per
    bank of the image (0x2000-0xFFFF) and one for the unbanked space below 0x2000 (SFRs,
    registers, RAM); a range stays in one. The program kinds come from the database: code,
    inline arguments, vectors (0x2010-0x205F in every bank on an 8065), the header, and jump
    cells, which on an 8065 are the wide walk's table cells (`TableSite65::cells`; RUTH's task
    table 1:84B2-857D). Fill on an 8065 is runs of 00 or FF only; the 8061's repeating-block
    rule needs the checksum end, which an 8065 does not give.
  - **Checksum by the image's rule.** An 8061's `2000, end` table is found at load (the
    identity's `checksum_table` and `checksum_end`), so an edit that breaks the sum does not move
    it; an 8065's is `image::code_checksum`, its code's own sum loops, one range per bank. The
    map also takes the checksum end from the load, not the edited ROM. A9L: 0 → 0x000F with
    0x9580 from 0x70 to 0x7F (fix 0xFFF1) → 0 after the undo. RUTH: the sum now equals the
    verdict at load (0, holds), and a bank-1 edit moves it by the word's change.
  - **Read heat** is counted by the tap (`Tap::heat`, one `u32` per location of the tap's 1 MB
    space on an 8065, 64 K on an 8061), lent to the tap for each run and kept by the session
    between runs, outside machine state: a snapshot does not carry it, a load zeroes it, and
    `track_reads` off drops it. Census heat came with LW1 (below). The proofs use a routine: after A9L's city
    drive 2,790 ROM bytes were read (8.8 M reads), 1,484 in ledger entries and 965 in 133 runs
    no entry defines, every one of them on a data line of SAD's listing (517 `struct`, 346
    `word`, 91 `byte`, 10 `??`, 1 bare: 0x9AA9, the high byte of a word SAD typed as a byte),
    and 341 program bytes (213 inline arguments, 122 jump cells, 6 vectors). On RUTH at a warm
    idle bank 1 had 5,038 bytes read, 2,487 in ledger entries and 2,329 in 423 runs no entry
    defines (1:2362 among them), and the task table's cells are read.
  - **The UI.** The Hex window (View > Hex, Cmd-Shift-H) shows one segment, chosen at the top on
    an 8065, and drives the session: its region map, `image_checksum`, `find_matches`,
    `read_heat`, the notes and the debugger, and changes only through the session's commands
    (`Machine::debug_command`). The Inspector tab has the debugger's watchpoints: the four kinds,
    one on the selection, the list. Step over (Shift-F10, O) and Step out (Shift-F11, U) are in
    the toolbar and the Run menu, through `Session::step_over_goal` and `step_out_goal`, the same
    decision the `step_over` command makes, bounded at 2 s of machine time; Run > Break on >
    Watchpoints. The run chip names the stop (`Stopped  Read of 2020 at 84F9`). Bookmarks are
    saved to `notes.toml` beside the ledger file, else the app's notes folder.
  - **A faster tap** (the owner asked for it). The bus keeps a flag per direction
    (`Bus::sync_tap`), so a read costs one branch while only writes are wanted and the reverse;
    a watched range is tested against a per-location bitmap (one bit per location of the tap's
    space) before the exact check, which is out of line (`#[cold]`); a write reads the old byte
    only when the location is watched; the debugger hook returns early when no goal is set and
    no breakpoint is at the PC (`Debugger::before`) and when no event or hit came
    (`Debugger::after`). A fix with it: a plain `run` with only `track_writes` on never installed
    the tap, so the last-writer record stayed empty outside the debugger's own runs (DBG1's
    "+4.5 %" was measured without the tap). Speed, `examples/tap_cost.rs` (an engine plant at a
    warm idle, 5M instructions per run, the modes interleaved), DBG1 (472e182, its ledgers) and
    now, best of 75 runs per mode over three alternating rounds; the machine was shared (load
    1.6-4) and one mode's best moved up to 10 % between rounds:

    | Mode | A9L DBG1 | A9L now | RUTH DBG1 | RUTH now |
    |---|---|---|---|---|
    | Nothing armed | 0.383 s | 0.381 s | 0.497 s | 0.500 s |
    | `track_writes` | (no tap) | 0.434 s (+14 %) | (no tap) | 0.505 s (+1 %) |
    | Read heat | | 0.409 s (+7.5 %) | | 0.526 s (+5 %) |
    | A write watchpoint that never fires | 0.526 s (+37 %) | 0.432 s (+14 %) | 0.651 s (+31 %) | 0.547 s (+9 %) |
    | A breakpoint whose condition never holds | 0.412 s (+8 %) | 0.422 s (+11 %) | 0.536 s (+8 %) | 0.517 s (+3 %) |
    | Read heat and the watchpoint | | 0.451 s (+18 %) | | 0.553 s (+11 %) |

    A run with nothing armed is unchanged. A watchpoint costs about a third of what it did. A
    conditional breakpoint is unchanged within the noise: its condition is evaluated each time
    the PC reaches it, as before. What a watchpoint still costs is the tap's per-instruction PC
    and per-write writer store, which the last-writer record needs.

- **LW1 and LW2 ported 2026-11-29.** Covers `src/census.rs` and the session's `census`,
  `probe`, `sweep` and `axis` (`src/session/workbench.rs`); `src/ledger_edit.rs` (the in-place
  writer), `src/draft.rs` (the draft, its label rules, `reverify`'s image checks) and the
  session's draft commands `draft_open`, `draft`, `define`, `define_lookup`, `set_label`,
  `attach_evidence`, `drop_entry`, `draft_diff`, `draft_write`, `draft_discard` and `reverify`
  (`src/session/authoring.rs`); their eec-bench requests (`reverify` with `ledgers` and
  `ledger_write`); the UI's Authoring window (View > Authoring); and the proofs in
  `tests/census_t4j1.rs`, `tests/census_ruth.rs`, `tests/probes_a9l.rs`,
  `tests/ledger_draft.rs` and `bench/tests/ledger_lw2.rs`. HX3's live text editor and preview
  (`draft_text`, `draft_preview`) came with the HX3 port (below).
  - **8065.** Lookups, stubs and call sites are program-database locations: a census row reads
    `1:0x2182`, a stub `8:0x26AA`, a call site `0:0x9A4E`. The cursor records a return address
    without its bank, so it is matched to a lookup call in any bank (`census::call_for_return`).
    The bench conditions drive raw A/D inputs, which an 8065 reads through its external
    converter, so on an 8065 `census` asks for `plant: "engine"`. A draft writes addresses as the
    ledger spells them (`1:0x2182`); `define_lookup` takes `bank:addr` and refuses a bank the run
    did not read it in; `reverify` reads a reference in its bank. `axis` checks the bank, but on
    RUTH it found no normaliser until AN1 gave lookup returns their bank (below).
  - **RUTH's lookup entries push the PSW before the hook** (`pushp`, 8:26AA, 8:2802), so the
    caller's return address is under the top of the stack. FACT (listing 8:26AA-8:26BB, 8:2802;
    run: the census's raw returns were PSW words such as 0xE010, inside code at 8:E010). The
    table cursor now also keeps the two stack words under the top (`deeper_callers`), and the
    census takes one when it is a lookup call's return address. With that RUTH's census verifies
    the inline base-word rule on bank-8 stubs and decodes 67 gated lookups (it found none
    before).
  - **Census heat** (the branch's `heat: true`): each condition counts its data reads, and the
    sum is added to the session's read heat, so the Hex window's heat shows what the conditions
    read. RUTH at idle and part load: 9,849 bytes read.
  - **Files.** A draft reads and writes only the ledger file it was opened on (the image's
    ledger, the strategy ledger an extends ledger names, or a file the user names) and evidence
    logs in `evidence/` beside it. There are no built-in ledgers or repository paths: a
    measured evidence log is named relative to the ledger's folder, and a relative `log` an
    older ledger names relative to a folder above it (GUFB's `research/05-hardware-io/...`) is
    found in the nearest folder above that has it. Evidence gains `expect` (ledger-format §4.4).
    Two of GUFB's evidence logs (p23, p24) loaded A9L.bin from where `roms/MOVED.tsv` moved it;
    their load lines now name `GUFB/roms/A9L.bin` (same SHA-256).
  - **`reverify`** reads the reference member's own bytes (a session's machine carries RUTH's
    PATS route patches, which made `scalar.pats_enable` differ) and replays logs in sessions
    matched to the ledger being checked. Passes: T4J1 134 checks (97 references), VET1 99 (56),
    RUTH 646 (529), GUFB 247 with its 28 logs replayed.
  - **The Authoring window** drives the session's draft (`Machine::authoring_command`), the same
    commands eec-bench sends; the window keeps no draft of its own. A census runs on another
    thread in a copy of the image and its edits (`Session::census_copy`); on an 8065 only the
    engine conditions; with Heat its reads go to the session's read heat. Show in Hex selects a
    lookup's address in the Hex window.
  - **Proofs.** T4J1's census reproduces the hand census (142 read, all 78 hand-scanned gated
    lookups). A9L on bench and engine names 116 of GUFB's 123 tables and curves (the branch:
    117); with the research's two calibration edits, 4 more. On A9L a spark cell is 1/4 °, an
    open-loop λ cell 1/128, and `spark_base`'s axes are the ledger's. RUTH: 266 lookups read at
    idle and part load, all in bank 1 and all named by its ledger. Every entry of the GUFB,
    T4J1, VET1 and RUTH ledgers dropped and defined again gives the file byte for byte (GUFB 292
    entries, T4J1 260, VET1 264, RUTH 855). On RUTH `function.f_2182` dropped from a temp copy
    and defined from the run comes back as `1:0x2182` with the ledger's reference pairs and call
    site 0:0x9A4E, is written and reads back in bank 1.
  - **Open.**
    - The purge curve (`function.purge_duty_am`) is no longer read in `engine-purge`. GUFB
      purges only below 230 °F (FACT, `function.purge_timer`'s note, A9L_lst.txt). On the
      engine simulator held at 2500 rpm and 25 % with no road speed, ECT passes 230 °F before
      the 165 s delay ends and is 254 °F at 276 s, and Cprgtmr (0x14A) stays 0. Whether the
      held engine's cooling with no road air is right is a plant trace. The census test lists
      the curve as open.
    - `axis` and `lookup_details` on RUTH: details reads the call sites from the top of the
      stack (PSW words on RUTH) and decodes them in the current bank, so `axis` finds no
      normaliser there and `define_lookup` takes its call sites from the census's matching
      instead. **Fixed with AN1** (above: returns carry their bank).
    - RUTH's stubs 8:26BA and 8:271D are not used by the census's rules: one or two
      mismatches each. INFERENCE: a return address matched in the wrong bank, since several
      banks share an address. A bank for the return would settle it. **Settled with AN1:** with
      banked returns, both have no mismatch and are used.

- **AN1 ported 2026-11-30.** Covers `src/slice.rs`, `src/session/analysis.rs`, the session
  and `eec-bench` commands `slice`, `find_value` and `callgraph` (`Program::neighbours` gives the
  call graph's edges to the command and the UI alike), and the UI's Program window, the
  references arrow and tooltip and the coverage strip in the disassembly (see "AN1 as built"
  under Phases for the branch).
  - **What differs from the branch.**
    - `find_value` and the slice run in the session, so the UI, eec-bench and a future MCP
      server share them. The branch kept the value search in the window, and its slice took a
      `details::Scope`.
    - A lookup call's table or curve address comes from the census's address rules, not from
      the branch's `details::call_arguments`, which main lacks. A call that carries inline
      argument bytes is decoded by the inline base word first (RUTH's 4-byte stubs; `base+constant`
      before such a call belongs to another lookup, 0 of 7 on 8:26BA); any other call by
      `base+constant` (A9L).
    - Coverage is the session's execution count since the load (AN0's `Counting`), always on.
      The branch counted only while the Program window was open. View > Coverage shows or
      hides the strip.
    - The disassembly's references tooltip keeps the bank definition first on an 8065.
    - The Program window has a "Find function" box (an address, `8:271D`; Enter selects the
      function holding it). RUTH has 1,004 functions.
    - main's `ui/shoot-linux.sh` already had the branch's Linux harness; it now spreads the
      Program window, and `EEC_UI_OPEN` takes `program` and `coverage`.
  - **8065.** Every location is a `program::Loc`: banked calibration in the slice (`1:0x4260`,
    read at `8:0x5F91`); RAM below 0x2000 unbanked; the call graph across banks; the value
    search over registers and RAM from 0x24 (past the 8065's SFRs and stack pointers), read
    without side effects.
  - **Proofs** (`tests/analysis_a9l.rs`, `tests/analysis_ruth.rs`, `ui/src/program_window.rs`).
    - A9L matches the branch:
      - `find_value` leaves 15 candidates after doubling the RPM and 4 after halving it:
        Rpmx4 0x00AE, 0x0162, 0x00C6, 0x029E.
      - The slice from Saftot reaches `table.spark_base` (at 0x573E, depth 11) and
        `table.spark_lom_sea` (at 0x56FA, depth 10). Its size is 1072 instructions, 89 RAM
        bytes and 152 calibration addresses (the branch: 158). There are 6 unresolved lookup
        calls.
      - The table routine has 8 callers.
    - RUTH:
      - `find_value` finds `ram.rpmx4` (0x0176) the same way, among 20 candidates.
      - The slice from the spark word 0x121E reaches 7,765 instructions, 890 RAM bytes and 747
        calibration addresses. All of them are in bank 1, read from code in banks 0, 8 and 9.
      - The slice includes the blend-weight curve 1:0x4260, through 8:5F91's inline word (the
        ledger's call site).
      - The base-spark tables' shared call 8:6363 is listed as unresolved: its callers pass the
        table address in a register.
      - `callgraph` 8:271D depth 1 has 81 callers in banks 0, 8 and 9.
  - **Lookup returns carry their bank** (its own commit, fixing the two open items below).
    - **Where the bank comes from.** The table cursor records each return address with a bank.
      - For the top of the stack, the bank is the program bank the lookup ran in (`ret` keeps
        the bank).
      - For a word under a PSW image, the bank is that image's MB field (bits 13-10). FACT,
        HWREF: a `rombank n; call` changes MB only after the next instruction, the entry's
        `pushp`.
      - A word above that is no PSW image (bit 14 clear) leaves the bank unknown.
    - **How it is used.** `census::lookup_returns` is the one rule, and `call_for_return`
      matches in the return's bank.
      - `lookup_details` takes its call sites from it and decodes them in their bank: the
        program database's starts and inline arguments.
      - `axis` finds normalisers through banked returns, and steps over a call's inline
        argument bytes to the block before.
    - **RUTH census (idle, part load).** The inline base-word rule on 8:26BA goes from 59
      matches and 2 mismatches to 59 and 0, and on 8:271D from 92 and 1 to 92 and 0. 8:26B5
      goes from 10 and 1 to 10 and 0. The census now uses the rule on all three.
      - Gated lookups with an address go from 66 to 158; without one, from 163 to 39.
      - The INFERENCE above is now FACT: the mismatches were returns matched in another bank.
    - **RUTH `axis` at idle.** Of 108 table axes whose ledger names a source curve, `axis` now
      finds one for 80 (none before). 54 are the ledger's curve; 26 differ, mostly
      `ambiguous` picks among long candidate lists.
    - **Example.** `lookup_details` 1:0x2890 gives the call site 8:0x5A82, with its row and
      column read from RAM 0x00BF and 0x00BD.
  - **Open.**
    - The slice is static. A slice at one operating point (through the tap's last writers)
      would narrow it.
    - A call that takes its table address in a register from its callers is unresolved in the
      slice. RUTH's base-spark call 8:6363 is one.
    - On RUTH, 26 `axis` picks differ from the ledger. Each needs a probe of its candidates.
    - The UI's own lookup details (Instruments) still read the top of the stack: that path
      has no program database. The session's do not.

- **HX3 ported 2026-11-30.** Covers `src/visual.rs` (bytes as a table, curve or words; the
  column-count guess), `Draft::set_text` and `Draft::check_text` (problems typed with their
  line, `draft::TextProblem`), `StrategyLedger::preview_definition`, the session's
  `draft_text`, `draft_preview` and `view_as` (`src/session/view.rs`) and their eec-bench
  requests, the Authoring window's Text mode and Preview, the Hex window's View tab, and the
  proofs in `tests/view_as.rs` and the UI's machine tests.
  - **What differs from the branch.**
    - The preview lives in the session, not in the UI's machine: `Session::naming_ledger` and
      `naming_definition` name the image (the draft's while its preview applies, else the
      verified one), and the region map, `lookups`, `undefined`, `definition` and the details
      bundle all ask there. The UI's machine only follows it (`Machine::sync_naming` after
      every draft command makes Instruments' definition the preview's), and the Hex window
      rebuilds its map when `Session::naming_generation` moves. The Authoring window's Text
      mode edits the session's draft through `draft_text`, so eec-bench and the UI share one
      editor core. The preview ends when the window closes.
    - `details::call_arguments` (main had the private `arguments` only) is public; the code's
      column guess decodes each lookup call in its own bank and gives the table as a
      data-bank location (`visual::CodeColumns`).
    - **Directly indexed tables** (the branch's open item): `visual::indexed_columns` finds the
      instruction that forms the table's address (a program-database `addr` reference), the
      word add of an index register a few instructions on, and, earlier in the block, the
      multiply of that index by a constant with only adds (the column) between: the constant is
      the row stride. GUFB's `adaptive_cells` (`ml2b R30,a` at 0x47AC, `ad3w R38,Rfc,382`,
      `ad2w R38,R30`, `ldb R38,[R38]`) now guesses 10 from the code, so every GUFB table's
      guess equals its defined count, the phase table's acceptance as written.
    - A draft that marks the image's member `definition_differs` previews nothing for it
      (`StrategyLedger::marks_definition_differs`), as the verified ledger withholds it.
    - `draft_text` also returns `lines`: each problem with its line in the text. The UI's
      console lists the typed text's problems (its lines are the editor's), not the rendered
      draft's.
  - **8065.** `view_as` takes and gives banked addresses and keeps a range in one bank; the run
    source matches the bank the table was read in. On RUTH after a warm idle, of the 115 bank-1
    tables the run gives the count of 61 and the code 21 (calls in banks 8 and 9, such as
    1:3E8A from 9:2BB6), every one equal to the ledger's; the bytes decide 23 (17 right) and 10
    are flat (all cells equal). A RUTH table entry renamed in the draft text is previewed at its
    bank-1 address and not at the same address in bank 8.
  - **Proofs** (`tests/view_as.rs`, `ui/src/machine/tests.rs`).
    - GUFB, from a fresh load: all 24 tables guess their defined column count, 23 from lookup
      calls and `adaptive_cells` from its row stride. The bytes alone get 16.
    - T4J1 (its ledger declares a definition on main): a table the run read, with the preview
      on, leaves `definition`, `undefined`'s named set, the region map and `lookup_details`
      when its entry is cut from the draft text and returns when it is typed back; the draft
      is the file again. A text that does not load keeps the last preview and lists its
      problems with lines; a syntax error is refused. With the preview off the verified ledger
      names it again. The UI test does the same through the machine: the Hex tree
      (`hexmodel::ledger_rows` on the naming ledger), the region map's entry at the address,
      and Instruments' definition.
    - No test writes a ledger: the drafts are changed in memory only.
  - **The calibration editor (CE0, D9).** HX3 edits the ledger (what the bytes mean), not the
    image's bytes; the View tab only reads. CE0's `set_cal` targets resolve against the
    verified ledger, never a preview, so an unverified draft cannot steer an edit of the image;
    D9 (code never editable) is untouched, since nothing here writes ROM. The View tab is where
    CE5's raw editing of an undefined range can later start; this port adds no edit path of
    its own.
  - **Open.** Word tables (none in these strategies), live re-parse on every keystroke (the
    editor applies after a 0.4 s pause), and the direct-index rule for strides formed by a
    shift rather than a multiply (not looked for; RUTH's 10 flat and 6 wrongly guessed tables
    have not been traced for how their code indexes them).

The "as built" sections below for the other phases describe the branch. They are not on `main`
until ported.

**Scope:** `eec-emu` core (`src/`), the command layer (`src/session/`, so `eec-bench` and the
future MCP server get every feature), `eec-ui`.
**Builds on:** [definition-workbench.md](./definition-workbench.md) (identity, discovery, probes,
ledger, remap, agent interface), [strategy-engineering.md](./strategy-engineering.md) (Track A:
lifting to C), [ledger-format.md](./ledger-format.md). The side-by-side view of two strategies is
its own plan, [strategy-compare.md](./strategy-compare.md), which shares this plan's program
database and hex view.

## Goal

Make the emulator the place where a strategy is understood, not only run:

1. **Analysis:** every function, call, jump table, RAM variable, calibration read and
   cross-reference of a strategy, in one program database that the static walk builds and the
   running emulator confirms.
2. **Debugging:** breakpoints and watchpoints with conditions, step over and out that understand
   inline call arguments, "who wrote this byte", and stepping backwards in time, all in the
   command layer so a script or an agent can debug as well as a person.
3. **Decompilation:** readable pseudo-C for any routine, with names, units and table lookups from
   the ledger, and a badge that says on how many recorded entry states the lifted form matched the
   emulator.
4. **Interactive ledger creation:** the census, probes and entry writing that were done by hand
   with Python scripts for GUFB, T4J1 and VET1 become tool commands and a UI, so defining a
   strategy is a guided loop with the evidence captured as it is produced.

The rule that carries through: **the static analysis proposes, the emulator confirms**. Every
derived fact is INFERENCE until a run or the ROM bytes make it FACT, as in the research corpus.

## Already in place (2026-11-22)

| What | Where | Limits |
|---|---|---|
| Static walk from reset, vectors, jump tables and pushed return addresses; per-byte code map (code, program, jump-table cell, pointer, instruction start); inline-argument sites | `src/identity.rs` (`CodeMap`, `call_arguments`) | No function boundaries, no basic blocks, no cross-references kept; 8061 only |
| Code signature per instruction (bytes hash, shape hash with the immediate zeroed); `compare` gives counts only | `src/identity.rs` (`CodeSignature`, `CodeDiff`) | Compares by address, no alignment (see strategy-compare.md) |
| Lookup routines found by pattern; every lookup recorded with its callers | `src/tables.rs` (`TableCursor`) | Dynamic only: a call no run makes is not seen |
| Argument sources and stores after a lookup call (nearest write before the call) | `src/details.rs` | INFERENCE, base registers read now, not at the call |
| PC breakpoints, single step, break on illegal opcode or watchdog, trace ring, disassembly with follow PC | `ui/src/machine.rs`, `ui/src/panels/disasm.rs` | **UI only**: the session has no debug commands, so neither `eec-bench` nor an agent can set a breakpoint |
| Snapshots (`Cpu`, `Bus`, `Periph`, plant are `Clone`), deterministic replay of a command log, RAM diff between snapshots | `src/session.rs` (`Snapshot`, `Restore`, `Diff`), `tests/snapshot.rs` | No reverse execution |
| Labels for registers and RAM from the ledger | `ui/src/labels.rs`, `[ram]` entries | Names only, no types in the disassembly |
| The census and probe workflow, by hand | `research/05-hardware-io/{a9l,t4j1,vet1}-definition/probes/*.py`, `*.jsonl` | `gen.py` writes the run scripts, `merge.py` and `census.py` build the census, `gated.py` does the static scan, `ab_gen.py` writes the A/B pokes; the traces are hand-written Markdown |

## Design principles

1. **One program database (PDB), many views.** Disassembly, xrefs, call graph, decompiler, compare,
   census and the ledger editor all read the same data. It is built from the image alone
   (deterministic, no hash maps in its output order) and overlaid with what runs observe.
2. **Static then dynamic.** A static fact is checked against a run wherever a run can reach it:
   a call target, a base register value, a jump-table entry, a variable's width. Disagreements
   are reported, never silently resolved.
3. **Everything through the command layer.** Every feature is a `Command` with a plain-data
   `Response`. The UI is one front end; `eec-bench` and the MCP server get the same thing.
4. **The core stays dependency-free.** Graph layout, C emission through a compiler and MCP live in
   other crates.
5. **No new trust in the UI.** The cockpit keeps ui-polish §1 (no provenance in the UI). Authoring
   (labels, evidence, sources) has its own surface; see decision 2.
6. **8061 first, banks designed in.** Addresses in the PDB are a `(bank, addr)` pair from the
   start, with bank 0 for every 8061 image, so EEC-V (after `eec-v.md` V2 and V3) does not need a
   rewrite.

---

## Part 1: Program database and analysis (AN)

### 1.1 What the PDB holds

New module `src/program.rs` (name open), built on `identity::code_map`:

| Item | How it is found | Label |
|---|---|---|
| **Functions**: entry, blocks, exits, shared tails | Entries: call targets, vectors, jump-table entries, pushed return addresses. Blocks: split at every branch target. A block reached from two entries is a shared tail, kept once and linked to both | FACT (bytes and walk) |
| **Control-flow graph** per function, **call graph** across functions | From the decoded branches, calls and `skip` | FACT |
| **Inline-argument calls** with argument count and meaning | `identity::call_arguments`; argument roles from the lookup stubs (`details.rs`) | FACT for the count, INFERENCE for the role |
| **Interrupt context** of each function: which vector reaches it, background loop or both | Reachability from each vector and from the reset path | FACT (static), confirmed by a run |
| **Base registers** (`Rf0`, `Rf8`, …) and their value | Constant propagation from the reset path; checked at run time to never change after init | INFERENCE, FACT once a run confirms |
| **Cross-references**: code to code, code to RAM, code to calibration (base + offset resolved), calibration to code (jump-table cells) | Every operand with an address, with base registers resolved | FACT where the address is direct, INFERENCE where it uses a resolved base |
| **RAM variable inventory**: every RAM byte or word read or written, width, signedness, readers and writers | From the instruction kind (`ldb`, `ldsbw`, `stw`, …) | FACT per access; a "variable" (a grouping of accesses) is INFERENCE |
| **Calibration reads** that are not lookups: scalars and flags (`jb`/`jnb` on a calibration-loaded register) | Workbench phase 2, delivered here | FACT per read |
| **Idioms**: lookup calls, normalisers, first-order filters (`x += (in - x) * k`), down-counting timers, saturating adds, 32-bit shifts and multiplies, bit flags | Pattern matchers over the IR (Part 3) or the decoded instructions | INFERENCE, named as such |
| **Dynamic overlay**: execution count per instruction, observed indirect targets, min and max and last value per RAM variable, first and last time seen, and a data-read count per ROM byte (the read heat of §5.2) | A per-run hook in `Bus`/`Cpu`, cleared on load | FACT for that run |

Computed on load (the identity walk already runs then); measure the time on the largest image and
move it off the UI thread if it exceeds 100 ms in a release build.

### 1.2 Analysis views and commands

| Command (session) | Returns | UI |
|---|---|---|
| `functions` | Every function: entry, size, callers, callees, context, ledger name if any, execution count | Functions list (sortable, filter by name or address) |
| `xrefs addr` | Every reference to and from an address, typed (call, jump, read, write, table cell) | "References" popover on any address in disassembly, hex or decompiler |
| `callgraph root depth` | Subgraph as nodes and edges | Graph pane (layout in the UI crate) |
| `slice addr direction` | Backward slice (what feeds this RAM variable or register at this instruction) or forward slice (what it feeds), within and across functions, stopping at RAM variables | "Where does this come from" on a variable |
| `signal_path from to` | The chain from an input (an A/D channel read, an HSI capture) to an output (an HSO command, an LSO bit) through RAM variables and lookups | "Signal path" view: ECT A/D to the normaliser to the spark table to Saftot to the HSO command |
| `find_bytes pattern` | Byte pattern with wildcards (`A0 ?? 30 *2`) | Search bar (hex and disassembly) |
| `find_code pattern` | Instruction pattern with operand wildcards (`ad3w R38, Rf?, *`; `call 0x74AF`) | Same search bar, code mode |
| `find_value` | RAM addresses whose value satisfies a filter, narrowed across runs ("changed", "rose", "equals 3000 ± 50", "proportional to input X") | "Find variable" panel: set RPM to 800, narrow; set 2400, narrow; the RPM variable is left |
| `coverage` | Functions, blocks and lookup call sites reached by the runs so far, against the static set | Coverage tint in the disassembly and functions list |

`find_value` is the cheapest way to find RAM variables in a strategy with no notes: with raw
inputs (`set_ad`, `set_pip_rpm`) it needs no plant profile.

### 1.3 Name propagation

Once one strategy is named (GUFB, CZAW0, VET1), propose names for another by matching functions
(the matcher in strategy-compare.md §4). A proposed name is INFERENCE with the match score and the
source strategy; it becomes a ledger entry only through the ledger workbench (Part 4), where a
census run confirms the layout.

---

## Part 2: Debugger (DBG)

Breakpoints move from `ui/src/machine.rs` into the core, so the UI, `eec-bench` and an agent share
one implementation. The UI's stepping tests move with them.

### 2.1 Stops

| Stop | Notes |
|---|---|
| PC breakpoint, temporary, with hit count and condition | Condition in the expression language (§2.4) |
| Log point | Prints an expression and does not stop |
| Watchpoint: read, write or value change, on RAM, an SFR, the calibration or a range | A bus hook, active only while a watchpoint is set, so the run is not slowed otherwise. Measure the cost and state it |
| Interrupt entry (per vector) and RETI | |
| Peripheral events: HSO command written, LSO bit change, A/D conversion of a channel, HSI FIFO pop, watchdog service | From `Periph`'s existing change logs |
| Lookup of a given table or curve | From `TableCursor` |
| Emulated time or instruction count | Already a run length; becomes a stop too |
| Illegal opcode, watchdog reset | Exist in the UI today |

### 2.2 Stepping

- **Step over** a `call`/`scall`, including calls with inline arguments: the return lands after
  the arguments (`identity::call_arguments`), so step over continues there, not at the next
  decoded byte.
- **Step out** to the caller's return address, with interrupts allowed to run underneath. Correct
  across PUSHP in ISRs.
- **Run to cursor**, **run until RETI**, **run until the background loop comes round**.
- **Call stack** reconstructed from the stack and the PDB's call sites, with the ISR frames
  marked.

### 2.3 Write history and reverse execution

- **Last writer per address:** for every RAM and SFR address, the PC and instruction count of the
  last write. About 8 K entries of 10 bytes, updated on each write. "Who wrote this byte" is then
  one lookup from the hex view, the watch list or the decompiler. Keep it always on if it costs
  under 3 % of run speed; otherwise behind a switch.
- **Reverse execution (time travel):** the machine is deterministic and `Clone`. Keep keyframes
  (a snapshot every N ms of emulated time, a bounded ring) and the command log; "step back" is
  restore the last keyframe before the target and run forward to the instruction before. On that
  base: reverse step, reverse continue to a breakpoint, and "run back to the last write of
  address X". Measure the snapshot size first; share the ROM between snapshots unless it was
  edited.
- **Trace to file** with filters (address range, function, ISR only), for diffing two runs
  (strategy-compare.md §6).

### 2.4 Expression language

One small grammar for conditional breakpoints, log points, watch expressions and `find_value`
filters: registers (`R30`, `PSW.C`), memory (`byte[0x1234]`, `word[...]`, `sword[...]`), ledger
names (`ram.rpm`, `scalar.idle_target`) with their scaling (`ram.rpm.raw` for the raw value),
arithmetic, comparisons, `&&`, `||`. Where a name exists in the routine language (`rpm`, `mph`),
it means the same thing. Parsed in the core, no dependency.

### 2.5 Watch and inspect

- **Watch list:** expressions, shown raw and scaled with units from the ledger, highlighted on
  change.
- **Data inspector** and **hex view:** Part 5.

---

## Part 3: Decompiler (DC)

The aim is a reading aid that is never wrong without saying so, not a compiler front end. It is
the interactive face of strategy-engineering Track A, and shares its IR and harness.

### 3.1 Pipeline

1. **Lift** each decoded instruction to a small IR with explicit flags (Z, N, C, V, VT, ST) and
   explicit memory effects (odd-word A0 toggle, the zero register, SFR reads with side effects).
2. **Check the IR against the emulator**: an IR interpreter (Rust, in the core) runs every
   instruction the identity walk reaches in the 113 public images from random register and RAM
   states, and must write what `cpu.rs` writes, flags included. This is the proof that the
   lifter and the emulator agree, before anything is built on it.
3. **SSA and dead-flag removal** within a function: most flags are never read.
4. **Idiom recovery** (§1.1 list): `lookup2d(table.spark_base, rpm_norm, load_norm)`,
   `filter(&ect_f, ect, k)`, 32-bit arithmetic, saturation. Unrecognised sequences stay as plain
   expressions.
5. **Structuring:** if/else, loops and switches from jump tables; `goto` where the code does not
   structure (shared tails, jumps into the middle of routines are common in Ford code).
6. **Naming and types** from the ledger: RAM variables, tables, curves, scalars and flags by name;
   units as comments (`/* °F = raw * 1.8 - 40 */`).

### 3.2 Two outputs

- **Pseudo-C** for reading: in the UI next to the disassembly, with the same cursor (click a line,
  the instructions it came from are highlighted, and the other way round).
- **Checked C** (Track A): compilable, with intrinsics for the driver layer
  (`hso_schedule`, `timer_now`). Compiled and compared in a separate crate (it may use `cc`).

### 3.3 Verification badge

Each function shows how far its lifted form is checked: "IR matched the emulator on N recorded
entries (M distinct paths)". Entry states are recorded at each call during the built-in routines
(they need the PDB's per-function read set, §1.1). A function with no recorded entry says so.
The badge is the decompiler's equivalent of a FACT label.

### 3.4 Interactive

Rename a function, variable or local; retype a variable (width, sign, scale); add a comment.
Renames of RAM variables and functions are ledger entries (Part 4) with their evidence; local
names and comments are notes (decision 3).

---

## Part 4: Interactive ledger creation (LW)

Today a strategy is defined in four manual stages (T4J1 README "How the census was made"): run
seven conditions with generated scripts, merge `undefined` outputs into a census, trace each
batch in the listing, and confirm with A/B pokes. Each stage becomes a command and a UI.

### 4.1 Census as a command

- `census conditions=[koeo, crank, idle, part, wot, decel, cold]`: runs each condition from a
  fresh load, calls `undefined` before and after, and returns the census table (lookup, kind,
  layout, conditions that read it, return addresses, base register and offset, read count, stores
  after). The conditions come from the plant profile where the strategy has one, otherwise from a
  raw-input set (A/D counts, PIP rate, BP and VSS frequencies), the same inputs `gen.py` writes.
- Static rows come from the PDB (every lookup call site, short calls included, which `gated.py`
  misses), so "gated: no run read it" is computed, not hand-scanned.
- Output: `census.tsv` in the same columns as the hand-made ones, so the existing files diff
  against it. **Proof:** the tool's census of T4J1 reproduces the hand-made `census.tsv` rows for
  the 143 read lookups, and lists at least the 82 rows the hand scan marks gated.

### 4.2 Probes as commands (workbench phase 3)

- `probe cell|scalar|input change watch=[...]`: from a snapshot, run twice (stock and changed) for
  the same time, report every watched variable and output that moved and by how much, and the
  ratio (the unit). Attaches its command log as evidence.
- `sweep input from to steps watch=[...]`: steps an input, records the watched variables, fits a
  linear scale and offset, and reports the fit and its residual.
- `axis table`: links each axis to the normaliser whose output equals the position in the same
  pass, inverts the normaliser at integer outputs, and proposes breakpoints (A9L: fn8CDE gives 500,
  700, … 4000 RPM).

### 4.3 Ledger draft

- The session holds a **draft** next to the loaded ledger: `define_table`, `define_function`,
  `define_scalar`, `define_flag`, `define_ram`, `define_axis`, `set_label`, `attach_evidence`,
  `drop_entry`. Each is validated against ledger-format (sections, labels, evidence rules §3)
  as it is made, and logged like every state-changing command.
- **Label rules enforced:** FACT needs evidence of kind ROM bytes, code or run; a probe result
  attached as evidence makes its field FACT for the reference image only (ledger-format §3.3).
- `draft_diff` against the file, `draft_write` to the file. The writer edits the TOML in place,
  keeping comments and order (a line-level writer over `src/toml.rs`'s subset), so a reviewed
  ledger diffs cleanly. Evidence logs are written next to the census
  (`research/05-hardware-io/<strategy>-definition/probes/`), as the hand-made ones are.
- `reverify`: reruns every entry's evidence log and flags entries whose result no longer holds
  (an emulator change, a ledger edit).

### 4.4 UI

- **Census board:** one row per lookup, scalar and flag, with its state (defined, read and
  undefined, gated), coverage tint, and progress. The work queue for a strategy.
- **Define panel:** opened from a row, a table or curve in Instruments, or an address anywhere.
  Prefilled from `lookup_details` (layout, cells, call sites, argument sources, stores after) and
  the axis proposal; buttons to probe, sweep and attach the result; label selector with the rules
  above.
- **Transfer from a related strategy:** with the compare matcher, propose entries for strategy B
  from strategy A's ledger where the calling code matches (GUFB to GUFA and GUF1; the two CZAW0
  keys; the two CBAZ0 keys), addresses moved, every field INFERENCE until B's census reads it with
  the same layout.

### 4.5 Agents

All of Part 4 is commands, so the MCP server (workbench phase 6) exposes it unchanged. The loop
an agent runs becomes: `census`, pick an undefined row, `lookup_details`, `slice`, `probe`,
`define_*` with evidence, `reverify`. The blind test of workbench phase 6 (a strategy with no notes,
checked afterwards against a public definition) is this plan's acceptance test too.

---

## Part 5: Hex workspace (HX), after ImHex

ImHex (screenshots the owner supplied, 2026-11-22: hex editor, data inspector, pattern editor and
pattern data tree, bookmarks, find, data information, data processor) is the model for how raw
bytes are shown and worked. The difference that shapes everything: ImHex learns a file's
structure from a pattern script; here the structure comes from the **ledger** (what the bytes
mean) and the **PDB** (what the code does with them), and RAM is live while the emulator runs.

### 5.1 What carries over

| ImHex | Here | Why it differs |
|---|---|---|
| Hex editor: bytes coloured by the pattern field that covers them, segment labels, selection box, the selection's range and size in the footer | Hex view coloured by ledger entry (each table, curve, scalar, flag and RAM variable its own colour) and, where no entry covers a byte, by PDB region (code, inline argument, jump-table cell, fill, unknown data). Footer: `0x9574 - 0x95C3 (0x50 \| 80 bytes)` and the entry and cell under the cursor (`table.spark_base row 2 col 3`) | The ledger is the pattern |
| ASCII column | A decoded column chosen per view: ASCII, signed decimal, or the value in units of the entry under each byte; a disassembly gutter on code rows | The images hold almost no text |
| 16 bytes per row | Row width can follow the entry at the cursor: a table with 10 columns shows 10 bytes per row, so its rows line up as a grid | Tables are row-major byte grids |
| Minimap column | The overview strip (shared with strategy-compare.md §2): region colours plus a heat channel (§5.2) | |
| Pattern data tree: name, colour, start, end, size, type, value; structs expand; favourites | **Ledger tree:** tables (expand to rows and axes), curves (to points), scalars, flags (to bits), RAM variables (values live while running), routines. Type column gives the layout (`table 8x10 u8`, `curve word pairs, y signed`), value column the value in units. Favourites pin to the top. Selecting a row selects its bytes everywhere | RAM entries update live, which a file viewer cannot do |
| Pattern editor with auto evaluate, console | **Ledger editor:** the strategy's draft ledger (Part 4 §4.3) as text in the Authoring window, re-parsed as you type; the tree, colours, inspector and Instruments follow; errors with line numbers in a console pane | No new language: the ledger format is the pattern language. What it cannot express yet is added to ledger-format.md, not to a second language |
| Data inspector: binary, ints of each width, floats, LEB128, characters, strings, time | u8, s8, u16, s16 little-endian (8061 order); the word at an odd address as the bus reads it (A0 toggle); binary with the bit names of any flag entry; the instruction that starts here; every ledger entry covering the byte with its value in units; last writer and read count (§2.3, §5.2) | Floats, LEB128, strings and times do not occur in these images |
| Bookmarks: name, colour, range, comment, lock, show or hide, jump | The same fields, stored per strategy (decision 3), shown in the hex colours, the overview strip and the tree. A bookmark can be promoted to a ledger entry in the Authoring window | |
| Find: strings, sequences, regex, binary pattern, numeric value; range entire, selection or region; results table | Find panel: byte pattern with wildcards (`find_bytes`), instruction pattern (`find_code`), numeric value by width and sign with an optional scale ("650 rpm at 0.25 rpm per count" finds raw 2600), RAM value over time (`find_value`), and strings for the rare images that have them. Range: whole image, selection, a PDB region or a ledger entry. Results table that drives every view | Code-aware search matters more here than text |
| Data information: byte histogram, byte classes over address, entropy over address | The same three plots, with classes that mean something here, plus read heat (§5.2) | |
| Hashes | **Checksums:** the image's own checksum (the Ford 16-bit word sum over its range, and the correction word), the same sum over a selection, SHA-256 (the ledger's member hashes), the strategy and calibration ids | Feeds the checksum fix of workbench phase 5 |
| Undo and redo | Remap edits (`edits`, `undo_edits`) and draft ledger edits, each with its own history | |
| Data processor (node graph and visualizers) | Not built (decision 7). **View selection as:** table heat map with a column-count slider and a guessed count, curve of byte or word pairs, signed or unsigned, so an undefined table can be seen before it is defined | A node editor is a large build for little gain here; derived values are the expression language's job (§2.4) |
| Workspaces | The layouts of ui-polish L15: Debug (disassembly, registers, watch, hex), Hex (hex, tree, inspector, data information), Authoring (census board, ledger editor, define panel), Compare (strategy-compare.md §7) | |

### 5.2 Data information for an EEC-IV image

- **Entropy over address** (256-byte windows): code, tables and fill have different levels, so
  the calibration area of an image with no notes stands out, including 8065 images before the PDB
  covers them.
- **Classes over address** (stacked per window): code, inline arguments, jump-table cells,
  ledger-defined calibration, undefined data, fill. The PDB's map as a chart.
- **Byte histogram**, for the whole image or a region.
- **Read heat:** per ROM byte, how often the strategy read it as data in the runs so far. Bytes
  read that no ledger entry covers are the undefined scalars, flags and tables: the strongest
  pointer to what to define next. Shown as a plot and as the overview strip's heat channel.
- In the compare window each plot shows both images.

---

## Phases

| Phase | Delivers | Needs | Proof |
|---|---|---|---|
| **AN0** Program database | `src/program.rs`: functions, blocks, CFG, call graph, xrefs, base registers, RAM inventory, scalars and flags; `functions`, `xrefs`, `coverage` | identity walk | On A9L: every function SAD's listing names starts where the PDB has an entry; every lookup call site `tables.rs` records at run time is in the static set; base registers equal their run-time values. On all 113 images: no function overlaps another except shared tails |
| **AN1** Analysis views | Functions list, references popover, call graph pane, `find_bytes`, `find_code`, `find_value`, `slice`, coverage tint | AN0 | `find_value` alone finds A9L's RPM variable from two RPM settings; `slice` from Saftot reaches the spark tables 0x9574 and 0x95C4 |
| **DBG1** Debugger in the core | Breakpoints (conditional, log points), watchpoints, step over and out, call stack, expression language, last-writer table; the UI moves onto them | none | The UI's existing stepping tests pass against the core; a watchpoint on Saftot stops at the instruction the research names; run speed with no watchpoint within 3 % of today |
| **HX1** Hex workspace | Hex view with ledger and PDB colours, decoded column, row width following the entry, overview strip, selection footer, ledger tree (live RAM values), data inspector, bookmarks; edits through the remap layer once workbench phase 5 lands | AN0 | On A9L every GUFB table and curve is coloured at its ledger address and size, and with the row width following a table each of its rows is one hex row; the tree's live RPM equals the dashboard's |
| **HX2** Data information, find, checksums | Entropy, classes, histogram and read heat; the find panel with ranges and results; the checksum panel | AN0, AN1 | On A9L the checksum panel's sum is 0, and becomes non-zero when one byte is poked; after a GUFB census run every byte the read heat marks is in a ledger entry or in its "read, not defined" list, and each listed byte is checked in the listing |
| **LW1** Census and probes | `census`, `probe`, `sweep`, `axis` | AN0 | T4J1 census reproduces the hand-made rows (§4.1); A9L probes give spark ° = cell/4 and open-loop λ = cell/128 (workbench phase 3 proof) |
| **LW2** Ledger draft and UI | Draft commands, label rules, in-place TOML writer, `reverify`, census board, define panel | LW1 | A9L's ledger rewritten through the draft commands is byte-identical to the file; `reverify` passes on GUFB, T4J1, VET1 |
| **DBG3** Reverse execution | Keyframes, step back, reverse continue, run back to last write | DBG1 | Step back then forward N times gives the same machine (RAM, registers, peripherals) as the forward run |
| **DC1** IR and its check | Lifter, IR interpreter, equivalence with `cpu.rs` | AN0 | Every reached instruction in the 113 images matches the emulator on random states, flags included |
| **DC2** Pseudo-C view | SSA, idioms, structuring, ledger names, linked cursor | DC1 | A9L's spark path reads as the research describes it (`a9l-tables-and-idle.md`) and every line maps back to its instructions |
| **DC3** Verification badge and checked C | Entry-state recorder, per-function badge; C emission and compare crate (Track A) | DC2, AN0 read sets | Track A's proof: the spark path matches on every recorded entry plus 100,000 random cases |
| **HX3** Live ledger editor and visualizers | The draft ledger as text with live re-parse and a console; "view selection as" table, curve and words, with a column-count guess | LW2, HX1 | Typing an entry for an undefined T4J1 table makes it appear in the tree, colours and Instruments without a reload; the column-count guess equals the defined count for every GUFB table |
| **LW3** Transfer and name propagation | Entry proposals from a related strategy | strategy-compare CMP3 | Proposals for GUFA from GUFB agree with GUFA's own census layouts; precision and recall reported against VET1's hand-made ledger when proposed from T4J1 (if the matcher pairs them) |

### AN0 as built (2026-11-22)

What the proofs found, against the phase table:

- **SAD's listing.** Every `call`/`scall` target of a call the walk reached is a function entry,
  except A9L's console call at 0xD006, into fill, which the walk does not follow (by design,
  `identity.rs`). Every routine label SAD prints before reached code starts a block, except Sub35
  (0x683b), which SAD labels in the middle of straight-line code that nothing jumps to. Twelve
  labelled routines are code the walk does not reach (the short table-entry islands 0x80fe,
  0x8121 and 0x812d, and what only they or unreached code call): a limit of the identity walk, not
  of the database.
- **Lookup call sites.** 25 table, 53 byte-function and 61 word-function sites on A9L, the 139 of
  the research, found statically; every lookup a city-drive routine records comes from one of
  them.
- **Base registers.** A9L sets `Rf0`-`Rfe` from data lists (0x862a), not with `ldw`, so constant
  propagation cannot find them; the value comes from a sandbox run of the reset path (as the
  identity walk's sandbox), and a register is a base only when no reached instruction writes it
  directly other than `ldw` of the same value. The 11 A9L bases hold their values through a run.
  The LA, LA3, LB2, PE and SD8A strategies address calibration absolutely (`[R0+addr]`) and have
  one RAM base or none.
- **Whole on the corpus.** On the 112 public 8061 images (114 in the catalogue on `main`, all whole and consistent when AN0 was ported, 2026-11-29) every reached instruction is in exactly
  one block, every block in a function and every function reached from a root. Two changes to the
  identity walk's output were needed (hashes unchanged; the identity tests pass): the jump-table
  sites with the entries their scans accepted (a table cell later covered by code drops out of
  `table_cells`, which left ANY1's 0x314f-0x3359 with no entry), and the calls whose callee
  returns to its caller's caller.
- **Not in AN0 yet:** names (no `[routine.<id>]` in the ledger until LW2), the dynamic overlay
  beyond execution counts (indirect targets, RAM value ranges, read heat: AN1 and HX2), and
  `slice`, `callgraph` and `find_*` (AN1).

### DBG1 as built (2026-11-22)

On the branch; the port on `main` and where it differs are under "On main" at the top.


- **Core and front ends.** `src/debug.rs` holds the debugger; the session drives it in its run
  loop (`run` stops at what is set, and the step commands), and the UI's `Machine` runs on it:
  the bitmap of breakpoints, the break-on switches and the resume rule moved out of
  `ui/src/machine.rs`, and the UI's 125 tests, its stepping tests among them, pass against the
  core.
- **Saftot.** A write watchpoint on 0x29A stops at 0x2AC8 (`stw R54,[R74+1c]`), twenty runs out
  of twenty, the one writer the research names and the program database finds; `last_writer`
  and `eval ram.saftot` agree.
- **Step over and out by the stack pointer**, not the return address: step over stops after the
  first `ret`/`reti` that leaves SP at or above where it was, step out after the first that
  leaves it above. Over A9L's calls with inline arguments it lands after the arguments.
- **Speed.** Out-of-line hooks keep a run with no tap as fast as before (best of 8 alternating
  runs of 5M instructions: 0.204 s against 0.208 s for the previous commit; the machine varies
  ±15 % run to run). A tap costs about 18 % (last writers on every write), more with a watch
  range, so it is installed only while a breakpoint, watchpoint or interrupt stop is set, or
  after `track_writes`; the plan's "under 3 %" bar for keeping it always on is not met.
- **Not in DBG1:** watch expressions in the UI (the UI has no watchpoint or step-over controls
  yet; the core has them), the data inspector and hex view (HX1), reverse execution (DBG3).

### HX1 as built (2026-11-22)

- **Region map** (`src/regions.rs`): ledger entries first, then recorded lookups, then the
  program database, then the address. All 24 GUFB tables and 99 curves are regions at their
  ledger address and size, and a table's row width is its column count
  (`tests/hex_compare_a9l.rs`).
- **Hex window** (View > Hex, cmd-shift-H): bytes coloured by region (a palette per theme, each
  colour 4.5:1 on the list colour), rows that fit the table at the cursor, a decoded column
  (ASCII, signed, units), the overview strip with the rows in view outlined, the selection footer
  (`0x9574 - 0x95C3 (0x50 | 80 bytes)  table.spark_base row 0 col 0`), and three side tabs:
  Inspector, Definition (the ledger tree; its RAM values are live, and its RPM equals the
  dashboard's, `hexmodel::tests::the_tree_reads_rpm_as_the_dashboard_does`) and Bookmarks.
  The tab is "Definition", not "Ledger": the cockpit keeps provenance out (decision 2).
- **Bookmarks** are the strategy's `notes.toml` (decisions 3 and 8): beside the ledger file when
  it is on disk, else `eec-emu/notes/<strategy key>.toml` in the app's folder (`EEC_NOTES_DIR`
  overrides). The session keeps them too (`bookmark`, `notes`).
- **Not seen yet.** The screenshot harness renders through Metal, so it runs on macOS only; the
  windows were built and unit-tested on Linux, not looked at. Taking shots of them is the next
  check (`docs/plans/evidence/ui-shots/`).
- **Not in HX1:** edits from the hex view (they need workbench phase 5's remap layer), keyboard
  navigation in the hex view, a typed go-to field, and bookmark names other than the one given
  when added (edit `notes.toml`).

### LW1 as built (2026-11-22)

- **The T4J1 census, reproduced** (`tests/census_t4j1.rs`): the tool reads the same 142 lookups as
  the hand census (`t4j1-definition/census.tsv`, whose 143rd row, 0xD9A6, is read outside the
  lookup routines), with the same kinds and table column counts, in about 8 s for the seven
  conditions. Every lookup of the hand scan (`probes/gated.tsv`, 78) is a gated row with its
  address, except one call (0xBF1E) that picks between two tables at run time, which is a gated
  row with no address. The tool also finds unread calls through stubs the hand scan missed
  (0x7551, 0x74DB): 76 gated lookups with addresses and 12 calls without. Each address rule is
  verified per stub: T4J1's table stubs take `ad3w` addresses, its curve stubs inline base words
  (read byte by byte: they sit at odd addresses, where a bus word read models the A0 toggle).
- **A9L** needs no wiring (its ledger's `[signals]`). The bench conditions name 113 of the 123
  tables and curves GUFB defines. `plant: "engine"` adds eleven conditions on the engine
  simulator: crank, warm idle, idle in gear (650 rpm held), part load, a 240 s cruise for canister
  purge (it starts 165 to 220 s after a start), WOT, decel, a -7 °C start, the city-drive
  routine, KOEO and KOER. Bench and engine together (`"both"`, about 50 s) name 117. The engine adds
  closed loop (`hego_jump_mult` and its bias), purge (`purge_duty_am`) and the neutral idle spark
  multiplier (added 2026-11-23, `tests/census_t4j1.rs`).
- **The rest, accounted for:** four need a calibration other than A9L's, as the hand census found
  by poking. Computer-controlled dwell (`[944A]` = 1) gives `dwell_low_temp` (cold) and
  `dwell_high_temp`. An automatic (TRLOAD `[9E5C]` = 4) gives `spkmul_drive` and `isc_air_drive`
  at idle in gear. With those two pokes the census names 121. The last two are never read through
  a lookup routine, so no census sees them. `function.maf` has its own interpolation at 0x2DE0
  (found with a read watchpoint on the curve on a running engine). `table.adaptive_cells` is
  indexed directly.
- **Probes reproduce the research's units** (`tests/probes_a9l.rs`): 4 added to every cell of both
  spark tables moves Saftot by exactly 1.0° (spark ° = cell/4); 16 added to every cell of
  `table.ol_lambda` moves Lambse by 0.1245 λ at part load in open loop (λ = cell/128 within 0.4 %;
  at WOT the WOT multiplier makes it 0.119). A sweep of VPWR gives 0.02718 V per count through
  zero, clipped at 15.94 V above about 600 counts.
- **Axes from the normalisers:** `axis` on `table.spark_base` gives the ledger's RPM columns (500 to
  4000 from `function.rpm_scale`) and load rows (0.05 to 0.75). The row position is read from RAM
  0x00A8, which two normalisers write (`adapt_load_scale` and `load_scale`, the same breakpoints
  on A9L, as the ledger's note on `axis.load` says), so the row is reported `ambiguous`.
- **Not in LW1:** reads outside the lookup routines (the MAF curve, directly indexed tables; the
  read heat of HX2 would find them), names and hints (the hand census's `hint` and `batch` columns stay the author's), and probes that set a
  normaliser's output to settle an ambiguous axis (the hand traces did this; a `probe` with a
  `poke_cal` on the curve does it today).

### LW2 as built (2026-11-23)

What the proofs found, against the phase table:

- **The in-place writer** (`src/ledger_edit.rs`) keeps the file's text and an overlay of edited
  sections. Rendering walks the original lines: an unchanged key keeps its bytes, a changed key
  keeps its `key   = ` prefix, a removed key loses its lines, a new key goes after the last key
  that ranks at or before it in its kind's key order (so `field_labels` follows `label`, as
  GUFB writes it), aligned with its neighbours, and a new entry goes after the last entry of its
  kind. A section dropped takes the comment lines directly above its header. Diffs are per
  section (a line LCS) with the file's line numbers.
- **Byte-identical rewrite** (`tests/ledger_draft.rs`): in GUFB, T4J1 and VET1 every entry is
  changed (207, 148 and 150 dropped; the 79, 34 and 33 that something else needs, such as an axis
  a table uses, RAM a profile reads or the curve a capability needs, get a key added instead,
  because the draft refuses to drop them), then each is defined again from its values. The
  files come back byte for byte. The proof does not have the draft write an entry from nothing
  in the file's own formatting: a new entry is aligned to its longest key, and multi-line
  arrays are wrapped at 100 columns.
- **Checked as it is made:** after every edit the draft is loaded by `StrategyLedger::parse`; an
  edit that adds a problem other than a missing key is refused (an unknown key, a wrong type, a
  dangling reference, a capability's data). Missing keys are listed and block `draft_write`.
  The label rule is enforced on what the draft raises: FACT needs `rom`, `listing`, `static`,
  `lookup`, `probe`, `dynamic` or `test` evidence on the entry; labels the file has are not
  re-judged.
- **`reverify` passes on GUFB, T4J1 and VET1** (`bench/tests/ledger_lw2.rs`): GUFB 245 checks
  (164 references, 24 tables, 28 probe logs replayed, member size and hash), T4J1 109 and VET1 72
  (references and tables; they have no logs). The hand-written logs have no machine-checkable
  result, so they pass when they replay without an error; evidence the draft attaches from a
  `probe`, `sweep` or `axis` carries `expect` (a new evidence key, ledger-format §2.3), which is
  compared exactly. Logs replay in parallel, each once: GUFB takes about 80 s on 4 cores (222 s
  one at a time).
- **Measured evidence end to end:** on A9L, +4 on both part-throttle spark tables moves Saftot
  37.25 to 38.25 °; attached to `table.spark_base` with `field: scale`, the scale becomes FACT,
  the diff is the two lines of `field_labels` and `evidence`, `reverify` replays the draft's log
  (not yet written) and gets the same result, and a changed `expect` fails.
- **UI:** the Authoring window (View > Authoring) shows the census board (live lookups, or a
  census run on the bench or both plants in the background) with each row's state, the work
  queue first and progress; the define panel defines a lookup from the run's record
  (`draft::lookup_entries`, as `define_lookup`), sets keys in the file's value syntax, sets the
  label, attaches code, ROM or cross-reference evidence, and drops entries; the draft's changes
  and problems are below it, with Write and Discard. It was checked by its model tests and the UI
  rules (copy, glossary, theme); the headless screenshot harness needs macOS, so it has not been
  seen on screen here.
- **Not in LW2:** measured evidence from the UI (the window has no probe yet; the bench's
  `attach_evidence` with `measured` does it), a census check of each table's column count in
  `reverify` (the census does it, at 10 to 50 s), and the define panel's axis proposal from
  `axis` (HX3 adds the live editor and visualisers).

### HX2 as built (2026-11-23)

What the proofs found (`tests/hex_data_a9l.rs`), against the phase table:

- **Checksum:** A9L's table is at 0x786A and its range 0x2000-0x9FFF; the word sum is 0, poking
  0x9580 from 0x70 to 0x7F makes it 0x000F (fix 0xFFF1), and undoing the poke makes it 0 again.
  The table and range come from the identity computed at load, because the search for the table
  needs the sum to hold.
- **Read heat:** the tap counts data reads per address while `track_reads` is on (instruction
  fetches go through `peek8` and are not counted); the session collects the counts after each
  run, outside the machine state. After the bench census of A9L with heat, the strategy read 2318
  ROM bytes: 1063 in ledger entries and 1255 in 205 runs no entry covers (920 data, 207 inline
  call arguments, 120 jump-table cells, 6 vectors, 2 fill). Every one of the 1255 is on a data
  line of SAD's listing: 551 `struct`, 323 `word`, 207 `#args`, 88 `vect`, 79 `byte`, 6 `??`, and
  one bare byte, 0x9AA9, the high byte of a word the code reads at 0x9AA8 (`R50 != [9aa8]`; the
  listing's comment says 9aa8 = 256) that SAD typed as a byte. None is inside an instruction.
- **What to define next:** of those, 524 bytes in 90 runs are in the calibration area
  (0x8000-0x9FFF): scalars the strategy reads that the GUFB ledger does not define (it has 72
  scalars), the strongest list of what to define next.
- **Find:** `ad3w *,Rf6,4e` finds only 0x6350 (the load of the purge delays at 0x93F6); 650 rpm at
  0.25 per count (raw 2600) finds `function.lug_fuel_sea` point 4 and one undefined word; a byte
  pattern from the spark table finds it, and a search limited to an entry stays inside it.
- **Data information:** 1 KB windows mostly of code average 6.67 bits per byte, those mostly of
  tables and curves 4.87.
- **UI:** the Hex window has a Data tab (checksum with its state, selection sums, SHA-256 and
  ids; read heat on or off, the bytes read and the read-not-defined runs, each a click away; a
  plot over the image of region class, entropy and heat that goes to the address clicked; the
  histogram of the selection or the image) and a Find tab (bytes, value with scale, width and
  sign, text, code; the image or the selection; results that select their bytes). The overview
  strip's right edge is the heat channel. The UI machine installs the tap only while heat is on.
  It passed the UI rules and model tests; it has not been seen on screen here (the headless
  harness needs macOS).
- **Not in HX2:** `find_value` (a RAM value over time) and `slice` belong to AN1; heat in the
  compare window (§5.2's last point) waits for CMP2; the read heat does not yet colour the hex
  view itself, only the strip, the plot and the list.

### HX3 as built (2026-11-23)

What the proofs found, against the phase table:

- **Live editor** (`tests/view_as_a9l.rs`, `ui/src/authoring.rs` tests): on T4J1, whose ledger
  declares no definition, a table the run read is unnamed while the draft's text lacks its
  entry and named again when it is typed back, with the preview on: in the Hex window's tree,
  the region map that colours the hex view, and the definition Instruments shows (session:
  `definition`, `undefined`, `inspect`), with no reload; the draft is then the file again. The
  preview names the image from a parsed, owned ledger (`Machine::preview`, the session's
  `preview`), never leaked into the registry; gating stays with the verified ledger. The editor
  applies the text 0.4 s after typing stops; the console lists the loader's problems with
  their lines; a draft that does not load keeps the last preview that did. Text mode maps the
  typed sections onto the in-place writer, so a write keeps untouched sections' bytes; comments
  typed inside a changed section are not kept.
- **Column-count guess** (`src/visual.rs`): from a fresh A9L load, the code (the constant loaded
  into the table routine's column register at a lookup call, with the table address formed
  from the program database's base registers) gives the defined count of all 23 GUFB tables
  read through the table lookup. The bytes alone give 16: four tables are all zeros (every
  width fits) and four others, `adaptive_cells` among them, do not line up best at their width. The 24th, `table.adaptive_cells`, is
  indexed directly (row × 10 + column), never through the routine; its blocky cells give 2, not
  10. So the phase table's "every GUFB table" holds for every table the lookup routine reads,
  and not for the directly indexed one; the test asserts that and names it.
- **View tab:** the Hex window shows the selection (up to 1 KB) as a heat-mapped table with the
  guessed or chosen column count and where the guess came from, as a curve of byte or word
  pairs (plotted and listed), or as words. Seen only through the UI rules and model tests here
  (the headless harness needs macOS).
- **Not in HX3:** a column guess for directly indexed tables (it would need the multiply in
  the code that forms the index), word tables (none in these strategies), and live re-parse on
  each keystroke (the editor waits for a pause; a full GUFB parse takes a few milliseconds, the
  render more).

### AN1 as built (2026-11-23)

What the proofs found (`tests/analysis_a9l.rs`, `ui/src/program_window.rs` tests):

- **`find_value` finds RPM from two settings:** on the bench, with every word from 0x0018 up to
  the ROM a candidate at 1000 RPM, keeping those that doubled at 2000 RPM leaves 15; keeping
  those that halved back at 1000 RPM leaves 4: `ram.rpmx4` (0x00AE), an unnamed copy at 0x0162
  (4000), and two coincidences (0x00C6, 0x029E).
- **The slice from Saftot reaches both spark tables:** `table.spark_base` (0x9574, through the
  lookup call at 0x573E, depth 11) and `table.spark_lom_sea` (0x95C4, at 0x56FA, depth 10),
  from the code alone. Saftot is `R54 = R52 + Rc2` at 0x2AC4; Rc2 is a register the strategy
  uses as a global, written in another function, so the slicer treats registers written
  directly in at most 8 functions as globals (scratch registers, like the lookup arguments, are
  written in far more). The slice is wide: 1072 instructions, 89 RAM bytes and 158 calibration
  addresses, because Saftot depends on RPM, load, temperatures, EGR, idle and the adders, and
  because a static slice keeps every path; it is a map of what can feed a variable, not of
  what does at one operating point.
- **UI:** the Program window (View > Program): the functions list with what enters each and how
  often it ran while the window is open (the machine counts executions only then); for the
  selected function, a drawn call graph (its callers, the function and its callees as nodes,
  each a click away), the call sites, the references to its entry and its blocks tinted by how
  often they ran, each a click from the code in the main window; a Slice panel and a "Find a
  RAM value" panel (start, changed, same, up, down, times, equals). In the main disassembly an
  address with references carries an arrow, and hovering it lists them ("call from 7AE6", up to
  16); View > Coverage (or the Program window being open) adds a strip beside the gutter
  coloured by how often each instruction ran, on a log scale against the busiest row in view.
- **Seen on screen:** `ui/shoot-linux.sh` drives the real app on Linux with no desktop (Xvfb,
  Mesa's software Vulkan, xdotool, ImageMagick); `EEC_UI_OPEN` opens the Hex, Authoring, Program
  and Instruments windows at start. It found what the model tests could not: the Linux mono
  font fell back to a proportional face (now DejaVu Sans Mono and Liberation Mono off macOS), a
  clipped Hex tab, overlapping labels, a stretched segmented control, and a coverage checkbox
  that crowded the disassembly header (it is now View > Coverage). The macOS `src/shots.rs`
  stays the harness for the evidence shots.
- **Not in AN1:** a slice at one operating point (a dynamic slice through the tap's last
  writers would narrow it).

**Order:** AN0, then DBG1 and HX1 with CMP1 (strategy-compare) in parallel,
LW1, LW2, HX2, HX3, AN1, CMP2-CMP3, LW3, DBG3, DC1-DC3. AN0 first because every other phase reads it; DBG1 early
because it is small and moves existing UI code into the core; LW1 and LW2 before the decompiler
because the ledger names are what make the decompiler's output readable, and because the queued
work (ANY1's definition) needs them now.

## Decisions (agreed with the owner, 2026-11-22)

1. **What makes a function:** call targets, vectors and jump-table entries. A tail reached only
   by a jump stays a block of its caller, marked shared when two functions reach it.
2. **Provenance in the UI:** a separate **Authoring** window (census board, ledger editor, define
   panel, evidence) shows labels, sources and evidence. The cockpit windows keep ui-polish §1 and
   ledger-format §3.5 unchanged.
3. **Names and comments:** function names and RAM variables are ledger entries (definitions with
   evidence); `[routine.<id>]` is added to ledger-format.md when LW2 is built. Local names, free
   comments and bookmarks go in a sidecar `notes.toml` next to the ledger, which the session reads
   and no gate depends on.
4. **Decompiler target:** pseudo-C in DC2; compilable C only in DC3, and only for functions whose
   verification badge is green.
5. **Interop:** small exporters after LW2 write the ledger's names as a SAD directive file and a
   Ghidra script (Ghidra-EEC-806x, `research/07-tools-and-community/disassembly-toolchain.md`).
   Nothing is imported from them as a source.
6. **Reverse execution memory:** a byte budget (default 256 MB), with the emulated time it covers
   shown.
7. **No node-graph data processor.** "View selection as" (§5.1), the expression language (§2.4)
   and `sweep` (§4.2) cover what it would do here. Revisit only for a concrete use none of them
   serves.
8. **Bookmarks** are per strategy, in `notes.toml`, with an optional calibration id when a
   bookmark makes sense for one image only.

## Next step

AN0 on A9L: functions, blocks and xrefs from the identity walk, checked against SAD's listing
(`testdata/A9L_lst.txt`) and the run-time lookup call sites.
