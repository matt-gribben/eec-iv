# Source Catalog

**Last updated:** 2026-11-21 (BOA dumps still absent; public ROM images and their catalogue added 2026-11-18; manual files re-checked)  
Unified inventory of primary/secondary sources used across the corpus. Per-topic detail remains in each folder’s `sources.md`. Reliability: **A** OEM/primary · **B** strong RE / careful secondary · **C** encyclopedia/forum · **D** anecdote.

Local paths are relative to `research/` unless absolute URL.

**Navigation:** master corpus index [`../README.md`](../README.md) · reading paths [`READING-ORDER.md`](./READING-ORDER.md) · emulator readiness [`../08-emulator-notes/readiness-report.md`](../08-emulator-notes/readiness-report.md).

---

## 1. Master catalog (by ID)

| ID | Title | Type | Location | Topics | Reliability | Notes |
|----|-------|------|----------|--------|-------------|-------|
| **F91** | EEC-IV Custom Integrated Circuits Pocket Reference Guide (Jan 1991, 1st ed.) | OEM pocket book (scans) | `10-sources/EEC_handbook.zip`, `10-sources/EEC-IV_hbook/*.jpg` | ISA, PSW, vectors, SFR, timing, pinouts | **A** | Best public 8061/8065 ISA authority for emulator |
| **ARCH** | EEC-IV Custom Integrated Circuits Architecture and Hardware Reference | OEM hardware manual (scan) | `10-sources/8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf` (~229 MB); also `10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf` | M-Bus, 8063/8065 Ch.6, HSI/HSO, electrical | **A** | Full scan present; OCR partial. Root `EEC-IV_Custom_IC_Architecture.pdf` is the same file; all copies are gitignored and kept locally ([`10-sources/LARGE-FILES.md`](../10-sources/LARGE-FILES.md)) |
| **SWMAN** | EEC-IV Software Manual | OEM software manual (scan) | `10-sources/8065/EEC-IV-Software-Manual.pdf` (~173 MB) | Opcodes, banks, dual stack, prefixes | **A** | Full scan present. Root `EEC-IV_Software_Manual.pdf` is the same file; gitignored, kept locally ([`10-sources/LARGE-FILES.md`](../10-sources/LARGE-FILES.md)) |
| **EC98** | Tom Cloud, *Technical Notes on the EEC-IV MCU* (1998) | Community compilation | `10-sources/ford_eectch98.pdf`, `eectch98.pdf`, `pdfs/ford_eectch98_cloud_1998.pdf`, `8065/eectch98-Tom-Cloud.pdf` | Map, opcodes, J3, A9L, sensors | **B** | Disclaimer: not guaranteed; OCR risks |
| **EC97** | Tom Cloud technical notes (1997) | Community compilation | `10-sources/ford_eectec10.pdf`, `pdfs/ford_eectec10_cloud_1997.pdf`, `8065/eectec10-…` | Shorter precursor to EC98 | **B−** | |
| **OPDOC** | 8065 opcodes (adapted from 8096) | Opcode grid | `10-sources/8061_opcodes.txt`, `.doc` | Opcode map | **B** | Aligns with F91 |
| **SAD413** | tvrfan SAD 4.13 (`SAD_Core.cpp` / `SAD_core.h`) | Disassembler source | `10-sources/SAD_Core.cpp`, `SAD_core.h`; github.com/tvrfan/EEC-IV-disassembler | Decoder, banks | **B** | Community decode standard |
| **AP248** | Intel AP-248 *Using The 8096* (Horden, 1987) | App note | `10-sources/Using8096.pdf` | MCS-96 ISA shape | **A** for 8096 / **C** as 806x proxy | Not pin/SFR/bus identical |
| **C196** | 80C196KB User’s Guide | Intel guide | `10-sources/pdfs/80C196KB_Users_Guide_270651-003.pdf` | Later MCS-96; state÷2 | **B** | Do not copy timing to 8061 |
| **MCS96** | MCS-96 handbook material | Intel | `10-sources/MCS96.pdf` (1.4 MB, 20 pp., scanned, no text layer) | Family context | **—** | Present; contents not yet catalogued |
| **8096UM** | 8096 user manual | Intel | `10-sources/8096_user_manual.pdf` (4.0 MB, 651 pp.) | Cousin docs | **A** for 80C196 / **C** as 806x proxy | Despite the name, the Intel 8XC196Kx, 8XC196Jx, 87C196CA Microcontroller Family User's Manual |
| **SAE820900** | Hagen & Wilkie, EEC-IV Tomorrow’s… | SAE 820900 / DOI 10.4271/820900 (1982) | **Not local** (paywall); **abstract free** on Mobilus | Design goals / intro narrative | **A** body if obtained; abstract **A** for intro claims | 2026-08-03: abstract+metadata only; Cloud never held full text either |
| **SAE910253** | Ford races EEC-IV… | SAE 910253 (1991) | Not local | Race EEC-IV | **A** | Lower emulator priority |
| **GUFB** | GUFB strategy book (FoMoCo / Baltusis lineage) | Strategy extract | `10-sources/pdfs/GUFB-strategy-book.txt` | KAM QA, fuel/spark naming | **A** content authenticity / copyright FoMoCo | Also referenced as GUFB.TXT upstream |
| **GUFBXDF** | GUFB TunerPro XDF | Definition | `10-sources/GUFB.xdf` | A9L-class addresses | **B** | Tooling |
| **BEHELP** | Binary Editor Help (Garrity) | Vendor PDF | `10-sources/pdfs/Binary-Editor-Help.pdf` | Strategy vs cal, banks, VID | **B** (community standard defs) | |
| **BEGS** | Binary Editor Getting Started | Vendor PDF | `10-sources/pdfs/BE-Getting-Started.pdf` | Workflow | **B** | |
| **TWEEG** | TwEECer Install Guide | Vendor PDF | `10-sources/pdfs/TwEECer-InstallGuide.pdf` | J3 hardware | **B** | |
| **DCLMAP** | DCL communication map (babroval) | Protocol map PDF | `10-sources/pdfs/DCL_communication_map.pdf` | Streaming diagnostics | **B** | Mined 2026-08-03 into `06-diagnostics/` §14 + tables §13–16 |
| **SELF98** | SMP Tech Tips self-test (1998) | Service PDF | `10-sources/pdfs/self_test_standard_motor_1998.pdf` | STI/STO, procedures | **B** | Cylinder balance pass **99** vs Ford **90** conflict |
| **W8061** | Wikipedia *Intel 8061* | Encyclopedia | https://en.wikipedia.org/wiki/Intel_8061 | Overview | **C** | Secondary |
| **WFEEC** | Wikipedia *Ford EEC* | Encyclopedia | https://en.wikipedia.org/wiki/Ford_EEC | Lineage | **C** | EEC-IV section lightly sourced |
| **OPENEEC** | OpenEEC-Project Useful-Docs / Strategy-Documents | Archive | github.com/OpenEEC-Project | Curated PDFs, strategy text | **B** curation | Some LFS |
| **EET** | eectuning.org forums | Community | https://eectuning.org/forums/ | RE, banks, GTAS4, tools | **B–C** | Primary DIY venue |
| **KVITEK** | Pete Kvitek EEC-IV page | Tools host | https://www.kvitek.com/ford/ | asm/disasm/sim historical | **C** | |
| **BBBPRU** | BeagleBoard PRU M-Bus ROM emu thread | Forum (Grey, 2018) | beagleboard.org thread 453 | Bus clocks, J3 slave idea | **C+** | |
| **FTECODES** | steve83 FTE EEC-IV code pull (Ford Service CD excerpt) | Forum transcription | ford-trucks.com | KOEO/KOER procedures | **A/B** | Best public procedure dump |
| **GEARS00** | Lavallee, GEARS magazine Sep 2000 | Article | atracom blob / GEARS | Continuous vs on-demand theory | **A/B** | |
| **PROBST** | Probst Ford FI / EEC book | Trade book | Not local | Sensors/service | **B** | Cited by Cloud |
| **PUBROM** | Public EEC-IV / EEC-V ROM images (eecanalyzer, dantob, mercury64, OpenEEC, kvitek) | ROM images | `09-calibrations/<strategy>/roms/` beside each ledger, unknown-layout ones in `09-calibrations/roms/public/` (113 EEC-IV, 39 EEC-V, 3 unknown-layout; `roms/public/catalog.tsv` has size, sha256, validation, source URL) | Emulator test inputs, strategy RE | **A** for code (ROM bytes) / stock vs tuned not stated | Ford copyright; keep private. No BOA image. See `09-calibrations/roms/public/README.md` |
| **CDAN2** | CDAN2 strategy book (Ford PED-PTE, 1995, EEC-V ML2) | OEM strategy book | Not in repo (OpenEEC-Project/Strategy-Documents) | SCP download/execute, DMR, flash ID block | **A** | Cited as O06 in `06-diagnostics/scp-flash-and-debug.md` |
| **ATC / CEUK / XANTHE** | Reman / parts catalogs | Web | See `09-calibrations/*/sources.md` | 1GAA/1GAB/BABY identity | **B** for catch/part mapping | Not dumps |

