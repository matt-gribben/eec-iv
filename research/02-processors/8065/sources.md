# Sources — Intel 8065 / later EEC-IV processors

**Research date:** 2026-08-03  
**Topic:** `intel-8065`

Reliability scale: **A** primary manufacturer docs · **B** long-form RE / peer technical · **C** community wiki/forum consensus · **D** secondary encyclopedic · **E** anecdotal.

---

## Local archives (this repo)

| Path | What | Access | Reliability |
|------|------|--------|-------------|
| [../../10-sources/8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf](../../10-sources/8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf) | Ford Electronics Division **EEC-IV Custom Integrated Circuits Architecture and Hardware Reference** — 534 pages, ScanSnap scan; includes full **Chapter 6 8063 & 8065** | Downloaded 2026-08-03 from OpenEEC-Project/Useful-Docs | **A** |
| [../../10-sources/8065/EEC-IV-Software-Manual.pdf](../../10-sources/8065/EEC-IV-Software-Manual.pdf) | Ford **EEC-IV Software Manual** — 490 pages; 8065 opcodes, prefixes, dual-stack, bank ops | Downloaded 2026-08-03 from OpenEEC-Project/Useful-Docs | **A** |
| [../../10-sources/8065/eectch98-Tom-Cloud.pdf](../../10-sources/8065/eectch98-Tom-Cloud.pdf) | Tom Cloud *Technical Notes on the EEC-IV MCU* (1998 FrameMaker compilation) | From auto-diagnostics.info | **B** (secondary compilation; opcode tables useful) |
| [../../10-sources/8065/eectec10-Tom-Cloud-1997.pdf](../../10-sources/8065/eectec10-Tom-Cloud-1997.pdf) | Earlier Cloud notes (1997) | auto-diagnostics.info | **B** |

**Note:** Ford PDFs are image-based scans; text used here was extracted via `pdftotext` OCR-quality layer. Prefer visual PDF for tables with critical bit numbers.

**Upstream host:** https://github.com/OpenEEC-Project/Useful-Docs  

---

## Primary / manufacturer-class

| Title | URL / ID | Date | Reliability | Notes |
|-------|----------|------|-------------|-------|
| EEC-IV Custom IC Architecture and Hardware Reference | OpenEEC Useful-Docs (local copy above) | Ford internal (scan 2020) | **A** | Authoritative 8065 architecture |
| EEC-IV Software Manual | OpenEEC Useful-Docs (local copy above) | Ford internal | **A** | Authoritative ISA / banking software view |
| SAE 820900 *EEC-IV Tomorrow’s Electronic Engine Controls Today* | Hagen & Wilkie, Ford; SAE | 1982 | **A** | Design goals of original EEC-IV/8061 era; not 8065-specific |
| Intel MCS-96 user literature (e.g. AP-248 Using the 8096) | Intel historical | 1980s | **B** for ALU ops only | Bus/I/O **not** transferable to 806x |

---

## Encyclopedic / overview

| Title | URL | Accessed | Reliability | Notes |
|-------|-----|----------|-------------|-------|
| Wikipedia *Intel 8061* | https://en.wikipedia.org/wiki/Intel_8061 | 2026-08-03 | **D** | Good 8065 derivative summary (1MB, banks, 40 IRQs); cite Ford manuals instead when possible |
| Wikipedia *Ford EEC* | https://en.wikipedia.org/wiki/Ford_EEC | 2026-08-03 | **D** | EEC-V § on 8065 (speed, memory, I/O); EEC-IV § lightly sourced |
| chipsetc.com *Computer chips inside the car* | https://www.chipsetc.com/computer-chips-inside-the-car.html | 2026-08-03 | **E/C** | Dual 8065 in 1994 EEC-IV claim — **unverified** |

---

## Community RE / tools

