# Sources — Tools and Community

Access date for live web material unless noted: **2026-08-03**.

Reliability scale: **A** primary technical / author-maintained · **B** long-standing community consensus · **C** secondary / marketing · **D** fragmentary / unverified.

---

## Software vendors and docs

| # | Title | URL | Type | Reliability | Notes |
|---|-------|-----|------|-------------|-------|
| S01 | Binary Editor Help File (Clint Garrity; rev 5.936, 01 Jun 2026) | http://www.eecanalyzer.net/dl/BE2012/Help/Binary%20Editor%20Help.pdf | Vendor help PDF (83 pp) | **A** | Local: `../10-sources/pdfs/Binary-Editor-Help.pdf` |
| S02 | Binary Editor Getting Started (Clint Garrity, 12 Aug 2009) | http://eecanalyzer.net/tech/docs/Getting%20Started.pdf | Vendor intro PDF | **A** | Local: `../10-sources/pdfs/BE-Getting-Started.pdf` |
| S03 | EEC Analyzer / Binary Editor downloads | https://www.eecanalyzer.net/index.php/downloads | Vendor site | **A** | License required for full features |
| S04 | Binary Editor product details | https://www.eecanalyzer.net/index.php/binary-editor-details | Vendor page | **B** | Marketing + feature list |
| S05 | Core Tuning (BE bundles, paid strategies) | https://www.coretuning.net/ | Commercial | **B** | Premium BE defs |
| S06 | TunerPro / TunerPro RT downloads | https://www.tunerpro.net/downloadApp.htm | App | **A** | Free editor; RT optional donation |
| S07 | TunerPro bin definition downloads | https://www.tunerpro.net/downloadBinDefs.htm | XDF catalog | **B** | Community XDFs; accuracy disclaimer |
| S08 | TwEECer product / downloads | https://www.tweecer.com/ | Vendor | **B** | CalEdit/CalCon; J3 module |
| S09 | TwEECer Install Guide | https://www.tweecer.com/dl/InstallGuide.pdf | PDF | **A** | Local: `../10-sources/pdfs/TwEECer-InstallGuide.pdf` |

## Hardware vendors

| # | Title | URL | Type | Reliability | Notes |
|---|-------|-----|------|-------------|-------|
| H01 | Moates Ford strategies supported | https://shop.moates.net/pages/ford-strategies-supported | Support matrix | **A** | BE / TunerPro / EEC Editor lists (stale ~2018–2021) |
| H02 | Moates Ford tuning getting started | https://shop.moates.net/pages/ford-tuning-getting-started-with-moates-hardware | Long-form guide | **A** | Boxcode vs strategy; QH/F3/Jaybird |
| H03 | Moates QuarterHorse product | https://shop.moates.net/products/quarterhorse-for-fords | Product | **B** | Hardware capabilities |
| H04 | Moates Ford box-code / strategy xref (linked from H02) | https://support.moates.net/ford-box-code-strategy-cross-reference/ | Support | **B** | Not fully re-fetched this pass |
| H05 | Moates TunerPro QH definitions | https://support.moates.net/ford-tunerpro-definitions-for-quarterhorse/ | Defs | **B** | ADX + XDF for QH |

## Open-source RE / diagnostics

| # | Title | URL | Type | Reliability | Notes |
|---|-------|-----|------|-------------|-------|
| O01 | tvrfan/EEC-IV-disassembler (SAD) | https://github.com/tvrfan/EEC-IV-disassembler | GitHub C++ | **A** | Stable 4.13; Win32 + Linux64; source |
| O02 | OpenEEC-Project/SAD806x | https://github.com/OpenEEC-Project/SAD806x | GitHub C# GPL-3.0 | **A** | GUI; XDF/XLS export paths in code |
| O03 | mercury64/Ghidra-EEC-806x | https://github.com/mercury64/Ghidra-EEC-806x | Ghidra SLEIGH | **B** | Apache 2.0; install into Processors/806x |
| O04 | OpenEEC-Project (org) | https://github.com/OpenEEC-Project | Org | **A** | Useful-Docs, Strategy-Documents, EECSucka-Archive, etc. |
| O05 | OpenEEC-Project/Useful-Docs | https://github.com/OpenEEC-Project/Useful-Docs | Docs archive | **A** | Cloud notes, MCS-96, EEC-IV manuals (some Git LFS) |
| O06 | OpenEEC-Project/Strategy-Documents | https://github.com/OpenEEC-Project/Strategy-Documents | Ford strategy extracts | **A** | GUFB, CDAN2, LHBH1, CRAI8 |
| O07 | OpenEEC-Project/EECSucka-Archive | https://github.com/OpenEEC-Project/EECSucka-Archive | Historical | **B** | Andrew March “Sucka” pages |
| O08 | babroval/ford-eec-iv-diagnostic | https://github.com/babroval/ford-eec-iv-diagnostic | DCL scanner | **A** | MIT; AVR + Java; DCL map PDF |
| O09 | flxkrmr/eec-iv-reader-gui (and arduino) | https://github.com/flxkrmr/eec-iv-reader-gui | OBD-I reader | **B** | Linked from OpenJ2534 lists |
| O10 | TunerCat 8061 disasm note | http://www.tunercat.com/disasm_desc/disasm_desc.html | Historical | **C** | Claims 8061 RE for commercial product |

## Primary technical literature (public)

