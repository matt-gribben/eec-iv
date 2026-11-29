# RUTH (ATAFF): static lookup census, method

Image: `research/09-calibrations/ATAFF/roms/RUTH.bin` (8065, banks 0/1/8/9, code in 0, 8 and 9, calibration in bank 1).
Everything here is from a static reading: `eec-dis` listings and Python byte scans. Nothing was run.
Labels: **FACT** (bytes or a code path, with addresses), **INFERENCE** (reason given), **UNKNOWN**.

Output: `census.tsv`, one row per calibration lookup structure (488 rows, 547 distinct call sites). The columns are
`addr` (bank-1 address), `kind`, `dims`, `base` (calibration pointer register + offset), `call_sites`, `inputs`,
`routines` (the containing routine, taken as the nearest call target at or below the site), `tasks` (the background
task(s) that reach it: index@entry in the task table 1:84b2), `batch`, `size_bytes` and `hint`.

## 1. Calibration pointers (FACT)

- 8:F062-8:F079 copies `[8:2060]` = 8 words from 8:2062 into Rf0..Rfe:
  Rf0 = 2060, Rf2 = 2348, Rf4 = 25C8, Rf6 = 36DE, Rf8 = 3EE4, Rfa = 4824, Rfc = 4F56, Rfe = 63F4.
  The lookups read through data bank 1 (R11 = 0x11, restored at 8:278A and 8:7A1A), so `[Rf6+38]` is 1:3716.
- RAM base registers (8:23E6-8:241A): Rd2 = 0280, Rd4 = 0380, Rd6 = 0680, Rd8 = 0880, Rda = 0980, Rdc = 0A80,
  Rde = 1080, Re0 = 1180, Re2 = 1280, Re4 = 1380, Re6 = 1480, Re8 = 1580, Rea = 1680, Rec = 1780.
- Odd word registers address RAM bank 1 (8065 Table 6-6, `research/02-processors/8065/tables.md` §5a): R71 = 0x170,
  R77 = 0x176, R7B = 0x17A, RBD = 0x1BC, RBF = 0x1BE. This is how the inputs 0x170/0x176/0x17A are written.

## 2. The lookup routines (FACT, all in bank 8)

| Entry | What it does | Arguments |
|---|---|---|
| 8:26BA / 26AA / 26B5 / 26B0 | byte function: unsigned / x signed / y signed / both signed (R6E bits 5 and 4) | 4 inline bytes after the call |
| 8:271D / 270D / 2718 / 2713 | word function, same four sign variants | 4 inline bytes |
| 8:26C1, 8:2724 | byte / word function, register entry | R36 = function address, R38 = input; signs from R6E set by the caller |
| 8:2814 / 280F | 2-D byte table, unsigned / signed (R5C bit 7), 8.8 indexes | R3C = table, R38 = columns, R35.R34 = column, R37.R36 = row |
| 8:2802 / 27FD | the same with 4.4 byte indexes (R34, R36 shifted left 4 first, 8:2803-8:280A) | as above |

- The inline arguments are read by 8:276E: it takes the caller's bank from the pushed PSW (`shrb R37,2; ldb R11,R37`,
  8:2778-8:277B), reads two words at the return address and steps the return address by 4. Word 1: bits 13-15 pick
  the base register Rf0+2n, bits 0-12 are the offset (8:2792-8:279E). Word 2 is the RAM address of the input
  (`ldb R38,[R38]` at 8:26BD, `ldw R38,[R38]` at 8:2720). The result is in R3C (byte results have R3D cleared).
- Functions are (x, y) pairs with x falling. The search stops at the first pair whose x is at or below the input
  (8:26C2-8:26D3, 8:2725-8:2736) and interpolates against the pair before it. So the first x is the type maximum and the
  last x is the type minimum. The pair counts in `dims` were walked to that minimum. All 421 inline sites pass this
  check. Five have two equal x values in a row (a step: 1:5CF8, 1:6CDC, 1:6EFC).
