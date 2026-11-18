# 01 — Ford EEC-IV System Architecture

**Topic ID:** `eec-iv-architecture`  
**Depth:** deep  
**Last updated:** 2026-08-03  
**Status:** research notes populated from primary/secondary sources

## Purpose

Document the overall Ford Electronic Engine Control IV (EEC-IV) system architecture as used in production vehicles: module families, processor variants (8061 / 8065), memory hierarchy, sensors/actuators, power stages, ignition companions (TFI / EDIS), strategy vs calibration separation, keep-alive memory, watchdog/LOS, diagnostics context, and production usage. This folder is the system-level entry point for the corpus aimed at diagnostics and eventually an 8061/8065 emulator that can run genuine ROM dumps.

## Key questions this area answers

- What are the major functional blocks of an EEC-IV ECU/PCM?
- How does the module interact with vehicle power, sensors, and actuators?
- How do 8061 (single-bank) and 8065 (multi-bank) modules differ at system level?
- What is strategy vs calibration, and how is that represented in binaries?
- What memory types exist (ROM / EPROM / OTP / KAM / external RAM), and how is KAM powered?
- How do HSI/HSO, ADC, watchdog, and power drivers map to real-time engine control?
- What production vehicles used which families, and how did modules evolve 1983–mid-1990s?
- What must an emulator model for cycle-accurate I/O and side effects?

## Files in this folder

| File | Contents |
|------|----------|
| [technical-notes.md](./technical-notes.md) | **Main deliverable** — deep multi-section architecture notes (FACT / INFERENCE / UNKNOWN labeled) |
| [strategy-vs-calibration.md](./strategy-vs-calibration.md) | Strategy vs calibration system overview; links to deep structure notes |
| [tables.md](./tables.md) | Memory maps, register maps, interrupt vectors, pinouts, I/O inventories |
| [sources.md](./sources.md) | Bibliography with URLs, access dates, reliability notes |
| [open-questions.md](./open-questions.md) | Unknowns, conflicts, next verification steps |
| [README.md](./README.md) | This navigation page |

## Related corpus folders

| Path | Relationship |
|------|----------------|
| [../02-processors/8061/](../02-processors/8061/) | 8061 core detail |
| [../02-processors/8065/](../02-processors/8065/) | 8065 multi-bank / enhanced I/O |
| [../02-processors/8096/](../02-processors/8096/) | Commercial MCS-96 cousin (reference ISA) |
| [../03-instruction-set/](../03-instruction-set/) | Opcode map, addressing, 8061 vs 8096 deltas |
| [../04-memory-map/](../04-memory-map/) | External map, banks, KAM, J3 override |
| [../05-hardware-io/](../05-hardware-io/) | HSI/HSO/ADC/power drivers pin-level |
| [../06-diagnostics/](../06-diagnostics/) | KOEO / KOER / continuous / STO-MIL / DCL |
| [../07-tools-and-community/](../07-tools-and-community/) | eectuning, Binary Editor, Moates, J3 chips |
| [../08-emulator-notes/](../08-emulator-notes/) | Emulator design constraints from architecture |
| [../09-calibrations/](../09-calibrations/) | Catch codes (A9L, etc.), strategy names (GUFB) |
| [../10-sources/](../10-sources/) | Saved PDFs (`ford_eectch98.pdf`, etc.) |
| [../00-index/](../00-index/) | Glossary, cross-reference, source catalog |

## Research method notes

Primary synthesis relies on:

1. Tom Cloud *Technical Notes on the EEC-IV MCU* (1997 / 1998 revisions) — community reverse-engineering compilation with chip-level detail.
2. Wikipedia / secondary summaries of Ford EEC and Intel 8061 (use with caution; EEC-IV section poorly cited).
3. Binary Editor / eectuning community documentation of strategy vs calibration.
4. Intel MCS-96 literature for commercial 8096 timing/peripheral analogies (not identical to 8061).
5. Production service concepts: KAPWR, TFI/PIP/SPOUT, KOEO/KOER.

SAE paper **820900** (“EEC-IV Tomorrow’s Electronic Engine Controls Today”, Hagen & Wilkie, Ford, 1982; DOI [10.4271/820900](https://doi.org/10.4271/820900)) is the authoritative OEM design paper. **Full PDF is still not in-corpus** (paywall; 2026-08-03 pass recovered **abstract + metadata only**). Do not treat Cloud’s design-goal bullet list as a 820900 transcript — Cloud lacked a copy in 1997. See [sources.md](./sources.md) S3 and [technical-notes.md](./technical-notes.md) §2.2.1.

## Emulator relevance (one-line)

Any genuine-ROM emulator must implement: M-Bus burst memory semantics (or equivalent memory-image view), HSI FIFO + HSO CAM timing against the master I/O timer, 10-bit multi-channel ADC, 8-channel priority interrupts at `0x2010`–`0x201F`, watchdog + LOS path, KAPWR-backed KAM, and (for 8065) bank-select opcodes and larger register file.
