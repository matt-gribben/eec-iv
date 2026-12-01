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

- **Rows:** 83. 57 EEC-IV strategies (scheme-3 keys, scheme 4 for P3M, covering 117 images) and 26 EEC-V groups (covering 79 images, with 35 keys).
- **Vehicle known, by the label of the vehicle column:**

  | Label | EEC-IV | EEC-V | All |
  |---|---|---|---|
  | FACT | 37 | 16 | 53 |
  | INFERENCE | 9 | 3 | 12 |
  | CONFLICT | 1 | 1 | 2 |
  | UNKNOWN | 8 | 8 | 16 |
  | Total | 57 | 26 | 83 |

- FACT means at least one source names the vehicle for this strategy. INFERENCE means the vehicle is reasoned (a patched copy or a file name) or rests on one forum list (0DBF). CONFLICT means sources disagree about the vehicle. UNKNOWN means no source names one.

## How it was built

- **Rows.**
  - EEC-IV: one row per identity key (scheme 3; scheme 4 for P3M, which is 8065 code) in [identity-golden.tsv](../../emulator/tests/data/identity-golden.tsv) (117 images, 57 keys). The key and image list come from that file; the checksum column comes from [catalog.tsv](roms/public/catalog.tsv).
  - EEC-V: since EEC-V V3b 8065 code has its own key (the walk by banks; scheme 4 since 2026-11-29, when its call sandbox began to run as the module does after start-up; [strategy-identity.md](strategy-identity.md) §7), and since V3c each group is a ledger with that key; CDAN4's members give 9 keys and CCAQA's 2, so those groups have one ledger per key (the others in `<GROUP>-<key8>` folders, each listed in the group's `MOVED.tsv`), joined here in one row per group. The 52 EEC-V images are grouped as the EEC-V census groups them: the census walk counts in [scan-all.txt](../../emulator/docs/plans/evidence/eec-v/scan-all.txt), the bank hashes in [survey.txt](../../emulator/docs/plans/evidence/eec-v/survey.txt), and the VID text in each image. The 39 images of 2026-11-20 give 8 groups: the eecanalyzer and dantob folders, with two splits the ROM shows. 22VA_NGICA2Z has its own code banks and VID name, and the two mercury64 'RZASA' files differ in every bank and name different strategies in their VID. The 12 images catalogued on 2026-11-23 (from pcmhacking, and RUTH from eecforum) add 4 members to NGIC9 and NGICA and 6 groups: ATAFF, CVAF1, JCOL (a tuner's patched CVAF1, its own group because its code banks differ), MPAL6, N9XJ6 and N9XL1. The 12ND image (roms/public/unknown-layout) has no code banks, so the census cannot place it; it is a note under NGIC9. The PYAF2 image added 2026-11-25 (EFIDynoTuning forum, a 2002 Explorer Sport Trac 4.0 SOHC) is a group of one by its bank hashes; it is not in the census yet.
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
- **Where the rows live.** Each strategy's row is its strategy ledger, `<NAME>/ledger.toml` beside this page (the EEC-V groups too, since EEC-V V3c), in the format of [ledger-format.md](../../emulator/docs/plans/ledger-format.md) §14: the vehicle columns in `[application.all]`, the ECU columns in `[features]`, and the name, catch codes, emulator support, notes and section in `[catalogue]`. The ledgers are the source. They were imported once from the survey rows (`tools/strategy-catalog/data.py`) by `import.py`, on 2026-11-21.
- **Regenerating.** Both files are written by [tools/strategy-catalog/gen.py](./tools/strategy-catalog/gen.py) from the ledgers, the source table in `sources.py` and the closing sections in `tail.md` beside it. Run `python3 research/09-calibrations/tools/strategy-catalog/gen.py .` from the repo root. It checks that the ledgers hold the 57 keys and 117 EEC-IV images of identity-golden.tsv, that the EEC-V ledgers cover the 79 EEC-V catalog rows (it lists none as ungrouped), that every image path exists, that every cell has a label and at least one defined source, that every ledger cites each source as the source table does, that every member's catch code is one its `catch_codes` cell lists, and that every relative link resolves. With `--check` it writes nothing and fails, naming the file, when the committed TSV or page differs from what the ledgers give; `tests/ledger_catalogue.rs` runs it so. Then `python3 research/09-calibrations/tools/strategy-catalog/check_tsv.py` reads the written TSV back, splitting on tabs only, and checks that every row has the header's 46 columns, that there are 83 unique keys (57 EEC-IV, 26 EEC-V; scheme 3, and scheme 4 for 8065 code), that every label cell is one of the four labels, and that the image lists total 117 and 79.
- **Privacy.** Six EEC-V images carry a VIN or part of one in their VID block (RZASA's MPON, RZAU1's CBR2, MPAL6, JCOL, ATAFF's RUTH and PYAF2's 2L2AAC_PYAF246, whose repo copy has VIN positions 12-17 overwritten with '*'), and two carry a tuner's contact string (MPON and JCOL). Their serial numbers and the contact strings were decoded offline and are not reproduced here; a vehicle cell may quote the first eight VIN characters (the make, model and engine code), which identify no vehicle.

### Columns that are the same for every EEC-IV row

