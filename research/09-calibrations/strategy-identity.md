# Strategy identity: grouping the public EEC-IV images by their code

**Status:** measured 2026-11-19 on all 113 EEC-IV images in `roms/public/catalog.tsv`, identity
scheme 3 (`IDENTITY_SCHEME` in `emulator/src/identity.rs`). Schemes 2 and 3 have the same walk
as scheme 1 and hash fewer table cells (scheme 3: none; section 1); every id changed each time,
no grouping did.
**Code:** `emulator/src/identity.rs`; tests `emulator/tests/identity.rs`; every id below is in
`emulator/tests/data/identity-golden.tsv`, and the grouping is printed by
`cargo run --release --example identity_groups` (add `-- --dynamic` for the run check).
**Labels:** FACT = measured or read from a source, INFERENCE = reasoned, UNKNOWN = not settled.

## Why

Calibration definitions and labels must attach to a **strategy** (the program) and not to a file
name. A strategy is shipped in many **catch codes**: the same code with a different calibration.
Before this work the emulator applied its A9L definition wherever 52 bytes of A9L's spark code
were present. Those bytes also occur in the GUF1 and GUFA images, whose tables turn out to be at
other addresses (section 5).

## 1. Method

- **Strategy id.** A static walk finds the program: it starts at the reset address 0x2000 and
  follows every jump, call, return and branch, decoding with the emulator's decoder. The id is a
  64-bit FNV-1a hash of every instruction reached (address and bytes), the interrupt vectors
  (0x2010-0x201F) and the inline argument bytes after calls (with the call's address).
- **Table cells are calibration.** A scan reads a table on until 8 cells in a row fail, so it
  reads words past the end of a table, and some tables mix code pointers with data. Every cell a
  scan read whose value is the address of reached code is a **pointer**: the walk depends on it,
  but it is hashed with the calibration, not the strategy. FACT: scheme 1 hashed every such cell,
  and DC's table at 0x89b0 (records such as `8a9a 2569 5900 5e0b`, `7531 257d c900 5e0b`, code
  pointers mixed with data words) let one data word move the id: 0x89f0 set from 0x0600 to
  0x2000 changed it from `v1-09e74c02afbf8f29` to `v1-e767ee9fc0dfa182` with the same
  instructions (152 cells hashed, then 153). Scheme 2 hashed only the cell through which the walk
  first reached each entry, but which cell that is depends on scan order. FACT (a review of
  scheme 2, confirmed by `a_data_word_equal_to_a_table_entry_does_not_move_the_strategy_id`): a
  data word read before the real cell and set to the same entry took its place in the hash, with
  the reached program unchanged: DC 0x89b7 5e -> 86 (the word 0x89b6 becomes 0x860b), DC 0x89e8
  := 0x813c (the real cell is 0x7908), and A9L 0x2284 := 0x2c61 (the real cell is 0x22a4), which
  made the command layer report A9L as only related to GUFB and refuse its A9L features. 5,286 of
  26,307 such edits to A9L's scanned data words moved the scheme 2 id. INFERENCE: no rule that
  picks cells by their value can tell such a word from a real cell, so scheme 3 hashes no cell;
  the strategy id moves exactly when the reached program does (tested over sampled edits of DC's,
  VP1's and A9L's scanned data words, and on every seed of the region randomisations). FACT:
  hashing every cell from a table's base to the last entry its scan accepted would put data in
  the strategy id, because DC's accepted cells at 0x89ee and 0x89f8 have the data word 0x89f0
  between them. The cost: any table cell pointed at another routine the walk reaches keeps the
  strategy id (only the calibration id moves), as long as the reached program stays the same.
  That covers two cells swapped, and also one cell redirected so that a routine drops out of a
  dispatch list while it is still reached another way. FACT (2026-11-19): A9L 0x218a := 0x235d
  puts check_KAM in the background task list twice and takes Check_ConsoleD (0x84b1) out of it;
  0x84b1 is still reached, the image keeps the GUFB id and still matches the A9L definition
  (`a_table_cell_redirected_to_another_reached_routine_keeps_the_strategy_id`). FACT
  (2026-11-20): of 507 edits of A9L's 169 cells the scans read, each set to the entries of the
  next three cells by address that hold a different entry, 297 (in 99 cells) kept the GUFB id;
  every one of those reached the same 8022 instructions and still matched the A9L definition,
  and no edit moved the id without moving the reached instructions
  (`cargo test --release --test identity -- --ignored table_cell_edits`). INFERENCE: the A9L RAM addresses the session reads are still right on such an
  image, because every reached instruction is unchanged; what changes is which routines the
  dispatch lists run and how often.
