# V4-R across the banked families: channels, ignition (D18), HLOS values, DUCE, the external converter, PATS pointers (cross-family note)

Families: ATAFF (RUTH) and PYAF2 have their own notes ([ATAFF.md](../../../02-processors/8065/v2-groundwork/ATAFF-v4r.md), [PYAF2.md](../../../02-processors/8065/v2-groundwork/PYAF2-v4r.md)); this note
covers every banked family the same way at survey depth. Reference images as in `tools/rom.py` (tool and output paths here are under `emulator/docs/plans/evidence/eec-v/research/v4r/`): CBR2 and MPON
(RZASA/RZAU1), 12AF_NGIC9A5 and 22VA_NGICA2Z (NGIC9/NGICA), DNL0 (CVAF1), JCOL, Roger_Stock (MPAL6), WADE N9XJ6D7
(N9XJ6), WANA N9XL1N6 (N9XL1), BBS4, FTE1 and RCX5 (CDAN4), JJE1 (CDAN6), XDT2 (CQAB1), A4X2 and VML0 (CCAQA).
Static only. The scans are mechanical and run on **linear** `eec-dis` sweeps of every code bank (`lin/`, made by
`tools/mklin.py`), so a hit can sit inside data; every row below that rests on a hit was read in context at the
cited site unless its label says "sweep". Scripts: `tools/hso.py` (every write to 0x0D), `tools/xf.py` (firing
tables, the HLOS block, HLOS count writes, DCO tables, HSI-mask writes, coil-primary code words), `tools/c00.py`
(stores into the 0x0C00 window). Raw output: `out/hso_scan.txt`, `out/xf_scan.txt`. Claim table: [XF.tsv](./rom-evidence-v4r.tsv)
(`XF-v4-n`, `verified` = `follow-up`). The eight GW families' injector and spark channels are already traced in
GW §c; this note cites those rows and does not retrace them.

## 1. Cylinders, firing order and injectors (V4-R items 1, 9)

| Family (image) | Firing table (FACT, bank 1 bytes) | Cylinders | Injectors | Source |
|---|---|---|---|---|
| ATAFF (RUTH) | 1:2BB0 = 01 04 02 05 03 06 | 6 | HSO0-5, n = cyl - 1 | ATAFF-v4-22 |
| PYAF2 | 1:2521 = 01 04 02 05 03 06 | 6 | HSO0-5, n = cyl - 1 | PYAF2-v4-15 |
| RZASA (CBR2, MPON) | 1:2917 = 01 03 07 02 06 05 04 08 (both) | 8 | HSO0-7, 0xA0+n / 0x20+n | GW §c, RZASA-36 |
| CVAF1 (DNL0), JCOL | 1:2A53 = 01 03 07 02 06 05 04 08 (both) | 8 | register-built 0x20+n (`0:4CE9 ad3b Rd,R5a,20`, close `0:4D17 ldb Rd,R5a`) | XF-v4-1 |
| MPAL6 | 1:2921 = 01 03 07 02 06 05 04 08 | 8 | `0:475D ad3b Rd,R66,20`, close `0:478C ldb Rd,R66` | XF-v4-1 |
| CDAN4 (BBS4, FTE1), CDAN6 (JJE1) | 1:2E65 = 01 03 07 02 06 05 04 08 | 8 | HSO0-7 | GW §c, CDAN4-42 to -53 |
| CQAB1 (XDT2) | 1:2FF5 = 01 03 07 02 06 05 04 08 | 8 | HSO0-7 | GW §c |
| CCAQA | A4X2 1:2DAF = 01 04 02 05 03 06; VML0 1:2DAF = 01 03 07 02 06 05 04 08 | 6 / 8 | HSO0-5 / 0-7 | GW §c, rom-evidence §2 |
| NGIC9, NGICA2Z, N9XJ6, N9XL1 | **no** firing table in any of these encodings (1-based or 0-based, byte or word, x1 or x2; Ford V6/V8/I6/I4 orders) | open | HSO0-5, 0x20-0x25 / 0x00-0x05 (GW §c); N9XJ6 writes Rbd, Rbd+2, Rbd+4 to 0x0D (`8:2D28`, `8:2D36`, `8:2D45`; INFERENCE: the injector writes, by their slot pattern) | XF-v4-2 |

The CDAN4, CDAN6 and CQAB1 rows confirm rom-evidence §1 (cylinder count compiled in): the same table address in
all three 112 KB code bases. NGIC/N9X's cylinder order is ROM-decided and still open (lead: the Rbd selector at
N9XJ6 8:2D20-8:2D6E and NGIC9.md's injector slots 2-13).

## 2. Spark outputs and D18 (V4-R item 2)

What every family commands on the non-injector HSO channels (FACT, `out/hso_scan.txt`; T = interrupt bit):