---

## 2. Local file inventory (`10-sources/`)

### 2.1 Full / usable files

| Path | Approx role |
|------|-------------|
| `ford_eectch98.pdf`, `eectch98.pdf` | Cloud 1998 full notes |
| `ford_eectec10.pdf` | Cloud 1997 |
| `pdfs/ford_eectch98*.pdf`, `pdfs/ford_eectec10*.pdf` | Duplicates / dated copies |
| `8065/eectch98-Tom-Cloud.pdf`, `8065/eectec10-…` | Same lineage under 8065 folder |
| `8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf` | **Full** Architecture Manual |
| `8065/EEC-IV-Software-Manual.pdf` | **Full** Software Manual |
| `EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf` | Duplicate full Architecture Manual at root |
| `EEC_handbook.zip` + `EEC-IV_hbook/*.jpg` | Pocket guide page scans (F91) |
| `Using8096.pdf` | AP-248 |
| `8061_opcodes.txt` / `.doc` | Opcode grid |
| `SAD_Core.cpp`, `SAD_core.h` | SAD decoder |
| `GUFB.xdf` | TunerPro GUFB def |
| `pdfs/GUFB-strategy-book.txt` | GUFB strategy text |
| `pdfs/Binary-Editor-Help.pdf`, `BE-Getting-Started.pdf` | BE docs |
| `pdfs/TwEECer-InstallGuide.pdf` | TwEECer |
| `pdfs/DCL_communication_map.pdf` | DCL |
| `pdfs/self_test_standard_motor_1998.pdf` | Self-test tip |
| `pdfs/80C196KB_Users_Guide_270651-003.pdf` | MCS-96 peer |