- Tables: cell = R3C + row x R38 + col (`ml3b R3a,R38,R37; ad2b R3a,R35` at 8:2815-8:281F), row-major, bilinear
  through 8:2862/8:2866. There is no header, so the row count comes from the y normaliser's largest output
  (8.8: high byte + 1; 4.4: value >> 4, + 1) or from the spacing to the next known structure (shown as `<=N`).
  No two sized structures overlap (tables, functions, and the 10 arrays whose member count is known; 23 arrays
  have no size, because N is not known).
- **Comparison with A9L/GUFB** (`research/05-hardware-io/a9l-tables-and-idle.md` §0.1): A9L's UTabLookUp 0x36EA has the
  same layout (row-major, row 0 = lowest breakpoint, no header, bilinear, 8.8 indexes, column count in a register).
  RUTH adds signed and 4.4 variants. The real difference is the function call: A9L passes registers, while RUTH packs
  a base-register-relative calibration address and the input address inline after the call. NGIC9 (8:46B6,
  `v2-groundwork/NGIC9.tsv` NGIC9-51) switches R11 to the caller's bank the same way.
- Not lookups (checked and left out): 8:27A4/27A8/27AE/27B2 (a filter, `new = old + (target-old) x k`), 8:7A23/7A88/7C08
  (fault-flag helpers with 2 inline bytes: RAM words 0x900-0x9EE), and the stubs 0:8525/87D5/8857/8961/8994/89C7/8A7B
  (copy 3-9 inline bytes through 8:7EC1). Every other callee that is handed a calibration pointer was looked at:
  9:5A28, 9:806D, 9:444C, 9:4FA1, 8:5ED9, 0:B320, 8:B61C, 8:C138, 8:E01B, 8:D380, 0:676A, 0:9890, 0:9CC4, 0:3AA3,
  8:7EA0, 8:ABCC and 8:9E7B. They compare, filter or copy; none interpolates.

## 3. How the call sites were found

1. A byte scan of banks 0, 8 and 9 for `call`/`scall` to the entries above (with `rombank 8` from banks 0 and 9).
   This gave 422 inline-function hits. One is a false hit (8:2B16, input 0x2028 outside RAM), and 86 of the real hits fall
   where a plain linear listing had lost alignment.
2. Listings of 2000-FEFF in banks 0, 8 and 9 that know the inline arguments (`fulldis.py`). They skip 4 bytes after a
   function call, 2 after 8:7A23/7A88/7C08 and the stub's count byte after the 0:85xx-8Axx copy stubs. These listings found
   exactly the same 421 function sites. They resync at five places (0:234C, 0:24BB, 0:B050, 8:E0BE, 8:F06A), where the
   lost bytes are not call sites.
3. Every pointer built from a calibration base (`ad3w Rx,Rfn,imm`, `ad3w Rx,Ry,Rfn`, `ad3w Rx,Rfn,[Ry]`; 253 of them)
   was joined to the next table, register-entry or wrapper call, or to a forward branch that lands on one.
   Wrappers: 8:634B/634F (11 columns, [Rd2+A] x [Rd2+C]), 8:6368/636C/6374/638D (6 columns, [Rd2+34|35] x [Rd2+32|33]),
   8:5792, 8:5A79 (its second table in R2E), 8:575B/575C (RBD x RBF), 8:5DD1 (second table in R2E, columns from R2A),
   8:63A7/63B1 (table in R46; those rows give the inner call 8:63C6 as the site), 8:AF6B (three byte functions in R36/R40/R42).
4. The indexed sets were written up by hand (kind `function array` / `table array`):
   - the gear-indexed sets at 0:A131, 0:A456-A48D, 0:AAF4-ABBB and 0:B163;
   - the indirect sets through bank-1 offset words at 1:7C54 (Rfc), 1:7C5E, 1:7C6C and 1:7C7A (Rfe);
   - the 8:A6xx-A9xx sets, with the flag-selected block 8:A82E-8:A8B1 as two runs at stride 0x12 (1:5F44-5F68 and
     1:6182-61EE; two calls, 8:A88E and 8:A8B1);
   - 8:9D9E and 8:9E25 (R36 = Rfc + 0x20 x (R26-2) + 6D0 / 118C);
   - the 8:AEE4-AF2B sets that feed 8:AF6B.

