# Public EEC-IV / EEC-V ROM images (collected 2026-11-18)

Reference and test inputs for the 8061/8065 emulator. **These are not BOA Cosworth (1GAA/1GAB/BABY) images. None of those were found publicly.**

**Copyright / use:**
- ROM contents are Ford Motor Company copyright.
- The source repos/sites publish them freely, but none carries a licence file or explicit terms.
- Keep this corpus private, for research and emulator testing. Do not re-host.
- Stock vs tuned is **not stated** by any source except kvitek's A9L. Treat every image as "as published".

## Layout

**Images live beside their ledgers (since 2026-11-23).** Every EEC-IV and EEC-V image that a strategy
ledger or EEC-V group file lists sits in that strategy's folder, as
`research/09-calibrations/<strategy folder>/roms/<file>`, and the member names it relative to the
folder (`roms/<file>`). `catalog.tsv` column 2 gives each image's path relative to
`research/09-calibrations/`, in the same row order as before. [`../MOVED.tsv`](../MOVED.tsv) maps
every earlier path (the `eec-iv/<source>/…` and `eec-v/<source>/…` paths of the table and the
notes below, under this folder) to its place now, with its sha256. Only `unknown-layout/` is still
here. The table describes the collection as it was imported.

| Path (until 2026-11-23) | Contents |
|---|---|
| `eec-iv/<source>/…` | **113 unique EEC-IV (8061, single-bank) images** (~100 distinct catch-code names). 56 KB (file offset 0 = 0x2000) unless noted. 32 KB = 0x2000–0x9FFF. 8 KB = early strategy. |
| `eec-v/<source>/…` | 51 EEC-V (8065 multi-bank) images until 2026-11-23 (52 since 2026-11-25, below): 114,688 B (2×56 KB banks) and 262,144 B. Not checked by `validate_bin.py`; the emulator maps all 39 by content and their code checksum sums to 0 (2026-11-20, `emulator/docs/plans/eec-v.md` Proof 2). The 11 `pcmhacking/` images added 2026-11-23 map and sum to 0 too (FACT, `tests/eec_v.rs`). |
| `unknown-layout/` | 3× 90,112 B (HWAD 6DBD/6DNB, NVMG8 6DFD): FF fill, `FF FA` first at 0x8000. Unclassified. Plus 1 EEC-V image the emulator cannot map (2026-11-23, see below): `pcmhacking/12ND … (NGIC9N6).bin`. |
| `catalog.tsv` | One row per file: family, path, size, **sha256**, validation result, flags, **exact source URL** (owner-supplied files say where they came from and that the URL was not recorded) |
| `skipped.tsv` | Files deliberately not imported, with the reason (layout duplicates, modified working copies, corrupt) |
| `../test-programs/sfr-0x100/` | **Synthetic 8061/8065 CPU test programs** (SFR + 0x100 offset, "all address modes", Rev 2 2021) with SAD listings, directive files and **logged results from real ECUs (P3M, VILE)**. Best first emulator conformance tests. `*_mercury64-variant.bin` are differing copies from the PocketSim repo. |

### Sources

| Folder | Origin | Notes |
|---|---|---|
| `eecanalyzer/<STRATEGY>/` | https://www.eecanalyzer.net/index.php/free-strategies-calibrations ("Free Strategies and Calibrations"). Per-file token URLs in `catalog.tsv`. | Largest set, grouped by strategy: GUFB/GUF1/GUFA (Mustang 5.0), CBAZA/CBAZ0, LA3, PE, LHBL, GSALI/GSALC, AHACA/B, ANY1, LUX0, **GHAJ0/ANTI (Escort RS Cosworth)**, … |
| `dantob/` | https://github.com/dantob/aus-eec @1027e80 | Australian Falcon EEC-IV (0DDB, 7DAC, 7DBC, 0DBF, 1DCD, 1DKD, 3DAC, 3DBC) + A9L. Only the 56k layout imported (64k/256k are the same code). **7DAC.56k.bin was rebuilt** from the repo's 256k file because the 56k file was truncated by 1 byte. |
| `mercury64/` | https://github.com/mercury64/EEC-IV_8061_PocketSim @c4102a7 | Bins bundled with a **Java 8061 simulator** (worth reading alongside our emulator notes). Patched/working copies were skipped. |
| `openeec-*/` | https://github.com/OpenEEC-Project (EEC-IV_A9L, LA3, X1L, M0M2, SD8A, AA repos) | A9L (32K), LA3 (1988 T-bird 2.3T), X1L (1991 Ranger 3.0), M0M2 (1990 Ranger), 8SD (1988 Ranger 2.3 SD), **aa.bin (1985 Granada 2.8 V6, 8 KB, starts with `E7` ljmp)** |
| `pcmhacking/` | Owner-supplied (2026-11-23), from the pcmhacking.net forum. **Download URLs not recorded**; `catalog.tsv` says so. | 12 × 256 KB EEC-V. VID strategies NGIC9, NGICA, N9XL1, N9XJ6, CVAF1, MPAL6 (FACT). NGIC9/NGICA/N9XL1/N9XJ6 are AU Falcon (INFERENCE: file names and the dantob NGIC9 match). File names are the poster's. |
| EFIDynoTuning forum (2026-11-25) | http://forum.efidynotuning.com/download/file.php?id=7792, an attachment of http://forum.efidynotuning.com/viewtopic.php?t=1295, downloaded without a login. Exact URL in `catalog.tsv`. | `../../PYAF2/roms/2L2AAC_PYAF246.256k.bin`: EEC-V, VID PYAF246, a read of a 2002 Explorer Sport Trac 4.0 SOHC; padded to 256 KB and its VIN serial overwritten (below). |
| `eecforum/` | Owner-supplied (2026-11-23), from eecforum. **Download URL not recorded**. | RUTH.bin, EEC-V (VID ATAFFE2); supplied as 216 KB, padded to 256 KB (below). |
| `kvitek/` | http://www.kvitek.com/ford/a9l_dump.zip | "Classic A9L ROM image (Mustang 89-93, E9ZF-12A650-AA)". **Fails checksum (sum 8D90).** It differs from the three agreeing A9L copies by 2 bytes at file offset 0x72C3. Prefer `dantob/0A9L/A9L.BIN` = `eecanalyzer/GUFB/A9L.BIN` (sha256 `befde83d…`, checksum OK). |

