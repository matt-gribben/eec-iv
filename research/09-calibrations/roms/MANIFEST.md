# ROM Manifest

Table of dumps stored under this directory. Compute `sha256` when adding a file (`shasum -a 256 <file>`); record provenance in `source`.

**Last updated:** 2026-08-03 (priority dump hunt pass)  
**Status:** No binary dumps obtained for priority calibrations (1GAA/1GAB/BABY). Public direct-download URLs still **not found**. Public reference images are stored; see the 2026-11-18 update below.

**2026-11-18 update — public reference images added:**
- 113 unique EEC-IV and 39 EEC-V images, plus synthetic CPU test programs, now live under [`public/`](./public/) and [`test-programs/`](./test-programs/).
- Each has sha256, exact source URL and validation result in `public/catalog.tsv`.
- None is 1GAA/1GAB/BABY. Fresh searches (GitHub code search GTAS4/GTAS6/EMA-100, EEC Analyzer strategy list) found no BOA images.
- Recommended emulator starting set: [`public/README.md`](./public/README.md).
- Validator: [`validate_bin.py`](./validate_bin.py).
- The BOA dump still requires a physical J3 read; see `../../11-j3-interface/`.

**2026-11-23 update — owner-supplied images catalogued:**
- 13 images from two new sources, both supplied by the owner. Download URLs were not recorded.
  - pcmhacking.net forum: 12 × 256 KB EEC-V. 11 are in `public/eec-v/pcmhacking/`. `12ND … (NGIC9N6).bin` is in `public/unknown-layout/pcmhacking/` because banks 0 and 8 are blank.
  - eecforum: `RUTH.bin` (VID ATAFFE2), in `public/eec-v/eecforum/RUTH/`. Supplied as 221,184 B with bank 1 cut at 0xDFFF; the repo copy is padded with FF to 256 KB so the emulator loads it (original sha256 in `public/catalog.tsv`).
- The catalog now lists 113 EEC-IV, 51 EEC-V and 4 unknown-layout images.
- No new file is a byte duplicate. Two are near-duplicates of dantob NGIC9 images (12BE, 12NC/12ZE): they differ only in the bank-9 VID block.
- None is 1GAA/1GAB/BABY.
- Details and strategy groups: [`public/README.md`](./public/README.md) "2026-11-23 additions".

**2026-11-25 update — 4.0 SOHC hunt (Cologne V6: 1997-2001 Explorer/Mountaineer, Explorer Sport and Sport Trac, Ranger/B4000 2001+):**
- 1 image added: `../PYAF2/roms/2L2AAC_PYAF246.256k.bin`, EEC-V, VID `PYAF246.HEX`, hardware-id field `2L2AAC` (2L2A-12A650-AC, catch SDQ2 by obdtester: INFERENCE), a 2002 Explorer Sport Trac 4.0 SOHC automatic, MP2-111 (the poster). Source: http://forum.efidynotuning.com/download/file.php?id=7792, attachment of http://forum.efidynotuning.com/viewtopic.php?t=1295, served without a login.
  - Downloaded 229,376 B, sha256 `f69637729b338b38e8e7cfa0c15b69eb6f2456a5c206007a4f7f3e09f22ef8f4` (4 × 56 KB slots, banks 1, 8, 0, 9). Repo copy: 262,144 B, sha256 `68992f16772848306e236f15df820ec4631ad051285a869d63401da91395e7ec`. Padding rule: each bank at 0x2000 of a 64 KB block, in bank order 0, 1, 8, 9 (the order of the other 256 KB images), FF below 0x2000. VIN rule: the VID VIN field (9:FF80-FF90) held a full VIN; positions 12-17 (9:FF8B-FF90, padded file offset 0x3FF8B) are `*` (0x2A) in the repo copy. Both changes are outside the code checksum, which sums to 0 before and after.
  - Group file `../PYAF2/group.toml` (eecv-PYAF2); catalog row 170 in `public/catalog.tsv`. The catalog now lists 113 EEC-IV, 52 EEC-V and 4 unknown-layout images.