| Family | HSO8 (0x28 / 0x08) | HSO9 (0x29 / 0x09) | Other | 0x0C00-window device stores beyond the GW set |
|---|---|---|---|---|
| ATAFF | the SAW pulse, slots 0x11/0x13 (`0:319F`) | routine shut by 1:3F04 = 00 | HSO6 0x26/0x06 in the tick (`0:22A0`, `0:22B1`): a burst of 5 pulses, one per 10 calls of a counter that stops at 50 ([Rec+9E], `0:2273-0:2294`); meaning open | none |
| PYAF2 | not used | the spark pulse (`0:3742`/`0:3777`) | pin A (0x2A/0x0A): PATS TX; spark only if [Rfa+690] = 0x0A | none |
| RZASA | boot placeholder only (GW) | the ignition-type pulse (`0:301C`/`0:304D`; RZASA-38, -39) | pin A trains (`0:2203`, `0:2462`, `0:3021`) | none |
| CVAF1, JCOL | burst at `0:23E0`/`0:23F1` (the same shape as RUTH's HSO6 burst); a pulse at `0:390D`/`0:392D` | per-event pulse `0:2BC6`/`0:2BF7` (pin A if R4e = 0x0A, as PYAF2); `0:2FBD`/`0:2FE4`, T at `0:2F50` | | 0x0C50-0x0C55 (`0:38A7-0:38DD`), only when [Rfa+6D] = 0x0A; DNL0 1:5AD3 = 08 |
| MPAL6 | burst at `0:2355`/`0:2366` (the same shape: count / 10 at `0:2345`) | `0:2DB2`/`0:2DE2` (pin A alternative `0:2DB7`/`0:2DE7`) | | **0x0C40-0x0C45 (`0:215D-0:2180`, only when Rc6 bit 0 is set at `0:214B`; with it clear 02 goes to 0x0C84/0x0C85) and 24-bit values loaded from 0x10B8/0x10C8 into 0x0C48, 4C, 58, 5C, 68, 6C, 78, 7C (`0:29A6-0:29D2`, R48 = 0x0C00 as read here; caller not re-traced); 0x0C60/61/64/65** |
| NGIC9, NGICA2Z | auto pair `8:38EC`/`8:38F7` | from the HSI0 edge `8:3670`/`8:369F` (GW: spark, INFERENCE) | HSO6 `8:2A34`/`8:2A76`, `8:C200`/`8:C20E`; HSOC, HSOF (GW) | none |
| N9XJ6, N9XL1 | `8:3468`/`8:3473` (N9XL1 `8:372F`/`8:373A`) | `8:31F6`/`8:3225` (N9XL1 `8:34B3`/`8:34E2`) | HSO6 (`8:B482`/`8:B490`; N9XL1 `8:BD40`/`8:BD4E`), N9XJ6 HSOC `8:B204`/`8:B215` | none |
| CDAN4, CDAN6 | the spark pulse, its width SAW-coded (FTE1 `1:739D` set, `1:731E`/`1:737B`/`1:73BE` clear; §7) | p9 routine `1:845F`/`1:8485`, T `1:83EF` (CCA1, LLX4 only, GW) | | none |
| CQAB1 | `1:73EB` set, `1:736C`/`1:73C9`/`1:740C` clear | `1:84AD`/`1:84D3`, never driven (GW, CQAB1-26) | | none |
| CCAQA | `1:6420` set, four clears | `1:7235`/`1:725B`, T `1:71DB` | pins B (0x2B, `8:2233`) and F (0x2F, `8:2240`) | none |

**D18, from the ROM, as far as this pass goes.** No family writes a per-cylinder index into an HSO spark
command: every spark-type command is an immediate 0x28/0x08, 0x29/0x09 (0x89) or pin A 0x2A/0x0A (INFERENCE:
a sweep of 0x0D writes, and the PYAF2 HLOS miss shows what a sweep can miss). Two things are **not** settled
for most families and keep D18 open there: (1) whether HSI0 counts cylinder events or crank teeth, traced only
for RUTH (wrap 6, research/02-processors/8065/v2-groundwork/ATAFF-v5r.md §2.3) and PYAF2 (wrap 6, PYAF2-v4-18), not for CDAN4's 36-1 question; (2) what
the driver bytes 0x0C8B/0x0C8D, which every family stores (`tools/c00.py`), select, and MPAL6's 0x0C40 device.
So for RUTH and PYAF2 the ROM answer is **one spark pulse per cylinder event to a stage outside the 8065**; for
the others it is "no per-coil HSO command found", with (1) and (2) open. Whether a one-pulse stage is an
external module (EDIS) or a driver on the board is a host fact (UNKNOWN):

| Family | ROM-level answer | Host-level reading (INFERENCE) |
|---|---|---|
| ATAFF | one pulse, SAW-coded (ATAFF-v4-23; research/02-processors/8065/v2-groundwork/ATAFF-v5r.md §2.2) | external EDIS-6 (strong: SAW code, multi-spark code 0x0800) |
| PYAF2 | one pulse on HSO9; HSI0 counts cylinder events (wrap 6) | stage outside the 8065; coil-primary codes P0350-P0356 have set sites, so it reports per-coil faults |
| RZASA | one pulse on HSO9 | the same as PYAF2 (P0351-P0358 in 1:8D68) |
| CVAF1, JCOL | one pulse per event on HSO9; a second pulse output on HSO8; the 0x0C50 device only in the 0x0A mode the calibration does not select | as PYAF2 (P0351-P0358 at 1:8E76) |
| MPAL6 | **open**: a 24-bit-word device at 0x0C40-0x0C7F is programmed with per-slot times; that is the shape a per-coil timing unit would have | lead: what 0x10B8/0x10C8 hold (`0:29AD`, `0:29B1`) and who reads 0x0C4x back |
| CDAN4, CDAN6, CQAB1 | one pulse on HSO8, its width SAW-coded (the encoder of §7 at 1:7280 in FTE1, BBS4, RCX5 and JJE1, 1:72CE in XDT2; byte match, reach traced in FTE1 only, XF-v4-19); HSI mask 0xC1 (GW §d). HSI0 event or tooth counting still open (1) | the connector (rom-evidence §3) puts coils on 26/52/78/104: a driver on the board steered from the one pulse (INFERENCE). The SAW code is EDIS's input format, so the stage that decodes it is EDIS-type, on the board or outside it (INFERENCE) |
| CCAQA | one pulse on HSO8 (HSO9 pulse with T as well, GW); the same SAW encoder bytes at 1:6306 (A4X2; reach not traced) | open |
| NGIC9/NGICA, N9X | one pulse on HSO9 from the HSI0 edge, plus HSO8 and HSO6 pairs whose roles are open | open (lead: NGIC9.md:113 for HSO9; HSO6 sites above) |

For the emulator (V4c): RUTH and PYAF2 need no `EcmCoil{ckp_teeth, ckp_gap_btdc, coil_pairs}`; they are
one-pulse plants with a cylinder-rate HSI0 input and a host-side stage with a logged default. For every other
family V4c still needs (1) and (2) above before it can drop `EcmCoil`.

## 3. HLOS values and the HLOS count (V4-R item 3)

Register roles (0x0F61 count, 0x0F62 first key, 0x0F64 ISC period, 0x0F66 ISC width, 0x0F68 injector width,
0x0F6A control, 0x0F6C default output, 0x0F6E second key) are from `research/09-calibrations/hw-requirements/strategies.md:40`
(offsets 0x61-0x6E, listed there in the 0x0900 window). Every family except NGIC/N9X has RUTH's HLOS block: keys 0xED/0xCB before each word, R36 = a bank-8 table,
R38 = 0x0F64, count 4, `rombank 8; ldw R34,[R36++]`, and the low byte of the fourth word to 0x0F6C (FACT: block
read at each cited site). NGIC/N9X write the same four registers from calibration words instead.

| Family (image) | Block, table | 0x0F64 ISC period | 0x0F66 ISC width | 0x0F68 INJ PW | 0x0F6C | HLOS count (cal, written to 0x0F61) |
|---|---|---|---|---|---|---|
| ATAFF (RUTH) | 8:E08B, 8:E0B6 | 0x0021 | 0x0000 | 0x0A28 | 0x00 | [Rfe+10] = 1:6404 = 0x29AB |
| PYAF2 | 8:DA18, 8:DA44 | 0x0153 | 0x00AA | 0x0000 | 0x00 | [Rfe+12] = 1:86DA = 0x378E |
| RZASA (CBR2, MPON) | 8:F6C4, 8:F6F0 | 0x0A69 | 0x0681 | 0x0000 | 0x00 | [Rfe+2]: CBR2 1:75CA = 0x61A8, MPON 1:75D0 = 0x29AB |
| CVAF1 (DNL0), JCOL | 8:F77A, 8:F7A6 | 0x0026 | 0x0015 | 0x0000 | 0x00 | [Rfe+2] = 1:7610 = 0x309D |
| MPAL6 | 8:F54E, 8:F57A | 0x0000 | 0x0000 | 0x0000 | 0x00 | [Rfe+2E] = 1:7ECA = 0x378E |
| CDAN4 BBS4 | 8:FB7D, 8:FBA8 | 0x0021 | 0x0012 | 0x07D0 | 0x00 | [Rfe+2] = 1:56E0 = 0x29AB |
| CDAN4 FTE1 | same | 0x0021 | 0x0021 | 0x0BB8 | 0x00 | 0x29AB |
| CDAN4 RCX5 | same | 0x0021 | 0x0012 | 0x0E10 | 0x00 | 0x29AB |
| CDAN6 JJE1 | 8:FB79, 8:FBA4 | 0x07CF | 0x04E1 | 0x0F3C | 0x00 | 0x29AB |
| CQAB1 XDT2 | 8:FB43, 8:FB6E | 0x033F | 0x01A0 | 0x0325 | 0x00 | [Rfe+2] = 1:5752 = 0x29AB |
| CCAQA A4X2 | 8:E995, 8:E9C0 | 0x07CF | 0x044C | 0x0D48 | 0x00 | [Rfe+2] = 1:4AB6 = 0x29AB |
| CCAQA VML0 | same | 0x07CF | 0x04E1 | 0x0BB8 | 0x00 | 1:4AB6 = 0x29B5 |
| NGIC9, NGICA2Z, N9XJ6, N9XL1 | 8:47E3 (NGIC9A5), from cal | [Rf0+24] = 1:2084 = 0x0494 | [Rf0+26] = 0x0000 | [Rf0+28] = 0x0000 | [Rf0+22] = 0x00 | immediate 0xFF00 (`8:29B1`) |

The tables sit in bank 8 (code), not in the calibration bank, and differ between CDAN4 members (BBS4, FTE1,
RCX5), so they are per-image data even in the 112 KB family (FACT). The count is 32.0 ms at 18 MHz for 0x29AB and
at 24 MHz for 0x378E (3 and 2.25 µs per DUCE count; INFERENCE: DUCE clock = crystal / 54); CBR2's 0x61A8 and
DNL0's 0x309D do not fit 32 ms at either, so the "same 32 ms" reading is not a crystal proof (INFERENCE, weak).
Reach of each block was not walked per image here (RUTH: tick and task; PYAF2: boot call `8:21F4`).

## 4. DUCE PWM channels (V4-R item 1)

DCO period tables found by the `ldw Rx,0f40` + table pattern (period = word - 1, floored at 0; the loop bounds
were read for RUTH and PYAF2 only): RUTH 8:E048, PYAF2 8:D9C8 (DCO1 skipped), CBR2/MPON 8:F674 = 08AE 0E77 1387
270F 1387 115B 0E76 ADA7, XDT2 8:FAFE = 0682 0AD9 0D04 1046 0000 0AD9 0AD9 0AD9, RCX5 8:FB38, A4X2 8:E950 = 03E5
0D06 0D04 1387 0000 0000 0D04 8235. NGIC programs DCOs through `8:47BF` (`stw R28,[R2a+f40]`, period and width
by index; `8:4837` sets DCO0-5 to period 10, width 0). The other images use another shape (open). What each
DCO drives is traced only for RUTH (DCO2 purge, DCO3 task 82) and PYAF2 (DCO1 variable frequency).

## 5. The external converter in the 256 KB families (feeds the V2f plan delta)

RUTH's two-path A/D routine (8065 converter, then the expander converter, start `0x40|ch`, busy
`(A & 0xE0) == 0x40`, done `0xC0|ch`, data LSI C:B) reads its column from [1:2062] >> 1. 1:2062 = 02 in RUTH, PYAF2,
CBR2, MPON, DNL0, JCOL and MPAL6 (column 1; FACT bytes). NGIC9A5, NGICA2Z, N9XJ6 and N9XL1 hold 05 there, and
whether they have this routine at all is not checked. RZASA reads its flow input through the expander's
0x15/0x17/0x19 registers on the HSI0 path (RZASA-h6-13), the same converter. That the other images use RUTH's
routine shape is INFERENCE from PYAF2 and RUTH only; CDAN4, CDAN6 and CQAB1 hard-code the column. So the external
converter is a property of the RZASA-derived 256 KB families at least, not of RUTH alone (XF-v4-3).