| Title | URL | Accessed | Reliability | Notes |
|-------|-----|----------|-------------|-------|
| Tom Cloud EEC-IV technical notes (web) | http://www.auto-diagnostics.info/pdf/ford_eectch98.pdf | 2026-08-03 | **B** | Opcode difference table 8061/8065 |
| OpenEEC-Project org | https://github.com/orgs/OpenEEC-Project/repositories | 2026-08-03 | **B** | SAD806x, Ghidra-EEC-806x, docs, BIN tests |
| SAD 8061–8065 disassembler discussions | eectuning.org (SAD update threads) | 2026-08-03 | **C** | Multi-bank, Step D flags |
| eectuning: EEC Software Manual thread | https://eectuning.org/forums/viewtopic.php?t=23036 | 2026-08-03 (snippets) | **C** | SFR/RAM bank ranges; Step D odd-word hypothesis |
| eectuning: EEC Primer (DUCE) | https://eectuning.org/forums/viewtopic.php?t=22559 | snippets | **C** | DUCE = Duty Cycle Expander; banking “rushed” comment |
| eectuning: Historic EEC-V | https://eectuning.org/forums/viewtopic.php?t=23493 | snippets | **C** | Bank program memory locations |
| BeagleBoard: PRU MBus ROM emulate | https://forum.beagleboard.org/t/bbb-prus-to-emulate-the-rom-of-fords-intel-8061-5-microcontrollers/453 | 2026-08-03 | **C** | Clock 12–24 MHz; MBus @ 1/3 clock |
| pcmhacking.net EEC-IV/V hardware | https://pcmhacking.net/forums/viewtopic.php?t=9340 | snippets | **C** | CART/DUCE/RAM notes |
| fordmods *Intel Inside!* | https://www.fordmods.com/post540751.html | 2026-08-03 | **E** | 8061 vs 8065 = IV vs V shorthand |
| Ford acronyms list (UCD wiki PDF) | https://wiki.ucdsys.org/…/ford_acronyms_list.pdf | 2026-08-03 | **C** | “8065, DARC, DUCE” integrated controller |

---

## Search log (method compliance)

Distinct web searches run for this topic (≥15):

1. Intel 8065 EEC-IV processor  
2. Intel 8061 vs 8065 differences Ford ECU  
3. "8065" OR "8061" EEC-IV CPU architecture memory  
4. Intel 8065 register banks memory controller 1MB EEC-V  
5. site:eectuning.org 8065 bank memory map  
6. "8065" EEC-V HSI HSO interrupt OR pinout OR datasheet  
7. SAD806x 8061 8065 disassembler bank switching  
8. openEEC github 8065 CPU core basics Ford  
9. "8065" "memory bank" OR "code bank" OR "register bank" Ford EEC  
10. "8065" "ROMBANK" OR "BANK0" OR "RETEI" EEC  
11. Ford Microelectronics 8065 EPIC CMOS EEC-V  
12. "step D" 8065 OR "8065" pocket reference EEC  
13. site:github.com 8065 EEC SAD OR openEEC  
14. "8065" "code bank" OR "data bank" OR "ROM bank" EEC-V  
15. site:forum.beagleboard.org 8061 8065 emulate ROM  
16. "DUCE" OR "DARC" 8065 EEC-V PWM  
17. 8065 clock frequency MHz EEC-V processor speed  
18. "8065" "register file" 0020 OR 03FF OR "BANK0"  
19. "8065" "ALT" OR "SCALLALT" OR "CALLALT" OR "ROMBANK"  
20. 8065 "memory expansion" OR "I/O status" bank select  

Primary pages opened / PDFs fetched: Wikipedia 8061 & Ford EEC; auto-diagnostics Cloud PDFs; OpenEEC Useful-Docs; BeagleBoard PRU thread; Ford Hardware + Software manuals (full download + OCR extract).

---

## How to re-verify

1. Open local Ford Hardware PDF Chapter 6 (bookmarks: *8065 Architecture*, *Accessing RAM Banks*, *Memory Expansion*).  
2. ~~Re-OCR or manually transcribe **Table 6-6**~~ — **done 2026-08-03** (page image of manual p. 6-18 / PDF ~p.150).  
3. ~~Interrupt vector table §6-5.15 Table 6-20~~ — **done 2026-08-03** (manual p. 6-77 / PDF ~p.209) → `tables.md` §5b. Still cross-check against a multi-bank EEC-V BIN (SAD).  
4. Finish dual-map **Table 6-5** (many R≠W aliases; Memory Bank Select @ `0011` byte vs HSO pend high word).  
5. Confirm module crystal on a physical EEC-V PCB. The ROMs already give 18 MHz for P3M, CCAQA, CDAN4, CDAN6, CQAB1 and 15-20 MHz for RZASA, NGIC9 ([io-timing.md](../../05-hardware-io/io-timing.md) §1.3.1); a PCB settles RZASA and NGIC9.

## Gap-fill log (Table 6-6 + 40-vector map, 2026-08-03)

| Method | Result |
|--------|--------|
| Local Hardware PDF `pdftotext` | Table headers found; table **bodies empty** in OCR layer |
| `pdftoppm` render p.150 (Table 6-6) + p.209 (Table 6-20) | Full visual transcription into `tables.md` |
| Software Manual ROMBANK pages | Confirmed `10 nn`, +4 states, branch bank-update rules |
| Web: eectuning t=22559 | Snippet: each bank needs vectors `0xK2010`–`0xK205F` — matches Ford |
| Web: eectuning t=23036 / t=23493 | Snippets only (forum body often blocked); Step D / historic EEC-V bank notes already in open-questions |
| Public Intel 8065 datasheet | None (Ford proprietary) |  
