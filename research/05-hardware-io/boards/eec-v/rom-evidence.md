# What the EEC-V ROMs say about the boards

**Status:** runs of 2026-11-21 on main 8f1fc90. `eec-dis` and `eec-run` were built with `CARGO_TARGET_DIR` in the session scratch area; the emulator source was not changed. Labels FACT / INFERENCE / UNKNOWN with source ids from [sources.md](./sources.md).

**The owner's rule** is that anything a ROM decides is traced or run, never left UNKNOWN. This page holds the traces made for the board catalogue. ROM-decided questions that are not traced yet are listed at the end. They are open work, not unknowns.

## 1. Cylinder count is compiled into CDAN4's code

**The question.** Within one EEC-V strategy, do the V6 and V8 images run the same code with a calibration value for the cylinder count? If they do, a V6 board could be given a V8 calibration. If not, the code itself is built per cylinder count.

**Images.** CDAN4 covers ten V6 images (3.8: HYY1, KZA1, JJT0, NYC0, GLS0, HDD0, JPA1, NNC1, RCX5, SPP5) and thirteen V8 images (4.6: BBS4, DDX3, DDX4, JZP4, KFF4, GGL4, HPP4, PCL4, ZXA4, CCA1, LLX4, FTE1, LJC1) [CAT].

**Method.** [`tools/v6v8_banks.py`](./tools/v6v8_banks.py), [`tools/cyl_diff.py`](./tools/cyl_diff.py) and [`tools/executed_sites.py`](./tools/executed_sites.py).

**FACT [RUN]:**

1. **Byte differences.** Output: [`data/v6v8-banks.txt`](./data/v6v8-banks.txt).
   - The two V8 Thunderbird/Cougar images FTE1 and LJC1 differ in 9 bytes of bank 1 and 1 byte of bank 8.
   - The two V6 ones, RCX5 and SPP5, differ in 5 and 1.
   - Across the cylinder count (RCX5 against FTE1) the images differ in 5,891 bytes of bank 1 and **321 bytes of bank 8**.
2. **Bytes that track the cylinder count.** 43 byte positions hold 6 in all ten V6 images and 8 in all thirteen V8 images. Output: [`data/cdan4-cyl-sites.txt`](./data/cdan4-cyl-sites.txt).
   - 42 of them decode, by majority over 44 decode start points, as the immediate operand of an instruction: `ldzbw Rx,8`, `ldb Rx,8`, `ad2b Rx,8`, `cmpb Rx,8` or `divb Rx,8`.
   - 23 are in bank 8 and 19 in bank 1. One (1:47ab) decodes as `cplw R8` and is probably data.
3. **They execute.**
   - `eec-run FTE1.BIN --steps 3000000 --trace 3000000 --no-watchdog --lsi-echo` executes 10 of the 42 sites: 1:9c3b, 1:9d7b, 1:a50d, 1:c73c, 8:2242, 8:224e, 8:227b, 8:4cf9, 8:6aff and 8:8ffd.
   - The same run on RCX5 executes the same ten PCs with operand 6, for example `8:8ffd divb R46,8` in FTE1 and `divb R46,6` in RCX5. Output: [`data/cdan4-cyl-sites-executed.txt`](./data/cdan4-cyl-sites-executed.txt).
   - Both runs end "FAIL no-interrupts": the V1 8065 core runs only background code, so the sites in interrupt-driven code cannot execute yet.

**INFERENCE (high), from 1-3:**
- CDAN4's V6 and V8 images are separate builds of the strategy, with the cylinder count as an assembly-time constant, not a calibration value.
- Running CDAN4 on a different cylinder count therefore needs the image built for that count, not a recalibration. Ford shipped both builds, so for CDAN4 the code is not what stops a V8 image on a V6 board. The board is (see §2).

**Also FACT [RUN]:**
- Bank 1 holds a run of byte pairs at 1:31a9, 31ad, 31c1, 31c5, 31f1 and 31f5 that are 3 in V6 and 4 in V8 images. They decode as data.
- INFERENCE: they are coil-pair counts (wasted spark: three coils for a V6, four for a V8), which matches the coil pins in [connector-104.md](./connector-104.md).

