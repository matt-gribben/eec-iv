# Sources — Instruction Set Topic

Access date for web resources unless noted: **2026-08-03**.

Reliability scale: **A** primary OEM / silicon designer · **B** careful community reverse-engineering with silicon checks · **C** secondary compilation · **D** anecdotal / unverified forum.

---

## Primary / near-primary

| ID | Title | Type | Location | Reliability | Notes |
|----|-------|------|----------|-------------|-------|
| F91 | *EEC-IV Custom Integrated Circuits Pocket Reference Guide*, January 1991, First Edition | Ford OEM pocket book (scanned) | Local: [`../10-sources/EEC_handbook.zip`](../10-sources/EEC_handbook.zip), extracted [`../10-sources/EEC-IV_hbook/`](../10-sources/EEC-IV_hbook/); also OpenEEC-Project/Useful-Docs | **A** | **Best public ISA authority.** Opcode map C13, instruction summary C4–C10, formats C14, PSW A6/B9, vectors A6/B8, timing tables. Prefaces list parent manuals (Software Manual, Architecture & Hardware Reference, Cross-Assembler UG). |
| EC98 | Tom Cloud (compiler), *Technical Notes on the EEC-IV MCU*, rev ~1998 | Community technical compilation | http://www.auto-diagnostics.info/pdf/ford_eectch98.pdf · local [`../10-sources/eectch98.pdf`](../10-sources/eectch98.pdf) | **B–C** | Opcode rename tables 9–12, interrupt vectors table 13, register map table 14, memory map. Disclaimer: not guaranteed. Excellent historical synthesis of 1990s listserv work. |
| OPDOC | *8065 Opcodes – adapted from 8096 Table* | Community opcode grid | OpenEEC `8061_opcodes.doc` · local [`../10-sources/8061_opcodes.txt`](../10-sources/8061_opcodes.txt) | **B** | Compact map; notes on signed mul/div FE, ALT stack, 4 RAM banks, 16 ROM banks. Aligns with F91. |
| SAD413 | tvrfan, *EEC-IV-disassembler* (SAD) v4.13 source | Disassembler implementation | https://github.com/tvrfan/EEC-IV-disassembler · local extracts `SAD_Core.cpp`, `SAD_core.h` in [`../10-sources/`](../10-sources/) | **B** | Machine-usable `opcind[256]`, `opctbl[]`, prefix handling, 8065 bank model comments. De-facto community decoder standard. |
| W8061 | Wikipedia: *Intel 8061* | Encyclopedia | https://en.wikipedia.org/wiki/Intel_8061 | **C** | Useful overview (M-Bus, HSI/HSO, 8065 banks, vectors). Cross-check against F91 before trusting numbers. |

## Intel MCS-96 (contextual — not authoritative for 806x differences)

| ID | Title | Type | Location | Reliability | Notes |
|----|-------|------|----------|-------------|-------|
| AP248 | Ira Horden, *Using The 8096*, AP-248, Order 270061-002, Sep 1987 | Intel app note | https://www.njohnson.co.uk/pdf/Roland/Using8096.pdf · partial local copy | **B** (for 8096) | Addressing modes, assembly, interrupts, HSI/HSO examples. **Reset vector and some opcodes differ from 8061.** |
| I91 | *1991 Intel 16-Bit Embedded Controller Handbook* | Databook | bitsavers: `1991_Intel_16-Bit_Embedded_Controller_Handbook.pdf` | **B** (MCS-96) | Instruction summary, state times, PSW for 8X9X. Use for microarchitecture only. |
| C196UG | *80C196KB User’s Guide* etc. | Intel | various / syndex PDF mirrors | **B** | Later CHMOS MCS-96; instruction superset notes; state time = 2 clocks (differs from NMOS 8096/8061’s 3-clock state). |

## Community discussion

| ID | Title | Type | Location | Reliability | Notes |
|----|-------|------|----------|-------------|-------|
| EET23036 | “I've got the EEC Software Manual and Custom IC…” | Forum | https://eectuning.org/forums/viewtopic.php?t=23036 | **B–C** | Mentions Ford handbook, 4 register banks, SAD; some silicon odd-address suspicions. |
| EET23292 | “first steps – Disassembly walkthrough” | Forum | https://eectuning.org/forums/viewtopic.php?t=23292 | **C** | SAD usage. |
| PCM8454 | SAD byte definition thread | Forum | https://pcmhacking.net/forums/viewtopic.php?t=8454 | **C** | EEC-V / SAD directives. |
| OPENEEC | OpenEEC-Project Useful-Docs | Doc mirror | https://github.com/OpenEEC-Project/Useful-Docs | **B** (curation) | Hosts F91 handbook zip, eectch98, opcode doc; larger PDFs often Git LFS (not raw-downloadable without LFS). |

## OEM documents cited but not fully obtained this pass

| ID | Title | Status |
|----|-------|--------|
| SWMAN | *EEC-IV Software Manual* (490 pp.) | In git as two parts, rebuilt by `../10-sources/join-large-files.sh` (`../10-sources/LARGE-FILES.md`; from OpenEEC Useful-Docs). Its ScanSnap OCR layer extracts with `pdftotext -layout`; read the page image where OCR drops symbols (Table 10-4 lost its character column). Ch. 3: each instruction's Assembler Format with source and machine-code examples; ch. 10: the cross-assembler |
| ARCHREF | *EEC-IV Custom Integrated Circuits Architecture and Hardware Reference Manual* | Same — LFS |
| XASM | *8061/8065 Cross-Assembler User’s Guide* (EC4RMA V1.5/V1.6, CAESD) | Not public (searched 2026-11-28). SWMAN ch. 10 summarises it: pseudo-op list, characters, source format. Only the pseudo-ops' detailed semantics are missing |
| SAE820900 | Hagen & Wilkie, “EEC-IV Tomorrow’s Electronic Engine Controls Today,” SAE 820900 | Cited in EC98; not downloaded this pass |

---

## How sources were used

| Claim class | Preferred source |
|-------------|------------------|
| Opcode values, mnemonics, flag matrices, state times | **F91** |
| 8096↔806x rename table, A9L-oriented maps | **EC98** |
| Decoder edge cases, bank address packing | **SAD413** |
| M-Bus / product history narrative | **W8061**, EC98 |
| Microarchitectural queue / RALU description | Intel MCS-96 handbooks |

---

## Local archive inventory (`research/10-sources/`)

| File | Contents |
|------|----------|
| `eectch98.pdf` | EC98 full PDF (~1.2 MB) |
| `EEC_handbook.zip` | F91 page scans |
| `EEC-IV_hbook/*.jpg` | Extracted scans |
| `8061_opcodes.doc` / `.txt` | OPDOC |
| `SAD_Core.cpp`, `SAD_core.h` | SAD 4.13 decoder tables |
| `Using8096.pdf` | AP248 (TOC-heavy extract; full app note is longer) |

**Failed this pass:** OpenEEC Git LFS PDFs (`EEC-IV Software Manual.pdf`, `8096_user_manual.pdf`, `MCS96.pdf`, architecture reference) — only LFS pointer stubs retrieved via raw.githubusercontent.com.
