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
| Full electrical timing | Deep | Re-tabulated in [io-timing.md](../../05-hardware-io/io-timing.md) (on-chip I/O, expander Table 6-15, MBus Tables A-5..A-8) |
| Dual-CPU 8065 modules | Thin | Chipsetc claim — verify |

## Navigation (this folder)

| File | Contents |
|------|----------|
| [../../05-hardware-io/io-timing.md](../../05-hardware-io/io-timing.md) | **Port and timing reference** (8061 and 8065 side by side): 24-bit and alternate timers, 30-slot HSO CAM with auto/manual load and event counters, HSI edge/mode and 15-deep FIFO, A/D arbitration, 40 interrupts, watchdog, expander port, reset values, MBus AC timing at 20 MHz, emulator gaps |
| [technical-notes.md](technical-notes.md) | Main deep writeup |
| [tables.md](tables.md) | Opcode, memory map, register, feature comparison tables |
| [emulator-deltas.md](emulator-deltas.md) | Checklist: 8065-only requirements for a ROM-capable emulator |
| [sources.md](sources.md) | Bibliography + local PDF inventory |
| [open-questions.md](open-questions.md) | Conflicts, unknowns, next verification steps |
| [v2-groundwork/](v2-groundwork/README.md) | **ROM traces of interrupt, timer and HSO use** in every public EEC-V family and P3M (2026-11-22): per-family notes and claim tables, a 40-priority live-vector matrix, mask sites, HSO command use, watchdog sites and the V2 emulator oracle |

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
| Max clock (manual table) | 5–18 MHz (images built for 12, 15 or 18) | 7.5–**20 MHz** (FACT, Table 1-2, 6-3, A-8); the community **24 MHz** EEC-V figure is CONFLICT C21 in [io-timing.md](../../05-hardware-io/io-timing.md#10-conflicts) |
| On-board register RAM | 240 B (typ. description) | **992 B** in 4 banks |
| SFRs | 18 (8061 map) | **~37** (expanded map to `0x0023`) |
| Interrupts | 8, 2-level priority | **40**, single-level HW priority (SW can structure) |
| External address | 64 KB | 64 KB; **256 KB** w/ bank outs; **1 MB** w/ external 4→16 decoder |
| Master I/O timer | 16-bit, 12 states/tick | **24-bit, 32 states/tick**, no overflow interrupt; + 16-bit alternate timer |
| HSO CAM slots | 12 | 32-slot CAM: **30 command slots** (#0-#29), of which #26-#29 can be event counters instead; #30 alternate timer, #31 master timer |
| HSI FIFO | 11 deep + holding | **15** deep + holding; one capture per 32 states |
| A/D | 13 ch 10-bit, 176 states | **16 ch**, dual start mode (imm + HSO-timed), sample/hold, **174 states** (the Table 1-2 "8.7 µs" is resolved as 174 crystal periods) |
| Watchdog | 46,080-49,152 states, always on | **122,880-131,072 states**, off until the first write to 0x05 |
| Stack | one SP @ `0x0010` | **SP + ASP** @ `0x0020` / `0x0022`; `ALT` postfix |

## Reliability note

The definitive sources are Ford Electronics Division **EEC-IV Custom Integrated Circuits Architecture and Hardware Reference** and **EEC-IV Software Manual** (scanned copies in `research/10-sources/8065/`). Wikipedia and Tom Cloud notes are useful but secondary and sometimes conflate 8061/8063/8065 or EEC-IV/V.