## 6. §h.2 #6 (p31 stimulus size, RZASA): progress

Traced further in CBR2 (FACT sites, MPON differs only where noted in RZASA-h6-13):
- The flow transfer output is kept in [Re6+FA] (`0:4E9A`), multiplied by 0x4444 (MPON 0x8888) (`0:4E9E`), the high
  word by [Rce+38] (`0:4EA2`); half of the first product, rounded, is stored at 0x17C8 (`0:4EAD`) and the doubled
  high word of the second is the flow sample [Re6+F0] (`0:4EB8`).
- The period term is the sum of the last two event periods: R4c = R8f - [Re6+F8], kept in [Re6+FC], added to the
  previous one and saturated at 0xFFFF into 0xF016 (`0:4EF2-0:4F0B`).
- The flow term is the sum of the last two flow samples ([Re6+F4] + [Re6+F0], `0:4F10-0:4F22`); that sum divided by
  [Rce+32] goes to [Re6+6] (`0:4F2A-0:4F33`), and the sum times the period sum (32-bit, `0:4F37-0:4F4F`) is then
  scaled by [Re0+14] (`0:4F55-0:4F5E`).
- Left: the steps from `0:4F5E` to the store `0:52CD`, the run-time values of Ra1, [0x136E], [0x028C], [0x0286],
  and the triggers of R8c bit 3, 0x064F bit 3 and R9a bit 0 (RZASA-h6-16). So the minimum flow-input step that
  gives a 0x7E rise of word 0x01A6 is not yet a number.