## 4. Inputs (labels by writer, not by axis)

| Address | Writer | Reading |
|---|---|---|
| 0x176 (R77) | 8:4C88, after a period division whose constant is chosen by `[Rf6+38]` (8:4C38) | INFERENCE: RPM x 4, as in A9L, and its breakpoints (2880 = 720 rpm) fit |
| 0x1314 ([Re4+94]) | 8:2EC9: 0x170 / `[Rf4+A3C]` | INFERENCE: load (32768 = 1.0, as in A9L) |
| 0x170 (R71) | 8:2EB7: from R99 x `[Rf6+38]` and RPM | INFERENCE: air per intake event |
| 0x17A (R7B) | 8:4868: R79 - R7D clamped at 0. 0x17B is its high byte | INFERENCE: relative throttle |
| 0x102D ([Rde+AD]) | not traced | the input (R38) of many functions in the gear-indexed block; the index of those arrays is [Re2+4B] |
| Rc5, Rc6, 0x2DF | not traced | INFERENCE (axes only): signed-byte temperatures, °C-like breakpoints (-10 to 120) |
| [Rd2+A], [Rd2+C], [Rd2+32], [Rd2+34], [Rd2+35] | 8:6121-8:6154 (RPM and load normalisers 1:45AC, 1:4588, 1:45A0, 1:45C8, 1:480A) | FACT |

Inputs below 0x60 are scratch registers set by the caller. They are listed as found.

## 5. Batches (INFERENCE: from the calling task, not from table contents)

Background tasks: 8:24E0 runs the 102-entry task table at 1:84B2 (`ad2w R34,84b2` at 8:24F1, then `push [R34]` at 8:24F8). Every lookup site was assigned
to the first task whose static call tree reaches its routine. All but one row (1:3896, input 0x374) were reached.

| Batch | Rows / sites | Tasks | Reason |
|---|---|---|---|
| spark-and-ignition | 118 / 159 | 58 (9:30BC), 59 (0:8D2C), 60 (0:8C9F), 61 (8:5F00), 64 (8:E0DC), 66 (8:2976), 71 (8:E4FD), 73 (8:E78A), 92 (0:AC6D), 97 (9:3163) | Task 61 writes the shared RPM/load normalisers and sums signed table adders into R24 (stored [Rd2+16] at 8:611C). Its 11x9 tables 1:426A/1:42CD fall with load and rise with RPM (base spark shape). 59/60/64 use the same normalisers in the Rf8 block. 71 and 73 call the same 11-column wrapper 8:634B with the spark normalisers (1:4D8A, 1:4EA8) and fn 1:45AC. 58/97 share the ECT function 1:422E (Rf8 block) and RPM x load tables: the weakest members |
| fuel-and-transient | 183 / 208 | 6, 14, 27, 28, 31, 34, 36, 37, 38, 43, 44, 45, 46, 51, 67, 77, 98 | Task 14 holds the load calculation (8:2E9F-8:2EC9) and the TP-relative x RPM air tables 1:249A/1:41CA. 67 and 77 use 0x170 (air per event); task 44 holds the temperature blends at 9:6767-9:6850 |
| transmission-idle-and-other | 187 / 201 | 81 (8:914E, 134 call sites), 50, 69, 70, 82, 83, 87 and the small tasks | Task 81 is the gear-indexed block ([Re2+4B], [Rde+AD]; per-gear TP→value functions through 8:AF6B; offset tables 1:7C54-1:7C88). INFERENCE: transmission-type code (whether it is enabled or a gearbox is fitted is not checked: the task head 8:914E-8:919F calls its 21 routines without a calibration test). The Rfa block (tasks 50, 69, 70) may be idle air, unchecked |

Eight rows are called from tasks in more than one batch (said in `hint`). The batch names are a work split for the
next trace stage. Confirm them in the listing.

## 6. Scalars (summary)