## 2026-11-23 additions (owner-supplied)

13 images: 12 from pcmhacking.net, 1 (RUTH) from eecforum. No sha256 matches an existing row or another new file. Strategy names are the VID text at bank 9 FF06 (FACT, bytes). Calibration and catch codes taken only from file names are INFERENCE.

| Image | VID | Strategy group (by identical bank 0 and bank 8 bytes) |
|---|---|---|
| `eec-v/pcmhacking/12BE AU3 (NGIC9B3).bin` | NGIC9B3 | eecv-NGIC9. Near-duplicate of `eec-v/dantob/NGIC9/12BE_NGIC9B3.256k.bin`: 12 bytes differ, all in the bank-9 VID block. |
| `eec-v/pcmhacking/12NC … (NGIC9Z4).bin` | NGIC9Z4 | eecv-NGIC9. Near-duplicate of `eec-v/dantob/NGIC9/12ZE_NGIC9Z4.256k.bin`: 18 bytes differ, all in the bank-9 VID block. The VID hardware-id reads 1R23ZE, so the 12NC module was reflashed to 12ZE (INFERENCE). |
| `eec-v/pcmhacking/12XC … (NGIC9X8).bin` | NGIC9X8 | eecv-NGIC9 |
| `eec-v/pcmhacking/12KD(updated to 22UA) … (NGICA2X).bin` | NGICA2X | eecv-NGICA (hardware-id 2R23UA) |
| `eec-v/pcmhacking/WANA AU1 (N9XL1N6).bin` | N9XL1N6 | eecv-N9XL1 (new group; hardware-id WR2ANA) |
| `eec-v/pcmhacking/WADC (updated to WADE)(N9XJ6D7).bin` | N9XJ6D7 | eecv-N9XJ6 (new group; hardware-id WR2ADE) |
| `eec-v/pcmhacking/DNL0_256k.bin`, `Drosos_Stock.bin`, `Stock_Read_Cesar.bin` | CVAF1B7, CVAF1AX, CVAF1B6 | eecv-CVAF1 (new group; same bank 0 and bank 8) |
| `eec-v/pcmhacking/JCOL_170919c2_NW.bin` | CVAF1XX | eecv-JCOL (new group of one: its code banks differ from CVAF1's). CVAF1 code with tuner edits (INFERENCE: VID name plus a small diff). Banks 0 and 8 differ from the other three CVAF1 images by 193 and 168 bytes, bank 9 by 84 to 98. Tuner text in the VID block (FACT). Code checksum still sums to 0. |
| `eec-v/pcmhacking/Roger_Stock.bin` | MPAL6D2 | eecv-MPAL6 (new group) |
| `unknown-layout/pcmhacking/12ND … (NGIC9N6).bin` | NGIC9N6 | In no group: banks 0 and 8 are all FF (calibration and VID only, no code), so the census cannot place it, and the emulator cannot map it. NGIC9 by VID name and by its bank-1 tables (INFERENCE); a note under eecv-NGIC9 gives the evidence, including a code checksum that no corpus code balances. |
| `eec-v/eecforum/RUTH/RUTH.bin` | ATAFFE2 | eecv-ATAFF (new group). Supplied as 221,184 B (sha256 e247ad26…5b3b): banks 0, 1, 8, 9 stored as 56, 48, 56 and 56 KB slots (bank 1 only 0x2000-0xDFFF). The repo copy is padded with FF to the 4 × 64 KB layout of the other 256 KB images (each bank at 0x2000 of its block; bank 1 0xE000-0xFFFF is FF). It maps [0, 1, 8, 9] and its code checksum sums to 0 (FACT, run). That the missing bank-1 top 8 KB was blank on the module is INFERENCE. |

Since 2026-11-23 the group ledgers (`../../<NAME>/group.toml`) list all 12 new EEC-V images, so `tools/strategy-catalog/gen.py` lists no ungrouped EEC-V row. Their census blocks are in `emulator/docs/plans/evidence/eec-v/scan-all.txt` and `survey.txt`.

## 2026-11-25 addition (4.0 SOHC hunt)

1 image, from a hunt for a public dump of a 4.0 SOHC (Cologne V6) strategy. No sha256 or 64 KB bank matches an existing image.

| Image | VID | Strategy group |
|---|---|---|
| `PYAF2/roms/2L2AAC_PYAF246.256k.bin` | PYAF246 (hardware-id field 2L2AAC) | eecv-PYAF2 (new group of one). The poster: '2002 Sport Trac 4.0 SOHC Auto', hardware MP2-111, read with PCMflash. Downloaded as 229,376 B (sha256 f6963772…f8f4): banks 1, 8, 0, 9 in four 56 KB slots (0x2000-0xFFFF each). The repo copy puts each bank at 0x2000 of a 64 KB block (FF below) in the bank order [0, 1, 8, 9] of the other 256 KB images, as RUTH was padded (the repo's Python tools, e.g. `patsscan.py`, assume that order). The VID block held a full VIN at 9:FF80; positions 12-17 (9:FF8B-FF90) are overwritten with `*` (0x2A) in the repo copy, outside every checksum range. The code checksum sums to 0 under the detected map before and after ([1, 8, 0, 9] in the download, [0, 1, 8, 9] in the repo copy) (FACT, a Python copy of the loader's loop search; no emulator run yet). |

Not imported, and why:
- A file of the same name posted in 2023 (t=952, attachment id=5305): not downloaded; whether it is identical is UNKNOWN.
- `Stk_VMH3_convert.bin` (t=1295, id=7765): a 2001 Explorer Sport VMH3 calibration converted to PYCL4 by a tuner, not a stock image.
- `XLE8.BIN` (eecanalyzer token link): 8065 data of an unidentified vehicle, not tied to a 4.0 SOHC strategy.
- pcmhacking.net t=8344 (a `PYBD24K_3L2ANB_NHS1.bin` and a 1998 Explorer 4.0L image, per search summaries only): the site refuses automated fetches (HTTP 403), so nothing was checked.

## Validation

Every EEC-IV file was checked with `../validate_bin.py`:
- **Reset stub:** `FF FA` at 0x2000.
- **Vectors:** interrupt vectors 0x2010–0x201F point into the ROM.
- **Checksum:** search for an A9L-style `(0x2000, end)` table whose 16-bit word sum is zero.

| Result | Count |
|---|---|
| Stub + vectors OK | 108 |
| …of which a zero-sum checksum table was found | 80 |
| Stub or vectors fail (early/32K strategies: LA3 family, aa.bin) | 5 |

The 5 failures are **not truncated dumps** (checked 2026-11-18):
- In every LA3-family image and in the 1985 `aa.bin`, vector 0x2010 = `D004`, outside a 32K ROM.
- The 56K `LA3_SD.bin` is all `FF` above 0xA000, so nothing is missing.
- The validator's vector rule is just too strict for early strategies: `D004` is an unused-vector convention.
- `aa.bin` also has no `FF FA` stub (it starts with `E7` ljmp).

- "cksum-not-found" ≠ bad. The strategy may use a multi-range table, a non-0x2000 start, or a different scheme. Check by disassembly before assuming corruption.
- Images where the checksum **passes** are strong evidence of an unmodified (or properly re-checksummed) image.

## Recommended starting set for the emulator

| Order | Image | Why |
|---|---|---|
| 1 | `test-programs/sfr-0x100/0x100_v001.bin`, `0x100_v002.bin` | Purpose-built addressing-mode tests with real-hardware result logs (8061 and 8065 selectable at 0x2204) |
| 2 | `eec-iv/openeec-A9L/A9L.bin` (32K) / `eec-iv/dantob/0A9L/A9L.BIN` (56K) | Best-documented strategy. Full commented disassembly `OpenEEC-Project/EEC-IV_A9L/A9L_lst.txt`. Checksum OK. |
| 3 | `eec-iv/eecanalyzer/GHAJ0/ANTI.bin` | European Cosworth (Escort RS Cosworth) EEC-IV. Checksum OK (table @0x4322, 2000–DFFE). Closest public relative of the BOA Cosworth software family. **Not** a BOA substitute (see `../MANIFEST.md` "Do not substitute"). |
| 4 | `eec-iv/openeec-AA/aa.bin` | 1985 Granada 2.8 V6, the 8 KB 8361-era strategy. Small. Same vehicle lineage as the EMA-100. |
| 5 | `eec-iv/openeec-SD8A/8SD.bin`, `eec-iv/openeec-X1L/X1L.bin` | Checksum OK. Different table locations. Good tests of generic code paths. |