## 2. CCAQA (1994-95) does it the other way

**FACT [RUN]** ([`data/v6v8-banks.txt`](./data/v6v8-banks.txt)): CCAQA's A4X2 (Mustang 3.8 V6) and VML0 (Thunderbird/Cougar 4.6 V8):
- differ in only **11 bytes of bank 8**, none of which is a 6/8 pair;
- differ in 4,893 bytes of bank 1, where only four positions are 6/8 pairs (1:209b, 26a3, 30af, 3139). These decode as data.

**FACT [RUN], executed code:** both images were run headless (`eec-run … --steps 3000000 --trace 3000000 --no-watchdog --lsi-echo`; both end "FAIL no-interrupts"). Tool [`tools/executed_diff.py`](./tools/executed_diff.py); output [`data/ccaqa-executed-diff.txt`](./data/ccaqa-executed-diff.txt).
- Together they execute 6,313 distinct PCs, 318 of them in bank 1.
- At only three of those PCs do the next four bytes differ:
  - `8:21c0 ldw R34,8235` (V6) against `ldw R34,8234` (V8), an operand;
  - two `ret` instructions (8:e94f, 8:e9bf) whose following bytes differ.

**INFERENCE:** CCAQA's V6 and V8 images run the same code, at least in background code, and the cylinder count comes from calibration data. Where CCAQA reads it is not traced yet (§5). Interrupt-driven code did not run, so a difference there is not excluded; the 11-byte bank-8 difference makes one unlikely.

**FACT [CAT]:** the two images still name different hardware: ML1-111 and ML1-112 for A4X2, ML1-101 for VML0. So even where the code is cylinder-neutral, Ford built a different board per cylinder count.

## 3. Hardware codes follow cylinder count and gearbox within one strategy

FACT [CAT] (FS1 product pages, per catch code):

| Strategy | Engine | Hardware | Gearbox |
|---|---|---|---|
| CDAN4 | 3.8 V6 Mustang | ML2-304 / 304A | manual (HYY1, KZA1); JJT0 and NYC0 1996, gearbox not given |
| CDAN4 | 3.8 V6 Mustang, Thunderbird, Cougar | ML2-309 / 309A | automatic (JPA1, NNC1); GLS0, HDD0, RCX5, SPP5 gearbox not given |
| CDAN4 | 4.6 V8 Mustang GT, Cobra, Thunderbird, Cougar | ML2-334 / 334A | automatic (BBS4, DDX3/4, JZP4, KFF4, FTE1, LJC1); Cobra CCA1 and LLX4 also on 334 |
| CDAN4 | 4.6 V8 Mustang GT | ML2-335 | manual (GGL4, HPP4, PCL4, ZXA4) |
| CDAN6 | 4.6 V8 Town Car / Crown Vic | ML2-333 | automatic |
| CCAQA | 3.8 V6 Mustang | ML1-111 & ML1-112 | |
| CCAQA | 4.6 V8 Thunderbird / Cougar | ML1-101 | |

**INFERENCE:**
- The third digit group splits V6 boards (30x) from V8 boards (33x), and a further digit splits manual from automatic.
- Whether the V6/V8 split is driver population (injectors 7 and 8, a fourth coil driver) or something else is UNKNOWN. Photos of an ML2-304 or 309 board and an ML2-334 or 335 board, side by side, settle it.

## 4. Companion-window evidence