### 2.2 Kept out of git (local only)

| Path | Size class | Action |
|------|------------|--------|
| `EEC-IV_Custom_IC_Architecture.pdf`, `EEC-IV-Custom-ICs-…`, `8065/EEC-IV-Custom-IC-…` | 228,696,860 B (same file) | Gitignored; restore from OpenEEC per [`10-sources/LARGE-FILES.md`](../10-sources/LARGE-FILES.md) |
| `EEC-IV_Software_Manual.pdf`, `8065/EEC-IV-Software-Manual.pdf` | 173,317,856 B (same file) | Gitignored; restore per `LARGE-FILES.md` |

`MCS96.pdf` and `8096_user_manual.pdf` are full files in git (checked 2026-11-21), not stubs.

### 2.3 Not obtained (wanted)

| Item | Why | Barrier |
|------|-----|---------|
| SAE 820900 full text | Design-intent primary | Paywall (abstract only free; acquisition log in `01-eec-iv-system/open-questions.md`) |
| SAE 910253 full text | Race EEC context | Paywall |
| Official Intel 8061 datasheet | Never commercial SKU | Does not exist publicly |
| Full Ford PCED Self-Test PDF | Authoritative diagnostics | Service CD only / community excerpts |
| Cross-Assembler User’s Guide | Pseudo-op details (the list and syntax are in SWMAN ch. 10) | Not public (searched 2026-11-28) |
| 1GAA / 1GAB / BABY binaries | Priority emulator targets (GTAS\* load/checksum/EDIS-6) | No public URL after 2026-08-03 hunt; private 1GAA TwEECer dumps historically existed (eectuning); need a J3 dump from an EMA-100 owner, or a J3 read of a physical EMA-100 if one is obtained (none is held) — see `09-calibrations/roms/MANIFEST.md` |
| Probst book OCR | Service narrative | Copyright / not digitized here |

