# Intel 8065 / later EEC-IV–class processors

## Purpose

Primary research notes on the **Intel/Ford 8065** microcontroller and related later EEC-IV–family cores (including the unreleased **8063**), with emphasis on what an emulator must implement **beyond** a correct 8061 model.

The 8065 is the production CPU for most **EEC-V** powertrain modules and some late / special EEC-IV–class modules. It is a CMOS derivative of the 8061 with:

- expanded on-chip register RAM (banked)
- memory expansion to 256 KB / 1 MB via bank select
- ~40 interrupt sources
- extensively redesigned HSO / timers
- dual-stack support
- new opcodes (`BANK*n*`, `ROMBANK`, `RETEI`, `ALT` postfix)
- companion peripherals (DUCE, DARC/EBC, CART, larger custom memories)

## Status

| Area | Depth | Notes |
|------|-------|-------|
| Architecture vs 8061 | Deep | From Ford *Custom IC Architecture* + Software Manual OCR |
| ISA deltas | Deep | Opcode tables + prefix/ALT rules |
| Memory model | Deep | Banks, SFRs, pilot map, KAM |
| HSI/HSO/ADC/IRQ | Deep | Feature tables; some SFR bit numbers OCR-noisy |
| Pin/package | Medium | 68-lead only; not 8061 pin-compatible |
| Errata / steppings | Medium | Step D odd-word bank access hypothesis (community) |
| Full electrical timing | Partial | Numbers in manuals; not fully re-tabulated here |
| Dual-CPU 8065 modules | Thin | Chipsetc claim — verify |

## Navigation (this folder)

| File | Contents |
|------|----------|
| [technical-notes.md](technical-notes.md) | Main deep writeup |
| [tables.md](tables.md) | Opcode, memory map, register, feature comparison tables |
| [emulator-deltas.md](emulator-deltas.md) | Checklist: 8065-only requirements for a ROM-capable emulator |
| [sources.md](sources.md) | Bibliography + local PDF inventory |
| [open-questions.md](open-questions.md) | Conflicts, unknowns, next verification steps |

## Sibling research

- [../8061/](../8061/) — baseline EEC-IV core
- [../8096/](../8096/) — commercial MCS-96 relative (bus/I/O differ)
- [../../03-instruction-set/](../../03-instruction-set/)
- [../../04-memory-map/](../../04-memory-map/)
- [../../05-hardware-io/](../../05-hardware-io/)
- [../../08-emulator-notes/](../../08-emulator-notes/)
- Local primary PDFs: [../../10-sources/8065/](../../10-sources/8065/)

## Quick facts (FACT, Ford hardware manual)

| Item | 8061 | 8065 |
|------|------|------|
| Process | HMOS | HCMOS III (CMOS) |
| Package | 40-pin DIP and/or 68-lead | **68-lead only** |
| Max clock (manual table) | ~15–18 MHz class | **20 MHz** (table); community often cites **24 MHz** EEC-V |
| On-board register RAM | 240 B (typ. description) | **992 B** in 4 banks |
| SFRs | 18 (8061 map) | **~37** (expanded map to `0x0023`) |
| Interrupts | 8, 2-level priority | **40**, single-level HW priority (SW can structure) |
| External address | 64 KB | 64 KB; **256 KB** w/ bank outs; **1 MB** w/ external 4→16 decoder |
| HSO CAM slots | 12 | **30** (+ 4 event counters) |
| HSI FIFO | 11 deep | **15** deep |
| A/D | multichannel 10-bit | **16 ch**, dual start mode (imm + HSO-timed), sample/hold |
| Stack | one SP @ `0x0010` | **SP + ASP** @ `0x0020` / `0x0022`; `ALT` postfix |

## Reliability note

The definitive sources are Ford Electronics Division **EEC-IV Custom Integrated Circuits Architecture and Hardware Reference** and **EEC-IV Software Manual** (scanned copies in `research/10-sources/8065/`). Wikipedia and Tom Cloud notes are useful but secondary and sometimes conflate 8061/8063/8065 or EEC-IV/V.
