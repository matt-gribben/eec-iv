# Ford TSP calibration table (1988–2005, US market)

**Status:** research only, 2026-11-29. Nothing in the emulator uses this table. It is an optional overlay for ROM identification, never a gate.
**Labels:** FACT = the source states it (quoted). INFERENCE = reasoned, basis given. UNKNOWN = says what would settle it. CONFLICT = sources disagree.

## 1. What it is

[ford-tsp-calibrations.tsv](./ford-tsp-calibrations.tsv) has 4,784 rows. It is extracted from the CALIB book of Ford's Technical Service Publications DVD, 2007/08 edition, US English. The disk and its formats are described in [../10-sources/ford-tsp/README.md](../10-sources/ford-tsp/README.md).

- Each Ford calibration page lists one calibration id, the vehicle and engine, the emission-label images, and a parts list.
- The table has one row per PCM row of that parts list. A PCM row is a part with base 12A650 or 12650, or a description that names the processor or PCM.
- A page that lists two PCMs gives two rows: for example, a Mexico variant, or an older part kept as an alternative.
- 36 pages have no PCM row. Most are electric vehicles; their PCM columns are empty.
- Rebuild the table with `python3 -I research/10-sources/ford-tsp/tools/extract_calib.py /Volumes/07_08 out.tsv`.

## 2. Columns

