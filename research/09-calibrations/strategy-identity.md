# Strategy identity: grouping the public EEC-IV images by their code

**Status:** measured 2026-11-19 on all 113 EEC-IV images in `roms/public/catalog.tsv`.
**Code:** `emulator/src/identity.rs`; tests `emulator/tests/identity.rs`; the grouping below is
printed by `cargo run --release --example identity_groups` (add `-- --dynamic` for the run check).
**Labels:** FACT = measured or read from a source, INFERENCE = reasoned, UNKNOWN = not settled.

## Why

Calibration definitions and labels must attach to a **strategy** (the program) and not to a file
name. A strategy is shipped in many **catch codes**: the same code with a different calibration.
Before this work the emulator applied its A9L definition wherever 52 bytes of A9L's spark code
were present. Those bytes also occur in the GUF1 and GUFA images, whose tables turn out to be at
other addresses (section 5).

## 1. Method

- **Strategy id.** A static walk finds the code: it starts at the reset address 0x2000 and follows
  every jump, call, return and branch, decoding with the emulator's decoder. The id is a 64-bit
  FNV-1a hash of every instruction reached, with its address. Two images get the same id only if
  they reach the same instructions with the same bytes at the same addresses.
- **Calibration id.** A hash of every ROM byte the walk does not reach as code (the data), with its
  address. The range is the image's own checksum range when an A9L-style checksum table is found
  (word pair `2000, end` summing to zero, as `roms/validate_bin.py` searches), otherwise up to the
  last byte that is not FF.
- **Indirect jumps.** FACT: the 8061 has no indirect jump or call instruction. EEC-IV code jumps
  indirectly by pushing an address and executing `ret`. The walk follows:
  - constants pushed as return addresses (A9L `push 2151` in the background loop at 0x215d);
  - jump tables read by `push [Rx]` or `push [Rx+table]` shortly before a `ret` (A9L task lists at
    0x218a, self-test procedure lists at 0x7168-0x71d6; LHBL and ANTI variants with up to 12
    instructions, including flag tests and pushed constants, between the push and the `ret`);
  - inline arguments: bytes after a `call` that the callee reads and skips (A9L `Get_par` at
    0x3695). The walk runs each callee in a sandbox (a copy of the machine fresh from reset, watchdog
    off) with the call's real return address on the stack, and sees where it returns.
- **Precision before coverage.** One calibration byte walked as code would split the catch codes of
  a strategy, while missing some code costs nothing. So vectors, pushed addresses and table entries
  are candidates that must pass checks: legal instructions only, no instruction starting inside
  another (except the signed/unsigned multiply overlap HOG0 uses at 0x9248), some path returns or
  joins known code, at least 3 instructions unless it joins known code, few unusual instructions
  (word registers at odd addresses, `skip`, `reti` outside an interrupt), and not in EPROM fill.
  Details in the module documentation.

## 2. How good is the walk

| Check | Result |
|---|---|
| A9L against SAD's listing (`emulator/testdata/A9L_lst.txt`) | FACT: 24,201 of 24,677 bytes SAD lists as instructions are reached (98.1 %); **0** bytes SAD lists as data (vectors, words, tables, `#args`) are reached; one start SAD does not list (0x6f48, SAD shows `??`; it is the target of `push 6f48`). |
| A9L inline arguments | FACT: 184 of SAD's 197 `#args` sites get the same length, none a different one; the other 13 are in code the walk does not reach. 0x79f9-0x7a73 is reached through a return address kept in a register (`ldw R34,79f9` at 0x79de, pushed later). 0x80f4-0x814a follows `scall 81ca`, whose callee tests a RAM flag first; from the sandbox's reset state it takes the path that does not return. |
| Executed vs walked (2 s with no inputs, every image) | FACT: 566 of 231,459 executed instruction addresses are not walked (99.76 % walked). The A9L family, GUF1, GUFA, CBAZA, ANY1, LA3 and PE miss 0 or 1. The worst are 300M/E290 (53), aa.bin (49) and 8SD (46). |
| Randomised calibration | FACT: randomising every ROM byte in which the members of a strategy differ, 60 times each for GUFB, CBAZA, ANY1, GSALI and AHACA, never changed the strategy id (`tests/identity.rs calibration_bytes_do_not_move_the_strategy_id`, AHACA without the patched AKC0). |
| Unusual instructions left in reached code | FACT: 7 images reach 1-4 instructions naming a word register at an odd address (AKC0 0xB464, a real patch; HUG2/P5X0 0x380e and 0x3815; ANTI 0x2e0c and 0x3085; VET1 0x2e0f-0x2e17 and 0x31e4; A1C 0x9800; M0M2 0x2820 and 0x2824). INFERENCE: apart from AKC0 these are data walked as code. They sit inside the code area, so they are the same in every catch code and do not split groups. |
| Speed | About 0.1 s per image in a release build. |

## 3. The grouping (113 images, 53 strategy ids)

