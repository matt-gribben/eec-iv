# V3-R: the key census, the listing and the 8065 table hook

Research for build-plan.md §3 "V3-R (research)", items 1-4, with RUTH (ATAFF) and PYAF2 throughout,
and the inline-argument callees (the 0:43CB kind) per family for the listing and V3b's walk.
Static only: no cargo, no emulator build. Claim rows are in [`V3R.tsv`](./research/v3r/V3R.tsv) (columns `id`,
`claim`, `evidence`, `label`, `verified`, as in the v2-groundwork tables). Labels: FACT (bank:addr
with bytes, a byte compare or a tool run over the bytes), INFERENCE (with the reason), UNKNOWN (only
for facts outside the ROM). `verified` is `confirmed (<source>)` where a second, independent source
agrees (dantob's listing, a whole-bank byte compare, the GW tables), and `single-pass` otherwise.

Never printed here: any byte of the VID blocks (only addresses), any VIN serial.

## Method and tools

All tools are stdlib Python run with `python3 -I`, in `tools/`, over the images of
`research/09-calibrations/<GROUP>/roms/` in the main checkout (PYAF2 arrived on main in 0bfce5a;
the eecv-research worktree at 39feb00 does not have it). Bank maps are the loader result of a
pinned copy of the release `eec-dis` (`tools/eec-dis.pinned`, header line "file slots hold banks
…"). In the repository the tools and outputs are under `research/v3r/` beside this note: `tools/...`
and `out/...` below mean `research/v3r/tools/...` and `research/v3r/out/...`. The pinned binary and
`out/walks/*.pkl` are not kept; the tools take the binary from `EEC_DIS` and the checkout from
`EEC_ROOT`. Every banked member's sha256 matches its group file (52 of 52, `out/banks.tsv`; P3M's
ledger gives no sha256 to compare).

| Tool | What it does | Output |
|---|---|---|
| `banks.py` | sha256 of each bank's 0x2000-0xFFFF (and bank 9 below 0xFF00) per image; clusters | `out/banks.tsv` |
| `dec65.py` | a port of `decode.rs` `decode_8065`, checked against the pinned eec-dis by `check_dec.py` | |
| `sb65.py` | a small 8065 interpreter used as the sandbox for inline arguments (identity.rs `call_arguments` style; ROMBANK, PUSHP/POPP and PSW.MB, data bank from 0x11) | |
| `walk65.py`, `census.py` | the model of V3b's walk: reset 8:2000, the 40 vectors of every bank, ROMBANK transfers, pushed code addresses, push-and-RET tables, ASP-loaded task lists, inline argument bytes per call site by the sandbox; candidates accepted as identity.rs does (no overlap, no start inside an instruction, argument or vector, no fill) | `out/walks/*.pkl`, `out/census-run.txt` |
| `diffclass.py`, `immdiff.py` | program fingerprint per image (every walked instruction, argument and vector byte), the classes, and every differing byte classed (walked / near / data; immediate / opcode / other by a flip test on the decoder) | `out/fingerprints.tsv`, `out/diffs.tsv`, `out/walked-diffs.txt`, `out/classes.tsv`, `out/immdiff.tsv` |
| `census_table.py` | the joined census table | `out/census.tsv`, `out/census-table.md` |
| `coverage.py` | walked bytes against non-FF bytes per bank | `out/coverage.tsv` |
| `stackchk.py`, `why.py` | every call site the sandbox left unresolved, checked by enumerating every path of the callee (stack depth on SP and ASP, both arms of every branch, nested calls), once over all paths and once with the flag bit the caller set just before the call | `out/unresolved.tsv` |
| `unusual.py` | identity.rs's "unusual instructions" (odd word register, SKIP, RETEI) per image | `out/unusual.tsv` |
| `inline_table.py` | inline-argument callees per family | `out/inline-callees.tsv` |
| `listcmp.py`, `v33.py` | the walk and the pinned eec-dis against dantob's `NGIC9_lst.txt` | `out/v33-precheck.txt` |
| `hooks.py`, `hooksites.py`, `r11.py` | table/function hook patterns on every bank; hook call sites (NGIC9A5, RUTH, PYAF2); every walked writer of SFR 0x11 | `out/hooks.tsv`, `out/hooksites.txt`, `out/r11.tsv` |

The walk is a model of the walk V3b plans (build-plan V3b, `src/identity.rs` scheme 3 carried to
the 8065), not that walk: V3b's own sandbox and adjacency rule may reach a little more or less.
Where a number below depends on the model, the row says so.

## 1. Key census

### 1.1 The images

52 banked images (the 51 of the plan plus PYAF2) and P3M: 53 walks. File orders: [0, 1, 8, 9] for
every 256 KB image (ATAFF, CVAF1, JCOL, MPAL6, N9XJ6, N9XL1, NGIC9, NGICA, PYAF2, RZASA, RZAU1),
[1, 8] for CCAQA, CDAN4, CDAN6, [8, 1] for CQAB1, [8] for P3M (V3R-1). The full table, one row
per image (walk counts per bank, inline sites, program bytes, fingerprint, key class, banks shared
byte for byte), is `out/census-table.md`; the summary:

| Group | Images | Code banks byte-identical across members | Keys (identity.rs scheme: immediates hashed) | Keys with immediate bytes masked | Claim |
|---|---|---|---|---|---|
| NGIC9 | 12 | banks 0, 8 and 9 below FF00 identical in all 12 | 1 | 1 | V3R-2, -3 |
| NGICA | 2 | banks 0, 8, 9 below FF00 identical | 1 (not NGIC9's) | 1 | V3R-2, -3 |
| CVAF1 | 3 | banks 0, 8, 9 below FF00 identical | 1 | 1 | V3R-2, -3 |
| JCOL | 1 | — | 1, not CVAF1's: code patches | 1 | V3R-8 |
| CDAN4 | 23 | no bank shared | **12** (pairs, and DDX3 alone) | 1 | V3R-4, -6, -7 |
| CCAQA | 2 | no bank shared | **2** (A4X2, VML0) | 1 | V3R-5 |
| CDAN6, CQAB1, MPAL6, N9XJ6, N9XL1, RZASA (MPON), RZAU1 (CBR2), P3MA | 1 each | — | 1 each, all different | 1 each | V3R-3 |
| ATAFF (RUTH) | 1 | — | 1, unique | 1 | V3R-9 |
| PYAF2 | 1 | — | 1, unique | 1 | V3R-10 |
| **All** | **53** | | **28** | **16** (one per group) | V3R-3 |

V3.1's expectations hold in the model: one key for the 12 NGIC9 members, another for the 2 NGICA
members, CBR2 and MPON differ, the 3 CVAF1 members share one key, JCOL has its own (V3R-3, -8).

Two NGIC9 pairs are the same calibration under two names: 12BE (dantob) and 12BE au3
(pcmhacking) have identical banks 0, 1, 8 and 9 below FF00, and so do 12ZE and 12NC; each pair
differs only in 9:FF00-FFFF (V3R-2). They share a key under any scheme; their calibration ids
differ only through the VID bytes.

### 1.2 Groups that split under the identity.rs scheme

**CDAN4 (23 → 12 keys).** All 23 walks have the same shape: the same instruction starts, lengths,
kinds, inline sites and inline lengths. Every walked byte that differs between members is an
immediate operand byte of a walked instruction (flip test: changing it changes only the decoded
immediate), 4 to 614 bytes per member against BBS4, in banks 1 and 8 (V3R-4). Examples:
1:7187 `89,20,4e,83` cmpw R83,4E20 (BBS4) against `89,60,6d,83` (CCA1); 1:7cda `a1,cd,8c,48`
ldw R48,8CCD against `a1,66,66,48`. These are calibration constants compiled into code. The
identity.rs scheme hashes every walked byte, so each different set of immediates is its own key.
The classes (letters as in `out/census.tsv`):

| Class | Members | Cylinder immediate 1:7063 (`ldzbw R58,n`) | Walked bytes differing from BBS4 |
|---|---|---|---|
| A | BBS4, DDX4 | `ad,08,58` (8) | 0 |
| B | CCA1, LLX4 | 8 | 572 |
| C | DDX3 | 8 | 4 (8:EF96, EFA0, F008, F033: `cmpb R79,n`) |
| D | FTE1, LJC1 | 8 | 388 |
| E | GGL4, HPP4 | 8 | 211 |
| F | GLS0, HDD0 | `ad,06,58` (6) | 581 |
| G | HYY1, KZA1 | 6 | 611 |
| H | JJT0, NYC0 | 6 | 614 |
| I | JPA1, NNC1 | 6 | 578 |
| J | JZP4, KFF4 | 8 | 4 (8:40CB, BB12, BB1E, BB4D: 0x54 for 0x58) |
| K | PCL4, ZXA4 | 8 | 209 |
| L | RCX5, SPP5 | 6 | 611 |

So the V6/V8 split the plan expected (1:7063) is there, but inside a finer split: no class mixes
V6 and V8, and the largest class has 2 members (V3R-4, -6). Within each pair the differing bytes
are all outside the walk: 1:2004-2005, 1:200A, 1:FF0B-FF0C, 1:FF18-FF19, 8:200A, plus 0 to 13
calibration bytes (for example 1:4357-435B; 1:399D, 1:57BA-57E0, 1:5813 in the V6 pairs) (V3R-7).

**CCAQA (2 → 2 keys).** One walked byte: 8:21C1 in `a1,35,82,34` ldw R34,8235 (A4X2) against
`a1,34,82,34` ldw R34,8234 (VML0) at 8:21C0 (V3R-5).

**JCOL against CVAF1.** Not a calibration-only change. JCOL patches code: 0:F5E8 `b1,6d,46`
ldb R46,6D replaces `b3,01,c0,07,46` ldb R46,[R0+7C0]; 0:F5F0 `df,07` je for `d7,07` jne;
8:33B8 orb R9,40 for orb R89,40; 8:F80F `ef,45,07` call FF57 into a new routine at 8:FF57-FFFE
(FF fill in CVAF1); 9:97AA, 9:9829, 9:DF5C, 9:E5B9 branch changes (V3R-8). The patched
9:9829 `d3,02` jnc 982D lands inside the instruction 9:982B `b3,ff,e2,06,3c` (ldb R3C,[RFE+6E2]);
9:982D decodes as `e2`, which `decode.rs` has no 8065 instruction for. The walk therefore refuses
the candidate 8:F9F9 (an entry of the task table at 1:A72C) and loses 1,161 instructions that
CVAF1's walk has (48,820 against 47,659). The key stays deterministic and distinct. What the
silicon does with opcode E2 is UNKNOWN (outside the ROM). This run's diff classes 196 walked,
3 near and 4,383 data bytes against DNL0 (4,582 in all); the V2-R family-A count
(`research/02-processors/8065/v2-groundwork/tools/v2r-fam-a/out/jcol_vs_dnl0_counts.txt`: bank 0 193, bank 1 4,137, bank 8 168, bank 9 84,
4,582 in all) agrees in the total; the per-bank split is that run's.

### 1.3 RUTH and PYAF2

- **RUTH (ATAFF):** 36,729 instructions (0:11,105, 1:43, 8:16,915, 9:8,666), 729 inline sites,
  118,018 program bytes; a key of its own. No walked byte lies in 1:E000-FFFF (202 walked bank-1
  bytes, all vectors and stubs at 1:2010 and up): the key does not depend on the repository's
  padding, so the 216 KB dump with its map and the padded file give the same key (V3R-9).
  Coverage: walked/non-FF bytes 0: 35,167/37,419, 8: 53,298/53,129, 9: 29,351/29,000 (walked
  counts FF bytes that are instructions or arguments, so they can pass 100 %) (V3R-11).
- **PYAF2:** 54,442 instructions (0:17,046, 1:2,530, 8:17,229, 9:17,637), 340 inline sites,
  171,798 program bytes; a key of its own, not CVAF1's or JCOL's (174,856 and 175,020 walked bytes
  differ) (V3R-10). Coverage 0: 53,553/56,864, 8: 53,621/56,711, 9: 56,465/56,226.

### 1.4 How far the walk reaches (NGIC9A5 against dantob's listing)

dantob's SAD 4.0.5 listing of NGIC9 (`NGIC9.bin` is byte-identical to `12AF_NGIC9A5.256k.bin`)
was compared start by start with the walk (`listcmp.py`, V3R-12):

| Bank | Listing instruction starts | Walk | Both | Listing only | Walk only |
|---|---|---|---|---|---|
| 0 | 4,087 | 2,914 | 2,914 | 1,173 | 0 |
| 1 | 41 | 40 | 40 | 1 | 0 |
| 8 | 17,618 | 14,920 | 14,920 | 2,698 | 0 |
| 9 | 43 | 40 | 40 | 3 | 0 |

The walk has no start the listing lacks, and no walk start falls on bytes the listing calls data
or `#args`. Of the listing's 430 `#args` runs, 357 sit after walked call sites, and the walk's
inline length equals the listing's at all 357 (0:42E8's 28 sites among them); the other 73 runs
(292 bytes) sit in code the walk does not reach. The walk misses 8:2E4D-2F7B (the dormant HSO
facility, NGIC9-91), 8:306F-31BD (the bit-stream coroutine), 8:4E5C-50EA and 8:5202-683E,
8:6BC7-7235, 8:768E-76C8 and bank-0 0:2797-321E, 0:32C4-3506, 0:3575-3615. The entry mechanism of
the largest is a routine pointer read from a ROM record list, not a push-immediate or a
`push [table]`: 8:4D21 `b2,d3,24` ldb R24,[RD2++], 8:4D24 `b2,d3,25` ldb R25,[RD2++], then
8:4D3F `c9,19,4d` push 4D19, 8:4D42 `c8,24` push R24, 8:4D44 `f0` ret, over the lists 1:879B and
1:87A6 (NGIC9-43). The GW walk seeded these by hand (NGIC9.md:33). This matters for V3.2: the
lookup of 1:2132 is made from 8:5A28, inside the unreached 8:5202-683E (V3R-27).

So an equal key says the walked program is equal, not every byte of code. For the classes above,
the whole-bank byte compares back the equal keys (NGIC9, NGICA, CVAF1: banks 0, 8, 9 below FF00
identical); for CDAN4 the pairs differ only in the bytes listed in §1.2.

## 2. The listing

Fetched from github.com/dantob/aus-eec at tree `1027e802715988f450380705a98b27036f38dcbb` (the
tree JSON is kept beside it, `web/dl-dantob/aus-eec-tree-1027e80.json`), path
`NGIC9/NGIC9_lst.txt` (the same blob as `NGIC9/dis-sad405/NGIC9_lst.txt`), and the SAD 4.0.6 copy
`NGIC9/dis-sad406/NGIC9_lst.txt` saved as `NGIC9_lst.sad406.txt` (V3R-13):

| File (in `web/dl-dantob/`) | Git blob sha1 (= the tree's) | sha256 |
|---|---|---|
| NGIC9_lst.txt (SAD 4.0.5, 1,812,703 bytes) | e1573099a11fd8fbbd6f12746d2c3bf28b2cd3df | 832c58201bea06119667e24d06045fff91a9a2ff0959ea053cb73f06f1ee5c58 |
| NGIC9_lst.sad406.txt (1,877,173 bytes) | 3e0c11c74a2fb7ebb87f86ecd79c354da24fc004 | 33794d3effb648a2fd1f5c8f9013a139bca6d7b475d9e4fbb391e48cffd7bb0c |
| NGIC9.bin (262,144) | f752838cb989e16072a7d40794840eaddce0c57d | 5c265c415a0c61896026c34043fe3ca2e35b9f025d334e35976f2fe7707494ff |
| NGIC9_dir.txt | 55466cea75d00fe97f126d5662b3ab9ba4f6585d | 892bee8135e623246bf9bc6ec47706f3e4953ce846102ea125ff490641f694a4 |
| NGIC9_cmt.txt | cd71ba03c34c4d8d0203e22d24a1f9722718f2cf | 7d55190fb2d21926e0280db67379696d271428ee0a5e2f443f27514ea118727c |
| BIN-DECODER.txt | c73bcd3d501fedba8a921c66fee45203088c2575 | af22cc9d82691819d2790cebace5a7eab8fc9ea0a98d931ff92f78df2f58a483 |
| feature-bits.txt (`NGIC9/notes/`) | 7c8641b54a133d4aaafc78d69b9fd35022378850 | 473b5832c602413786f18c51ce00379a623708cb49c3f5128cf49eefb2129c42 |

`NGIC9_dir.txt` is byte-identical to the repository's
`emulator/docs/plans/evidence/eec-v/web/dl-dantob/NGIC9_dir.txt`. The listing, the SAD 4.0.6 copy,
`NGIC9_cmt.txt`, `feature-bits.txt` and the tree JSON were copied into that folder when this note
was integrated (2026-11-25); `NGIC9.bin` was not (it is a ROM image, not the listing).

**V3.3 pre-check** (`v33.py`, `out/v33-precheck.txt`): the pinned eec-dis against the listing at
8:2000-2004, the first 60 listing lines from the reset target 8:2597, the 160 vector words and
the stubs (8:2072-20EF, 0:2060-2127, 9:2060-2127, 1:86A4-876B): **386 lines compared, 386 agree**
in bytes and mnemonic (V3R-14). The format map the test needs: SAD prints addresses as five hex
digits with the bank first (`82597` = 8:2597); SAD prints the ROMBANK prefix `10 nn` as its own
line `bank n` and the instruction at +2, where eec-dis prints `rombank n; <instruction>` as one
line; SAD prints vector words as `vect <target>`, data as `word`, `byte`, `table`, `func`, and
inline arguments as `#args`; eec-dis decodes linearly, so 8:2005-200F (SAD `???` and `word`)
decodes as instructions and the test must take the listing's instruction lines only.

## 3. The 8065 table-lookup hook (eec-v.md:483, §8 risk)

### 3.1 The pattern

`hooks.py` scanned every bank of every image for the 8061 2-D lookup that `tables.rs` matches
(`5c r n t | 74 c t | d3 02 | 17 t+1 | 64 t b`: ml3b, ad2b, jnc +2, incb, ad2w) and for the same
routine with the carry folded into an add-with-carry (`5c r n t | 74 c t | b4 00 t+1 | 64 t b`:
ml3b, ad2b, **adcb Rt+1,R0**, ad2w), and for the two 1-D function searches of `tables.rs`
(byte step 2, word step 4) (V3R-25, -26):

| Family (images) | 2-D shape | 2-D hit (entry) | Registers row, ncols, col, base | 1-D byte / word search | Walked call sites of the 2-D entry |
|---|---|---|---|---|---|
| ATAFF (RUTH) | adcb | 8:2815 (8:2814) | R37, R38, R35, R3C | 8:26C2 / 8:2725 | 55 |
| PYAF2 | adcb | 8:2A10 (8:2A0F) | R37, R38, R35, R3C | 8:2885 / 8:28D1 | 62 |
| CDAN4 (23), CDAN6 | adcb | 8:26F5 (8:26F4) | R37, R38, R35, R3C | 8:25A2 / 8:2605 | 45 |
| CQAB1 | adcb | 8:303A (8:3039) | R37, R38, R35, R3C | 8:2EE7 / 8:2F4A | 44 |
| CVAF1 (3), JCOL | adcb | 9:24A0 (9:249F) | R37, R38, R35, R3C | 9:2399 / 9:23E5 | 64 (DNL0), 62 (JCOL) |
| MPAL6 | adcb | 8:299E (8:299D) | R37, R38, R35, R3C | 8:2898 / 8:28E4 | 51 |
| RZAU1 (CBR2) / RZASA (MPON) | adcb | 9:2D02 / 9:2DA6 | R37, R38, R35, R3C | 9:2B73, 9:2BBF / 9:2C17, 9:2C63 | 60 / 60 |
| NGIC9 (12), NGICA (2) | adcb | 8:4A9D (8:4A9C) | R3B, R3C, R39, R40 | 8:466D / 8:4717 | 33 |
| N9XJ6 / N9XL1 | adcb | 8:418B / 8:48CC | R3B, R3C, R39, R40 | 8:3D6F, 8:3E19 / 8:449C, 8:4546 | 32 / 32 |
| CCAQA (2) | 8061 (jnc/incb) | 8:3844 (8:3843) | R37, R38, R35, R3C | 8:36F2 / 8:3755 | 29 |
| P3MA | 8061 (jnc/incb) | 8:5C20 | R3B, R3C, R39, R40 | 8:5AFE / 8:5B74 | 18 |

The entry in brackets is the PUSHP before the pattern, which is the call target (the walked call
sites are counted to it). Every image has **exactly one** 2-D routine over all its banks and exactly one byte and one word
function search, each at a walked instruction start. 50 images use the adcb shape, 2 (CCAQA) and
P3M the 8061 shape. The 1-D searches match the `tables.rs` pattern except one byte in PYAF2
(§3.3). The call sites with their base and column setup are in `out/hooksites.txt`. So V3d's
`find_hooks` needs the second 2-D shape and a scan over every bank (one match per image across all
banks); nothing per strategy.

NGIC9A5's routine, for reference (V3R-25): 8:4A9C `f2` pushp; 8:4A9D `5c,3b,3c,3e` ml3b
R3E,R3C,R3B; 8:4AA1 `74,39,3e` ad2b R3E,R39; 8:4AA4 `b4,00,3f` adcb R3F,R0; 8:4AA7 `64,3e,40` ad2w
R40,R3E; 8:4AAA `b2,41,39` ldb R39,[R40++]; 8:4AAD `b2,40,3b` ldb R3B,[R40].

### 3.2 NGIC9A5's 1:2132

Sub 8:5A09 (dantob `Sub_85a09`) makes the lookup (V3R-27): 8:5A18 `a3,66,4c,3a` ldw R3A,[R66+4C]
(X, RAM 0x08CC), 8:5A1C `a3,66,4e,38` ldw R38,[R66+4E] (Y, 0x08CE), 8:5A20 `ad,0c,3c` ldzbw R3C,0C
(12 columns), 8:5A23 `45,d2,00,f0,40` ad3w R40,RF0,00D2, 8:5A28 `ef,71,f0` call 4A9C. RF0 = 0x2060
(NGIC9-19; dantob's comment file: "RF0 2060"), so the base is 0x2132; dantob's directive is
`table 12132 1219D "TABLE_Volumetric_Efficiency" :Y X O +12`, 12 columns over 0x6C bytes, 9 rows.
The table base of an 8065 lookup comes from a calibration base register plus a displacement
(`ad3w R40,RFx,disp`), as on the 8061.

### 3.3 The data bank

The table reads are unprefixed (`ldb R39,[R40++]`, `ldb R3B,[R40]`), so their bank is the data
bank: the low nibble of SFR 0x11 while expansion is on, and bank 8 while it is off (eec-v.md M1,
M2, HWREF §6-5.13). P3M never writes 0x11 and never enables expansion (P3M.md:19), so its table
reads go to bank 8. In the banked images every walked write of byte 0x11
(`out/r11.tsv`, V3R-28):

- the boot value: `ldb R11,81` (NGIC, N9X, CCAQA: 8:20EB, 8:20B4) or `ldb R11,11` (all others,
  8:20BB or 8:213B/8:213D); both give data bank 1;
- `ldb R11,11` restores in the inline-argument helpers;
- `stb Rxx,R11` / `ldb R11,Rxx` inside the inline-argument helpers, between `di` and the restore,
  where the helper sets 0x11 from the PSW its caller's PUSHP saved (`shrb Rxx,2` puts PSW.MB in
  the low nibble), so it reads the arguments in the caller's code bank (RUTH 8:276E-278A,
  8:7A04-7A1A, 8:7EC7-7EF4; NGIC9A5 8:46B6-46D2; RUTH 0:43F0-4413);
- a few more DI windows that write and restore 0x11 around one access (PYAF2 9:3335-3341,
  0:67E6 ...; CBR2/MPON 0:6568-65C2, 8:8444-844B, 9:85C5-85CC);
- not writes of 0x11: `clrw R10` (8:2169 and the like) is a word write, and word 0x10 is the
  pending register (eec-v.md P1 width rule); `stw R44,R11` (CBR2/MPON 8:70A6, CVAF1 8:6A3F) and
  `stw R4A,R11` (CVAF1 0:4730) are word-direct stores to an odd register, which Table 6-6 maps to
  the odd register bank (RAM 0x0110 with RB 0, `cpu65.rs` `rmap`), not to SFR 0x11.

So in the 52 banked images, whenever a table routine runs outside those windows, 0x11 has data
bank 1, the calibration bank (INFERENCE, strong: every writer is in the list and every non-1 value
is set and restored inside a DI window that makes no table call). The rule V3d needs is general:
the lookup's bank is the low nibble of 0x11 when expansion is on, else 8; no ROMBANK prefix is
used on the table reads in any family.

The 1-D search pattern of `tables.rs` requires `b[4] == 0x3D` (`jb B5,flags`). 52 images have
0x3D there; PYAF2 has `3b,a5` (jb B3,RA5) at 8:2889 and 8:28D5, so `find_hooks` as written misses
PYAF2's two function searches. The field is already read as `x_signed_bit = b[4] & 7`, so the
pattern should accept any `jb` (`b[4] & 0xF8 == 0x38`) (V3R-26).

## 4. Inline-argument callees (the listing and V3b's walk)

The sandbox measured every inline-argument callee of every image (`out/inline-callees.tsv`,
one row per family representative and callee, with sites, bytes per site and how it decided;
its rows marked `unresolved:` are decided in `out/unresolved.tsv` and §5: 0 bytes at every one).
The two the task names (V3R-20, -21):

- **NGIC 0:42E8 takes 6 bytes** at all 28 walked sites, and **0:42E5 takes 4** at its 26 (NGIC9
  and NGICA alike); dantob's `#args` agrees at every walked site; GW NGIC9-h2-1/-h2-2 say the same.
  V3-R item 4's check: the walk uses the GW §h.2 #2 answer.
- **RUTH 0:43CB takes 7 bytes** at all 24 sites, on every path: the normal path reads them at
  0:43FE-0:4410 (`b2,27,36` ldb R36,[R26++] … `ae,27,40` ldzbw R40,[R26++]: a word, four bytes,
  one more byte zero-extended) in the caller's bank (0:43F0 `a2,20,30` ldw R30,[R20]; 0:43F4
  `18,02,31` shrb R31,2; 0:43F7 `c4,11,31` stb R31,R11), then writes R26 back to the return slot
  (0:4417 `c3,20,02,26`); the two early exits (0:43E1, 0:43EC `sjmp 449D`) add 7 to the return
  address at 0:449D-0:44A5 (`a3,20,02,46` ldw; `65,07,00,46` ad2w R46,7; `c3,20,02,46` stw).

