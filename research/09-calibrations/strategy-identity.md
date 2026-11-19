# Strategy identity: grouping the public EEC-IV images by their code

**Status:** measured 2026-11-19 on all 113 EEC-IV images in `roms/public/catalog.tsv`, identity
scheme 2 (`IDENTITY_SCHEME` in `emulator/src/identity.rs`). Scheme 2 has the same walk as
scheme 1 and hashes fewer table cells (section 1); every id changed, no grouping did.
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
  (0x2010-0x201F), the inline argument bytes after calls (with the call's address), and the
  jump-table cells through which the walk reached code (cell address and value).
- **Which table cells count.** A scan reads a table on until 8 cells in a row fail, so it reads
  words past the end of a table, and some tables mix code pointers with data. A cell is program
  only when the walk reached code through it: the first cell that read the entry while it was
  neither reached nor tried, when the entry was then accepted from the table. A cell whose value
  merely equals the address of code reached otherwise is a **pointer**: it keeps the scan going
  but is hashed with the calibration. FACT: scheme 1 hashed every cell whose value was a reached
  address, and DC's table at 0x89b0 (records such as `8a9a 2569 5900 5e0b`, `7531 257d c900
  5e0b`, code pointers mixed with data words) let one data word move the id: 0x89f0 set from
  0x0600 to 0x2000 changed it from `v1-09e74c02afbf8f29` to `v1-e767ee9fc0dfa182` with the same
  instructions (152 cells hashed, then 153). Under scheme 2 it does not
  (`a_data_word_equal_to_a_code_address_is_not_a_table_cell`, which also sets every data word
  in DC's and VP1's record tables to 0x2000). The cost: a real pointer to code that is also
  reached another way is not in the strategy id, so redirecting it to other reached code moves
  only the calibration id.
- **What an equal id means.** Two images with the same id reach the same instructions at the same
  addresses, with the same vectors, call arguments and table cells. It does not mean all their
  code is identical: code the walk does not reach is not hashed (about 0.27 % of the instruction
  addresses a 2 s run executes, section 2, and an unknown share of code that a short run never
  executes).
- **Calibration id.** A hash of every ROM byte that is not program, with its address. The range
  is the image's own checksum range when an A9L-style checksum table is found (word pair
  `2000, end` summing to zero, as `roms/validate_bin.py` searches), plus every 32-byte block above
  that range that is not fill. Without a checksum table it runs to the last byte that is not FF.
- **Versioned.** Ids are written with their scheme, `v2-4d7a6124a078f92a`. They depend on the walk's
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
  1,000 instructions. FACT: every image is `Ok` except P3M (8065 code); random, blank (00 or FF)
  and patterned images are `Unknown`, also with A9L's reset stub and vectors in front.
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
| Randomised calibration (catch codes) | FACT (scheme 2): randomising every ROM byte in which the members of a strategy differ, 200 fills each for GUFB, CBAZA, ANY1, GSALI and AHACA, never changed the strategy id (120 fills in the test; `IDENTITY_FILLS=200` reruns this). |
| Randomised calibration (whole regions) | FACT (scheme 2): randomising every data byte (not program, not a pointer cell) from A9L's first defined table (0x8DB0), and from 8 bytes after the last reached instruction in A9L (0x8628), GUF1 A9P, CBAZA T4M0 and the 56 KB ANY1, to the checksum end: 0 of 200 seeds moved any of them (120 seeds in the test; `IDENTITY_SEEDS=200` for more). With the walk before these fixes: A9L 5, A9P 2, T4M0 87 and ANY1 7 of 200. T4M0's failures came from the sandbox: with every register zero, 0x3a23 `cmpb R18,[R82+94]` reads 0xFF94, a calibration byte, and that byte decided whether 0x3a1f returned. |
| Randomised calibration (whole regions, every checksummed image) | FACT (scheme 2, 30 seeds each, from 8 bytes after the last reached instruction to the checksum end; `IDENTITY_SEEDS=30 cargo test --release --test identity -- --ignored catalog_region`): 74 of the 80 images with a checksum range never moved. Six did: DC/DC, DC/DE and LUX0/DE (one strategy) on 4 seeds, LUX0/DB1 and KID2/DA1 (one strategy) on 8, VP1 on 7. Under scheme 1 these six moved on every seed (one data word reading as a reached address was enough). What is left is the walk, not the hash: their code ends with a table of records (DC 0x89b0, DA1 0x89f0, VP1 0x74a6) that the scans read on into the region, and a random word there can point at real code or a few bytes before a routine. Over seeds 0-119, DC moved on 28 (22 times the walk reached different code: code nothing else reaches, or an instruction started inside a routine and lost it; 5 times it reached a routine through a new cell; once through another cell), the DA1 strategy on 36 (24, 7, 5) and VP1 on 28 (25, 3, 0); over seeds 0-199, DC on 47 and VP1 on 52. `whole_region_randomisation_of_record_tables_is_pinned` pins DC and VP1 at 28 of seeds 0-119. INFERENCE: the scan cannot tell where such a table ends, so a calibration word next to it that equals a routine address the walk would otherwise reach later, or not at all, can change the id. UNKNOWN: whether any real catch code of these strategies differs from another in such a word. The randomised bytes are the same set as under scheme 1: pointer cells are hashed with the calibration but left out of these runs, because the scans depend on them (randomising them as well, DC moved on 25 and LUX0/DB1 and KID2/DA1 on 26 of 30 seeds: a scan that loses them stops before later entries). |
| The program's structure | FACT: swapping two interrupt vectors, changing the inline argument of `call 7e3b` at 0x723c (9166 to 9168) and swapping two cells of A9L's task table (0x218a/0x218c) each change the strategy id (`vectors_arguments_and_table_cells_are_part_of_the_strategy`). |
| Unusual instructions left in reached code | FACT: 6 images reach 1-2 instructions naming a word register at an odd address (AKC0 0xB464, a real patch; HUG2/P5X0 0x380e and 0x3815; ANTI 0x2e0c and 0x3085; VET1 0x380a; M0M2 0x2820 and 0x2824). INFERENCE: apart from AKC0 these are data walked as code. They sit inside the code area, so they are the same in every catch code and do not split groups. |
| Speed | About 0.2 s per image in a release build. |

## 3. The grouping (113 images, 53 strategy ids, scheme 2)

Each row is one strategy id (the first 8 hex digits; the full ids are in the golden file).
"@addr" is the catalog's checksum table address, which is evidence independent of the walk. FACT
for every row: no strategy id has two different checksum addresses, and no two ids reach
byte-identical code (a pair with no changed instruction would mean the walk, not the code, tells
them apart; there are none). `tests/identity.rs` checks this grouping image by image without
naming ids, so a regenerated golden file cannot hide a change in it.

| Id | Images | Checksum | Notes |
|---|---|---|---|
| 4d7a6124 | GUFB/A3M, A3M1, A3M2, A9M, D3D, S0Z, X3Z; openeec-A9L/A9L.bin (32 KB); dantob/0A9L/A9L.BIN (56 KB); kvitek/A9L.BIN | @786a (S0Z, kvitek: not found) | The GUFB strategy. FACT: GUFB.xdf's header says "Covers A9L, A9M, A3M, A3M1, A3M2, D3D1, S0Z and X3Z". |
| 0856795d | mercury64/A9L2/A9L2_220405.bin | @786a | GUFB with patched code: against openeec's A9L, 49 instructions changed (12 only in a constant), 134 added and 12 not reached. The added code is at 0xA000-0xD55B, above the checksum range; the curves it searches at 0xD660-0xD756 are data and count in the calibration id. INFERENCE: a tuner's modified A9L. |
| 11a6f8c8 | GUF1/A9P, A9T, C3W, C3W1 | @7826 | |
| 7bdc28bf | GUFA/A9S, 8LD | @7858 | |
| 63d9d8d1 | CBAZA/FCL0, J4J1, L4C1, S4M1, T4M0, U4P0, W4H0, ZA0; mercury64/KID2/T4M02 | @4194 | |
| 2474e065, 5312e398 | CBAZ0/HUG2; CBAZ0/P5X0 | @418a both | Same reached code; the 46 instructions that differ all differ only in a constant, by a factor of 1.2 (e.g. `ml2w R54,f424` vs `cb73`, `cmpw R3e,61a8` vs `5161`). INFERENCE: one program built for two clock frequencies. |
| 6da32391, 42f0ae4e | CZAW0/T4J1; CZAW0/W4D2 | @4202 both | Same as CBAZ0: 44 instructions differ, all in a constant. |
| 77b2a090 | CZAJL/DZA1 | @3a2a | |
| b165e332 | ANY1/ANY1, GUM0, HAG0, KIP0, LAG0, M3Y, NAP2, RAT1 | @3848 | |
| ab290459 | C1A1/C1A1, D1L1 | @37e0 | |
| 11d2d12e | GSALI/M2Y, X1A2, X2P (56 KB + 16 bytes), Z1Z2; KID2/GSALI_M2Y, GSALI_X2P, GSALI_Z1Z2 | @3cec | The KID2 copies have the same calibration ids as the eecanalyzer ones (same bytes). |
| 78ba3746 | GSALC/E1X, W1M | @3bf8 | |
| a79dcec7 | AHACA/BIO0, MOB1 | @36f0 | |
| fbc1e1b2 | AHACA/AKC0 | | One instruction differs from BIO0/MOB1: 0xB464 `stb R38,[R74+27]` became `ad3w R38,R27,R44`. INFERENCE: a patch that disables a store. |
| 30c78f2b | AHACB/HOG0, VEX1; VEX1/WAY1 | @36f8 | |
| 3876d801 | mercury64/BIGBERTHA/BERTHA | @36f8 | HOG0 with patched code (0x7ba0, 0x9b74, 0xD295-0xD32E). |
| 5ed2cfe1 | GHAJ0/ANTI | @4322 | |
| 9a819999 | VET1/VET1 | @42d4 | |
| d8392cb3 | DC/DC, DC/DE; LUX0/DE | @7c9a | LUX0/DE.BIN is the DC strategy (and the same bytes as DC/DE.bin). |
| 51c4d178 | LUX0/DA1 (32 KB), LUX0/DB1; KID2/DA1 | @7cd8 | |
| 3377f93b | GURE/C0S, L0E1 | @2f3e | |
| 1ae15041 | ELK1/U2L1 | | |
| 29cbd3be | LHBL0/C3P1 | @79fa | |
| 75fac2a8 | LHBL0/C3P2, C3P3, ICY1 | @7ee4 | The LHBL0 folder holds two strategies, as the checksum addresses already said. |
| daa3de24 | LHBL1/P2Y0 | @7f8a | |
| 9d5cf64e | LHBL2/ALT0; KID2/LHBL0 | @7fd0 | |
| aa3b339d | openeec-LA3/la3.bin; LA3/LA3.BIN, 8UA, LB3 (all 32 KB) | | |
| 19a1cc5d | LA3/LA3_MAF (56 KB) | | Not a 56 KB copy of LA3: 15 instructions changed, 130 and 23 reached by only one. INFERENCE: a MAF conversion. |
| e2ee3f16 | mercury64/LA3_SD | | Also different code from LA3. |
| eee39f34 | LA/LA | | |
| a04954a8 | LB2/LB2 | | |
| 16795c8c | PE/PC1, PE, PF2, PF3, PK, PK1 | | |
| 3be379c0, ce081340 | PE/"PE MAF"; PE/PE_MAF | | Two different modified versions of PE (33 and 23 instructions changed). |
| 2b29124d | dantob/0000/0DDB | @61d8 | |
| c9e4baec | dantob/87DA/7DAC, 7DBC | @60e8 | |
| 100dd0ab | dantob/90DA/0DBF | @6386 | |
| 13c9ab5a | dantob/91DA/1DCD, 1DKD; dantob/93DA/3DBC | @7e38 (1DKD) | 3DBC is filed under 93DA but runs the 91DA strategy. |
| 70709e52 | dantob/93DA/3DAC | @6296 | |
| 096a26dd | VP1/VP1 | @682a | |
| 1b71be4b | KID2/300M, E290 | @7966 | |
| 82ea726e | KID2/A1C | @937e | |
| bdb04948 | KID2/BAN1; KID2/diff/KID2 | @7d34 | |
| fd14f5fd | KID2/JOY0 | @83a4 | |
| fed2f8e8 | KID2/L2L | @7564 | |
| 269f402c | KID2/SUB2 | @97e2 | |
| 63635694 | KID2/P3M | @331c | 8065 code: the walk stops at an opcode the 8061 does not have; verdict `Unknown`, so this id means little. |
| fd935157 | openeec-M0M2 | | |
| 1ee10e43 | openeec-SD8A/8SD | @5868 | |
| 354a8879 | openeec-X1L | @2de6 | |
| 75d31942 | openeec-AA/aa.bin (8 KB) | | |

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
  (`tables::GUFB`, a scheme-2 key). `tables::match_definition` reports A9L2 as related, without
  applying the definition: "nearest verified: GUFB (v2-4d7a6124a078f92a), 49 instructions changed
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
- Coverage gaps: return addresses kept in a register and pushed later (A9L 0x79de `ldw R34,79f9`),
  tables whose base is passed in by the caller (A9L `TPtr` at 0x2687 for HSO command tables,
  partly found), and short table targets surrounded by code the walk does not reach (above).
- FACT: junk above the ROM can still move the strategy id when it is not fill-like (no repeat
  with period 1, 2 or 4) and the code calls into it: A9L-family code calls a console at 0xD006, so
  random bytes there walk as code. FACT: none of the 113 real images is affected; their junk is
  fill-like or the id agrees with the 32 KB copy.

## Cross-links

- `../10-sources/GUFB.xdf` (header: the GUFB catch codes)
- `../05-hardware-io/a9l-tables-and-idle.md` (the A9L definition)
- `../08-emulator-notes/tables.md` §4 (interrupt vectors)
- `../../emulator/docs/plans/definition-workbench.md` (phase 1: strategy identity)