- **Processor and banks:** 116 of 117 images are 8061 code in one bank; 115 pass the `eec-run` health check (emulator README, M6, for the 113 of the 2026-11-20 survey; [REG] for the two Sierra images added on 2026-11-25, of which 8BAC fails, see its row, and the two BOA images added on 2026-11-30, which pass). P3M is 8065 code in a 56 KB single-bank image. BE Help gives one bank for 1986-95 single-bank modules ([T] §3).
- **PATS:** no EEC-IV image has a VID block (a strings search for `.HEX*` and 'Copyright Ford' over the 113 of the survey finds nothing, [SCAN]; the two Sierra images added later were not searched), and no PATS routine has been identified. So PATS is UNKNOWN in every EEC-IV row except where a list notes an immobiliser (ANTI, 3DAC). One field report says the 1GAA and BABY cars in it had no PATS ([G1]); that no 1991-93 BOA module had PATS is INFERENCE.
- **Emulator support:**
  - GUFB is the only strategy with the full plant; ANY1 and VET1 (the 4.0 OHV) and T4J1 (CZAW0, the supercharged 3.8) run on their own engine profiles (native EDIS-6), and ANTI (GHAJ0, the Cosworth YB 2.0 turbo) on its own (native EDIS-4); each row says how far.
  - Every other 8061 strategy loads and runs. Generic 2-D table discovery works on all 113 images of the survey and finds no table routine in the two Sierra images. 1-D curve discovery works on 96; it does not work on LA, LA3, LA3_MAF, LA3_SD, LB2, the PE family or aa.bin.
  - The other native EDIS strategies (CZAW0's W4D2, CZAJL) have no plant profile.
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
| 48 | [`v4-ec264d6d`](#v4-ec264d6d87750ae6) | P3MA | 1 | Thunderbird 5.0 (8065 code) | FACT | UNKNOWN (U) | UNKNOWN | code (not run) | load and run |
| 49 | [`v3-c50e18b9`](#v3-c50e18b93ebbafe5) | UNKNOWN (0DDB) | 1 | Australian Falcon, model UNKNOWN | FACT | 6 (I) | TFI | none | load and run |
| 50 | [`v3-ab468791`](#v3-ab46879191442a0f) | 87DA | 2 | EA Falcon 3.9 MPFI | FACT | 6 (F) | TFI | none | load and run |
| 51 | [`v3-e03e313f`](#v3-e03e313fd374ed16) | 90DA | 1 | EB Falcon 3.9 auto | INFERENCE | 6 (I) | TFI | none | load and run |
| 52 | [`v3-e4b612dc`](#v3-e4b612dc7e7c56d2) | 91DA | 3 | EB/ED Falcon, auto | FACT | 6 (F) | TFI | none | load and run |
| 53 | [`v3-775a72c4`](#v3-775a72c473e8b2c1) | 93DA | 1 | '94 ED Falcon 4.0, manual | FACT | 6 (F) | TFI | none | load and run |
| 54 | [`v3-da984b60`](#v3-da984b6021ad34ff) | UNKNOWN (8BAB) | 1 | 1988-90 Sierra/Scorpio 2.0 DOHC (EFI-SD130), 8BAB | INFERENCE | 4 (I) | UNKNOWN | UNKNOWN | load and run (no tables) |
| 55 | [`v3-fa2e505b`](#v3-fa2e505b2173d10e) | UNKNOWN (8BAC) | 1 | 1988-90 Sierra/Scorpio 2.0 DOHC (EFI-SD130), 8BAC | INFERENCE | 4 (I) | UNKNOWN | UNKNOWN | loads; health check fails |
| 56 | [`v3-dc30578a`](#v3-dc30578a665ed111) | GTAS4 | 1 | 1991-93 Scorpio/Granada Cosworth 2.9 24V (BOA), 1GAA | FACT | 6: PIPsC [0xD701] = 6 (F) | EDIS-6 | no | load and run |
| 57 | [`v3-7af4e252`](#v3-7af4e252a55a96f0) | UNKNOWN: no source names it | 1 | 1991-93 Scorpio/Granada Cosworth 2.9 24V (BOA), BABY | FACT | 6: PIPsC [0xD829] = 6 (F) | EDIS-6 | no | load and run |
| 58 | [`v4-4dc617228db8e0c0`](#v4-4dc617228db8e0c0) | CDAN4 | 23 | '96-97 Mustang 3.8/4.6, T-Bird/Cougar | FACT | 6 or 8 (F) | EDIS + 36-1 (vendor) | no | load and run |
| 59 | [`v4-32de3b59a2d09fcb`](#v4-32de3b59a2d09fcb) | CDAN6 | 1 | '96-97 Panther 4.6 (Crown Vic or Town Car) | CONFLICT | 8 (I) | UNKNOWN | no | load and run |
| 60 | [`v4-bc2630d88ba9b65a`](#v4-bc2630d88ba9b65a) | CCAQA | 2 | '94-95 Mustang 3.8 / T-Bird 4.6 | FACT | A4X2 6; VML0 8 (I) | UNKNOWN | unclear | load and run |
| 61 | [`v4-8c6bc804d48b8ecb`](#v4-8c6bc804d48b8ecb) | CQAB1 | 1 | 1997 Explorer 5.0 auto | FACT | 8 (I) | UNKNOWN | no | load and run |
| 62 | [`v4-e8e5f8f0b72b8ca7`](#v4-e8e5f8f0b72b8ca7) | NGIC9 | 12 | AU Falcon 4.0 I6 (2000-02) | FACT | 6 (F) | UNKNOWN | no | load and run |
| 63 | [`v4-2914dbc5d617b7ef`](#v4-2914dbc5d617b7ef) | NGICA | 2 | AU Falcon ute and wagon, dedicated LPG | INFERENCE | 6 (F) | UNKNOWN | no | load and run |
| 64 | [`v4-f15b9cd149e24677`](#v4-f15b9cd149e24677) | RZAU1 | 1 | 2004 Panther 4.6 (Crown Vic / Grand Marquis) | FACT | 8 (I) | UNKNOWN | no | load and run |
| 65 | [`v4-031951bc721157d9`](#v4-031951bc721157d9) | RZASA | 1 | 2003-04 Mercury Marauder 4.6 DOHC | FACT | 8 (I) | UNKNOWN | no | load and run |
| 66 | [`v4-66746242c7de2640`](#v4-66746242c7de2640) | ATAFF | 1 | Mondeo Mk2 2.5 V6 (Duratec 25), manual (Europe, Genk-built 1996) | INFERENCE | 6 (F) | EDIS-6 | no | load and run |
| 67 | [`v4-b650ed58fbce005d`](#v4-b650ed58fbce005d) | CVAF1 | 16 | 1999-2000 Mustang GT 4.6 2V | FACT | 8 (F) | coil per cyl. (DTCs) | no | load and run |
| 68 | [`v4-d50c4078633b6732`](#v4-d50c4078633b6732) | CVAF1 with patched code | 1 | Mustang 4.6 (CVAF1), tuner-edited | INFERENCE | 8 (I) | UNKNOWN | no | load and run |
| 69 | [`v4-97deb6b3d5b7b909`](#v4-97deb6b3d5b7b909) | MPAL6 | 1 | 2000-01 Ford F-150 5.4 V8 auto | FACT | 8 (I) | UNKNOWN | no | load and run |
| 70 | [`v4-76ae39429127a901`](#v4-76ae39429127a901) | N9XJ6 | 1 | AU Falcon Series 1 Fairmont 4.0 I6 auto | FACT | 6 (F) | waste spark (source) | no | load and run |
| 71 | [`v4-3b9dbef434d9015c`](#v4-3b9dbef434d9015c) | N9XL1 | 1 | AU Falcon Series 1 Futura, 4.0 I6 auto | FACT | 6 (F) | UNKNOWN | no | load and run |
| 72 | [`v4-e348b5c5b1c5cc0b`](#v4-e348b5c5b1c5cc0b) | PYAF2 | 1 | 2002 Explorer Sport Trac, 4.0 SOHC V6, automatic | FACT | UNKNOWN from the ROM; a V6 by the engine [EFI1] (U) | UNKNOWN | UNKNOWN | load and run |
| 73 | [`v4-9e91ef43fe042a39`](#v4-9e91ef43fe042a39) | CRAJ0 | 2 | not researched (imported 2026-11-25) | UNKNOWN | UNKNOWN: not researched (U) | UNKNOWN | UNKNOWN | load and run |
| 74 | [`v4-3de82d86d1885629`](#v4-3de82d86d1885629) | CVAE7 | 3 | not researched (imported 2026-11-25) | UNKNOWN | UNKNOWN: not researched (U) | UNKNOWN | UNKNOWN | load and run |
| 75 | [`v4-3d6592fdb66d9d2e`](#v4-3d6592fdb66d9d2e) | KMAK6 | 1 | not researched (imported 2026-11-25) | UNKNOWN | UNKNOWN: not researched (U) | UNKNOWN | UNKNOWN | load and run |
| 76 | [`v4-f92b98af2d264238`](#v4-f92b98af2d264238) | RVAF3 | 1 | not researched (imported 2026-11-25) | UNKNOWN | UNKNOWN: not researched (U) | UNKNOWN | UNKNOWN | load and run |
| 77 | [`v4-97d25a6ea561c7e8`](#v4-97d25a6ea561c7e8) | RVAFB | 1 | not researched (imported 2026-11-25) | UNKNOWN | UNKNOWN: not researched (U) | UNKNOWN | UNKNOWN | load and run |
| 78 | [`v4-33bf4f1f5ed7b3de`](#v4-33bf4f1f5ed7b3de) | RYAF0 | 1 | not researched (imported 2026-11-25) | UNKNOWN | UNKNOWN: not researched (U) | UNKNOWN | UNKNOWN | load and run |
| 79 | [`v4-f335e626f6a3634d`](#v4-f335e626f6a3634d) | RYAK1 | 1 | not researched (imported 2026-11-25) | UNKNOWN | UNKNOWN: not researched (U) | UNKNOWN | UNKNOWN | load and run |
| 80 | [`v4-d56c58788cae9aa9`](#v4-d56c58788cae9aa9) | RYAL0 | 1 | not researched (imported 2026-11-25) | UNKNOWN | UNKNOWN: not researched (U) | UNKNOWN | UNKNOWN | load and run |
| 81 | [`v4-7e0aa9cc7544d2ae`](#v4-7e0aa9cc7544d2ae) | ABAR0 | 1 | 1995 Scorpio Cosworth 2.9 24V (BOB), automatic, EXIT | FACT | 6 (F) | EDIS-6 | UNKNOWN | load and run |
| 82 | [`v4-a9d971a2b28750c9`](#v4-a9d971a2b28750c9) | NGVB5 | 1 | 2001-02 AU2 Falcon XR8 5.0 V8, manual, 22CA | FACT | 8 (I) | UNKNOWN | UNKNOWN | load and run |
| 83 | [`v4-a732032110830e46`](#v4-a732032110830e46) | NGVC0 | 1 | 2001-02 AU2 Falcon XR8 5.0 V8, automatic, 22NA | FACT | 8 (I) | UNKNOWN | UNKNOWN | load and run |

## Strategies

### European EEC-IV: Escort RS Cosworth, Granada, Sierra and Scorpio

#### v3-39262206ff495d80

**GHAJ0**, EEC-IV, 1 image: `GHAJ0/roms/ANTI.bin`.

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
| Fuel metering | MAF: fuel and spark follow A/D 6 once HSI2 has edges; with no edges on HSI2 it sends no injector pulses (the bare bench [SW]); four sequential injectors on HSO 0-3 (research/05-hardware-io/anti-definition/profile-trace.md) | FACT | IGN, SW |
| Transmission | 5-speed manual, permanent four-wheel drive (gearbox model left out: the infobox and the body text name different units) | FACT | WP-ESC |
| Part no. / module | ANTI = V95AB-12A650-AB, SMD-490 (COSY V95AB-12A650-AA; CARD V93AB-12A650-CA, SMD-190; QUIK SMD-190) | FACT | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @4322 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | EDIS-4: SAW on HSO ch8, type byte 0xcf36 = 4 [IGN] \| 'single coil per cylinder' [WP-ESC] | CONFLICT | IGN, WP-ESC |
| DCL / CART | 9600 group: DCL on; Go CART CCR 0x92 at 5a2c | FACT | DCL |
| DUCE | used (0940-096E) | FACT | DCL |
| PATS | list note 'PATS' on the ANTI row (the list says it 'can contain some errors'); no PATS routine identified in the ROM | FACT | XA, SCAN |
| Emulator support | verified ledger: definition (its lookups confirmed on ANTI under the census's part-load run), cal, labels, key cycle with KAM 0x0694-0x07FF (the key-on BP kept), self-test codes decoded from STO on LSO 5 with STI on ad11 (the EGO channel; KOEO starts at key-on below 559 counts), the KOEO bench (passes 111 with A/C low, the EDIS key-on IDM pulse, MAP at 152 Hz and OCC following the pump, the wastegate duty on HSO 6 and the canister purge on DUCE 2; the pump monitor on ad4 following the pump, read only in KOER) and the dashboard (the module's own readings; closed loop read as its open-loop flag clear with every chain item passing), and the engine plant: native EDIS-4 from the type byte 0xCF36 (SAW on HSO 8, 2 PIPs per revolution), four sequential injectors on HSO 0-3, ISC and EVR on DUCE channels 0 and 1, MAP held at 152 Hz (latched as BP at key-on) and CID driven; on its own engine, the Cosworth YB 2.0 turbo with its turbocharger (the plant drives HSI2 from the manifold through the module's own MAP curve 0xD2D2, so BP latches the baro at key-on and the module closes its boost loop on the plant: it holds its target at full throttle, and its overboost cut, load limit, MAP-fault and sensor-fault paths trip as the ROM decides, codes 353, 128, 126 and 113; the plant measures the wastegate solenoid's duty on HSO 6), it starts hot from the key alone or on the dyno (from the starter it floods at 20 C and below: the plant has no port wall film for its start fuel), syncs on CID with no stored code, idles hot at about 872 rpm, closes the loop with lambda within 3 % of 1, at 6800 rpm on the dyno skips the main injection (no pulse until the closed loop has gone rich, then a top-up pulse fitted to the time left on every injector) and enters KOER with its engine ID 20; KOEO under the engine plant passes (111); and the start phase from its own flags and closed-loop chain | FACT | EMU, ID |

- [PF2]: the ANTI module fixed a bug in the original (COSY) code; CARD fixes the same bug and changes a few wastegate table bytes.
- [PF1]: sailorbob published a GHAJ0 definition with the ANTI code.
- [IGN] 'ANTI caveats': it needs its own input model before its fuel and spark can be judged.
- Turbo clues from the definition census (research/05-hardware-io/anti-definition/): spark RPM axes run to 6700 rpm and load axes to 55706 counts (about 1.7 if 32768 is 1.0, so boost, INFERENCE); the spark limit 0xD5CC falls to 0-8 deg in its top load rows; open-loop lambda 0x032E is 25344 at WOT (about 0.77, INFERENCE); a closed-loop PI controller (0x7915-0x7E2E) takes the HSI2 frequency through 0xD2D2 and 0xC5C4 and writes duty 0x02E0 to HSO 6 (HSO 7 when byte 0xD878 = 14), aiming at about 59.5 inHg abs (1 bar boost) at WOT (wastegate control and the inHg scale INFERENCE); overboost cuts fuel through fault 0x43 (FACT, run). HSI2 is a frequency MAP sensor (byte 0xC4D8 = 1): it is the measured value of that controller, and BP 0x0757 is MAP latched at key-on with the engine stopped (FACT, runs; research/05-hardware-io/anti-definition/trace-4.md).

#### v3-a32e7c74e0f01d4c

**UNKNOWN (AA)**, EEC-IV, 1 image: `a32e7c74/roms/aa.bin`.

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

#### v3-da984b6021ad34ff

**UNKNOWN (8BAB)**, EEC-IV, 1 image: `da984b60/roms/8BAB.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN (no source names the strategy; [XA] gives the part number and module type only) | UNKNOWN | XA, TP3325 |
| Catch codes | 8BAB (file name) | INFERENCE | TP3325, XA |
| Vehicle | Ford Sierra/Scorpio 2.0 DOHC | INFERENCE | XA, TP3325 |
| Years | 1988-90 | INFERENCE | XA |
| Market | Europe | INFERENCE | XA, TP3325 |
| Engine code | UNKNOWN (no source fetched gives it) | UNKNOWN | XA |
| Displacement (L) | 2.0 | INFERENCE | XA |
| Cylinders | 4 (a 2.0 DOHC) | INFERENCE | XA, GK |
| Valves | UNKNOWN (no source fetched gives it) | UNKNOWN | XA |
| Aspiration | naturally aspirated | INFERENCE | XA, GK |
| Fuel metering | UNKNOWN: not traced yet (stub added 2026-11-25) | UNKNOWN | XA |
| Transmission | UNKNOWN (no source fetched gives it) | UNKNOWN | XA |
| Part no. / module | module EFI-SD130 | INFERENCE | XA |
| Processor | 8061 | FACT | GOLD, REG |
| Banks | 1 (32 KB image) | FACT | CAT |
| Checksum | word sum 2000-9ffe = 0000; no checksum table found | FACT | CAT, GOLD |
| Ignition | UNKNOWN: not traced yet (stub added 2026-11-25) | UNKNOWN | XA |
| DCL / CART | UNKNOWN: not traced yet (stub added 2026-11-25) | UNKNOWN | XA |
| DUCE | UNKNOWN: not traced yet (stub added 2026-11-25) | UNKNOWN | XA |
| PATS | UNKNOWN: no VID block searched and no PATS routine identified; not traced yet (stub added 2026-11-25) | UNKNOWN | XA |
| Emulator support | load and run: health check passes; no 2-D or 1-D table routine found; no plant, self-test decode or definition | FACT | REG, GOLD |

- Added 2026-11-25 from a public download [HUNT]; not in the 2026-11-20 survey.

#### v3-fa2e505b2173d10e

**UNKNOWN (8BAC)**, EEC-IV, 1 image: `fa2e505b/roms/8BAC.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN (no source names the strategy; [XA] gives the part number and module type only) | UNKNOWN | XA, TP3325 |
| Catch codes | 8BAC (file name) | INFERENCE | TP3325, XA |
| Vehicle | Ford Sierra/Scorpio 2.0 DOHC | INFERENCE | XA, TP3325 |
| Years | 1988-90 | INFERENCE | XA |
| Market | Europe | INFERENCE | XA, TP3325 |
| Engine code | UNKNOWN (no source fetched gives it) | UNKNOWN | XA |
| Displacement (L) | 2.0 | INFERENCE | XA |
| Cylinders | 4 (a 2.0 DOHC) | INFERENCE | XA, GK |
| Valves | UNKNOWN (no source fetched gives it) | UNKNOWN | XA |
| Aspiration | naturally aspirated | INFERENCE | XA, GK |
| Fuel metering | UNKNOWN: not traced yet (stub added 2026-11-25) | UNKNOWN | XA |
| Transmission | UNKNOWN (no source fetched gives it) | UNKNOWN | XA |
| Part no. / module | module EFI-SD130 | INFERENCE | XA |
| Processor | 8061 | FACT | GOLD, REG |
| Banks | 1 (32 KB image) | FACT | CAT |
| Checksum | word sum 2000-9ffe = 0000; no checksum table found | FACT | CAT, GOLD |
| Ignition | UNKNOWN: not traced yet (stub added 2026-11-25) | UNKNOWN | XA |
| DCL / CART | UNKNOWN: not traced yet (stub added 2026-11-25) | UNKNOWN | XA |
| DUCE | UNKNOWN: not traced yet (stub added 2026-11-25) | UNKNOWN | XA |
| PATS | UNKNOWN: no VID block searched and no PATS routine identified; not traced yet (stub added 2026-11-25) | UNKNOWN | XA |
| Emulator support | loads; the health check fails (illegal opcode, then watchdog resets): the boot writes 0xAAAA to 0x1E00 and reads it back (403A-404D), the emulator's memory answers, so Rf0 bit 2 is set and the code later jumps through the word at 0x1FF2 (3FD8-3FE3), which holds 0, and runs into RAM; no table routine found; no plant, self-test decode or definition | FACT | REG, GOLD |

- Added 2026-11-25 from a public download [HUNT]; not in the 2026-11-20 survey.
- Whether a production module answers at 0x1E00 is a host fact (UNKNOWN). With nothing there the probe reads back otherwise and Rf0 bit 2 stays clear (INFERENCE from the code at 403A-404D).

#### v3-dc30578a665ed111

**GTAS4**, EEC-IV, 1 image: `GTAS4/roms/1GAA.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | GTAS4 | FACT | CALR, G1 |
| Catch codes | 1GAA | FACT | OWN30, XA |
| Vehicle | Ford Scorpio / Granada Cosworth 2.9 24V | FACT | XA, CALR |
| Years | 1991-93 | FACT | XA, CALR |
| Market | Europe | INFERENCE | XA |
| Engine code | BOA | FACT | CALR, G1 |
| Displacement (L) | 2.9 | FACT | XA, CALR |
| Cylinders | 6 (a 2.9 V6): PIPsC [0xD701] = 6 | FACT | XA, CALR, BOA |
| Valves | 24 | FACT | XA, CALR |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF (ad6, curve 0xC02A); barometer inferred from load at WOT ([0xC2FA] = 0); two HEGOs (ad11, ad4); EGR with pressure feedback (EGR type [0xD494] = 1: PFE on ad12, the vacuum regulator on LSO 2) | FACT | BOA |
| Transmission | four-speed automatic (A4LD class): the image drives a converter clutch (HSO 1) and a 3-4 shift solenoid (LSO 4) | INFERENCE | BOA |
| Part no. / module | 91GB-12A650-AA, module EMA-100 | FACT | XA, CALR |
| Processor | 8061 | FACT | GOLD, REG |
| Banks | 1 (56 KB image) | FACT | CAT |
| Checksum | 2000-dffe @37e0 sums to zero | FACT | CAT, GOLD |
| Ignition | EDIS-6: type byte [0xD6F4] = 4; SAW on HSO 5 | FACT | CALR, G1, BOA |
| DCL / CART | on, 19200 design (X1L's DCL code at moved addresses): start-up CCR 0x98 at 0x2158 (UART, 2400), Go CART CCR 0x93 at 0x4D1C; command table 0x51B1 | FACT | DCL |
| DUCE | none | INFERENCE | DCL, BOA |
| PATS | none on the 1GAA and BABY cars of one field report | FACT | G1 |
| Emulator support | verified ledger, complete to agent-tools.md section 6 (research/05-hardware-io/boa-definition/COMPLETE.md): every lookup, scalar and flag its code reads defined and traced (no lookup undefined after the census and every routine, every calibration read inside an entry, no read heat left outside the ROM checksum), ported from ANY1 (58665f2f) and then traced code area by code area; cal, labels, key cycle with KAM 0x0700-0x07FF, self-test (KOEO on the bench and the car, the kickdown prompt answered; KOER), stored codes (obd), wire faults on every external analogue input with the code each sets, the DCL link at 19200 (handshake, PIDs, codes, KOEO and KOER over DCL, the scan tool), the dashboard, bench, engine and phase; on its own engine, the BOA, with the A4LD automatic, it starts, idles at about 720 rpm, closes the loop, shifts 3-4 and locks the converter. Open items are listed in COMPLETE.md section 6 | FACT | BOA |

- Added 2026-11-30 from an owner-supplied image [OWN30]; the first public-corpus BOA image.
- Ported from ANY1 (58665f2f): 93 % of the walked code aligns in order (research/05-hardware-io/boa-definition/GTAS4.md).

#### v3-7af4e252a55a96f0

**UNKNOWN: no source names it**, EEC-IV, 1 image: `7af4e252/roms/BABY.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | UNKNOWN: no source names it; its code is a revision of GTAS4's (1GAA) (BABY.md section 1), so GTAS4 or a later GTAS is INFERENCE | UNKNOWN | CALR, CMP |
| Catch codes | BABY | FACT | OWN30, XA |
| Vehicle | Ford Scorpio / Granada Cosworth 2.9 24V | FACT | XA, CALR |
| Years | 1991-93 | FACT | XA, CALR |
| Market | Europe | INFERENCE | XA |
| Engine code | BOA | FACT | CALR, G1 |
| Displacement (L) | 2.9 | FACT | XA, CALR |
| Cylinders | 6 (a 2.9 V6): PIPsC [0xD829] = 6 | FACT | XA, CALR, BABYT |
| Valves | 24 | FACT | XA, CALR |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF (ad6, curve 0xC03A); barometer inferred from load at WOT ([0xC30A] = 0); two HEGOs (ad11, ad4); EGR with pressure feedback (EGR type [0xD59A] = 1: PFE on ad12, the vacuum regulator on LSO 2) | FACT | BABYT |
| Transmission | four-speed automatic (A4LD class): the image drives a converter clutch (HSO 1) and a 3-4 shift solenoid (LSO 4) | INFERENCE | BABYT, BOA |
| Part no. / module | 91GB-12A650-AC, module EMA-100 | FACT | XA, CALR |
| Processor | 8061 | FACT | GOLD, REG |
| Banks | 1 (56 KB image) | FACT | CAT |
| Checksum | 2000-dffe @38b6 sums to zero | FACT | CAT, GOLD |
| Ignition | EDIS-6: type byte [0xD81C] = 4; SAW on HSO 5 | FACT | CALR, G1, BABYT |
| DCL / CART | on, 19200 design (1GAA's DCL code at moved addresses): start-up CCR store at 0x217E, Go CART at 0x4DFA; command table 0x528F | FACT | DCL |
| DUCE | none | INFERENCE | DCL, BABYT |
| PATS | none on the 1GAA and BABY cars of one field report | FACT | G1 |
| Emulator support | verified ledger, complete to agent-tools.md section 6 (research/05-hardware-io/boa-definition/COMPLETE.md): GTAS4's entries ported by matching code and placed on BABY's own bytes, and BABY's additions (the latched alternate mode, the open-loop lambda floor) traced; cal, labels, key cycle with KAM 0x0700-0x07FF, self-test (KOEO with the kickdown prompt answered; KOER), stored codes (obd), wire faults on every external analogue input, the DCL link at 19200, the dashboard, bench, engine and phase; on the BOA with the A4LD it starts, idles, closes the loop and shifts as 1GAA. Open items are listed in COMPLETE.md section 6 | FACT | BABYT |

- Added 2026-11-30 from an owner-supplied image [OWN30]; the first public-corpus BOA image.
- Its code is a revision of GTAS4's (1GAA): 98 % of its walked code aligns with 1GAA's in order, at moved addresses, and 97 % of its calibration bytes are 1GAA's in order [BABYT].

### Fox-body Mustang 5.0 MAF (GUFB, GUF1, GUFA)

#### v3-2c550ab8f545f046

**GUFB**, EEC-IV, 10 images: `GUFB/roms/dantob-a9l.BIN`, `GUFB/roms/A3M.BIN`, `GUFB/roms/A3M1.BIN`, `GUFB/roms/A3M2.BIN`, `GUFB/roms/A9M.BIN`, `GUFB/roms/D3D.BIN`, `GUFB/roms/S0Z.BIN`, `GUFB/roms/X3Z.BIN`, `GUFB/roms/kvitek-a9l.BIN`, `GUFB/roms/A9L.bin`.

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

**GUFB with patched code**, EEC-IV, 1 image: `e449c592/roms/A9L2_220405.bin`.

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

**GUF1**, EEC-IV, 4 images: `d444a58c/roms/A9P.BIN`, `d444a58c/roms/A9T.BIN`, `d444a58c/roms/C3W.BIN`, `d444a58c/roms/C3W1.BIN`.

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

**GUFA**, EEC-IV, 2 images: `GUFA/roms/8LD.BIN`, `GUFA/roms/A9S.BIN`.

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

**DC**, EEC-IV, 3 images: `3f861e08/roms/DC.BIN`, `3f861e08/roms/DE.bin`, `3f861e08/roms/eecanalyzer-lux0-de.BIN`.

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

**LUX0**, EEC-IV, 3 images: `ee58d488/roms/DA1.BIN`, `ee58d488/roms/DB1.BIN`, `ee58d488/roms/mercury64-da1.bin`.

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

**CBAZA**, EEC-IV, 9 images: `CBAZA/roms/FCL0.BIN`, `CBAZA/roms/J4J1.BIN`, `CBAZA/roms/L4C1.BIN`, `CBAZA/roms/S4M1.BIN`, `CBAZA/roms/T4M0.BIN`, `CBAZA/roms/U4P0.BIN`, `CBAZA/roms/W4H0.BIN`, `CBAZA/roms/ZA0.BIN`, `CBAZA/roms/T4M02.bin`.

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

**CBAZ0**, EEC-IV, 1 image: `CBAZ0-0435285a/roms/HUG2.BIN`.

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

**CBAZ0**, EEC-IV, 1 image: `CBAZ0-a8fe93d3/roms/P5X0.bin`.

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

**CZAW0**, EEC-IV, 1 image: `CZAW0-e708e5b1/roms/T4J1.BIN`.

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
| Aspiration | supercharged (SC) | INFERENCE | MC, WTB |
| Fuel metering | MAF: MAF-shaped curve 0xD9A6 changes a run when scaled; bench injectors: 6 ch once per cycle (sequential, INFERENCE [SOF]) | INFERENCE | SCAN, SW, SOF |
| Transmission | manual (M5R2 five-speed) | INFERENCE | WTB |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-fffc @4202 sums to zero in 1 of 1 | FACT | CAT, RD |
| Ignition | EDIS-6: SAW on HSO ch8, table 0x545a; no type guard found | FACT | IGN |
| DCL / CART | 9600 group: DCL on; Go CART CCR 0x92 at 5bb0 | FACT | DCL |
| DUCE | used (0940-096E) | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | verified ledger: definition (its lookups confirmed on T4J1 under the census's part-load run), cal, labels, key cycle with KAM 0x0728-0x08FF, self-test codes decoded from STO on LSO 5 with STI on ad11 (the EGO1 channel), the KOEO bench (passes 111 with A/C low, the EDIS key-on IDM pulse, BP at 159 Hz, OCC following the pump, three fans on HSO 6, HSO 7 and DUCE 3, EVR and CANP, and the pump monitor on ad4) and the dashboard (the module's own readings; closed loop read as its open-loop flag clear with every chain item passing), and the engine plant: native EDIS-6 with no selector (SAW on HSO 8, 3 PIPs per revolution, the IDM line resting high), six sequential injectors on HSO 0-5 in two banks, ISC and EVR on DUCE channels 0 and 1, BP and CID driven; on its own engine, the supercharged 3.8 (INFERENCE) with its Eaton M90 Roots blower, intercooler and vacuum bypass vented by SBS on LSO 4, the fuel it commands open loop at 20 C is delivered within 1.5 %, it starts from the key alone or on the dyno, syncs on CID with no stored code, idles hot at about 750 rpm, closes the loop with lambda within 3 % of 1, runs to the plant's 6400 rpm in neutral under its 7000 rpm limit and enters KOER with its engine ID; KOEO under the engine plant passes (111) with the plant mirroring the pump on ad4, and the key left at On stores no code; and the start phase from its own flags and 16-item closed-loop chain | FACT | EMU, ID |

- [IGN] still gives this strategy's vehicle as UNKNOWN; [MS] and [CT] name it.
- It is the engine-physics stand-in for the Mondeo and the BOA [SOF].

#### v3-8c36ca25459ce942

**CZAW0**, EEC-IV, 1 image: `CZAW0-8c36ca25/roms/W4D2.bin`.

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

**CZAJL**, EEC-IV, 1 image: `CZAJL/roms/DZA1.bin`.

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

**GURE**, EEC-IV, 2 images: `GURE/roms/C0S.BIN`, `GURE/roms/L0E1.BIN`.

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

**GSALC**, EEC-IV, 2 images: `GSALC/roms/E1X.bin`, `GSALC/roms/W1M.BIN`.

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

**GSALI**, EEC-IV, 7 images: `GSALI/roms/M2Y.BIN`, `GSALI/roms/X1A2.BIN`, `GSALI/roms/X2P.bin`, `GSALI/roms/Z1Z2.bin`, `GSALI/roms/GSALI_M2Y.BIN`, `GSALI/roms/GSALI_X2P.bin`, `GSALI/roms/GSALI_Z1Z2.bin`.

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

**AHACB**, EEC-IV, 3 images: `c5684ca9/roms/HOG0.bin`, `c5684ca9/roms/VEX1.bin`, `c5684ca9/roms/WAY1.BIN`.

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

**AHACB**, EEC-IV, 1 image: `b6cca376/roms/BERTHA.bin`.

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

**AHACA**, EEC-IV, 2 images: `AHACA-2ae6734f/roms/BIO0.bin`, `AHACA-2ae6734f/roms/MOB1.BIN`.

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

**AHACA**, EEC-IV, 1 image: `AHACA-89c72f58/roms/AKC0.BIN`.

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

**LHBL0**, EEC-IV, 1 image: `9b7813e5/roms/C3P1.BIN`.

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

**LHBL0**, EEC-IV, 3 images: `cac645bb/roms/C3P2.bin`, `cac645bb/roms/C3P3.bin`, `cac645bb/roms/ICY1.bin`.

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

**LHBL1**, EEC-IV, 1 image: `LHBL1/roms/P2Y0.bin`.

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

**LHBL2**, EEC-IV, 2 images: `d9f7c296/roms/ALT0.bin`, `d9f7c296/roms/LHBL0.bin`.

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

**UNKNOWN (A1C)**, EEC-IV, 1 image: `46736244/roms/A1C.bin`.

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

**ANY1**, EEC-IV, 8 images: `58665f2f/roms/ANY1.bin`, `58665f2f/roms/GUM0.bin`, `58665f2f/roms/HAG0.bin`, `58665f2f/roms/KIP0.bin`, `58665f2f/roms/LAG0.bin`, `58665f2f/roms/M3Y.bin`, `58665f2f/roms/NAP2.bin`, `58665f2f/roms/RAT1.bin`.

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
| Fuel metering | MAF (ad6, curve 0xC02A); barometer inferred from load at WOT (0xC2FA = 0); two HEGOs (ad11, ad4) | FACT | SCAN, SW, IGN |
| Transmission | 4 images with no gearbox control (0xD71E = 0: ANY1, GUM0, HAG0, NAP2) and 4 that drive a converter clutch and a 3-4 shift solenoid (0xD71E = 2: KIP0, LAG0, M3Y, RAT1) | INFERENCE | CT, MC |
| Part no. / module | UNKNOWN | UNKNOWN | XA |
| Processor | 8061 | FACT | GOLD, EMU |
| Banks | 1 (56 KB image) | FACT | CAT, T |
| Checksum | 2000-dffe @3848 sums to zero in 8 of 8 | FACT | CAT, RD |
| Ignition | EDIS-6: type byte [0xd712] = 4 in all 8; SAW on HSO ch5 (shares the SPOUT channel) | FACT | IGN |
| DCL / CART | 19200 group: DCL on; Go CART CCR 0x93 at 4d86 | FACT | DCL |
| DUCE | none | FACT | DCL |
| PATS | UNKNOWN: no VID block in the image and no PATS routine identified | UNKNOWN | SCAN |
| Emulator support | verified ledger: definition (its lookups confirmed on ANY1, GUM0, HAG0 and NAP2; withheld from KIP0, LAG0, M3Y and RAT1, whose axes differ), cal, labels, key cycle with KAM 0x0700-0x07FF, self-test codes decoded from STO on HSO 9 (fast-block digits sent second, third, first), the KOEO bench (A/C held low, the IDM heartbeat on HSI 7; KOEO passes 111 on ANY1, GUM0, HAG0 and NAP2, while the four automatic members send 629 and 566, outputs the bench does not follow) and the dashboard (the module's own readings; closed loop read as its open-loop flag clear with every closed-loop chain item passing, no sequential-fuel flag; Target AFR from its own stoichiometric 14.64), and the engine plant: native EDIS-6 (type byte 4, SAW on HSO 5, 3 PIPs per revolution), two injector banks of three cylinders and ISC from HSO 8; on the dyno the fired advance is its spark word and follows its own spark table; on its own engine, the 4.0 OHV (its definition file's geometry and displacement, the module's own injector slopes), it starts, idles at about 750 rpm, closes the loop with lambda within 1 % of 1 and passes KOER given the goose; KOEO under the engine plant sends 226 (the EDIS key-on heartbeat is not taken as IDM); and the start phase from its own flags and closed-loop chain (open loop on its load windows). After a hot start ANY1, GUM0, HAG0 and NAP2 go from crank to warm-up and close the loop at about 20 s, and KIP0 at about 17 s, with no after-start phase, since no row of their startup tables is all zero; LAG0, M3Y and RAT1 show after-start until the loop closes at about 17 s | FACT | EMU, ID |

- [IGN] still gives this strategy's vehicle as UNKNOWN; [MS], [MC] and [CT] name it.
- Engine family: Cologne OHV V6 (INFERENCE, general knowledge) [GK].

#### v3-b35a69675b64be0f

**UNKNOWN (X1L)**, EEC-IV, 1 image: `b35a6967/roms/X1L.bin`.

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

**UNKNOWN (M0M2)**, EEC-IV, 1 image: `ec0c42cf/roms/M0M2.bin`.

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

**UNKNOWN (8SD)**, EEC-IV, 1 image: `ecd7f4b6/roms/8SD.bin`.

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

**C1A1**, EEC-IV, 2 images: `C1A1/roms/C1A1.bin`, `C1A1/roms/D1L1.bin`.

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

**T23B**, EEC-IV, 4 images: `T23B/roms/8UA.BIN`, `T23B/roms/LA3.BIN`, `T23B/roms/LB3.BIN`, `T23B/roms/openeec-la3-la3.bin`.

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

**LA3 family**, EEC-IV, 1 image: `76248ade/roms/LA3_MAF.BIN`.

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

**LA3 family**, EEC-IV, 1 image: `179893db/roms/LA3_SD.bin`.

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

**UNKNOWN (LA)**, EEC-IV, 1 image: `2604f6ff/roms/LA.BIN`.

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

**UNKNOWN (LB2)**, EEC-IV, 1 image: `9fd45e71/roms/LB2.BIN`.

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

**T23A**, EEC-IV, 6 images: `T23A-410aa15c/roms/PC1.BIN`, `T23A-410aa15c/roms/PE.BIN`, `T23A-410aa15c/roms/PF2.BIN`, `T23A-410aa15c/roms/PF3.BIN`, `T23A-410aa15c/roms/PK.BIN`, `T23A-410aa15c/roms/PK1.BIN`.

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

**T23A**, EEC-IV, 1 image: `0fc4cf1a/roms/PE MAF.BIN`.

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

**T23A**, EEC-IV, 1 image: `48fad049/roms/PE_MAF.BIN`.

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

**UNKNOWN (0DDB)**, EEC-IV, 1 image: `c50e18b9/roms/0DDB.56k.bin`.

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

**87DA**, EEC-IV, 2 images: `ab468791/roms/7DAC.56k.bin`, `ab468791/roms/7DBC.56k.bin`.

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

**90DA**, EEC-IV, 1 image: `e03e313f/roms/0DBF.56k.bin`.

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

**91DA**, EEC-IV, 3 images: `e4b612dc/roms/1DCD.56k.bin`, `e4b612dc/roms/1DKD.56k.bin`, `e4b612dc/roms/3DBC.56k.bin`.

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

**93DA**, EEC-IV, 1 image: `775a72c4/roms/3DAC.56k.bin`.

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

**ELK1**, EEC-IV, 1 image: `d94354c3/roms/U2L1.BIN`.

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

**VET1**, EEC-IV, 1 image: `50a1cbf8/roms/VET1.BIN`.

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
| Emulator support | verified ledger: definition (its lookups confirmed on VET1 under the census's part-load run), cal, labels, key cycle with KAM 0x0700-0x07FF, self-test codes decoded from STO on LSO 5 with STI on ad11 (the EGO1 channel), the KOEO bench (passes 111 with A/C low, the IDM heartbeat, OCC following FP, EVR, CANP, the 3-4 shift solenoid and TCC, and the pump monitor on ad4) and the dashboard (the module's own readings; closed loop read as its open-loop flag clear with every chain item passing), and the engine plant: native EDIS-6 (type byte 4, SAW on HSO 8, 3 PIPs per revolution), six sequential injectors on HSO 0-5 in two banks, ISC and EVR on DUCE channels 0 and 1, the idle-air valve flowing by the inverse of its transfer table 0xCEC2, CID driven on HSI 6; on its own engine, the 4.0 OHV, the fuel it commands open loop is delivered within 3 %, it starts from the key alone or on the dyno, syncs on CID with no stored code, idles hot at about 795 rpm, closes the loop with lambda within 3 % of 1, holds its neutral rev limit at 5200 rpm and runs KOER to the end with its engine ID (codes 172, 129 and 536, each traced to its ROM test); KOEO under the engine plant sends 226 (the pump monitor passes, the plant mirroring the pump on ad4); and the start phase from its own flags and 15-item closed-loop chain, with no after-start phase | FACT | EMU, ID |

- Engine (INFERENCE): the Explorer 4.0 is the Cologne OHV V6, the same engine as ANY1 (58665f2f, 1993-94 Explorer/Ranger 4.0, bank-fire). VET1 is its sequential-injection (six channels, HSO 0-5) counterpart, so the E4 4.0 OHV engine definition (research/05-hardware-io/engine-4.0-ohv.md) should fit it.
- Engine-size clues from the definition census (INFERENCE, research/05-hardware-io/vet1-definition/): no lookup holds a displacement or injector-size constant. Load x RPM / airflow is about 0.96 of T4J1's at idle and part load, which bounds displacement only if the two airflow units match (not traced). The MAF curve tops at 2983 counts (T4J1 3556, A9L 2637), about 945 kg/h at T4J1's scale. No BP input: byte 0x0757 holds 224 (28.0 inHg at 1/8) in most runs and 210 at WOT, so it is probably a default or inferred BP.

#### v3-528b2196c5c96d8c

**VP1**, EEC-IV, 1 image: `528b2196/roms/VP1.bin`.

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

**UNKNOWN (L2L)**, EEC-IV, 1 image: `961446d3/roms/L2L.bin`.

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

**UNKNOWN (300M)**, EEC-IV, 2 images: `7d3a056c/roms/300M.bin`, `7d3a056c/roms/E290.bin`.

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

**BAN1**, EEC-IV, 2 images: `BAN1/roms/BAN1.bin`, `BAN1/roms/KID2.bin`.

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

**UNKNOWN (JOY0)**, EEC-IV, 1 image: `6c2c1f41/roms/JOY0.bin`.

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

**UNKNOWN (SUB2)**, EEC-IV, 1 image: `75ea4256/roms/SUB2.bin`.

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

#### v4-ec264d6d87750ae6

**P3MA**, EEC-IV, 1 image: `P3MA/roms/P3M.bin`.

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
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. P3M passes the 8065 health verdict over 2M instructions from reset with the watchdog on (tests/eec_v_verdict.rs) | FACT | EV |

- The identity verdict is Unknown (an opcode the 8061 does not have) [GOLD].
- mercury64 KID2 image.

### EEC-V (8065) groups

#### v4-4dc617228db8e0c0

**CDAN4**, EEC-V, 23 images: `CDAN4/roms/BBS4.BIN`, `CDAN4-27fd33b0/roms/CCA1.BIN`, `CDAN4/roms/DDX3.BIN`, `CDAN4/roms/DDX4.BIN`, `CDAN4-1ade4466/roms/FTE1.BIN`, `CDAN4-412944a2/roms/GGL4.BIN`, `CDAN4-120cc056/roms/GLS0.BIN`, `CDAN4-120cc056/roms/HDD0.BIN`, `CDAN4-412944a2/roms/HPP4.BIN`, `CDAN4-fe9d20a4/roms/HYY1.BIN`, `CDAN4-503778bd/roms/JJT0.BIN`, `CDAN4-94f2d081/roms/JPA1.BIN`, `CDAN4/roms/JZP4.BIN`, `CDAN4/roms/KFF4.BIN`, `CDAN4-fe9d20a4/roms/KZA1.BIN`, `CDAN4-1ade4466/roms/LJC1.BIN`, `CDAN4-27fd33b0/roms/LLX4.BIN`, `CDAN4-94f2d081/roms/NNC1.BIN`, `CDAN4-503778bd/roms/NYC0.BIN`, `CDAN4-412944a2/roms/PCL4.BIN`, `CDAN4-9bc45948/roms/RCX5.BIN`, `CDAN4-9bc45948/roms/SPP5.BIN`, `CDAN4-412944a2/roms/ZXA4.BIN`.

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
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. all 23 images pass the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) | FACT | EV |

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

#### v4-32de3b59a2d09fcb

**CDAN6**, EEC-V, 1 image: `CDAN6/roms/JJE1.BIN`.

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
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. JJE1 passes the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) | FACT | EV |

- Bank 1 is 66.8 % equal to the nearest CDAN4 image (LJC1/FTE1) [ROM].
- [CT] gives JJE1 as CDAN6E5, which matches the VID text, with 'Crown Vic, 4.6L, 1996'. [FS1] gives the same catch code to the 1996 Lincoln Town Car 4.6. [MC] lists JJE1 under CDAN6 with no vehicle data.

#### v4-bc2630d88ba9b65a

**CCAQA**, EEC-V, 2 images: `CCAQA/roms/A4X2.BIN`, `CCAQA-50155a0f/roms/VML0.BIN`.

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
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. A4X2 and VML0 pass the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) | FACT | EV |

- A forum post says the 1994-95 3.8 Mustangs ran EEC-V and the 5.0s did not (search summary) [SN]. The ROM is 8065 two-bank code [EV].
- The two images differ by 4,893 bytes in bank 1 and 11 in bank 8 [ROM].

#### v4-8c6bc804d48b8ecb

**CQAB1**, EEC-V, 1 image: `CQAB1/roms/XDT2.BIN`.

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
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. XDT2 passes the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) | FACT | EV |

- [MS] lists only 'cqab1.def (edit only)'. Siblings XDT0/1/3 are also 1997 Explorer 5.0 automatic [FS1]; [MC] puts XDT3 under CQAB2.

#### v4-e8e5f8f0b72b8ca7

**NGIC9**, EEC-V, 12 images: `NGIC9/roms/12AF_NGIC9A5.256k.bin`, `NGIC9/roms/12BE_NGIC9B3.256k.bin`, `NGIC9/roms/12BF_NGIC9BE.256k.bin`, `NGIC9/roms/12CD_NGIC9CF.256k.bin`, `NGIC9/roms/12FD_NGIC9F9.256k.bin`, `NGIC9/roms/12VC_NGIC9V7.256k.bin`, `NGIC9/roms/12WD_NGIC9WG.256k.bin`, `NGIC9/roms/12ZE_NGIC9Z4.256k.bin`, `NGIC9/roms/22AB_NGIC9AJ.256k.bin`, `NGIC9/roms/12BE AU3 (NGIC9B3).bin`, `NGIC9/roms/12NC AU1 Ded LPG Sedan-FORD UPDATED maybe(NGIC9Z4).bin`, `NGIC9/roms/12XC AU3 VCT I6 Auto Sedan(NGIC9X8).bin`.

Census grouping (FACT, [EVC][ROM]): banks 0 and 8 byte-identical in all twelve (sha prefixes 1edd26dd, bbfecb80); 6955 instructions, bank 8 6828 (identical in all twelve).

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | NGIC9 (VID text NGIC9xx.HEX) | FACT | ROM, DT |
| Catch codes | 12AF, 12BE, 12BF, 12CD, 12FD, 12VC, 12WD, 12XC, 12ZE, 22AB (file-name prefixes, and the VID hardware-id fields 1R23xx/2R23xx agree; the pcmhacking file named 12NC holds the 12ZE calibration, VID 1R23ZE) | FACT | SPUD, DT, ROM, CAT |
| Vehicle | Ford Falcon (AU series, INFERENCE from trims and dates): sedan and ute; Forte/Futura/S, Ghia VCT, XR6 HP, XR6 VCT (manual and auto), Tickford dual fuel | FACT | DT, SPUD |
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
| PATS | PATS in the PCM, on in all twelve: cal byte 1:20C3 = 01 (file offset 0x120C3) enables a challenge/response immobiliser in bank 8: RX on HSI4, TX on HSO channel 0x0F, key and pairing in a serial EEPROM. When immobilised (R9E bit 6) the PIP handler drops every edge, so there is no spark or fuel. DTCs P1269/P1260/P1259, from self-test only. VID byte 9:FF13 = 00 is only copied for SCP PID 0x1100. Emulator: patch 1:20C3 to 00 and rebalance the code checksum by 0x0100 (or accept P0605) | FACT | PATS, ROM, DT |
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. all twelve images pass the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) | FACT | EV |

- Per catch code [DT] BIN-DECODER.txt: 12AF std manual 3.23 Forte/Futura/S; 12BE std auto 3.08 (old revision); 12BF std auto 3.08; 12CD VCT auto 3.45 Ghia VCT; 12FD std auto 3.23 ute; 12VC HP auto 3.45 XR6 HP; 12WD VCT manual 3.45 XR6 VCT; 12XC VCT auto 3.45 XR6 VCT; 12ZE std auto 3.08 Tickford dual fuel; 22AB VCT manual 3.45 XR6 VCT ute with a 180 km/h limiter. [SPUD] agrees except 22AB (I6, not VCT).
- AU production September 1998 to September 2002 (search summary) [WP-AU].
- pcmhacking images (2026-11-23) [CAT][ROM]: '12BE AU3 (NGIC9B3)' is dantob 12BE with 12 VID bytes changed; '12NC AU1 Ded LPG Sedan-FORD UPDATED maybe(NGIC9Z4)' is dantob 12ZE with 18 VID bytes changed (VID hardware id 1R23ZE; INFERENCE: a 12NC module reflashed to 12ZE; the member's conflict gives the vehicle evidence); '12XC AU3 VCT I6 Auto Sedan(NGIC9X8)' is a new calibration. All three sum to 0000 under the NGIC9 checksum ranges, and their PATS bytes are those of the nine [RUN][PATS].
- Series and revision: fordmods lists '12XB - AU Series 2 xr6 vct auto. (adaptive shift)', and SPUD says the final letter of a code is the revision, so 12XC reads as a later revision of the XR6 VCT auto code (INFERENCE) [FMW][SPUD]. TI lists 12BE under its AU Series 2 binaries ('6 Cyl Intech Auto NGIC9 12BE') [TI]. Its 3.45 axle is from dantob only, not read from the ROM [DT].
- Fuel bytes [ROM], named in dantob's NGIC9_dir.txt as LPG_AVAILABLE (1:4299) and DEDICATED_LPG (1:429A) [DT]: 1:4299/1:429A/1:7F62 read 00 00 00 in the petrol images, 01 00 00 in 12ZE and the 12NC file (dual fuel), and 01 01 01 in NGICA 22VA, NGICA's 12KD image and 12ND (dedicated LPG).
- 12ND (pcmhacking file '12ND = 9-2001 LPG Dedicated AU2 1Tonner Auto updated to 12ZE (NGIC9N6)', roms/public/unknown-layout, catalog.tsv row 169) is not a member: banks 0 and 8 are all FF, so the census cannot place it and it is in no group [CAT][ROM]. VID 'NGIC9N6.HEX*', hardware id '1R23ND *', 'Copyright Ford Motor Co. 2000'; 9:FF13 = 00; 1:20C3 = 01, as in all NGIC9/NGICA images (what reads it is in the missing bank 8) [ROM].
- 12ND and NGIC9 (INFERENCE): its bank 1 has the NGIC9/NGICA layout (1:2000 = 27 FE 0C 20, vectors 86A4 86A9 ...), and 1:8000-9FFF is byte-identical to every NGIC9 member while NGICA 22VA differs there in 91 bytes. Bank 9 below the VID is also NGIC9's, but that is only a 283-byte stub at 9:2001-2127 that differs from NGICA's in two jump displacements. Its other calibration values are nearest NGICA 22VA (759 bytes), then NGICA's 12KD image (1127) and NGIC9 12ZE (1601); at 65 bytes where the two families differ it takes NGICA's value, all in 1:2090-7F67, which fits dedicated-LPG calibration values rather than code lineage [ROM][RUN].
- 12ND checksum, CONFLICT with membership: the code sum 8:2000-FFFF + 1:2000-9FFF + 0:2000-FFFF + 9:2000-FEFF with 12ND's banks 1 and 9 is 2A09 on the banks 0 and 8 of every NGIC9 image (all twelve are identical), and AC3E on NGICA's; no image in the corpus gives 0000. Every NGIC9 bank 1 sums to AB60 over 1:2000-9FFF and 12ND's to D569, so the whole gap is in bank 1. Two readings, neither shown: bank 1 was changed after the checksum was balanced, or the car's banks 0 and 8 were an NGIC9 code level not in the corpus that keeps the table layout [RUN].
- 12ND vehicle: its fuel bytes are the dedicated-LPG pattern (FACT, above); SPUD lists '12ND | | Automatic | LPG' [SPUD]; dantob lists '12ND ?? ?? ?? ??' [DT]. 'AU2 1Tonner' (a Series II cab chassis) and '9-2001' come from the file name only, and no source places dedicated LPG on a one-tonner. Its file name says 'updated to 12ZE', but the bytes are not 12ZE: VID NGIC9N6 / 1R23ND, and bank 1 differs from 12ZE's in 1601 bytes [ROM]. The dedicated LPG Falcon was launched as 'available only with an automatic transmission' [GA-LPG], though dantob lists 12MC as a dedicated-LPG manual [DT].

#### v4-2914dbc5d617b7ef

**NGICA**, EEC-V, 2 images: `NGICA/roms/22VA_NGICA2Z.256k.bin`, `NGICA/roms/12KD(updated to 22UA) Dedicated LPG Wagon(NGICA2X).bin`.

Census grouping (FACT, [EVC][ROM]): census counts match NGIC9, but code banks differ (bank 0 22b29cc9, bank 8 547347ee); banks 0 and 8 byte-identical in both images (22VA, 12KD/22UA), and their scan blocks are equal line for line.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | NGICA (VID text NGICA2Z.HEX in 22VA and NGICA2X.HEX in the 12KD image; read as strategy NGICA plus calibrations 2Z and 2X) | INFERENCE | ROM |
| Catch codes | 22VA, 22UA (22VA by its file name, listed [DT][SPUD]; 22UA for the pcmhacking image named '12KD(updated to 22UA)': its VID hardware-id field reads 2R23UA, and that field's last two characters equal the catch code in all ten dantob NGIC9/NGICA images, but no list names 22UA under NGICA) | INFERENCE | DT, SPUD, ROM, CAT |
| Vehicle | Ford Falcon (AU), dedicated LPG: ute (22VA [DT]); wagon (the image named 12KD updated to 22UA: pcmhacking file name 'Dedicated LPG Wagon'; [DT] 12KD 'dedicated LPG wagon/ute?', 22UA no body given) | INFERENCE | DT, CAT |
| Years | 2002 (VID copyright in both images: the date of the software; the wagon's module was 12KD before the update, so the car may be older) | FACT | ROM |
| Market | Australia | FACT | DT, SPUD |
| Engine code | dedicated LPG 4.0 I6: the fuel bytes 1:4299/1:429A/1:7F62 read 01 01 01 in both images, the bytes dantob names LPG_AVAILABLE and DEDICATED_LPG [ROM][DT]; 'lpg 4.0' for 22VA and 22UA, 'dedicated' in the 22VA and 12KD rows [DT] vs 'I6' for 22VA, 22UA and 12KD [SPUD], which gives 'LPG' for other codes such as 12ND, 12LD and 22TA | FACT | ROM, DT, SPUD |
| Displacement (L) | 4.0 | FACT | DT |
| Cylinders | 6 | FACT | SPUD |
| Valves | UNKNOWN | UNKNOWN | MS, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | dedicated LPG (fuel bytes 01 01 01 at 1:4299/1:429A/1:7F62 in both images) | FACT | DT, ROM |
| Transmission | automatic in all ([DT], [SPUD]); axle 3.23:1 for 22VA, 'probably 3.23:1' for 12KD, not given for 22UA [DT] | FACT | DT, SPUD |
| Part no. / module | VID hardware-id field 2R23VA (22VA), 2R23UA (12KD image) | FACT | ROM |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 4 banks, 256 KB (bank order [0, 1, 8, 9]: INFERENCE, a strong one, per [EV] conflict K7; the checksum alone allows several orders) | FACT | EV |
| Checksum | sums to zero under the real bank order [EV]; re-run 2026-11-23: 0000 in 22VA and in the 12KD image (8:2000-FFFF + 1:2000-9FFF + 0:2000-FFFF + 9:2000-FEFF), with the same 10 passing bank orders [RUN] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EV, RUN, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | 'no' (as NGIC9) | FACT | DCL |
| DUCE | HLOS/DUCE registers 0F62-0F6E (as NGIC9) | FACT | WS |
| PATS | PATS in the PCM, on in both images: the same code as NGIC9 (the manager sits 0x0C higher, at 8:CA79); cal byte 1:20C3 = 01 (file offset 0x120C3) enables a challenge/response immobiliser in bank 8: RX on HSI4, TX on HSO channel 0x0F, key and pairing in a serial EEPROM. When immobilised (R9E bit 6) the PIP handler drops every edge, so there is no spark or fuel. DTCs P1269/P1260/P1259, from self-test only. VID byte 9:FF13 = 00 is only copied for SCP PID 0x1100. Emulator: patch 1:20C3 to 00 and rebalance the code checksum by 0x0100 (or accept P0605) | FACT | PATS, ROM |
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. both images pass the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) | FACT | EV |

- eec-v.md expects a different V3 strategy id from NGIC9 [EV].
- The 12KD image (pcmhacking.net, file name '12KD(updated to 22UA) Dedicated LPG Wagon(NGICA2X)') is the 22UA calibration by its VID: NGICA2X.HEX, hardware-id 2R23UA. Against 22VA it differs in 401 bytes of bank 1 (1:2004-1:740D) and 16 bytes of bank 9 (9:FF0C, 9:FF18, 9:FF1D-FF2A, all in the VID block); its PATS bytes (every bank-1 address of [PATS] section 1) are those of 22VA [ROM][RUN].
- Per catch code [DT] BIN-DECODER.txt: 12KD lpg 4.0 auto, 'dedicated LPG wagon/ute? probably 3.23:1'; 22UA lpg 4.0 auto, no axle or body; 22VA lpg 4.0 auto 3.23:1 dedicated LPG ute. [SPUD] lists all three as Automatic, I6.
- GoAuto, July 2000: 'The LPG-powered newcomers will be offered in Forte and Futura sedan and wagon configuration, and also in Falcon S sedan guise', 'available only with an automatic transmission' [GA-LPG].

#### v4-f15b9cd149e24677

**RZAU1**, EEC-V, 1 image: `RZAU1/roms/CBR2.bin`.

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
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. CBR2 passes the 8065 health verdict over 2M instructions from reset since V3d's LSI D echo (tests/eec_v_verdict.rs); its dispatcher unit tests pass | FACT | EV |

- The VID block holds a 17-character VIN; it is not reproduced here.
- [MC] lists CBR2 under RZAU0 and has no MRA0 row. That entry is for the CBR2 calibration, not for this image. The folder name RZASA is not a source.
- [FS1] lists both MRA0 and CBR2 (4W7A-12A650-ACC, HW MPC-195) for the 2004 Crown Victoria and Grand Marquis 4.6.

#### v4-031951bc721157d9

**RZASA**, EEC-V, 1 image: `RZASA/roms/MPON_200601b3b2.bin`.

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
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. MPON passes the 8065 health verdict over 2M instructions from reset since V3d's LSI D echo (tests/eec_v_verdict.rs) | FACT | EV |

- A tuner edited the VID text (a contact string replaces the copyright), so whether the image is stock is UNKNOWN [EV] §4.
- The VID block holds a 17-character VIN; it is not reproduced here.

#### v4-66746242c7de2640

**ATAFF**, EEC-V, 1 image: `ATAFF/roms/RUTH.bin`.

Census grouping (FACT, [EVC][ROM]): 5472 instructions: bank 0 3083, bank 1 44, bank 8 909, bank 9 1436; ROMBANK 0:47, 1:81, 8:10, 9:7; code in banks 0, 8 and 9 (sha prefixes bank 0 6a589cea, bank 8 b858f100; bank 9 code 9:2000-FEFF e0cba898); no bank matches any other EEC-V image [EVC][RUN].

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | ATAFF (VID text ATAFFE2.HEX; read as strategy ATAFF plus calibration E2, as NGICA2Z is read; no source lists ATAFF) | INFERENCE | ROM |
| Catch codes | RUTH (from the folder and the file name; no label, listing or VID field gives it. It has the shape of a Ford of Europe catch code, a four-letter word like RARE on the -MF module [A24] and DUNE on the 1.8 TD -JC module [WECU], so it is less likely to be only the uploader's name for the dump) | INFERENCE | RD, CAT, A24, WECU |
| Vehicle | Ford Mondeo (second generation) 2.5 V6, 5-door, built at Genk. The VID's VIN field (9:FF80, where the RZASA, RZAU1 and MPAL6 images hold a 17-character VIN) holds 11 characters that read as positions 7-17 of a Ford of Europe VIN: 7 = G (Ford of Germany own assembly), 8 = B (Halewood/Genk/Sao Bernado; Genk for a Ford of Germany car), 9 = B (Mondeo/Cougar; the Cougar came later), 10 = A (5-door body [WM97]), 11 = T (1996), 12 = T, 13-17 serial (not reproduced). The hardware-id field 97BB is the 12A650 prefix of Mondeo Mk2 engine computers [EBM] (search summary; both listings refuse a direct fetch); FS1 also lists 97BB-12A650 parts for the 1997-98 US Contour and Mystique. The 2.5 V6 is INFERENCE from the ROM's six cylinders [ATD]: the Duratec 25 is the only six-cylinder engine of the Mondeo Mk2 range | INFERENCE | ROM, WMP, WM97, EBM, FS1, ATD |
| Years | 1996 (VID copyright: the date of the software, not the car's build year) | FACT | ROM |
| Market | Europe (a Ford of Europe VIN, Ford of Germany own assembly at Genk) | INFERENCE | ROM, WMP |
| Engine code | SEA: Duratec 25, 2.5 24V 60-degree V6, from 1997 MY [WM97] | INFERENCE | ATD, WM97, A24, CT |
| Displacement (L) | 2.5 | INFERENCE | WM97, ATD |
| Cylinders | 6 (three cal settings: 1:3716 = 06 picks the 6-cylinder rpm numerator at 8:4C38, 1:4834 = 06 wraps the firing index at 0:39E4, 1:482A = 0x00C0; the code enables six injector interrupts, HSO0-5, with the mask 0x023F at 8:2482 ldw R12,23f, which also sets HSO9, whose routine 0:2C38 is off by 1:3F04 = 00, where CDAN4 and CCAQA write 0x02FF; firing order 1-4-2-5-3-6 at 1:2BB0, again at 1:2C3D; two groups of three, 1:2BBF = 00 00 00 02 02 02 with group count 1:3717 = 02, which are the two banks by INFERENCE [ATD]) | FACT | ATD, ROM |
| Valves | 4 per cylinder (24 valves, four camshafts, two timing chains) | INFERENCE | WM97, ATD |
| Aspiration | naturally aspirated | INFERENCE | WM97, ATD |
| Fuel metering | MAF, strong INFERENCE: P0102/P0103 and P1100/P1101 in the fault-code table, P1101 set at 0:6938 and 8:322A, no MAP codes (P0105-P0108); air per cylinder = flow / (rpm x cylinders) at 9:8B0B; MAF transfer pairs at 1:22A8, walked at 0:3320-0:3369. Sequential injection on HSO0-5, channel = cylinder - 1 (FACT, 0:3D0B and 0:3D3A) [ATD] | INFERENCE | ATD, ROM |
| Transmission | manual, most likely the MTX-75 five-speed | INFERENCE | ATD, WM97 |
| Part no. / module | 97BB-12A650-ME: the VID hardware-id field reads '97BBME *' (FACT, bytes 9:FF14), read as prefix 97BB plus suffix ME, as the CDAN4 and CDAN6 VID part fields are their FS1 part numbers; hardware type UNKNOWN; no listing for the -ME suffix was found; 97BB-12A650-MF, the same design level M, is listed as a Mondeo 2.5 V6 module with the word RARE in its title and part-number field, read as its catch code (INFERENCE from the listing template [A24][WECU]) | INFERENCE | ROM, FS1, EBM, A24, WECU |
| Processor | 8065 | FACT | EV, CAT, ROM |
| Banks | 4 banks, 256 KB as padded (bank order [0, 1, 8, 9]: INFERENCE, a strong one, per [EV] conflict K7; the checksum alone allows 8 orders); code in banks 0, 8 and 9, calibration in bank 1, VID at 9:FF06. The supplied dump was 221184 bytes: banks 0, 8, 9 as 56 KB and bank 1 as 48 KB (1:2000-DFFF); the repo copy puts each bank at 0x2000 of a 64 KB slot, so 1:E000-FFFF is FF from the padding | FACT | EV, ROM, CAT, RD |
| Checksum | sums to zero under [0, 1, 8, 9]: the loop at 8:7E43 sums 8:2000-FFFF, 1:2000-9FFF, 0:2000-FFFF and 9:2000-FEFF to 0000 (cksum2.py and a direct word sum; tests/eec_v.rs proof 2 covers it); the padded 1:E000-FFFF is outside the summed range [RUN][ROM] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | RUN, ROM, CAT |
| Ignition | EDIS-6, strong INFERENCE: one spark-angle pulse on HSO8 (slots 0x11/0x13, 0:3079-31C0), width 0x604 (1540 us) less 6.4 us per count (25.6 us per degree), 0x504 when the underspeed flag R5F bit 2 is set; a low-speed block switched on by 1:3EF0 = 01 makes the word exactly 0x0800 and sets R6C bit 6 when the crank flag R5F bit 7 is set, or when R6C bit 6 is clear and R77 is below 1:3EEC = 0x0898, and adds 0x800 to the word while R6C bit 6 is set and R77 is below 1:3EEE = 0x1388 (0:30B7-0:30DB; 550 and 1250 rpm, INFERENCE from R77 = rpm x 4); what the receiver does with these words is not traced yet: the constants and paths are FACT and match Ford's SAW coding. No per-coil driver output was found. The manual has no separate ignition module on the 2.5: the PCM converts the 36-1 crank sensor's signal into PIP and triggers the waste-spark coil pairs [WM97, 303-07B and 303-14], so the EDIS function is inside the PCM and the 8065 drives it over PIP, SAW and IDM (INFERENCE; the run needs a stage that reads the last SAW pulse, `[plant.ignition] saw_counter`; research/05-hardware-io/ataff-definition/ignition-hardware.md). The coil count follows from the waste-spark pairs: three. HSO9 is off (1:3F04 = 00, 0:2C38) [ATD] | INFERENCE | ATD, ROM, WM97 |
| DCL / CART | 'no' by the window-scan rule in one idle start-up run (5,964,877 instructions, 180 watchdog resets, 2026-11-23): no access to the CART control registers was seen; the only CART-range accesses are 1220/1222, on a page also used as RAM. The run kept restarting and never reached 0:5A1D, the EBC helper that statically uses 0F00/0F01 (the EBC on an 81C66, as the PATS query uses it) | FACT | RUN, WS, ROM |
| DUCE | DUCE/HLOS window 0F40-0F6E used (DCO0-7 at 0F40-0F5E and HLOS 0F61-0F6E written by start-up code) | FACT | RUN, WS |
| PATS | PATS by a query to a separate module, in CDAN4's design (INFERENCE by the match below; the code paths are FACT from a static trace, nothing has run). Query descriptor 1:7F3A = 8E 52 43 97 00 91 BE 35 (header 43 97, callback 0:35BE); the callback reads EBC register 0x00 through helper 0:5A1D (0F00/0F01), accepts 00, 01 or 7F into 0x08F6 and clears 0x08AA bit 4; retry cycler 72/52/32 at 0:4D7C; state 0x08F4 (0-4, CDAN transitions at 0:4806-0:495E, timeout 0x400, wait cal [Rf6+1A] = 1:36F8 = 500, first-poll cal [Rf0+8] = 1:2068 = 8); verdict 0x08F5 sent in descriptor 1:7F33 = 8C 02 41 93 21 F5 08; P1260 and U1451 words at 1:7B52/1:7B54. Unlike CDAN4, the switch is cal byte 1:2067 ([Rf0+7]; Rf0 = 0x2060 from the table at 8:2062, loaded at 8:F062), read at 8:238E (boot), 0:47D4 (task head) and 0:3AEB (cut gate); it is 01, so PATS is on. R60 bit 3 is set at 0:48A4 (the task), 0:47EF (when R58 bit 7 is set, which also sets the counter to 4 at 0:4802) and 8:2397 (boot). Boot keeps it set when the start counter 0x08F7 is 4 or more, else clears it and counts up; authorising (0:4859-0:485C) clears R60 bit 3 and the counter. With R60 bit 3 set and the switch on, the gate at 0:3AE5-0:3AF1 sets R82 bit 6 (R60 bit 2 also sets it). INFERENCE: R60 bit 3 is the immobilised flag, and the image can start immobilised after 4 starts without an answer if 0x08F7 survives power-off. What R82 bit 6 stops, what R58 bit 7 means and whether 0x08F7 is in KAM are not traced. VID byte 9:FF13 = 00; its readers were not traced. Emulator (untested): patch 1:2067 to 00 and restore the zero code checksum, or hold 0x08F6 = 0x7F and 0x08F7 = 0 | INFERENCE | PATS, ROM |
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. RUTH passes the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) | FACT | EV |

- Owner-supplied from eecforum; the download URL was not recorded [RD]. The dump held bank 1 only to 1:DFFF; 1:A000-DFFF of the dump is all FF, which supports the INFERENCE that the missing 8 KB was blank on the module [RD][ROM].
- The VID VIN field (9:FF80) holds 11 characters padded with spaces, not the 17 the RZASA, RZAU1 and MPAL6 images hold; it reads as a Ford of Europe VIN without its first six characters [ROM][WMP]. The serial is not reproduced here.
- 9:FF95 holds '*0R0' (FACT, bytes); its meaning is UNKNOWN. 9:FFFD-FFFF = 11 D4 91 [ROM].
- The nearest existing banks are far off: bank 0 differs from NGIC9 12AF in 37342 bytes, bank 8 from NGICA 22VA in 56000, bank 9 from NGIC9 12ZE in 28802 [RUN].
- CoreTuning lists strategy ATAN0 for the 1998 Contour, Mondeo and Mystique 2.0 and 2.5 [CT]; ATAFF shares the AT prefix but no list names it. Moates offers ATAN0.def only [MS].
- A European-market EEC-V image with the CDAN-style PATS query; [PATS] section 4 leaves open whether European modules use SCP [ROM].
- The census's 8061 reset-path walk stops at 8:21E5 (a ROMBANK prefix, 0x10) after 151 instructions; a boot through banking to the I/O-expander poll has not been tested for RUTH [EVC].
- Engine traced statically on 2026-11-24 (nothing run) [ATD]: six cylinders, firing order 1-4-2-5-3-6, sequential injectors on HSO0-5, one EDIS-style spark pulse on HSO8, MAF. Verdict: the owner's 'Mondeo 2.5 V6' is supported (INFERENCE). Apart from the HSO0-5 interrupt mask, every six-cylinder fact is a calibration value read by generic 4/6/8-cylinder code.
- Other ROM facts [ATD]: upstream HO2S tests for both banks (P1131/P1132 and P1151/P1152; the bank-2 tests run because the group count 1:3717 = 02 gates them at 0:5D42-0:5D57 and 0:5E08-0:5E12, so they read the cylinder-group byte again and are not separate evidence); catalyst monitor call sites P0420 (0:94E8) and P0430 (0:9500), whose enable (R89 bit 0 at 0:94DF; 1:273A compares at 0:951E and 0:95BB) is not traced yet; an intake-runner (IMRC) monitor, P1512-P1520, P1537 and P1538 at 8:EC77, reading one runner input (1:236D = 00); one knock sensor (only P0325/P0326 are set, INFERENCE); a 7000 rpm fuel cut (1:6450), near the manual's 6925 rpm speed limit [WM97].
- Oxygen sensors: cal byte 1:273A = 00 forces the downstream lack-of-switch tests P1137, P1138, P1157 and P1158 to their clear path (states 5 and 6 at 0:5D5A-0:5D89 and 0:5E3D-0:5E72, verdict 0:5FBA-0:601D), so this calibration runs no downstream HO2S test (FACT) [ATD]. So no downstream sensor is fitted: two HO2S, one per bank (INFERENCE), as the manual gives [WM97]. Reading the values of 1:273A as 0 none, 1 or 2 downstream sensors, 3 another mode is INFERENCE from its uses (about 25 compare sites).
- Cal byte 1:25CC = 02 selects the 18 MHz crystal table here (1:857E of 1:857E/85DA/8636, scaled 18 : 21 : 24, INFERENCE); the RZASA notes read the same byte as a cylinder count, which it is not in RUTH [ATD].
- The lookup census found 488 calibration lookup structures at 547 call sites; each has a draft entry (466 functions, 115 tables) in ataff-definition/definitions-draft.toml, which no loader reads until EEC-V V3 [ATD].

#### v4-b650ed58fbce005d

**CVAF1**, EEC-V, 16 images: `CVAF1/roms/DNL0_256k.bin`, `CVAF1/roms/Drosos_Stock.bin`, `CVAF1/roms/Stock_Read_Cesar.bin`, `CVAF1/roms/BNQ0.BIN`, `CVAF1/roms/BTB2.BIN`, `CVAF1/roms/CHH2.BIN`, `CVAF1/roms/CHH3.bin`, `CVAF1/roms/DER2.BIN`, `CVAF1/roms/DVA0.BIN`, `CVAF1/roms/EPM2.BIN`, `CVAF1/roms/JRX0.BIN`, `CVAF1/roms/MEZ0.BIN`, `CVAF1/roms/QOO0.BIN`, `CVAF1/roms/RBX0.BIN`, `CVAF1/roms/XUG0.BIN`, `CVAF1/roms/YCW0.BIN`.

Census grouping (FACT, [EVC][ROM]): 8476 instructions: bank 0 4937, bank 8 1206, bank 9 2289 (identical in all three); banks 0 and 8 byte-identical (sha prefixes 57e64341, 1b4f6717), bank 9 identical below the VID block (9:2000-FEFF 78b97f6d). No bank matches any other EEC-V image: the nearest bank 0 among the 39 earlier images is RZAU1 CBR2, 55962 bytes different [EVC][RUN].

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | CVAF1 (VID text CVAF1B7.HEX, CVAF1AX.HEX, CVAF1B6.HEX) | FACT | ROM, CT, MC, MS |
| Catch codes | DNL0, BNQ0, MEZ0: CVAF1B7 = DNL0, CVAF1AX = BNQ0, CVAF1B6 = MEZ0 [CT], and each VID part field is the FS1 part number for that code [FS1]; DNL0 is also the file name | FACT | ROM, CT, FS1, MC |
| Vehicle | Ford Mustang GT: strategy CVAF1 is '1999-2000 \| Mustang \| GT \| 4.6L 2V' for all 26 of its catch codes [MC] and 'Mustang,4.6L' for all 22 of its calibrations [CT]; DNL0, BNQ0 and MEZ0 are each 'Mustang GT' [FS1] | FACT | MC, CT, FS1 |
| Years | 1999-2000 for the strategy [MC][CT]. Model year per image: DNL0 2000, BNQ0 2000, MEZ0 1999 [CT][FS1]. The VID copyright year, which dates the calibration file and is not a model year: DNL0 2000, BNQ0 1999, MEZ0 2000 [ROM] | FACT | MC, CT, FS1, ROM |
| Market | US: emissions 'LEV (Low Emission Vehicle)' for DNL0 and BNQ0, 'Federal' for MEZ0 | INFERENCE | FS1 |
| Engine code | 4.6 Modular SOHC 2V: '4.6L 2V' [MC]; VIN engine code X is 'SOHC 2V' for the 'Mustang GT ('96-'04)' [VIN] | INFERENCE | MC, VIN |
| Displacement (L) | 4.6 | FACT | MC, CT, FS1 |
| Cylinders | 8 ('8 Cyl 4.6 L GAS' for YU7Z-12A650-CMA [FPD], which FS1 gives as the other part number of DNL0's YU7A-12A650-CMA [FS1]; the bank-1 DTC table 1:8E06-1:8FAD lists misfire codes P0301-P0308 [ROM]) | FACT | FPD, FS1, ROM |
| Valves | 2 per cylinder ('4.6L 2V') | FACT | MC |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF: the bank-1 DTC table lists P0102/P0103 (MAF circuit low/high); it also lists P0106-P0108 (MAP/BARO), so this rests on the MAF codes being present; the MAF code is not traced | INFERENCE | ROM |
| Transmission | per catch code: DNL0 manual, BNQ0 automatic, MEZ0 manual [FS1] | FACT | FS1 |
| Part no. / module | the VID hardware-id field is the 12A650 part number: DNL0 YU7A-12A650-CMA, BNQ0 YR3F-12A650-CA, MEZ0 XU7A-12A650-ADA [ROM][FS1]. FS1 hardware codes 'MLC-462 & MLC-462A' (DNL0, MEZ0) and 'MLC-461' (BNQ0), module type 'FD-F11/FD-F12 (EEC-V)' | FACT | ROM, FS1 |
| Processor | 8065 | FACT | CAT, RUN |
| Banks | 4 banks, 256 KB, file order [0, 1, 8, 9]; code in banks 0, 8 and 9 (census 4937, 1206 and 2289 instructions, 44 in bank 1), calibration in bank 1, VID at 9:FF06. The code checksum allows 2 orders, [0, 1, 8, 9] and [8, 1, 0, 9]; the loader picks [0, 1, 8, 9] by its content rules (INFERENCE, a strong one, per [EV] conflict K7) | FACT | EVC, ROM, RUN, EV |
| Checksum | sums to zero under the real bank order: the loop at 8:774A sums bank 8 2000-FFFF, bank 1 2000-DFFF, bank 0 2000-FFFF and bank 9 2000-FEFF, and the total is 0000 in all three images; eec-run: 'code checksum sums to 0' [RUN] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | RUN, CAT |
| Ignition | coil per cylinder, 8 coils (INFERENCE: the bank-1 DTC table lists P0350 and the eight coil codes P0351-P0358, coils A to H); how the coils are fired is not traced (no 8065 HSO model yet), and no fetched source states it | INFERENCE | ROM, EV |
| DCL / CART | 'no' by the window-scan rule: no access to nn00-nn2B or nn3A-nn3D on pages 09/0F/12; 0900-09FF swept as RAM (idle run on the 8065 core, about 6.1M instructions, each of the three images) | FACT | RUN, WS |
| DUCE | DUCE/HLOS window 0F40-0F6E used in the idle run, with 0C00-0C41 and 0C80-0C95 (the RZASA footprint in scan-8065.tsv) | FACT | RUN, WS |
| PATS | not traced. P1260 is in the bank-1 DTC table at 1:8E1E (FACT), so the strategy can report an immobilised state. None of the traced designs is present, in any bank of any member: no NGIC9 'cmpb R0,[Rf0+63]' reader, no RZASA SET/CLEAR helper, fuel-cut test, CRC init 0x3791 or SCP report '41 93 06', no CDAN task, fuel-gate or boot switch pattern and no '43 97' header (FACT; a control run found these patterns in CBR2 and 12AF). VID byte 9:FF13 is 00 in all three; its readers are not traced. The design, enable and immobilised flag are open trace work, starting from the code that sets the P1260 entry | INFERENCE | ROM, RUN, PATS |
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. all 16 images pass the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs; 13 of them imported from eecanalyzer in EEC-V V3e) | FACT | EV |

Per catch code:

| Image | VID [ROM]: calibration, part field, copyright | CoreTuning [CT] | Moates chart [MC] | FS1 [FS1] | Verdict |
|---|---|---|---|---|---|
| DNL0_256k | CVAF1B7, YU7ACMA, 2000 | 'Mustang,4.6L,2000,CVAF1B7,DNL0,CVAF1' | 'CVAF1 \| DNL0 \| 1999-2000 \| Mustang \| GT \| 4.6L 2V' | YU7A-12A650-CMA, 2000 Mustang GT 4.6L, Manual, LEV, MLC-462 & MLC-462A | FACT: 2000 Mustang GT 4.6 2V, manual |
| Drosos_Stock | CVAF1AX, YR3FCA, 1999 | 'Mustang,4.6L,2000,CVAF1AX,BNQ0,CVAF1' | 'CVAF1 \| BNQ0 \| 1999-2000 \| Mustang \| GT \| 4.6L 2V' | YR3F-12A650-CA, 2000 Mustang GT 4.6L, Automatic, LEV, MLC-461 | FACT: catch code BNQ0; 2000 Mustang GT 4.6 2V, automatic |
| Stock_Read_Cesar | CVAF1B6, XU7AADA, 2000 | 'Mustang,4.6L,1999,CVAF1B6,MEZ0,CVAF1' | 'CVAF1 \| MEZ0 \| 1999-2000 \| Mustang \| GT \| 4.6L 2V' | XU7A-12A650-ADA, 1999 Mustang GT 4.6L, Manual, Federal, MLC-462 & MLC-462A | FACT: catch code MEZ0; 1999 Mustang GT 4.6 2V, manual |

- DNL0 and MEZ0 (both manual [FS1]) differ by 13 bytes, all in bank 1 (1:2004-200A, 1:7CF2-7CF5, 1:8A4C-8A53), and in the VID block; BNQ0 (automatic) differs from both by 676 bank-1 bytes [RUN][ROM].
- The pcmhacking image JCOL_170919c2_NW is CVAF1 code with tuner patches (INFERENCE: VID text CVAF1XX.HEX and a small diff). Its banks 0 and 8 differ from these three by 193 and 168 bytes, so the census puts it in a group of its own, eecv-JCOL [EVC][ROM].
- CVAF1 is also one of the eecanalyzer EEC-V folders not imported [EA]; Moates lists 'CVAF1.def (edit only)' [MS].

#### v4-d50c4078633b6732

**CVAF1 with patched code**, EEC-V, 1 image: `JCOL/roms/JCOL_170919c2_NW.bin`.

Census grouping (FACT, [EVC][ROM]): 8535 instructions: bank 0 4937, bank 1 44, bank 8 1265, bank 9 2289 [EVC]. Against stock CVAF1 (8476): banks 0 and 8 differ by 193 and 168 bytes, so not in CVAF1 by the census rule; the 59 more bank-8 instructions (and 5 more ROMBANK 0 prefixes, 73 against 68) are the added routine at 8:FF57-FFFF [RUN]. Bank hashes 2ec594a4, a3e79688, 5673d05d, 91dfb527.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | CVAF1 with patched code (VID text CVAF1XX.HEX: strategy CVAF1, the calibration suffix overwritten with XX; a tuner's copy of CVAF1, by the VID name and a small diff from the stock CVAF1 images) | INFERENCE | ROM, RUN, CT |
| Catch codes | JCOL_170919c2_NW (a file name, not a catch code): JCOL is not a catchword in the CoreTuning list or the Moates chart, and no FS1 or eBay result names it | INFERENCE | CT, MC, FS1, ROM |
| Vehicle | Ford Mustang 4.6L: every CoreTuning CVAF1 row is 'Mustang,4.6L' (22 rows) [CT]. This image's VID block holds a VIN (not reproduced) whose decode is a Mustang GT or Bullitt coupe: model code P42 in the Mustang coupe row ('GT ('94-'04)', 'Bullitt ('01)'), engine X 'SOHC 2V ... Mustang GT ('96-'04), Mustang Bullitt ('01)' [VIN]. The decode is INFERENCE (position-aligned table); a tuner wrote the VIN; that the image is CVAF1 is INFERENCE | INFERENCE | CT, VIN, ROM |
| Years | 1999-2000 for the strategy (the 22 CoreTuning CVAF1 rows give 1999 and 2000) [CT]; this image has no Ford copyright year (a tuner's text replaces it at 9:FF63) [ROM]; the VIN year code '1' is 2001 [GK]. CoreTuning has no 2001 Mustang 4.6L rows at all, so it does not say which strategy 2001 used; INFERENCE: CVAF1 flashed into, or kept on, a 2001 car | INFERENCE | CT, ROM, VIN, GK |
| Market | North America (VIN WMI 1FA 'Ford passenger car', plant F 'Dearborn Assembly (Dearborn, Michigan) through 2004 model year') | INFERENCE | VIN, ROM |
| Engine code | VIN engine code X (4.6L Modular SOHC 2V) | INFERENCE | VIN, ROM |
| Displacement (L) | 4.6 (every CVAF1 row [CT]; VIN engine code X [VIN]) | INFERENCE | CT, VIN |
| Cylinders | 8 (4.6L Modular V8; the bank-1 DTC table lists P0301-P0308, as stock CVAF1) | INFERENCE | CT, ROM, GK |
| Valves | 2 per cylinder (SOHC 2V, from the VIN engine code X) | INFERENCE | VIN |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF: the bank-1 DTC table lists P0102/P0103 (MAF circuit), as stock CVAF1; the MAF code is not traced | INFERENCE | ROM |
| Transmission | leans automatic: the calibration base is the automatic CVAF1AX image (BNQ0, YR3F-12A650-CA, 'Transmission Automatic' [FS1]). At the 676 bank-1 bytes where BNQ0 and DNL0 (manual, same year and emissions) differ, JCOL has BNQ0's value at 428 and DNL0's at 58; tables such as 1:2A60-2A6F, 1:2ACC-2AD7 and 1:3606-363D equal BNQ0's [ROM]. One automatic reference image, and the tuner may have changed the gearbox | INFERENCE | ROM, FS1, RUN |
| Part no. / module | UNKNOWN: the VID hardware-id field 9:FF13-FF1B is all FF (blank; the stock CVAF1 images have 00 then a part field there). A sibling's part field is not borrowed: bank 1 differs from each stock CVAF1 image by 3767-4137 bytes | UNKNOWN | ROM |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 4 banks, 256 KB, bank order [0, 1, 8, 9] (INFERENCE, a strong one, per [EV] conflict K7; the checksum passes for [0,1,8,9] and [8,1,0,9] [RUN]); the census walk reaches code in banks 0, 8 and 9 (4937, 1265, 2289 instructions; 44 in bank 1); VID at 9:FF06 | FACT | EV, EVC, ROM, RUN |
| Checksum | sums to zero under the real bank order: word sum of 8:2000-FFFF, 1:2000-DFFF, 0:2000-FFFF and 9:2000-FEFF = 0000, checksum loop at 8:774A [RUN]; the tuner rebalanced it \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | RUN, ROM, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet); the DTC table is stock CVAF1's, which lists the coil codes P0351-P0358 | UNKNOWN | EV |
| DCL / CART | 'no' by the window-scan rule in an idle run (no access to nn00-nn2B or nn3A-nn3D on pages 09/0F/12; 83 window addresses hit, 147 watchdog resets). A static linear disassembly finds stores to 0F00, 0F01 and 0F1F (0:548F-0:63DE), which the run did not reach; on an 81C66 0F00-0F3F is the EBC, not a CART [WS] | FACT | RUN, WS, ROM |
| DUCE | DUCE/HLOS window 0F40-0F6E used in the idle run (DCO writes to 0F40-0F5E, HLOS 0F61-0F6E), as stock CVAF1 | FACT | RUN, WS |
| PATS | a PATS DTC, design not traced: P1260 is in the bank-1 DTC table at 1:8E1E, as in stock CVAF1 (8:A3B4 holds the word 1260 only as an operand). None of the three traced designs' byte patterns is present (NGIC9 'cmpb R0,[Rf0+63]'; RZASA SET/CLEAR helpers and CRC init 0x3791; CDAN task, fuel-gate and boot switch patterns) [PATS]. The design, switch and immobilised flag are open trace work for CVAF1 and JCOL alike. VID byte 9:FF13 = FF here (00 in the stock images); it is not a PATS switch in any traced image, and no on/off is read from it or from the tuner patch | INFERENCE | PATS, ROM, RUN |
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. JCOL_170919c2_NW passes the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) | FACT | EV |

- Tuner edit (FACT, bytes and disassembly against CVAF1B6 [ROM]): 8:F80F 'an2b R90,ef' becomes 'call ff57'; the new routine 8:FF57-FFFF repeats that instruction, then walks a list at 0:FE00-FEF1 (all FF in stock) and copies the RAM words and bytes it names into a block from 0x1F20, then packs bits into 0x1Fxx. INFERENCE: a datalogging block. The window-scan run reads 1274, 1281 and 128C, entries of that list, which the stock images do not touch [RUN].
- Other code bytes changed (FACT [ROM]): 0:F5E8-F5F0 ('ldb R46,[R0+7c0]; an2b R46,6d; jne' becomes 'ldb R46,#6d; stb R46,[R0+7c0]; je'); 8:33BA 'orb R89,40' becomes 'orb R9,40'; 9:97AA 'sjmp 97b7' skips a 'jnb B6,R92 / ldb [Rf6+212] / cmpb 2 / jgtu' test and 9:97C2-97C4 is FF; 9:DF5C-DF5D 'sjmp dfc7' becomes 00 FF; bytes 9:9514 0C->04, 9:982A 0A->02, 9:E5B9 DB->D9 (meaning not traced).
- VID block (FACT [ROM]): 9:FF05 = FE (stock FF); 9:FF06 'CVAF1XX.HEX*'; 9:FF13-FF1B FF; at 9:FF63 a tuner's contact text dated 20170610 in place of the copyright, from the same tuner as RZASA's MPON image [EV] §4; 9:FF80-FF90 a 17-character VIN (check digit valid), not reproduced here; 9:FF9A-FF9D and 9:FFFC-FFFD changed. Bank 1 differs from every stock CVAF1 image by 3767-4137 bytes (a tune).
- The stock CVAF1 images are the group eecv-CVAF1. Whether anything else in this image is stock is UNKNOWN, as for RZASA's MPON [EV] §4.

#### v4-97deb6b3d5b7b909

**MPAL6**, EEC-V, 1 image: `MPAL6/roms/Roger_Stock.bin`.

Census grouping (FACT, [EVC][ROM]): 7780 instructions: bank 0 5829, bank 1 44, bank 8 904, bank 9 1003; ROMBANK 0:64, 1:69, 8:27, 9:11 [EVC]. Bank 0 c23488e4, bank 8 1fe98935, bank 9 34e8c090: no bank shared with any other image; every bank differs from its nearest in about 97 % of its bytes (bank 0: CVAF1 DNL0 55900, RZAU1 CBR2 55939) [RUN].

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | MPAL6 (VID text MPAL6D2.HEX; CoreTuning row 'Truck,5.4L,2001,MPAL6D2,HIA0,MPAL6'; Moates chart row 'MPAL6 \| HIA0') | FACT | ROM, CT, MC |
| Catch codes | HIA0, matched on two keys: the VID text MPAL6D2 is the CoreTuning file name for HIA0, and the VID hardware-id field YU7ABHA is the FS1/obdtester part YU7A-12A650-BHA, catch code HIA0. 'Roger_Stock' is the uploader's file name | FACT | ROM, CT, FS1, OBDT, MC |
| Vehicle | Ford F-150 (FS1 'F-Series Truck', 'F150; F-150' for YU7A-12A650-BHA; obdtester 'Ford F-series'; CoreTuning 'Truck'). This image: F-150 Super Cab Styleside 2WD by the VIN in the VID block (INFERENCE, series X17 read by position in a flattened table [VIN]). The strategy also covers 2000 5.4L E Series, Excursion, Expedition and Navigator [CT] | FACT | FS1, OBDT, CT, VIN |
| Years | 2000 and 2001 (one FS1 page per year) [FS1] \| 2000 [OBDT] \| 2001 for MPAL6D2/HIA0 [CT]; the VIN model-year character means 2000 (INFERENCE [GK]); the VID copyright 2002 dates the calibration, not the truck | CONFLICT | FS1, OBDT, CT, GK, ROM |
| Market | North America: US-built (VIN plant code K 'Kansas City Assembly (Claycomo, Missouri)'; WMI 1FT 'Ford truck (completed vehicle)' [VIN]) | INFERENCE | VIN |
| Engine code | VIN engine code L: 'Triton 5.4 L SOHC 16V Gasoline', listed for 'Ford F-150 ('97-'03)' | INFERENCE | VIN |
| Displacement (L) | 5.4 | FACT | FS1, OBDT, CT |
| Cylinders | 8 (the 5.4 Triton SOHC 16V, VIN engine code L; the ROM's DTC table runs P0301-P0310 and P0351-P0360, so it does not fix the count) | INFERENCE | VIN, ROM |
| Valves | 2 per cylinder (SOHC 16V, VIN engine code L) | INFERENCE | VIN |
| Aspiration | naturally aspirated (engine code L, not the supercharged code 3 of the Lightning) | INFERENCE | VIN |
| Fuel metering | MAF, petrol: the DTC table lists MAF circuit codes P0102/P0103 (1:91C8/1:91CA), with the MAP/BARO codes P0106-P0108 next to them (1:91CE-1:91D3); engine code L is 'Gasoline' [VIN] | INFERENCE | ROM, VIN |
| Transmission | automatic [FS1]; a 4-speed by the DTC table, which has the shift-malfunction codes P0781-P0783 and no P0784 (INFERENCE [ROM]); the gearbox type is not in any fetched source | FACT | FS1, ROM |
| Part no. / module | YU7A-12A650-BHA (also YU7Z-12A650-BHA), hardware MLC-496 & MLC-496A [FS1][OBDT]; the VID hardware-id field at 9:FF14 reads 'YU7ABHA' [ROM] | FACT | FS1, OBDT, ROM |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 4 banks, 256 KB, file slots [0, 1, 8, 9] (the order is INFERENCE, as [EV] conflict K7: the checksum passes under [0, 1, 8, 9] and [8, 1, 0, 9]); code in banks 0, 8 and 9 (census 5829, 904 and 1003 instructions), calibration in bank 1 (44), reset path in bank 8, VID at 9:FF06 | FACT | EVC, ROM, RUN, EV |
| Checksum | sums to zero under [0, 1, 8, 9]: word sum of bank 8 2000-FFFF, bank 1 2000-DFFF (not 9FFF as NGIC9), bank 0 2000-FFFF and bank 9 2000-FEFF, loop in bank 8 at 8:64F7 (cksum2); eec-run: 'code checksum sums to 0' [RUN] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | RUN, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet). The bank-1 DTC table has one coil-primary code per coil, P0351-P0360 | UNKNOWN | EV, ROM |
| DCL / CART | 'no' by the window-scan rule: no access to the CART control registers in an idle run of the window-scan tool on this image (its CBR2 control row equals the committed scan-8065.tsv row) | FACT | RUN, WS |
| DUCE | DUCE/HLOS window 0F40-0F6E used (mask option D(0F)) | FACT | RUN, WS |
| PATS | a PATS fault code, no traced PATS design. P1260 is in the bank-1 DTC table at 1:91CC (the run of DTC words 1:91B6-1:9355), which holds no U1451 and no PATS B-code. None of the three traced designs is present: no NGIC9 reader of 1:20C3 (9b f0 63 00), no RZASA SET/CLEAR helper, CRC init 0x3791 or report header 41 93 06, no CDAN switch site, query header 43 97 or callback compare 99 7f 3b (the RZASA CRC-poly bytes 08 84 occur three times, none as a CRC instruction). 9:FF13 = 00, which is not a PATS switch in any traced image [PATS]. Which code sets P1260, and what it cuts, is not traced | FACT | ROM, PATS, RUN |
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. Roger_Stock passes the 8065 health verdict over 2M instructions from reset since V3d's LSI D echo (tests/eec_v_verdict.rs) | FACT | EV |

- The VID block holds a 17-character VIN at 9:FF80-9:FF90; it is not reproduced here. Decoded [VIN]: WMI 1FT, series X17 = F-150 Super Cab Styleside 2WD ('97-'03) (INFERENCE, read by position from a flattened table), engine L = Triton 5.4 SOHC 16V, plant K = Kansas City Assembly; model-year character = 2000 [GK].
- The VID copyright reads 'Copyright Ford Motor Co. 2002' while the part and VIN are 2000-01: the module carries a later calibration (INFERENCE) [ROM].
- Stock as far as checked: the copyright text is intact and the code checksum sums to zero; 'Stock' in the file name is the uploader's word [ROM].
- CoreTuning lists 51 MPAL6 rows: 2000 5.4L E Series (17), Excursion (6), Expedition (4), Navigator (3), Truck (17), and 2001 Truck (4) [CT]. The Moates chart lists 48 MPAL6 catch codes, HIA0 among them, with no vehicle columns filled [MC].
- FS1 pages for HIA0: oem-engine-computer-programmed-updated-2000-ford-truck-yu7a-12a650-bha-hia0.html and the matching 2001 page [FS1].

#### v4-76ae39429127a901

**N9XJ6**, EEC-V, 1 image: `N9XJ6/roms/WADC (updated to WADE)(N9XJ6D7).bin`.

Census grouping (FACT, [EVC][ROM]): 6475 instructions, bank 8 6348; code in bank 8 as in NGIC9, but no bank matches any other EEC-V image (bank 0 e06b0eeb, bank 8 d59233c3) [EVC]. Nearest bank 8 is NGICA2Z with 55657 bytes different; WANA (N9XL1) bank 0 differs by 12703, bank 8 by 54171 [RUN].

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | N9XJ6 (VID text N9XJ6D7.HEX; read as strategy N9XJ6 plus calibration D7, as NGICA2Z is read) | INFERENCE | ROM |
| Catch codes | WADE (the VID hardware-id WR2ADE is part WR2A-12A650-DE, which fordmods lists as WADE); WADC (file name only: the box before the update, by the file name 'WADC (updated to WADE)') | FACT | ROM, FMW, SPUD |
| Vehicle | Ford Falcon (AU Series 1) Fairmont sedan: SPUD 'WADC \| S1 \| Automatic \| I6 \| Fairmont' and 'WADE \| S1 \| Automatic \| I6 \| Fairmont' [SPUD]; fordmods 'WADE - AUI 4.0L auto 09/98 fairmont sedan - WR2A-12A650-DE' [FMW] | FACT | SPUD, FMW |
| Years | 1998-99: fordmods dates WADE '09/98' [FMW], the start of AU production (September 1998) [WP-AU]; the VID copyright 'Copyright Ford Motor Co. 1999' is the date of the software, not the car [ROM] | FACT | FMW, WP-AU, ROM |
| Market | Australia | FACT | SPUD, FMW |
| Engine code | 4.0 I6 petrol (not VCT, not LPG: SPUD's engine column says I6 for WADC and WADE; fordmods 'AUI 4.0L') | FACT | SPUD, FMW |
| Displacement (L) | 4.0 | FACT | FMW |
| Cylinders | 6 (SPUD engine column 'I6'; not read from the ROM) | FACT | SPUD |
| Valves | UNKNOWN: neither list names N9XJ6, WADC or WADE, and no fetched page gives a valve count for the AU I6 (Wikipedia gives it as SOHC) | UNKNOWN | MS, CT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | petrol (SPUD I6, fordmods 'petrol' for WADE); air metering not read from this ROM; speed density by analogy with NGIC9, the later AU strategy, whose dantob labels show a VE table and MAP scalers | INFERENCE | SPUD, FMW, GK |
| Transmission | automatic | FACT | SPUD, FMW |
| Part no. / module | VID hardware-id field 'WR2ADE *' (9:FF14), the part WR2A-12A650-DE, which fordmods lists as WADE | FACT | ROM, FMW |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 4 banks, 256 KB, file order [0, 1, 8, 9] (as NGIC9: INFERENCE per [EV] conflict K7; the checksum alone allows ten orders). The census reaches 6348 of 6475 instructions in bank 8; banks 0, 1 and 9 open with 40-entry vector stubs that jump to bank 8; the code checksum loop is in bank 0 at 0:4421; calibration in bank 1 (pointer 8:2062 = 2060, as NGIC9); VID at 9:FF06 | FACT | EVC, ROM, EV, RUN |
| Checksum | sums to zero under the bank order [0, 1, 8, 9] and the NGIC9 ranges (bank 8 2000-FFFF, 1 2000-9FFF, 0 2000-FFFF, 9 2000-FEFF), loop at 0:4421; cksum2 passes 10 of the 24 orders [RUN] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | RUN, CAT |
| Ignition | waste-spark coil pack on a 36-1 crank trigger, for the AU as a whole ('With the AU model Ford went back to the 36-1 crank trigger and waste spark ignition' [HT]); in the ROM UNKNOWN (no 8065 HSO model yet) | FACT | HT, EV |
| DCL / CART | 'no' by a static pass only: linear eec-dis of banks 0 and 8 finds no [R0+d] operand in 0900-09FF or 1200-12FF and no CCR store (nn28/nn29) on any page; its page 0C and 0F operands are those of NGIC9A5 (class 'no' in [WS]). The dynamic window scan was not run | INFERENCE | RUN, WS |
| DUCE | HLOS/DUCE registers 0F62-0F6E (0F62 stb x6, 0F6E stb x6, 0F64-0F68 stw), the same operand set as NGIC9A5; static pass only, names borrowed from NGIC9's window scan | FACT | RUN, WS |
| PATS | a fixed-code receiver on HSI4, not the NGIC9 challenge/response. None of NGIC9's PATS bytes is in the image (no 'cmpb R0,[Rf0+63]' reader, no seed 0x7612, no learn key 0x5279/0x6073, no 'ldw 8060' TX word, no R9E disabled-branch bytes), while WANA (N9XL1) has all of them. The dispatcher at 8:2DCA calls 8:3521, which (gated by 1:20C9 polarity and R86.b4) times edges against 1:20BA = 0198 with window 1:20BC = 0030 and shifts bits into an 11-bit word. A match with 1:20C2 = 009B sets R86.b4 and ends reception; a match with 1:20C4 = 0764 (009B XOR 7FF, its complement) sets R7F.b5 without ending it; R7F.b5 is cleared on a 009B match or a bad bit interval (which also resets the shift word to FFFF), and any other word leaves it. The tick at 8:2FCB-8:3000 reads byte 1:20C8 = 01: when it is 0, or R86.b4 is already set, or either of the first two word compares (8:2FD8 against 1:20C0 = 07D0, 8:2FE2 against 1:20BE = FFFF) exits by jc, it goes to 8:2FFA, which masks HSI4 (Rc.b4), sets R86.b4 and clears R87.b6; after the third compare (8:2FEC against 1:20C6 = 005A) it either sets R87.b6 and unmasks HSI4 or only clears R87.b6. Every tick clears R87.b6 once R86.b4 is set, so R87.b6 means 'receiver armed, code not yet received'. Readers: 0:2461 copies R87.b6 into bit 4 of [R70+BE]; 0:3EB3-0:3EC3, when R7D.b7 and R87.b6 are set, calls 0:5212 on one of two paths chosen by R7F.b5; 0:5212 (20 callers) reads an inline word (0544 or 0542), sets bit 0 or 1 of that byte and counts at 048B or 048A, a fault-store pattern whose entry is not identified. Bank 1 DTC table holds P1259, P1260, P1269 at 1:7DFE-7E02, the same run as NGIC9's 1:815A. No CDAN SCP pattern, no U1451 word. VID 9:FF13 = 00. No reader that cuts spark or fuel was found | INFERENCE | RUN, ROM, PATS, SPUD, FMW |
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. N9XJ6D7 passes the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) | FACT | EV |

- Series 1 AU: 'AU ECU's starting with W are Series 1. 12xx ECU's are Series 2 and 22xx are Series 3' [FMW]; the hardware-id prefix WR2A fits [ROM].
- The VID copyright is 1999; NGIC9's VIDs give 2000-02 [ROM]. 1:20C8 is here the byte that switches the HSI4 code receiver on (01), INFERENCE; in NGIC9 the same address is a keep-running rpm [ROM][PATS].
- The file name says the box was WADC and was updated to WADE (INFERENCE, from the file name only); the VID hardware-id WR2ADE agrees with WADE [ROM][CAT].
- No list names N9XJ6 (Moates, CoreTuning, dantob) [MS][CT][DT]; the download URL was not recorded [CAT].

#### v4-3b9dbef434d9015c

**N9XL1**, EEC-V, 1 image: `N9XL1/roms/WANA AU1 (N9XL1N6).bin`.

Census grouping (FACT, [EVC][ROM]): 6676 instructions: bank 0 43, bank 1 41, bank 8 6549, bank 9 43; ROMBANK 8:132, 9:1 [EVC]. Code in bank 8 as in NGIC9 (6828), but no bank matches any other EEC-V image (bank 0 4abcbc07, bank 1 fd99dce9, bank 8 717d349b, bank 9 d44df12e). Least different: NGIC9 12AF bank 0 11671 bytes, bank 8 55465; WADC (N9XJ6) bank 0 12703, bank 8 54171. Bank 8 differs in about 55k of 64k bytes against both, so the NGIC9 likeness rests on matching byte sequences (PATS tick, Rf0 idiom), not on aligned bytes [RUN].

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | N9XL1 (VID text N9XL1N6.HEX; read as strategy N9XL1 plus calibration N6, as NGIC9A5 = NGIC9 + A5) | INFERENCE | ROM |
| Catch codes | WANA (the file name, and the VID hardware-id WR2ANA is the part WR2A-12A650-NA that fordmods lists as WANA; no list ties this image itself to WANA) | INFERENCE | SPUD, FMW, ROM |
| Vehicle | Ford Falcon (AU Series 1) Futura, automatic, I6: SPUD row 'WANA \| S1 \| Automatic \| I6 \| Futura' [SPUD]; fordmods 'WANA - AU Auto - WR2A-12A650-NA' [FMW] | FACT | SPUD, FMW |
| Years | AU Series 1 ('S1' [SPUD]; SPUD's legend: 'S1 - All original Smartlock 1998 or early 1999 build AU Falcons'); a fordmods poster's WANA car was an 'Aug 99 wagon' [FMW]; the VID copyright 1999 is the date of the software, not the car [ROM] | FACT | SPUD, FMW, ROM |
| Market | Australia | FACT | SPUD |
| Engine code | I6 (not VCT, not LPG: the SPUD engine column, where those codes read 'VCT', 'LPG' or 'I6/LPG') | FACT | SPUD |
| Displacement (L) | 4.0 (the AU Falcon I6 is the 4.0; fordmods gives the neighbouring WADE as 'AUI 4.0L auto') | INFERENCE | WP-AU, FMW |
| Cylinders | 6 | FACT | SPUD |
| Valves | 2 per cylinder (SOHC 12-valve 4.0 I6) | INFERENCE | GK |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | petrol (SPUD engine 'I6', not 'LPG' or 'I6/LPG'); the air metering was not read from this ROM (NGIC9, the nearest code, is speed density by dantob's labels) | INFERENCE | SPUD, DT |
| Transmission | automatic | FACT | SPUD, FMW |
| Part no. / module | VID hardware-id field WR2ANA (9:FF14 'WR2ANA *'), the part WR2A-12A650-NA that fordmods gives for WANA | FACT | ROM, FMW |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 4 banks, 256 KB (bank order [0, 1, 8, 9] as NGIC9: INFERENCE, a strong one, per [EV] conflict K7; the checksum alone allows 10 orders); code in bank 8 (6549 of 6676 census instructions), calibration in bank 1 (Rf0 = 0x2060 from the pointer table at 8:2062, loaded by 'ld R24,#2062' at 8:254A and 8:F40A, as NGIC9), VID at 9:FF06 | FACT | EV, EVC, ROM |
| Checksum | sums to 0000 under bank order [0, 1, 8, 9]: the NGIC9 word sum (bank 8 2000-FFFF, bank 1 2000-9FFF, bank 0 2000-FFFF, bank 9 2000-FEFF), its loop found at bank 0 4513 (NGIC9: 450E) [RUN] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | RUN, ROM, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | 'no' by the window-scan rule: 0900-09FF and most of 0C00-0C7F swept as RAM, single accesses at 0923/0934; the same 57 window addresses as NGIC9 12AF (idle run 2026-11-23, whose 12AF control row equals the committed scan-8065.tsv row) | FACT | RUN, WS |
| DUCE | HLOS/DUCE registers 0F62-0F6E (0F62, 0F64, 0F66, 0F68, 0F6C, 0F6E), as NGIC9 | FACT | RUN, WS |
| PATS | the NGIC9 PATS code, on by its enable byte (INFERENCE by code likeness; the bytes are FACT): cal byte 1:20BE = 01 (file offset 0x120BE; [Rf0+5E], Rf0 = 0x2060), where 1:20C3 is FF. The byte string cmpb R0,[Rf0+5E] (9B F0 5E 00) occurs exactly twice, at 8:321F (tick) and 8:C599 (manager), each where NGIC9 reads 1:20C3 (8:328E, 8:CA6D). The tick 8:321F-8:32A7 (137 bytes) equals NGIC9's at 120 positions (123 by sequence match; the differences are RAM and calibration offsets, and one andb R98,#7F missing). The manager matches NGIC9 up to its jne/sjmp-to-return; after it NGIC9 runs a second gate (9b 01 0b 12 00 ...) that WANA lacks. R9E bit-6 jnb tests: 4, as in NGIC9 (8:337F, 8:40B8, 8:40D0, 8:C86D). DTC words P1259/P1260/P1269 in bank 1 at 1:7F0C (NGIC9 1:815A, same neighbours). VID byte 9:FF13 = 00. Not re-traced here: the challenge/response behaviour of [PATS] (RX HSI4, TX HSO 0x0F, PIP edges dropped when immobilised, DTCs from self-test only). Emulator route: patch 1:20BE to 00, which moves the code checksum by 0x0001 (0000 to FFFF), so rebalance or accept P0605 | INFERENCE | ROM, RUN, PATS |
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. N9XL1N6 fails the 8065 health verdict over 2M instructions from reset: a watchdog reset since the CAM write reservation (2026-11-30; HLOS entered before). Its own code reserves 15 slots, and the bare run fills the other 15 with HSO0 (injector) off commands until its tick's wait at 8:31bc outlasts the watchdog (tests/eec_v_verdict.rs; open: emulator/docs/plans/n9xl1-hso-pileup.md) | FACT | EV |

- The calibration layout differs from NGIC9/NGICA: the bank-1 vectors at 1:2010 are 8460 8465 ... (NGIC9/NGICA: 86a4 86a9 ...), and the calibration pointer table at 8:2062 reads 2060 26BC 34FA 4832 502C 577E 5BBE 7C8A (12AF: 2060 26DC 3518 497E 5178 58CA 5D2C 7ED6) [ROM].
- Catch-code prefix: 'The first letter is related to year of manufacture'; 'W*** and X*** codes are likely S1 PCMs, and 1*** and 2*** are S2/3 PCMs' (SPUD's unconfirmed rules) [SPUD]. fordmods: 'AU ECU's starting with W are Series 1' [FMW].
- Immobiliser: fordmods says 'Smartshield was introduced as a running change during Series 1, approx May 99 ... The WANA listed, for example, is a Smartshield ECU' [FMW]; SPUD tags WANA 'S1', and its legend reads 'S1 - All original Smartlock 1998 or early 1999 build AU Falcons' and 'S1.5 - Smartshield Immobilizer with S1 sensors' [SPUD]. The ROM carries the NGIC9 challenge/response (the S2/3 code), switched on by 1:20BE = 01, which fits Smartshield [ROM].
- Neither the Moates lists nor the CoreTuning CSV names N9XL1, WANA or any AU Falcon strategy; dantob/aus-eec has no WANA image [MS][CT][DT].
- The file name is the pcmhacking.net poster's; the download URL was not recorded [CAT].
- AU production September 1998 to September 2002 (search summary) [WP-AU].

#### v4-e348b5c5b1c5cc0b

**PYAF2**, EEC-V, 1 image: `PYAF2/roms/2L2AAC_PYAF246.256k.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | PYAF2 (VID text PYAF246.HEX, read as strategy PYAF2 plus calibration 46, as NGICA2Z is read; the Moates chart lists strategy PYAF2 with code SDQ2 [MC]) | INFERENCE | ROM, MC |
| Catch codes | SDQ2 (by the part number only: obdtester gives 2L2A-12A650-AC as catchword SDQ2 [OBDT-ST]; no label or VID field gives a catch code) | INFERENCE | OBDT-ST, ROM |
| Vehicle | Ford Explorer Sport Trac: the poster describes the truck read as '2002 Sport Trac 4.0 SOHC Auto', hardware code MP2-111 [EFI1]; the VID VIN field (9:FF80-FF90) reads '1FMZU67E...' [ROM], and the VIN table gives model code U67 as 'Ford Explorer Sport Trac; 4x2 ('01-'05)' [VIN]. INFERENCE: that position 8, E, is the light-truck engine code of the 4.0 SOHC 12V V6 (the decode [VIN]). Positions 12-17 are overwritten in the repo copy and never reproduced | FACT | EFI1, ROM, VIN |
| Years | 2002 (the poster [EFI1]; VID 'Copyright Ford Motor Co. 2002' at 9:FF63 [ROM]) | FACT | EFI1, ROM |
| Market | North America (VIN position 1 is 1: built in the USA) | INFERENCE | ROM, GK |
| Engine code | 4.0 SOHC: the poster says '4.0 SOHC' [EFI1]. INFERENCE, that it is the V6: VIN position 8 is E, decoded as the light-truck code 'V6, 4.0 L, Multi-port EFI SOHC 12V' [ROM][VIN]; obdtester gives the part 2L2A-12A650-AC as '4.0L V6_SOHC' [OBDT-ST], a match through a part number read from the VID field '2L2AAC' (INFERENCE, as box_code); the engine family name, Cologne, is general knowledge [GK] | FACT | EFI1, ROM, VIN, OBDT-ST, GK |
| Displacement (L) | 4.0 | FACT | EFI1, OBDT-ST |
| Cylinders | UNKNOWN from the ROM (no group has a cylinder count from 8065 code yet); a V6 by the engine [EFI1] | UNKNOWN | ROM, EFI1 |
| Valves | 12 (SOHC, 2 per cylinder): the VIN table row for code E reads 'Multi-port EFI SOHC 12V' [VIN] | INFERENCE | VIN |
| Aspiration | naturally aspirated (the 4.0 SOHC V6 of the Explorer family was not supercharged or turbocharged; the VIN row names no charger) | INFERENCE | GK, VIN |
| Fuel metering | UNKNOWN: no PYAF2 definition was found and the calibration was not decoded | UNKNOWN | MS, TP, EFI3 |
| Transmission | automatic ('Auto' [EFI1]); the gearbox model is not given | FACT | EFI1 |
| Part no. / module | 2L2A-12A650-AC: the VID hardware-id field reads '2L2AAC *' (FACT, bytes 9:FF14), read as prefix 2L2A plus suffix AC, as the CDAN4 and ATAFF fields are read; the poster writes '2L2A-12A550-AC' (verbatim; 12A550 read as a slip for 12A650) and hardware MP2-111 [EFI1]; obdtester lists 2L2A-12A650-AC as SDQ2, MP2-111 [OBDT-ST] | INFERENCE | ROM, EFI1, OBDT-ST |
| Processor | 8065 | FACT | ROM, EV |
| Banks | 4 banks: the supplied dump was 229376 bytes, 4 x 56 KB slots each holding 0x2000-0xFFFF of one bank, in file order bank 1, 8, 0, 9. The slot headers give it: slot 0 starts 27 FE 0C 20, the bank-1 header; slot 1 starts with the boot stub FF FA E7, which opens bank 8; slot 3 holds the VID PYAF246.HEX at FF06, so it is bank 9; slot 2 is bank 0. CVAF1's three images and ATAFF's RUTH open bank 1 with 27 FE 0C 20 and bank 8 with FF FA E7 and hold their VID at 9:FF06 [ROM]. image.rs rules 1-3 give the same order, and of the 24 orders only it and 1, 0, 8, 9 sum to zero. The repo copy puts each bank at 0x2000 of a 64 KB block in bank order 0, 1, 8, 9, the order of the other 256 KB images, FF below 0x2000; image.rs rules 1-3 give [0, 1, 8, 9] for it | FACT | ROM, EV, CAT |
| Checksum | sums to zero under the detected map (download: file order 1, 8, 0, 9; repo copy: 0, 1, 8, 9): the loops at 8:B5A9-8:B5E7 sum 8:2000-FFFF, 1:2000-DFFF, 0:2000-FFFF and 9:2000-FEFF to 0000 (a Python copy of the image.rs loop search, on the original and on the repo copy; the overwritten VIN bytes at 9:FF8B-FF90 are outside every summed range) [ROM] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | ROM, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet; not run) | UNKNOWN | EV |
| DCL / CART | UNKNOWN: the window scan was not run on this image (no emulator run on 2026-11-25) | UNKNOWN | WS |
| DUCE | UNKNOWN: not run, as dcl | UNKNOWN | WS |
| PATS | UNKNOWN: the image was not traced; [PATS] covers the 2026-11-20 images only. VID byte 9:FF13 = 00 [ROM] | UNKNOWN | PATS, ROM |
| Emulator support | EEC-V V2: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled. PYAF246 loads with its bank map and a zero code checksum, and passes the 8065 health verdict over 2M instructions from reset since V3d's LSI D echo (tests/eec_v_verdict.rs) | FACT | EV |

- Downloaded 2026-11-25 without a login from the EFIDynoTuning forum, attachment id=7792 of topic t=1295, served as '2002 4.0 sport trac 2L2AAC_PYAF246-20231126-183736 11-26-23.bin' (229376 bytes, sha256 f69637729b338b38e8e7cfa0c15b69eb6f2456a5c206007a4f7f3e09f22ef8f4). A PCMflash (Scanmatik) read of the poster's 2002 Sport Trac; whether it is stock is not stated (the file name dates the read 2023-11-26) [EFI1].
- The same poster attached a file of the same name in 2023 (t=952, id=5305, 224 KiB); it was not downloaded, so whether it is byte-identical is UNKNOWN [EFI2].
- The VID VIN field (9:FF80-FF90) holds a full 17-character VIN. The repo copy overwrites positions 12-17 (the production sequence, 9:FF8B-FF90) with six '*' bytes (2A), outside every checksum range; nothing else differs from the FF-padded original [ROM].
- Other VID bytes: 9:FF13 = 00; 'HR' at 9:FFA8; 9:FFFC-FFFF = D6 95 FF 91 [ROM].
- Strategy coverage: the Moates chart lists PYAF2 for AYP0, CWE0, DVT0, ETN2, FFL2, JPC4, SBH2 and SDQ2 [MC]; obdtester's Sport Trac 4.0L V6_SOHC lists hold six of them (AYP0, CWE0, ETN2, FFL2, SBH2, SDQ2) as 2001-02 modules on MP2-111 to MP2-114 [OBDT-ST]; DVT0 and JPC4 are not there. CoreTuning has PYAF1 and PYAF7 (filed under 'Ranger 3.0L 2002') but no PYAF2 row [CT].
- Other vehicles: the Moates chart lists PYAF2 also for JPC4 and DVT0 [MC], and CoreTuning files PYAF1 (JPC1-3) and PYAF7 under 'Ranger 3.0L 2002' [CT], so PYAF2 likely also serves the 3.0 OHV Ranger (INFERENCE). 4.0 SOHC describes this image's calibration (SDQ2), not every PYAF2 calibration.
- Definitions: none for PYAF2 was found. Moates' EEC Editor list has .def files for the 4.0 SOHC strategies PCAG2, PCAG6, PYBD3, PYCL5, PYCL7 and QAAC5, 'edit only' [MS]; EFIDynoTuning makes PYCL4/PYCL7 xdf files for premium members only [EFI3][EFI2]; the TunerPro definition list has no Ford truck 4.0 entry [TP]. None was downloaded.
- Also in t=1295: decipha's 'Stk_VMH3_convert.bin' (256 KiB), a 2001 Explorer Sport VMH3 manual calibration converted to PYCL4, so not a stock image; not imported [EFI1].

#### v4-9e91ef43fe042a39

**CRAJ0**, EEC-V, 2 images: `CRAJ0/roms/AOL3.BIN`, `CRAJ0/roms/LAQ2.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | CRAJ0 (the eecanalyzer folder name; VID text CRAJ0M8.HEX read as strategy CRAJ0 plus a calibration suffix) | INFERENCE | EA, ROM |
| Catch codes | AOL3, LAQ2 (file names on eecanalyzer; no list ties them to catch codes) | INFERENCE | EA |
| Vehicle | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Years | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Market | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Engine code | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Displacement (L) | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Cylinders | UNKNOWN: not researched | UNKNOWN | EA |
| Valves | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Aspiration | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Fuel metering | UNKNOWN: not researched | UNKNOWN | EA |
| Transmission | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Part no. / module | VID hardware-id field: F8ZFAED (AOL3.BIN), F8ZFHC (LAQ2.BIN) | FACT | ROM |
| Processor | 8065 | FACT | EV, ROM |
| Banks | 4 banks; downloaded as AOL3.BIN 221184 B, LAQ2.BIN 221184 B with banks 0, 1, 9, 8 in file order [EAI]; the repo copy is 256 KB in bank order [0, 1, 8, 9], which the loader detects [CAT] | FACT | EAI, CAT |
| Checksum | sums to 0000 under the detected bank order [0, 1, 8, 9] (the loader's code checksum) [EAI] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EAI, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| DUCE | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| PATS | UNKNOWN: not researched | UNKNOWN | EA |
| Emulator support | EEC-V V2 and V3: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled; both images pass the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) [EVV]; a strategy key from the walk by banks; no definition, plant or self-test decode | FACT | EVV |

- Imported 2026-11-25 from eecanalyzer's free EEC-V folder CRAJ0 [EA]; the download layout and the padding are in roms/public/README.md [EAI].

#### v4-3de82d86d1885629

**CVAE7**, EEC-V, 3 images: `CVAE7/roms/CVAE7F8.BIN`, `CVAE7/roms/CVAE7R5.BIN`, `CVAE7/roms/KGU2.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | CVAE7 (the eecanalyzer folder name; VID text CVAE7F8.HEX read as strategy CVAE7 plus a calibration suffix) | INFERENCE | EA, ROM |
| Catch codes | CVAE7F8, CVAE7R5, KGU2 (file names on eecanalyzer; no list ties them to catch codes) | INFERENCE | EA |
| Vehicle | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Years | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Market | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Engine code | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Displacement (L) | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Cylinders | UNKNOWN: not researched | UNKNOWN | EA |
| Valves | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Aspiration | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Fuel metering | UNKNOWN: not researched | UNKNOWN | EA |
| Transmission | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Part no. / module | VID hardware-id field: YR3FJA (CVAE7F8.BIN), YR3FHC (CVAE7R5.BIN), YR3FHC (KGU2.BIN) | FACT | ROM |
| Processor | 8065 | FACT | EV, ROM |
| Banks | 4 banks; downloaded as CVAE7F8.BIN 221184 B, CVAE7R5.BIN 221184 B, KGU2.BIN 221184 B with banks 0, 1, 9, 8 in file order [EAI]; the repo copy is 256 KB in bank order [0, 1, 8, 9], which the loader detects [CAT] | FACT | EAI, CAT |
| Checksum | sums to 0000 under the detected bank order [0, 1, 8, 9] (the loader's code checksum) [EAI] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EAI, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| DUCE | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| PATS | UNKNOWN: not researched | UNKNOWN | EA |
| Emulator support | EEC-V V2 and V3: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled; all 3 images pass the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) [EVV]; a strategy key from the walk by banks; no definition, plant or self-test decode | FACT | EVV |

- Imported 2026-11-25 from eecanalyzer's free EEC-V folder CVAE7 [EA]; the download layout and the padding are in roms/public/README.md [EAI].

#### v4-3d6592fdb66d9d2e

**KMAK6**, EEC-V, 1 image: `KMAK6/roms/KKMAK6.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | KMAK6 (the eecanalyzer folder name; VID text KMAK6Z2.HEX read as strategy KMAK6 plus a calibration suffix) | INFERENCE | EA, ROM |
| Catch codes | KKMAK6 (file names on eecanalyzer; no list ties them to catch codes) | INFERENCE | EA |
| Vehicle | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Years | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Market | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Engine code | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Displacement (L) | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Cylinders | UNKNOWN: not researched | UNKNOWN | EA |
| Valves | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Aspiration | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Fuel metering | UNKNOWN: not researched | UNKNOWN | EA |
| Transmission | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Part no. / module | VID hardware-id field: 98ABZJ (KKMAK6.bin) | FACT | ROM |
| Processor | 8065 | FACT | EV, ROM |
| Banks | 4 banks; downloaded as KKMAK6.bin 221184 B with banks 0, 1, 9, 8 in file order [EAI]; the repo copy is 256 KB in bank order [0, 1, 8, 9], which the loader detects [CAT] | FACT | EAI, CAT |
| Checksum | sums to 0000 under the detected bank order [0, 1, 8, 9] (the loader's code checksum) [EAI] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EAI, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| DUCE | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| PATS | UNKNOWN: not researched | UNKNOWN | EA |
| Emulator support | EEC-V V2 and V3: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled; the image passes the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) [EVV]; a strategy key from the walk by banks; no definition, plant or self-test decode | FACT | EVV |

- Imported 2026-11-25 from eecanalyzer's free EEC-V folder KMAK6 [EA]; the download layout and the padding are in roms/public/README.md [EAI].

#### v4-f92b98af2d264238

**RVAF3**, EEC-V, 1 image: `RVAF3/roms/TDC0.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | RVAF3 (the eecanalyzer folder name; VID text RVAF3C8.HEX read as strategy RVAF3 plus a calibration suffix) | INFERENCE | EA, ROM |
| Catch codes | TDC0 (file names on eecanalyzer; no list ties them to catch codes) | INFERENCE | EA |
| Vehicle | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Years | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Market | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Engine code | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Displacement (L) | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Cylinders | UNKNOWN: not researched | UNKNOWN | EA |
| Valves | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Aspiration | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Fuel metering | UNKNOWN: not researched | UNKNOWN | EA |
| Transmission | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Part no. / module | VID hardware-id field: 1U7ABVA (TDC0.BIN) | FACT | ROM |
| Processor | 8065 | FACT | EV, ROM |
| Banks | 4 banks; downloaded as TDC0.BIN 221184 B with banks 0, 1, 9, 8 in file order [EAI]; the repo copy is 256 KB in bank order [0, 1, 8, 9], which the loader detects [CAT] | FACT | EAI, CAT |
| Checksum | sums to 0000 under the detected bank order [0, 1, 8, 9] (the loader's code checksum) [EAI] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EAI, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| DUCE | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| PATS | UNKNOWN: not researched | UNKNOWN | EA |
| Emulator support | EEC-V V2 and V3: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled; the image passes the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) [EVV]; a strategy key from the walk by banks; no definition, plant or self-test decode | FACT | EVV |

- Imported 2026-11-25 from eecanalyzer's free EEC-V folder RVAF3 [EA]; the download layout and the padding are in roms/public/README.md [EAI].

#### v4-97d25a6ea561c7e8

**RVAFB**, EEC-V, 1 image: `RVAFB/roms/KSG2.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | RVAFB (the eecanalyzer folder name; VID text RVAFBB4.HEX read as strategy RVAFB plus a calibration suffix) | INFERENCE | EA, ROM |
| Catch codes | KSG2 (file names on eecanalyzer; no list ties them to catch codes) | INFERENCE | EA |
| Vehicle | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Years | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Market | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Engine code | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Displacement (L) | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Cylinders | UNKNOWN: not researched | UNKNOWN | EA |
| Valves | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Aspiration | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Fuel metering | UNKNOWN: not researched | UNKNOWN | EA |
| Transmission | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Part no. / module | VID hardware-id field: 1R3AAC (KSG2.BIN) | FACT | ROM |
| Processor | 8065 | FACT | EV, ROM |
| Banks | 4 banks; downloaded as KSG2.BIN 221184 B with banks 0, 1, 9, 8 in file order [EAI]; the repo copy is 256 KB in bank order [0, 1, 8, 9], which the loader detects [CAT] | FACT | EAI, CAT |
| Checksum | sums to 0000 under the detected bank order [0, 1, 8, 9] (the loader's code checksum) [EAI] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EAI, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| DUCE | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| PATS | UNKNOWN: not researched | UNKNOWN | EA |
| Emulator support | EEC-V V2 and V3: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled; the image passes the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) [EVV]; a strategy key from the walk by banks; no definition, plant or self-test decode | FACT | EVV |

- Imported 2026-11-25 from eecanalyzer's free EEC-V folder RVAFB [EA]; the download layout and the padding are in roms/public/README.md [EAI].

#### v4-33bf4f1f5ed7b3de

**RYAF0**, EEC-V, 1 image: `RYAF0/roms/MHS2.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | RYAF0 (the eecanalyzer folder name; VID text RYAF0T3.HEX read as strategy RYAF0 plus a calibration suffix) | INFERENCE | EA, ROM |
| Catch codes | MHS2 (file names on eecanalyzer; no list ties them to catch codes) | INFERENCE | EA |
| Vehicle | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Years | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Market | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Engine code | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Displacement (L) | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Cylinders | UNKNOWN: not researched | UNKNOWN | EA |
| Valves | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Aspiration | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Fuel metering | UNKNOWN: not researched | UNKNOWN | EA |
| Transmission | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Part no. / module | VID hardware-id field: 2R3ACC (MHS2.BIN) | FACT | ROM |
| Processor | 8065 | FACT | EV, ROM |
| Banks | 4 banks; downloaded as MHS2.BIN 221184 B with banks 0, 1, 9, 8 in file order [EAI]; the repo copy is 256 KB in bank order [0, 1, 8, 9], which the loader detects [CAT] | FACT | EAI, CAT |
| Checksum | sums to 0000 under the detected bank order [0, 1, 8, 9] (the loader's code checksum) [EAI] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EAI, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| DUCE | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| PATS | UNKNOWN: not researched | UNKNOWN | EA |
| Emulator support | EEC-V V2 and V3: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled; the image passes the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) [EVV]; a strategy key from the walk by banks; no definition, plant or self-test decode | FACT | EVV |

- Imported 2026-11-25 from eecanalyzer's free EEC-V folder RYAF0 [EA]; the download layout and the padding are in roms/public/README.md [EAI].

#### v4-f335e626f6a3634d

**RYAK1**, EEC-V, 1 image: `RYAK1/roms/LUF2.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | RYAK1 (the eecanalyzer folder name; VID text RYAK1Z4.HEX read as strategy RYAK1 plus a calibration suffix) | INFERENCE | EA, ROM |
| Catch codes | LUF2 (file names on eecanalyzer; no list ties them to catch codes) | INFERENCE | EA |
| Vehicle | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Years | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Market | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Engine code | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Displacement (L) | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Cylinders | UNKNOWN: not researched | UNKNOWN | EA |
| Valves | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Aspiration | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Fuel metering | UNKNOWN: not researched | UNKNOWN | EA |
| Transmission | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Part no. / module | VID hardware-id field: 3R3AEC (LUF2.BIN) | FACT | ROM |
| Processor | 8065 | FACT | EV, ROM |
| Banks | 4 banks; downloaded as LUF2.BIN 221184 B with banks 0, 1, 9, 8 in file order [EAI]; the repo copy is 256 KB in bank order [0, 1, 8, 9], which the loader detects [CAT] | FACT | EAI, CAT |
| Checksum | sums to 0000 under the detected bank order [0, 1, 8, 9] (the loader's code checksum) [EAI] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EAI, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| DUCE | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| PATS | UNKNOWN: not researched | UNKNOWN | EA |
| Emulator support | EEC-V V2 and V3: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled; the image passes the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) [EVV]; a strategy key from the walk by banks; no definition, plant or self-test decode | FACT | EVV |

- Imported 2026-11-25 from eecanalyzer's free EEC-V folder RYAK1 [EA]; the download layout and the padding are in roms/public/README.md [EAI].

#### v4-d56c58788cae9aa9

**RYAL0**, EEC-V, 1 image: `RYAL0/roms/LUF4.BIN`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | RYAL0 (the eecanalyzer folder name; VID text RYAL0M3.HEX read as strategy RYAL0 plus a calibration suffix) | INFERENCE | EA, ROM |
| Catch codes | LUF4 (file names on eecanalyzer; no list ties them to catch codes) | INFERENCE | EA |
| Vehicle | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Years | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Market | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Engine code | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Displacement (L) | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Cylinders | UNKNOWN: not researched | UNKNOWN | EA |
| Valves | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Aspiration | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Fuel metering | UNKNOWN: not researched | UNKNOWN | EA |
| Transmission | UNKNOWN: not researched; eecanalyzer gives no vehicle text [EA] | UNKNOWN | EA |
| Part no. / module | VID hardware-id field: 3R3AEE (LUF4.BIN) | FACT | ROM |
| Processor | 8065 | FACT | EV, ROM |
| Banks | 4 banks; downloaded as LUF4.BIN 221184 B with banks 0, 1, 9, 8 in file order [EAI]; the repo copy is 256 KB in bank order [0, 1, 8, 9], which the loader detects [CAT] | FACT | EAI, CAT |
| Checksum | sums to 0000 under the detected bank order [0, 1, 8, 9] (the loader's code checksum) [EAI] \| catalogue: '8065 multi-bank (not validated)' [CAT] | CONFLICT | EAI, CAT |
| Ignition | UNKNOWN in the ROM (no 8065 HSO model yet) | UNKNOWN | EV |
| DCL / CART | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| DUCE | UNKNOWN: no window scan run on this image | UNKNOWN | EA |
| PATS | UNKNOWN: not researched | UNKNOWN | EA |
| Emulator support | EEC-V V2 and V3: 8065 interrupts (40 sources), master and alternate timers, watchdog, HSO CAM, HSI FIFO, timed A/D and the DUCE HLOS countdown modelled; the image passes the 8065 health verdict over 2M instructions from reset (tests/eec_v_verdict.rs) [EVV]; a strategy key from the walk by banks; no definition, plant or self-test decode | FACT | EVV |

- Imported 2026-11-25 from eecanalyzer's free EEC-V folder RYAL0 [EA]; the download layout and the padding are in roms/public/README.md [EAI].

#### v4-7e0aa9cc7544d2ae

**ABAR0**, EEC-V, 1 image: `ABAR0/roms/EXIT.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | ABAR0 (VID 'ABAR0G6.HEX') | FACT | ROM, ET20345, FSOBD |
| Catch codes | EXIT | FACT | OWN30, ATP |
| Vehicle | Ford Scorpio Cosworth 2.9 24V | FACT | ATP, EVT |
| Years | 1994-95 [ATP]; a 1995 car [ET20343] | FACT | ATP, ET20343 |
| Market | Europe | INFERENCE | ATP |
| Engine code | BOB | FACT | EVT |
| Displacement (L) | 2.9 | FACT | ATP, EVT |
| Cylinders | 6 (a 2.9 V6) | FACT | ATP, EVT |
| Valves | 24 | FACT | ATP, EVT |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | MAF (A/D 6 over VCAL, the pair list 1:208C), sequential injection on HSO0-5 | FACT | ROM, EVT |
| Transmission | automatic: 'Scorpio Cosworth Automatic V6 24v' [ATP]; 'the V6 Cosworth's own EXIT ECU is Auto Trans only' [ET20343] | FACT | ATP, ET20343 |
| Part no. / module | 95GB-12A650-HC (VID '95GBHC'), module MLE-221 | FACT | ROM, ATP, FOC-S |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 2 (112 KB, file slots hold banks [1, 8]) | FACT | ROM, ET20345 |
| Checksum | the code checksum sums to zero over 8:2000-FFFF and 1:2000-FEFF | FACT | ROM |
| Ignition | EDIS-6: one spark-angle pulse on HSO8 (set 0x28 slot 0x11, clear 0x08 slot 0x13, 1:6D5B-1:6E06) to an ignition module outside the PCM | INFERENCE | ROM, EVT |
| DCL / CART | UNKNOWN: not traced yet (added 2026-11-30) | UNKNOWN | EV |
| DUCE | DUCE window 0x0F40-0x0F6E used: DCO0-7 periods from 8:E83A and widths from 0x119C (1:64A3-1:64F1), the HLOS keys and count (1:64F6-1:6503) | FACT | ROM |
| PATS | a query to a separate PATS module on the SCP bus (43 97, answer 7F authorises; 1:2080 = 01 enables it), the CDAN design; route (d) proved on the plant | FACT | ROM, ET20343, FSF |
| Emulator support | runs on the engine plant (BOB engine file): starts, idles in closed loop, PATS on the bus, the complete traced definition (every table, curve, scalar and flag its code reads), dashboard, phase, key cycle, stored codes and the scan link, every analogue input wired for faults, limp-home, and drives its A4LDE automatic (range, shifts 1st-4th, converter lock-up, solenoid, pump, purge, heater and EPC monitors); blockers in research/05-hardware-io/abar0-definition/README.md section 14 | FACT | ROM |

- Added 2026-11-30 from an owner-supplied image [OWN30]; the first public-corpus BOB image.

#### v4-a9d971a2b28750c9

**NGVB5**, EEC-V, 1 image: `NGVB5/roms/22CA.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | NGVB5 (VID 'NGVB5EZ.HEX') | FACT | ROM |
| Catch codes | 22CA | FACT | OWN01, ROM |
| Vehicle | Ford Falcon XR8 (AU2) | FACT | ET23142 |
| Years | 2001-2002 [ET23142]; the VID copyright reads 2000 [ROM] | FACT | ET23142, ROM |
| Market | Australia | FACT | ET23142 |
| Engine code | UNKNOWN | UNKNOWN | ET23142 |
| Displacement (L) | 5.0 | FACT | ET23142 |
| Cylinders | 8 (a 5.0 V8) | INFERENCE | ET23142, GK |
| Valves | UNKNOWN | UNKNOWN | ET23142 |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | UNKNOWN | UNKNOWN | ROM |
| Transmission | manual | FACT | ET23142 |
| Part no. / module | VID part field '2R23CA' | FACT | ROM |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 4 (256 KB, banks [0, 1, 8, 9]; the VID in bank 9) | FACT | ROM |
| Checksum | fails as supplied: the module's own loop (bank 0, 0:434A-0:43A4 in 22NA: 8:2000-FFFF, the data bank 2000-9FFF, 0:2000-FFFF, 9:2000-FEFF, compared with zero, 0:5051 called when not) sums to 0xF41C under the detected order, and to no zero under any other bank order. Modified after programming, or a read that differs from the chip: UNKNOWN which | FACT | ROM |
| Ignition | UNKNOWN: not traced yet (added 2026-12-01) | UNKNOWN | ROM |
| DCL / CART | UNKNOWN: not traced yet (added 2026-12-01) | UNKNOWN | EV |
| DUCE | UNKNOWN: not traced yet (added 2026-12-01) | UNKNOWN | EV |
| PATS | UNKNOWN: not traced yet (added 2026-12-01) | UNKNOWN | ROM |
| Emulator support | load and run: the walk by banks reaches the code (verdict ok); the image fails its own code checksum as supplied | FACT | ROM |

- Added 2026-12-01 from an owner-supplied image [OWN01].
- defs/NGVB5R6_256k_DIR.txt and _CMT.txt: SAD directory and comment files for 12QB, 12RB and 22CA (NGVB5R6, 2024), posted in the thread [ET23142], consolidated from a DMR file, TI Performance's NGVB5 XDF and an S6X. Kept as evidence and a lead, never a source.
- Bank 1 above 0xDFFF holds repeating 0xE0, 0xE1 ... values, not ROM (as a forum member found [ET23142]): a read of something other than the ROM there; outside the code checksum (bank 1 is summed to 0x9FFF only, as sailorbob notes).

#### v4-a732032110830e46

**NGVC0**, EEC-V, 1 image: `NGVC0/roms/22NA.256k.bin`.

| Field | Value | Label | Sources |
|---|---|---|---|
| Strategy name | NGVC0 (VID 'NGVC037.HEX') | FACT | ROM |
| Catch codes | 22NA | FACT | OWN01, ROM |
| Vehicle | Ford Falcon XR8 (AU2) | FACT | ET23142 |
| Years | 2001-2002 [ET23142]; the VID copyright reads 2001 [ROM] | FACT | ET23142, ROM |
| Market | Australia | FACT | ET23142 |
| Engine code | UNKNOWN | UNKNOWN | ET23142 |
| Displacement (L) | 5.0 | FACT | ET23142 |
| Cylinders | 8 (a 5.0 V8) | INFERENCE | ET23142, GK |
| Valves | UNKNOWN | UNKNOWN | ET23142 |
| Aspiration | naturally aspirated | INFERENCE | GK |
| Fuel metering | UNKNOWN | UNKNOWN | ROM |
| Transmission | automatic | FACT | ET23142 |
| Part no. / module | VID part field '2R23NA' | FACT | ROM |
| Processor | 8065 | FACT | EV, CAT |
| Banks | 4 (256 KB, banks [0, 1, 8, 9]; the VID in bank 9) | FACT | ROM |
| Checksum | fails the module's own loop as supplied: the loop in bank 0 (0:434A-0:43A4: 8:2000-FFFF, the data bank 2000-9FFF, 0:2000-FFFF, 9:2000-FEFF, compared with zero, 0:5051 called when not) sums to 0x2000; over the ranges of the forum definition defs/NGVC0.xls (its Config sheet: bank 1 to DFFF, the others the same) it sums to zero. INFERENCE: saved by a tool that balances bank 1 to DFFF while the module sums it to 9FFF only, so the module's ROM check fails on it | FACT | ROM, ET23142 |
| Ignition | UNKNOWN: not traced yet (added 2026-12-01) | UNKNOWN | ROM |
| DCL / CART | UNKNOWN: not traced yet (added 2026-12-01) | UNKNOWN | EV |
| DUCE | UNKNOWN: not traced yet (added 2026-12-01) | UNKNOWN | EV |
| PATS | UNKNOWN: not traced yet (added 2026-12-01) | UNKNOWN | ROM |
| Emulator support | load and run: the walk by banks reaches the code (verdict ok); the image fails its own code checksum as supplied | FACT | ROM |

- Added 2026-12-01 from an owner-supplied image [OWN01].
- The owner named the file a stock read; the read holds bank 1 only to 0xDFFF (its checksum range ends at 0x9FFF).
- INFERENCE: this may be the 216K file of one forum member who runs 22NA on a 5.6 engine with changes copied from 22KB [ET23142]; it sums to zero over his definition's checksum ranges, not the module's.
- defs/NGVC0.xls: that member's definition, posted in the thread (416 scalars, 234 functions, 102 tables, 148 datalog items; addresses are offsets in the 216 KB file, so 0x10192 is 1:0x4192). Kept as evidence and a lead, never a source; it holds VBA macros, which nothing here runs.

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
| Transmission | the documented car is automatic (TSS, TOT and "five solenoids" on PCM pins); "the V6 Cosworth's own 'EXIT' ECU is Auto Trans only" | FACT [EVT][ET20343] |
| Catch codes | A parts list gives **EXIT** = 95GB-12A650-HC (94-95, MLE-221), **EXAM** = -HD (95, MLE-221), **EACH** = -HE, **EVER** = -HF and **FILM** = -HG (95, MLE 221/221A), all 'Scorpio Cosworth Automatic V6 24v', and **TACK** = 98GB-12A650-EA (98-99, MLE-221/221A) [ATP]. One owner: "My BOB ECU is EXIT, (1996 year with separate PATS Module), and a 1998 I have as a spare (still with separate PATS Module), is TACK" [FSF]; another owner gives "a 1995 'EXIT' ABARO strategy" ECU [ET20343]. "your EXAM is deffo a BOB ECU" [FSF]. The FSF thread's opening poster gives the same HG/HE/HF codes with no source; whether he copied the parts list is UNKNOWN. EVER is a Cosworth unit in the parts list but doubted on the forum ("Never heard of a EVER on a scorpio"; "the EVER is still in doubt") [FSF] | FACT that the list and the posts say so (the list has errors elsewhere, e.g. one 1GAB row with part AA); the EXIT year is a CONFLICT (94-95, 1995, 1996); EVER's BOB status is a CONFLICT |
| Strategy / part | ABAR0 (file ABAR0AC, part 95GBHD, Module ID 0X018B), reflashed to file ABAT0VX, part 95GB-12A650-HG, for one car [EVT][EV]. A module read of another 1995 car gives part 95GBHC, strategy ABAR0G6 [FSOBD]. EXIT carries ABAR0: decipha, reading posted EXIT images, "EXIT1 is ABAR0 / EXIT2 is ABAT0" [ET20345]; the owner: "1995 'EXIT' ABARO strategy" [ET20343]. FILM uses ABAT0: sailorbob, "The EXIT no 2 ecu has been reflashed with the FILM calibration which uses the ABAT0 strategy", and, asked whether he meant FIRM, "I meant FILM, the FIRM calibration is from a 1.3l Fiesta" [ET20345]. So ABAT0 is a reflash (calibration FILM), not EXIT's stock code. The administrator's "HC = EXIT, HD = EXAM" [FSCC] is read off the same parts list [ATP]. Joined through the part suffix: FILM = HG [ATP] and ABAT0VX = HG [EVT], so ABAT0VX is the FILM file; EXIT = HC [ATP] and 95GBHC = ABAR0G6 [FSOBD]; EXAM = HD [ATP] and 95GBHD = ABAR0AC [EVT]. TACK's strategy is UNKNOWN | FACT that the sources say so for EXIT->ABAR0 and FILM->ABAT0 (no bytes read); INFERENCE for the joins through the part suffix (ABAT0VX = FILM, ABAR0G6 = EXIT, ABAR0AC = EXAM); TACK UNKNOWN |
| AMOK | EEC-V 2.9 24V in the corpus [CALR] \| a listing URL with part prefix 93GB, which fits a late BOA [EVT] | CONFLICT |
| PATS | "there is NO BYPASS for PATS on an EECV management system … unless it is a really late one it will have a separate PATS Module"; PATS fitted on that car (one dealer printout) | FACT [FSF][EVT] |
| Layout | 2 banks, 112 KB: "The EXIT ecu is a 2 bank ecu (112k)"; "The first 0x2000 of each bank is null data"; module hardware MLE221 on the EXITs (FoCOM: MLE-221A; parts list: MLE-221 for EXIT) | FACT that the sources say so; no image read [ET20345][FOC-S][ATP] |
| Public image | none: no ABAR, ABAT, EXIT, AMOK or TACK in catalog.tsv or skipped.tsv; the Moates chart's only Scorpio row is "Unknown \| 7GYA \| Scorpio \| 2.9L". J3 reads of two EXIT modules (ABAR0 and the ABAT0 reflash) are attached to eectuning t=20345, behind a login; see roms/wanted-scorpio-24v.md | FACT [CAT][MC][ET20345] |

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
| CRAI8, CRAIC, CRAJ0, CVAE7, CVAF1, KMAK6, RVAF3, RVAFB, RYAF0, RYAK1, RYAL0, VHAF7 | eecanalyzer EEC-V folders not imported; CRAJ0 "98 3.8/4.6" in the TunerPro list. CVAF1 has a group since 2026-11-23, from three pcmhacking images | FACT [EA][EV][T] |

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
| 22 | EEC-V checksums | all 76 sum to zero under their real bank order: the 39 of 2026-11-20 [EV], the 12 added 2026-11-23 [RUN], PYAF2 added 2026-11-25 (a Python copy of the loader's checksum, not an emulator run) [ROM], the 24 eecanalyzer images imported 2026-11-25 (the loader's checksum) [EAI] | catalog.tsv: '8065 multi-bank (not validated)' [CAT] | |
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
- [eec-v.md](../../emulator/docs/plans/eec-v.md) §1.1 calls EXIT 'a corpus claim only, not re-verified'; one owner's forum post [FSF] now names it, with TACK, and eectuning posts link it to ABAR0 [ET20345][ET20343]. §1.3's 'CCAQA: '94-95' now has a source [MS].

## Still unknown

- **Vehicle:** LA, ELK1, VET1, VP1, L2L, 300M/E290, BAN1/KID2, JOY0, SUB2 (no source names them); the model of the dantob 0000/0DDB Falcon; the model of LHBL1/P2Y0 ('trucks').
- **Strategy name:** X1L, M0M2, 8SD, LA, LB2, A1C, JOY0, L2L, 300M/E290, SUB2, aa.bin, the dantob folders (87DA etc. are folder names), and the BOA 1GAB/BABY and every Mondeo code.
- **Engine codes and valves:** no fetched source gives them for most US codes.
- **Air metering:** the A/D channel that feeds each MAF-shaped curve. Until a run moves one channel at a time, 'MAF' from the ROM stays INFERENCE. The type of air meter in LA, LB2, the PE family and aa.bin.
- **Cylinders:** PIPsC for LA, L2L and the dantob strategies; the PE family (conflict 12).
- **Injection:** a bench with no CID or signature PIP cannot tell sequential injection from a fallback mode in the truck and KID2 strategies.
- **EEC-V:** ignition, cylinders from the ROM and fuel metering need the V2 8065 interrupts and HSO. The VID fields `1R23xx` and `2R23xx` are not decoded as part numbers (`4U7AFSA` and `3U7AAMB` are the part numbers 4U7A-12A650-FSA and 3U7A-12A650-AMB [FS1]; fordmods gives WANA and WADE as WR2A-12A650-NA and -DE, the N9XL1 and N9XJ6 VID fields, and later Falcon PCMs with the prefix 3R23 [FMW]). For ATAFF (RUTH) the cylinders, firing order, injector channels and spark output were read statically [ATD], but the engine (Duratec 25 2.5 V6) and the manual gearbox are INFERENCE and the coil hardware is not known; the code level that balances the 12ND calibration (none in the corpus). Whether the MPON image is stock: its VID was edited by a tuner [EV] §4. Transmission for CDAN6 (JJE1), RZAU1 (MRA0) and the CDAN4 codes whose FS1 entry gives none (CCA1, FTE1, LJC1, GLS0, HDD0, JJT0, NYC0, RCX5, SPP5).
- **PATS:** traced in every EEC-V image of 2026-11-20 ([PATS]); VID byte 9:FF13 is not a switch in any of them. Of the images added 2026-11-23, N9XL1 carries the NGIC9 code (enable byte 1:20BE) and ATAFF the CDAN4 query (switch 1:2067), both read statically; N9XJ6 has a fixed-code HSI4 receiver whose effect is not traced; CVAF1, JCOL and MPAL6 list P1260 but hold none of the three traced designs, so their design is not traced [RUN]. Still unknown: the NGIC9 serial-EEPROM part, the RZASA/RZAU1 transponder cipher, the EBC register semantics behind the CDAN query, and which pins carry each PATS line.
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

Ids used in the TSV `sources` column and in the inline tags. Repo paths are relative to the repo root. Web pages were fetched on 2026-11-20 (the FMW, HT, GA-LPG, FPD, OBDT, WMP and EBM rows on 2026-11-23; the WM97, A24 and WECU rows on 2026-11-24; EFI1, EFI2, EFI3 and OBDT-ST on 2026-11-25) and read as raw text unless the entry says 'search summary'.

### Repo files

| Id | Source | Where | What it gives |
|---|---|---|---|
| GOLD | Identity golden file | [emulator/tests/data/identity-golden.tsv](../../emulator/tests/data/identity-golden.tsv) | Scheme 3 strategy key of each of the 113 EEC-IV images; verdict Unknown for P3M (8065 code). Used for the key and images columns. |
| EVV | EEC-V verdict file | [emulator/docs/plans/evidence/eec-v/v2-verdict.tsv](../../emulator/docs/plans/evidence/eec-v/v2-verdict.tsv) | The 8065 health verdict and p30 count of every catalogued banked image over 2M instructions from reset, as tests/eec_v_verdict.rs writes and checks it. |
| EAI | eecanalyzer EEC-V import | [research/09-calibrations/roms/public/README.md](roms/public/README.md) | How the 24 eecanalyzer EEC-V images of 2026-11-25 were mapped (bank markers and the code checksum), padded to 256 KB in bank order 0, 1, 8, 9 (no other byte changed) and checked (each loads by detection with a zero code checksum and an ok identity verdict). |
| REG | EEC-IV regression baseline | [emulator/testdata/eec-iv-regression.tsv](../../emulator/testdata/eec-iv-regression.tsv) | Health-check verdict over 2M instructions and trace hashes of every EEC-IV image; used for the emulator column of the two images added on 2026-11-25. |
| OWN30 | Owner-supplied Cosworth 2.9 24V images (the Granada Scorpio's BOA and the 1995-98 Scorpio's BOB) (2026-11-30) | [research/09-calibrations/roms/MANIFEST.md](roms/MANIFEST.md) | BABY and 1GAA (BOA, EEC-IV, the 1991-94 Granada Scorpio) and EXIT (BOB, EEC-V, the 1995-98 Scorpio, a different car) images given by the owner on 2026-11-30, each file named by its catch code; no download URL. |
| OWN01 | Owner-supplied AU Falcon-family images (2026-12-01) | [research/09-calibrations/roms/MANIFEST.md](roms/MANIFEST.md) | 22CA (VID NGVB5EZ) and 22NA (VID NGVC037, a 216 KB read the repo pads to 256 KB) given by the owner on 2026-12-01, each file named by its catch code; no download URL. |
| HUNT | Scorpio 24v hunt report | [research/09-calibrations/roms/wanted-scorpio-24v.md](roms/wanted-scorpio-24v.md) | Where the two Sierra/Scorpio 2.0 DOHC images (8BAB, 8BAC) were found on 2026-11-25, and what was not found. |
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
| E40 | 4.0 OHV engine notes | [research/05-hardware-io/engine-4.0-ohv.md](../05-hardware-io/engine-4.0-ohv.md) | §1: the 4.0 of the 1993-94 Explorer and Ranger is the Cologne pushrod V6; §2 the values of its definition file emulator/definitions/engines/ford-cologne-4.0-ohv-1993.toml (EDIS E4 step R2). |
| SOF | Strategy on a foreign engine | [emulator/docs/plans/evidence/engine-physics/strategy-on-foreign-engine.md](../../emulator/docs/plans/evidence/engine-physics/strategy-on-foreign-engine.md) | CZAW0/T4J1 as the stand-in for the Mondeo and BOA; sequential injection INFERENCE. |
| EV | EEC-V plan | [emulator/docs/plans/eec-v.md](../../emulator/docs/plans/eec-v.md) | Status and Proofs 1-5 (V1 8065 core; all 39 EEC-V checksums sum to zero; boots to the I/O-expander poll; P3M main loop with the watchdog off); §1.1 targets; §1.3 BOB layout; §3.2 M4 bank orders; §4 reference images (CBR2 is RZAU1 by its VID; MPON's VID edited by a tuner); §10 open questions 8 and 13. |
| EVT | EEC-V targets report | [emulator/docs/plans/evidence/eec-v/eec-v-targets-report.md](../../emulator/docs/plans/evidence/eec-v/eec-v-targets-report.md) | §1.1-1.5 BOB (raw fordscorpio quotes: 'The new engine code is BOB …', external EDIS module, ABAR0/ABAT0, AMOK) and §2 Mondeo (Mk1 EEC-IV before 08/1996). |
| EVC | EEC-V census | [emulator/docs/plans/evidence/eec-v/scan-all.txt](../../emulator/docs/plans/evidence/eec-v/scan-all.txt) | Census walk counts (instructions per bank, ROMBANK counts) from reset and the 40 vectors; per-slot sha256 prefixes in survey.txt beside it; the census crate is in census/. 51 images: the 39 of 2026-11-20 and the 12 EEC-V images added 2026-11-23 (from pcmhacking, and RUTH from eecforum), run with the same tools. |
| PATS | PATS trace | [research/06-diagnostics/pats.md](../06-diagnostics/pats.md) | Static trace of PATS in every EEC-V image of the 2026-11-20 census (2026-11-22), each family checked by a second pass: the three designs, the enable switches (NGIC9 cal byte 1:20C3; CDAN code bytes 1:8597, 1:7B2C, 8:23AC; none in RZASA/RZAU1), the immobilised flags and what they stop, the DTCs and the emulator route per family. Per-image values from pats/tools/patsscan.py. |
| CALR | Calibrations README | [research/09-calibrations/README.md](README.md) | BOA targets 1GAA/1GAB/BABY (91GB-12A650-AA/AB/AC, EMA-100, 91-93, GTAS4 for 1GAA); EXIT, AMOK, CARD/QUIK/COSY, 7GYA, 8GHB. |
| G1 | 1GAA notes | [research/09-calibrations/1GAA/technical-notes.md](1GAA/technical-notes.md) | 1GAA technical notes and sources.md beside it (S5 sailorbob GTAS4; S8 Retro Rides EDIS-6; S9 the fordscorpio thread); one field report (Retro Rides): neither the 1GAA nor the BABY car in it had PATS. |
| G1B | 1GAB notes | [research/09-calibrations/1GAB/technical-notes.md](1GAB/technical-notes.md) | CONFLICT: some repair lists give the OE suffix AA for 1GAB. |
| CMP | BOA comparison | [research/09-calibrations/comparison.md](comparison.md) | 1GAA vs 1GAB vs BABY side by side; BABY hardware-interchangeable with 1GAA per a field report. |
| BOA | The BOA trace | [research/05-hardware-io/boa-definition/GTAS4.md](../05-hardware-io/boa-definition/GTAS4.md) | 1GAA (GTAS4) ported from ANY1 by matching code (93 % of the walked code aligned in order): every ledger entry's 1GAA address and the ANY1 code it aligns with, the calibration switches that differ (an automatic gearbox, PFE EGR, a driver switch the self-test asks for), the KOEO bench and the runs on the BOA engine (runs/ beside it). |
| ANY1 | ANY1's trace, whose code 1GAA's aligns with | [research/05-hardware-io/edis-native/ANY1.md](../05-hardware-io/edis-native/ANY1.md) | ANY1 (58665f2f) traced for its full EDIS-6 profile (sections 8-11), the code the BOA images' strategies are revisions of. |
| BABYT | The BABY trace | [research/05-hardware-io/boa-definition/BABY.md](../05-hardware-io/boa-definition/BABY.md) | BABY (7af4e252) ported from 1GAA (GTAS4) by matching code (98 % of the walked code and 97 % of the calibration bytes in order): its addresses, what it adds, and its runs on the BOA engine (runs/baby/ beside it). |
| EDS | EDIS euro notes | [research/10-sources/edis/msns-findedis-euro.txt](../10-sources/edis/msns-findedis-euro.txt) | 'EDIS6 module up to 1995ish Mondeo V6 automatic'; 'The V6 Mondeo has a 6 post coil'. |
| ATD | ATAFF definition | [research/05-hardware-io/ataff-definition/](../05-hardware-io/ataff-definition) | Static trace of the RUTH image (2026-11-24, nothing run): the engine scout (rom-scout.md: cylinder count bytes 1:3716, 1:4834, 1:482A; firing order 1:2BB0; injectors HSO0-5; the EDIS-style HSO8 pulse; fault-code sites; the gearbox byte 1:36F4), the lookup census of 488 rows and the draft definitions with their traces. |

### Runs and bytes read for this catalogue

| Id | Source | Where | What it gives |
|---|---|---|---|
| SCAN | Catalogue ROM runs (2026-11-20) | this file, section 'How the ROM columns were measured' | Static shape scan for MAF-shaped curves and the checksum-preserving curve-scaling test, run on main 089278d for this catalogue; also the strings search for VID blocks. The raw output is not in the repo. |
| ROM | Image bytes read directly | research/09-calibrations/<strategy folder>/roms/ | VID text at the top of the VID bank, per-bank SHA-256 and copyright years, read from the images for this catalogue. |
| RUN | Runs on the 2026-11-23 EEC-V images | not in the repo (runs of 2026-11-23 for the new group ledgers) | On the 12 EEC-V images added 2026-11-23 and the 12ND image: full sha256 per 64 KB bank and byte-difference counts against every other EEC-V image; scripts/cksum2.py checksum loops and bank orders; the dcl-research window scan (idle run on the 8065 core) per image; eec-run (5M instructions from reset); eec-dis listings and byte-pattern scans for the PATS designs of [PATS]. The raw output is not in the repo; the census blocks are in scan-all.txt and survey.txt [EVC]. |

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
| WTB | Ford Thunderbird (tenth generation) | <https://en.wikipedia.org/wiki/Ford_Thunderbird_(tenth_generation)> | 1994-95 Super Coupe: 'the same supercharged 3.8 L V6 as before, but now with 230 hp (172 kW) at 4,400 rpm', 'The engine received larger fuel injectors'; transmissions: the M5R2 manual '(1989–1995 Super Coupe only)', automatics 'AOD … (or 4R70W for 1994/1995 models)'; 'base V6 Thunderbirds and Super Coupes continued to use the older EEC-IV'. |
| TP3325 | tunerpro forum t=3325 'Ford (EU) Zetec - GSAZ1 - GSBA0 *Def*' (post of 2014-09-18), Dropbox zip allifound.zip | <https://www.dropbox.com/scl/fi/hhl0ms8mx871tea67m7ns/allifound.zip?rlkey=3d4mmri5vyasu042esp3trzu7&dl=1> | The 8BAB and 8BAC images (file names) and a partial TunerPro definition for 8BAC; a Spanish owner of a '92 Sierra DOHC. |
| XA | xanthefin 'EEC-IV Lista' | <https://web.archive.org/web/20260312044215/http://xanthe.cc/?lang=fi&a=09> | Catch code, software, part number, module type, model, engine, year, notes; includes the BOA, Mondeo and Escort Cosworth rows. The page says 'List can contain some errors'. |
| FS1 | FS1 product pages | <https://www.fs1inc.com/> (one page per catch code, e.g. …-1997-ford-mustang-f6zf-12a650-ee-ggl4.html) | Year, model, engine, transmission, emissions, part number, hardware code, module type 'FD-F11/FD-F12 (EEC-V)' per catch code (catalogue search fs1inc.com/catalogsearch/result/?q=<code>). A product exists for every US EEC-V catch code in this catalogue (CDAN4, CDAN6, CCAQA, CQAB1, RZAU1, RZASA), e.g. GLS0 F6PF-12A650-VA, RCX5 F6SF-12A650-AF, JJE1 F6PF-12A650-DFB (1996 Town Car), MRA0 4U7A-12A650-FSA, JHM1 3U7A-12A650-AMB, CBR2 4W7A-12A650-ACC. No product for MPON, which is not a catch code. |
| MCD | Moates CDAN4 page | <https://shop.moates.net/pages/96-97-mustang-3-8l-4-6l-2v-gt-4-6l-4v-cobra-town-car-thunderbird-etc-cdan4-strategy> | '… EDIS coil packs backed by a 36-1 crank trigger wheel, sequential injection for up to 8 injectors, MAF air metering and an electronically controlled 4R70W 4 speed automatic transmission or Tremec 5 speed manual'; coverage of 3.8 V6, 4.6 2V and 4.6 4V. |
| EA | EEC Analyzer free strategies | <https://www.eecanalyzer.net/index.php/free-strategies-calibrations> | Strategy folder grouping of the eecanalyzer files (CCAQA, CDAN4, CDAN6, CQAB1; since 2026-11-25 also CRAJ0, CVAE7, CVAF1, KMAK6, RVAF3, RVAFB, RYAF0, RYAK1 and RYAL0; CRAI8, CRAIC and VHAF7 not imported, see roms/public/skipped.tsv). No vehicle text. |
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
| VIN | Wikibooks: Ford VIN codes | <https://en.wikibooks.org/wiki/Vehicle_Identification_Numbers_(VIN_codes)/Ford/VIN_Codes> | Raw rows for WMI 2ME (Mercury car), model codes M74/M75, engine codes W (4.6 SOHC 2V) and V (4.6 DOHC 4V), plant X (St. Thomas). The VINs in the VID blocks were decoded offline against this table; the decode is INFERENCE. Read again on 2026-11-25 for PYAF2: the 'Engine codes for light trucks' row 'V6, 4.0 L, Multi-port EFI SOHC 12V', VIN code 'E', 'Ford Explorer ('97-'10), Mercury Mountaineer ('98-'10)…', and the model rows U67/U77 'Ford Explorer Sport Trac; 4x2 ('01-'05)' and '…; 4x4 ('01-'05)'. |
| M64 | mercury64/EEC-IV_8061_PocketSim | <https://github.com/mercury64/EEC-IV_8061_PocketSim/tree/c4102a76e1ad5d4974609e1bb76e5c6e3cb02034> | Source of the mercury64 images; RZASA folder with RZASA_210517.xdf (categories 'Mass Air', 'Fuel Injector', '4 BANK Definition File FOR 256K 4BANK FILE'); A9L2 folder with GUFX_220418.xdf; BIGBERTHA folder with AHAC2_211230.xdf. |
| SN | Stangnet thread 'EEC-V' | <https://stangnet.com/mustang-forums/threads/eec-v.778485/?amp=1> | Search summary: 'most of the 94-95 mustangs run on the EEC-IV … only the 3.8s did in 94 and 95'. |
| FSF | fordscorpio forum: BOB wiring, PATS bypass | <https://www.fordscorpio.co.uk/cgi-bin/yabb/YaBB.pl?board=Advice;action=display;num=1311583536> | Raw replies by one owner: #2 'there is NO BYPASS for PATS on an EECV management system … unless it is a really late one it will have a separate PATS Module'; #12 'Common BOA's are BABY, 1GAA and 1GAB / My BOB ECU is EXIT, (1996 year with separate PATS Module), and a 1998 I have as a spare (still with separate PATS Module), is TACK'. Read again 2026-11-25: #8 (the opening poster) 'I have 2 ecu's here with the codes EVER & EXAM'; #9 'Never heard of a EVER on a scorpio'; #10 (the opening poster, no source given) '95GB-12A650-HG = FILM', '95GB-12A650-HE = EACH', '95GB-12A650-HF = EVER'; #19 'your EXAM is deffo a BOB ECU, but the EVER is still in doubt'. |
| ET20345 | eectuning t=20345: 'Problem reading bin from ECU' | <https://eectuning.org/forums/viewtopic.php?t=20345> (and &start=30) | Raw page (2026-11-25). Dave2302 (2012-12): J3 reads of two EXIT and three RUTH modules, attached but hidden from guests ('You do not have the required permissions to view the files attached'); 'MLF427 on the RUTHs / MLE221 on the EXITs'. decipha, 2012-12-24: 'i see in the binarys / EXIT1 is ABAR0 / EXIT2 is ABAT0 / RUTH is ATAFF'. sailorbob: 'The EXIT no 2 ecu has been reflashed with the FILM calibration which uses the ABAT0 strategy'; 'The EXIT ecu is a 2 bank ecu (112k)'; 'The Ford filename and module part number are in there'; 'The first 0x2000 of each bank is null data'; the read recipe 'chip' 000000-03FFFF, 'buffer' 012000-02FFFF, then 'subtract the 0x2000 of junk at 0xE000'. Dave2302, 2012-12-24: 'I've not come across FILM as a calibration for the 24V Cosworth, did you mean FIRM ??'; sailorbob: 'I meant FILM, the FIRM calibration is from a 1.3l Fiesta.' Page 2: on 2026-11-19 a member asked for 'the RUTH version from the V6 Mondeo'; member jsa replied the same day 'I have URAL but not RUTH.' (nothing attached to that post); on 2026-11-20 sailorbob replied 'RUTH attached' (login-gated). |
| ET20343 | eectuning t=20343 and t=20334 (Dave2302, 2012) | <https://eectuning.org/forums/viewtopic.php?t=20343> <https://eectuning.org/forums/viewtopic.php?t=20334> | Raw pages (2026-11-25). t=20343: 'one is a 1995 "EXIT" ABARO strategy and the other is a 1997 "RUTH" ATAFF strategy. Both ECU's are external PATS module … except the RUTH runs internal coil drivers, (no EDIS module)'. t=20334: 'Sadly the V6 Cosworth's own "EXIT" ECU is Auto Trans only'; '2.5 litre V6 Duratec Manual Mondeo "RUTH" ECU's'; 'The strategies are EXIT = ABARO and RUTH = ATAFF'. |
| FSOBD | fordscorpio forum: 'Clicking noise behind dash on 1995 Cosworth' (2015) | <https://www.fordscorpio.co.uk/cgi-bin/yabb/YaBB.pl?board=Problems;action=display;num=1428749017> | Raw page (2026-11-25), reply #6, an ELM327 module read of a 'Ford Granada/Scorpio 2.9 V6 24V 2.9L 1995.25 MY': 'PCM - Powertrain Control Module … Part number: 95GBHC / Strategy : ABAR0G6 / Copyright Ford Motor Co. 1994'. No catch code is given. |
| FSCO-24V | fordscorpio.co.uk: 24V looms (A40 transmission unit, B120 range sensor, PCM pins 1, 53, 54 or 72, 80 with PATS; TOT 37, TSS 84, TR 64, VSS 58; fetched 2026-11-30) | <https://fordscorpio.co.uk/24vlooms.htm> | The 24V Scorpio loom pages: the automatic transmission unit and its range sensor, the shift solenoids 1-4, a modulated lock-up and EPC solenoid, and the PCM pins of the oil temperature (37), turbine speed (84), range (64) and road speed (58) sensors; used for ABAR0 (EXIT) by research/05-hardware-io/abar0-definition/r-transmission.md. |
| FSCC | fordscorpio forum: PATS module and catch codes (2013) | <https://www.fordscorpio.co.uk/cgi-bin/yabb/YaBB.pl?board=Advice;action=display;num=1359587243> | Raw page (2026-11-25), reply #13 by the forum administrator, answering a member who asks for the catch codes "EXIT" "EXAM" "FILM": 'Looking here: http://www.atpelectronics.co.uk/c/ford-scorpio-petrol-ecu … So possibly checking against that web page you'll be able to tell from the last 2 letters of the part no. HC = EXIT, HD = EXAM etc'. The linked page is ATP (read through Wayback), so HC/HD has one source, ATP, not two. |
| ET23142 | eectuning t=23142: '22CA bin - anyone analyzing this one ??' (2021-2025) | <https://eectuning.org/forums/viewtopic.php?t=23142> | Read 2026-12-01 (16 posts, one page). crakrz: 22CA (NGVB5) 'common in Australia for 2001-2002 XR8 5.0 Falcons', '22CA was the manual XR8 bin and 22NA the auto'; he runs 22NA (NGVC0) on his 5.6 TE50 'with changes copied from 22KB'. sailorbob: the ROM checksum routine at 0x0434A treats bank 1 as 32k (CRAJ0 the same). tvrfan: 22CA's strategy text NGVB5EZ.HEX at 9:FF06; bank 1 past 0x1DFFF holds repeating 0xE0, 0xE1 ... values. OzFalcon: crakrz's 22NA file is 216K, banks 0-1-9-8. jsa: SAD DIR/CMT files for 22CA attached. |
| ATP | ATP Electronics: Ford Scorpio petrol ECU list (Wayback) | <https://web.archive.org/web/20210417060306/https://www.atpelectronics.co.uk/c/ford-scorpio-petrol-ecu> | Raw capture read 2026-11-25 (HTML sha256 d84afebe27d7922a993f3060a7e60f61be2568012df8de89c9c7d82902c73513; earlier captures 20160930081429 and 20161101030908 not read). A remanufacturer's parts list; columns Vehicle / Year / System / OE Ref No. / VM Ref No. (part and catch code) / ATP part. BOB rows: 'Scorpio Cosworth Automatic V6 24v 2.9 litre / 94-95 / Ford EEC V MLE-221 / 95GB-12A650-HC EXIT'; 'Scorpio Cosworth Automatic V6 24v / 95-95 / Ford EEC V MLE-221 / 95GB-12A650-HD EXAM'; 'Scorpio Cosworth Automatic V6 24v / 95-95 / Ford EEC V MLE 221/221A' for '95GB-12A650-HE EACH', '95GB-12A650-HF EVER' and '95GB-12A650-HG FILM'; 'Scorpio Cosworth Automatic V6 24v 2.9 litre / 98-99 / Ford EEC V MLE-221/221A / 98GB-12A650-EA TACK'. BOA rows (EEC IV EMA-100, 91-93): 91GB-12A650-AA 1GAA; 91GB-12A650-AC BABY; and one row whose OE Ref reads '91GB-12A650-AA 1GAB' while its VM Ref reads '91GB-12A650-AB 1GAB' (the list has errors). Same URL path and XEF part numbers as the ATC Drivetrain list in 1GAA/1GAB sources S1 (INFERENCE: the same list). |
| FOC-M | obdtester FoCOM: Mondeo control units | <http://www.obdtester.com/focom-eculist/ford/mondeo> | Raw rows '2.5 Duratec-VE (EEC-V) 1996-1997', '2.5 Duratec-VE EEC-V MLF-427 1997', '… MLF-4G7 1998', '1.6 Zetec-E EFI … EEC-V … 1995-1998', '2.0 Zetec EEC-V 1995-1997'. |
| FOC-S | obdtester FoCOM: Scorpio control units | <http://www.obdtester.com/focom-eculist/ford/scorpio> | Raw rows '2.9 V6 24V (EEC-V,MLE-221A) 1995-1996' and '2.9 V6 24V (EEC-V) 1998'. |
| TP | TunerPro bin definitions | <https://tunerpro.net/downloadBinDefs.htm> | Search summary: the CDAN4 XDF is for 'full' binaries, 'only 256k 0189 EEC-V files'. |
| IATN | IATN tech help 59/4659 | <https://www.iatn.net/techhelp/59/4659/item> | Search summary only: a 1988 Turbo Coupe with a vane air meter. |
| FMW | fordmods catch codes thread, Wayback snapshots | <http://web.archive.org/web/20260618105226/https://www.fordmods.com/ecu-fuel-system-eec-f21/ecu-catch-codes-t30186.html> <http://web.archive.org/web/20100624132649/http://www.fordmods.com:80/ecu-fuel-system-eec-f21/ecu-catch-codes-t30186-160.html> <http://web.archive.org/web/20190213202204/http://www.fordmods.com:80/ecu-fuel-system-eec-f21/ecu-catch-codes-t30186-260.html> <http://web.archive.org/web/20111111105016/http://www.fordmods.com/ecu-fuel-system-eec-f21/ecu-catch-codes-t30186-400.html> | Archived pages of the thread (the live site returned a database error on 2026-11-23). Page 1: '12BE - AU2 6CYL AUTO (future)', '12XB - AU Series 2 xr6 vct auto. (adaptive shift)', 'A3AB - BA XR6 auto - 3R23-12A650-AAB'. Page -160: 'Smartshield was introduced as a running change during Series 1, approx May 99. So there are Smartlock ECU's and Smartshield ones for the AU1. The WANA listed, for example, is a Smartshield ECU'. Page -260: 'AU ECU's starting with W are Series 1. 12xx ECU's are Series 2 and 22xx are Series 3', 'WADE - AUI 4.0L auto 09/98 fairmont sedan - WR2A-12A650-DE', 'WANA - AU Auto - WR2A-12A650-NA'. Page -400: 'au1 futura 4.0 auto petrol= wade' (advice on a replacement ECU). |
| HT | Haltech: Ford 4.0L 6 cylinder, EB-II to AU | <https://support.haltech.com/portal/en/kb/articles/ford-4-0l-6-cylinder-eb-ii-to-au> | 'With the AU model Ford went back to the 36-1 crank trigger and waste spark ignition'; 'Igniters are built into the OEM ECU'. It does not say whether the AU meters air by MAP or MAF. |
| GA-LPG | GoAuto: Falcons gear up for gas (17 Jul 2000) | <https://goauto.com.au/news/ford/falcons-gear-up-for-gas/2000-07-17/21595.html> | 'The LPG-powered newcomers will be offered in Forte and Futura sedan and wagon configuration, and also in Falcon S sedan guise'; 'the LPG Falcons - available only with an automatic transmission'. No catch code, no ute. |
| FPD | fordpartsdeal: YU7Z-12A650-CMA | <https://www.fordpartsdeal.com/oem/ford~module-engine-control-eec-v~yu7z-12a650-cma> | Fitment '2000-2003 Ford Mustang', 'GT, GT Bullitt', '8 Cyl 4.6 L GAS' for the service part of the DNL0 module (FS1 gives YU7Z-12A650-CMA as the other part number of YU7A-12A650-CMA). |
| OBDT | obdtester: Ford PCM YU7A-12A650-BHA | <http://www.obdtester.com/ford-ecu-update/f_series/5.4l/2000/YU7A-12A650-BHA> | 'Control unit catchword HIA0 Vehicle Ford F-series Model year 2000 Engine 5.4L Hardware type MLC-496'. |
| WMP | Ford workshop manual, Puma 1998: identification codes | <https://workshop-manuals.com/ford/puma_1998_06.1997-12.2001/mechanical_repairs/1_general_information/100_service_information/100-01_identification_codes/description_and_operation/identification_codes/> | Ford of Europe VIN positions: '7 G Product Source Company', 'G Ford of Germany Own assembly', 'B Halewood/Genk/Sao Bernado', 'B Mondeo/Cougar', 'T 1996 V 1997 W 1998', and the month table (December is T in the 1996 column). |
| EBM | Used-part listings of 97BB-12A650 engine computers | <https://rrr.lt/en/used-part/mar4723-97bb12a650aab-ford-mondeo-mk-ii-engine-control-unit-module> <https://www.ebay.de/itm/126050362213> | Search summary only (both refuse a direct fetch): 97BB-12A650-AAB and -ABB as Ford Mondeo Mk II engine control units; 97BB12A650JC as a Mondeo 1.8 diesel. |
| EFI1 | EFIDynoTuning forum t=1295: 'Looking for an Explorer Sport 2001 4.0 bin file' | <http://forum.efidynotuning.com/viewtopic.php?t=1295> (attachment <http://forum.efidynotuning.com/download/file.php?id=7792)> | Raw page (2026-11-25). Post of 2026 Mar 15: 'Here is the bin file from my ... 2002 Sport Trac 4.0 SOHC Auto. It has a hardware code of MP2-111. 2L2A-12A550-AC. It was read with a Scanmatik with Oleg's PCMflash software.' Attachment '2002 4.0 sport trac 2L2AAC_PYAF246-20231126-183736 11-26-23.bin' (224 KiB), served without a login. In the same thread decipha posts 'Stk_VMH3_convert.bin' (256 KiB, id=7765): 'Attached stock VMH3 file converted to PYCL4. VMH3 is a manual trans cal not an automatic trans cal.' (not imported). |
| EFI2 | EFIDynoTuning forum t=952: 'Looking for PYCL4 bin and xdf files' | <http://forum.efidynotuning.com/viewtopic.php?t=952> | Raw page (2026-11-25): the same poster's 2023 thread about the same truck. Attachment '2L2AAC_PYAF246-20231126-183736 11-26-23.bin' (224 KiB, id=5305; not downloaded, so whether it equals id=7792 is UNKNOWN). decipha: 'You have to be a premium member to request files to be created.' |
| EFI3 | EFIDynoTuning forum t=440: 'Looking for PYCL4 or PYCL7 Strategy' | <http://forum.efidynotuning.com/viewtopic.php?t=440> | Raw page (2026-11-25): a Ranger owner with 'a stock read of PYCL4 and PYCL7' asks for an XDF; decipha: 'you have to become a premium member to get one made / released'. No free PYCL definition. |
| OBDT-ST | obdtester: Explorer Sport Trac 4.0L V6 SOHC control units | <http://www.obdtester.com/ford-ecu-update/explorer_sport_trac/4.0l_v6_sohc/> | Per-year lists (2000-2004) of part number, catchword, model, model year, engine and hardware type. The 2002 list has the row '2L2A-12A650-AC', catchword 'SDQ2', 'Ford Explorer sport trac', '2002', '4.0L V6_SOHC', 'MP2-111'. |
| WM97 | Ford workshop manual, Mondeo 1997 (08.1996-09.2000) | <https://workshop-manuals.com/ford/mondeo_1997_08.1996-09.2000/mechanical_repairs/> (303-01B engine 2.5L specifications and description, 303-04B, 303-07B, 303-14, 308-03 manual transaxle, 307-01, 100-01 identification codes) | 2.5L engine code SEA from 97 MY: bore 82.4, stroke 79.5, 2543 cm3 (2499 from 99.75 MY), CR 9.7, firing order 1-4-2-5-3-6, 125 kW at 6250, 220 Nm at 4250, speed limit 6925, idle 725; sequential injection, waste-spark coil pairs, MAF, one HO2S per bank, electric IMRC; MTX-75 gear sets A and B1, final drive 3.82 for the 2.5 V6; VIN position 10 A = 5-door; 'All variants utilise a 104 pin PCM (EEC V)'. |
| C421 | Ford EVTM, 1998 Ford Contour 2.5 V6 (VIN L), the Mondeo Mk2 2.5 V6's US twin: PCM connector C421 | <https://charm.li/Ford/1998/Contour%20V6-153%202.5L%20DOHC%20VIN%20L%20SFI/Repair%20and%20Diagnosis/> (C421 connector view, engine-control diagrams 303-14B-00 manual transaxle, cooling 303-03B-00-1, ignition 303-07B-00-1, breakout-box test-pin tables; copies in research/05-hardware-io/boards/eec-v/c421-contour-1998/) | C421 pin map of the Duratec 25 V6 EEC-V PCM: injectors 70, 96, 20, 95, 93, 94; coils 26, 52, 78; CKP 21/22; CMP 85/76; SCP 15/16; the face as four rows of 26 split 13 and 13. RUTH's map: research/05-hardware-io/ataff-definition/connector-c421.md. |
| WM97C | Ford workshop manual, Mondeo 1997 (08.1996-09.2000): the pages naming PCM C421 pins | <https://workshop-manuals.com/ford/mondeo_1997_08.1996-09.2000/mechanical_repairs/> (418-00 communications network pinpoint test G; 412-00 climate control; 419-01B anti-theft passive) | Petrol PCM C421: 15 SCP- (5-PC28), 16 SCP+ (4-PC28), 41 A/C dual pressure switch (14S-PC72), 69 A/C WOT relay (91S-FA11); SCP PATS (a separate module) on petrol cars built before 05/98, integrated PATS after. |
| A24 | auto24parts: 97BB-12A650-MF listing | <https://auto24parts.com/en_GB/p/ECU-ENGINE-CONTROLLER-FORD-MONDEO-2.5-V6-97BB-12A650-MF%2C-97BB12A650MF%2C-RARE-/43966> | Used-part listing 'ECU ENGINE CONTROLLER FORD MONDEO 2.5 V6 97BB-12A650-MF, 97BB12A650MF, RARE', 'Part Number RARE', 'Engine: 2.5 V6', 'Year 1997-2001', Visteon. No label photo. |
| WECU | WorldECU: 97BB-12A650-JC listing | <http://www.worldecu.com/en/Ecu-engine-controller-ford-mondeo-18-td-97bb-12a650-jc-97bb12a650jc-dune> | The same listing template as [A24] for the Mondeo 1.8 TD module: '97BB-12A650-JC, 97BB12A650JC, DUNE', so the last word of those titles reads as the catch code (INFERENCE from the template; neither listing names a catch-code field). |