---

## 3. Sources by corpus folder

| Folder | `sources.md` | Dominant authorities |
|--------|--------------|----------------------|
| `01-eec-iv-system/` | yes | EC98/EC97, BE, wiki, eectuning |
| `02-processors/8061/` | yes | **F91**, EC98, AP248, SAD |
| `02-processors/8065/` | yes | **ARCH**, **SWMAN**, EC98 |
| `02-processors/8096/` | yes | AP248, C196, wiki, EC98 deltas |
| `03-instruction-set/` | yes | **F91**, EC98, OPDOC, SAD413 |
| `04-memory-map/` | yes | EC98, **GUFB**, BE, eectuning |
| `05-hardware-io/` | yes | EC98, GUFB, TFI/EDIS secondary |
| `06-diagnostics/` | yes | FTECODES, GEARS00, SELF98, EC98 |
| `07-tools-and-community/` | yes | BEHELP, OpenEEC, SAD, Moates, TwEECer |
| `08-emulator-notes/` | yes | EC98, F91/ARCH/SWMAN when available, SAD |
| `09-calibrations/*/` | yes (per catch) | ATC, eectuning GTAS4, Retro Rides |
| `10-sources/` | `bibliography.md` | This catalog + stubs |

---

## 4. Citation guidance (corpus-wide)

1. **ISA / SFR / timing numbers:** Prefer **F91** (pocket) then **ARCH/SWMAN** full manuals.  
2. **8065 banking / 40 IRQ / dual stack:** Prefer **ARCH** + **SWMAN** over Wikipedia.  
3. **Vehicle harness / A9L software narrative:** **EC98** with FACT/INFERENCE labels.  
4. **Strategy vs calibration tooling:** **BEHELP** + **GUFB**.  
5. **8096 concepts only:** **AP248** / MCS-96 — always flag “not 806x pin/SFR”.  
6. **Wikipedia / forums:** Orientation and leads only; re-verify.  
7. **Never invent** cycle counts, FIFO depths, or dump checksums without a source or measurement.

---

## 5. Duplicate path map (same content, multiple names)

| Logical document | Paths observed |
|------------------|----------------|
| Cloud 1998 | `ford_eectch98.pdf`, `eectch98.pdf`, `pdfs/ford_eectch98.pdf`, `pdfs/ford_eectch98_cloud_1998.pdf`, `8065/eectch98-Tom-Cloud.pdf` |
| Cloud 1997 | `ford_eectec10.pdf`, `pdfs/ford_eectec10*.pdf`, `8065/eectec10-…` |
| Architecture Manual | `8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf`, root `EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf`; **stub** `EEC-IV_Custom_IC_Architecture.pdf` |
| Software Manual | `8065/EEC-IV-Software-Manual.pdf`; **stub** root `EEC-IV_Software_Manual.pdf` |
| GUFB strategy text | `pdfs/GUFB-strategy-book.txt` (canonical local name) |

---

*Update this catalog when new files land under `10-sources/` or when SAE/PCED PDFs are acquired. Topic-level `sources.md` files should keep deep notes; this file stays the inventory.*