- **What an equal id means.** Two images with the same id reach the same instructions at the same
  addresses, with the same vectors and call arguments (not necessarily the same table cells, so
  not necessarily the same routines in each dispatch list). It does not mean all their
  code is identical: code the walk does not reach is not hashed (about 0.27 % of the instruction
  addresses a 2 s run executes, section 2, and an unknown share of code that a short run never
  executes).
- **Calibration id.** A hash of every ROM byte that is not program, with its address. The range
  is the image's own checksum range when an A9L-style checksum table is found (word pair
  `2000, end` summing to zero, as `roms/validate_bin.py` searches), plus every 32-byte block above
  that range that is not fill. Without a checksum table it runs to the last byte that is not FF.
- **Versioned.** Ids are written with their scheme, `v3-2c550ab8f545f046`. They depend on the walk's
  rules and constants and on the emulator that runs the sandbox (below); a change to either can
  move every id, so the scheme number goes up and the pinned ids (the golden file, `tables::GUFB`
  and its code signature) are regenerated. A second record, the **fingerprint**, needs no walk
  and no sandbox: the checksum table's address (when its range sums to zero) and a hash of the
  first 64 instructions on the reset path. FACT: the images of each strategy id have compatible
  fingerprints (equal reset paths; equal checksum table where both have one), and the 53 strategy
  ids have 37 different reset paths. So after a scheme change the fingerprint finds the images an
  old id belonged to; it cannot tell all strategies apart on its own.
- **Verdict.** `Ok`, or `Unknown(why)` when a path from reset ends at an opcode the 8061 does not
  have, the reset path runs into fill or off the end of memory, or the walk reaches fewer than
  1,000 instructions. FACT: every image is `Ok` (P3M too since EEC-V V3b: 8065 code is walked by
  banks, section 7); random, blank (00 or FF) and patterned images are `Unknown`, also with A9L's
  reset stub and vectors in front.
- **Indirect jumps.** FACT: the 8061 has no indirect jump or call instruction. EEC-IV code jumps
  indirectly by pushing an address and executing `ret`. The walk follows:
  - constants pushed as return addresses (A9L `push 2151` in the background loop at 0x215d);
  - jump tables read by `push [Rx]` or `push [Rx+table]` shortly before a `ret` (A9L task lists at
    0x218a, self-test procedure lists at 0x7168-0x71d6; LHBL and ANTI variants with up to 12
    instructions, including flag tests and pushed constants, between the push and the `ret`);
  - inline arguments: bytes after a `call` that the callee reads and skips (A9L `Get_par` at
    0x3695). The walk runs each callee in a sandbox (a copy of the machine fresh from reset,
    watchdog off, interrupts blocked) with the call's real return address on the stack, and sees
    where it returns. The sandbox first runs with the calibration hidden (data reads from the ROM
    return 0 except the bytes after calls), so the answer comes from the program; only if that
    run does not settle is the callee run on the real bytes. FACT (traced 2026-11-19): A9L's
    `Test_IO` (0x7a76) needs the second run. It calls `Read_AD` (0x222e), which reads its A/D
    channel list at 0x225f, a structure in the code area, until a negative byte; hidden, the list
    reads as zeros and never ends.
- **Precision before coverage.** One calibration byte walked as code would split the catch codes of
  a strategy, while missing some code costs little. So vectors, pushed addresses and table entries
  are candidates that must pass checks: legal instructions only, no instruction starting inside
  another (except the signed/unsigned multiply overlap HOG0 uses at 0x9248) or inside a vector or
  call argument, some path returns or joins known code, at least 3 instructions unless it joins
  known code, few unusual instructions (word registers at odd addresses, `skip`, `reti` outside an
  interrupt), and not in EPROM fill. A table entry must also **abut the program found so far**
  (code, a vector, a table cell or an argument right before it, after any FF padding, or reached
  code right after its straight run), or have at least 12 of its instructions in the 256 bytes
  from it; an entry that fails only this waits and is tried again later. Details in the module
  documentation.

## 2. How good is the walk