The callees fall into the same few roles in every family (`inline-roles.tsv`, V3R-22, -24). They
are oracle data for V3b and eec-dis, not a table for production code (AGENTS.md rule 3: the
walk measures them; nothing is keyed by address):

| Role | RUTH | PYAF2 | CDAN4 / CDAN6 | CQAB1 | CVAF1 / JCOL | MPAL6 | RZASA (MPON) / RZAU1 (CBR2) | NGIC9 / NGICA | CCAQA | P3M |
|---|---|---|---|---|---|---|---|---|---|---|
| 7-byte record helper (0:43CB kind) | 0:43CB ×24 | 9:2D11 ×23 | 8:4669 ×24 | 8:484C ×22 | 9:606C ×27 | 8:AF3C ×19 | 9:6CB3 ×20 / 9:6C0F ×20 | (0:42E8 ×28: 6; 0:42E5 ×26: 4) | — | — |
| Function lookup entries, 4 bytes (8 entries) | 8:26AA-271D | — | 8:258A-25FD | 8:2ECF-2F42 | — | — | — | 8:4653-470D | 8:36DA-374D | 8:5AD2-5B53 |
| Calibration-word fetch, 2 bytes | 8:7A23, 7A88, 7C08 | 0:DEB0, E07A, E13E | 8:7A7E, 7AE3, 7C70 (CDAN6 4 lower) | 8:831C, 8381, 850E | 0:FA8F, FC46, FD01 | 0:F97F, FB4A, FC0F | 0:F887, FA6C, FB37 / 1 lower | 0:4B7F, 513B, 5321; 0:4B0E, 4B13 | 8:34F2, 85CF, 862E, 9B2D, D41A | 8:3107, 3457 |
| Count-prefixed copy, 1 byte, and its wrappers (bytes in brackets) | 8:7EC1; 0:8525 (3), 87D5 (7), 8857 (4), 8961 (6), 898A, 8994, 89C7, 8A7B (9) | 0:DE0D; 0:CB04 (9), CB8C, CB9D, DC4B (4), DCD0, DD28 (7) | 8:94D2; 8:708D (3), 74DA (7), 755A (4), 75EA, 773D (6), 75F3, 7621, 7766, 779C (9) | 8:A51E; 8:792B (3), 7D78 (7), 7DF8 (4), 7E88, 7FDB (6), 7E91, 7EBF, 8004, 803A (9) | 8:7827; 0:E9BE, EAEF, EAFB (9), EA4A, EA5D, F8D4 (4), F94C (7) | 0:F8DC; 0:E584 (9), E60C, E61D, F72C (4), F7B1, F809 (7) | 0:F7E4; 0:E4A4 (9), E52E, E53F, F60E (4), F69D, F6F5 (7) / 1 lower | — | 8:9AA7; 8:7BCA, 80D1, 8144, 8238, 825D, 8265, 8291, 833E (2) | 8:3226; 8:38AF (10) |
| Bank-0 self-test helpers (NGIC) / other (P3M) | — | — | — | — | — | — | — | 0:420D (8), 4258 (6), 4295 (6), 432D (4), 435D (8), 51CC (4) | — | 8:30F5 (4), 323F (4), 3418 (6), 341B (6) |
| Callee that returns to its caller's caller | — | — | — | — | 8:E469 | 8:C76C | — | 8:8EA4 (NGICA 8:8EB0) | — | 8:2F38 |