| Column | Meaning | Grade |
|---|---|---|
| `year` | model year, from the index | FACT |
| `model_index`, `engine_index` | the index's model and qualifier. Before about 1991 the model is only a class (`Car`, `Light Truck`, `Heavy Truck`). | FACT |
| `vehicle_page_header` | the right-hand header of the page, e.g. `CONTOUR/MYSTIQUE 2.5L MFI`. For early years it shows only the engine. | FACT |
| `calibration_id` | the page title, e.g. `6-11T-R06` (1988–97) or `9-LCM-AXE-XGT1` (1998 on) | FACT |
| `catch_code_inferred` | the last group of a calibration id of four or more groups, when it is four letters or digits | INFERENCE, confirmed below |
| `archive`, `page` | where the page is on the disk (`content/useni4/<archive>`, member `<page>`) | FACT |
| `note` | `PAGE MISSING` if the page was not found (none in this build) | FACT |
| `pcm_description` | the parts-list text as printed, e.g. `PROCESSOR AND CALIBRATOR ASSY., (Powertrain Control Module —EEC-V — TYPE: MLF-521 — REPROGRAMMABLE)` | FACT |
| `pcm_hw_type` | the `TYPE:` code in that text (EEC-V and later pages only; 288 distinct codes) | FACT |
| `pcm_engineering_no`, `pcm_service_no` | the two part-number columns as printed (spaces and the page's own suffixes such as `Alt.` kept) | FACT |

The service number is the replacement part a dealer orders. It may supersede the number the car was built with, because this is a 2007 edition.

## 3. Catch codes: the inference and its check

- **INFERENCE:** from 1998 the last four-character group of the calibration id is the catch code printed on the PCM label. For example, `9-LCM-AXE-XGT1` gives `XGT1`. The basis is the Contour forum post "there is only one PCM code for a 2k SVT ... XGT1" (contour.org thread "PCM Pinout") and the matching row `2000 CONTOUR/MYSTIQUE, COUGAR | 9-LCM-AXE-XGT1`.
- **Check against the repo's ROMs (FACT for the rows shown).** The public catalogue [roms/public/catalog.tsv](./roms/public/catalog.tsv) gives each EEC-V image's VID and "hardware-id field". The table matches both the file names (catch codes) and those fields:

| ROM file | VID | VID hardware-id field | TSP row with that catch code | TSP PCM engineering no. |
|---|---|---|---|---|
| CRAJ0/roms/AOL3.BIN | CRAJ0M8 | F8ZFAED | `8-37M-R10-AOL3`, 1998 Mustang 4.6L MFI-32V | F8ZF 12A650-AED |
| CVAF1/roms/BTB2.BIN | CVAF1C3 | XR3FUC | `9-VXA-AAC-BTB2`, 1999 Mustang 4.6L | XR3F 12A650-UC |
| CVAF1/roms/CHH2.BIN | CVAF1CX | XR3FVC | `9-VXA-ABC-CHH2`, 1999 Mustang 4.6L | XR3F 12A650-VC |
| CVAF1/roms/DER2.BIN | CVAF1CY | XR3FXC | `9-VXA-BAC-DER2` | XR3F 12A650-XC |
| CVAF1/roms/EPM2.BIN | CVAF1CZ | XR3FYC | `9-VXA-BBC-EPM2` | XR3F 12A650-YC |
| CVAF1/roms/JRX0.BIN | CVAF1A4 | YR3FEA | `0-ZE2-GAO-B00-JRX0`, 2000 Mustang 4.6L | YR3F 12A650-EA |
| RYAK1/roms/LUF2.BIN | RYAK1Z4 | 3R3AEC | `3-ZE1-M10-506-LUF2`, 2003 Mustang 4.6L DOHC | 3R3A 12A650-EC |
| RYAL0/roms/LUF4.BIN | RYAL0M3 | 3R3AEE | `3-ZE1-M10-510-LUF4`, 2003 Mustang Mach 1 | 3R3A 12A650-EE |
| RVAFB/roms/KSG2.BIN | RVAFBB4 | 1R3AAC | `1-ZE2-GB0-510-KSG2` | 1R3**F** 12A650-AC |
| RYAF0/roms/MHS2.BIN | RYAF0T3 | 2R3ACC | `2-ZE1-GT0-506-MHS2` | 2R3**F** 12A650-CC |

  - **Upgrades to repo labels.** The strategy catalogue ([strategy-catalog.tsv](./strategy-catalog.tsv)) says, for CRAJ0 (AOL3) and RYAL0 (LUF4), that "no list ties them to catch codes". The TSP page is such a list. For PYAF2 it gives SDQ2 "by the part number only". The TSP row `2-S11-A40-506-SDQ2` (2002 Explorer Sport Trac 4.0L) gives 2L2A 12A650-ACMR.
  - **CONFLICT:** `CVAF1/roms/RBX0.BIN` has hardware id YR3FBA. The TSP row `0-ZE1-GBO-B00-RBX0` gives YR3F 12A650-**CA**. The CA part is also the hardware id of `BNQ0.BIN` and `Drosos_Stock.bin` (both VID CVAF1AX). Either the file name or the 2007 page's service level differs from that image. UNKNOWN which; a dated label photo would settle it.
  - **CONFLICT:** `CRAJ0/roms/LAQ2.BIN` has hardware id F8ZFHC, which matches the TSP row `8-16E-R05-LAQ1` (1998 Mustang 3.8L), not LAQ2. INFERENCE: LAQ1 and LAQ2 are revisions of one calibration.
  - The fourth character of a part prefix sometimes differs (KSG2, MHS2: `A` on the module, `F` on the page). INFERENCE: it is Ford's part-design suffix and not part of the catch code. Match on the other characters.
- **Before 1998** the calibration id (e.g. `6-11T-R06`, `9-16C-R00`) carries no catch code. Match those years by the 12A650 part number and, if the label shows it, the hardware type.

## 4. Use for ROM identification (not done yet)

- A ROM's VID part field (e.g. `F8ZFAED`) can be looked up in `pcm_engineering_no` with the spaces and `12A650` removed. That gives the calibration id, model year, vehicle, engine and hardware type.
- A label's catch code can be looked up in `catch_code_inferred`.
- Both lookups belong in research data, or in a user-supplied overlay. Per AGENTS.md, none of these rows may be built into production code.

## 5. Contour/Mystique/Cougar 2.5 V6 rows (this project's twin of the Mondeo 2.5)

- FACT: 86 rows from 1996 to 2002 (4, 8, 27, 23, 9, 10 and 5 per year), with hardware types ML2-321/322 (1996–97), MLP-421/422 (1998), MLF-4G1/4G2/462/520/521 (1998–2000) and MLF-530/531 (2001–02).
- For example, 2000 `9-LCM-AXE-XGT1` (Contour SVT) → XS2A 12A650-AAB, type MLF-520.
- Filter with `grep -E 'CONTOUR|MYSTIQUE|COUGAR' ford-tsp-calibrations.tsv | grep 2.5L`.
- The disk has no Mondeo calibrations. FACT: no Mondeo book exists on it, and the Mondeo was not a US or Canadian model.