See [chipset.md §3](./chipset.md#3-later-companion-parts-not-in-the-hardware-reference). FACT [SCAN]: CCAQA has no 0x0C00/0x0C80 accesses, and every later public image has them.

## 5. ROM-decided questions not traced yet

These have answers in the ROMs; they were not reached in this pass.

1. **How many injector and coil outputs each image drives, and on which 8065 HSO or expander channels.**
   - This needs the 8065 HSO and interrupts (V3/V4 in [EVP]), or a static trace of the HSO command writes in the PIP handler.
   - The 42 cylinder sites give the entry points: most of them are in code that did not run without interrupts.
2. **Which RAM the strategy keeps across key-off (its KAM range).** This needs a trace of the KAM checksum or validity routine. [EVP] §10 Q6 lists it.
3. **Whether CDAN4 reads the 36-1 crank wheel itself.** This is [EVP] §10 Q13. The connector evidence (CKP on 21/22, coils on 26/52/78/104 for the 1997 Crown Vic and F150 4.6) points to integrated ignition, INFERENCE for CDAN4 itself. A 36-1-rate HSI input in an interrupt-capable run settles it.
4. **Which DUCE PWM channels each image programs, and the I/O-expander bit meanings.** [EVP] §10 Q1 and Q4.
5. **Where CCAQA reads its cylinder count**, and whether its interrupt-driven code differs between A4X2 and VML0. This needs a data-read trace (the `eec-run` trace logs PCs only) or the V3/V4 interrupt model.

## 6. V4-R traces (2026-11-25)

V4-R of the EEC-V build plan traced the questions of §5 statically, from the bytes. Nothing was run. The results are in these files:
- [rom-evidence-v4r.md](./rom-evidence-v4r.md): every banked family at survey depth. Its claim table is [rom-evidence-v4r.tsv](./rom-evidence-v4r.tsv), ids `XF-v4-n`.
- The RUTH and PYAF2 notes in `research/02-processors/8065/v2-groundwork/`: `ATAFF-v4r.md`, `PYAF2-v4r.md`, and the V5-R notes `ATAFF-v5r.md` and `PYAF2-v5r.md`.
- The KAM ranges per family, which are V2-R item 8 in `v2r-items.md` there.

Every row is `follow-up`: no independent verifier pass has been made.

| §5 item | Status after V4-R | Where |
|---|---|---|
| 1. Injector and coil outputs | Injector channels are found for every family; NGIC9, NGICA2Z, N9XJ6 and N9XL1 use HSO0-5 (GW §c). Firing tables are found for every family except those four, which have no firing table in any common encoding. RUTH and PYAF2: HSO0-5, n = cylinder - 1. No family writes a per-cylinder index into a spark command (INFERENCE: a sweep of the 0x0D writes) | rom-evidence-v4r.md §1-§2; ATAFF-v4r.md §3; PYAF2-v4r.md §3 |
| 2. KAM range | Signature and boot clear per family, so each range is an upper bound: the boot init-table presets are not yet subtracted. Single ranges for P3M (0x089E-0x0BFF) and NGIC/N9X (0x0400-0x05FF) | v2r-items.md item 8 |
| 3. CDAN4's 36-1 crank input | **Open.** HSI0 event or tooth counting is traced only for RUTH and PYAF2 (one event per cylinder, wrap 6). CDAN4's HSO8 pulse is SAW-coded and sent from the HSI0 path on each event (FTE1, rom-evidence-v4r.md §7), which leaves the HSI0 question itself open. V4c keeps `EcmCoil` until it is answered | rom-evidence-v4r.md §2, §7, §9 |
| 4. DUCE channels, expander bits | DCO period tables are found for RUTH, PYAF2, CBR2/MPON, XDT2, RCX5 and A4X2. What each DCO drives is traced only for RUTH and PYAF2. The expander's external converter (LSI C:B data) is used by RUTH, PYAF2 and the RZASA-derived 256 KB families | rom-evidence-v4r.md §4-§5 |
| 5. CCAQA cylinder count read site | **Open** | rom-evidence-v4r.md §9 |

V4-R item 8 (the engine image's spark path, not a §5 item) is traced for FTE1, with LJC1 the same by byte compare:
the base table is 1:3B6D, the commanded word is 0x138A and the output is HSO8, SAW-coded (rom-evidence-v4r.md §7,
XF-v4-14 to -21). The other V4-R items still open, and the build step each one gates, are listed in
rom-evidence-v4r.md §9.