## 7. Engine image spark path (V4-R item 8): FTE1, traced (review fix, 2026-11-25)

RUTH's path is traced in `research/02-processors/8065/v2-groundwork/ATAFF-v5r.md` §2.2 (commanded advance word 0x121E, HSO8 SAW, 1:3EF1/1:3EF2 clamps).
The first pass of this note gave only the HSO8 sites for FTE1. The review fix traced the rest from the bytes
(walk: the v3r walk model run on FTE1, 30,154 instructions; listings from the sohc-roms `eec-dis`, read-only).
The NGIC9A5 fallback was not needed.

**Image: FTE1** (CDAN4, F7SF Thunderbird/Cougar 4.6 V8). It is non-PATS by its own bytes: the three PATS switch
immediates 1:8596, 1:7B2B and 8:23AB are `99,00,00` (`cmpb R0,#00`), where BBS4 has `99,01,00` (pats.md §3.1). LJC1
differs from FTE1 in 10 bytes only (1:2004, 1:2005, 1:200A, 8:200A, 1:42E4, 1:42EE, 1:42F8, 1:FF0B, 1:FF0C,
1:FF18), none in the code or calibration below, so LJC1 has the same path (FACT, byte compare; XF-v4-14).

**Addresses.** Base registers from 8:2403-8:2437 (Rd4 = 0x0280, Rd8 = 0x0480, Re2 = 0x1080, Re6 = 0x1280,
Re8 = 0x1380), calibration bases from the 8:2060 table (Rf8 = 0x3924, CDAN4-09; the same bytes in FTE1).
Short-index displacements are signed, so [Re8+FE] = 0x137E and [Rd4+8A] = 0x020A. Word operations on an odd
direct register are read as bank-1 RAM 0x100 + (n - 1) (Hx-W, GW README §f.1), so word R7D is 0x017C, word R83
0x0182 and word R8D 0x018C. FTE1 confirms that reading: the rpm normaliser's inline argument names 0x0182 while
the code reads the same rpm as word R83, and byte R83 is a flag byte (1:8A82 `jnb B1,R83`, 8:A243 `orb R83,1`)
(XF-v4-15). V4b's engine image therefore needs Hx-W.