| # | Title | URL / path | Type | Reliability | Notes |
|---|-------|------------|------|-------------|-------|
| P01 | Technical Notes on the EEC-IV MCU (Tom Cloud, last edited 9/29/98) | http://www.auto-diagnostics.info/pdf/ford_eectch98.pdf · also OpenEEC Useful-Docs | Community compilation | **B** | Local partial PDF ~10 pp (intro+TOC); full multi-part historically existed |
| P02 | GUFB Strategy Book (FoMoCo, 1989; Paul Baltusis) | OpenEEC Strategy-Documents GUFB.TXT | Ford internal strategy book (leaked/archived) | **A** for content authenticity; copyright FoMoCo | Local: `../10-sources/pdfs/GUFB-strategy-book.txt` (~1.2 MB text) |
| P03 | DCL communication map (babroval) | https://github.com/babroval/ford-eec-iv-diagnostic/blob/master/DCL_communication_map.pdf | Experimental protocol map | **B** | Local: `../10-sources/pdfs/DCL_communication_map.pdf` |
| P04 | SAE 820900 “EEC-IV Tomorrow’s Electronic Engine Controls Today” (Hagen & Wilkie) | Cited in Cloud notes | SAE paper | **A** (if obtained) | Not downloaded this pass |
| P05 | Intel MCS-96 / 8096 user literature; AP-248 Using the 8096 | Intel app notes (various mirrors) | Silicon docs | **A** | 8061 is MCS-96 cousin; addresses differ |
| P06 | Charles O. Probst, *How to Understand, Service, and Modify Ford Fuel Injection and Electronic Engine Control* | Book | Secondary | **B** | Cited by Cloud |

## Forums and community hubs

| # | Title | URL | Reliability | Notes |
|---|-------|-----|-------------|-------|
| F01 | eectuning.org forums | https://eectuning.org/forums/ | **A** for community practice | Primary DIY EEC tuning; EECGeeks (f=8) for RE; intermittent fetch failures 2026-08 |
| F02 | eectuning.org intro to DIY tuning | https://eectuning.org/resources/get-started/intro-to-diy-tuning | **B** | Fetch failed this pass; known entry page |
| F03 | pcmhacking.net Ford section | https://pcmhacking.net/forums/viewforum.php?f=41 | **B** | EEC-IV/V hardware notes (DWS et al.) |
| F04 | pcmhacking EEC-IV/V Hardware Notes | https://pcmhacking.net/forums/viewtopic.php?t=9340 | **B** | RAM/ROM, CART, DUCE, bins |
| F05 | TunerPro user forum (Ford) | https://forum.tunerpro.net/ | **B** | XDF discussions |
| F06 | Retrocomputing SE: 8061/8065 bin RE | https://retrocomputing.stackexchange.com/questions/16671/... | **C** | Points to community tools |
| F07 | Reverse Engineering SE: same topic | https://reverseengineering.stackexchange.com/questions/26187/... | **C** | Cross-post |
| F08 | BeagleBoard: BBB PRU ROM emulate 8061/5 | https://forum.beagleboard.org/t/bbb-prus-to-emulate-the-rom-of-fords-intel-8061-5-microcontrollers/453 | **C** | Emulation hardware idea (2018) |
| F09 | Historical lists (defunct): EEC-IV mailing list, DIY-EFI, Fordnatics | Documented in Cloud intro | **D** archives | Useful for provenance of early RE |

## Local corpus copies (this repo)

| Path | What | Source | Saved |
|------|------|--------|-------|
| `../10-sources/pdfs/Binary-Editor-Help.pdf` | BE help 83 pp | S01 | 2026-08-03 |
| `../10-sources/pdfs/BE-Getting-Started.pdf` | BE getting started | S02 | 2026-08-03 |
| `../10-sources/pdfs/DCL_communication_map.pdf` | DCL map | P03 | 2026-08-03 |
| `../10-sources/pdfs/GUFB-strategy-book.txt` | GUFB strategy book text | O06 | 2026-08-03 |
| `../10-sources/pdfs/TwEECer-InstallGuide.pdf` | TwEECer install | S09 | 2026-08-03 |
| `../10-sources/pdfs/ford_eectch98.pdf` | Cloud notes (10-page extract) | P01 | 2026-08-03 |
| `../10-sources/GUFB.xdf` | TunerPro GUFB definition | S07 | 2026-08-03 |
| `../10-sources/eectch98.pdf` | Same Cloud notes | P01 | present |
| `../10-sources/8061_opcodes.txt` | Opcode adaptation notes | OpenEEC Useful-Docs | present |
| `../10-sources/Using8096.pdf` | Intel AP-248 style | useful | present |

**Note:** Several OpenEEC Useful-Docs PDF names in `../10-sources/` are **Git LFS pointer stubs** (~132 B) if cloned without LFS: `MCS96.pdf`, `8096_user_manual.pdf`, `EEC-IV_Software_Manual.pdf`, etc. Prefer full files from GitHub LFS or mirrors.

---

## Citation practice for this topic folder

- Prefer **S01/S02** for Binary Editor behavior and strategy XLS schema.
- Prefer **O01/O02/O03** for disassembly toolchain facts.
- Prefer **P02** for GUFB control-system naming (with copyright awareness).
- Prefer **H01/H02** for hardware/strategy support matrices; re-check eecanalyzer.net for current free defs.
- Label forum posts **B/C** unless corroborated by source code or vendor docs.