| Check | Result |
|---|---|
| A9L against SAD's listing (`emulator/testdata/A9L_lst.txt`) | FACT: 24,248 of 24,677 bytes SAD lists as instructions are reached (98.3 %); **0** bytes SAD lists as data (vectors, words, tables, `#args`) are reached as instructions; one start SAD does not list (0x6f48, SAD shows `??`; it is the target of `push 6f48`). |
| A9L inline arguments | FACT: 184 of SAD's 197 `#args` sites get the same length, none a different one; the other 13 are in code the walk does not reach. 0x79f9-0x7a73 is reached through a return address kept in a register (`ldw R34,79f9` at 0x79de, pushed later). 0x80f4-0x814a follows `scall 81ca`, whose callee tests a RAM flag first; from the sandbox's reset state it takes the path that does not return. |
| Executed vs walked (2 s with no inputs, every image) | FACT: 622 of 231,459 executed instruction addresses are not walked (99.73 % walked). The A9L family, GUF1, GUFA, CBAZA, ANY1 and PE miss 0 or 1, and so does LA3 except LA3_MAF (28). The worst are 300M/E290 (58 each), aa.bin (49), KID2 LHBL0 and ALT0 (34 each); 8SD 30. These fixes cost some code: short table targets in islands of unreached code (A9L 0x80fe, 0x8121, 0x812d; 300M 0x29cd), and VP1's second jump table at 0x22d4 (entries 2eb3, 26d3, 2911), which no site reaches and the old walk read only by scanning on past the end of the first: 56 more misses than the walk before these fixes, which had 566. `tests/identity.rs walk_covers_what_runs` pins the counts. |
| One calibration byte (the finding that started this) | FACT: before scheme 1, setting A9L's byte at 0x91D7 (a cell of the accel enrichment table at 0x91CB) from 0x68 to 0xE7 moved the GUFB id: a table scan had read the instruction bytes at 0x71f6, past the end of its table, as the address 0x91d7, and `jump 2a52` there joined reached code. Now every byte of the 13 tables and 11 curves of the A9L definition (1,252 bytes), set to 00, FF, 80, 7F and its value XOR 5A (5,903 edits with the original one), leaves the strategy id unchanged and changes the calibration id (`a9l_definition_bytes_do_not_move_the_strategy_id`). |
| Randomised calibration (catch codes) | FACT (schemes 2 and 3, rerun on scheme 3 2026-11-19): randomising every ROM byte in which the members of a strategy differ, 200 fills each for GUFB, CBAZA, ANY1, GSALI and AHACA, never changed the strategy id (120 fills in the test; `IDENTITY_FILLS=200` reruns this). |
| Randomised calibration (whole regions) | FACT (schemes 2 and 3, rerun on scheme 3 2026-11-19): randomising every data byte (not program, not a pointer cell) from A9L's first defined table (0x8DB0), and from 8 bytes after the last reached instruction in A9L (0x8628), GUF1 A9P, CBAZA T4M0 and the 56 KB ANY1, to the checksum end: 0 of 200 seeds moved any of them (120 seeds in the test; `IDENTITY_SEEDS=200` reruns this). With the walk before these fixes: A9L 5, A9P 2, T4M0 87 and ANY1 7 of 200. T4M0's failures came from the sandbox: with every register zero, 0x3a23 `cmpb R18,[R82+94]` reads 0xFF94, a calibration byte, and that byte decided whether 0x3a1f returned. |
| Randomised calibration (whole regions, every checksummed image) | FACT (scheme 3, seeds 0-119, from 8 bytes after the last reached instruction to the checksum end; `cargo test --release --test identity -- --ignored catalog_region`): 67 of the 80 images with a checksum range never moved, and every seed that moved an image changed its reached program (instruction starts, bytes or inline arguments). DC/DC, DC/DE and LUX0/DE (one strategy) moved on 22 seeds (3 of seeds 0-29), LUX0/DB1 and KID2/DA1 (one strategy) on 24 (4), VP1 on 25 (6). Their code ends with a table of records (DC 0x89b0, DA1 0x89f0, VP1 0x74a6) that the scans read on into the region, and a random word there can point at real code or a few bytes before a routine: the walk then reaches code nothing else reaches, or starts an instruction inside a routine and loses it. The seven GSALI images moved on seed 115 alone (in M2Y the walk reached 834 more instructions from 0x2ba3, in the code area). Under scheme 1 the six record-table images moved on every seed, and under scheme 2 DC moved on 28, DA1 on 36 and VP1 on 28 of seeds 0-119 (6, 12 and 3 of them with the reached program unchanged, hash-only moves that scheme 3 removes). The test pins each image's count over seeds 0-29 and 0-119; `whole_region_randomisation_of_record_tables_is_pinned` pins DC 22, DA1 24 and VP1 25 by default and fails on any hash-only seed. INFERENCE: the scan cannot tell where such a table ends, so a calibration word next to it that equals a routine address the walk would otherwise reach later, or not at all, can change the id. UNKNOWN: whether any real catch code of these strategies differs from another in such a word. Pointer cells are hashed with the calibration but left out of these runs, because the scans depend on them (randomising them as well, DC moved on 25 and LUX0/DB1 and KID2/DA1 on 26 of 30 seeds under scheme 2: a scan that loses them stops before later entries). |
| The program's structure | FACT: swapping two interrupt vectors and changing the inline argument of `call 7e3b` at 0x723c (9166 to 9168) each change the strategy id; swapping two cells of A9L's task table (0x218a/0x218c) changes only the calibration id (scheme 3; `vectors_and_arguments_are_part_of_the_strategy_and_table_cells_of_the_calibration`), and so does pointing 0x218a at check_KAM (0x235d), which takes Check_ConsoleD out of the task list while it stays reached elsewhere; pointing 0x218c at 0x84b1 instead leaves check_KAM unreached and moves the strategy id (`a_table_cell_redirected_to_another_reached_routine_keeps_the_strategy_id`). |
| Unusual instructions left in reached code | FACT: 6 images reach 1-2 instructions naming a word register at an odd address (AKC0 0xB464, a real patch; HUG2/P5X0 0x380e and 0x3815; ANTI 0x2e0c and 0x3085; VET1 0x380a; M0M2 0x2820 and 0x2824). INFERENCE: apart from AKC0 these are data walked as code. They sit inside the code area, so they are the same in every catch code and do not split groups. |
| Speed | About 0.2 s per image in a release build. |