- Definitions: none for PYAF2. Moates EEC Editor ships .def files for PCAG2, PCAG6, PYBD3, PYCL5, PYCL7 and QAAC5 ("edit only"; https://shop.moates.net/pages/ford-strategies-supported); EFIDynoTuning PYCL4/PYCL7 xdf files are premium-only (http://forum.efidynotuning.com/viewtopic.php?t=440); the TunerPro list has no Ford 4.0 truck definition. Nothing paid was downloaded.
- 4.0 SOHC strategies found in the lists (CoreTuning, the Moates chart, obdtester, FS1), with no public dump yet: ANAJ7/ANAJ8 (1997 Explorer), QAAC4/QAAC5/QAAC6 (1998), PCAF3/PCAF5, PCAG2, PCAG4, PCAG6, PCAH0, PLAC0/PLAE4 (1999-2000 Explorer/Mountaineer), PEAV1/2/3/4/6/8/9, PEAW0/1/2 (2000-2002 Explorer Sport, Sport Trac and Ranger), PYBD2/PYBD3, PYCL4/PYCL5/PYCL7, PYCN1 (2001+ Ranger and Sport Trac). SOHC is FACT where obdtester labels the catch code V6_SOHC (e.g. every PCAG2, PCAG4 and PCAG6 code); ANAJ7, QAAC4 and PCAF5 also cover OHV codes, and the 2001+ Ranger strategies are SOHC by model year only (INFERENCE). The 2005-10 Mustang 4.0 SOHC uses a Motorola (Spanish Oak) PCM, outside the emulator's scope; no dump was looked for.
- Where else it was looked for, and what stopped it:

| Where | Result |
|---|---|
| EFIDynoTuning forum (forum.efidynotuning.com) | The PYAF2 image above. Also `Stk_VMH3_convert.bin` (t=1295, id=7765): a 2001 Explorer Sport VMH3 calibration converted to PYCL4, not stock, not imported. The 2023 post of the PYAF246 file (t=952, id=5305) was not downloaded. |
| pcmhacking.net t=8344 "Anyone have Stock EEC-V Bins?" and t=8565 | Search summaries name `PYBD24K_3L2ANB_NHS1.bin` (Explorer Sport / Sport Trac 3L2A-12A650-NB, NHS1) and a 1998 Explorer 4.0L image. The site answers HTTP 403 to automated fetches and Wayback has no capture; best lead, check by hand. |
| eectuning.org | Attachments need a login ("You do not have the required permissions to view the files attached"), e.g. t=23392, t=24188. |
| eecanalyzer.net free strategies | `XLE8.BIN` (in the VHAF7 folder by the hunt's notes: INFERENCE): real 8065 data, vehicle not identified, no tie to a 4.0 SOHC strategy; not imported. |
| explorerforum.com | HTTP 403 to automated fetches. |
| CoreTuning | Strategy list only (free); strategy files are paid. |
| therangerstation.com | The 2011 Ranger PYGP1A7 base tune is an HP Tuners `.hpt` file, not a binary image. |
| TunerPro definitions | No Ford truck or 4.0 SOHC definition. |
| Moates EEC Editor installer (https://www.moates.net/zips/setup_eec_editor.zip) | Free download (HTTP 200); unpacked with 7z, not run: an InstallShield setup whose Data1.cab holds 31 files, among them eec_editorv2.exe and tuner.dll. Whether it bundles the .def files listed above was not confirmed; Moates sells strategy use, so their licence is an open question. Nothing from it was imported. |

**2026-12-01 update — two owner-supplied NG-family EEC-V images:**
- 2 images given by the owner, each named by its catch code. No download URL. Neither was in the corpus by sha256.
  - `../NGVB5/roms/22CA.bin`: 262,144 B, sha256 `868b57eebe46ea5c24c1e51ba28fcf375a2efe956d9f7540c4e6ff1b90486837`, stored as supplied. Banks [0, 1, 8, 9]. The VID at 9:FF06 reads `NGVB5EZ.HEX`, part field `2R23CA`, copyright 2000. Key v4-a9d971a2b28750c9. Ledger `../NGVB5/ledger.toml`.
  - `../NGVC0/roms/22NA.256k.bin`: the owner's "stock read", 221,184 B (sha256 `daf45273d65b60ad02a7bae100e0812be4612ff0d285b159a8dc2a1db5b574dc`), banks 0, 1, 9, 8 in 56, 48, 56 and 56 KB slots. The VID (third slot, 9:FF06) reads `NGVC037.HEX`, part field `2R23NA`, copyright 2001. Padded as RYAF0's were: each bank at 0x2000 of a 64 KB block in order 0, 1, 8, 9, FF elsewhere. Repo copy 262,144 B, sha256 `b844d707687eb4a605df4476b57ec7437c5b5538be6544c277b6f5858c8bf36a`. Key v4-a732032110830e46. Ledger `../NGVC0/ledger.toml`.
- **Neither VID block holds a VIN** (9:FF80-FF90 is FF), so nothing is redacted.
- **Both fail their own ROM checksum as supplied** (FACT):
  - The routine is in bank 0 (0:434A-0:43A4 in 22NA). It sums 8:2000-FFFF, the data bank's 2000-9FFF, 0:2000-FFFF and 9:2000-FEFF, compares with zero, and calls 0:5051 when the sum is not zero.
  - 22CA sums to F41C and 22NA to 2000 under the detected order, and no other bank order gives zero.
  - Whether the images were changed after programming, or the reads differ from the chips, is UNKNOWN.
- **Source thread** ([eectuning t=23142](https://eectuning.org/forums/viewtopic.php?t=23142), read 2026-12-01):
  - 22CA (NGVB5) is the manual 2001-02 AU2 XR8 5.0 and 22NA (NGVC0) the automatic (crakrz; FACT that he says so).
  - The checksum routine at 0x0434A sums bank 1 as 32 KB (sailorbob), as found here.
  - 22CA's bank 1 above 0x1DFFF holds repeating 0xE0, 0xE1 ... values (tvrfan), outside the summed range.
  - INFERENCE: this 22NA may be crakrz's 216 KB file, which he runs on a 5.6 engine "with changes copied from 22KB". That would explain its failed checksum; the thread does not say which file was posted.
- **Nearest strategies:** the NG prefix is shared with NGIC9 and NGICA (AU Falcon). The two images are different strategies (different keys).
- **Forum attachments** (owner-supplied, 2026-12-01; from the same thread):
  - `../NGVC0/defs/NGVC0.xls`: crakrz's NGVC0 definition, sha256 `3b5f4860129f4874224e75a2587797246d0c030e2f8a022d8c0521dfee96b37f`. It holds VBA macros, which are never run here.
  - `../NGVB5/defs/NGVB5R6_256k_DIR.txt` and `_CMT.txt`: jsa's SAD files for 12QB, 12RB and 22CA, from a zip with sha256 `c4c894e2cd5efab809b69cffe5229e878aaf8196def9b45c2b98175856ea74aa`.
  - Both are kept as evidence and leads, never as sources.
  - The definition's Config sheet sums bank 1 to 0xDFFF, where the module's loop stops at 0x9FFF. Over the definition's ranges 22NA sums to zero (FACT), so it was very likely balanced by a tool using those ranges, and fails the module's own check by the A000-DFFF part (0xE000 there, 0x2000 overall). 22CA sums to zero under neither.

**2026-11-30 update — owner-supplied Scorpio/Granada Cosworth 2.9 24V images (BOA and BOB):**
- 3 images given by the owner, each file named by its catch code. No download URL. Stored as supplied, byte for byte.
  - `../GTAS4/roms/1GAA.bin`: 57,344 B, sha256 `0d8e941a9eda54717b6ae7dfb910efe07548090cfcf64a6d7b887e8bf06fbc3d`. BOA, EEC-IV 8061. The checksum table at 0x37E0 sums 2000-DFFE to zero. Key v3-dc30578a665ed111. Ledger `../GTAS4/ledger.toml`; the strategy name GTAS4 is sailorbob's (CALR, 1GAA notes).
  - `../7af4e252/roms/BABY.bin`: 57,344 B, sha256 `cfb89ae1e9e89752058615c34c1a7a40ae7e5d0309b7b7d5bd3f1bc6c54b2b5a`. BOA, EEC-IV 8061. The checksum table at 0x38B6 sums 2000-DFFE to zero. Key v3-7af4e252a55a96f0, a revision of 1GAA's program: about 94% of the first 24 KB matches, in order. Ledger `../7af4e252/ledger.toml`.
  - `../ABAR0/roms/EXIT.bin`: 114,688 B, sha256 `b72cc8cb3325fae5ed4b30a83650fe8e4134fe1c86d159b03d779a69c6ed3cd1`. BOB, EEC-V 8065: two 56 KB slots holding banks 1 and 8. The code checksum sums to zero. Key v4-7e0aa9cc7544d2ae. The VID at 1:FF06 reads `ABAR0G6.HEX` and `95GBHC` (95GB-12A650-HC = EXIT, parts list ATP). Ledger `../ABAR0/ledger.toml`.
- **Health check:** both BOA images pass, and their rows are in `emulator/testdata/eec-iv-regression.tsv` and `emulator/tests/data/identity-golden.tsv`.
- **Nearest relatives:**
  - 1GAA's reset path and checksum-table address are C1A1/D1L1's (b5616035, '92-93 Mustang 2.3).
  - 1GAA's code is about 92% like ANY1's (58665f2f, the full EDIS-6 ledger).
  - EXIT has no close relative among the EEC-V ledgers (best: CCAQA, about 28% of a 12 KB probe of bank 8).
- These are the first BOA and BOB images in the corpus. 1GAB is still wanted ([wanted-scorpio-24v.md](./wanted-scorpio-24v.md)).

**2026-11-23 update — images moved beside their ledgers:** every image a strategy ledger or EEC-V group file lists now sits in `../<strategy folder>/roms/`. The rows above and below keep the paths of their day; [`MOVED.tsv`](./MOVED.tsv) maps each to its place now (see [`README.md`](./README.md)).

| id | filename | size_bytes | sha256 | source | notes |
|----|----------|------------|--------|--------|-------|
| 1GAA | — | — | — | — | **Not found** — no public file. Strategy **GTAS4** (sailorbob, eectuning t=17477). Owner J3 dumps **exist privately** (Paul NL TwEECer RT; Marc NL TwEECer) but were never attached/hosted. Obtain via J3 from EMA-100 marked **1GAA** / **91GB-12A650-AA**. |
| 1GAB | — | — | — | — | **Not found** — no public file. OE/VM **91GB-12A650-AB** family. Physical modules still in hobbyist hands (e.g. ford-board.de BOA thread mentions spare 1GAB). |
| BABY | — | — | — | — | **Not found** — no public file. Part **91GB-12A650-AC**. Field units common on late BOA (L-reg / DE threads). |

## Sierra/Scorpio 2.0 DOHC images (Scorpio 24v hunt, 2026-11-25)

- 2 EEC-IV images added from a public Dropbox zip linked in tunerpro forum t=3325 (post of 2014-09-18; https://www.dropbox.com/scl/fi/hhl0ms8mx871tea67m7ns/allifound.zip?rlkey=3d4mmri5vyasu042esp3trzu7&dl=1, zip sha256 `302081dda7f59869e58debb910d88ad75c4835d9c50c4ec00af9549ee0adf715`):
  - `../da984b60/roms/8BAB.bin`, 32768 B, sha256 `d64a1badfabbae10e9de47b974c8cad44c0aef85e46482c0f909a15c8d276e99` (trailer 9WNQX6).
  - `../fa2e505b/roms/8BAC.bin`, 32768 B, sha256 `e2cbb3d13f30bb3aa237e94309b27fc923004e3a1c72083689d0048cf5e72662` (trailer 9WNQXD), with the poster's partial `8BAC.xdf` beside its ledger.
- Both are 88BB-12A650-AB/-AC, EFI-SD130, Sierra/Scorpio 2.0 DOHC 88-90 by the xanthe list (INFERENCE that the files are those codes: file names). Each word-sums to 0 over 0x2000-0x9FFE. The zip's `2GGA.bin` is a byte copy of 8BAC and is not added. Ledgers written by the base-ledger writer, then given the sourced facts.
- Emulator (2026-11-25, `emulator/testdata/eec-iv-regression.tsv`): 8BAB passes the 2M-instruction health check. 8BAC fails it (illegal opcode, then watchdog resets): its boot writes 0xAAAA to 0x1E00 and reads it back (403A-404D); the emulator answers, so Rf0 bit 2 is set and the code later jumps through the word at 0x1FF2 (3FD8-3FE3), which holds 0. Whether a production module answers at 0x1E00 is a host fact. Both are catalogue rows 54 and 55 (EEC-V groups now 56-70).

## Failed / unavailable public URLs (dump hunt 2026-08-03)

| Target | Attempt | Result |
|--------|---------|--------|
| `1GAA.bin` / `1GAB.bin` / `BABY.bin` public hosting | Web search (multiple query variants), GitHub HTML search, archive.org CDX (`*1GAA*`, `*GTAS4*`, `*91GB-12A650*`), Internet Archive advanced search | **No direct file URL**; CDX empty for bin-like hits |
| eectuning t=17477 (TwEECer 1GAA) | Live + Wayback full-text extract | **FACT:** user saved bin from J3; **no attachment**. sailorbob: “It uses the **GTAS4** strategy.” |
| eectuning t=21282 (1GAA WOT spark) | Wayback 2018/2022 full-text | **FACT:** Marc NL tuning 1GAA via TwEECer (private bin); Mike/TwEECer RE in progress; sailorbob: strategy same as **GTAS4** and **GTAS6**. No hosted bin. |
| eectuning t=21283 (FN070/FN071 normalize) | Wayback (several timestamps) | Thread exists per search index; snapshot not recovered in this pass. Sibling of t=21282 (same OP, 1GAA). |
| GitHub code/repo search `1GAA` / `GTAS4` / `91GB-12A650` | HTML search + REST (code API requires auth) | No BOA ROM repos; unrelated “GTA4” false positives |
| Moates “Ford strategies supported” | https://support.moates.net/ford-strategies-supported/ | **FACT:** lists **GHAJ0 – 2.0L Escort Cosworth**; **no GTAS4/GTAS6/1GAA/BABY**. Notes European defs “quite lacking.” |
| passionford sailorbob GHAJ0/ANTI zip | https://passionford.com/forum/ford-escort-rs-cosworth/314517-tuning-the-eec-iv-ecu.html | **Escort RS Cosworth turbo I4 only** (ANTI catch / GHAJ0 strategy). Historical freeuploadsite/filefactory links — **do not download as BOA substitute**. |
| Reman / repair catalogs (ATC, Car Electronics UK, xanthe) | Application identity only | Hardware SKUs; **no firmware download** |
| MediaFire / Mega / random “bin shops” | Name search | No verifiable 1GAA/1GAB/BABY stock ROMs |

### Queries used this pass (representative)

```
1GAA GTAS4 EEC dump bin TwEECer
site:eectuning.org 1GAA GTAS4 dump
"1GAA" OR "1GAB" OR "BABY" EMA-100 Cosworth bin dump OR binary OR "J3"
"91GB-12A650" bin OR dump OR binary OR TwEECer OR sha256 OR ROM
"sailorbob" BABY OR 1GAA OR GTAS4 def
github 1GAA.bin OR GTAS4 EEC OR 91GB-12A650
"1GAA.bin" OR "1GAB.bin" OR "BABY.bin" Ford
GTAS4 definition OR def OR xdf OR BEF EEC
EMA-100 J3 dump OR TwEECer bin
"It uses the GTAS4 strategy"
```

### Do **not** substitute

| Wrong ID | Why |
|----------|-----|
| **ANTI** / **GHAJ0** / CARD / COSY / QUIK | Escort RS Cosworth **I4 turbo** — different engine, strategy, and bin (public def+bin discussion on passionford). |
| **EXIT** / BOB catches | Later Scorpio Cosworth generation. |
| **AMOK** | Later EEC-V 2.9 24V. |
| **A9L** / **GUFB** | US Mustang — ISA/emulator practice only, not BOA cal tables or EDIS-6 Cosworth I/O map. |

## Owner-dump leads (private; not in repo)

| Lead | Catch | Evidence | Contact path |
|------|-------|----------|--------------|
| Paul (NL), eectuning t=17477 (2010) | **1GAA** | TwEECer RT J3 “save the bin”; labels 91GB-12A650-AA; chip marks listed | eectuning PM / thread |
| Marc (NL), eectuning t=21282–21283 (2014) | **1GAA** | Active TwEECer tune; FN131/FN904A logging | eectuning PM / thread |
| sailorbob (RE) | GTAS\* / rumored BABY def | Named GTAS4 for 1GAA; community claim of BABY def (Facebook 2024) | eectuning / historical RE |
| Mike (TwEECer) | 1GAA strategy crack | Mentioned in t=21282 as working strategy RE | TwEECer / eectuning circle |

**INFERENCE:** At least two independent 1GAA images were produced on owner machines between 2010–2014. **UNKNOWN:** whether those files still exist or match stock (untuned) ROM.

## How to add a dump

1. Place raw file in this directory (headerless `.bin` preferred).
2. Run: `shasum -a 256 <filename>` and `wc -c <filename>` (or `stat -f%z`).
3. Add a row above with id, filename, size_bytes, sha256, source URL or “owner J3 dump”, notes (tool, TwEECer vs QH, stock vs tuned).
4. Update the matching `../<id>/technical-notes.md` dump section.
5. Photograph module sticker (catch + 12A650 + EMA-100) for provenance.
6. Do **not** invent checksums for files not present.
7. Prefer **stock** dumps for emulator GTAS\* validation; note if tuned.

## See also

- [`../rom-format.md`](../rom-format.md)
- [`../comparison.md`](../comparison.md)
- [`../1GAA/sources.md`](../1GAA/sources.md) (richest strategy + dump-thread citations)
- [`wanted-scorpio-24v.md`](wanted-scorpio-24v.md) (2026-11-25 hunt for BOA and BOB images: none public; EXIT/ABAR0 links, login-gated EXIT reads, leads)
- [`../../08-emulator-notes/rom-load-and-bin-format.md`](../../08-emulator-notes/rom-load-and-bin-format.md)