Each row is one strategy id. "@addr" is the catalog's checksum routine address, which is evidence
independent of the walk. FACT for every row: no strategy id has two different checksum routine
addresses, and no two ids reach byte-identical code (a pair with no changed instruction would mean
the walk, not the code, tells them apart; there are none).

| Id | Images | Checksum | Notes |
|---|---|---|---|
| d6064734 | GUFB/A3M, A3M1, A3M2, A9M, D3D, S0Z, X3Z; openeec-A9L/A9L.bin (32 KB); dantob/0A9L/A9L.BIN (56 KB); kvitek/A9L.BIN | @786a (S0Z, kvitek: not found) | The GUFB strategy. FACT: GUFB.xdf's header says "Covers A9L, A9M, A3M, A3M1, A3M2, D3D1, S0Z and X3Z". |
| fcbabd0f | mercury64/A9L2/A9L2_220405.bin | @786a | GUFB with patched code: 49 instructions changed, 134 added (including code at 0xD660-0xD756 in the 56 KB file). INFERENCE: a tuner's modified A9L. |
| d7472b7f | GUF1/A9P, A9T, C3W, C3W1 | @7826 | |
| b2d38aaf | GUFA/A9S, 8LD | @7858 | |
| 0f9a5631 | CBAZA/FCL0, J4J1, L4C1, S4M1, T4M0, U4P0, W4H0, ZA0; mercury64/KID2/T4M02 | @4194 | |
| f6083747, 28b885c0 | CBAZ0/HUG2; CBAZ0/P5X0 | @418a both | Same reached code; the 46 instructions that differ all differ only in a constant, by a factor of 1.2 (e.g. `ml2w R54,f424` vs `cb73`, `cmpw R3e,61a8` vs `5161`). INFERENCE: one program built for two clock frequencies. |
| 12b0c4ea, 6a8fd34c | CZAW0/T4J1; CZAW0/W4D2 | @4202 both | Same as CBAZ0: 44 instructions differ, all in a constant. |
| c9af0d42 | CZAJL/DZA1 | @3a2a | |
| d3a10b19 | ANY1/ANY1, GUM0, HAG0, KIP0, LAG0, M3Y, NAP2, RAT1 | @3848 | |
| fadc84fd | C1A1/C1A1, D1L1 | @37e0 | |
| 0e3457cd | GSALI/M2Y, X1A2, X2P (56 KB + 16 bytes), Z1Z2; KID2/GSALI_M2Y, GSALI_X2P, GSALI_Z1Z2 | @3cec | The KID2 copies have the same calibration ids as the eecanalyzer ones (same bytes). |
| 590b1bc5 | GSALC/E1X, W1M | @3bf8 | |
| a1311aca | AHACA/BIO0, MOB1 | @36f0 | |
| ea959f18 | AHACA/AKC0 | | One instruction differs from BIO0/MOB1: 0xB464 `stb R38,[R74+27]` became `ad3w R38,R27,R44`. INFERENCE: a patch that disables a store. |
| 6d0ca710 | AHACB/HOG0, VEX1; VEX1/WAY1 | @36f8 | |
| 3366e164 | mercury64/BIGBERTHA/BERTHA | @36f8 | HOG0 with patched code (0x7ba0, 0x9b74, 0xD295-0xD32E). |
| fe6321b6 | GHAJ0/ANTI | @4322 | |
| 44d718f2 | VET1/VET1 | @42d4 | |
| ffe600de | DC/DC, DC/DE; LUX0/DE | @7c9a | LUX0/DE.BIN is the DC strategy (and the same bytes as DC/DE.bin). |
| 5e08b4a4 | LUX0/DA1 (32 KB), LUX0/DB1; KID2/DA1 | @7cd8 | |
| 1105d3c2 | GURE/C0S, L0E1 | @2f3e | |
| 5c5dc3c4 | ELK1/U2L1 | | |
| 56f2a204 | LHBL0/C3P1 | @79fa | |
| 7412479c | LHBL0/C3P2, C3P3, ICY1 | @7ee4 | The LHBL0 folder holds two strategies, as the checksum addresses already said. |
| af066355 | LHBL1/P2Y0 | @7f8a | |
| e9467c48 | LHBL2/ALT0; KID2/LHBL0 | @7fd0 | |
| bdeb56f0 | openeec-LA3/la3.bin; LA3/LA3.BIN, 8UA, LB3 (all 32 KB) | | |
| 2a80655e | LA3/LA3_MAF (56 KB) | | Not a 56 KB copy of LA3: 15 instructions changed, 130 and 23 reached by only one. INFERENCE: a MAF conversion. |
| fc14b4f4 | mercury64/LA3_SD | | Also different code from LA3. |
| 75d23e1d | LA/LA | | |
| c97c77bc | LB2/LB2 | | |
| 306d5b9f | PE/PC1, PE, PF2, PF3, PK, PK1 | | |
| 9cef8af2, 8ecaa2f9 | PE/"PE MAF"; PE/PE_MAF | | Two different modified versions of PE (23-33 instructions changed each). |
| a7851655 | dantob/0000/0DDB | @61d8 | |
| 5e03296c | dantob/87DA/7DAC, 7DBC | @60e8 | |
| 63c6cf77 | dantob/90DA/0DBF | @6386 | |
| 01a19b37 | dantob/91DA/1DCD, 1DKD; dantob/93DA/3DBC | @7e38 (1DKD) | 3DBC is filed under 93DA but runs the 91DA strategy. |
| 0effe15c | dantob/93DA/3DAC | @6296 | |
| 377c5c13 | VP1/VP1 | @682a | |
| 0f00a279 | KID2/300M, E290 | @7966 | |
| dfb53724 | KID2/A1C | @937e | |
| dd99c36b | KID2/BAN1; KID2/diff/KID2 | @7d34 | |
| 72eb5c19 | KID2/JOY0 | @83a4 | |
| 5bcee187 | KID2/L2L | @7564 | |
| 6888dec3 | KID2/SUB2 | @97e2 | |
| 3ae74327 | KID2/P3M | @331c | 8065 code: the walk stops at an illegal 8061 opcode; the id is still computed. |
| b8446c75 | openeec-M0M2 | | |
| fddbaa63 | openeec-SD8A/8SD | @5868 | |
| 965d8243 | openeec-X1L | @2de6 | |
| b56ffb59 | openeec-AA/aa.bin (8 KB) | | |