## 3. The grouping (113 images, 53 strategy ids, scheme 3)

Each row is one strategy id (the first 8 hex digits; the full ids are in the golden file).
"@addr" is the catalog's checksum table address, which is evidence independent of the walk. FACT
for every row: no strategy id has two different checksum addresses, and no two ids reach
byte-identical code (a pair with no changed instruction would mean the walk, not the code, tells
them apart; there are none). `tests/identity.rs` checks this grouping image by image without
naming ids, so a regenerated golden file cannot hide a change in it.

| Id | Images | Checksum | Notes |
|---|---|---|---|
| 2c550ab8 | GUFB/A3M, A3M1, A3M2, A9M, D3D, S0Z, X3Z; openeec-A9L/A9L.bin (32 KB); dantob/0A9L/A9L.BIN (56 KB); kvitek/A9L.BIN | @786a (S0Z, kvitek: not found) | The GUFB strategy. FACT: GUFB.xdf's header says "Covers A9L, A9M, A3M, A3M1, A3M2, D3D1, S0Z and X3Z". |
| e449c592 | mercury64/A9L2/A9L2_220405.bin | @786a | GUFB with patched code: against openeec's A9L, 49 instructions changed (12 only in a constant), 134 added and 12 not reached. The added code is at 0xA000-0xD55B, above the checksum range; the curves it searches at 0xD660-0xD756 are data and count in the calibration id. INFERENCE: a tuner's modified A9L. |
| d444a58c | GUF1/A9P, A9T, C3W, C3W1 | @7826 | |
| deefb637 | GUFA/A9S, 8LD | @7858 | |
| 55916edc | CBAZA/FCL0, J4J1, L4C1, S4M1, T4M0, U4P0, W4H0, ZA0; mercury64/KID2/T4M02 | @4194 | |
| 0435285a, a8fe93d3 | CBAZ0/HUG2; CBAZ0/P5X0 | @418a both | Same reached code; the 46 instructions that differ all differ only in a constant, by a factor of 1.2 (e.g. `ml2w R54,f424` vs `cb73`, `cmpw R3e,61a8` vs `5161`). INFERENCE: one program built for two clock frequencies. |
| e708e5b1, 8c36ca25 | CZAW0/T4J1; CZAW0/W4D2 | @4202 both | Same as CBAZ0: 44 instructions differ, all in a constant. |
| ca477338 | CZAJL/DZA1 | @3a2a | |
| 58665f2f | ANY1/ANY1, GUM0, HAG0, KIP0, LAG0, M3Y, NAP2, RAT1 | @3848 | |
| b5616035 | C1A1/C1A1, D1L1 | @37e0 | |
| 11d333f8 | GSALI/M2Y, X1A2, X2P (56 KB + 16 bytes), Z1Z2; KID2/GSALI_M2Y, GSALI_X2P, GSALI_Z1Z2 | @3cec | The KID2 copies have the same calibration ids as the eecanalyzer ones (same bytes). |
| 9ea98c2d | GSALC/E1X, W1M | @3bf8 | |
| 2ae6734f | AHACA/BIO0, MOB1 | @36f0 | |
| 89c72f58 | AHACA/AKC0 | | One instruction differs from BIO0/MOB1: 0xB464 `stb R38,[R74+27]` became `ad3w R38,R27,R44`. INFERENCE: a patch that disables a store. |
| c5684ca9 | AHACB/HOG0, VEX1; VEX1/WAY1 | @36f8 | |
| b6cca376 | mercury64/BIGBERTHA/BERTHA | @36f8 | HOG0 with patched code (0x7ba0, 0x9b74, 0xD295-0xD32E). |
| 39262206 | GHAJ0/ANTI | @4322 | |
| 50a1cbf8 | VET1/VET1 | @42d4 | |
| 3f861e08 | DC/DC, DC/DE; LUX0/DE | @7c9a | LUX0/DE.BIN is the DC strategy (and the same bytes as DC/DE.bin). |
| ee58d488 | LUX0/DA1 (32 KB), LUX0/DB1; KID2/DA1 | @7cd8 | |
| 33f9f624 | GURE/C0S, L0E1 | @2f3e | |
| d94354c3 | ELK1/U2L1 | | |
| 9b7813e5 | LHBL0/C3P1 | @79fa | |
| cac645bb | LHBL0/C3P2, C3P3, ICY1 | @7ee4 | The LHBL0 folder holds two strategies, as the checksum addresses already said. |
| 720e2415 | LHBL1/P2Y0 | @7f8a | |
| d9f7c296 | LHBL2/ALT0; KID2/LHBL0 | @7fd0 | |
| a6b72125 | openeec-LA3/la3.bin; LA3/LA3.BIN, 8UA, LB3 (all 32 KB) | | |
| 76248ade | LA3/LA3_MAF (56 KB) | | Not a 56 KB copy of LA3: 15 instructions changed, 130 and 23 reached by only one. INFERENCE: a MAF conversion. |
| 179893db | mercury64/LA3_SD | | Also different code from LA3. |
| 2604f6ff | LA/LA | | |
| 9fd45e71 | LB2/LB2 | | |
| 410aa15c | PE/PC1, PE, PF2, PF3, PK, PK1 | | |
| 0fc4cf1a, 48fad049 | PE/"PE MAF"; PE/PE_MAF | | Two different modified versions of PE (33 and 23 instructions changed). |
| c50e18b9 | dantob/0000/0DDB | @61d8 | |
| ab468791 | dantob/87DA/7DAC, 7DBC | @60e8 | |
| e03e313f | dantob/90DA/0DBF | @6386 | |
| e4b612dc | dantob/91DA/1DCD, 1DKD; dantob/93DA/3DBC | @7e38 (1DKD) | 3DBC is filed under 93DA but runs the 91DA strategy. |
| 775a72c4 | dantob/93DA/3DAC | @6296 | |
| 528b2196 | VP1/VP1 | @682a | |
| 7d3a056c | KID2/300M, E290 | @7966 | |
| 46736244 | KID2/A1C | @937e | |
| 3d849aa6 | KID2/BAN1; KID2/diff/KID2 | @7d34 | |
| 6c2c1f41 | KID2/JOY0 | @83a4 | |
| 961446d3 | KID2/L2L | @7564 | |
| 75ea4256 | KID2/SUB2 | @97e2 | |
| ec264d6d | KID2/P3M | @331c | 8065 code, walked by banks since EEC-V V3b (section 7); verdict `Ok`. Its 8061-walk ids were e4338850 (before EEC-V V1) and f2952ea2 (V1 to V3a, verdict `Unknown`). |
| ec0c42cf | openeec-M0M2 | | |
| ecd7f4b6 | openeec-SD8A/8SD | @5868 | |
| b35a6967 | openeec-X1L | @2de6 | |
| a32e7c74 | openeec-AA/aa.bin (8 KB) | | |

