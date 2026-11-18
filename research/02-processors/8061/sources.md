# Sources — Intel 8061 / EEC-IV CPU

Access date for all live URLs: **2026-08-03**, unless noted.

Reliability scale: **Primary** (vendor/Ford official) > **Secondary technical** (Intel MCS-96 docs) > **Community synthesis** > **Tertiary** (encyclopedias, forum posts).

---

## A. Primary / near-primary

### A0. Ford *EEC-IV Custom Integrated Circuits Architecture and Hardware Reference* (full manual)

| Field | Value |
|-------|--------|
| Org | Ford Motor Company, Power Train Electronic Controls Engineering / Custom LSI / Electronics Division |
| Content | Authoritative 8061/8063/8065 architecture; **Appendix A — MBus™ Operations** (modes, machine cycles, PAUSE/RESET, AC timing Tables A-5…A-9 for 12–20 MHz); companion memory chapters (SPC/DAR); HSI/HSO; pinouts |
| Local copy | `research/10-sources/8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf` (534 pp ScanSnap); duplicate `research/10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf` |
| Origin | OpenEEC-Project/Useful-Docs (media.githubusercontent.com) |
| Reliability | **Primary** — highest for M-Bus electrical protocol and companion-memory behavior |
| Extracted | 2026-08-03: App. A → `technical-notes.md` §5, `tables.md` §17. OCR imperfect on dense AC matrices; values cross-checked from rendered page images for 15 MHz Table A-6 |

### A1. Ford *EEC-IV Custom Integrated Circuits Pocket Reference Guide*

| Field | Value |
|-------|--------|
| Org | Ford Motor Company, Powertrain Electronics Controls Engineering / PECE-LSI |
| Date | **January 1991**, First Edition |
| Content | 8061/8065 timing intervals, full SFR maps, HSI/HSO/A/D bitfields, PSW, interrupt vectors, instruction classification, **instruction state-time tables by addressing mode**, opcode map, instruction formats, memory maps, device pinouts (incl. 68-pin 8061) |
| Local copy | `research/10-sources/EEC-IV_hbook/EEC-IV-hr_*.jpg` (page scans); large PDF `research/10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf` (534 pp, related Architecture Manual) |
| Reliability | **Primary** — highest-priority reference for emulator work |
| Notes | Summarized from the full Architecture Manual, Software Manual, strategy/calibration console guides, and 8061/8063 cross-assembler guide. Pocket guide pages labeled A2–A6 (8061), C2–C15 (instruction set), H2–H3 (memory maps), K3 (CPU pinouts). |

### A1b. Ford *EEC-IV Custom ICs Architecture / Hardware Reference* (full manual)

| Field | Value |
|-------|--------|
| Org | Ford Electronics Division / PECE |
| Content | Definitive **8061 HSO Port** chapter §5-3.8 (command format Fig 5-14, write order, CAM operations, latency, resolution, reset); master I/O timer §5-3.6; I/O status bit 0 semantics; interrupt descriptions for HSO #1/#2 |
| Local copy | `research/10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf` · also `research/10-sources/8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf` |
| Reliability | **Primary** — used 2026-08-03 to close HSO command encoding + CAM match gap |
| Notes | OCR of scanned pages has character noise; prose+figures cross-checked. 8065 HSO is a separate later chapter (30-slot CAM). |

### A2. SAE Technical Paper 820900

| Field | Value |
|-------|--------|
| Authors | David F. Hagen & Dennis F. Wilkie, Ford Motor Co., Dearborn, MI |
| Title | *EEC-IV Tomorrow’s Electronic Engine Controls Today* |
| Year | 1982 (SAE published 1982-02-01; event 1982-10-04) |
| DOI | https://doi.org/10.4271/820900 |
| URL | https://saemobilus.sae.org/papers/eec-iv-tomorrows-electronic-engine-controls-today-820900 |
| Reliability | **Primary** for design goals / system overview **when body held**; abstract only free |
| Local copy | **Not obtained** (2026-08-03; paywall) |
| Notes | Canonical design-intent paper for EEC-IV / 8061. Abstract confirms 1983 1.6L EFI first apps and 1980s capability envelope. **Do not attribute Cloud’s 8 MCU design goals to this paper** until PDF is compared — Cloud 1997 lacked a copy. Full catalog entry: `../../01-eec-iv-system/sources.md` S3. |