1896 distinct `[Rfn+offset]` operand addresses are read in the code banks. No instruction writes through a calibration
base. None of these addresses falls inside a lookup structure. Count per block: Rf0 21, Rf2 53, Rf4 324, Rf6 222,
Rf8 46, Rfa 223, Rfc 384, Rfe 623 (`scalars.json` maps each address to its readers).
Notable: 1:3716 `[Rf6+38]` = **6** (FACT, byte). It is read at 8:4C38 to pick the RPM-division constant (compares
with 4, 6 and 8) and at 8:2EA3 in the air-per-event calculation, among 14 readers. 1:52F3 `[Rfc+39D]` = 6 and 1:5289
`[Rfc+333]` = 4 feed [Rd6+7D] at 8:4BC0-8:4BDA.

**Owner's hypothesis (Mondeo 2.5 V6).** The cylinder-count calibration is 6 (FACT, 1:3716, used as a cylinder count by
8:4C38, which picks the 6-cylinder constant among 4/6/8). That supports the V6 and argues against the 4-cylinder
Zetec 1.8/2.0 and the 1.8 TD (INFERENCE: the Duratec 2.5 V6 is the only 6-cylinder Mondeo Mk2 engine). This stage
checked only 1:3716 and its readers, plus 1:52F3/1:5289. It did not search for counter-evidence (injector and coil
channel counts, firing order). The strategy contains gear-indexed code (section 5). Whether that code is active,
and whether the car has an automatic gearbox, is not shown.

## 7. What is likely missed

- **Pointers built elsewhere or held in RAM.** The index registers of most arrays (R24, R26, R2C) are not traced.
  8:AEC7 (`Rfc+1DC`, a compare array) and 9:5ED8/9:62C8 (`Rfc+R24`) feed no lookup routine. They are not rows.
- **Indirect control flow.** The push-return dispatch (8:24F8, and `push a499/943f` at 8:2503), jump tables, and
  interrupt-level code are not followed. 1:3896 is the one lookup reached by no task.
- **Unknown sign flags.** The R6E sign flags before register-entry calls were read only at 8:AF6B and 8:A88B/8:A8AE
  (bit 4: y signed). The other register-entry rows do not give them.
- **Unchecked dimensions.** Row counts marked `<=N` (1:2102, 1:2132, 1:3277, 1:408C, 1:40DC) come from spacing only.
  1:3108, 1:30D8 and 1:4CCE have a y normaliser that is flat 0 in this calibration, so only row 0 is reachable.
- **Function arrays.** Only the first member's address is given, with the stride. N is known only where an index
  clamp or offset list shows it.
- **Calibration data used without a lookup routine.** Filter coefficients (8:27A4/27AE callers), small per-gear
  arrays (8:B61C, 9:806D) and bit tables are scalars here, not rows.
- **Reconciliation.** Of the 113 byte-scan hits on table and register-entry routines, 96 are census call sites. The
  other 17 are explained: the three RAM tables below, 8:2F1A, and the calls inside the wrappers (8:5765, 8:57A4,
  8:5A82, 8:5DD8, 8:5DEB, 8:635E, 8:6363, 8:6383, 8:6388, 8:6399, 8:AF72, 8:AF88, 8:AF9E). No `sjmp`/`jump` enters a
  lookup entry.
- **Excluded RAM tables.** 0:9C52, 0:9E62 and 0:9E77 interpolate RAM scratch tables (R3C = 0x2A/0x44/0x40, 2 columns).
  8:2F1A reads 1:249A/1:41CA with the row fixed at 9 (said in the hint).

## 8. Files (scratch, not in the repo)

`py/rom.py`, `py/scan.py` (byte scan), `py/fns.py`, `py/smart.py`, `py/fulldis.py` (inline-aware listing),
`py/ptrs.py`, `py/tables.py`, `py/cg.py` (task call graph), `py/build.py`, `py/cover.py`, `py/write.py`;
`dis/smart{0,8,9}.txt` (listings, cut at FEFF); `fns_v.json`, `tabs.json`, `rows2.json`, `scalars.json`, `cg.json`.
