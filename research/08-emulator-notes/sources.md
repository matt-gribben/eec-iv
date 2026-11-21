# Sources — Emulator Design Bibliography

Access date for all web sources unless noted: **2026-08-03**.

Reliability scale: **A** primary/official · **B** community reverse-engineering with cross-checks · **C** secondary summary · **D** anecdotal / needs verification.

---

## Primary / near-primary technical documents

| ID | Title | Org / author | Year | Location | Reliability | Notes for emulator |
|----|-------|--------------|------|----------|-------------|--------------------|
| S1 | Technical Notes on The EEC-IV MCU (eectch98) | Tom Cloud (compiler) | 1998 | [auto-diagnostics.info PDF](https://www.auto-diagnostics.info/pdf/ford_eectch98.pdf); local `../10-sources/ford_eectch98.pdf`, `../10-sources/pdfs/ford_eectch98_cloud_1998.pdf` | **B** | Best single public compilation: memory map, opcodes, interrupt vectors, register map, HSI/HSO architecture, J3, A9L focus. **Not Ford official**; explicit accuracy disclaimer. |
| S2 | Technical Notes on The EEC-IV MCU (eectec10) | Tom Cloud | 1997-11-20 | [auto-diagnostics.info PDF](https://www.auto-diagnostics.info/pdf/ford_eectec10.pdf); local `../10-sources/ford_eectec10.pdf` | **B** | Earlier shorter edition; same lineage as S1. Useful for cross-check. |
| S3 | EEC-IV Custom Integrated Circuits Architecture and Hardware Reference | Ford (internal, leaked/scanned) | — | OpenEEC-Project Useful-Docs; full local `../10-sources/8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf` (534 pp); also `../10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf` | **A** | **Critical primary.** Appendix A MBus Operations extracted 2026-08-03 into `../02-processors/8061/` (modes, AC tables). Stub path `EEC-IV_Custom_IC_Architecture.pdf` is placeholder only. |
| S4 | EEC-IV Software Manual | Ford | — | OpenEEC-Project Useful-Docs; local stub | **A** when full | Strategy/software architecture; interrupt handling, memory model from software view. |
| S5 | EEC-IV Calibration Console And DAC Module Course Text | Ford | 1988 | OpenEEC-Project Useful-Docs | **A** | Engineering/calibration console address windows (0x1000, 0xC000, etc.). |
| S6 | SAE 820900 — EEC-IV Tomorrow's Electronic Engine Controls Today | Hagen & Wilkie, Ford | 1982 | [SAE](https://www.sae.org/gsdownload/?prodCd=820900) (paywall) | **A** | Design goals: HSI/HSO, register file, custom CPU/memory pair. Cited heavily by S1. |
| S7 | SAE 910253 — Ford Races Its EEC-IV… | Clark et al. | 1991 | [SAE](http://papers.sae.org/910253/) | **A** | Race EEC-IV variants; less emulator-critical. |
| S8 | MCS-96 / 8096 literature (AP-248 Using the 8096, handbooks) | Intel | 1980s–90s | bitsavers, OpenEEC Useful-Docs `8096_user_manual.pdf`, `MCS96.pdf` | **A** (for 8096) | Instruction semantics, state times, peripheral concepts. **Must not assume pinout, SFR map, or bus match 8061.** |

---

## Encyclopedic / overview

| ID | Title | URL | Reliability | Notes |
|----|-------|-----|-------------|-------|
| S9 | Wikipedia: Intel 8061 | https://en.wikipedia.org/wiki/Intel_8061 | **C** | Strong summary of M-Bus, address map, HSI/HSO, 8065 differences; sources thin — treat as index into S1/S3/S8. |
| S10 | Wikipedia: Intel MCS-96 | https://en.wikipedia.org/wiki/Intel_MCS-96 | **C** | History: MCS-96 commercialized *from* 8061; peripheral differences called out. |
| S11 | Wikipedia: Ford EEC | https://en.wikipedia.org/wiki/Ford_EEC | **C** | EEC-IV/V product history, 8061/8065 positioning, MBUS note. EEC-IV section lightly sourced. |
| S12 | HandWiki: Intel 8061 | https://www.handwiki.org/wiki/Engineering:Intel_8061 | **C** | Mirrors Wikipedia material. |

---

## Community tools & reverse engineering

| ID | Title | URL | Reliability | Notes |
|----|-------|-----|-------------|-------|
| S13 | tvrfan / EEC-IV-disassembler (SAD) | https://github.com/tvrfan/EEC-IV-disassembler | **B** | Semi-automatic disassembler for 8061/8065 bins; authoritative community ISA understanding in source + docs. |
| S14 | OpenEEC-Project / Useful-Docs | https://github.com/OpenEEC-Project/Useful-Docs | **B** | Aggregates S1–S5, opcode doc, MCS-96 PDFs. |
| S15 | OpenEEC-Project / Ghidra-EEC-806x | https://github.com/OpenEEC-Project/Ghidra-EEC-806x | **B** | Ghidra SLEIGH processor module; useful cross-check of decode. |
| S16 | EECTuning.org (forums) | https://eectuning.org/forums/ | **B/D** | Banking, interrupts, HSI/HSO, historical simulator threads. Individual posts vary; prefer multi-poster consensus. |
| S17 | “Simulation of the EEC” thread | https://eectuning.org/forums/viewtopic.php?t=7916 (2007) | **B** (historical) | Prior 8061 simulation work; claims mature 8061 core. Details need archival recovery (forum fetch may fail). |
| S18 | BBB PRUs to emulate ROM of 8061/5 | https://forum.beagleboard.org/t/bbb-prus-to-emulate-the-rom-of-fords-intel-8061-5-microcontrollers/453 | **B** | Chris Grey (EECTuning admin): M-Bus as 8-bit, clock 12–24 MHz, bus ~1/3 processor clock; hardware PROM-emulation approach (complementary to software CPU emulator). |
| S19 | StackExchange: 8061 256-byte internal memory | https://electronics.stackexchange.com/questions/529043/… | **B** | Clarifies register-file vs “RAM” wording in S1. |
| S20 | pcmhacking / efilive forum threads on 8061 disassembly | various | **D** | Tooling discussion; little architectural novelty. |

---

## Local corpus files (this repo)

| Path | Contents |
|------|----------|
| `../10-sources/ford_eectch98.pdf` | Full eectch98 (S1) |
| `../10-sources/ford_eectec10.pdf` | Full eectec10 (S2) |
| `../10-sources/pdfs/ford_eectch98_cloud_1998.pdf` | Dated Cloud 1998 copy |
| `../10-sources/8061_opcodes.txt` / `.doc` | Opcode map adapted for 8065 |
| `../10-sources/EEC-IV_Custom_IC_Architecture.pdf` | Full Architecture Manual; gitignored, kept locally ([`../10-sources/LARGE-FILES.md`](../10-sources/LARGE-FILES.md)) |
| `../10-sources/EEC-IV_Software_Manual.pdf` | Full Software Manual; gitignored, kept locally (`LARGE-FILES.md`) |
| `../10-sources/MCS96.pdf`, `8096_user_manual.pdf` | Full files (2026-11-21): 20 pp. scan; the 8XC196Kx/Jx family user's manual, 651 pp. |

---

## Sources still needed (not yet obtained or incomplete)

1. Full readable **EEC-IV Custom IC Architecture** PDF (S3) — primary for M-Bus cycles and memory device register behavior.
2. Full **EEC-IV Software Manual** (S4).
3. **SAE 820900** text (S6).
4. Intel **8096 instruction timing tables** (state times per addressing mode) for baseline; still need 8061-specific deltas.
5. Archived content of EECTuning **simulator thread** (S17) and any released sim binaries/source.
6. Confirmed **8065 interrupt vector table** (40 channels) from primary docs or multi-bin RE.
7. **Golden hardware traces** (logic analyzer M-Bus + timer) — none found public.

---

## Citation practice in this folder

Inline notes use `S#` IDs. Prefer FACT citations to S1–S8 and tool sources S13–S15 over Wikipedia alone.