Every inline-argument helper reads its bytes with 0x11 set from the caller's saved PSW.MB, so
the walk and the sandbox must give the helper the caller's bank, not the helper's (V3R-23).

## 5. The call sites the sandbox could not decide

The sandbox stopped without an answer at 380 call-site records over the 53 walks (RUTH 9, PYAF2
14, MPON 24, CBR2 12, the 23 CDAN4 images 8 each, …). The walk took 0 bytes there and went on.
`stackchk.py` enumerates every path of each callee instead of running it, first over all paths,
then again with the flag bit the caller set just before the call (`orb Rxx,<one bit>` in the 24
bytes before it) taken as still set (V3R-15 to -19):

| All paths | With the caller's flag | Records | Meaning |
|---|---|---|---|
| returns, 0 bytes | (none or same) | 150 | every path ends in RET (or RETEI, which pops PC as RET does, `cpu65.rs` 534-537) at depth 0; no path pops the return slot into a register or reads [SP+n] |
| returns on some paths; others end `popp; popp; retei` | returns, 0 bytes | 138 | the dual-entry device routines (below) |
| needs hand trace | returns, 0 bytes | 31 | the same routines reached through a nested call (RUTH 0:26FE via 0:5884, PYAF2 0:2DF7 via 0:73D3, CDAN4 1:699B via 1:9792 …) |
| needs hand trace | needs hand trace or no flag | 60 | idioms 2 to 4 below, and RZASA 0:DA39/0:E8BC (nested into MPON 0:7331, idiom 1) |
| never returns | | 1 | MPAL6 "8:C542": false code (item 5) |