## 4. Calibration ids and layouts

- FACT: the 32 KB A9L (openeec) and dantob's 56 KB copy (identical from 0x2000 to 0x9FFF, junk
  from 0xA000) have the same strategy id and the same calibration id. So do the 32 KB A9L padded to
  56 KB with FF and laid out as 64 KB (`tests/identity.rs layouts_of_one_image_agree`). The junk
  above 0xA000 repeats (the walk's fill test), so it is not hashed.
- FACT: within each strategy the catch codes have different calibration ids, except copies of the
  same bytes: A3M and A3M1 (identical from 0x2000 to 0x9FFF, they differ only in the junk above
  0xA000), the eecanalyzer and KID2 copies of GSALI, DC/DE and LUX0/DE.
- FACT: DC/DE.bin (32 KB) and LUX0/DE.BIN (56 KB) are a second real pair of one image in two
  layouts: same strategy id and same calibration id.
- FACT: data above the checksum range counts. A9L2's checksum range ends at 0x9FFF, but it keeps
  676 data bytes above it in blocks that are not fill, among them the curves it searches at
  0xD660-0xD756; changing any of them changes its calibration id and not its strategy id
  (`data_above_the_checksum_range_is_calibration`). No other image has data above its checksum
  range.
- INFERENCE (limitation): when no checksum table is found, the calibration hash runs to the last
  byte that is not FF, so a junk-filled 56 KB copy without a valid checksum (kvitek A9L, S0Z) gets a
  calibration id that includes its junk. Above a checksum range, a block that repeats (fill) is
  not hashed, so an edit that turns one repeating block into another repeating block (a curve of
  equal values) does not change the calibration id.
- FACT: the catalog's "32 KB vs 56 KB LA3" are not one image in two layouts: LA3_MAF and LA3_SD
  carry different code from the four 32 KB LA3 files.

## 5. Does the A9L definition apply to GUF1 and GUFA? No.

Each image was run 12 s on the A9L engine simulation (held at 2000 RPM after cranking, as in
`tests/tables_a9l.rs`) with the lookup cursor recording every 2-D table looked up:

| Image | Tables looked up (address, columns) | A9L definition tables at the same address |
|---|---|---|
| A9L, A9M (GUFB) | 9160, 9366 (7), 9574, 95c4, 9614, 9664, 96b4 (4), 96c0, 9710 (7), 9ba0, 9bf0, 9c40, 9ce8, 9d38 | 12 of 13 (91cb, accel enrichment, not looked up in this run) |
| GUF1 A9P, A9T, C3W, C3W1 | 915c, 934e (7), 955c, 95ac, 95fc, 964c, 969c (4), 96a8, 96f8 (7), 9b88, 9bd8, 9c28, 9cd0, 9d20 | 0 |
| GUFA A9S, 8LD | 9160, 9352 (7), 9560, 95b0, 9600, 9650, 96a0 (4), 96ac, 96fc (7), 9b8c, 9bdc, 9c2c, 9cd4, 9d24 | 1 (9160) |
| A9L2 (patched GUFB) | as GUFB but no 9614 | 11 of 13; it also searches 61 curves A9L does not (0x9f3e-0x9fe2, 0xd660-0xd756) and skips some A9L searches |

(columns are 10 unless shown.)

- FACT (`tests/identity.rs a9l_tables_are_where_the_definition_says_only_in_gufb`, A9P and A9S):
  GUF1 and GUFA look up 14 tables, as A9L does, with the same column counts in the same address
  order. From the second table on, every one is at A9L's address minus a constant: 0x18 in GUF1,
  0x14 in GUFA (A9L's base spark table 9574 is 955c and 9560). The first table (A9L 9160) is at
  -4 in GUF1 and at the same address in GUFA. The old fingerprint applied the A9L definition to
  them, so it named the wrong bytes.
- INFERENCE: GUF1 and GUFA are close relatives of GUFB (52 % and 61 % of their reached
  instructions are identical to A9L's), with their calibrations laid out a little differently. A
  definition for them can be derived from A9L's by the shifts above, but each entry needs
  checking (only the tables looked up in this one run were compared; curves were not).
- Decision: `tables::definition_for` applies the A9L definition only to the GUFB strategy
  (`tables::GUFB`, a scheme 3 key). `tables::match_definition` reports A9L2 as related, without
  applying the definition: "nearest verified: GUFB (v3-2c550ab8f545f046), 49 instructions changed
  (12 only in a constant), 134 added, 12 missing; similarity 0.978". It compares A9L2's reached
  code with a signature of openeec A9L's (`emulator/src/signatures/gufb.sig`: address and hashes
  of each instruction, no code bytes). Related means a similarity of at least 0.9; GUF1 and GUFA
  are far below. The emulator UI picks its A9L labels by the same check, no longer by file name.
  The workbench session (`emulator/src/session.rs`) computes the identity once per load and
  shows it with this match in `info` and `definition`; its A9L-only commands (the bench and
  engine plants, `key_cycle`, `a9l_readings`, `codes`) run only on a verified GUFB image and
  refuse a related one such as A9L2. `tests/identity.rs` checks that the definition applies to
  exactly the 10 GUFB images.

## 6. Limits and open points

- FACT: the ids depend on `IDENTITY_SCHEME`, the walk and the emulator that runs the sandbox
  (A9L's `Test_IO` waits on the I/O timer). A change to any of them can change every id.
  `tests/identity.rs` compares every image with the golden file and pins the GUFB key; the
  example regenerates both (`-- --golden --signatures`).
- INFERENCE: a callee run in the sandbox with the calibration hidden takes the path that zeros in
  the calibration lead to, and when that run does not settle, the path the real calibration
  leads to. Catch codes could then still differ in argument counts if such a callee branched on
  calibration before reading its arguments; when that second run drops the code after the call,
  the walk does not trust it and walks on (T4M0's reset routine 0x2032, called from 0x2210, lost
  almost the whole program on some random calibrations before this). The randomisation tests
  (section 2) found no remaining case.
- UNKNOWN: whether real hardware treats a word operand at an odd register address the way the
  AKC0 patch assumes.
- FACT (limitation, section 2): where a strategy's last table of records runs on into its
  calibration (DC, the DA1 strategy, VP1), a calibration word there that equals the address of
  real code can change what the walk reaches, and so the strategy id. Table scans have no end
  marker; the walk cannot tell such a word from a pointer.
- FACT (limitation, section 1): jump-table cells are not in the strategy id, so an image whose
  tables send an index to a different reached routine, with the reached code unchanged, keeps
  its strategy id (only the calibration id moves) and keeps any definition verified for it. This
  includes a cell redirected so that a routine drops out of a dispatch list while it is still
  reached another way (A9L 0x218a := 0x235d; 297 of 507 sampled cell edits in A9L kept GUFB).
- Coverage gaps: return addresses kept in a register and pushed later (A9L 0x79de `ldw R34,79f9`),
  tables whose base is passed in by the caller (A9L `TPtr` at 0x2687 for HSO command tables,
  partly found), and short table targets surrounded by code the walk does not reach (above).
- FACT: junk above the ROM can still move the strategy id when it is not fill-like (no repeat
  with period 1, 2 or 4) and the code calls into it: A9L-family code calls a console at 0xD006, so
  random bytes there walk as code. FACT: none of the 113 real images is affected; their junk is
  fill-like or the id agrees with the 32 KB copy.

## 7. 8065 (EEC-V) code: the walk by banks (EEC-V V3b)

`src/identity65.rs`. An 8065 image's code is in up to four banks (0, 1, 8, 9) and moves between
them with the ROMBANK prefix, so its walk keeps each instruction as (bank, address):

- **Seeds:** the reset address 8:2000 and the 40 vector words (0x2010 + 2p) of every bank the
  image holds (an interrupt vectors through the bank it is taken in, `cpu65::take65`).
- **Flow:** a taken branch, jump or call with a ROMBANK prefix goes to that bank; one without
  stays. A call's fall-through stays in the caller's bank, after the callee's inline arguments.
- **Inline arguments:** each callee runs once on a copy of the machine (the 8065 core,
  interrupts and the watchdog off), entered through its call site; it returns past n bytes, or
  drops its return address (the caller does not continue). Kept per callee: in the corpus no
  8065 helper's argument count depends on its caller (`emulator/docs/plans/evidence/eec-v/key-census.md`).
- **Pushed code addresses:** `push #imm` into a bank's code range is walked on trial and kept
  when it meets no undefined opcode, overlaps no reached code and reaches at least 4
  instructions.
- **Hashes:** the strategy id hashes every reached instruction by (bank, address, bytes) in bank
  order, the 80 vector bytes of each bank and the inline-argument sites; the calibration id every
  other byte of each bank from 0x2000. The file order of the banks enters neither, so a remapped
  image keeps both (`tests/eec_v_identity.rs` `remapped_image_keeps_its_key`). The code signature
  is written in its banked form (`EECSIG` version 2, a bank byte per entry); 8061 signatures stay
  version 1.

FACT (`tests/eec_v_identity.rs`, 2026-11-25): the 12 NGIC9 members share one key, the 2 NGICA
members another, the 3 CVAF1 members a third; JCOL (code patches over CVAF1), CBR2 and MPON each
have their own; every one of the 52 banked images and P3M gets an `Ok` verdict. CDAN4's 23
members give 9 keys (the immediates the walk reaches differ by pair); CCAQA's A4X2 and VML0 differ
(one walked immediate, 8:21C1).

FACT (limitation): the walk follows no routine pointer read from a ROM record list
(`push <ret>; push Rx; ret` with Rx loaded byte by byte, NGIC9 8:4D21) and no task table, so its
reach is smaller than a hand-seeded listing's: 8,020 instructions on NGIC9A5 against the 21,789
starts of dantob's listing, 2,906 on RUTH, about 2,300-2,600 on CBR2, MPON, CVAF1, MPAL6 and
PYAF2 (scheme 3 counts; since scheme 4, §7.1, RUTH reaches 7,610 and the others 6,000-8,400).
The key stays deterministic; an equal key says the walked program is equal, not every
byte of code (key-census.md §1.4).

### 7.1 Scheme 4: the call sandbox as the module runs after start-up (2026-11-29)

**The flaw (FACT, a run).** The inline-argument sandbox ran each callee on a fresh copy of the
machine: memory expansion off, as at power-on. With expansion off, the bank-select pins and the
ROMBANK prefix have no effect and every external access goes to bank 8. That is the hardware rule:
HWREF §6-5.13 (I/O status 0x000A bit 4, `research/02-processors/8065/emulator-deltas.md` row 7;
`Ext65::bank_for`; key-census.md §3.3). So a `rombank n; call` ran the routine at the same
address in bank 8, not bank n, and measured that routine's inline arguments.

On RUTH, 8:EFDE is `rombank 0; call 8525` (five bytes of instruction: the `10 00` prefix and
`ef 42 95`), and 0:8525 takes three argument bytes (`44 09 01`, 8:EFE3-8:EFE5). After them the
code reads cleanly: `sjmp` at 8:EFE6, and at 8:EFE8 the `call` that the `jgtu` at 8:EFDC jumps to
(FACT, the bytes; the program database and the debugger's step over agree,
`tests/debug_ruth.rs`). The fresh sandbox instead ran 8:8525 and returned with 0. The walk then
decoded the argument bytes as code (`ad3w` over 8:EFE3-8:EFE6, `decw` at 8:EFE7) and stopped at
an undefined opcode, 0x1D at 8:EFE9. The running module
has expansion on from start-up (FACT for every traced EEC-V family,
`research/02-processors/8065/open-questions.md` S2), so the fresh sandbox does not measure what
the module does.

**The fix.** The sandbox now starts as the module runs after start-up: expansion on, and the low
nibble of SFR 0x11 set to the data bank the image's own start-up selects. That bank is read from
a sandbox run of the reset path, `identity65::data_bank_after_start`: 200,000 instructions, with
interrupts disabled and the watchdog off. It counts only when it was already the same after
50,000 and the start-up turned expansion on. Deterministic: the image and the emulator decide it.

Where the start-up settles on no data bank, or never turns expansion on, the sandbox starts fresh
as before. P3M never enables expansion (key-census.md §3.3), so it falls into that case, and its
id value is unchanged.

**Effect (FACT, runs over every catalogued 8065 image, 2026-11-29).**

- **Reach.** It goes up on every image whose reached code makes a ROMBANK-prefixed call into
  another bank:

  | Image | Before | After |
  |---|---|---|
  | RUTH | 2,906 | 7,610 |
  | CDAN4 members | 3,806-4,390 | 6,520 |
  | CVAF1 | 2,623 | 7,654 |
  | CBR2 | 2,325 | 8,179 |
  | MPON | 2,389 | 8,415 |
  | KMAK6 | 2,231 | 8,222 |
  | RVAF3 | 2,927 | 8,421 |

- **Unchanged.** NGIC9, NGICA, N9XJ6, N9XL1 and P3M have the same reach and the same id value.
  Their reached code makes no prefixed cross-bank call, so the sandbox change cannot reach them
  (a count over each walk). For NGIC9, NGICA and the N9X images the start-up does select data
  bank 1.
- **Grouping.** The grouping into strategies is the same, key for key: 33 keys before and 33
  after, one to one. The 12 NGIC9 members still share one key, NGICA's two another, and CVAF1's
  members a third. CDAN4's 23 members still give 9 keys, CCAQA's two still differ, and CBR2 and
  MPON still differ. No family split or merged.
- **Scheme.** Because the ids moved, 8065 ids carry their own scheme, 4 (`v4-...`,
  `identity::IDENTITY_SCHEME_8065`). Every 8061 key stays scheme 3. The ledger loader accepts
  both. Every 8065 ledger key, member calibration id and `code.sig` was regenerated, and the
  strategy catalogue too (`identity_groups --signatures` rewrites the 8065 signatures from each
  ledger's reference image).

The folders named after an old key prefix (`CDAN4-27fd33b0`, `CCAQA-50155a0f`, ...) keep their
names. They are folder names, listed in each group's `MOVED.tsv`, not keys.

## Cross-links

- `../10-sources/GUFB.xdf` (header: the GUFB catch codes)
- `../05-hardware-io/a9l-tables-and-idle.md` (the A9L definition)
- `../08-emulator-notes/tables.md` §4 (interrupt vectors)
- `../../emulator/docs/plans/definition-workbench.md` (phase 1: strategy identity)
