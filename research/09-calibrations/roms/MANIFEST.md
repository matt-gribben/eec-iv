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

**2026-11-23 update — images moved beside their ledgers:** every image a strategy ledger or EEC-V group file lists now sits in `../<strategy folder>/roms/`. The rows above and below keep the paths of their day; [`MOVED.tsv`](./MOVED.tsv) maps each to its place now (see [`README.md`](./README.md)).

| id | filename | size_bytes | sha256 | source | notes |
|----|----------|------------|--------|--------|-------|
| 1GAA | — | — | — | — | **Not found** — no public file. Strategy **GTAS4** (sailorbob, eectuning t=17477). Owner J3 dumps **exist privately** (Paul NL TwEECer RT; Marc NL TwEECer) but were never attached/hosted. Obtain via J3 from EMA-100 marked **1GAA** / **91GB-12A650-AA**. |
| 1GAB | — | — | — | — | **Not found** — no public file. OE/VM **91GB-12A650-AB** family. Physical modules still in hobbyist hands (e.g. ford-board.de BOA thread mentions spare 1GAB). |
| BABY | — | — | — | — | **Not found** — no public file. Part **91GB-12A650-AC**. Field units common on late BOA (L-reg / DE threads). |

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
- [`../../08-emulator-notes/rom-load-and-bin-format.md`](../../08-emulator-notes/rom-load-and-bin-format.md)
