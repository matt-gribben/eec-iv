# Public EEC-IV / EEC-V ROM images (collected 2026-11-18)

Reference and test inputs for the 8061/8065 emulator. **These are not BOA Cosworth (1GAA/1GAB/BABY) images. None of those were found publicly.**

**Copyright / use:**
- ROM contents are Ford Motor Company copyright.
- The source repos/sites publish them freely, but none carries a licence file or explicit terms.
- Keep this corpus private, for research and emulator testing. Do not re-host.
- Stock vs tuned is **not stated** by any source except kvitek's A9L. Treat every image as "as published".

## Layout

| Path | Contents |
|---|---|
| `eec-iv/<source>/…` | **113 unique EEC-IV (8061, single-bank) images** (~100 distinct catch-code names). 56 KB (file offset 0 = 0x2000) unless noted. 32 KB = 0x2000–0x9FFF. 8 KB = early strategy. |
| `eec-v/<source>/…` | 39 EEC-V (8065 multi-bank) images: 114,688 B (2×56 KB banks) and 262,144 B. Not checked by `validate_bin.py`; the emulator maps all 39 by content and their code checksum sums to 0 (2026-11-20, `emulator/docs/plans/eec-v.md` Proof 2). |
| `unknown-layout/` | 3× 90,112 B (HWAD 6DBD/6DNB, NVMG8 6DFD): FF fill, `FF FA` first at 0x8000. Unclassified. |
| `catalog.tsv` | One row per file: family, path, size, **sha256**, validation result, flags, **exact source URL** |
| `skipped.tsv` | Files deliberately not imported, with the reason (layout duplicates, modified working copies, corrupt) |
| `../test-programs/sfr-0x100/` | **Synthetic 8061/8065 CPU test programs** (SFR + 0x100 offset, "all address modes", Rev 2 2021) with SAD listings, directive files and **logged results from real ECUs (P3M, VILE)**. Best first emulator conformance tests. `*_mercury64-variant.bin` are differing copies from the PocketSim repo. |

### Sources

| Folder | Origin | Notes |
|---|---|---|
| `eecanalyzer/<STRATEGY>/` | https://www.eecanalyzer.net/index.php/free-strategies-calibrations ("Free Strategies and Calibrations"). Per-file token URLs in `catalog.tsv`. | Largest set, grouped by strategy: GUFB/GUF1/GUFA (Mustang 5.0), CBAZA/CBAZ0, LA3, PE, LHBL, GSALI/GSALC, AHACA/B, ANY1, LUX0, **GHAJ0/ANTI (Escort RS Cosworth)**, … |
| `dantob/` | https://github.com/dantob/aus-eec @1027e80 | Australian Falcon EEC-IV (0DDB, 7DAC, 7DBC, 0DBF, 1DCD, 1DKD, 3DAC, 3DBC) + A9L. Only the 56k layout imported (64k/256k are the same code). **7DAC.56k.bin was rebuilt** from the repo's 256k file because the 56k file was truncated by 1 byte. |
| `mercury64/` | https://github.com/mercury64/EEC-IV_8061_PocketSim @c4102a7 | Bins bundled with a **Java 8061 simulator** (worth reading alongside our emulator notes). Patched/working copies were skipped. |
| `openeec-*/` | https://github.com/OpenEEC-Project (EEC-IV_A9L, LA3, X1L, M0M2, SD8A, AA repos) | A9L (32K), LA3 (1988 T-bird 2.3T), X1L (1991 Ranger 3.0), M0M2 (1990 Ranger), 8SD (1988 Ranger 2.3 SD), **aa.bin (1985 Granada 2.8 V6, 8 KB, starts with `E7` ljmp)** |
| `kvitek/` | http://www.kvitek.com/ford/a9l_dump.zip | "Classic A9L ROM image (Mustang 89-93, E9ZF-12A650-AA)". **Fails checksum (sum 8D90).** It differs from the three agreeing A9L copies by 2 bytes at file offset 0x72C3. Prefer `dantob/0A9L/A9L.BIN` = `eecanalyzer/GUFB/A9L.BIN` (sha256 `befde83d…`, checksum OK). |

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