**The dual-entry device routines** (the 0x0C00 and 0x0F40 windows). RUTH's helpers 0:2414,
0:248B, 0:258F, 0:2670 and 0:26FE run two ways. Entered by fall-through from an interrupt handler
(0:240F `31,94,02` jnb B1,R94,2414 continues into 0:2414; 0:2412 `22,ea` sjmp 26FE), they leave
through 0:27B3 `f2` pushp; `fa` di; four `stw R0,[R0+1F00]`; 0:27CD `f3` popp; 0:27CE `f3` popp;
0:27CF `f1` retei: the interrupt's own exit. Called as a chain from 0:27D0 (`f2` pushp; 0:27D1
`91,01,b1` orb RB1,1; 0:27D6-0:27DE five scalls; 0:27E0 `71,fe,b1` an2b RB1,FE; popp; ret; the
chain is called at boot from 8:21FA `rombank 0; call 27D0`), they test RB1 bit 0 and return by
RET (0:2418 `38,b1,08` jb B0,RB1; 0:2480 `30,b1,03` jnb B0,RB1,2486 with 0:2485 `f0` ret; 0:24F0
`30,b1,01` jnb B0,RB1,24F4 with 0:24F3 `f0` ret). With RB1 bit 0 set every path of every helper
returns to the chain with 0 bytes (FACT, every path enumerated with that bit fixed). The same
routines and flag sit in PYAF2 (chain 0:3015, flag RCE bit 4, 0:3016 `91,10,ce`), CDAN4/CDAN6
(1:6A60, RC2 bit 3), CBR2/MPON (0:2D78, RB6 bit 3), CQAB1 (RC2 bit 3), CVAF1/JCOL (RB7 bit 3)
and MPAL6 (RC4 bit 5). NGIC and N9X have none. A sandbox that
starts each callee from a fresh state has the flag clear, takes the interrupt-exit arm and pops the
chain's return address as a PSW: that is why it gave up at these 138 + 31 records.

