# Strategy catalogue: every public EEC-IV and EEC-V strategy

**Date:** 2026-11-20, built on main 089278d. **Machine-readable copy:** [strategy-catalog.tsv](./strategy-catalog.tsv) (same rows, same values, same labels).

This page gives one entry per strategy in the public ROM set: what car it is for, its engine, and what the ECU does (processor, banks, checksum, ignition, DCL, DUCE, PATS), with how far the emulator supports it. The user's own targets, which have no public image, are listed after the strategies.

## Contents

1. [Summary counts](#summary-counts)
2. [How it was built](#how-it-was-built)
3. [Summary table](#summary-table)
4. [Strategies, one section each](#strategies)
5. [Targets with no public image](#targets-with-no-public-image)
6. [Conflicts](#conflicts)
7. [Repo files this catalogue overtakes](#repo-files-this-catalogue-overtakes)
8. [Still unknown](#still-unknown)
9. [How the ROM columns were measured](#how-the-rom-columns-were-measured)
10. [Sources](#sources)

## Summary counts

- **Rows:** 61. 53 EEC-IV strategies (scheme-3 keys covering 113 images) and 8 EEC-V groups (covering 39 images).
- **Vehicle known, by the label of the vehicle column:**

  | Label | EEC-IV | EEC-V | All |
  |---|---|---|---|
  | FACT | 37 | 7 | 44 |
  | INFERENCE | 7 | 0 | 7 |
  | CONFLICT | 1 | 1 | 2 |
  | UNKNOWN | 8 | 0 | 8 |
  | Total | 53 | 8 | 61 |

- FACT means at least one source names the vehicle for this strategy. INFERENCE means the vehicle is reasoned (a patched copy or a file name) or rests on one forum list (0DBF). CONFLICT means sources disagree about the vehicle. UNKNOWN means no source names one.

## How it was built

- **Rows.**
  - EEC-IV: one row per identity scheme 3 key in [identity-golden.tsv](../../emulator/tests/data/identity-golden.tsv) (113 images, 53 keys). The key and image list come from that file; the checksum column comes from [catalog.tsv](roms/public/catalog.tsv).
  - EEC-V: 8065 code has no scheme-3 identity yet (identity on 8065 code is future work). The 39 EEC-V images are grouped as the EEC-V census groups them: the census walk counts in [scan-all.txt](../../emulator/docs/plans/evidence/eec-v/scan-all.txt), the bank hashes in [survey.txt](../../emulator/docs/plans/evidence/eec-v/survey.txt), and the VID text in each image. That gives 8 groups: the eecanalyzer and dantob folders, with two splits the ROM shows. 22VA_NGICA2Z has its own code banks and VID name, and the two mercury64 'RZASA' files differ in every bank and name different strategies in their VID. The 12 EEC-V images catalogued on 2026-11-23 (eec-v/pcmhacking/ and eec-v/eecforum/RUTH) are in no group yet.
- **Inputs.** Three surveys of 2026-11-20, merged here:
  - the repo and the ROMs (existing research files plus new ROM runs, [SCAN]);
  - the web for EEC-IV (Moates, CoreTuning, xanthefin, OpenEEC, passionford, Falcon lists);
  - the web and ROMs for EEC-V (FS1, Moates, dantob, SPUD, the VID blocks).
  Where the surveys disagreed, the source text decides. Where a later source names a vehicle that an older repo file gives as UNKNOWN, the row uses the source and the older file is listed under [Repo files this catalogue overtakes](#repo-files-this-catalogue-overtakes).
- **Labels.**
  - **FACT:** a source states it (a quoted page, a repo file, the ROM bytes, or a run).
  - **INFERENCE:** reasoned from facts. Also used for a web page seen only as a search summary (the cell or source says 'search summary') and for general knowledge (source GK).
  - **UNKNOWN:** searched and not found. The sources of an UNKNOWN cell are the places searched.
  - **CONFLICT:** sources disagree. The cell gives both sides as 'A [src] | B [src]'.
- **What a label grades.**
  - A label grades the row as a whole. In a row with several images, per-image differences are given in the cell. They make the label CONFLICT only when the sources disagree about the strategy as a whole. Per-image disagreements (WAY1, X2P, LLX4, DDX3, 22AB) are in [Conflicts](#conflicts).
  - `fuel_metering`: the label grades the air-metering claim. The bench injector pattern in the same cell is always FACT for the bench and INFERENCE for the car (see [How the ROM columns were measured](#how-the-rom-columns-were-measured)).
  - `catch_codes`: FACT when a list names the codes under this strategy; INFERENCE when the code is only a file stem. BERTHA, A9L2_220405, LA3_MAF, LA3_SD, 'PE MAF', PE_MAF, KID2 and MPON_200601b3b2 are file names, not catch codes. CBR2.bin's VID matches catch code MRA0, MPON's matches JHM1, and the DDX3 file's VID is DDX4's calibration; these readings are INFERENCE or CONFLICT as the cells say.
- **Sources.** Each cell's sources are in the TSV `sources` column as `field=ID,ID`. Inline tags such as [MC] point to the same ids, which are defined in [Sources](#sources).
- **Where the rows live.** Each strategy's row is its strategy ledger, `<NAME>/ledger.toml` beside this page (the EEC-V groups: `<NAME>/group.toml`), in the format of [ledger-format.md](../../emulator/docs/plans/ledger-format.md) §14: the vehicle columns in `[application.all]`, the ECU columns in `[features]`, and the name, catch codes, emulator support, notes and section in `[catalogue]`. The ledgers are the source. They were imported once from the survey rows (`tools/strategy-catalog/data.py`) by `import.py`, on 2026-11-21.
- **Regenerating.** Both files are written by [tools/strategy-catalog/gen.py](./tools/strategy-catalog/gen.py) from the ledgers, the source table in `sources.py` and the closing sections in `tail.md` beside it. Run `python3 research/09-calibrations/tools/strategy-catalog/gen.py .` from the repo root. It checks that the ledgers hold the 53 keys and 113 EEC-IV images of identity-golden.tsv, that the EEC-V groups cover the 39 census images and the other 11 EEC-V catalog rows are the ones it lists as ungrouped, that every image path exists, that every cell has a label and at least one defined source, that every ledger cites each source as the source table does, that every member's catch code is one its `catch_codes` cell lists, and that every relative link resolves. With `--check` it writes nothing and fails, naming the file, when the committed TSV or page differs from what the ledgers give; `tests/ledger_catalogue.rs` runs it so. Then `python3 research/09-calibrations/tools/strategy-catalog/check_tsv.py` reads the written TSV back, splitting on tabs only, and checks that every row has the header's 46 columns, that there are 61 unique keys (53 v3, 8 eecv), that every label cell is one of the four labels, and that the image lists total 113 and 39.
- **Privacy.** Two EEC-V images carry a VIN in their VID block, and one carries a tuner's contact string. They were decoded offline and are not reproduced here.

### Columns that are the same for every EEC-IV row

- **Processor and banks:** 112 of 113 images are 8061 code in one bank and pass the `eec-run` health check (emulator README, M6). P3M is 8065 code in a 56 KB single-bank image. BE Help gives one bank for 1986-95 single-bank modules ([T] §3).
- **PATS:** no EEC-IV image has a VID block (a strings search for `.HEX*` and 'Copyright Ford' over all 113 finds nothing, [SCAN]), and no PATS routine has been identified. So PATS is UNKNOWN in every EEC-IV row except where a list notes an immobiliser (ANTI, 3DAC). One field report says the 1GAA and BABY cars in it had no PATS ([G1]); that no 1991-93 BOA module had PATS is INFERENCE.
- **Emulator support:**
  - GUFB is the only strategy with the full plant.
  - Every other 8061 strategy loads and runs. Generic 2-D table discovery works on all 113 images. 1-D curve discovery works on 96; it does not work on LA, LA3, LA3_MAF, LA3_SD, LB2, the PE family or aa.bin.
  - The native EDIS strategies (GHAJ0, ANY1, VET1, CZAW0, CZAJL) have no plant profile: 'Ignition: TFI and EDIS-4/6/8 run on A9L only'.
  - The A9L-only session commands refuse every other strategy, including the patched A9L2.

## Summary table

Labels in brackets: F = FACT, I = INFERENCE, U = UNKNOWN, C = CONFLICT. Ign. = ignition in the ROM; DCL = the design in [DCL].

| # | Key | Strategy | Images | Vehicle (short) | Veh. label | Cyl. | Ign. | DCL | Emulator |
|---|---|---|---|---|---|---|---|---|---|
| 1 | [`v3-39262206`](#v3-39262206ff495d80) | GHAJ0 | 1 | Escort RS Cosworth 2.0 turbo | FACT | 4 (F) | EDIS-4 | 9600 | load and run |
| 2 | [`v3-2c550ab8`](#v3-2c550ab8f545f046) | GUFB | 10 | Mustang 5.0 Fox, MAF, manual | FACT | 8 (F) | SPOUT; SAW off | none | full |
| 3 | [`v3-e449c592`](#v3-e449c592a23508e6) | GUFB with patched code | 1 | patched A9L (Fox Mustang 5.0) | INFERENCE | 8 (F) | SPOUT; SAW off | none | load and run |
| 4 | [`v3-d444a58c`](#v3-d444a58c98536afc) | GUF1 | 4 | Mustang 5.0 Fox, MAF, automatic | FACT | 8 (F) | SPOUT; SAW off | none | load and run |
| 5 | [`v3-deefb637`](#v3-deefb6378bb5f0a9) | GUFA | 2 | Mustang 5.0 Fox, MAF, California | FACT | 8 (F) | SPOUT; SAW off | none | load and run |
| 6 | [`v3-3f861e08`](#v3-3f861e08d444d8b5) | DC | 3 | '87 Mustang 5.0, speed density | FACT | 8 (F) | TFI | off | load and run |
| 7 | [`v3-ee58d488`](#v3-ee58d488cb77e8e7) | LUX0 | 3 | '87-88 Mustang GT 5.0, speed density | FACT | 8 (F) | TFI | off | load and run |
| 8 | [`v3-55916edc`](#v3-55916edcdf4a3345) | CBAZA | 9 | '94-95 Mustang 5.0 (SN95) | FACT | 8 (F) | TFI | 9600 | load and run |
| 9 | [`v3-0435285a`](#v3-0435285a9faae0be) | CBAZ0 | 1 | '94-95 Ford truck 5.0 | FACT | 8 (F) | TFI | 9600 | load and run |
| 10 | [`v3-a8fe93d3`](#v3-a8fe93d3d6716fab) | CBAZ0 | 1 | CBAZ0 6-cyl: truck 5.0 vs 3.8 T-Bird | CONFLICT | 6 (F) | TFI | 9600 | load and run |
| 11 | [`v3-e708e5b1`](#v3-e708e5b1cf7b8d36) | CZAW0 | 1 | '94-95 Thunderbird 3.8 | FACT | 6 (F) | EDIS-6 | 9600 | load and run |
| 12 | [`v3-8c36ca25`](#v3-8c36ca25459ce942) | CZAW0 | 1 | '95 Thunderbird 3.8 SC | FACT | 6 (F) | EDIS-6 | 9600 | load and run |
| 13 | [`v3-ca477338`](#v3-ca4773389794ee78) | CZAJL | 1 | Lincoln Mark VIII 4.6 | FACT | 8 (F) | EDIS-8 | on (CART mode) | load and run |
| 14 | [`v3-c5684ca9`](#v3-c5684ca947e5b3b6) | AHACB | 3 | '94-95 Ford truck 5.0/5.8, MAF | FACT | 8 (F) | TFI | 9600 | load and run |
| 15 | [`v3-b6cca376`](#v3-b6cca376fa4a1c2e) | AHACB | 1 | patched HOG0 (Ford truck) | INFERENCE | 8 (F) | TFI | 9600 | load and run |
| 16 | [`v3-2ae6734f`](#v3-2ae6734fa0f25481) | AHACA | 2 | '94-95 Ford truck 5.0/5.8 | FACT | 8 (F) | TFI | 9600 | load and run |
| 17 | [`v3-89c72f58`](#v3-89c72f58c763c89a) | AHACA | 1 | F-150 Lightning 5.8, E4OD | FACT | 8 (F) | TFI | 9600 | load and run |
| 18 | [`v3-33f9f624`](#v3-33f9f62467cc28fe) | GURE | 2 | Thunderbird/Cougar 3.8 SC | FACT | 6 (F) | SPOUT; SAW off | none | load and run |
| 19 | [`v3-9ea98c2d`](#v3-9ea98c2db532ca13) | GSALC | 2 | '91 Thunderbird 3.8 / 5.0 | FACT | E1X 8; W1M 6 (F) | SPOUT; SAW off | 19200 | load and run |
| 20 | [`v3-11d333f8`](#v3-11d333f802d69ea9) | GSALI | 7 | '92-93 Thunderbird 3.8 / 5.0 | FACT | 6; X2P 8 (F) | SPOUT; SAW off | 19200 | load and run |
| 21 | [`v3-58665f2f`](#v3-58665f2f230dd1ef) | ANY1 | 8 | '93-94 Explorer/Ranger 4.0 | FACT | 6 (F) | EDIS-6 | 19200 | load and run |
| 22 | [`v3-b35a6967`](#v3-b35a69675b64be0f) | UNKNOWN (X1L) | 1 | 1991 Ranger 3.0 | FACT | 6 (F) | SPOUT; SAW off | 19200 | load and run |
| 23 | [`v3-ec0c42cf`](#v3-ec0c42cf39c51f50) | UNKNOWN (M0M2) | 1 | 1990 Ranger (4-cyl, dual plug) | FACT | 4 (F) | SPOUT; SAW off | 19200 | load and run |
| 24 | [`v3-b5616035`](#v3-b5616035f5355688) | C1A1 | 2 | '92-93 Mustang 2.3 | FACT | 4 (F) | SPOUT; SAW off | 19200 | load and run |
| 25 | [`v3-ecd7f4b6`](#v3-ecd7f4b6e1648050) | UNKNOWN (8SD) | 1 | 1988 Ranger 2.3 SD | FACT | 4 (I) | TFI | none | load and run |
| 26 | [`v3-a6b72125`](#v3-a6b72125109aee48) | T23B | 4 | Thunderbird/Merkur 2.3 turbo (LA3 1988) | FACT | 4 (I) | TFI | none | load and run (2-D only) |
| 27 | [`v3-76248ade`](#v3-76248ade5032fa86) | LA3 family | 1 | LA3 MAF conversion (2.3 turbo) | INFERENCE | 4 (I) | TFI | none | load and run (2-D only) |
| 28 | [`v3-179893db`](#v3-179893db39600a5f) | LA3 family | 1 | LA3 speed-density version (2.3 turbo) | INFERENCE | 4 (I) | TFI | none | load and run (2-D only) |
| 29 | [`v3-2604f6ff`](#v3-2604f6ff6d7d381a) | UNKNOWN (LA) | 1 | UNKNOWN | UNKNOWN | UNKNOWN (U) | TFI | none | load and run (2-D only) |
| 30 | [`v3-9fd45e71`](#v3-9fd45e71408d98a8) | UNKNOWN (LB2) | 1 | Merkur/Thunderbird 2.3 turbo | FACT | 4 (I) | TFI | none | load and run (2-D only) |
| 31 | [`v3-410aa15c`](#v3-410aa15cbc36b89a) | T23A | 6 | Mustang SVO / Merkur 2.3 turbo | FACT | 4 or 8 (C) | TFI | none | load and run (2-D only) |
| 32 | [`v3-0fc4cf1a`](#v3-0fc4cf1af89a0b99) | T23A | 1 | modified PE (2.3 turbo) | INFERENCE | 4 or 8 (C) | TFI | none | load and run (2-D only) |
| 33 | [`v3-48fad049`](#v3-48fad04982ccf9a2) | T23A | 1 | modified PE (2.3 turbo) | INFERENCE | 4 or 8 (C) | TFI | none | load and run (2-D only) |
| 34 | [`v3-a32e7c74`](#v3-a32e7c74e0f01d4c) | UNKNOWN (AA) | 1 | 1985 Granada 2.8 V6 (UK) | FACT | 6 (F) | TFI | none | load and run (2-D only) |
| 35 | [`v3-9b7813e5`](#v3-9b7813e54acc8c1d) | LHBL0 | 1 | '93-95 F-150 Lightning 5.8 | FACT | 8 (F) | TFI | 19200 | load and run |
| 36 | [`v3-cac645bb`](#v3-cac645bb8152953a) | LHBL0 | 3 | F-150 Lightning 5.8 | FACT | 8 (F) | TFI | 19200 | load and run |
| 37 | [`v3-720e2415`](#v3-720e24152db9fbc4) | LHBL1 | 1 | Ford truck (model UNKNOWN) | FACT | 8 (F) | TFI | 19200 | load and run |
| 38 | [`v3-d9f7c296`](#v3-d9f7c296a88b958c) | LHBL2 | 2 | '94-95 Ford truck 5.0/5.8 | FACT | 8 (F) | TFI | 19200 | load and run |
| 39 | [`v3-d94354c3`](#v3-d94354c3d014a7d4) | ELK1 | 1 | UNKNOWN | UNKNOWN | 8 (F) | TFI | 19200 | load and run |
| 40 | [`v3-50a1cbf8`](#v3-50a1cbf89b0f2180) | VET1 | 1 | 1994 Ford Explorer 4.0 OHV V6, automatic; native EDIS-6 with sequential injection (module SMD-331, part F47F-12A650-MB) | FACT | 6 (F) | EDIS-6 | 9600 | load and run |
| 41 | [`v3-528b2196`](#v3-528b2196c5c96d8c) | VP1 | 1 | UNKNOWN | UNKNOWN | 8 (I) | TFI | none | load and run |
| 42 | [`v3-961446d3`](#v3-961446d3e547ee7a) | UNKNOWN (L2L) | 1 | UNKNOWN | UNKNOWN | UNKNOWN (U) | TFI | none | load and run |
| 43 | [`v3-7d3a056c`](#v3-7d3a056cd07a0da0) | UNKNOWN (300M) | 2 | UNKNOWN | UNKNOWN | 8 (F) | TFI | none | load and run |
| 44 | [`v3-46736244`](#v3-46736244e581e1d4) | UNKNOWN (A1C) | 1 | 1991 F-150 5.0, E4OD | FACT | 8 (F) | TFI | 19200 | load and run |
| 45 | [`v3-3d849aa6`](#v3-3d849aa6486cfac6) | BAN1 | 2 | UNKNOWN | UNKNOWN | 8 (F) | TFI | 19200 | load and run |
| 46 | [`v3-6c2c1f41`](#v3-6c2c1f41dfb491a4) | UNKNOWN (JOY0) | 1 | UNKNOWN | UNKNOWN | 8 (F) | TFI | 19200 | load and run |
| 47 | [`v3-75ea4256`](#v3-75ea42562a29174f) | UNKNOWN (SUB2) | 1 | UNKNOWN | UNKNOWN | 6 (F) | TFI | 19200 | load and run |
| 48 | [`v3-f2952ea2`](#v3-f2952ea2fa7fa1cd) | P3MA | 1 | Thunderbird 5.0 (8065 code) | FACT | UNKNOWN (U) | UNKNOWN | code (not run) | V1 core |
| 49 | [`v3-c50e18b9`](#v3-c50e18b93ebbafe5) | UNKNOWN (0DDB) | 1 | Australian Falcon, model UNKNOWN | FACT | 6 (I) | TFI | none | load and run |
| 50 | [`v3-ab468791`](#v3-ab46879191442a0f) | 87DA | 2 | EA Falcon 3.9 MPFI | FACT | 6 (F) | TFI | none | load and run |
| 51 | [`v3-e03e313f`](#v3-e03e313fd374ed16) | 90DA | 1 | EB Falcon 3.9 auto | INFERENCE | 6 (I) | TFI | none | load and run |
| 52 | [`v3-e4b612dc`](#v3-e4b612dc7e7c56d2) | 91DA | 3 | EB/ED Falcon, auto | FACT | 6 (F) | TFI | none | load and run |
| 53 | [`v3-775a72c4`](#v3-775a72c473e8b2c1) | 93DA | 1 | '94 ED Falcon 4.0, manual | FACT | 6 (F) | TFI | none | load and run |
| 54 | [`eecv-CDAN4`](#eecv-cdan4) | CDAN4 | 23 | '96-97 Mustang 3.8/4.6, T-Bird/Cougar | FACT | 6 or 8 (F) | EDIS + 36-1 (vendor) | no | V1 core |
| 55 | [`eecv-CDAN6`](#eecv-cdan6) | CDAN6 | 1 | '96-97 Panther 4.6 (Crown Vic or Town Car) | CONFLICT | 8 (I) | UNKNOWN | no | V1 core |
| 56 | [`eecv-CCAQA`](#eecv-ccaqa) | CCAQA | 2 | '94-95 Mustang 3.8 / T-Bird 4.6 | FACT | A4X2 6; VML0 8 (I) | UNKNOWN | unclear | V1 core |
| 57 | [`eecv-CQAB1`](#eecv-cqab1) | CQAB1 | 1 | 1997 Explorer 5.0 auto | FACT | 8 (I) | UNKNOWN | no | V1 core |
| 58 | [`eecv-NGIC9`](#eecv-ngic9) | NGIC9 | 9 | AU Falcon 4.0 I6 (2000-02) | FACT | 6 (F) | UNKNOWN | no | V1 core |
| 59 | [`eecv-NGICA`](#eecv-ngica) | NGICA | 1 | AU Falcon ute, dedicated LPG | FACT | 6 (F) | UNKNOWN | no | V1 core |
| 60 | [`eecv-RZAU1`](#eecv-rzau1) | RZAU1 | 1 | 2004 Panther 4.6 (Crown Vic / Grand Marquis) | FACT | 8 (I) | UNKNOWN | no | V1 core |
| 61 | [`eecv-RZASA`](#eecv-rzasa) | RZASA | 1 | 2003-04 Mercury Marauder 4.6 DOHC | FACT | 8 (I) | UNKNOWN | no | V1 core |

## Strategies

### European EEC-IV: Escort RS Cosworth and Granada

#### v3-39262206ff495d80

**GHAJ0**, EEC-IV, 1 image: `eec-iv/eecanalyzer/GHAJ0/ANTI.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | GHAJ0 | FACT | MS, XA, PF1 |
| Catch codes | ANTI (siblings CARD, QUIK, COSY, TCA5 are not in the corpus) | FACT | XA, PF1, PF3 |
| Vehicle | Ford Escort RS Cosworth, small-turbo (T25) car | FACT | MS, XA, PF1, WP-ESC |
| Years | 1994-96 (EEC IV replaced the Weber-Marelli system from June 1994; production ended January 1996) | INFERENCE | WP-ESC |
| Market | Europe | INFERENCE | WP-ESC |
| Engine code | YBP [WP-ESC] \| YPT [WP-ESC] (the article gives both) | CONFLICT | WP-ESC |
| Displacement (L) | 2.0 | FACT | MS, WP-ESC |
| Cylinders | 4 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | WP-ESC |
| Aspiration | turbocharged (Garrett T25) | FACT | XA, WP-ESC |
| Fuel metering | MAF: fuel and spark follow A/D 6 once HSI2 has edges; with no edges on HSI2 it sends no injector pulses (the bare bench [SW]) | FACT | IGN, SW |
| Transmission | 5-speed manual, permanent four-wheel drive (gearbox model left out: the infobox and the body text name different units) | FACT | WP-ESC |
| Part no. / module | ANTI = V95AB-12A650-AB, SMD-490 (COSY V95AB-12A650-AA; CARD V93AB-12A650-CA, SMD-190; QUIK SMD-190) | FACT | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @4322 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | EDIS-4: SAW on HSO ch8, type byte 0xcf36 = 4 [IGN] \| 'single coil per cylinder' [WP-ESC] | CONFLICT | IGN, WP-ESC |
| DCL / CART | 9600 group: DCL on; Go CART CCR 0x92 at 5a2c | FACT | DCL |
| DUCE | used (0940-096E) | FACT | DCL |
| PATS | list note 'PATS' on the ANTI row (the list says it 'can contain some errors'); no PATS routine identified in the ROM | FACT | XA, SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition; native EDIS-4 strategy with no plant profile; on the bench no fuel and spark held at 19° above 2500 RPM | FACT | EMU, ID |

- [PF2]: the ANTI module fixed a bug in the original (COSY) code; CARD fixes the same bug and changes a few wastegate table bytes.
- [PF1]: sailorbob published a GHAJ0 definition with the ANTI code.
- [IGN] 'ANTI caveats': it needs its own input model before its fuel and spark can be judged.
- Turbo clues from the definition census (research/05-hardware-io/anti-definition/): spark RPM axes run to 6700 rpm and load axes to 55706 counts (about 1.7 if 32768 is 1.0, so boost, INFERENCE); the spark limit 0xD5CC falls to 0-8 deg in its top load rows; open-loop lambda 0x032E is 25344 at WOT (about 0.77, INFERENCE); a closed-loop PI controller (0x7915-0x7E2E) takes the HSI2 frequency through 0xD2D2 and 0xC5C4 and writes duty 0x02E0 to HSO 6 (HSO 7 when byte 0xD878 = 14), aiming at about 59.5 inHg abs (1 bar boost) at WOT (wastegate control and the inHg scale INFERENCE); overboost cuts fuel through fault 0x43 (FACT, run). HSI2 is a frequency MAP sensor (byte 0xC4D8 = 1): it is the measured value of that controller, and BP 0x0757 is MAP latched at key-on with the engine stopped (FACT, runs; research/05-hardware-io/anti-definition/trace-4.md).

#### v3-a32e7c74e0f01d4c

**UNKNOWN (AA)**, EEC-IV, 1 image: `eec-iv/openeec-AA/aa.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN ([XA] software column '#####') | UNKNOWN | XA |
| Catch codes | AA (file aa.bin) | INFERENCE | OE-AA, XA |
| Vehicle | Ford Granada 2.8 V6 [OE-AA]; xanthe row AA: 'Sierra/Scorpio, 2.8' [XA] | FACT | OE-AA, XA |
| Years | 1985 [OE-AA] \| '86?' [XA] | CONFLICT | OE-AA, XA |
| Market | UK ('The FIRST UK Ford to have EEC-IV (as far as I know)') | FACT | OE-AA |
| Engine code | Cologne V6 (engine family) | FACT | OE-AA |
| Displacement (L) | 2.8 | FACT | OE-AA |
| Cylinders | 6 | FACT | OE-AA, RD |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | air meter of UNKNOWN type (vane by the EFI-VM110 module name, INFERENCE); airflow-type curve at 0x28CC, patch test inconclusive; 'no feedback EGO, no KAM' | INFERENCE | OE-AA, XA, SCAN |
| Transmission | 5-speed manual | FACT | OE-AA |
| Part no. / module | 85GB-12A650-AA, EFI-VM110 (if aa.bin is catch AA) | INFERENCE | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (8 KB image) | FACT | CAT, T |
| Checksum | table not found; no FF FA stub / vector rule fails in openeec-AA/aa.bin | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code and no window access | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D table discovery only (no 1-D cursor); no plant, self-test decode or definition; starts with an E7 ljmp, no FF FA stub | FACT | EMU, ID |

- 8 KB image, an early strategy [RD]. The fill-word control also changed its run, so the air-curve test says nothing here [SCAN].

### Fox-body Mustang 5.0 MAF (GUFB, GUF1, GUFA)

#### v3-2c550ab8f545f046

**GUFB**, EEC-IV, 10 images: `eec-iv/dantob/0A9L/A9L.BIN`, `eec-iv/eecanalyzer/GUFB/A3M.BIN`, `eec-iv/eecanalyzer/GUFB/A3M1.BIN`, `eec-iv/eecanalyzer/GUFB/A3M2.BIN`, `eec-iv/eecanalyzer/GUFB/A9M.BIN`, `eec-iv/eecanalyzer/GUFB/D3D.BIN`, `eec-iv/eecanalyzer/GUFB/S0Z.BIN`, `eec-iv/eecanalyzer/GUFB/X3Z.BIN`, `eec-iv/kvitek/A9L.BIN`, `eec-iv/openeec-A9L/A9L.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | GUFB | FACT | MS, MX, CT, MC, XA, ID |
| Catch codes | A9L, A3M, A3M1, A3M2, A9M, D3D, S0Z, X3Z | FACT | ID, CT, MC |
| Vehicle | Ford Mustang 5.0 (Fox body), MAF, manual; X3Z is the 1993 Mustang Cobra | FACT | MS, MX, MC |
| Years | 88-93 [MX][MC] \| 89-93 [CT][XA][RD] \| 88-92 [T] | CONFLICT | MX, MC, CT, XA, RD, T |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN (the emulator's build file models it as ford-302-ho-1989) | UNKNOWN | CT, BLD |
| Displacement (L) | 5.0 | FACT | CT, MC |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF: Maf (0x250) is interpolated from curve 0x8DE2 on every PIP rise, meter on A/D ch6; sequential (Outinj = 1); bench: 8 ch once per cycle | FACT | MS, ENG, SCAN, SW |
| Transmission | manual (5-speed) | FACT | MS, MX, MC |
| Part no. / module | A9L = E9ZF-12A650-AA, SFI-MA12A; X3Z = F3ZF-12A650-CA-MR, SFI-MA12A | FACT | XA, RD |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (32 KB x1, 56 KB x9 image) | FACT | CAT, T |
| Checksum | 2000-9ffe @786a sums to zero in 8 of 10; table not found in GUFB/S0Z.BIN, kvitek/A9L.BIN; kvitek/A9L.BIN word sum 8D90, 2 bytes differ from the other A9L copies at 0x72C3 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; SAW code present, off by calibration (Hphidres 0x9449 = 0 in all 10) | FACT | IGN |
| DCL / CART | none: no CART code; only the 092F/0930 ports and a 0C80 console read | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | full: A9L definition, engine and vehicle plant, KOEO/KOER self-test with STO decode, routines, TFI and EDIS-4/6/8 (EDIS chosen by Hphidres/PIPsC) | FACT | EMU |

- Byte-identical copies: dantob 0A9L = openeec A9L over 0x2000-0x9FFF; A3M = A3M1 there too [ID] §4.
- kvitek/A9L.BIN is the only copy whose source says stock, and it fails its checksum (word sum 8D90; 2 bytes differ from the other A9L copies at file offset 0x72C3) [RD].
- The GUFB.xdf header lists A9L, A9M, A3M, A3M1, A3M2, D3D1, S0Z, X3Z [ID] §3.
- Emulator build files: emulator/definitions/builds/a9l-stock.toml (engine ford-302-ho-1989, hardware mustang-50-sefi-maf-1989, vehicle mustang-50-t5-1989) [BLD].

#### v3-e449c592a23508e6

**GUFB with patched code**, EEC-IV, 1 image: `eec-iv/mercury64/A9L2/A9L2_220405.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | GUFB with patched code (folder A9L2; it ships GUFX_220418.xdf) | FACT | ID, M64 |
| Catch codes | A9L2_220405 (a file name, not a catch code) | INFERENCE | GOLD |
| Vehicle | Ford Mustang 5.0 (Fox body): a tuner's modified A9L | INFERENCE | ID |
| Years | as GUFB | INFERENCE | ID |
| Market | US | INFERENCE | ID |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0 | INFERENCE | ID |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF: the curve at 0x8DE2 is rewritten (top X 0x51EC) and scaling it changes a run; 61 more curves searched at 0x9F3E-0x9FE2 and 0xD660-0xD756; bench: 8 ch once per cycle | INFERENCE | SCAN, ID, SW |
| Transmission | UNKNOWN | UNKNOWN | ID |
| Part no. / module | UNKNOWN | UNKNOWN | ID |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-9ffe @786a sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; SAW code present, off by calibration (0x9449 = 0) | FACT | IGN |
| DCL / CART | none: no CART code; added code mirrors RAM into 0E00-15FF | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; reported as related to GUFB (49 instructions changed, 134 added at 0xA000-0xD55B); the A9L-only commands refuse it | FACT | EMU, ID |

#### v3-d444a58c98536afc

**GUF1**, EEC-IV, 4 images: `eec-iv/eecanalyzer/GUF1/A9P.BIN`, `eec-iv/eecanalyzer/GUF1/A9T.BIN`, `eec-iv/eecanalyzer/GUF1/C3W.BIN`, `eec-iv/eecanalyzer/GUF1/C3W1.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | GUF1 [MS][MX][CT][XA] \| GUFC [MC] (EEC Editor also ships gufc.def [MS]) | CONFLICT | MS, MX, CT, XA, MC |
| Catch codes | A9P, A9T, C3W, C3W1 | FACT | CT, MC |
| Vehicle | Ford Mustang GT 5.0 (Fox body), MAF, automatic | FACT | MS, MX, MC |
| Years | A9P 1988-93 [MC] \| 89-92 [XA]; A9T 1989 [MC]; C3W, C3W1 1993 [MC]; strategy 1989-93 [CT] | CONFLICT | MC, XA, CT |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0 | FACT | CT, MC |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF (stated); MAF-shaped curve 0x8DE2 changes a run when scaled; bench: 8 ch once per cycle | FACT | MS, SCAN, SW |
| Transmission | automatic (all four) | FACT | MS, MX, MC |
| Part no. / module | A9P = E9ZF-12A650-C2A, SFI-MA12A | FACT | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-9ffe @7826 sums to zero in 2 of 4; table not found in GUF1/A9T.BIN, GUF1/C3W1.BIN | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; SAW code present, off by calibration (guard at 0x2ae6, [0x9431] = 0) | FACT | IGN |
| DCL / CART | none: no CART code; only the 092F/0930 ports and a 0C80 read | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition; the A9L definition does not apply (tables 0x18 lower) | FACT | EMU, ID |

#### v3-deefb6378bb5f0a9

**GUFA**, EEC-IV, 2 images: `eec-iv/eecanalyzer/GUFA/8LD.BIN`, `eec-iv/eecanalyzer/GUFA/A9S.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | GUFA | FACT | MS, CT, MC, XA |
| Catch codes | 8LD, A9S | FACT | MC, XA |
| Vehicle | Ford Mustang GT 5.0 (Fox body), MAF, California emissions | FACT | MS, MC |
| Years | 88-93 [MC][XA] \| 1989-93 [CT] | CONFLICT | MC, XA, CT |
| Market | US (California) | FACT | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0 | FACT | CT, MC |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF (stated); MAF-shaped curve 0x8DE2 changes a run when scaled; bench: 8 ch once per cycle | FACT | MS, SCAN, SW |
| Transmission | A9S manual; 8LD UNKNOWN | FACT | MC |
| Part no. / module | 8LD = E8ZF-12A650-D2B; A9S = E9ZF-12A650-D2A | FACT | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | table not found in GUFA/8LD.BIN; 2000-9ffe @7858 sums to zero in 1 of 2 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; SAW code present, off by calibration ([0x9435] = 0) | FACT | IGN |
| DCL / CART | none: no CART code; only the 092F/0930 ports and a 0C80 read | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition; the A9L definition does not apply (tables 0x14 lower) | FACT | EMU, ID |

### Mustang 5.0 speed density, 1987-88 (DC, LUX0)

#### v3-3f861e08d444d8b5

**DC**, EEC-IV, 3 images: `eec-iv/eecanalyzer/DC/DC.BIN`, `eec-iv/eecanalyzer/DC/DE.bin`, `eec-iv/eecanalyzer/LUX0/DE.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | DC [MS] \| SD8788 [CT] | CONFLICT | MS, CT |
| Catch codes | DC, DE (LUX0/DE.BIN is the same bytes as DC/DE.bin) | FACT | MS, ID |
| Vehicle | Ford Mustang 5.0 | FACT | MS, CT |
| Years | 1987 | FACT | MS, CT |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0 | FACT | MS, CT |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | speed density: no MAF-shaped curve in the ROM, and CoreTuning files DE under SD8788; bench: 8 ch once per cycle | INFERENCE | SCAN, CT, SW |
| Transmission | UNKNOWN | UNKNOWN | MS, CT |
| Part no. / module | UNKNOWN | UNKNOWN | XA, MC |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (32 KB x2, 56 KB x1 image) | FACT | CAT, T |
| Checksum | 2000-9ffe @7c9a sums to zero in 3 of 3 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | CART code present, switched off by calibration (0x95C6 = 0); the 2400-baud CART byte store to 0929 is skipped; 092F used | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- Cylinders from a static PIPsC read (ldzbw R30,[Rf0+5] at 0x3d11, [0x8e05] = 8) [IGN].
- [IGN] and [DCL] still give this strategy's vehicle as UNKNOWN; [MS] and [CT] now name it.

#### v3-ee58d488cb77e8e7

**LUX0**, EEC-IV, 3 images: `eec-iv/eecanalyzer/LUX0/DA1.BIN`, `eec-iv/eecanalyzer/LUX0/DB1.BIN`, `eec-iv/mercury64/KID2/DA1.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | LUX0 [MS][T] \| SD8788 [CT] \| 'Unknown' [MC] | CONFLICT | MS, T, CT, MC |
| Catch codes | DA1, DB1 (mercury64/KID2/DA1.bin is a third DA1 file) | FACT | T, MC, CT |
| Vehicle | Ford Mustang GT 5.0, speed density | FACT | MS, MC |
| Years | DA1 1987 [MC][CT]; DB1 1988 [MC] \| 1987 [CT] | CONFLICT | MC, CT |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0 | FACT | MS, MC |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | speed density (stated; no MAF-shaped curve in the ROM agrees); bench: 8 ch once per cycle | FACT | MS, MC, SCAN, SW |
| Transmission | manual (both) | FACT | MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA, MC |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (32 KB x1, 56 KB x2 image) | FACT | CAT, T |
| Checksum | table not found in LUX0/DA1.BIN; 2000-9ffe @7cd8 sums to zero in 2 of 3 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | CART code present, switched off by calibration (0x95C6 = 0); 092F used | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

### 1994-95 CBAZA and CBAZ0

#### v3-55916edcdf4a3345

**CBAZA**, EEC-IV, 9 images: `eec-iv/eecanalyzer/CBAZA/FCL0.BIN`, `eec-iv/eecanalyzer/CBAZA/J4J1.BIN`, `eec-iv/eecanalyzer/CBAZA/L4C1.BIN`, `eec-iv/eecanalyzer/CBAZA/S4M1.BIN`, `eec-iv/eecanalyzer/CBAZA/T4M0.BIN`, `eec-iv/eecanalyzer/CBAZA/U4P0.BIN`, `eec-iv/eecanalyzer/CBAZA/W4H0.BIN`, `eec-iv/eecanalyzer/CBAZA/ZA0.BIN`, `eec-iv/mercury64/KID2/T4M02.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | CBAZA | FACT | MS, MX, CT |
| Catch codes | FCL0, J4J1, L4C1, S4M1, T4M0, U4P0, W4H0, ZA0 (mercury64/KID2/T4M02.bin is a further T4M0-named file) | FACT | CT |
| Vehicle | Ford Mustang 5.0 (SN95), including the 1995 Cobra (J4J1); per CoreTuning FCL0 is a truck 5.0 and ZA0 a Mustang 5.8 | FACT | MS, MX, CT, XA, MC |
| Years | 1994-95 | FACT | MS, CT |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0; ZA0 5.8 | FACT | CT |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF: MAF-shaped curve 0xD8FE changes a run when scaled; bench injectors: 8 ch once per cycle | INFERENCE | SCAN, SW |
| Transmission | T4M0 'Automatic (EOD)' (one source); others UNKNOWN | FACT | MC |
| Part no. / module | J4J1 = F4ZF-12A650-JB, SMD-333 | FACT | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-fffc @4194 sums to zero in 7 of 9; table not found in CBAZA/J4J1.BIN, mercury64/KID2/T4M02.bin | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch8; no SAW code | INFERENCE | IGN |
| DCL / CART | 9600 group: DCL on; Go CART CCR 0x92 at 58a1; config byte [Rf6+e3] (ZA0 0xE757 = 0x06) | FACT | DCL |
| DUCE | used (0940-096E) | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- ZA0 at 5.8 L is the 1995 Cobra R (INFERENCE, general knowledge) [GK].
- [MC] years for U4P0 and W4H0 (1994-1996, 1994-1997) look like spreadsheet fill.

#### v3-0435285a9faae0be

**CBAZ0**, EEC-IV, 1 image: `eec-iv/eecanalyzer/CBAZ0/HUG2.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | CBAZ0 | FACT | CT, MC, MS |
| Catch codes | HUG2 | FACT | CT, MC |
| Vehicle | Ford truck 5.0 | FACT | CT, MS |
| Years | 1994-95 | FACT | CT, MS |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0 | FACT | CT |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF: MAF-shaped curve 0xD8FE changes a run when scaled; bench injectors: 8 ch once per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | CT, MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-fffc @418a sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch8; no SAW code; built for a 2.0 µs tick (clock constants x1.2) | INFERENCE | IGN, ID |
| DCL / CART | 9600 group: DCL on; Go CART CCR 0x92 at 5897 | FACT | DCL |
| DUCE | used (0940-096E) | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition; built for a 2.0 µs tick, the emulator runs a fixed 2.4 µs tick, so its timing reads x1.2 | FACT | EMU, ID |

- The same reached code as P5X0 with the clock constants scaled [ID].

#### v3-a8fe93d3d6716fab

**CBAZ0**, EEC-IV, 1 image: `eec-iv/eecanalyzer/CBAZ0/P5X0.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | CBAZ0 | FACT | CT, MC |
| Catch codes | P5X0 | FACT | CT, MC |
| Vehicle | 'Truck, 5.0L' [CT] \| 6 cylinders in the ROM [IGN]; the '3.8L Thunderbirds' half of the CBAZ0 line [MS] fits the ROM (INFERENCE) | CONFLICT | CT, IGN, MS |
| Years | 1994-95 | FACT | CT, MS |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0 [CT] \| 3.8 by the 6-cylinder ROM and [MS] (INFERENCE) | CONFLICT | CT, MS, IGN |
| Cylinders | 6 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | CT |
| Fuel metering | MAF: MAF-shaped curve 0xD8FE changes a run when scaled; bench injectors: 6 ch once per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | CT, MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-fffc @418a sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch8; no SAW code | INFERENCE | IGN |
| DCL / CART | 9600 group: DCL on; Go CART CCR 0x92 at 5897 | FACT | DCL |
| DUCE | used (0940-096E) | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- The same reached code as HUG2 with clock constants x1/1.2 [ID].

### Thunderbird, Cougar and Mark VIII

#### v3-e708e5b1cf7b8d36

**CZAW0**, EEC-IV, 1 image: `eec-iv/eecanalyzer/CZAW0/T4J1.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | CZAW0 | FACT | MS, CT, MC |
| Catch codes | T4J1 | FACT | CT, MC |
| Vehicle | Ford Thunderbird 3.8 | FACT | MS, CT |
| Years | 1994-95 [MS]; 1995 [CT] | FACT | MS, CT |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 3.8 | FACT | MS, CT |
| Cylinders | 6 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | MC, CT |
| Fuel metering | MAF: MAF-shaped curve 0xD9A6 changes a run when scaled; bench injectors: 6 ch once per cycle (sequential, INFERENCE [SOF]) | INFERENCE | SCAN, SW, SOF |
| Transmission | UNKNOWN | UNKNOWN | CT, MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-fffc @4202 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | EDIS-6: SAW on HSO ch8, table 0x545a; no type guard found | FACT | IGN |
| DCL / CART | 9600 group: DCL on; Go CART CCR 0x92 at 5bb0 | FACT | DCL |
| DUCE | used (0940-096E) | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition; native EDIS-6 with no plant profile; stand-in strategy in emulator/definitions/builds/t4j1-on-boa.toml, which the loader still refuses | FACT | EMU, BLD |

- [IGN] still gives this strategy's vehicle as UNKNOWN; [MS] and [CT] name it.
- It is the engine-physics stand-in for the Mondeo and the BOA [SOF].

#### v3-8c36ca25459ce942

**CZAW0**, EEC-IV, 1 image: `eec-iv/eecanalyzer/CZAW0/W4D2.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | CZAW0 | FACT | CT, MC |
| Catch codes | W4D2 | FACT | CT, MC |
| Vehicle | Ford Thunderbird 3.8 ('T-Bird SC 3.8L' [MC]) | FACT | CT, MC |
| Years | 1995 | FACT | CT |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 3.8 | FACT | CT, MC |
| Cylinders | 6 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | supercharged (SC) | INFERENCE | MC |
| Fuel metering | MAF: MAF-shaped curve 0xD9A6 changes a run when scaled; bench injectors: 6 ch once per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | CT, MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-fffc @4202 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | EDIS-6: SAW on HSO ch8; built for a 2.0 µs tick | FACT | IGN |
| DCL / CART | 9600 group: DCL on; Go CART CCR 0x92 at 5bb0 | FACT | DCL |
| DUCE | used (0940-096E) | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition; native EDIS-6 with no plant profile; built for a 2.0 µs tick, the emulator runs a fixed 2.4 µs tick, so its timing reads x1.2 | FACT | EMU, ID |

- The same reached code as T4J1 with constants x1.2 [ID].

#### v3-ca4773389794ee78

**CZAJL**, EEC-IV, 1 image: `eec-iv/eecanalyzer/CZAJL/DZA1.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | CZAJL | FACT | MS, CT, MC |
| Catch codes | DZA1 | FACT | CT, MC |
| Vehicle | Lincoln Mark VIII | FACT | MS, CT |
| Years | 1994 | FACT | CT |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 4.6 | FACT | CT |
| Cylinders | 8 | FACT | IGN |
| Valves | 4 per cylinder (DOHC) | INFERENCE | GK |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF: MAF-shaped curve 0xD814 changes a run when scaled; bench injectors: 8 ch once per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | CT, MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-fffc @3a2a sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | EDIS-8: SAW on HSO ch8, +2048 µs adder on ([0xe886] = 1); built for a 2.0 µs tick | FACT | IGN |
| DCL / CART | on; starts in CART mode (CCR 0x90 at 2152; cal byte 0xE61D = 0x03); Go CART 0x9292 at 5202; the only DCL image with no 2400-baud handshake first | FACT | DCL |
| DUCE | used (0940+) | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition; native EDIS-8 with no plant profile; built for a 2.0 µs tick, the emulator runs a fixed 2.4 µs tick, so its timing reads x1.2 | FACT | EMU, ID |

- [IGN] still gives this strategy's vehicle as UNKNOWN; [MS] and [CT] name it.

#### v3-33f9f62467cc28fe

**GURE**, EEC-IV, 2 images: `eec-iv/eecanalyzer/GURE/C0S.BIN`, `eec-iv/eecanalyzer/GURE/L0E1.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | GURE | FACT | MS, CT, MC |
| Catch codes | C0S, L0E1 (the lists print COS/LOE1 with a letter O) | INFERENCE | MC, CT |
| Vehicle | Ford Thunderbird / Mercury Cougar 3.8 ('T-Bird SC 3.8L' [MC]) | FACT | MS, CT, MC |
| Years | '89/90 [MS] \| 1989-93 [CT] | CONFLICT | MS, CT |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 3.8 | FACT | MS, CT |
| Cylinders | 6 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | supercharged (Super Coupe) | INFERENCE | MC |
| Fuel metering | MAF: MAF-shaped curve 0x8CCC changes a run when scaled; bench injectors: 6 ch once per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | CT, MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-9ffe @2f3e sums to zero in 2 of 2 | FACT | CAT, RD |
| Ignition | TFI-type: SPOUT on HSO ch5 (about 71 % high at 2/rev); SAW guard cmpb R0,[Rf8+15] at 0x4558, [0x920f] = 0 | FACT | IGN |
| DCL / CART | none: no CART code; only the 092F/0930 ports and a 0C80 read | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- [IGN] still gives this strategy's vehicle as UNKNOWN; [MS], [CT] and [MC] name it.

#### v3-9ea98c2db532ca13

**GSALC**, EEC-IV, 2 images: `eec-iv/eecanalyzer/GSALC/E1X.bin`, `eec-iv/eecanalyzer/GSALC/W1M.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | GSALC | FACT | MS, CT, MC |
| Catch codes | E1X, W1M | FACT | CT, MC |
| Vehicle | Ford Thunderbird: E1X 5.0; W1M 3.8 ('T-Bird SC 3.8L' [MC]) | FACT | MS, CT, MC |
| Years | 1991 | FACT | MS |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | E1X 5.0; W1M 3.8 | FACT | CT, MC |
| Cylinders | E1X 8; W1M 6 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | E1X naturally aspirated; W1M supercharged (SC) | INFERENCE | MC, GK |
| Fuel metering | MAF: MAF-shaped curve 0xB860 changes a run when scaled; bench injectors: E1X 8 ch, W1M 6 ch, once per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | CT, MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @3bf8 sums to zero in 1 of 2; table not found in GSALC/W1M.BIN | FACT | CAT, RD |
| Ignition | SPOUT on HSO ch8; type byte [0xc5c8] = 1 (E1X), 3 (W1M); SAW path present, off | FACT | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 53af | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

#### v3-11d333f802d69ea9

**GSALI**, EEC-IV, 7 images: `eec-iv/eecanalyzer/GSALI/M2Y.BIN`, `eec-iv/eecanalyzer/GSALI/X1A2.BIN`, `eec-iv/eecanalyzer/GSALI/X2P.bin`, `eec-iv/eecanalyzer/GSALI/Z1Z2.bin`, `eec-iv/mercury64/KID2/GSALI_M2Y.BIN`, `eec-iv/mercury64/KID2/GSALI_X2P.bin`, `eec-iv/mercury64/KID2/GSALI_Z1Z2.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | GSALI | FACT | MS, CT, MC |
| Catch codes | M2Y, X1A2, X2P, Z1Z2 (mercury64/KID2/GSALI_* equal the eecanalyzer M2Y, X2P and Z1Z2 except the last word at 0xDFFE-0xDFFF, where KID2 has a value (90 1E; X2P A4 13) and eecanalyzer has FF FF; eecanalyzer X2P.bin also has 16 extra trailing bytes [ROM]) | FACT | CT, MC, ID, ROM |
| Vehicle | Ford Thunderbird 3.8 (M2Y, X1A2, Z1Z2 'T-Bird SC 3.8L' [MC]) and 5.0 (X2P); X2P model in conflict: 'T_Bird, 5.0L' [CT] vs 'Cougar XR7' [MC] | FACT | MS, CT, MC |
| Years | 1992-93 | FACT | MS |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 3.8; X2P 5.0 | FACT | CT, MC |
| Cylinders | 6; X2P 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | 3.8 calibrations supercharged (SC); X2P naturally aspirated | INFERENCE | MC, GK |
| Fuel metering | MAF: MAF-shaped curve 0xBA60 changes a run when scaled; bench injectors: 6 ch once per cycle, X2P 8 ch | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | CT, MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB x6, 56 KB+16 B x1 image) | FACT | CAT, T |
| Checksum | 2000-dffe @3cec sums to zero in 7 of 7 | FACT | CAT, RD |
| Ignition | SPOUT on HSO ch8; type byte [0xc862] = 3 (X2P 1); SAW path gated at 0x604c | FACT | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 54ce | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- GSALI/X1A2 is 16 bytes longer than 56 KB (catalogue flag 'nonstandard-size') [CAT].

### F-series, Lightning and other trucks

#### v3-c5684ca947e5b3b6

**AHACB**, EEC-IV, 3 images: `eec-iv/eecanalyzer/AHACB/HOG0.bin`, `eec-iv/eecanalyzer/AHACB/VEX1.bin`, `eec-iv/eecanalyzer/VEX1/WAY1.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | AHACB [MS][CT] \| HOG0 and VEX1 as separate strategies [MC] | CONFLICT | MS, CT, MC |
| Catch codes | HOG0, VEX1, WAY1 | FACT | MS, CT |
| Vehicle | Ford truck 5.0/5.8 [CT]; per image: VEX1 and WAY1 'F-150 Lightning' [MC], WAY1 'Truck, 5.0L, 1995' [CT] | FACT | CT, MS, MC |
| Years | 1994-95 | FACT | CT, MS |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0/5.8 | FACT | CT |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF ('94-95-ish MAF trucks' for VEX1); MAF-shaped curve 0xD53A changes a run when scaled; bench: 8 ch once per cycle | FACT | MS, SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | CT, MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-fffe @36f8 sums to zero in 3 of 3 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch8; no SAW code | INFERENCE | IGN |
| DCL / CART | 9600 group: DCL on; Go CART CCR 0x92 at 4ceb | FACT | DCL |
| DUCE | used (0940-096E) | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- WAY1's model is in conflict between [MC] and [CT] (see Conflicts).

#### v3-b6cca376fa4a1c2e

**AHACB**, EEC-IV, 1 image: `eec-iv/mercury64/BIGBERTHA/BERTHA.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | AHACB (HOG0) with patched code; the folder ships AHAC2_211230.xdf | FACT | ID, M64 |
| Catch codes | BERTHA (a file name, not a catch code) | INFERENCE | GOLD |
| Vehicle | as AHACB: Ford truck 5.0/5.8 | INFERENCE | ID |
| Years | as AHACB (1994-95) | INFERENCE | ID |
| Market | US | INFERENCE | ID |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0/5.8 | INFERENCE | ID |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF: MAF-shaped curve 0xD53A changes a run when scaled; bench injectors: 8 ch once per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | ID |
| Part no. / module | UNKNOWN | UNKNOWN | ID |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-fffe @36f8 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch8; no SAW code | INFERENCE | IGN |
| DCL / CART | 9600 group: DCL on; Go CART CCR 0x92 at 4ceb; added code mirrors RAM into 0E00-15FF | FACT | DCL |
| DUCE | used (0940-096E) | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

#### v3-2ae6734fa0f25481

**AHACA**, EEC-IV, 2 images: `eec-iv/eecanalyzer/AHACA/BIO0.bin`, `eec-iv/eecanalyzer/AHACA/MOB1.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | AHACA | FACT | CT, MC |
| Catch codes | BIO0, MOB1 | FACT | CT |
| Vehicle | Ford truck 5.0/5.8 | FACT | CT |
| Years | 1994-95 | FACT | CT |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0/5.8 | FACT | CT |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF: MAF-shaped curve 0xD53A changes a run when scaled; bench injectors: 8 ch once per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | CT, MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | table not found in AHACA/BIO0.bin; 2000-fffe @36f0 sums to zero in 1 of 2 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch8; no SAW code | INFERENCE | IGN |
| DCL / CART | 9600 group: DCL on; Go CART CCR 0x92 at 4ca5 | FACT | DCL |
| DUCE | used (0940-096E) | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- [MS] lists AHACB but not AHACA; the ROM shares AHACB's MAF curve address and DCL layout.

#### v3-89c72f58c763c89a

**AHACA**, EEC-IV, 1 image: `eec-iv/eecanalyzer/AHACA/AKC0.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | AHACA | FACT | CT, MC |
| Catch codes | AKC0 | FACT | CT, MC |
| Vehicle | Ford F-150 Lightning [MC]; 'Truck, 5.0/5.8L' [CT] | FACT | MC, CT |
| Years | 1994-95 | FACT | CT |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.8 | FACT | MC |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF: MAF-shaped curve 0xD53A changes a run when scaled; bench injectors: 8 ch once per cycle | INFERENCE | SCAN, SW |
| Transmission | automatic (E4OD) | FACT | MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | table not found in AHACA/AKC0.BIN | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch8; no SAW code | INFERENCE | IGN |
| DCL / CART | 9600 group: DCL on; Go CART CCR 0x92 at 4ca5 | FACT | DCL |
| DUCE | used (0940-096E) | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- The ROM is BIO0/MOB1 with one store at 0xB464 patched [ID].

#### v3-9b7813e54acc8c1d

**LHBL0**, EEC-IV, 1 image: `eec-iv/eecanalyzer/LHBL0/C3P1.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | LHBL0 (folder; [MS] 'LHBL0 – '93/96 covers a variety of Lightnings and other trucks') \| ICY0 [MC] | CONFLICT | MS, EA, MC |
| Catch codes | C3P1 | FACT | MC |
| Vehicle | Ford F-150 Lightning 5.8 | FACT | MC, MS |
| Years | 1993-95 (chart years; the 1993-95 F-150 Lightning run agrees by general knowledge; [MC] gives C3P2 the same range, which may be spreadsheet fill) | INFERENCE | MC, GK |
| Market | US | INFERENCE | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.8 | FACT | MC |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | speed density by absence: no MAF-shaped curve in the ROM; bench injectors: ch6 twice per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | MC, CT |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @79fa sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 2417 | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- [MC] gives C3P1 a different strategy from C3P2, C3P3 and ICY1, which agrees with the two scheme-3 keys.

#### v3-cac645bb8152953a

**LHBL0**, EEC-IV, 3 images: `eec-iv/eecanalyzer/LHBL0/C3P2.bin`, `eec-iv/eecanalyzer/LHBL0/C3P3.bin`, `eec-iv/eecanalyzer/LHBL0/ICY1.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | LHBL0 (folder) \| ICY1 [MC] \| LHBH1 [CT] (for C3P3, ICY1); EEC Editor ships c3p2.def and icy1.def [MS] | CONFLICT | EA, MC, CT, MS |
| Catch codes | C3P2, C3P3, ICY1 | FACT | MC, CT |
| Vehicle | Ford F-150 Lightning 5.8 [MC]; 'Truck, 5.8L' [CT] | FACT | MC, CT |
| Years | from 1993; [MC] end years 1995/1996/1997 look like spreadsheet fill | INFERENCE | MC |
| Market | US | INFERENCE | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.8 | FACT | MC, CT |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | speed density by absence: no MAF-shaped curve in the ROM; bench injectors: ch6 twice per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | MC, CT |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @7ee4 sums to zero in 2 of 3; table not found in LHBL0/ICY1.bin | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 245a | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

#### v3-720e24152db9fbc4

**LHBL1**, EEC-IV, 1 image: `eec-iv/eecanalyzer/LHBL1/P2Y0.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | LHBL1 | FACT | MS |
| Catch codes | P2Y0 | FACT | MS |
| Vehicle | Ford truck; model UNKNOWN | FACT | MS |
| Years | UNKNOWN | UNKNOWN | MS, MC, CT |
| Market | US | INFERENCE | MS |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | UNKNOWN | UNKNOWN | MS, MC, CT |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | MS |
| Fuel metering | speed density by absence: no MAF-shaped curve in the ROM; bench injectors: ch6 once per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | MS |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @7f8a sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 245a | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- EEC Editor lists p2y0.def as 'edit AND datalog' [MS].

#### v3-d9f7c296a88b958c

**LHBL2**, EEC-IV, 2 images: `eec-iv/eecanalyzer/LHBL2/ALT0.bin`, `eec-iv/mercury64/KID2/LHBL0.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | LHBL2 [MS] \| LHBL0 [MC] (and the mercury64 file name) \| LHBL3 [CT] | CONFLICT | MS, MC, CT |
| Catch codes | ALT0 (mercury64/KID2/LHBL0.bin is a second image) | FACT | MS |
| Vehicle | Ford truck 5.0/5.8 | FACT | CT, MS |
| Years | 1994-95 | FACT | CT |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0/5.8 | FACT | CT |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | speed density by absence: no MAF-shaped curve in the ROM; bench injectors: ALT0 ch6 once per cycle; LHBL0.bin ch6 twice per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | CT, MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @7fd0 sums to zero in 2 of 2 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 245e | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

#### v3-46736244e581e1d4

**UNKNOWN (A1C)**, EEC-IV, 1 image: `eec-iv/mercury64/KID2/A1C.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN ([MC] 'Unknown') | UNKNOWN | MC |
| Catch codes | A1C | FACT | MC |
| Vehicle | Ford F-150 5.0 | FACT | MC |
| Years | 1991 | FACT | MC |
| Market | US | INFERENCE | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0 | FACT | MC |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | speed density by absence: no MAF-shaped curve (the 12-point curve at 0xB342 that passes the shape test is searched with an RPM-type input); bench injectors: ch6 once per cycle | INFERENCE | SCAN, SW |
| Transmission | automatic (E4OD) | FACT | MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-bffe @937e sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5 (50 % duty); no SAW code | INFERENCE | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 23bd | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- mercury64 KID2 image.

### Ranger and Explorer

#### v3-58665f2f230dd1ef

**ANY1**, EEC-IV, 8 images: `eec-iv/eecanalyzer/ANY1/ANY1.bin`, `eec-iv/eecanalyzer/ANY1/GUM0.bin`, `eec-iv/eecanalyzer/ANY1/HAG0.bin`, `eec-iv/eecanalyzer/ANY1/KIP0.bin`, `eec-iv/eecanalyzer/ANY1/LAG0.bin`, `eec-iv/eecanalyzer/ANY1/M3Y.bin`, `eec-iv/eecanalyzer/ANY1/NAP2.bin`, `eec-iv/eecanalyzer/ANY1/RAT1.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | ANY1 [MS] \| RANG [CT] \| W2E1 [MC] (GUM0, HAG0 under 'kip0' [MC]) | CONFLICT | MS, CT, MC |
| Catch codes | ANY1, GUM0, HAG0, KIP0, LAG0, M3Y, NAP2, RAT1 | FACT | CT, MC |
| Vehicle | Ford Explorer and Ranger 4.0 | FACT | MS, MC, CT |
| Years | 1993-94 [MS]; 1993 [CT] | FACT | MS, CT |
| Market | US | INFERENCE | CT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 4.0 | FACT | MS, MC, CT |
| Cylinders | 6 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF: MAF-shaped curve 0xC02A changes a run when scaled; bench injectors: two bank-fire channels (ch6, ch7 twice per cycle) | INFERENCE | SCAN, SW, IGN |
| Transmission | UNKNOWN | UNKNOWN | CT, MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @3848 sums to zero in 8 of 8 | FACT | CAT, RD |
| Ignition | EDIS-6: type byte [0xd712] = 4 in all 8; SAW on HSO ch5 (shares the SPOUT channel) | FACT | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 4d86 | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition; native EDIS-6 with no plant profile | FACT | EMU, ID |

- [IGN] still gives this strategy's vehicle as UNKNOWN; [MS], [MC] and [CT] name it.
- Engine family: Cologne OHV V6 (INFERENCE, general knowledge) [GK].

#### v3-b35a69675b64be0f

**UNKNOWN (X1L)**, EEC-IV, 1 image: `eec-iv/openeec-X1L/X1L.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN ([MC] 'Unknown') | UNKNOWN | MC, CT |
| Catch codes | X1L (the OpenEEC repository name) | INFERENCE | OE-X1L, RD |
| Vehicle | Ford Ranger 3.0 | FACT | OE-X1L, RD |
| Years | 1991 | FACT | OE-X1L |
| Market | US | INFERENCE | OE-X1L |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 3.0 | FACT | OE-X1L |
| Cylinders | 6 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | 'Alpha-N Strategy' [OE-X1L] \| MAF-shaped curve 0x9A2A (29 pts) changes a run when scaled [SCAN]; bench injectors: ch6, ch7 twice per cycle | CONFLICT | OE-X1L, SCAN, SW |
| Transmission | manual | FACT | OE-X1L |
| Part no. / module | module EFI-MA35G | FACT | OE-X1L |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-bffe @2de6 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | SPOUT on HSO ch5; type byte [0xafea] = 1 | FACT | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 4108; CART traffic decoded in cart-register-map.md | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

#### v3-ec0c42cf39c51f50

**UNKNOWN (M0M2)**, EEC-IV, 1 image: `eec-iv/openeec-M0M2/M0M2.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN | UNKNOWN | MC, CT |
| Catch codes | M0M2 (OpenEEC name; not the MOM2/AJAQ4 code in [MC] and [CT]) | INFERENCE | OE-M0M2, MC, CT |
| Vehicle | Ford Ranger | FACT | OE-M0M2, RD |
| Years | 1990 | FACT | OE-M0M2 |
| Market | US | INFERENCE | OE-M0M2 |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 2.3 | INFERENCE | OE-M0M2 |
| Cylinders | 4 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF ('California' MAF Strategy); MAF-shaped curve 0x9A2A changes a run when scaled; bench injectors: ch6, ch7 twice per cycle | FACT | OE-M0M2, SCAN, SW |
| Transmission | manual | FACT | OE-M0M2 |
| Part no. / module | module EFI-MA35C | FACT | OE-M0M2 |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | table not found in openeec-M0M2/M0M2.bin | FACT | CAT, RD |
| Ignition | SPOUT on HSO ch5; type byte [0xaf30] = 2; setting it to 4 gives SAW on ch5 (tested); dual plug | FACT | IGN, OE-M0M2 |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 4194 | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- 2.3 L is inferred from 'Dual plug' in the README (the twin-plug 2.3) [OE-M0M2].
- [MC] 'MOM2' (letter O, strategy AJAQ4, 'Ranger 3.0L') and [CT] 'MOM2' (AJAQ4, 'Ranger, 2.3L, 1996') are a different code (INFERENCE).

#### v3-ecd7f4b6e1648050

**UNKNOWN (8SD)**, EEC-IV, 1 image: `eec-iv/openeec-SD8A/8SD.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN (EFI-SD8A is the module type; [MC] 'Unknown') | UNKNOWN | OE-SD8A, MC |
| Catch codes | 8SD (file name) | INFERENCE | GOLD |
| Vehicle | Ford Ranger 2.3 | FACT | OE-SD8A, RD |
| Years | 1988 | FACT | OE-SD8A |
| Market | US | INFERENCE | OE-SD8A |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 2.3 (the README gives it on the transmission line: 'Manual Transmission 2.3') | FACT | OE-SD8A |
| Cylinders | 4 (from the README's '2.3'; the ROM has no RPM-constant table, so PIPsC was not read) | INFERENCE | OE-SD8A, IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | speed density ('Speed Density Strategy'; no MAF-shaped curve in the ROM agrees); bench injectors: ch6, ch7 twice per cycle | FACT | OE-SD8A, SCAN, SW |
| Transmission | manual | FACT | OE-SD8A |
| Part no. / module | module EFI-SD8A | FACT | OE-SD8A |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-5ffe @5868 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: 'Single plug, distributor fired'; SPOUT on HSO ch5; no SAW code | FACT | OE-SD8A, IGN |
| DCL / CART | none: no CART code and no window access | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

### 2.3 four-cylinder Mustang, Thunderbird and Merkur

#### v3-b5616035f5355688

**C1A1**, EEC-IV, 2 images: `eec-iv/eecanalyzer/C1A1/C1A1.bin`, `eec-iv/eecanalyzer/C1A1/D1L1.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | C1A1 | FACT | MS |
| Catch codes | C1A1, D1L1 | FACT | MS, XA |
| Vehicle | Ford Mustang 2.3 | FACT | MS, XA |
| Years | 1992-93 | FACT | MS |
| Market | US | INFERENCE | MS |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 2.3 | FACT | MS, XA |
| Cylinders | 4 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF: MAF-shaped curve 0xC02A changes a run when scaled; bench injectors: ch6, ch7 twice per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | XA |
| Part no. / module | D1L1 = F1ZF-12A650-BB | FACT | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @37e0 sums to zero in 2 of 2 | FACT | CAT, RD |
| Ignition | SPOUT on HSO ch5; type byte [0xd6d8] = 2; setting it to 4 gives SAW on ch5 (tested) | FACT | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 4d1c | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- [IGN] still gives this strategy's vehicle as UNKNOWN; [MS] and [XA] name it.

#### v3-a6b72125109aee48

**T23B**, EEC-IV, 4 images: `eec-iv/eecanalyzer/LA3/8UA.BIN`, `eec-iv/eecanalyzer/LA3/LA3.BIN`, `eec-iv/eecanalyzer/LA3/LB3.BIN`, `eec-iv/openeec-LA3/la3.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | T23B [MC] (TunerPro T23B.xdf 'LA3/LB3 2.3 Turbo' [T]); [MS] 'LA3 (? check)' | FACT | MC, T, MS |
| Catch codes | LA3, 8UA, LB3 (openeec la3 is a fourth LA3 file) | FACT | MC |
| Vehicle | Ford Thunderbird 2.3 turbo [OE-LA3] (Turbo Coupe by general knowledge, INFERENCE [GK]); LA3 also 'Merkur, T-Bird' [MC]; 8UA 'T23B, T-Bird, 2.3L Turbo' [MC] | FACT | OE-LA3, MC, GK |
| Years | LA3 1988 [OE-LA3]; 8UA and LB3 UNKNOWN (no year in [MC]); the strategy is 1988 by INFERENCE | INFERENCE | OE-LA3, MC |
| Market | US | INFERENCE | OE-LA3 |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 2.3 | FACT | OE-LA3, MC |
| Cylinders | 4 (a 2.3 turbo four by general knowledge; the ROM has no RPM-constant table, so PIPsC was not read) | INFERENCE | GK, IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | turbocharged | FACT | OE-LA3, T |
| Fuel metering | vane air meter ('VAF/VAM Strategy'); an airflow-type curve at 0x3038 did not change a 3 s run when scaled; bench injectors: ch6 twice per cycle | FACT | OE-LA3, SCAN, SW, IATN |
| Transmission | LA3 manual [OE-LA3]; 8UA and LB3 UNKNOWN (no transmission in [MC]) | FACT | OE-LA3, MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA, MC |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (32 KB image) | FACT | CAT, T |
| Checksum | table not found; no FF FA stub / vector rule fails in LA3/8UA.BIN, LA3/LA3.BIN, LA3/LB3.BIN, openeec-LA3/la3.bin | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code and no window access | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D table discovery only (no 1-D cursor); no plant, self-test decode or definition | FACT | EMU, ID |

- The ROM has no RPM-constant table, so PIPsC was not read [IGN]. The README gives the displacement, not a cylinder count; 4 cylinders is general knowledge for the 2.3 turbo.
- The OpenEEC README describes only the la3 image; its year, transmission and vehicle are not carried over to 8UA and LB3.
- All four images are 32 KB and fail the catalogue's FF FA stub / vector rule [CAT].

#### v3-76248ade5032fa86

**LA3 family**, EEC-IV, 1 image: `eec-iv/eecanalyzer/LA3/LA3_MAF.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | LA3 family (T23B) with changed code (15 instructions changed) | INFERENCE | ID, MC |
| Catch codes | LA3_MAF (file name) | INFERENCE | GOLD |
| Vehicle | as LA3: Thunderbird / Merkur 2.3 turbo | INFERENCE | ID |
| Years | as LA3 | INFERENCE | ID |
| Market | US | INFERENCE | ID |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 2.3 | INFERENCE | ID |
| Cylinders | 4 | INFERENCE | ID, RD |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | turbocharged | INFERENCE | ID |
| Fuel metering | MAF conversion by the file name; a curve at 0x7800 (27 pts, X up to 0xBA80) did not change a 3 s run when scaled; bench injectors: ch6 twice per cycle | INFERENCE | GOLD, SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | ID |
| Part no. / module | UNKNOWN | UNKNOWN | ID |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | table not found in LA3/LA3_MAF.BIN | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code and no window access | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D table discovery only (no 1-D cursor); no plant, self-test decode or definition | FACT | EMU, ID |

#### v3-179893db39600a5f

**LA3 family**, EEC-IV, 1 image: `eec-iv/mercury64/LA3_SD/LA3_SD.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | LA3 family (T23B) with different code | INFERENCE | ID, MC |
| Catch codes | LA3_SD (file name) | INFERENCE | GOLD |
| Vehicle | as LA3: Thunderbird / Merkur 2.3 turbo | INFERENCE | ID |
| Years | as LA3 | INFERENCE | ID |
| Market | US | INFERENCE | ID |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 2.3 | INFERENCE | ID |
| Cylinders | 4 | INFERENCE | ID, RD |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | turbocharged | INFERENCE | ID |
| Fuel metering | speed density by the file name; no airflow-type curve at all; bench injectors: ch6 twice per cycle | INFERENCE | GOLD, SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | ID |
| Part no. / module | UNKNOWN | UNKNOWN | ID |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | table not found in mercury64/LA3_SD/LA3_SD.bin | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code and no window access | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D table discovery only (no 1-D cursor); no plant, self-test decode or definition | FACT | EMU, ID |

#### v3-2604f6ff6d7d381a

**UNKNOWN (LA)**, EEC-IV, 1 image: `eec-iv/eecanalyzer/LA/LA.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN ([MS] 'LA (? check)'; [MC] has LA2 under T23C but no LA) | UNKNOWN | MS, MC |
| Catch codes | LA (file name) | INFERENCE | GOLD |
| Vehicle | UNKNOWN | UNKNOWN | MS, MC, CT |
| Years | UNKNOWN | UNKNOWN | MC |
| Market | UNKNOWN | UNKNOWN | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | UNKNOWN | UNKNOWN | MC |
| Cylinders | UNKNOWN (no RPM-constant table) | UNKNOWN | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | MC |
| Fuel metering | air meter of UNKNOWN type: an airflow-type curve at 0x3032 (24 pts, as LA3's) changes a run when scaled; bench injectors: ch6 4x per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | table not found in LA/LA.BIN | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code and no window access | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D table discovery only (no 1-D cursor); no plant, self-test decode or definition | FACT | EMU, ID |

- Weak INFERENCE: the same family as LA2 ('Merkur, T-Bird 2.3L Turbo', strategy T23C [MC]).

#### v3-9fd45e71408d98a8

**UNKNOWN (LB2)**, EEC-IV, 1 image: `eec-iv/eecanalyzer/LB2/LB2.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN ([MC] 'Unknown'; [MS] 'LB2 (? check)') | UNKNOWN | MC, MS |
| Catch codes | LB2 | FACT | MC |
| Vehicle | Merkur / Ford Thunderbird 2.3 turbo | FACT | MC |
| Years | UNKNOWN | UNKNOWN | MC |
| Market | US | INFERENCE | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 2.3 | FACT | MC |
| Cylinders | 4 | INFERENCE | MC, IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | turbocharged | FACT | MC |
| Fuel metering | air meter of UNKNOWN type: an airflow-type curve at 0x3032 changes a run when scaled; bench injectors: ch6 4x per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | table not found in LB2/LB2.BIN | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code and no window access | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D table discovery only (no 1-D cursor); no plant, self-test decode or definition | FACT | EMU, ID |

#### v3-410aa15cbc36b89a

**T23A**, EEC-IV, 6 images: `eec-iv/eecanalyzer/PE/PC1.BIN`, `eec-iv/eecanalyzer/PE/PE.BIN`, `eec-iv/eecanalyzer/PE/PF2.BIN`, `eec-iv/eecanalyzer/PE/PF3.BIN`, `eec-iv/eecanalyzer/PE/PK.BIN`, `eec-iv/eecanalyzer/PE/PK1.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | T23A [MC]; [MS] 'PE (? check)' | FACT | MC, MS |
| Catch codes | PC1, PE, PF2, PF3, PK, PK1 | FACT | MC, XA |
| Vehicle | Ford Mustang SVO (PC1, PE, PK, PK1) and Merkur (PF2, PF3) 2.3 turbo | FACT | MC, XA |
| Years | 1984-86 (Mustang SVO codes) | FACT | XA |
| Market | US | INFERENCE | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 2.3 | FACT | MC, XA |
| Cylinders | 4 by the 2.3 turbo displacement [MC][XA] (INFERENCE; neither source gives a cylinder count) \| 8 by the code constant 0x017D7840 (INFERENCE [IGN]); the ROM has no RPM-constant table | CONFLICT | MC, XA, IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | turbocharged | FACT | MC, XA |
| Fuel metering | air meter of UNKNOWN type: an airflow-type curve at 0x2ED6 changes a run when scaled; bench injectors at 4/rev: ch6 4x, ch7 5-6x per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | MC, XA |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | table not found in PE/PC1.BIN, PE/PE.BIN, PE/PF2.BIN, PE/PF3.BIN, PE/PK.BIN, PE/PK1.BIN | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code and no window access | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D table discovery only (no 1-D cursor); no plant, self-test decode or definition | FACT | EMU, ID |

- The bench sweep ran this family at 4 PIPs/rev (the 8-cylinder reading); if it is a 4-cylinder strategy, the injector reading was taken at the wrong PIP rate.

#### v3-0fc4cf1af89a0b99

**T23A**, EEC-IV, 1 image: `eec-iv/eecanalyzer/PE/PE MAF.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | T23A (PE) with changed code (33 instructions changed) | INFERENCE | ID, MC |
| Catch codes | 'PE MAF' (file name) | INFERENCE | GOLD |
| Vehicle | as PE: Mustang SVO / Merkur 2.3 turbo | INFERENCE | ID |
| Years | as PE | INFERENCE | ID |
| Market | US | INFERENCE | ID |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 2.3 | INFERENCE | ID |
| Cylinders | as PE: 4 by the 2.3 turbo displacement [MC][XA] (INFERENCE) \| 8 by a code constant (INFERENCE [IGN]) | CONFLICT | MC, XA, IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | turbocharged | INFERENCE | ID |
| Fuel metering | MAF conversion by the file name; the 0x2ED6 curve is replaced by 29 points with X up to 0x9880, and scaling it changes a run; bench injectors: ch6 4x per cycle | INFERENCE | GOLD, SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | ID |
| Part no. / module | UNKNOWN | UNKNOWN | ID |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | table not found in PE/PE MAF.BIN | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code and no window access | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D table discovery only (no 1-D cursor); no plant, self-test decode or definition | FACT | EMU, ID |

#### v3-48fad04982ccf9a2

**T23A**, EEC-IV, 1 image: `eec-iv/eecanalyzer/PE/PE_MAF.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | T23A (PE) with changed code (23 instructions changed) | INFERENCE | ID, MC |
| Catch codes | PE_MAF (file name) | INFERENCE | GOLD |
| Vehicle | as PE: Mustang SVO / Merkur 2.3 turbo | INFERENCE | ID |
| Years | as PE | INFERENCE | ID |
| Market | US | INFERENCE | ID |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 2.3 | INFERENCE | ID |
| Cylinders | as PE: 4 by the 2.3 turbo displacement [MC][XA] (INFERENCE) \| 8 by a code constant (INFERENCE [IGN]) | CONFLICT | MC, XA, IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | turbocharged | INFERENCE | ID |
| Fuel metering | MAF conversion by the file name; the same 29-point 0x2ED6 curve as 'PE MAF', and scaling it changes a run; bench injectors: ch6 4x per cycle | INFERENCE | GOLD, SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | ID |
| Part no. / module | UNKNOWN | UNKNOWN | ID |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | table not found in PE/PE_MAF.BIN | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code and no window access | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D table discovery only (no 1-D cursor); no plant, self-test decode or definition | FACT | EMU, ID |

### Australian Falcon EEC-IV (dantob)

#### v3-c50e18b93ebbafe5

**UNKNOWN (0DDB)**, EEC-IV, 1 image: `eec-iv/dantob/0000/0DDB.56k.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN (dantob folder 0000) | UNKNOWN | DT |
| Catch codes | 0DDB | INFERENCE | DT |
| Vehicle | Ford Falcon (Australia); model UNKNOWN | FACT | DT, RD |
| Years | UNKNOWN | UNKNOWN | FM, TI |
| Market | Australia | FACT | DT, RD |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | UNKNOWN | UNKNOWN | FM, TI |
| Cylinders | 6 | INFERENCE | DT |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | DT |
| Fuel metering | speed density by absence: no MAF-shaped curve; bench: ch6 and ch7 each pulse once per PIP (whether these are injectors is UNKNOWN) | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | FM, TI |
| Part no. / module | UNKNOWN | UNKNOWN | FM, TI |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-9ffe @61d8 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code; only the 092F/0930 ports and a 0C80 read | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- Six cylinders because the dantob repository describes itself as for 6-cylinder Falcons [DT].
- Not in [FM] or [TI]; the neighbouring codes 0DDA and 0DDC are not evidence.

#### v3-ab46879191442a0f

**87DA**, EEC-IV, 2 images: `eec-iv/dantob/87DA/7DAC.56k.bin`, `eec-iv/dantob/87DA/7DBC.56k.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | 87DA (dantob folder name) | INFERENCE | DT |
| Catch codes | 7DAC, 7DBC | FACT | FM, TI |
| Vehicle | Ford Falcon EA (7DAC: EA wagon 'S Pack'; 7DBC: EA) | FACT | FM, TI |
| Years | UNKNOWN | UNKNOWN | FM, TI |
| Market | Australia | FACT | DT, TI |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 3.9 | FACT | FM |
| Cylinders | 6 | FACT | TI |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | FM |
| Fuel metering | MPFI, speed density: dantob names Volumetric_Efficiency_Table at 0x7234 and Scaler_for_MAP at 0x71BE, rows = MAP; no MAF-shaped curve in the ROM | FACT | FM, DT, SCAN |
| Transmission | 7DAC manual; 7DBC automatic | FACT | FM, TI |
| Part no. / module | UNKNOWN | UNKNOWN | FM, TI |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-9ffe @60e8 sums to zero in 2 of 2 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code; only the 092F/0930 ports and a 0C80 read | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- 7DAC.56k.bin was rebuilt from the 256k file because the 56k file is truncated [RD].
- [TI] 'EA Falcon': 6 Cyl Auto uses definition 7DBC with binary 7DBC; 6 Cyl Manual uses definition 7DBC with binary 7DAC. One shared definition agrees with one key.

#### v3-e03e313fd374ed16

**90DA**, EEC-IV, 1 image: `eec-iv/dantob/90DA/0DBF.56k.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | 90DA (dantob folder name) | INFERENCE | DT |
| Catch codes | 0DBF | FACT | FM |
| Vehicle | Ford Falcon EB 3.9 MPI (one forum list: '0DBF - EB Auto 3.9 MPI'; no second source) | INFERENCE | FM |
| Years | UNKNOWN | UNKNOWN | FM |
| Market | Australia | FACT | DT |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 3.9 (one forum list) | INFERENCE | FM |
| Cylinders | 6 | INFERENCE | DT |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | FM |
| Fuel metering | MPI; speed density by absence: no MAF-shaped curve; bench: ch6, ch7 once per cycle | INFERENCE | FM, SCAN, SW |
| Transmission | automatic (one forum list) | INFERENCE | FM |
| Part no. / module | UNKNOWN | UNKNOWN | FM |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-9ffe @6386 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code; only the 092F/0930 ports and a 0C80 read | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- The vehicle, displacement and transmission rest on one line of a forum list collected from members [FM]; [TI] has no 0DBF entry.

#### v3-e4b612dc7e7c56d2

**91DA**, EEC-IV, 3 images: `eec-iv/dantob/91DA/1DCD.56k.bin`, `eec-iv/dantob/91DA/1DKD.56k.bin`, `eec-iv/dantob/93DA/3DBC.56k.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | 91DA (dantob folder name) | INFERENCE | DT |
| Catch codes | 1DCD, 3DBC (filed under 93DA but runs this strategy [ID]); 1DKD (file name only) | FACT | FM, TI, ID |
| Vehicle | Ford Falcon EB/ED (1DCD: EB 4-speed auto; 3DBC: ED GLi/Fairmont sedan; 1DKD UNKNOWN) | FACT | FM, TI |
| Years | UNKNOWN | UNKNOWN | FM |
| Market | Australia | FACT | DT, TI |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 4.0 | INFERENCE | GK |
| Cylinders | 6 (3DBC: '6 Cyl Auto' [TI]; 1DCD and 1DKD by INFERENCE from the shared strategy) | FACT | TI |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | FM |
| Fuel metering | speed density: dantob's 3DBC directives name Volumetric_Efficiency_Table at 0x90A0 and Scaler_for_MAP at 0x89E8; no MAF-shaped curve in the ROM | FACT | DT, SCAN |
| Transmission | automatic (1DCD, 3DBC) | FACT | FM, TI |
| Part no. / module | UNKNOWN | UNKNOWN | FM |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | table not found in dantob/91DA/1DCD.56k.bin, dantob/93DA/3DBC.56k.bin; 2000-9ffe @7e38 sums to zero in 1 of 3 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5 at 50 % duty, only after the HSI7 start gate opens (a code 0x09B received on HSI7); traced and run on all four 91DA/93DA images | FACT | IGN |
| DCL / CART | none: no CART code; only the 092F/0930 ports and a 0C80 read | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | an HSI7 code receiver gates the PIP handler; its enable byte [Rf0+0x15] is non-zero in all three images (all three gate). INFERENCE: the vehicle-security (Smartlock) link; see research/06-diagnostics/pats.md section 4a | FACT | IGN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition; ignores PIP until the HSI7 code 0x09B is sent (train7=09b:11:820) or the enable byte [Rf0+0x15] is set to 0 | FACT | EMU, ID |

- The static PIPsC read gives an invalid 0x6c (base registers not yet set when read) [IGN].
- [TI] 'EB-ED Falcon': 6 Cyl Auto, definition 3DBC.

#### v3-775a72c473e8b2c1

**93DA**, EEC-IV, 1 image: `eec-iv/dantob/93DA/3DAC.56k.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | 93DA (dantob folder name) | INFERENCE | DT |
| Catch codes | 3DAC | FACT | FM, TI |
| Vehicle | Ford Falcon ED, manual [FM]; also listed as '1994 XG 4.0L Manual. with Smartlock' [FM] | FACT | FM |
| Years | 1994 (one forum list: '3DAC - 1994 ED Falcon, manual' and '3DAC - 1994 XG 4.0L Manual'; a later post in the same thread gives a stock '95 XG ute as 3DAC) | INFERENCE | FM |
| Market | Australia | FACT | DT, TI |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 4.0 | FACT | FM |
| Cylinders | 6 | FACT | TI |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | FM |
| Fuel metering | speed density by absence: no MAF-shaped curve; no bench output | INFERENCE | SCAN |
| Transmission | manual | FACT | FM, TI |
| Part no. / module | UNKNOWN | UNKNOWN | FM |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-9ffe @6296 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5 at 50 % duty, only after the HSI7 start gate opens (a code 0x09B received on HSI7); traced and run on all four 91DA/93DA images | FACT | IGN |
| DCL / CART | none: no CART code; only the 092F/0930 ports and a 0C80 read | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | Smartlock (immobiliser) listed for a 3DAC car [FM]; the ROM has an HSI7 code receiver that gates the PIP handler (enable byte [Rf0+0x15] = 0x01). INFERENCE: that receiver is the Smartlock link; see research/06-diagnostics/pats.md section 4a | FACT | FM, SPUD, IGN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition; ignores PIP until the HSI7 code 0x09B is sent (train7=09b:11:820) or the enable byte [Rf0+0x15] is set to 0 | FACT | EMU, ID |

- [TI]: '6 Cyl Manual, definition 3DAC', a definition separate from 3DBC's, which agrees with the separate keys.
- The static PIPsC read gives an invalid 0x00 (base registers not yet set when read) [IGN].

### Vehicle not identified, and P3M

#### v3-d94354c3d014a7d4

**ELK1**, EEC-IV, 1 image: `eec-iv/eecanalyzer/ELK1/U2L1.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | ELK1 (eecanalyzer folder); [MS] 'ELK1 (? – check)'; [MC] 'Unknown' | INFERENCE | EA, MS, MC |
| Catch codes | U2L1 (file name; [MS] 'U2L1 (? – check)') | INFERENCE | GOLD, MS |
| Vehicle | UNKNOWN | UNKNOWN | MS, MC, CT, XA |
| Years | UNKNOWN | UNKNOWN | MC, CT |
| Market | UNKNOWN | UNKNOWN | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | UNKNOWN | UNKNOWN | MC, CT |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | MC |
| Fuel metering | speed density by absence: no MAF-shaped curve in the ROM; bench injectors: ch6, ch7 twice per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | table not found in ELK1/U2L1.BIN | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 2417 | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

#### v3-50a1cbf89b0f2180

**VET1**, EEC-IV, 1 image: `eec-iv/eecanalyzer/VET1/VET1.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | VET1 (eecanalyzer folder; EEC Editor 'VET1.DEF (edit only)') | INFERENCE | EA, MS |
| Catch codes | VET1 (file name) | INFERENCE | GOLD |
| Vehicle | Ford Explorer | FACT | HWC |
| Years | 1994 | FACT | HWC |
| Market | US | INFERENCE | HWC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 4.0 | FACT | HWC |
| Cylinders | 6 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | MC |
| Fuel metering | MAF: MAF-shaped curve 0xBE22 changes a run when scaled; bench injectors: 6 ch once per cycle | INFERENCE | SCAN, SW |
| Transmission | automatic | FACT | HWC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @42d4 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | EDIS-6: type byte [0xc9fe] = 4; SAW on HSO ch8, table 0x5486 | FACT | IGN |
| DCL / CART | 9600 group: DCL on; Go CART CCR 0x92 at 5a2e | FACT | DCL |
| DUCE | used (0940-096E) | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition; native EDIS-6 with no plant profile | FACT | EMU, ID |

- Engine (INFERENCE): the Explorer 4.0 is the Cologne OHV V6, the same engine as ANY1 (58665f2f, 1993-94 Explorer/Ranger 4.0, bank-fire). VET1 is its sequential-injection (six channels, HSO 0-5) counterpart, so the E4 4.0 OHV engine definition (research/05-hardware-io/engine-4.0-ohv.md) should fit it.
- Engine-size clues from the definition census (INFERENCE, research/05-hardware-io/vet1-definition/): no lookup holds a displacement or injector-size constant. Load x RPM / airflow is about 0.96 of T4J1's at idle and part load, which bounds displacement only if the two airflow units match (not traced). The MAF curve tops at 2983 counts (T4J1 3556, A9L 2637), about 945 kg/h at T4J1's scale. No BP input: byte 0x0757 holds 224 (28.0 inHg at 1/8) in most runs and 210 at WOT, so it is probably a default or inferred BP.

#### v3-528b2196c5c96d8c

**VP1**, EEC-IV, 1 image: `eec-iv/eecanalyzer/VP1/VP1.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | VP1 (eecanalyzer folder; [MS] 'VP1 (? check)') | INFERENCE | EA, MS |
| Catch codes | VP1 (file name) | INFERENCE | GOLD |
| Vehicle | UNKNOWN | UNKNOWN | MS, MC, CT |
| Years | UNKNOWN | UNKNOWN | MC, CT |
| Market | UNKNOWN | UNKNOWN | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | UNKNOWN | UNKNOWN | MC, CT |
| Cylinders | 8 | INFERENCE | SW, IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | MC |
| Fuel metering | speed density by absence: no MAF-shaped curve in the ROM; bench injectors: 8 ch once per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-9ffe @682a sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code; only the 092F/0930 ports and a 0C80 read | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- Eight injector channels fire once per cycle on the bench; no PIPsC was found [SW][IGN].

#### v3-961446d3e547ee7a

**UNKNOWN (L2L)**, EEC-IV, 1 image: `eec-iv/mercury64/KID2/L2L.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN | UNKNOWN | MC, CT, XA |
| Catch codes | L2L (file name) | INFERENCE | GOLD |
| Vehicle | UNKNOWN | UNKNOWN | MC, CT, XA |
| Years | UNKNOWN | UNKNOWN | MC, CT |
| Market | UNKNOWN | UNKNOWN | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | UNKNOWN | UNKNOWN | MC, CT |
| Cylinders | UNKNOWN | UNKNOWN | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | MC |
| Fuel metering | speed density by absence: no MAF-shaped curve in the ROM; bench injectors: ch6, ch7 once per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-9ffe @7564 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code; only the 092F/0930 ports and a 0C80 read | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- One of the mercury64 KID2 images.

#### v3-7d3a056cd07a0da0

**UNKNOWN (300M)**, EEC-IV, 2 images: `eec-iv/mercury64/KID2/300M.bin`, `eec-iv/mercury64/KID2/E290.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN | UNKNOWN | MC, CT, XA |
| Catch codes | 300M, E290 (file names) | INFERENCE | GOLD |
| Vehicle | UNKNOWN | UNKNOWN | MC, CT, XA |
| Years | UNKNOWN | UNKNOWN | MC, CT |
| Market | UNKNOWN | UNKNOWN | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | UNKNOWN | UNKNOWN | MC, CT |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | MC |
| Fuel metering | speed density by absence: no MAF-shaped curve in the ROM; bench injectors: ch6, ch7 twice per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-9ffe @7966 sums to zero in 2 of 2 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | none: no CART code; only the 092F/0930 ports and a 0C80 read | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- mercury64 KID2 images.

#### v3-3d849aa6486cfac6

**BAN1**, EEC-IV, 2 images: `eec-iv/mercury64/KID2/BAN1.bin`, `eec-iv/mercury64/KID2/diff/KID2.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | BAN1 ([MC] strategy 'BAN1', no vehicle data) | FACT | MC |
| Catch codes | BAN1 [MC]; KID2 (diff/KID2.bin, a file name) | FACT | MC, GOLD |
| Vehicle | UNKNOWN | UNKNOWN | MC, CT |
| Years | UNKNOWN | UNKNOWN | MC |
| Market | UNKNOWN | UNKNOWN | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | UNKNOWN | UNKNOWN | MC |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | MC |
| Fuel metering | speed density by absence: no MAF-shaped curve in the ROM; bench injectors: ch6 twice per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @7d34 sums to zero in 2 of 2 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 241f | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- mercury64 KID2 images.

#### v3-6c2c1f41dfb491a4

**UNKNOWN (JOY0)**, EEC-IV, 1 image: `eec-iv/mercury64/KID2/JOY0.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN ([MC] 'Unknown') | UNKNOWN | MC |
| Catch codes | JOY0 | FACT | MC |
| Vehicle | UNKNOWN | UNKNOWN | MC, CT |
| Years | UNKNOWN | UNKNOWN | MC |
| Market | UNKNOWN | UNKNOWN | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | UNKNOWN | UNKNOWN | MC |
| Cylinders | 8 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | MC |
| Fuel metering | speed density by absence: no MAF-shaped curve (its 12-point curve at 0xD168 is an RPM-input function, as in A1C); bench injectors: ch6, ch7 once per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @83a4 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 2478 | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- mercury64 KID2 image.

#### v3-75ea42562a29174f

**UNKNOWN (SUB2)**, EEC-IV, 1 image: `eec-iv/mercury64/KID2/SUB2.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN | UNKNOWN | MC, CT, XA |
| Catch codes | SUB2 (file name) | INFERENCE | GOLD |
| Vehicle | UNKNOWN | UNKNOWN | MC, CT, XA |
| Years | UNKNOWN | UNKNOWN | MC |
| Market | UNKNOWN | UNKNOWN | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | UNKNOWN | UNKNOWN | MC |
| Cylinders | 6 | FACT | IGN |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | MC |
| Fuel metering | speed density by absence: no MAF-shaped curve in the ROM; bench injectors: ch6 once per cycle | INFERENCE | SCAN, SW |
| Transmission | UNKNOWN | UNKNOWN | MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @97e2 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | TFI: SPOUT on HSO ch5; no SAW code | INFERENCE | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 2417 | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | load and run: health check passes; 2-D and 1-D table discovery; no plant, self-test decode or definition | FACT | EMU, ID |

- mercury64 KID2 image.

#### v3-f2952ea2fa7fa1cd

**P3MA**, EEC-IV, 1 image: `eec-iv/mercury64/KID2/P3M.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | P3MA | FACT | MC |
| Catch codes | P3M | FACT | MC |
| Vehicle | Ford Thunderbird 5.0 | FACT | MC |
| Years | UNKNOWN | UNKNOWN | MC |
| Market | US | INFERENCE | MC |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0 | FACT | MC |
| Cylinders | UNKNOWN (not run) | UNKNOWN | EV |
| Valves | UNKNOWN | UNKNOWN | MS, MC, CT |
| Aspiration | UNKNOWN | UNKNOWN | MC |
| Fuel metering | MAF (weak): a MAF-shaped curve at 0xA570 (28 pts, X up to 5 V), static only; scaling it changes nothing because the 8065 core runs no interrupts | INFERENCE | SCAN |
| Transmission | UNKNOWN | UNKNOWN | MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8065 code in a 56 KB single-bank image | FACT | CAT, EV |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @331c sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | UNKNOWN (the 8065 core has no HSO or interrupts yet) | UNKNOWN | EV |
| DCL / CART | code present (17-entry command table at 0x493E; CCR 0x9898 store to 0F28 at 21ae-21b2); static only, not run | FACT | DCL |
| DUCE | 0F40+ window accessed (static) | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | EEC-V V1 core only: 8065 decode and banking; reaches its main loop only with the watchdog off; no 8065 interrupts, timers or HSO | FACT | EV |

- The identity verdict is Unknown (an opcode the 8061 does not have) [GOLD].
- mercury64 KID2 image.

### EEC-V (8065) groups

#### eecv-CDAN4

**CDAN4**, EEC-V, 23 images: `eec-v/eecanalyzer/CDAN4/BBS4.BIN`, `eec-v/eecanalyzer/CDAN4/CCA1.BIN`, `eec-v/eecanalyzer/CDAN4/DDX3.BIN`, `eec-v/eecanalyzer/CDAN4/DDX4.BIN`, `eec-v/eecanalyzer/CDAN4/FTE1.BIN`, `eec-v/eecanalyzer/CDAN4/GGL4.BIN`, `eec-v/eecanalyzer/CDAN4/GLS0.BIN`, `eec-v/eecanalyzer/CDAN4/HDD0.BIN`, `eec-v/eecanalyzer/CDAN4/HPP4.BIN`, `eec-v/eecanalyzer/CDAN4/HYY1.BIN`, `eec-v/eecanalyzer/CDAN4/JJT0.BIN`, `eec-v/eecanalyzer/CDAN4/JPA1.BIN`, `eec-v/eecanalyzer/CDAN4/JZP4.BIN`, `eec-v/eecanalyzer/CDAN4/KFF4.BIN`, `eec-v/eecanalyzer/CDAN4/KZA1.BIN`, `eec-v/eecanalyzer/CDAN4/LJC1.BIN`, `eec-v/eecanalyzer/CDAN4/LLX4.BIN`, `eec-v/eecanalyzer/CDAN4/NNC1.BIN`, `eec-v/eecanalyzer/CDAN4/NYC0.BIN`, `eec-v/eecanalyzer/CDAN4/PCL4.BIN`, `eec-v/eecanalyzer/CDAN4/RCX5.BIN`, `eec-v/eecanalyzer/CDAN4/SPP5.BIN`, `eec-v/eecanalyzer/CDAN4/ZXA4.BIN`.

Census grouping (FACT, [EVC][ROM]): 6828 instructions: bank 1 3052, bank 8 3776; ROMBANK 1:31, 8:12, 15:3 (identical in all 23).

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | CDAN4 (VID text CDAN4xx.HEX in all 23) | FACT | EA, ROM, MS, MX |
| Catch codes | BBS4, CCA1, DDX3, DDX4, FTE1, GGL4, GLS0, HDD0, HPP4, HYY1, JJT0, JPA1, JZP4, KFF4, KZA1, LJC1, LLX4, NNC1, NYC0, PCL4, RCX5, SPP5, ZXA4 (file names; the DDX3 file's own VID reads CDAN4C5 / F6ZFME, DDX4's calibration: see the per-catch-code table) | FACT | EA, MC, ROM |
| Vehicle | Ford Mustang (3.8 V6, GT 4.6 2V, Cobra 4.6 4V) and Ford Thunderbird / Mercury Cougar (4.6, 3.8), per catch code; the strategy also covers Crown Victoria, Grand Marquis and Town Car | FACT | FS1, CT, MX, MS, MCD |
| Years | 1996-97 | FACT | MS, MC, FS1 |
| Market | US (Federal and California emissions variants) | INFERENCE | FS1 |
| Engine code | UNKNOWN | UNKNOWN | FS1, MCD |
| Displacement (L) | 3.8 or 4.6, per catch code | FACT | FS1, CT |
| Cylinders | 6 (3.8 V6) or 8 (4.6 V8) | FACT | MCD, FS1 |
| Valves | 4.6 GT 2 per cylinder; 4.6 Cobra 4 per cylinder; 3.8 UNKNOWN | FACT | MCD |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF and sequential injection ('sequential injection for up to 8 injectors, MAF air metering', vendor text); the definition has MAF_HI_ER/MAF_LO_ER scalars | FACT | MCD, CDX |
| Transmission | manual or automatic, per catch code; '4R70W 4 speed automatic transmission or Tremec 5 speed manual' | FACT | FS1, MCD |
| Part no. / module | part numbers F6ZF-, F6PF-, F6SF-, F7ZF-, F7SF-12A650-xx; hardware ML2-334/334A (automatic GT, Cobra, 4.6 Thunderbird/Cougar), ML2-335 (manual GT), ML2-304/304A and ML2-309/309A (3.8) | FACT | FS1 |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 2 (112 KB, file order bank 1 then bank 8) | FACT | EV |
| Checksum | sums to zero under the real bank order (bank 8 2000-FFFF plus bank 1 2000-FEFF) [EV][CDX] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EV, CDX, CAT |
| Ignition | vendor text: 'EDIS coil packs backed by a 36-1 crank trigger wheel'; not yet confirmed in the ROM (open question 13) | FACT | MCD, EV |
| DCL / CART | no access to the CART control registers (class 'no') | FACT | DCL, WS |
| DUCE | DUCE/HLOS window 0F40-0F6E used | FACT | DCL, WS |
| PATS | PATS by SCP query to a separate PATS module (message 0x28, header 43 97; the module's in-frame response 7F means OK). It is switched by three code bytes, 1:8597, 1:7B2C and 8:23AC: 01 in the 15 F6ZF/F7ZF Mustang images (BBS4, CCA1, DDX3, DDX4, GGL4, HPP4, HYY1, JPA1, JZP4, KFF4, KZA1, LLX4, NNC1, PCL4, ZXA4), 00 in FTE1, GLS0, HDD0, JJT0, LJC1, NYC0, RCX5 and SPP5. When immobilised (RA4 bit 0) the injectors and fuel pump are cut, with P1260, or U1451 if there is no answer. VID byte 1:FF13 = 00 is not read. Emulator: use a switched-off image, or force reads of RAM 0x08E4 to 0x7F | FACT | PATS, ROM |
| Emulator support | EEC-V V1 core only: loads with its bank map and a zero code checksum; no 8065 interrupts, timers or HSO; BBS4 boots through banking to the I/O-expander poll | FACT | EV |

Per catch code:

| Image | FS1 [FS1]: year, model, engine, transmission, emissions, part number, hardware | CoreTuning [CT] | Other sources | Bank 1 cluster [ROM] | Verdict |
|---|---|---|---|---|---|
| BBS4 | 1996-97 Mustang 4.6, automatic, California/Mass/NY, F6ZF-12A650-NE, ML2-334 & 334A | Mustang 4.6L | chart: BBS0 (CDANA), BBS1/BBS2 (CDAN3) = 1996 Mustang GT 4.6L 2V [MC] | 100 % DDX4; 99.8 % DDX3 | FACT: Mustang 4.6 auto, CA emissions. GT 2V INFERENCE |
| DDX3 | 1996 Mustang 4.6, automatic, Federal, F6ZF-12A650-MD, ML2-334 & 334A | Mustang 4.6L; DDX3 = CDAN4C2, DDX4 = CDAN4C5 | chart: DDX0-2 = 1996 Mustang GT 4.6L 2V [MC] | 99.8 % BBS4/DDX4 | CONFLICT: file name DDX3 (CDAN4C2, F6ZF-12A650-MD [CT][FS1]) \| the image's own VID at file offset 0xDF06 reads CDAN4C5 / F6ZFME, DDX4's calibration [ROM]. It differs from DDX4 in 104 bytes, so it is not the same image. Mustang 4.6 auto either way |
| DDX4 | 1996-97 Mustang 4.6, automatic, Federal, F6ZF-12A650-ME, ML2-334 & 334A | Mustang 4.6L | as DDX3 | 100 % BBS4 | FACT: Mustang 4.6 auto, Federal |
| JZP4 | 1996-97 Mustang 4.6, automatic, Federal, F6ZF-12A650-GE, ML2-334 & 334A | Mustang 4.6L | chart: JZP0-2 = 1996 Mustang GT 4.6L 2V [MC] | 100 % KFF4 | FACT: Mustang 4.6 auto, Federal |
| KFF4 | 1996-97 Mustang 4.6, automatic, California/Mass/NY, F6ZF-12A650-HE, ML2-334 & 334A | Mustang 4.6L | chart: KFF0-2 = 1996 Mustang GT 4.6L 2V [MC] | 100 % JZP4 | FACT: Mustang 4.6 auto, CA emissions |
| GGL4 | 1996-97 Mustang 4.6, manual, Federal, F6ZF-12A650-EE, ML2-335 | Mustang 4.6L | chart: GGL0-2 = 1996 Mustang GT 4.6L 2V [MC] | 100 % HPP4; 99.9 % ZXA4/PCL4 | FACT: Mustang 4.6 manual, Federal |
| HPP4 | 1996-97 Mustang 4.6, manual, California/Mass/NY, F6ZF-12A650-FE, ML2-335 | Mustang 4.6L | chart: HPP0-2 = 1996 Mustang GT 4.6L 2V [MC] | 100 % GGL4 | FACT: Mustang 4.6 manual, CA emissions |
| PCL4 | 1996-97 Mustang 4.6, manual, California/Mass/NY, F6ZF-12A650-LE, ML2-335 | Mustang 4.6L | chart: PCL0-2 = 1996 Mustang GT 4.6L 2V [MC] | 100 % ZXA4 | FACT: Mustang 4.6 manual, CA emissions |
| ZXA4 | 1996-97 Mustang 4.6, manual, Federal, F6ZF-12A650-KE, ML2-335 | Mustang 4.6L | chart: ZXA0-2 = 1996 Mustang GT 4.6L 2V [MC] | 100 % PCL4 | FACT: Mustang 4.6 manual, Federal |
| CCA1 | 1996-97 Mustang 'Cobra; Convertible', 4.6, no transmission field, F6ZF-12A650-VB, ML2-334 & 334A | Mustang 4.6L | strategy text: '4.6L 4V in Mustang Cobra' [MCD] | 100 % LLX4; 91.1 % manual GT | FACT: Mustang Cobra convertible 4.6 (4V at strategy level). Manual INFERENCE (cluster; T-45 listed for 1996-99 Cobra [WP-MUS], search summary) |
| LLX4 | 1996-97 Mustang 'Cobra; Coupe', 4.6, F6ZF-12A650-JE, ML2-334 & 334A | Mustang 4.6L | 'LLX4 = CDAN4 (96-97 Cobra 4.6L 32v)' [MX]; chart: LLX0-3 = Mustang GT 4.6L [MC] | 100 % CCA1 | CONFLICT: Cobra [FS1][MX] \| GT lineage [MC]. The ROM supports Cobra (91 % to the GT images) |
| FTE1 | 1996-97 Thunderbird and Mercury Cougar, 4.6, F7SF-12A650-AB, ML2-334 & 334A | Cougar/T-Bird 4.6L | | 100 % LJC1; 90.7 % automatic GT | FACT: Thunderbird/Cougar 4.6. Automatic INFERENCE (cluster) |
| LJC1 | 1996-97 Thunderbird and Cougar, 4.6, F7SF-12A650-BB, ML2-334 & 334A | Cougar/T-Bird 4.6L | | 100 % FTE1 | FACT: Thunderbird/Cougar 4.6 |
| HYY1 | 1997 Mustang 3.8, manual, Federal, F7ZF-12A650-BB, ML2-304 & 304A | Mustang 3.8L | | 100 % JJT0/KZA1 | FACT: 1997 Mustang 3.8 manual, Federal |
| KZA1 | 1997 Mustang 3.8, manual, California, F7ZF-12A650-DB, ML2-304 & 304A | Mustang 3.8L | | 100 % NYC0/HYY1 | FACT: 1997 Mustang 3.8 manual, California |
| JJT0 | 1996 Mustang 3.8, F6PF-12A650-XA, ML2-304 & 304A | Mustang 3.8L | | 100 % HYY1/NYC0 | FACT: 1996 Mustang 3.8 |
| NYC0 | 1996 Mustang 3.8, F6PF-12A650-YA, ML2-304 & 304A | Mustang 3.8L | | 100 % KZA1/JJT0 | FACT: 1996 Mustang 3.8 |
| GLS0 | 1996 Mustang 3.8, F6PF-12A650-VA, ML2-309 & 309A | Mustang 3.8L | | 100 % HDD0/JPA1; 99.3 % JJT0 | FACT: 1996 Mustang 3.8 |
| HDD0 | 1996 Mustang 3.8, F6PF-12A650-WA, ML2-309 & 309A | Mustang 3.8L | | 100 % GLS0/NNC1; 99.3 % NYC0 | FACT: 1996 Mustang 3.8 |
| JPA1 | 1997 Mustang 3.8, automatic, Federal, F7ZF-12A650-CB, ML2-309 & 309A | Mustang 3.8L | | 100 % NNC1/GLS0; 99.3 % HYY1 | FACT: 1997 Mustang 3.8 auto, Federal |
| NNC1 | 1997 Mustang 3.8, automatic, California, F7ZF-12A650-EB, ML2-309 & 309A | Mustang 3.8L | | 100 % JPA1/HDD0; 99.3 % KZA1 | FACT: 1997 Mustang 3.8 auto, California |
| RCX5 | 1996-97 Thunderbird and Cougar 3.8, Federal, F6SF-12A650-AF, ML2-309 & 309A | 'T_BIRD, 3.8L, 1996' and 'COUGAR, 3.8L, 1997', both CDAN4FZ | 'RCX5 = CDAN4 (97 Tbird 3.8L v6)' [MX] | 100 % SPP5; 90.8 % GLS0/JPA1/NNC1 | FACT: 1996-97 Thunderbird and Cougar 3.8, Federal |
| SPP5 | 1996-97 Thunderbird and Cougar 3.8, California/Mass/NY, F6SF-12A650-BF, ML2-309 & 309A | Cougar/T-Bird 3.8L | | 100 % RCX5 | FACT: 1996-97 Thunderbird and Cougar 3.8, CA emissions |

- Bank 1 cluster: equal bytes at equal offsets over bank 1 (0xE000 bytes) against the nearest images; 100 % means at least 99.95 %. No two images are byte-identical [ROM].
- The VID part field of each of the other 22 images (for example F6PFVA, F7ZFCB, F6SFAF) is the FS1 part number for its catch code; DDX3's is F6ZFME, DDX4's part number [ROM][FS1].
- Every one of the 23 codes is under CDAN4 in the Moates chart with '1996-1997 \| Crown Vic, Mustang, T-Bird', except the LLX row [MC].

- The second VID field starts F6ZF, F7ZF, F6PF, F7SF or F6SF; copyright 1996 or 1997 [ROM].
- The CDAN4 definition (eecanalyzer xlsx) names two-bank HEGO, IMRC tables and automatic-transmission tables [CDX], so one strategy carries all of them.
- The TunerPro CDAN4 XDF is for 256 KB '0189' files, not these 112 KB files (search summary) [TP].
- The manual gearbox is 'Tremec' in [MCD] and 'Borg-Warner T-45' in [WP-MUS] (search summary); whether these are one unit under two names is UNKNOWN.

#### eecv-CDAN6

**CDAN6**, EEC-V, 1 image: `eec-v/eecanalyzer/CDAN6/JJE1.BIN`.

Census grouping (FACT, [EVC][ROM]): 6847 instructions, bank 8 3795 (differs from CDAN4).

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | CDAN6 (VID text CDAN6E5.HEX) | FACT | EA, ROM, MS |
| Catch codes | JJE1 | FACT | MC, EA |
| Vehicle | Ford Crown Victoria 4.6 [CT] \| 1996 Lincoln Town Car 4.6 [FS1] (its part number F6PF-12A650-DFB matches the VID field F6PFDFB); the strategy covers Grand Marquis, Crown Victoria and Town Car [MS] | CONFLICT | CT, FS1, ROM, MS |
| Years | '96/97 [MS]; 1996 [CT] \| VID copyright 1998 [ROM] | CONFLICT | MS, CT, ROM |
| Market | US | INFERENCE | MS |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 4.6 | FACT | MS, CT, FS1 |
| Cylinders | 8 | INFERENCE | GK |
| Valves | 2 per cylinder (SOHC; the VIN table gives the Panther 4.6 as SOHC 2V) | INFERENCE | VIN |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | UNKNOWN | UNKNOWN | MS, CT |
| Transmission | UNKNOWN (the FS1 JJE1 page has no transmission field) | UNKNOWN | MC, FS1 |
| Part no. / module | F6PF-12A650-DFB (other part number F6PZ-12A650-DFB), HW ML2-333, module 'FD-F11/FD-F12 (EEC-V)'; the VID field F6PFDFB is the same part number | FACT | FS1, ROM |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 2 (112 KB, [1, 8]) | FACT | EV |
| Checksum | sums to zero under the real bank order [EV] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EV, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | no access to the CART control registers (class 'no') | FACT | DCL, WS |
| DUCE | DUCE/HLOS window 0F40-0F6E used | FACT | DCL, WS |
| PATS | PATS code present (an SCP query to a PATS module, as in CDAN4) but switched off: the code bytes 1:8597, 1:7B2C and 8:23AC = 00, so the injector and pump cut never fires. VID byte 1:FF13 = 00 is not read. Emulator: nothing needed | FACT | PATS, ROM |
| Emulator support | EEC-V V1 core only: loads with its bank map and a zero code checksum; no 8065 interrupts, timers or HSO | FACT | EV |

- Bank 1 is 66.8 % equal to the nearest CDAN4 image (LJC1/FTE1) [ROM].
- [CT] gives JJE1 as CDAN6E5, which matches the VID text, with 'Crown Vic, 4.6L, 1996'. [FS1] gives the same catch code to the 1996 Lincoln Town Car 4.6. [MC] lists JJE1 under CDAN6 with no vehicle data.

#### eecv-CCAQA

**CCAQA**, EEC-V, 2 images: `eec-v/eecanalyzer/CCAQA/A4X2.BIN`, `eec-v/eecanalyzer/CCAQA/VML0.BIN`.

Census grouping (FACT, [EVC][ROM]): 4467 instructions (identical in both).

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | CCAQA | FACT | EA, MS, MC |
| Catch codes | A4X2, VML0 | FACT | FS1, MC |
| Vehicle | A4X2: Ford Mustang 3.8; VML0: Ford Thunderbird / Mercury Cougar 4.6 | FACT | FS1, CT, MC, MS |
| Years | 1994-95 | FACT | MS, MC, FS1 |
| Market | US | INFERENCE | FS1 |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | A4X2 3.8; VML0 4.6 | FACT | FS1, CT |
| Cylinders | A4X2 6; VML0 8 | INFERENCE | GK |
| Valves | UNKNOWN | UNKNOWN | MS, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | UNKNOWN | UNKNOWN | MS, FS1 |
| Transmission | A4X2 manual; VML0 UNKNOWN | FACT | FS1 |
| Part no. / module | A4X2 = F4ZF-12A650-CC, HW ML1-111 & ML1-112; VML0 = F4WF-12A650-FA, HW ML1-101; FS1 labels both 'FD-F11/FD-F12 (EEC-V)' | FACT | FS1 |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 2 (112 KB, [1, 8]); reset stub FF FA 23 2B (sjmp) | FACT | EV |
| Checksum | sums to zero under the real bank order [EV] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EV, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | 'unclear' by the rule: 0900-09FF and 1200-12FF used as RAM; the only 0F00/0F01 (CART or EBC) accesses among the EEC-V images (bank 1 813a-8147) | FACT | DCL, WS |
| DUCE | DUCE/HLOS window 0F40-0F6E used | FACT | DCL, WS |
| PATS | no PATS code: neither image holds the P1260/U1451 table words, the PATS query header 43 97, the retry cycler or the fuel-cut gate that CDAN4 has, and there is no VID block. Emulator: nothing needed | FACT | PATS, ROM |
| Emulator support | EEC-V V1 core only: loads with its bank map and a zero code checksum; no 8065 interrupts, timers or HSO | FACT | EV |

- A forum post says the 1994-95 3.8 Mustangs ran EEC-V and the 5.0s did not (search summary) [SN]. The ROM is 8065 two-bank code [EV].
- The two images differ by 4,893 bytes in bank 1 and 11 in bank 8 [ROM].

#### eecv-CQAB1

**CQAB1**, EEC-V, 1 image: `eec-v/eecanalyzer/CQAB1/XDT2.BIN`.

Census grouping (FACT, [EVC][ROM]): 6782 instructions; 7 ROMBANK sites target bank 0 (open question in eec-v.md §10).

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | CQAB1 (VID text CQAB1G3.HEX) | FACT | ROM, EA, MC |
| Catch codes | XDT2 | FACT | FS1, MC |
| Vehicle | Ford Explorer 5.0 [FS1]; 'Explorer / Mountaineer, 5.0L' [CT] | FACT | FS1, CT |
| Years | 1997 | FACT | FS1, CT |
| Market | US | INFERENCE | FS1 |
| Engine code | UNKNOWN | UNKNOWN | MS, MC, CT |
| Displacement (L) | 5.0 | FACT | FS1, CT |
| Cylinders | 8 | INFERENCE | GK |
| Valves | UNKNOWN | UNKNOWN | MS, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | UNKNOWN | UNKNOWN | FS1, MS |
| Transmission | automatic | FACT | FS1 |
| Part no. / module | F77F-12A650-BLC, HW ML2-4D1 (VID field F77FBLC) | FACT | FS1, ROM |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 2 (112 KB, reversed file order [8, 1]) | FACT | EV |
| Checksum | sums to zero under the real bank order [EV] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EV, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | no access to the CART control registers (class 'no') | FACT | DCL, WS |
| DUCE | DUCE/HLOS window 0F40-0F6E used | FACT | DCL, WS |
| PATS | PATS code present (an SCP query to a PATS module, as in CDAN4) but switched off: the code bytes 1:884E, 1:7B7A and 8:2389 = 00, so the injector and pump cut never fires. VID byte 1:FF13 = 00 is not read. Emulator: nothing needed | FACT | PATS, ROM |
| Emulator support | EEC-V V1 core only: loads with its bank map and a zero code checksum; no 8065 interrupts, timers or HSO; XDT2 boots through banking to the I/O-expander poll | FACT | EV |

- [MS] lists only 'cqab1.def (edit only)'. Siblings XDT0/1/3 are also 1997 Explorer 5.0 automatic [FS1]; [MC] puts XDT3 under CQAB2.

#### eecv-NGIC9

**NGIC9**, EEC-V, 9 images: `eec-v/dantob/NGIC9/12AF_NGIC9A5.256k.bin`, `eec-v/dantob/NGIC9/12BE_NGIC9B3.256k.bin`, `eec-v/dantob/NGIC9/12BF_NGIC9BE.256k.bin`, `eec-v/dantob/NGIC9/12CD_NGIC9CF.256k.bin`, `eec-v/dantob/NGIC9/12FD_NGIC9F9.256k.bin`, `eec-v/dantob/NGIC9/12VC_NGIC9V7.256k.bin`, `eec-v/dantob/NGIC9/12WD_NGIC9WG.256k.bin`, `eec-v/dantob/NGIC9/12ZE_NGIC9Z4.256k.bin`, `eec-v/dantob/NGIC9/22AB_NGIC9AJ.256k.bin`.

Census grouping (FACT, [EVC][ROM]): banks 0 and 8 byte-identical in all nine (sha prefixes 1edd26dd, bbfecb80).

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | NGIC9 (VID text NGIC9xx.HEX) | FACT | ROM, DT |
| Catch codes | 12AF, 12BE, 12BF, 12CD, 12FD, 12VC, 12WD, 12ZE, 22AB (file-name prefixes) | FACT | SPUD, DT |
| Vehicle | Ford Falcon (AU series, INFERENCE from trims and dates): sedan and ute; Forte/Futura/S, Ghia VCT, XR6 HP, XR6 VCT, Tickford dual fuel | FACT | DT, SPUD |
| Years | 2000-2002 (VID copyright years) | FACT | ROM |
| Market | Australia | FACT | DT, SPUD |
| Engine code | std, HP, VCT and LPG variants of the 4.0 I6 (22AB: VCT [DT] vs I6 [SPUD]) | FACT | DT, SPUD |
| Displacement (L) | 4.0 | FACT | DT, SPUD |
| Cylinders | 6 | FACT | DT, SPUD |
| Valves | UNKNOWN | UNKNOWN | MS, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | petrol speed density (TABLE_Volumetric_Efficiency at 1:2132, MAP scalers, no MAF label); petrol, dual fuel and dedicated LPG in one strategy | INFERENCE | DT |
| Transmission | manual or automatic per catch code; axle 3.08, 3.23 or 3.45 | FACT | DT, SPUD |
| Part no. / module | VID hardware-id field 1R23xx/2R23xx (dantob VID_HARDWARE_ID) | FACT | DT, ROM |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 4 banks, 256 KB (bank order [0, 1, 8, 9]: INFERENCE, a strong one, per [EV] conflict K7; the checksum alone allows several orders); code in banks 0 and 8, calibration in bank 1, VID at 9:FF06 | FACT | EV, ROM |
| Checksum | sums to zero under the real bank order [EV] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EV, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | 'no': 0900-09FF and most of 0C00-0C7F swept as RAM | FACT | DCL, WS |
| DUCE | HLOS/DUCE registers 0F62-0F6E | FACT | WS |
| PATS | PATS in the PCM, on in all nine: cal byte 1:20C3 = 01 (file offset 0x120C3) enables a challenge/response immobiliser in bank 8: RX on HSI4, TX on HSO channel 0x0F, key and pairing in a serial EEPROM. When immobilised (R9E bit 6) the PIP handler drops every edge, so there is no spark or fuel. DTCs P1269/P1260/P1259, from self-test only. VID byte 9:FF13 = 00 is only copied for SCP PID 0x1100. Emulator: patch 1:20C3 to 00 and rebalance the code checksum by 0x0100 (or accept P0605) | FACT | PATS, ROM, DT |
| Emulator support | EEC-V V1 core only: loads with its bank map and a zero code checksum; no 8065 interrupts, timers or HSO; NGIC9A5 boots through banking to the I/O-expander poll | FACT | EV |

- Per catch code [DT] BIN-DECODER.txt: 12AF std manual 3.23 Forte/Futura/S; 12BE std auto 3.08 (old revision); 12BF std auto 3.08; 12CD VCT auto 3.45 Ghia VCT; 12FD std auto 3.23 ute; 12VC HP auto 3.45 XR6 HP; 12WD VCT manual 3.45 XR6 VCT; 12ZE std auto 3.08 Tickford dual fuel; 22AB VCT manual 3.45 XR6 VCT ute with a 180 km/h limiter. [SPUD] agrees except 22AB (I6, not VCT).
- AU production September 1998 to September 2002 (search summary) [WP-AU].

#### eecv-NGICA

**NGICA**, EEC-V, 1 image: `eec-v/dantob/NGIC9/22VA_NGICA2Z.256k.bin`.

Census grouping (FACT, [EVC][ROM]): census counts match NGIC9, but code banks differ (bank 0 22b29cc9, bank 8 547347ee).

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | NGICA (VID text NGICA2Z.HEX; read as strategy NGICA plus calibration 2Z) | INFERENCE | ROM |
| Catch codes | 22VA | FACT | DT, SPUD |
| Vehicle | Ford Falcon (AU) ute, dedicated LPG | FACT | DT, SPUD |
| Years | 2002 (VID copyright) | FACT | ROM |
| Market | Australia | FACT | DT, SPUD |
| Engine code | dedicated LPG 4.0 I6 | FACT | DT |
| Displacement (L) | 4.0 | FACT | DT |
| Cylinders | 6 | FACT | SPUD |
| Valves | UNKNOWN | UNKNOWN | MS, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | dedicated LPG | FACT | DT |
| Transmission | automatic, 3.23:1 | FACT | DT, SPUD |
| Part no. / module | VID hardware-id field 2R23VA | FACT | ROM |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 4 banks, 256 KB (bank order [0, 1, 8, 9]: INFERENCE, a strong one, per [EV] conflict K7; the checksum alone allows several orders) | FACT | EV |
| Checksum | sums to zero under the real bank order [EV] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EV, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | 'no' (as NGIC9) | FACT | DCL |
| DUCE | HLOS/DUCE registers 0F62-0F6E (as NGIC9) | FACT | WS |
| PATS | PATS in the PCM, on: the same code as NGIC9 (the manager sits 0x0C higher, at 8:CA79); cal byte 1:20C3 = 01 (file offset 0x120C3) enables a challenge/response immobiliser in bank 8: RX on HSI4, TX on HSO channel 0x0F, key and pairing in a serial EEPROM. When immobilised (R9E bit 6) the PIP handler drops every edge, so there is no spark or fuel. DTCs P1269/P1260/P1259, from self-test only. VID byte 9:FF13 = 00 is only copied for SCP PID 0x1100. Emulator: patch 1:20C3 to 00 and rebalance the code checksum by 0x0100 (or accept P0605) | FACT | PATS, ROM |
| Emulator support | EEC-V V1 core only: loads with its bank map and a zero code checksum; no 8065 interrupts, timers or HSO | FACT | EV |

- eec-v.md expects a different V3 strategy id from NGIC9 [EV].

#### eecv-RZAU1

**RZAU1**, EEC-V, 1 image: `eec-v/mercury64/RZASA/CBR2.bin`.

Census grouping (FACT, [EVC][ROM]): 9171 instructions; code in all four banks (bank 0 5422).

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | RZAU1 (VID text RZAU1BT.HEX; CoreTuning's matching row RZAU1BT is under RZAU1) | FACT | ROM, CT, EV |
| Catch codes | MRA0: the VID text RZAU1BT and part field 4U7AFSA match the CoreTuning row 'Crown Vic, 4.6L, 2004, RZAU1BT, MRA0' and the FS1 MRA0 part 4U7A-12A650-FSA. CBR2 is the file name; its listed calibration (RZAU1B9 [CT], 4W7A-12A650-ACC [FS1]) is not this image | INFERENCE | ROM, CT, FS1 |
| Vehicle | Ford Crown Victoria / Mercury Grand Marquis 4.6, 2004 (one module for both) [FS1][CT]; this image came from a Grand Marquis by the VIN in its VID block, decoded offline (INFERENCE [VIN]) | FACT | FS1, CT, VIN, ROM |
| Years | 2004 | FACT | CT, FS1, ROM |
| Market | North America (built in Canada, by the VIN plant code) | INFERENCE | VIN |
| Engine code | VIN engine code W (4.6 SOHC 2V) | INFERENCE | VIN |
| Displacement (L) | 4.6 | FACT | CT, FS1 |
| Cylinders | 8 | INFERENCE | GK |
| Valves | 2 per cylinder (SOHC) | INFERENCE | VIN |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | UNKNOWN | UNKNOWN | CT, MC |
| Transmission | UNKNOWN (the FS1 MRA0 pages have no transmission field) | UNKNOWN | CT, FS1 |
| Part no. / module | 4U7A-12A650-FSA (other part number 4U7Z-12A650-FSA), HW MPC-195, module 'FD-F11/FD-F12 (EEC-V)' (FS1 MRA0); the VID field 4U7AFSA agrees | FACT | ROM, FS1 |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 4 banks, 256 KB (bank order [0, 1, 8, 9]: INFERENCE, a strong one, per [EV] conflict K7; the checksum alone allows several orders); the only image whose code spans all four banks | FACT | EV |
| Checksum | sums to zero under the real bank order [EV] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EV, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | no access to the CART control registers (class 'no'); 0C00-0C9F device UNKNOWN | FACT | DCL, WS |
| DUCE | DUCE/HLOS window 0F40-0F6E used | FACT | DCL, WS |
| PATS | PATS in the PCM, always on (no calibration switch). Bank-1 task 1:B2C8 drives the key transceiver over a bit-banged line: TX on HSO channel 0x0A, RX on 0x0C8C bit 1, CRC-16. RAM 0x1510 bit 7 = immobilised: it cuts the injectors (0:5780), drops output bit R54.0 and zeroes the bank-9 limit input 0x1045. Eight B-codes (B1213, B1342, B1600, B1601, B1602, B1681, B2103, B2431), no P1260. VID byte 9:FF13 = 00 is not read. Emulator: hold 0x1510 bit 7 = 0, 0x1045 = 0x80 and R54 bit 0 = 1 | FACT | PATS, ROM |
| Emulator support | EEC-V V1 core only: loads with its bank map and a zero code checksum; no 8065 interrupts, timers or HSO; boots through banking to the I/O-expander poll; dispatcher unit tests pass | FACT | EV |

- The VID block holds a 17-character VIN; it is not reproduced here.
- [MC] lists CBR2 under RZAU0 and has no MRA0 row. That entry is for the CBR2 calibration, not for this image. The folder name RZASA is not a source.
- [FS1] lists both MRA0 and CBR2 (4W7A-12A650-ACC, HW MPC-195) for the 2004 Crown Victoria and Grand Marquis 4.6.

#### eecv-RZASA

**RZASA**, EEC-V, 1 image: `eec-v/mercury64/RZASA/MPON_200601b3b2.bin`.

Census grouping (FACT, [EVC][ROM]): 9313 instructions (differs from CBR2 in every bank).

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | RZASA (VID text RZASAM5.HEX) | FACT | ROM, M64, MS |
| Catch codes | JHM1: the VID text RZASAM5 and part field 3U7AAMB match the CoreTuning row 'MARAUDER, 4.6L, 2003, RZASAM5, JHM1' and the FS1 JHM1 part 3U7A-12A650-AMB; a tuner edited this VID ([EV] §4). MPON_200601b3b2 is a file name | INFERENCE | ROM, CT, FS1, EV |
| Vehicle | Mercury Marauder (strategy RZASA = '2003-2004 Marauder' [MC]; 'MARAUDER 4.6L 2003/2004' [CT]); this image a 2003 Marauder by the VIN in the VID block (INFERENCE) | FACT | MC, CT, VIN |
| Years | 2003-04 for the strategy [MC][CT]; this image 2003 (JHM1 is a 2003 Marauder [CT][FS1]; the VIN agrees) | FACT | MC, CT, FS1, VIN |
| Market | North America (built in Canada) | INFERENCE | VIN, WP-MAR |
| Engine code | VIN engine code V (4.6 DOHC 4V) | INFERENCE | VIN |
| Displacement (L) | 4.6 | FACT | CT |
| Cylinders | 8 | INFERENCE | GK |
| Valves | 4 per cylinder (DOHC) | INFERENCE | VIN, WP-MAR |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF: the RZASA definition has 'Mass Air' and 'Fuel Injector' categories | INFERENCE | M64 |
| Transmission | automatic: 4R70W for 2003, 4R75W for 2004 (search summary) | INFERENCE | WP-MAR |
| Part no. / module | 3U7A-12A650-AMB, HW MPC-188 (FS1 JHM1; the VID field 3U7AAMB agrees); other RZASA catch codes CRD0/1 = 3W3A-12A650-CA/CB (2003, HW MPC-198), MAV0/1/2 = 4W3A-12A650-BA/BB/BC (2004, HW MPC-19D) | FACT | ROM, FS1, MC |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 4 banks, 256 KB (bank order [0, 1, 8, 9]: INFERENCE, a strong one, per [EV] conflict K7; the checksum alone allows several orders) | FACT | EV |
| Checksum | sums to zero under the real bank order [EV] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EV, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | no access to the CART control registers (class 'no') | FACT | DCL, WS |
| DUCE | DUCE/HLOS window 0F40-0F6E used | FACT | DCL, WS |
| PATS | PATS in the PCM, always on (no calibration switch). Bank-1 task 1:B358 drives the key transceiver over a bit-banged line: TX on HSO channel 0x0A, RX on 0x0C8C bit 1, CRC-16. RAM 0x1510 bit 7 = immobilised: it cuts the injectors (0:5780), drops output bit R54.0 and zeroes the bank-9 limit input 0x1045. Eight B-codes (B1213, B1342, B1600, B1601, B1602, B1681, B2103, B2431), no P1260. VID byte 9:FF13 = 00 is not read. Emulator: hold 0x1510 bit 7 = 0, 0x1045 = 0x80 and R54 bit 0 = 1 | FACT | PATS, ROM |
| Emulator support | EEC-V V1 core only: loads with its bank map and a zero code checksum; no 8065 interrupts, timers or HSO | FACT | EV |

- A tuner edited the VID text (a contact string replaces the copyright), so whether the image is stock is UNKNOWN [EV] §4.
- The VID block holds a 17-character VIN; it is not reproduced here.

## Targets with no public image

These are the user's targets. None has a public image, so none has a key or a row in the TSV. They are listed here so that a pick list can show them as entries with no ROM.

### Scorpio / Granada Cosworth 2.9 24V BOA (EEC-IV, EMA-100)

| Catch | Part (12A650) | Module | Vehicle, years | Strategy | Label and sources |
|---|---|---|---|---|---|
| 1GAA | 91GB-12A650-AA | EMA-100 | Scorpio/Granada Cosworth 2.9 24V, 1991-93 | GTAS4 (sailorbob, eectuning t=17477; "works the same as the GTAS4 and GTAS6 strategy", t=21282) | FACT [XA][CALR][G1] |
| 1GAB | 91GB-12A650-AB [XA] \| AA on some repair lists [G1B] | EMA-100 | same | UNKNOWN; GTAS4/GTAS6 family INFERENCE | part CONFLICT; rest FACT [XA][CALR] |
| BABY | 91GB-12A650-AC | EMA-100 | same | UNKNOWN; GTAS4/GTAS6 family INFERENCE | FACT [XA][CALR]; hardware-interchangeable with 1GAA per a field report [CMP] |

- **Market:** Europe (UK Granada Scorpio). FACT [CALR].
- **Engine and ignition:** 2.9 V6 24V, engine code BOA, with EDIS-6. FACT [CALR][G1] (Retro Rides, 1GAA sources S8).
- **Valves:** 24V on a V6, so 4 per cylinder. FACT [CALR].
- **PATS:** none on the 1GAA and BABY cars in one field report, FACT [G1]. None on any 1991-93 BOA module: INFERENCE (the fordscorpio thread says only that 'most conversions use the BOA ECU' because the BOB has PATS [FSF]).
- **DCL:** UNKNOWN. ANTI's DCL says nothing about GTAS4 [DCL] §3.
- **Related [XA] rows (FACT):** 0GBA 90GB-12A650-BA EFI-SD102 Sierra/* automatic 2.9 89-91; 0GGA 90GB-12A650-GA EFI-SD202 Sierra/* automatic 2.9, "no MAF"; 0GHB 90GB-12A650-HB EFI-SD202 Sierra/Scorpio 2.9; AA, BA, CA 85GB-12A650-AA/BA/CA EFI-VM110 Sierra/Scorpio 2.8 "86?".
- **Emulator:** the BOA build file `t4j1-on-boa.toml` uses CZAW0/T4J1 as a stand-in and is still refused by the loader [BLD][SOF].

### Scorpio Cosworth 2.9 24V BOB (EEC-V)

| Field | Value | Label and sources |
|---|---|---|
| Generation | EEC-V: "The new engine code is BOB. The new extended EEC V engine management system with sequential multipoint fuel injection was fitted…" | FACT [EVT] (fordscorpio 24valve, raw) |
| Vehicle, years | Scorpio from 1995; eec-v.md gives 1995-98; FoCOM rows "2.9 V6 24V (EEC-V,MLE-221A) 1995-1996" and "2.9 V6 24V (EEC-V) 1998" | FACT [FOC-S][EV] |
| Market | Europe | INFERENCE (UK-built Scorpio, UK sources) [EVT] |
| Engine | 2.9 24V V6 Cosworth, code BOB | FACT [EVT] |
| Fuel metering | sequential multipoint injection (FACT); hot-wire MAF (search summary, INFERENCE) | [EVT] |
| Ignition | external EDIS module ("Ignition: External (EDIS) module" on a WDS printout; "on the 24 valve the EI is mounted on the offside wing") | FACT [EVT][EV] |
| Transmission | the documented car is automatic (TSS, TOT and "five solenoids" on PCM pins) | FACT [EVT] |
| Catch codes | **EXIT** (1996, separate PATS module) and **TACK** (1998, separate PATS module), from one owner: "My BOB ECU is EXIT, (1996 year with separate PATS Module), and a 1998 I have as a spare (still with separate PATS Module), is TACK" | INFERENCE: one owner's forum post is the only source for both the codes and the years [FSF] |
| Strategy / part | ABAR0 (file ABAR0AC, part 95GBHD, Module ID 0X018B), reflashed to file ABAT0VX, part 95GB-12A650-HG, for one car. No source links EXIT or TACK to ABAR0 or ABAT0 | FACT for that car [EVT][EV]; the link UNKNOWN |
| AMOK | EEC-V 2.9 24V in the corpus [CALR] \| a listing URL with part prefix 93GB, which fits a late BOA [EVT] | CONFLICT |
| PATS | "there is NO BYPASS for PATS on an EECV management system … unless it is a really late one it will have a separate PATS Module"; PATS fitted on that car (one dealer printout) | FACT [FSF][EVT] |
| Layout | UNKNOWN (no image); expected 2-bank 112 KB by era | INFERENCE [EV] §1.3 |
| Public image | none: no ABAR, ABAT, EXIT, AMOK or TACK in catalog.tsv or skipped.tsv; the Moates chart's only Scorpio row is "Unknown \| 7GYA \| Scorpio \| 2.9L" | FACT [CAT][MC] |

### Mondeo 2.5 V6, Mk1 and Mk2

| Catch | Part | Module | Years | Note | Label and sources |
|---|---|---|---|---|---|
| GAGE | 94BB-12A650-AA | SMD-357 | 93-96 | (none) | FACT [XA] only; a search for the part number found no second source |
| UGLY | 95BB-12A650-MA | SMD-457 | 95-99 | (none) | FACT [XA] |
| LAND | 95BB-12A650-XA | SMD-586 | 96-00 | "PATS" | FACT [XA] |
| LIFE | 96BB-12A650-SA | SMD-586 | 96-00 | "PATS" | FACT [XA] |

- **Strategy names:** UNKNOWN. The [XA] software column is "#####" for all four.
- **Which generation each code is:** GAGE is the Mk1 EEC-IV V6 code (INFERENCE from the years). LAND and LIFE are probably Mk2 (INFERENCE). Whether they are EEC-IV or EEC-V is UNKNOWN. [XA]'s note "I THINK that ECUs after SME-105 has internal EDIS (after year 94)" is the author's opinion.
- **Mk1 (to 08/1996):** EEC-IV over DCL/CART (fordbook, FCOM "1993 Mondeo 2.5i … EEC-IV"; [EVT] §2, [DCL] §3). Ignition: "EDIS6 module up to 1995ish Mondeo V6 automatic"; "The V6 Mondeo has a 6 post coil" (FACT [EDS]).
- **Mk2 (from 08/1996):** EEC-V. FACT [FOC-M]: "2.5 Duratec-VE (EEC-V) 1996-1997", "2.5 Duratec-VE EEC-V MLF-427 1997", "2.5 Duratec-VE EEC-V MLF-4G7 1998" and later rows. Ignition UNKNOWN. A 1997 owner reports "an external PATS module behind the glove box" (search summary of a forum post, INFERENCE).
- **Generation boundary:** CONFLICT. fordbook and FCOM give EEC-IV before 08/1996 [EVT] \| FoCOM lists EEC-V Mondeo rows from 1995 (Zetec) and the V6 from 1996 [FOC-M]. Reading an image (size and reset stub) would settle it [EV] §1.2.
- **Engine:** Duratec 25, 2544 cc 60° V6, 170 hp (search summary, INFERENCE [WP-DUR]). Market Europe (INFERENCE).
- **Public image:** none (FACT, grep of catalog.tsv). The Moates chart has no Mondeo row; the nearest US relative is "KBAN7 \| BAT0 \| 1999 \| Contour \| SVT" (INFERENCE: same engine family, not the same calibration) [MC].
- **Emulator:** the Mondeo build uses CZAW0/T4J1 as a stand-in [SOF][BLD].

### Other strategies the repo names that have no image

| Strategy / catch code | What is known | Label and sources |
|---|---|---|
| CARD, QUIK, COSY, TCA5 | Escort RS Cosworth GHAJ0 catch codes; CARD V93AB-12A650-CA SMD-190, COSY V95AB-12A650-AA, QUIK SMD-190; only ANTI is in the corpus | FACT [XA][PF1][PF3][CALR] |
| 7GYA, 8GHB | Scorpio 2.9 Cologne 12V program codes in US-oriented lists | FACT [CALR][MC] |
| NVMG8 (6DFD), HWAD (6DBD, 6DNB) | NVMG8 "AU Falcon 5.0" [T] §6; the images are in `roms/public/unknown-layout/`, unclassified and not scanned | FACT [CAT][T] |
| CRAI8, CRAIC, CRAJ0, CVAE7, CVAF1, KMAK6, RVAF3, RVAFB, RYAF0, RYAK1, RYAL0, VHAF7 | eecanalyzer EEC-V folders not imported; CRAJ0 "98 3.8/4.6" in the TunerPro list | FACT [EA][EV][T] |

## Conflicts

Every CONFLICT cell above, plus the per-image disagreements that do not change a row's label.

| # | Subject | Side A | Side B | Note |
|---|---|---|---|---|
| 1 | GUFB years | 88-93 [MX][MC] | 89-93 [CT][XA][RD]; 88-92 [T] | |
| 2 | GUF1 strategy name | GUF1 [MS][MX][CT][XA] | GUFC [MC] (EEC Editor ships gufc.def) | A9P years: 1988-93 [MC] vs 89-92 [XA] |
| 3 | GUFA years | 88-93 [MC][XA] | 1989-93 [CT] | |
| 4 | DC strategy name | DC [MS] | SD8788 [CT], which also puts DE with DA1/DB1 | The scheme-3 identity separates DC/DE from DA1/DB1, which agrees with [MS] |
| 5 | LUX0 strategy name; DB1 year | LUX0 [MS][T]; DB1 1988 [MC] | SD8788 [CT], 'Unknown' [MC]; DB1 1987 [CT] | |
| 6 | P5X0 vehicle and displacement | 'Truck, 5.0L' [CT] | 6 cylinders in the ROM [IGN]; [MS] says CBAZ0 also covers 3.8 Thunderbirds | INFERENCE: P5X0 is the 3.8 Thunderbird calibration |
| 7 | AHACB strategy name; WAY1 vehicle | AHACB [MS][CT]; WAY1 'Truck, 5.0L, 1995' [CT] | HOG0 and VEX1 separate [MC]; WAY1 'F-150 Lightning' [MC] | Per-image only for WAY1 |
| 8 | GURE years | '89/90 [MS] | 1989-93 [CT] | |
| 9 | GSALI X2P model | 'T_Bird, 5.0L' [CT] | 'Cougar XR7' [MC] | Per image |
| 10 | ANY1 strategy name | ANY1 [MS] | RANG [CT]; W2E1 and 'kip0' [MC] | |
| 11 | X1L fuel metering | 'Alpha-N Strategy' [OE-X1L] | a MAF-shaped curve (29 pts, 0x9A2A) that changes a run when scaled [SCAN] | New in this catalogue. A run that moves one A/D channel at a time would settle which input feeds the curve |
| 12 | PE family cylinders | 4, INFERENCE from the 2.3 turbo displacement [MC][XA] (neither gives a cylinder count) | 8, INFERENCE from a code constant 0x017D7840 [IGN] | Applies to PE, 'PE MAF' and PE_MAF. The ROM has no RPM-constant table, so PIPsC cannot settle it |
| 13 | LHBL names | C3P1: LHBL0 (folder) vs ICY0 [MC]; C3P2/C3P3/ICY1: LHBL0 vs ICY1 [MC] vs LHBH1 [CT] | ALT0: LHBL2 [MS] vs LHBL0 [MC] vs LHBL3 [CT] | |
| 14 | Escort Cosworth ignition and engine code | EDIS-4 SAW in the ROM [IGN]; YBP [WP-ESC] | 'single coil per cylinder' [WP-ESC]; YPT [WP-ESC] | EDIS-4 normally drives a wasted-spark coil pack (INFERENCE) |
| 15 | aa.bin year | 1985 [OE-AA] | '86?' [XA] | That aa.bin is xanthe's row AA is INFERENCE |
| 16 | CDAN6 years | '96/97 [MS]; 1996 [CT] | VID copyright 1998 [ROM] | |
| 17 | LLX4 vehicle (CDAN4) | Cobra coupe [FS1]; '96-97 Cobra 4.6L 32v' [MX] | LLX0-3 are Mustang GT 4.6 in [MC] | The ROM supports Cobra: LLX4's bank 1 is 100 % equal to CCA1 (Cobra) and 91 % to the GT images [ROM] |
| 18 | DDX3 calibration (CDAN4) | file name DDX3: CDAN4C2, F6ZF-12A650-MD [CT][FS1] | the image's own VID reads CDAN4C5 / F6ZFME, DDX4's calibration [ROM] | Per image. The file still differs from DDX4 in 104 bytes. Both are Mustang 4.6 automatic, Federal: DDX3 1996, DDX4 1996-97 [FS1] |
| 19 | CDAN4 manual gearbox name | 'Tremec 5 speed manual' [MCD] | 'Borg-Warner T-45' [WP-MUS] (search summary) | Possibly one unit under two maker names; UNKNOWN |
| 20 | CDAN6 JJE1 vehicle | 'Crown Vic, 4.6L, 1996' [CT] | 1996 Lincoln Town Car 4.6, F6PF-12A650-DFB [FS1], the part number in the image's VID [ROM] | The strategy covers Crown Victoria, Grand Marquis and Town Car [MS] |
| 21 | NGIC9 22AB engine | VCT 4.0 manual, XR6 VCT ute [DT] | I6 [SPUD] | SPUD calls its table incomplete; dantob read the binaries |
| 22 | EEC-V checksums | all 39 sum to zero under their real bank order [EV] | catalog.tsv: '8065 multi-bank (not validated)' [CAT] | |
| 23 | 1GAB part number | 91GB-12A650-AB [XA] | AA on some repair lists [G1B] | Target, no image |
| 24 | AMOK | EEC-V 2.9 24V [CALR] | part prefix 93GB, which fits a late BOA [EVT] | Target, no image |
| 25 | Mondeo EEC-IV/EEC-V boundary | EEC-IV before 08/1996 [EVT] | EEC-V Mondeo rows from 1995, V6 from 1996 [FOC-M] | Target, no image |
| 26 | Emulator README M8 row | 'not started' [EMU] | the V1 8065 core is on main (src/lib.rs, Proofs 1-5) [EV] | The emulator_support cells follow [EV] |

**Not conflicts:** CBR2.bin's VID (RZAU1BT, part 4U7AFSA) is the calibration of catch code MRA0 [CT][FS1], not of CBR2 (RZAU1B9, 4W7A-12A650-ACC). The Moates chart's RZAU0 entry and the folder name RZASA concern CBR2 and the folder, not this image. Crown Victoria [CT] and Grand Marquis (its VIN) agree, because [FS1] lists MRA0 for both twin cars. RCX5 is 1996-97 Thunderbird and Cougar in [FS1], and [CT] has a 1996 Thunderbird row and a 1997 Cougar row for it, so [MX]'s '97' fits.

**Open interpretation, not a source conflict:** ANTI's air metering. A MAF-shaped curve is present and read in a run, but scaling it moved only 16 RAM bytes and no output, and [IGN] says ANTI may need a MAP frequency input. The cell stays UNKNOWN until an input model runs it.

## Repo files this catalogue overtakes

These files were left unchanged (this step writes only the catalogue). Their statements below are out of date against the sources now cited.

- [ignition-by-strategy.md](./ignition-by-strategy.md) gives the vehicle as UNKNOWN for ANY1, CZAW0, CZAJL, C1A1, GURE, GSALC, GSALI and DC, and gives PE 8 cylinders by INFERENCE. [MS], [CT], [MC] and [XA] now name the vehicles; [MC] and [XA] give PE as a 2.3 turbo, which points to a four (INFERENCE, conflict 12).
- [dcl-by-strategy.md](../06-diagnostics/dcl-research/dcl-by-strategy.md) §2 gives no vehicle for DC, both CBAZ0 builds, LHBL0/1/2 and AHACB HOG0.
- [roms/public/catalog.tsv](./roms/public/catalog.tsv) marks every EEC-V row 'not validated' (conflict 22).
- [emulator/README.md](../../emulator/README.md) shows M8 (8065) as not started (conflict 26).
- [eec-v.md](../../emulator/docs/plans/eec-v.md) §1.1 calls EXIT 'a corpus claim only, not re-verified'; one owner's forum post [FSF] now names it, with TACK. §1.3's 'CCAQA: '94-95' now has a source [MS].

## Still unknown

- **Vehicle:** LA, ELK1, VET1, VP1, L2L, 300M/E290, BAN1/KID2, JOY0, SUB2 (no source names them); the model of the dantob 0000/0DDB Falcon; the model of LHBL1/P2Y0 ('trucks').
- **Strategy name:** X1L, M0M2, 8SD, LA, LB2, A1C, JOY0, L2L, 300M/E290, SUB2, aa.bin, the dantob folders (87DA etc. are folder names), and the BOA 1GAB/BABY and every Mondeo code.
- **Engine codes and valves:** no fetched source gives them for most US codes.
- **Air metering:** the A/D channel that feeds each MAF-shaped curve. Until a run moves one channel at a time, 'MAF' from the ROM stays INFERENCE. The type of air meter in LA, LB2, the PE family and aa.bin.
- **Cylinders:** PIPsC for LA, L2L and the dantob strategies; the PE family (conflict 12).
- **Injection:** a bench with no CID or signature PIP cannot tell sequential injection from a fallback mode in the truck and KID2 strategies.
- **EEC-V:** ignition, cylinders from the ROM and fuel metering need the V2 8065 interrupts and HSO. The VID fields `1R23xx` and `2R23xx` are not decoded (`4U7AFSA` and `3U7AAMB` are the part numbers 4U7A-12A650-FSA and 3U7A-12A650-AMB [FS1]). Whether the MPON image is stock: its VID was edited by a tuner [EV] §4. Transmission for CDAN6 (JJE1), RZAU1 (MRA0) and the CDAN4 codes whose FS1 entry gives none (CCA1, FTE1, LJC1, GLS0, HDD0, JJT0, NYC0, RCX5, SPP5).
- **PATS:** traced in every EEC-V image ([PATS]); VID byte 9:FF13 is not a switch in any of them. Still unknown: the NGIC9 serial-EEPROM part, the RZASA/RZAU1 transponder cipher, the EBC register semantics behind the CDAN query, and which pins carry each PATS line.
- **Raw scan output:** the [SCAN] tools and output (curve scan, patch test, zeroing test) were run from a scratch crate and are not in the repo. The method is below so that it can be repeated.

## How the ROM columns were measured

**Air metering (FACT for each image's result; the vehicle side comes from the sources named).**

1. **Shape scan (static).** Every Ford word function in the ROM that starts with the X = 0xFFFF sentinel and descends to X = 0 was checked. A curve counts as **MAF-shaped** when all of these hold:
   - it has at least 12 points;
   - X is strictly descending;
   - the top X is between 0x3800 and 0x5400 (3.5-5.25 V in A9L's volts x 4096 scale);
   - Y never rises as X falls;
   - Y(top) / Y(lowest non-zero) is at least 20;
   - Y at half the top voltage is under 25 % of Y at the top (convex, exponential-looking).

   A9L's known MAF transfer at 0x8DE2 passes ([ENG] §6.2).
2. **Use test.** Each candidate curve's Y values were scaled by 1.25 in a copy of the image, and one word of a long FF/00 fill run was changed so that the 16-bit word sum (the Ford checksum) stays the same. A control copy changed two fill words by -0x100 and +0x100 instead. Each copy ran 3 s with a PIP square wave at cylinders/2 per rev and 1500 RPM, once with all A/D at 0x200 and once at 0x300, and RAM 0x000-0xFFF and the HSO log were compared with the unmodified run.
   - The control was clean in 76 of the 77 images tested (aa.bin is the exception).
   - Every MAF-shaped curve in a running 8061 image changes the run: about 75-320 RAM bytes differ, and the HSO stream first differs between event 205 and event 2176. The exceptions are ANTI (16 RAM bytes, no output change) and P3M (8065, no interrupts).
3. **Why not a zeroing test.** Zeroing a curve's reads also changes every run, but so does zeroing a control region inside the checksum range, because the checksum routine reads every byte. So zeroing results are not used.

**Validation against sources.** All 19 images of strategies a source calls MAF (GUFB, GUF1, GUFA, AHACB/VEX1) have the curve and use it. None of the 9 images a source calls speed density (LUX0, 8SD, dantob 87DA and 91DA) has one, nor do the 4 that are speed density by name or year only (LA3_SD, DC).

**How far to trust it.**
- A positive result is strong evidence of a MAF strategy, because no known speed-density image has one. It stays INFERENCE because the A/D channel was not identified.
- A negative result is weak. Known false negatives: A9L2's rewritten curve starts at 0x51EC, not at the sentinel; LA, LA3, LB2, PE and aa.bin keep an airflow-type curve in a different scale (X up to 0xE640, A/D left-justified) that the volts rule does not accept. Known false positives, exposed by the use test: A1C 0xB342 and JOY0 0xD168 are searched with an RPM-type input (0x1770), so they are RPM functions.
- 'Speed density' from the ROM is INFERENCE from absence alone, except where a source says so.

**Injector pattern (bench).** From the PIP sweeps [SW]: HSO events per PIP per channel in the last second of a run with a 50 % PIP square wave and all A/D at 0x200, each image at its own rate (cylinders/2 per rev; GSALI X2P and GSALC E1X at 4/rev, their 6-cylinder siblings at 3/rev). Each pulse is two HSO events.
- 'N ch once per cycle': N channels each pulse once per 720° (FACT). With N equal to the cylinder count this is sequential injection (INFERENCE). A9L is sequential (FACT, Outinj = 1 [ENG]).
- 'ch6, ch7 twice per cycle': two channels each pulsing once per rev, which is bank fire (INFERENCE).
- One channel, or 4x per cycle: UNKNOWN. The bench has no CID or signature PIP, so a sequential strategy may be in a fallback mode.
- Other periodic channels (ch2, ch4, ch8/ch9, narrow ch0/ch1 pulses) are left out; they are other outputs or unknown.

**Cylinders and ignition.** Cylinders are FACT from the run-time PIPsC index into Ford's RPM-constant table (cyl.tsv), or the static read for DC/LUX0 [IGN]; from the OpenEEC README for aa.bin ('2.8 V6'); and from the Falcon lists for dantob. The LA3 family, 8SD and the PE family have no RPM-constant table; their counts are INFERENCE from the displacement. Ignition is [IGN]'s classes A-D: 'SAW code present, off' means the SAW arithmetic exists and a calibration byte selects SPOUT; 'no SAW code' means none of the six SAW byte patterns occurs. The EDIS module type on the real car is INFERENCE from the SAW output.

**DCL.** From [DCL]. The two designs ('9600 group': Go CART CCR 0x92, DUCE at 0940-096E; '19200 group': CCR 0x93, port 092F, no DUCE) are an INFERENCE of [DCL]. Every DCL-on image starts with a 2400-baud UART handshake except DZA1. Whether a module has the CART chip and RS-485 pins fitted is UNKNOWN.

**EEC-V VID and banks (FACT [ROM]).** The VID text was read from the top 256 bytes of the VID bank (file offset 0x3FF06 in 256 KB images). 112 KB files were split at 0xE000; bank 1 is the half with the `27 FE 0C 20` header. For 256 KB files the bank order [0, 1, 8, 9] is INFERENCE (a strong one): the checksum alone allows several orders, and the content clues pick this one [EV] conflict K7. Bank similarity is equal bytes at equal offsets over bank 1.

## Sources

Ids used in the TSV `sources` column and in the inline tags. Repo paths are relative to the repo root. Web pages were fetched on 2026-11-20 and read as raw text unless the entry says 'search summary'.

### Repo files

| Id | Source | Where | What it gives |
|---|---|---|---|
| GOLD | Identity golden file | [emulator/tests/data/identity-golden.tsv](../../emulator/tests/data/identity-golden.tsv) | Scheme 3 strategy key of each of the 113 EEC-IV images; verdict Unknown for P3M (8065 code). Used for the key and images columns. |
| CAT | ROM catalogue | [research/09-calibrations/roms/public/catalog.tsv](roms/public/catalog.tsv) | File paths, sizes, the A9L-style zero-sum checksum search and flags. Every EEC-V row says '8065 multi-bank (not validated)'. |
| RD | Public ROM README | [research/09-calibrations/roms/public/README.md](roms/public/README.md) | Sources and Validation sections: the OpenEEC and kvitek descriptions (e.g. '1988 Thunderbird 2.3 turbo', '1985 Granada 2.8 V6, 8 KB', kvitek 'Mustang 89-93, E9ZF-12A650-AA'), the kvitek checksum failure, dantob = Australian Falcons. |
| ID | Strategy identity | [research/09-calibrations/strategy-identity.md](strategy-identity.md) | §3 the grouping (113 images, 53 ids), patched copies and instruction counts; §4 calibration ids and layouts; §5 why the A9L definition applies to GUFB only. |
| HWC | EEC-IV hardware codes | [research/05-hardware-io/boards/eec-iv/hardware-codes.tsv](../05-hardware-io/boards/eec-iv/hardware-codes.tsv) | Module hardware codes, catch codes, part numbers and vehicles from labels, forum lists and the owner; graded per row by the sources in boards/eec-iv/sources.md. |
| IGN | Ignition by strategy | [research/09-calibrations/ignition-by-strategy.md](ignition-by-strategy.md) | Classes A-D (EDIS SAW, SAW present but off, TFI, UNKNOWN), PIPsC cylinder counts (with research/05-hardware-io/edis-research/cyl.tsv), SAW channels and calibration bytes. |
| SW | PIP sweeps | [research/05-hardware-io/edis-research/sweep_3_1500.tsv](../05-hardware-io/edis-research/sweep_3_1500.tsv) | HSO events per PIP per channel in the last second of a PIP-only run at 1500 RPM (files sweep_2/3/4_1500.tsv). Read as the bench injector pattern (method below). |
| DCL | DCL by strategy | [research/06-diagnostics/dcl-research/dcl-by-strategy.md](../06-diagnostics/dcl-research/dcl-by-strategy.md) | §1-2 per-strategy DCL/CART code, Go CART CCR value and address, the 9600 (CCR 0x92, DUCE 0940-096E) and 19200 (CCR 0x93, port 092F, no DUCE) designs; scan.tsv and scan-8065.tsv beside it. |
| WS | Window scan | [research/06-diagnostics/dcl-research/window-scan.md](../06-diagnostics/dcl-research/window-scan.md) | Window accesses per image, including the 'EEC-V (8065) images' section (DUCE/HLOS 0F40-0F6E; CCAQA's 0F00/0F01 accesses). |
| T | Tools and community tables | [research/07-tools-and-community/tables.md](../07-tools-and-community/tables.md) | §3 BE bank rule, §4 Moates 2018 snapshot, §5 catch code to strategy ('A9L … 88–92'), §6 TunerPro XDF list ('T23B.xdf LA3/LB3 2.3 Turbo', 'LUX0.xdf DA1, DB1', NVMG8 'AU Falcon 5.0'). |
| EMU | Emulator README | [emulator/README.md](../../emulator/README.md) | Status table: M6 (112 of 113 images pass the health check), table discovery (2-D in 113, 1-D in 96), identity, the A9L-only engine simulator, routines and EDIS, 'Ignition … on A9L only'. |
| ENG | A9L engine simulator notes | [research/05-hardware-io/engine-sim-a9l.md](../05-hardware-io/engine-sim-a9l.md) | §6.2: Maf (0x250) is interpolated from curve 0x8DE2 on every PIP rise; the meter is on A/D ch6; Outinj = 1 (sequential). |
| BLD | Emulator build files | [emulator/definitions/builds/a9l-stock.toml](../../emulator/definitions/builds/a9l-stock.toml) | a9l-stock.toml (engine ford-302-ho-1989) and t4j1-on-boa.toml (T4J1 as the Mondeo/BOA stand-in, still refused by the loader). |
| SOF | Strategy on a foreign engine | [emulator/docs/plans/evidence/engine-physics/strategy-on-foreign-engine.md](../../emulator/docs/plans/evidence/engine-physics/strategy-on-foreign-engine.md) | CZAW0/T4J1 as the stand-in for the Mondeo and BOA; sequential injection INFERENCE. |
| EV | EEC-V plan | [emulator/docs/plans/eec-v.md](../../emulator/docs/plans/eec-v.md) | Status and Proofs 1-5 (V1 8065 core; all 39 EEC-V checksums sum to zero; boots to the I/O-expander poll; P3M main loop with the watchdog off); §1.1 targets; §1.3 BOB layout; §3.2 M4 bank orders; §4 reference images (CBR2 is RZAU1 by its VID; MPON's VID edited by a tuner); §10 open questions 8 and 13. |
| EVT | EEC-V targets report | [emulator/docs/plans/evidence/eec-v/eec-v-targets-report.md](../../emulator/docs/plans/evidence/eec-v/eec-v-targets-report.md) | §1.1-1.5 BOB (raw fordscorpio quotes: 'The new engine code is BOB …', external EDIS module, ABAR0/ABAT0, AMOK) and §2 Mondeo (Mk1 EEC-IV before 08/1996). |
| EVC | EEC-V census | [emulator/docs/plans/evidence/eec-v/scan-all.txt](../../emulator/docs/plans/evidence/eec-v/scan-all.txt) | Census walk counts (instructions per bank, ROMBANK counts) from reset and the 40 vectors; per-slot sha256 prefixes in survey.txt beside it; the census crate is in census/. |
| PATS | PATS trace | [research/06-diagnostics/pats.md](../06-diagnostics/pats.md) | Static trace of PATS in every EEC-V image (2026-11-22), each family checked by a second pass: the three designs, the enable switches (NGIC9 cal byte 1:20C3; CDAN code bytes 1:8597, 1:7B2C, 8:23AC; none in RZASA/RZAU1), the immobilised flags and what they stop, the DTCs and the emulator route per family. Per-image values from pats/tools/patsscan.py. |
| CALR | Calibrations README | [research/09-calibrations/README.md](README.md) | BOA targets 1GAA/1GAB/BABY (91GB-12A650-AA/AB/AC, EMA-100, 91-93, GTAS4 for 1GAA); EXIT, AMOK, CARD/QUIK/COSY, 7GYA, 8GHB. |
| G1 | 1GAA notes | [research/09-calibrations/1GAA/technical-notes.md](1GAA/technical-notes.md) | 1GAA technical notes and sources.md beside it (S5 sailorbob GTAS4; S8 Retro Rides EDIS-6; S9 the fordscorpio thread); one field report (Retro Rides): neither the 1GAA nor the BABY car in it had PATS. |
| G1B | 1GAB notes | [research/09-calibrations/1GAB/technical-notes.md](1GAB/technical-notes.md) | CONFLICT: some repair lists give the OE suffix AA for 1GAB. |
| CMP | BOA comparison | [research/09-calibrations/comparison.md](comparison.md) | 1GAA vs 1GAB vs BABY side by side; BABY hardware-interchangeable with 1GAA per a field report. |
| EDS | EDIS euro notes | [research/10-sources/edis/msns-findedis-euro.txt](../10-sources/edis/msns-findedis-euro.txt) | 'EDIS6 module up to 1995ish Mondeo V6 automatic'; 'The V6 Mondeo has a 6 post coil'. |

### Runs and bytes read for this catalogue

| Id | Source | Where | What it gives |
|---|---|---|---|
| SCAN | Catalogue ROM runs (2026-11-20) | this file, section 'How the ROM columns were measured' | Static shape scan for MAF-shaped curves and the checksum-preserving curve-scaling test, run on main 089278d for this catalogue; also the strings search for VID blocks. The raw output is not in the repo. |
| ROM | Image bytes read directly | research/09-calibrations/roms/public/ | VID text at the top of the VID bank, per-bank SHA-256 and copyright years, read from the images for this catalogue. |

### No source

| Id | Source | Where | What it gives |
|---|---|---|---|
| GK | General knowledge | no fetched source | A widely known fact that no fetched source states. Always labelled INFERENCE. |

### Web

| Id | Source | Where | What it gives |
|---|---|---|---|
| MS | Moates: Ford strategies supported | <https://shop.moates.net/pages/ford-strategies-supported> | Three lists (Binary Editor, Derek Fenwick's definitions, EEC Editor .def list), 'REASONABLY up to date as of 2020'. Quoted lines such as 'GUFB (Fox body MAF – manual)', 'CBAZ0 – ’94/95 5.0L trucks and 3.8L Thunderbirds', 'CDAN6 – ’96/97 4.6L Grand Marquis, Crown Victoria, Towncar'. |
| MX | Moates: box code to strategy cross reference | <https://shop.moates.net/pages/ford-box-code-strategy-vehicle-cross-reference> and <https://support.moates.net/ford-box-code-strategy-cross-reference/> | 'A9L = GUFB (88-93 'Fox body' V8 mustang 5-speed)', 'A9P = GUF1 (… auto)', 'T4M0 = CBAZA', 'LLX4 = CDAN4 (96-97 Cobra 4.6L 32v)', 'RCX5 = CDAN4 (97 Tbird 3.8L v6)', 'SLL4 = CTBAE (96 5.0 explorer ??? )'. |
| MC | Moates Strategies-to-Bins chart | <http://web.archive.org/web/20180820113057/http://support.moates.net:80/wp-content/uploads/2013/01/Strategies-to-Bins-Chart.xls> | Sheet 'Strategy vs Calibration' (Strategy, Code, Year, Model, Trim, Engine, Transmission, Comments), about 5,300 rows, last saved 2007-10-22. Some year ranges look like spreadsheet fill. |
| CT | CoreTuning strategy list | <https://www.coretuning.net/StrategyList/StrategyList.csv> | 8,399 rows (Model, SubType, Year, Filename, Catchword, Strategy, Interface); data behind https://www.coretuning.net/index.php/strategy. |
| XA | xanthefin 'EEC-IV Lista' | <https://web.archive.org/web/20260312044215/http://xanthe.cc/?lang=fi&a=09> | Catch code, software, part number, module type, model, engine, year, notes; includes the BOA, Mondeo and Escort Cosworth rows. The page says 'List can contain some errors'. |
| FS1 | FS1 product pages | <https://www.fs1inc.com/> (one page per catch code, e.g. …-1997-ford-mustang-f6zf-12a650-ee-ggl4.html) | Year, model, engine, transmission, emissions, part number, hardware code, module type 'FD-F11/FD-F12 (EEC-V)' per catch code (catalogue search fs1inc.com/catalogsearch/result/?q=<code>). A product exists for every US EEC-V catch code in this catalogue (CDAN4, CDAN6, CCAQA, CQAB1, RZAU1, RZASA), e.g. GLS0 F6PF-12A650-VA, RCX5 F6SF-12A650-AF, JJE1 F6PF-12A650-DFB (1996 Town Car), MRA0 4U7A-12A650-FSA, JHM1 3U7A-12A650-AMB, CBR2 4W7A-12A650-ACC. No product for MPON, which is not a catch code. |
| MCD | Moates CDAN4 page | <https://shop.moates.net/pages/96-97-mustang-3-8l-4-6l-2v-gt-4-6l-4v-cobra-town-car-thunderbird-etc-cdan4-strategy> | '… EDIS coil packs backed by a 36-1 crank trigger wheel, sequential injection for up to 8 injectors, MAF air metering and an electronically controlled 4R70W 4 speed automatic transmission or Tremec 5 speed manual'; coverage of 3.8 V6, 4.6 2V and 4.6 4V. |
| EA | EEC Analyzer free strategies | <https://www.eecanalyzer.net/index.php/free-strategies-calibrations> | Strategy folder grouping of the eecanalyzer files (CCAQA, CDAN4, CDAN6, CQAB1 and the not-imported CRAI8, CRAIC, CRAJ0, CVAE7, CVAF1 …). No vehicle text. |
| CDX | CDAN4 definition workbook | <https://www.eecanalyzer.net/index.php/free-strategies-calibrations> (file 'CDAN4', 61.52 KB) | Config sheet ChecksumStart8=2000, ChecksumEnd8=FFFF, ChecksumStart1=2000, ChecksumEnd1=FEFF, BankCount=2, PCMType=EEC_112K; scalars MAF_HI_ER/MAF_LO_ER; HEGO bank 2, IMRC and transmission tables. |
| DT | dantob/aus-eec at 1027e80 | <https://github.com/dantob/aus-eec/tree/1027e802715988f450380705a98b27036f38dcbb> | About: 'commented disassembly for Australian 6 cylinder falcon eec IV-V'. 87DA/7DBC_dir.txt and 7DBC_cmt.txt, 93DA/3DBC_dir.txt (VE table and MAP scaler), NGIC9/BIN-DECODER.txt (per catch code engine, transmission, axle, trim) and NGIC9_dir.txt; repo copies of the NGIC9 files in emulator/docs/plans/evidence/eec-v/web/dl-dantob/. |
| SPUD | AU Falcon SPUD project: PCM catch codes | <https://digi-ron.github.io/AU-Falcon-SPUD-Project/PCMBCM/PCM/CatchCodes/CatchCodes.html> | Catch code to series, transmission, engine and notes; 'considered incomplete indefinitely'; unconfirmed rule that 1*** and 2*** codes are S2/3 PCMs (Smartshield); S1 is Smartlock. |
| FM | fordmods Falcon catch codes | <https://www.fordmods.com/ecu-fuel-system-eec-f21/ecu-catch-codes-t30186-500.html> | Forum list: '7DAC EA Wagon 'S Pack' MPFI, Manual, 3.9', '7DBC EA 3.9 MPFI Auto', '0DBF - EB Auto 3.9 MPI', '1DCD EB 4Spd Auto', '3DBC ED GLi/Fairmont Sedan', '3DAC - 1994 ED Falcon, manual', '3DAC - 1994 XG 4.0L Manual. with Smartlock'. |
| TI | TI Performance tuning files | <https://www.tiperformance.com.au/library/tuning-files> | Falcon definitions and binaries per engine and transmission ('EA Falcon: 6 Cyl Auto, definition 7DBC, binary 7DBC'; 'EB-ED Falcon: 6 Cyl Auto, definition 3DBC'; '6 Cyl Manual, definition 3DAC'). |
| OE-LA3 | OpenEEC EEC-IV_LA3 README | <https://raw.githubusercontent.com/OpenEEC-Project/EEC-IV_LA3/master/README.md> | '1988 Ford Thunderbird (2.3T): Manual Transmission, VAF/VAM Strategy, Factory turbo'. |
| OE-X1L | OpenEEC EEC-IV_X1L README | <https://raw.githubusercontent.com/OpenEEC-Project/EEC-IV_X1L/master/README.md> | '1991 Ford Ranger (3.0): EFI-MA35G, Manual Transmission, Alpha-N Strategy'. |
| OE-M0M2 | OpenEEC EEC-IV_M0M2 README | <https://raw.githubusercontent.com/OpenEEC-Project/EEC-IV_M0M2/master/README.md> | '1990 Ford Ranger: EFI-MA35C, Manual Transmission, 'California' MAF Strategy, Dual plug'. |
| OE-SD8A | OpenEEC EEC-IV_SD8A README | <https://raw.githubusercontent.com/OpenEEC-Project/EEC-IV_SD8A/6-3-19/README.md> | '1988 Ford Ranger: EFI-SD8A, Manual Transmission 2.3, Speed Density Strategy, Single plug, distributor fired'. |
| OE-AA | OpenEEC EEC-IV_AA README | <https://raw.githubusercontent.com/OpenEEC-Project/EEC-IV_AA/master/README.md> | '1985 Ford Granada 5 speed manual 2.8 V6 (cologne engine)'; 'The FIRST UK Ford to have EEC-IV (as far as I know)'; 'no feedback EGO, no KAM'. |
| PF1 | passionford: tuning the EEC-IV ECU | <https://passionford.com/forum/ford-escort-rs-cosworth/314517-tuning-the-eec-iv-ecu.html> | sailorbob: 'a GHAJ0 strategy definition file … and the code from a small turbo Escort Cosworth 'ANTI' ecu'; 'The GGR chip is based upon the CARD binary file'. |
| PF2 | passionford post 4421081 | <https://passionford.com/forum/4421081-post3.html> | 'The difference between COSY ecu and ANTI ecu is the ANTI ecu has fixed a bug in the original coding. The CARD ecu fixes the same problem and also changes only a few bytes in these tables' (wastegate). |
| PF3 | passionford: ECU gurus question | <https://passionford.com/forum/technical-help-q-and-a/403573-ecu-gurus-question.html> | sailorbob: 'There's also meant to be two more, QUIK and TCA5'. |
| WP-ESC | Wikipedia: Ford Escort RS Cosworth | <https://en.wikipedia.org/wiki/Ford_Escort_RS_Cosworth> | 'From June 1994, the second generation model was produced featuring a smaller Garrett T25 turbocharger … the original Weber-Marelli IAW P8 installation was replaced by Ford EEC IV'; production 'February 1992 – January 1996'; infobox 'transmission = 5-speed Ferguson MT-75 manual', body 'an uprated five-speed gearbox as used in the Sierra Cosworth' with permanent four-wheel drive; '1,993 cc Cosworth YBP turbo I4 (1994–1996)' and elsewhere 'YPT'; 'single coil per cylinder'. |
| WP-AU | Wikipedia: Ford Falcon (AU) | <https://en.wikipedia.org/wiki/Ford_Falcon_(AU)> | Search summary (not re-read raw): series dates 1998-2002, Intech engines, HP 'recalibrated EEC V', E-Gas LPG mixer, BTR M93LE and T5 gearboxes. |
| WP-MUS | Wikipedia: Ford Mustang (fourth generation) | <https://en.wikipedia.org/wiki/Ford_Mustang_(fourth_generation)> | Search summary: 1996 GT SOHC 2V, Cobra DOHC 4V, 1996 V6 'new power train control module (PCM), the EEC-V', T-45 five-speed. |
| WP-MAR | Wikipedia: Mercury Marauder | <https://en.wikipedia.org/wiki/Mercury_Marauder> | Search summary: 2003 revival, 302 hp 4.6 DOHC V8, 4R70W for 2003 and 4R75W for 2004, built at St. Thomas, Ontario. |
| WP-DUR | Wikipedia: Ford Duratec V6 engine | <https://en.wikipedia.org/wiki/Ford_Duratec_V6_engine> | Search summary: Duratec 25, 2544 cc, 60° V6, introduced 1994, 170 hp; sequential multi-port injection. |
| VIN | Wikibooks: Ford VIN codes | <https://en.wikibooks.org/wiki/Vehicle_Identification_Numbers_(VIN_codes)/Ford/VIN_Codes> | Raw rows for WMI 2ME (Mercury car), model codes M74/M75, engine codes W (4.6 SOHC 2V) and V (4.6 DOHC 4V), plant X (St. Thomas). The VINs in the VID blocks were decoded offline against this table; the decode is INFERENCE. |
| M64 | mercury64/EEC-IV_8061_PocketSim | <https://github.com/mercury64/EEC-IV_8061_PocketSim/tree/c4102a76e1ad5d4974609e1bb76e5c6e3cb02034> | Source of the mercury64 images; RZASA folder with RZASA_210517.xdf (categories 'Mass Air', 'Fuel Injector', '4 BANK Definition File FOR 256K 4BANK FILE'); A9L2 folder with GUFX_220418.xdf; BIGBERTHA folder with AHAC2_211230.xdf. |
| SN | Stangnet thread 'EEC-V' | <https://stangnet.com/mustang-forums/threads/eec-v.778485/?amp=1> | Search summary: 'most of the 94-95 mustangs run on the EEC-IV … only the 3.8s did in 94 and 95'. |
| FSF | fordscorpio forum: BOB wiring, PATS bypass | <https://www.fordscorpio.co.uk/cgi-bin/yabb/YaBB.pl?board=Advice;action=display;num=1311583536> | Raw replies by one owner: #2 'there is NO BYPASS for PATS on an EECV management system … unless it is a really late one it will have a separate PATS Module'; #12 'Common BOA's are BABY, 1GAA and 1GAB / My BOB ECU is EXIT, (1996 year with separate PATS Module), and a 1998 I have as a spare (still with separate PATS Module), is TACK'. |
| FOC-M | obdtester FoCOM: Mondeo control units | <http://www.obdtester.com/focom-eculist/ford/mondeo> | Raw rows '2.5 Duratec-VE (EEC-V) 1996-1997', '2.5 Duratec-VE EEC-V MLF-427 1997', '… MLF-4G7 1998', '1.6 Zetec-E EFI … EEC-V … 1995-1998', '2.0 Zetec EEC-V 1995-1997'. |
| FOC-S | obdtester FoCOM: Scorpio control units | <http://www.obdtester.com/focom-eculist/ford/scorpio> | Raw rows '2.9 V6 24V (EEC-V,MLE-221A) 1995-1996' and '2.9 V6 24V (EEC-V) 1998'. |
| TP | TunerPro bin definitions | <https://tunerpro.net/downloadBinDefs.htm> | Search summary: the CDAN4 XDF is for 'full' binaries, 'only 256k 0189 EEC-V files'. |
| IATN | IATN tech help 59/4659 | <https://www.iatn.net/techhelp/59/4659/item> | Search summary only: a 1988 Turbo Coupe with a vane air meter. |