The short ids are the first 8 hex digits; they change if the walk or the emulator changes (see
section 6).

## 4. Calibration ids and layouts

- FACT: the 32 KB A9L (openeec) and dantob's 56 KB copy (identical from 0x2000 to 0x9FFF, junk
  from 0xA000) have the same strategy id and the same calibration id. So do the 32 KB A9L padded to
  56 KB with FF and laid out as 64 KB (`tests/identity.rs layouts_of_one_image_agree`).
- FACT: within each strategy the catch codes have different calibration ids, except copies of the
  same bytes: A3M and A3M1 (identical from 0x2000 to 0x9FFF, they differ only in the junk above
  0xA000), the eecanalyzer and KID2 copies of GSALI, DC/DE and LUX0/DE.
- FACT: DC/DE.bin (32 KB) and LUX0/DE.BIN (56 KB) are a second real pair of one image in two
  layouts: same strategy id and same calibration id (`tests/identity.rs
  layouts_of_one_image_agree`).
- INFERENCE (limitation): when no checksum table is found, the calibration hash runs to the last
  byte that is not FF, so a junk-filled 56 KB copy without a valid checksum (kvitek A9L, S0Z) gets a
  calibration id that includes its junk.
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

- FACT: GUF1 and GUFA look up the same kinds of tables with the same column counts, but shifted
  (A9L's base spark table 9574 is 955c in GUF1 and 9560 in GUFA). The old fingerprint applied the
  A9L definition to them, so it named the wrong bytes.
- INFERENCE: GUF1 and GUFA are close relatives of GUFB (52 % and 61 % of their reached
  instructions are identical to A9L's), with their calibrations laid out a little differently. A definition for them
  can be derived from A9L's by the shifts above, but each entry needs checking.
- Decision: `tables::definition_for` applies the A9L definition only to the GUFB strategy id
  (`tables::GUFB`). A9L2 is left out (UNKNOWN): its lookups are not A9L's. The code fingerprint is
  gone. `tests/identity.rs` checks that the definition applies to exactly the 10 GUFB images.

## 6. Limits and open points

- INFERENCE: the ids depend on the walk and on the emulator that runs the sandbox (A9L's `Test_IO`
  waits on the I/O timer). A change to either can change every id. `tests/identity.rs` pins the
  GUFB id and its failure message says how to regenerate `tables::GUFB`.
- INFERENCE: a callee run in the sandbox takes the path its reset-state RAM leads to. If it
  branched on a calibration byte read at a fixed address before reading its arguments, catch codes
  could get different argument counts and so different ids. The randomisation test (section 2)
  found no such case.
- UNKNOWN: whether real hardware treats a word operand at an odd register address the way the
  AKC0 patch assumes.
- Coverage gaps: return addresses kept in a register and pushed later (A9L 0x79de `ldw R34,79f9`),
  and tables whose base is passed in by the caller (A9L `TPtr` at 0x2687 for HSO command tables,
  partly found).
- FACT: junk above the ROM can move the strategy id when it is not fill-like (no repeat with
  period 1, 2 or 4) and the code calls into it. Randomising A3M's bytes above 0xA000 changed its
  GUFB id, because A9L-family code calls a console at 0xD006 and random bytes there walk as code.
  This is why the randomisation test only changes bytes up to the checksum end. FACT: none of the
  113 real images is affected; their junk is fill-like or the id agrees with the 32 KB copy.

## Cross-links

- `../10-sources/GUFB.xdf` (header: the GUFB catch codes)
- `../05-hardware-io/a9l-tables-and-idle.md` (the A9L definition)
- `../08-emulator-notes/tables.md` §4 (interrupt vectors)
- `../../emulator/docs/plans/definition-workbench.md` (phase 1: strategy identity)