Word-direct odd registers caused most of the sandbox's other "stack above the call frame" stops
(`stw R2C,R25` … `stw R24,R1D` at PYAF2 9:B574-B580; `ldw R38,R21` at CBR2 9:3284): Table 6-6
maps them to the odd register bank, not to SP (`cpu65.rs` `rmap`); `stackchk.py` treats them so.
The hand-traced idioms, each 0 bytes at the call:

1. **Paired conditional PUSHP/POPP**: RUTH 0:5A37 (0:5A38 `jnb B0,RC7` skips `pushp; di`; 0:5A76
   `jnb B0,RC7` skips `popp`), PYAF2 0:75D5 (`jnb B6,RA2` at 0:75D6), CDAN4/CDAN6 1:993D, CQAB1
   1:9C3F, CVAF1/JCOL 0:6386, MPON 0:7331. FACT: no path reads the bytes after the call or pops
   the slot into a register. INFERENCE: that it returns, because the bit could be changed between
   the two tests.
2. **Call through a RAM word with the return pushed**: CDAN4 1:9982 (`a3,e2,84,34` ldw
   R34,[RE2+84]; `c9,95,99` push 9995; `c8,34` push R34; `f0` ret; 1:9995 … popp; ret), CQAB1
   1:9C84, MPON 0:7376 (`push 7389; push R34; ret`). FACT for the bytes after the call; what the
   RAM word holds is run-time state.