### A3. Companion memory / chipset (same Ford pocket guide)

| Part | Role |
|------|------|
| 8361 / 8762 / 8763 / 87C66 / 87FF800 | Program ROM + slave PC + ROM ports |
| 81C61 / 81C62 RAM-I/O / CART | External RAM, off-chip ports, serial expander |
| 81C65 / 81C66 / 81C68 / 81C69 | Later RAM/CART/DUCE/DARC family |

Pinouts and M-Bus control signals (IT, DI, STB, MB0–MB7) documented on pocket-guide pages K2–K5.

---

## B. Secondary technical (MCS-96 commercial line)

### B1. Intel AP-248 — *Using The 8096*

| Field | Value |
|-------|--------|
| Author | Ira Horden, MCO Applications Engineer |
| Date | September 1987 (Order 270061-002) |
| URL | Various mirrors; local: `research/10-sources/Using8096.pdf` |
| Reliability | **Secondary** for 8061 — correct for MCS-96 ISA **shape**, wrong for 8061 pinout, SFR map, vector table, M-Bus |
| Use for | Addressing modes, RALU model, HSI/HSO concepts (8096 has fewer HSI/HSO channels), serial port (8096 UART ≠ 8061 custom serial expander), A/D concepts |

### B2. Intel MCS-96 family literature

| Item | Notes |
|------|-------|
| 8096 / 8x196 handbooks | Register-to-register architecture, state times (8096: XTAL÷3; later CMOS often ÷2) |
| chipdb MCS-96 index | https://datasheets.chipdb.org/Intel/MCS96/INDEX.HTM |
| bitsavers 8XC196 manuals | Useful for later family; not 8061 silicon |

**FACT**: 8096 and later 80C196 are commercial derivatives of the 8061 core, with a conventional multiplexed address/data bus instead of M-Bus, reduced HSI/HSO pin counts, and different SFR layouts.

---

## C. Community synthesis

### C1. Tom Cloud — *Technical Notes on the EEC-IV MCU* (“eectch98”)

| Field | Value |
|-------|--------|
| Compiler | Tom Cloud \<cloud@peaches.ph.utexas.edu\> |
| Rev | ~1998 FrameMaker consolidation of 1996–1998 notes |
| URLs | http://www.auto-diagnostics.info/pdf/ford_eectch98.pdf ; also http://www.kvitek.com/ford/eectch98.zip |
| Local | `research/10-sources/ford_eectch98.pdf`, `research/10-sources/pdfs/ford_eectch98_cloud_1998.pdf` |
| Reliability | **Community synthesis** — very useful tables (opcodes vs 8096, J3 pinout, A9L software) but **not guaranteed accurate**; OCR and table-merge errors exist |
| Conflicts | See [open-questions.md](open-questions.md) — e.g. MULU/DIVU “not in 8061” claim is **wrong** relative to Ford pocket guide (unsigned mul/div are base opcodes; signed uses `SIGND`/`S` prefix) |

### C2. Tom Cloud earlier draft (“eectec10” / 1997)

| Local | `research/10-sources/ford_eectec10.pdf` |
| Notes | Shorter precursor; same caveats |

### C3. OpenEEC-Project / Useful-Docs

| URL | https://github.com/OpenEEC-Project/Useful-Docs |
| Contents | eectch98.pdf, 8096_user_manual.pdf (LFS), MCS96.pdf (LFS), 8061_opcodes.doc, EEC-IV Custom IC Architecture PDF, Software Manual |
| Reliability | Curated community archive of the above |

### C4. Pete Kvitek EEC-IV page

| URL | https://www.kvitek.com/ford/ |
| Contents | Links to eectch98, asm8061, dis8061, deec02a simulator, A9L dump |
| Reliability | Tool hosting / historical |