| Step | What the ROM does (FACT unless labelled) | Sites |
|---|---|---|
| Inputs | Column: rpm word R83 (0x0182) through the word normaliser 1:3FB0 (pairs 0x07D0→0, 0x1F40→6, 0x2EE0→8, 0x4E20→10, high byte = column), stored at 0x1380 ([Re8]). Row: load word 0x135A ([Re8+DA]; written at 1:CCA3 as [Re2+2C] << 15 / 0x1972) through 1:3F8C (0x0CCD→0, 0x7333→8), stored at 0x137E ([Re8+FE]). The helpers take 4 inline bytes: a table offset with its base register in the top 3 bits of byte 1, then the input address | 1:CD99 `call 8:25FD` + `8C 86 82 01`; 1:CDB2 + `68 86 5A 13`; helper 8:264E-8:2683 |
| Base table | **1:3B6D** = Rf8 + 0x249, 11 columns (R38 = 0x0B), 9 rows (the row normaliser tops out at 8.0), signed bytes. Units 0.5 degree (INFERENCE from the scale step and the SAW decode below). Row 0 is light load (all 80 = 40 degrees), row 8 full load (-10 ... 22) | 1:CCC1 `ad3w R3C,RF8,0249` |
| Lookup | 1:CCC6 `scall D02B` → wrapper 1:D02B (`pushp; stc`; X = [Re8], Y = [Re8+FE]) → 1:D041 `rombank 8; call 26EF` → 8:26EF (`orb R99,80`, signed; `skip` over the PUSHP at 8:26F4) → the adcb pattern at **8:26F5**. Key-census §3 counts the 45 walked calls to 8:26F4; the same body also has the entries 8:26DD (signed, byte inputs, 7 walked calls), 8:26E2 (byte inputs, 7) and 8:26EF (signed, 3), and the spark terms use all of them | 8:26DD-8:2741 |
| Data bank | The body's table reads are unprefixed (8:2702 `ldb R35,[R3C++]`), so they use the data bank: 0x11's low nibble, 1 (8:20BB `ldb R11,11`; key-census §3.3, INFERENCE strong outside the DI windows) | |
| Term 0x139A | [Re8+1A] = table × 64 (1:CCCB `shlw R24,6`) plus four more lookups (1:3C2A, 1:3C0C, 1:3BD0, 1:3BEE = Rf8 + 0x306, 0x2E8, 0x2AC, 0x2CA, most of them scaled by a normaliser), normaliser-only terms and the RAM adders 0x12F4, 0x12F6, 0x12F8 ([Re6+74..78]); scaled once more when [Rea+DB] = 0xFF (1:CD77-1:CD8D) | 1:CC8D-1:CD90 |
| Min-select | [Re8+16] (0x1396) = min of [Re8+1A], [Re8+2C] (0x13AC, written at 1:D3F9) and [Re8+18] (0x1398, tables 1:39AC, 1:3A0F, 1:3B11, 1:3A72 at 1:CBB5-1:CC88); + [Re8+2A] (0x13AA, table 1:4060); capped at [Re8+22] (0x13A2, tables 1:3FF6 and 1:4020) → [Re8+1E] (0x139E). The code of the term that gave the minimum goes to [Re8+4F] (**2 = the 1:3B6D term**, 1 = [Re8+18], else the code 1:D2E0 returns, for [Re8+2C]) and, plus 10, to [Re8+50] (7 or 6 when the cap acts). When [Re8+4E] is non-zero, [Re8+20] (0x13A0, 1:D0C7-1:D11F) replaces [Re8+1E] with code 9 or 8. Then 1:CB2E-1:CB3C takes min([Re8+1E] + [Re8+28], [Re8+16]): with the code of [Re8+50] (or 9/8) when the adders [Re8+2A] + [Re8+28] retard, with [Re8+4F]'s code otherwise | 1:CDEE-1:CE30; 1:CB19-1:CB3C |
| Scale | R36 = (term + [Re8+28]) × [Rf8+16] / 0x10000 + [Rf8+0A], rounded; 1:393A = 0x0800 and 1:392E = 0x0000, so R36 = table byte × 2 in **0.25 degree** units | 1:CB40 `sml2w R34,[RF8+16]` |
| Overrides | Rbe bit 4: R36 = [Rd8+DA] (0x045A), code 0x0A. R9b bit 2: R36 = 0x28 (10 degrees), code 0. The code is stored at [Re8+4D] (**0x13CD**) | 1:CB4D-1:CB60, 1:CB80 |
| Clamp 1 | -0x28 to 0xB4 quarter degrees (-10 to +45 degrees), code immediates, not calibration | 1:CB62 `bd,d8,38`, 1:CB6F `ad,b4,38` |
| Advance word | word R7D (0x017C) = R36 at 1:CB7A. Then 8:4669 (7 inline bytes `28 00 4E 10 FF FF 11` at 1:CB8F) and 1:CB96 stores R28 back to R7D. 8:4669 exits at 8:4759 unless [Ree+14] < [Rf6+29] and [Re2+C1] (0x1041) = 2, and otherwise can write a held value through the inline address 0x0028 (R28): a tester override (INFERENCE, the gate's writer not traced) | 1:CB7A `c0,7d,36`; 8:4669-8:4766 |
| Event adders | On each HSI0 event (1:6E12 and 1:7043 call 1:7160): R4C = R7D plus, unless [Re2+D7] (0x1057) bit 4 is set, signed byte [Re8+F9] (0x1379) and, when [Re8+F8] is negative or [Re8+4D] = 2, signed byte [Re8+F8] (0x1378; it steps down by [Re8+F7] per event to no less than [Re6+7F] = 0x12FF, 1:7187-1:71A1, and 0x12FF is the sum of the signed tables 1:3E7A and 1:3E56 made at 8:FCAA-8:FCDC); saturated to 0x7FFF / 0x8000 | 1:71E0-1:7211 |
| Clamp 2 | Skipped when [Re2+D7] bit 4 is set. ≤ [Rd8+68] (0x04E8) when byte R8D bit 1 is set or [Ree+B4] (0x1634) > 0; ≤ [Re8+32] (0x13B2; writers 1:84DB, 1:851B, 1:8581) | 1:7215-1:7231 |
| **Commanded word** | **[Re8+0A] = 0x138A**, 0.25 degree, signed; the previous value moves to [Re8+0C]. This is the word the SAW encoder reads, so P1 (fired = commanded) compares against it | 1:7235-1:723D |
| SAW encode | width µs = 1540 - 6.40 × q (q in quarter degrees), i.e. 1540 - 25.6 µs per degree: RUTH's decode with the same 1540 against EDIS's 1536 offset (ATAFF-v5r §2.2). Limits 0x0044 µs (0x0104 with R9b bit 3) to 0x0704 µs. R9b bit 2 gives a fixed 0x0504 (10 degrees). Below rpm word 0x1838 (up to 0x1900 once R9b bit 3 is set) 0x0800 µs is added (multi-spark); the first event in that band, and any event with R9b bit 7, sends 0x0800 alone. Ticks = µs × 0x2FFF / 0x10000 → [Rd4+86] (0x0206) | 1:7280 `fe,6d,99,f9,4c`; 1:7285 `0e,08,4c`; 1:7288 `65,04,06,4c`; 1:72A7-1:72DE; 1:72ED |
| Output | HSO8 forced low (0x08 at timer + 2), then high (0x28) and low again (0x08) after the width. Below rpm word 0x0708 (with Raf bit 1 and Rb1 bit 1 clear) the high edge is at timer + 4 on the HSI0 event. Above it (Raf bit 1 set, 1:7250) it is at the event time [Rd4+8A] (0x020A, 24-bit with [Rd4+8C]) + a delay R4A = word R8D × [1:5D28] / 0x10000, and [1:5D28] = 0x5555 is picked by the compiled 8 at 1:72DE (a third of R8D; R8D's meaning, the event period, is INFERENCE) | 1:72DE-1:72E1; 1:7316-1:73BE |
| Selector | **None.** No calibration byte chooses SAW: the encoder runs on every event. The only switch on the path is `cmpb R0,#01` at 1:72B1, which keeps the multi-spark step | 1:72B1 `99,01,00` |
| PIPsC | **No calibration byte.** The cylinder count is compiled in: 08 at 1:7064 (`ldzbw R58,8` at 1:7063), 1:7F77 and 1:72DF (06 in the V6 builds; rom-evidence §1, `data/cdan4-cyl-sites.txt`: 43 code sites, none in calibration) | |
| Task | The term chain 1:CB13 runs as background task 45 (1:6480 = 0xFF3D, the stub `rombank 1; call CB13`); 8:24D2 also calls 1:CC8D directly while Rcb bit 0 is set | 8:FF3D; 8:24CF-8:24D2 |

**What V4b can take from this (FTE1).** Spark output HSO8 with `output = "saw"`; the decode is 1540 - 25.6 µs
per degree with RUTH's offset; the commanded word is 0x138A (signed, 0.25 degree); the table for P2's poke is
1:3B6D (11 × 9 signed bytes, 0.5 degree, data bank 1) through the lookup at 8:26F5. The poke shows only while
[0x13CD] is 2 or 12 (the base term gives the minimum, no cap and no override), and P1 must stay outside the
multi-spark band (rpm word below 0x1838) or model its +0x0800 µs. There is no selector byte and no PIPsC byte;
`[plant.ignition]` needs either fixed values or a code-byte scalar for PIPsC (1:7064 = 08; plan delta below).
The rpm word is RAM 0x0182 only under Hx-W.

## 8. PATS and stored codes (items 5, 6): pointers

ATAFF: R60 bit 3 / R82 bit 6, route (c) (ATAFF-v4r.md §5). PYAF2: RZASA's B-codes and link, flag not found
(PYAF2-v4r.md §5). RZASA, NGIC9, CDAN: pats.md:305-322 remains the source; not re-traced here. Coil-primary code
words found in bank 1 (FACT bytes, `out/xf_scan.txt`; whether each is the general DTC table is INFERENCE):
RUTH 1:79F4-1:7A02, PYAF2 1:9580-1:958A, CBR2 1:8D68-1:8D76, MPON 1:8DF2-1:8E00, DNL0/JCOL 1:8E76-1:8E84,
MPAL6 1:9222-1:9230, NGIC9A5/NGICA2Z 1:80D6-1:80DA, N9XJ6 1:7D78-1:7D7C, N9XL1 1:7E88-1:7E8C, CDAN4/CDAN6
1:5978-1:597E, CQAB1 1:5A8A-1:5A90; CCAQA none in a run.

## 9. Open (ROM-decided; leads)

- Item 2: HSI0 event or tooth counting for every family but RUTH and PYAF2 (CDAN4's 36-1: the HSI0 handler 1:64C9
  path, GW CDAN4.md); the 0x0C8B/0x0C8D driver bytes in every family; MPAL6's 0x0C40 device (`0:2147`, `0:2991`,
  readers of 0x0C4x); the NGIC/N9X HSO6 and HSO8 pairs; RUTH's HSO6 burst.
- Items 1, 9: the NGIC/N9X firing order (N9XJ6 `8:2D20-8:2D6E`); CCAQA's cylinder read site (rom-evidence §5 item 5).
- Item 3: reach of each HLOS block per image (only RUTH and PYAF2 checked).
- Item 4 (GW §h.2 #6): from `0:4F5E` to the store `0:52CD`, the run-time values of Ra1, [0x136E], [0x028C], [0x0286],
  and the triggers of R8c bit 3, 0x064F bit 3, R9a bit 0 (§6). GW §h.2 #7 (gear schedule) not started.
- Items 5, 6: PATS internals for RZASA, NGIC9 and CDAN (pats.md:305-322) and the stored-code tables, not re-traced;
  PYAF2's immobilised flag (PYAF2-v4r.md §5 leads). RZASA's no-reply sequence: v2r-items.md item 10.
- Item 7: downstream λ, EGR and gearbox inputs beyond RUTH (ATAFF-v4r.md §2: ext 4/5 downstream HO2S, int 0 TFT).
- Item 8: **traced for FTE1 (§7)**; LJC1 by byte compare. Left inside it: the writers of the gate bytes that pick
  the other terms (Rbe bit 4, R9b bits 2, 3 and 7, [Re8+4E], [Re2+D7] bit 4) and of [Re8+2C] and [Re8+32], and
  the gate of the tester override 8:4669 ([Re2+C1]). None of them changes where the table, the lookup or the
  commanded word are.

Not traced in this pass, by item, with the build step each one gates (the reason is the same for all: this
pass ran at survey depth over 16 images and closed item 8 first; each needs a per-family trace like §7):

| Item | Open for | Gates |
|---|---|---|
| 2 (D18 (1), (2)) | every family except ATAFF and PYAF2 | V4c: `EcmCoil` stays until both are answered for every family (the V4c strike rule) |
| 1 (crank input, DCO roles) | every family except ATAFF and PYAF2 | V4b engine row, V4g |
| 4 (gear schedule, GW §h.2 #7) | every family | V4g |
| 5 (PATS internals) | RZASA beyond item 10, NGIC9, CDAN, PYAF2's flag | V4d |
| 6 (stored-code tables) | NGIC9 1:80A8, CDAN 8:7A7E, RZASA 0:F886 | V4.4 |
| 7 (downstream λ, EGR, gearbox inputs) | every family except ATAFF | V4g |

## Plan deltas

| Step | Current text | Proposed change | Evidence |
|---|---|---|---|
| V4-R item 2 / D18 / V4c | "do HSO channels drive coils directly ... or is there one spark pulse to an external module?" | split the question: (a) ROM-decided: does HSI0 count cylinder events or teeth, and does anything (HSO, 0x0C8B/0x0C8D, a 0x0C40 device) select a coil; (b) host: module or board driver, a logged default. (a) is answered "one pulse, cylinder-rate" for RUTH and PYAF2 only; no family writes a per-coil HSO command (sweep) | XF-v4-4 to -7; ATAFF-v4-23; PYAF2-v4-18 |
| V4e (HLOS) | "HLOS ISC and HLOS INJ PW per image (ROM-written)" | the values of §3, one row per image; the tables are per-image bank-8 data | XF-v4-8 to -11 |
| V2a / V2f | the LSI model meets H1-H3 | the external converter condition (ATAFF-v4r.md, provisional Hx-AD) applies to every 256 KB family with the 1:2062 column byte, not to RUTH alone | XF-v4-3 |
| V4b item 9 | engine rows from item 1 | NGIC/N9X have no firing table in the usual encodings: their engine row needs the order traced from the injector selector first | XF-v4-2 |
| V2d / K9 | crystal per family | the HLOS count is not a crystal proof (CBR2 0x61A8, DNL0 0x309D) | XF-v4-9 |
| V4-R item 8 / V4b, V4.1 (review fix) | "item 8 names the engine image and its spark path" | done: the image is FTE1 (LJC1 has the same code and calibration on this path). Base table 1:3B6D (11 × 9 signed bytes, 0.5 degree, data bank 1) through 1:CCC6 → 1:D02B → 8:26EF → the pattern at 8:26F5; commanded word 0x138A (0.25 degree, signed); HSO8, SAW-coded (1540 - 25.6 µs per degree); clamps -10 to +45 degrees (code), then [0x04E8] and [0x13B2]. V4b's default image is FTE1 | §7; XF-v4-14 to -21 |
| V4b default image (review fix) | "a non-PATS CDAN4 V8 member (FTE1 or LJC1; pats.md:224, :279)" | cite the ROM: FTE1 and LJC1 hold `99,00,00` (`cmpb R0,#00`) at 1:8596, 1:7B2B and 8:23AB, so PATS is off; BBS4 holds `99,01,00` | XF-v4-14; pats.md §3.1 |
| D13 / V4b `[plant.ignition]` (review fix) | "selector and PIPsC bytes (bank 1 is the expectation, INFERENCE)" | FTE1 has neither. The SAW encoder runs on every event, with no calibration selector; the cylinder count is compiled in (1:7064 = 08, 43 code sites). V4b's ledger takes `output = "saw"` with no selector (as ATAFF-v5r's RUTH row), and `pips_per_cycle` either as a scalar on the code byte 1:7064 or as a fixed 8; E4's `IgnitionProfile` must accept that | §7 (Selector, PIPsC); XF-v4-21 |
| V4b proof 1 and 2 (E4 S8 shape) (review fix) | "P1 fired equals commanded within 0.4°, after the decode offset; P2 a table poke through the lookup records" | P1 compares the decoded HSO8 width with word 0x138A outside the multi-spark band (rpm word below 0x1838 adds 0x0800 µs) or models it; P2 pokes 1:3B6D and holds only while [0x13CD] is 2 or 12 (the base term gives the minimum, no cap, no override) | §7 |
| V3d `find_hooks` / V4b (review fix) | the 2-D hook at the PUSHP entry (key-census §3: 8:26F4, 45 call sites) | key the hook on the pattern address (8:26F5 in CDAN4), not on 8:26F4: the signed and byte-input entries 8:26DD, 8:26E2 and 8:26EF (7, 7 and 3 walked calls in FTE1) skip the PUSHP and reach the same body, and FTE1's base spark table is read through 8:26EF | §7 (Lookup); XF-v4-16 |
| V4b, V2a (review fix) | Hx-W for CVAF1, JCOL, MPAL6, PYAF2 | add CDAN4 (FTE1): word R83 is the rpm at 0x0182 (the normaliser's inline address), byte R83 is a flag byte, and the advance word R7D is 0x017C; V4b's engine image needs Hx-W | XF-v4-15 |
| V4-R acceptance, item 2 / D18 / V4c (review fix) | "item 2 answers 'integrated?' for every family"; V4c strikes V4.2 "only when V4-R items 1 and 2 found no integrated family among all of them" | record V4-R as partly met: D18 stays open for every family except ATAFF and PYAF2 on two ROM questions: does HSI0 count cylinder events or teeth (CDAN4 36-1, HSI0 handler 1:64C9), and what do 0x0C8B/0x0C8D and MPAL6's 0x0C40 device (gate Rc6 bit 0 at 0:214B; slots 0x0C48, 4C, 58, 5C, 68, 6C, 78, 7C at 0:29A6-0:29D2) select. V4c keeps `EcmCoil` until both are answered. CDAN4, CDAN6, CQAB1 and CCAQA hold the SAW encoder bytes of §7 (reach traced in FTE1 only), so their one pulse is SAW-coded | §2, §9; XF-v4-4 to -7, -19 |
| V4-R items 1, 4-7 (review fix) | crank input and DCO roles; gear schedule; PATS internals; stored-code tables; downstream inputs | carry as open (V4-R continuation), each gating its step: item 5 → V4d (RZASA beyond item 10, NGIC9, CDAN, PYAF2's flag); item 6 → V4.4 (NGIC9 1:80A8, CDAN 8:7A7E, RZASA 0:F886); item 7 and the gear schedule → V4g; item 1's crank input and DCO roles → V4b's engine row and V4g | §9 |