3. **State dispatch through a pushed table entry**: NGIC 0:3AE0 (`29,ae` scall 3C90; `c9,ec,3a`
   push 3AEC; `10,00,cb,43,98,3c` rombank 0; push [R42+3C98]; `f0` ret; 0:3AEC `f0` ret), and the
   same at N9XJ6 0:39E3, N9XL1 0:3AE7. FACT.
4. **SP moved and restored around a RAM test**: NGIC 0:43A9 (0:43AC `c3,64,ee,20` stw R20,[R64+EE];
   0:43B0 `a1,54,00,20` ldw R20,54; … 0:4504 `a3,64,ee,20` ldw R20,[R64+EE]), N9XJ6 0:42B9, N9XL1
   0:43AA. FACT: no path reads the bytes after the call. INFERENCE: the restore runs on every
   path that returns.
5. **MPAL6 "8:C542" is false code** (V3R-19). The table scan from 1:AC5C ran past its table and
   read the cell 1:AD5E = 0xFCC0. The candidate 8:FCC0 decodes 3-byte instructions straight
   through the trampoline list at 8:FCA1-FCF3 (six-byte entries `10,09,ef,lo,hi,f0`: rombank 9;
   call; ret), out of step with it, and ends `ef,60,c8` at 8:FCDF, which is the true instruction
   8:FCDD `10,09,ef,60,c8` rombank 9; call 9:C542 without its prefix. The walk sandboxed 8:C542,
   which is not a routine. The candidate abuts walked code (8:FCBE `f0` ret), so identity.rs's
   adjacency rule would accept it too.