### C5. SAD (disassembler) core headers

| Local | `research/10-sources/SAD_core.h` |
| Notes | Practical RE tool definitions: `PCORG 0x2000`, 8065 bank model, opcode metadata layout. **Not** a datasheet; encodes community-verified behavior. |

### C6. EECTuning.org forum threads

| Topic examples | HSI/HSO behavior, word alignment, 8061 vs 8065 disassembly, checksum banks |
| Reliability | **Anecdotal / RE** — useful for real-binary behavior; cite individual posts carefully |
| Example | https://eectuning.org/forums/viewtopic.php?t=15739 (HSI/HSO); `t=21721` (word alignment) |

### C7. BeagleBoard / Chris Grey M-Bus notes

| URL | https://forum.beagleboard.org/t/bbb-prus-to-emulate-the-rom-of-fords-intel-8061-5-microcontrollers/453 |
| Date | 2018-03-16 |
| Notes | Practical description: 12–24 MHz clocks, 8-bit M-Bus at **1/3 processor clock**, 8 bidirectional data + 4 control inputs; ROM/strategy offload via PRU intent. **No published verified SLA capture.** Aligns with App. A rate (f_XTAL/3). |
| Reliability | Practitioner secondary |

### C8. eectuning MBus operational mentions

| URL | https://eectuning.org/forums/viewtopic.php?t=21704 (and related chip/J3 threads) |
| Notes | Community timing intuition: address settle ≈ 1 strobe, 2-byte response on 2 strobes — consistent with App. A machine-cycle view; not a substitute for Table A-6 numbers |
| Reliability | Anecdotal RE |

---

## D. Tertiary / encyclopedic

### D1. Wikipedia — *Intel 8061*

| URL | https://en.wikipedia.org/wiki/Intel_8061 |
| Reliability | **Tertiary** — generally consistent with Ford/Cloud on high-level architecture (M-Bus, HSI/HSO, 64K, reset 2000h, vectors 2010h); register-file size wording is slightly fuzzy (240-byte file vs 238 general + SP) |
| Use | Orientation, not cycle counts |

### D2. Wikipedia — *Intel MCS-96*

| URL | https://en.wikipedia.org/wiki/Intel_MCS-96 |
| Notes | History: MCS-96 originated as commercial derivative of 8061 |

### D3. Electronics StackExchange

| URL | https://electronics.stackexchange.com/questions/529043/why-is-the-8061-microcontroller-described-as-having-256-bytes-of-internal-memory |
| Notes | Discussion of “256 bytes RAM” vs register-file layout |

---

## E. Tools related to 8061 code

| Tool | Notes | Source |
|------|-------|--------|
| asm8061 / dis8061 | Win32 assembler/disassembler (C source) | kvitek.com |
| deec02a | Early EEC-IV ROM simulator for PC | kvitek.com |
| SAD | Modern disassembler for 8061/8065 bins | community / `SAD_core.h` |
| Binary Editor (BE) | Strategy/calibration editing | `research/10-sources/pdfs/` |

---

## F. Search attempts that did **not** yield a public Intel “8061 datasheet”

1. Web search for official Intel 8061 datasheet PDF — **no public Intel datasheet found** (8061 was a Ford-custom part; never a catalog MCS-96 SKU).
2. datasheetarchive / alldatasheet “intel 8061” — mostly MCS-96 packaging or unrelated hits.
3. Intel community forum dump questions — no datasheet released.
4. Therefore **all numerical timing and SFR maps in this corpus are from Ford documentation and community reconstruction**, not from an Intel 8061 data sheet.

---

## Recommended citation order for new claims

1. Ford pocket guide page (A/B/C/H/K section).
2. Full Architecture Manual PDF if pocket guide is silent.
3. eectch98 only when Ford docs silent; flag as community.
4. 8096 Intel docs only with explicit “8096, not verified on 8061” label.
5. Forum posts for observed binary/hardware behavior, with URL + date.