## 6. V2-R oracle rows

V3-R makes no §f.2 assertion (no stimulus, tick gap or observable), so it adds no `oracle.tsv`
rows. The ATAFF and PYAF2 notes and oracle rows written by the V2-R, V4-R and V5-R runs are in
`research/02-processors/8065/v2-groundwork/` (integration, 2026-11-25).

## Plan deltas

| Step | Current text | Proposed change | Evidence |
|---|---|---|---|
| D10, V3-R item 1, V3b tests ("every one of the 51") | 51 banked images | 52: PYAF2 (`PYAF2/roms/2L2AAC_PYAF246.256k.bin`, [0,1,8,9]) is on main since 0bfce5a and gets a key of its own; add it to D12's V3 row and to V3b's "every one gets a key" | V3R-1, -10 |
| D11 "One group, several keys"; V3c | "likely candidates: CDAN4's V6 and V8 builds … CCAQA's A4X2 and VML0"; "the group folder keeps the ledger of its most members" | Under the identity.rs scheme (every walked byte hashed) CDAN4 gives **12** keys (11 pairs and DDX3) and CCAQA 2; every difference is an immediate operand. "Most members" is an 11-way tie at 2. Either (a) keep the scheme: 12 CDAN4 ledgers and 2 CCAQA ledgers (11 + 1 new folders, `MOVED.tsv` rows for 21 CDAN4 ROMs and VML0, BBS4 and A4X2 stay), with a tie rule (the class holding the reference image BBS4 keeps the folder); or (b) for 8065 code hash walked instructions with immediate operand bytes replaced by a marker and put those bytes in the calibration id: 1 key per group (16 for 53 images), the V6/V8 difference becomes calibration (1:7063). (b) changes the identity design for the 8065 only; 8061 keys stay byte-identical. Owner question | V3R-4 to -7 |
| V3b walk (identity.rs on 8065) | seeds: vectors, reset, pushes, tables, inline lengths | Name what the plain walk misses (NGIC9A5: 3,875 of 21,789 listing starts): routines dispatched from ROM record lists by `push <ret>; push Rx; ret` with Rx loaded byte by byte from the record (8:4D21-4D44 over 1:879B/1:87A6), the coroutine 8:306F/318C. Either add that rule or accept the smaller reach and say so in the identity docs; the key stays deterministic either way | V3R-12 |
| V3b sandbox | identity.rs `call_arguments`: a fresh machine, the call's return address on the stack | It must (1) give an inline helper its caller's bank through 0x11 from the PSW the PUSHP saved; (2) pop PC on RETEI as on RET; (3) map word-direct odd registers 0x21/0x23 to the odd register bank, not SP; (4) carry into the sandbox the flag bits the caller sets in the same straight-line block before the call (the device chains set RB1.0 / RCE.4 / RC2.3 / RB6.3 / RB7.3 / RC4.5 and the routines take their interrupt-exit arm when it is clear); or decide such sites by path enumeration as `stackchk.py` does. Without (3)-(4) it leaves 380 records unresolved in this corpus, 169 of them the device chains | V3R-15 to -18, -23 |
| V3b candidate rules (identity.rs "unusual instructions": at most 1 per 50 of an odd word register, a SKIP, a RETEI outside a vector) | the 8061 rule | Off or changed for 8065 code: word-direct odd registers are normal there (Table 6-6), 20 to 1,055 walked per image, up to 22 unusual instructions in one 50-instruction run (CBR2/MPON), SKIP in every banked family (RUTH 21), RETEI 6 to 11 per image outside vectors (`out/unusual.tsv`). It then needs another guard against table-scan overruns: MPAL6's cell 1:AD5E = 0xFCC0 gives a candidate that passes legality, overlap and adjacency and is false code (§5 item 5); a test can pin that 8:FCDD stays `rombank 9; call 9:C542` | V3R-19, -29 |
| V3d `find_hooks` | the 1-D pattern requires `b[4] == 0x3D` | Accept any `jb` there (`b[4] & 0xF8 == 0x38`; `x_signed_bit` already reads `b[4] & 7`): PYAF2 has `3b,a5` (jb B3,RA5) at 8:2889 and 8:28D5. And add the adcb 2-D shape, the scan over every bank, and the data bank rule (0x11 low nibble with expansion on, else 8) | V3R-25, -26, -28 |
| V3b test `jcol_is_as_the_census_says` | "differs in calibration only or in key" | JCOL differs in key (code patches at 0:F5E8, 8:33B8, 8:F80F, 8:FF57-FFFE, 9:97AA, 9:9829, 9:DF5C, 9:E5B9); its walk is 1,161 instructions shorter because the patched 9:9829 jnc lands inside 9:982B (opcode E2 at 9:982D) | V3R-8 |
| V3-R item 2 | fetch `NGIC9_lst.txt` into `emulator/docs/plans/evidence/eec-v/web/dl-dantob/` | Copy the fetched file (blob e1573099…, sha256 832c5820…) and the tree JSON from this run's `web/dl-dantob/` into that folder with the URL in a README line; optionally the SAD 4.0.6 copy | V3R-13 |
| V3.3 / V3e test | "address, bytes, mnemonic per line, normalised whitespace" | Add the format map: 5-digit bank-first addresses; SAD's separate `bank n` line against eec-dis's `rombank n; …`; `vect` words; compare listing instruction lines only (8:2005-200F is data in the listing). 386 of 386 lines already agree | V3R-14 |
| V3.2 wording; V3d test | "NGIC9A5 table hook at `1:2132`" | The hook is the routine 8:4A9C (2-D pattern at 8:4A9D); the lookup it records has base 1:2132, 12 columns, data bank 1 from 0x11, made from 8:5A28. The test drives the lookup at run time (8:5A28 is outside the walk) | V3R-25, -27, -28 |
| eec-v.md §8 risk "Table-hook patterns" (:483) and §5 T3 | UNKNOWN whether the EEC-IV pattern appears | Resolved: one 2-D routine per image, the 8061 shape in CCAQA and P3M, `adcb Rt+1,R0` in place of `jnc +2; incb Rt+1` in the other 50; the 1-D searches unchanged; no ROMBANK on table reads; data bank 0x11 (bank 1) | V3R-25, -26, -28 |
| V3a `a_216k_dump_loads_with_a_map` | loads equal to the padded image | It can also assert the same key: no walked RUTH byte lies in 1:E000-FFFF | V3R-9 |
| GW §h.2 #2 | INFERENCE base case for 0:42E8 | A second source agrees: dantob's listing gives 6 `#args` bytes after all 28 walked 0:42E8 sites and 4 after the 26 0:42E5 sites | V3R-20 |

## Open (ROM-decided, to finish)

- MPAL6 1:AD5E → 8:FCC0: decided (false code from a scan overrun, §5 item 5); what 9:C542 does when
  the real trampoline 8:FCDD calls it was not traced (not needed for the census).
- The paired-PUSHP idiom (§5 item 1) and the RAM test (§5 item 4) "return" only by INFERENCE: a
  bit or SP value the intervening code could change; each needs its intervening writers listed.
  That no path reads the bytes after the call is FACT already.
- The D11 choice for CDAN4 and CCAQA (scheme kept, 12 + 2 ledgers; or immediates masked for 8065
  code) is an owner question (Plan deltas).
- No `oracle.tsv` rows: V3-R makes no §f.2 assertion (§6).
- The listing is now in `web/dl-dantob/` (copied at integration, 2026-11-25).
- Outside the ROM (UNKNOWN): what opcode E2 does on the silicon (JCOL 9:982D); what the RAM words
  [RE2+84] (CDAN4) and [RE0+84] (MPON) hold at run time.
