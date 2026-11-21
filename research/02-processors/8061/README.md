# Intel 8061 (MCS-96 family / EEC-IV CPU)

## Purpose

Deep technical reference for the **Intel 8061** microcontroller as used in Ford **EEC-IV** engine control modules. This folder supports reverse engineering of strategy ROMs and eventually building an **instruction-accurate 8061/8065 emulator** that can run genuine EEC-IV dumps.

## Status

| Item | Status |
|------|--------|
| Primary Ford pocket-guide extraction (SFR map, timing, HSI/HSO, A/D, PSW, interrupts, opcodes, pinouts) | Done (1991 *EEC-IV Custom Integrated Circuits Pocket Reference Guide*) |
| Architecture Manual HSO §5-3.8 (command encode + CAM match/fill/overflow) | Done 2026-08-03 — see [tables.md](tables.md) §7 |
| Tom Cloud / community synthesis (`eectch98`) | Done (cross-checked; conflicts labeled) |
| MCS-96 / 8096 commercial cousin comparison | Partial (useful for ISA shape; peripherals differ) |
| Full M-Bus electrical timing / wait-state model | **Appendix A extracted** (modes + AC tables); live J3 capture still open |
| Cycle-accurate microcode sequencing | Open |

## Files in this topic

| File | Contents |
|------|----------|
| [../../05-hardware-io/io-timing.md](../../05-hardware-io/io-timing.md) | **Port and timing reference** (8061 and 8065 side by side): timer, HSO, HSI, LSO, BIDI, A/D, interrupts, watchdog, reset/pause, MBus AC timing, crystal per image, per-strategy rates, emulator model |
| [technical-notes.md](technical-notes.md) | **Main deliverable** — architecture, buses, registers, peripherals, reset, timing, emulator notes |
| [tables.md](tables.md) | Pinouts, memory maps, SFR bitfields, interrupt vectors, opcode map excerpts, timing tables |
| [interrupt-vector.md](interrupt-vector.md) | 8061 interrupt model, vectors, priorities, entry/exit semantics |
| [pinout.md](pinout.md) | 68-pin PLCC/flatpack and package notes; J3 test-port mapping |
| [sources.md](sources.md) | Bibliography with reliability notes |
| [open-questions.md](open-questions.md) | Unknowns, conflicts, next verification steps |

## Quick facts (emulator-critical)

- **Architecture**: 16-bit RALU, **register-to-register** (no accumulator). Operates on on-chip register file + SFRs.
- **Address space**: flat **64 KiB** program/data. Reset PC = **`0x2000`**. Interrupt vectors at **`0x2010`–`0x201E`**.
- **On-chip RAM**: zero register `0000`–`0001`, SFRs `0002`–`000F`, stack pointer `0010`–`0011`, general register file **`0012`–`00FF`** (238 bytes). Marketing “256 bytes” includes SFR space.
- **Clock**: external crystal (5-18 MHz; images are built for 12, 15 or 18 MHz) ÷ 3 → one **machine state** (state time). At 15 MHz: **200 ns** / state. Master I/O timer ticks every **12** states (= **36**/f_xtal → **2.4 µs** @ 15 MHz). Crystal per image and every scaled figure: [io-timing.md §1](../../05-hardware-io/io-timing.md#1-crystal-machine-state-and-scaling).
- **Peripherals**: 8× HSI (11-deep FIFO + holding register = 12 events; one capture per 16 states), 10× HSO (12-slot CAM + hold; cmd = channel/S/T; ≥ 2 ticks lead), 13-channel 10-bit A/D (176 states, no sample-and-hold), 8× LSO, 2× bidirectional I/O (≤ 12 states write-to-pin), watchdog (reference 0x05 every 46,080-49,152 states), 8-source two-level interrupts (entry 21 states on-chip stack, 23 off-chip). Limits and sources: [io-timing.md §2](../../05-hardware-io/io-timing.md#2-summary-per-io-unit-8061-and-8065-side-by-side).
- **External bus**: **M-Bus** — 8-bit multiplexed, interruptible burst mode; companion ROMs (8361/876x) hold a **slave program counter**.
- **ISA**: MCS-96-like six addressing modes; 8061-specific **`RETI`** (`F1`); **no** 8096 `BR` / `RST` opcodes as such; **no** bank opcodes (`BANK0`–`BANK3` / `ROMBANK` are **8065**).
- **Second sources**: Toshiba (6126/6127), Motorola; slight timing differences reported on some Motorola 15/18 MHz parts.

## Navigation / related corpus

| Path | Relation |
|------|----------|
| [../8065/](../8065/) | CMOS successor with banked memory, expanded I/O, more interrupts |
| [../8096/](../8096/) | Commercial MCS-96 derivative of the 8061 core |
| [../../03-instruction-set/](../../03-instruction-set/) | Shared opcode / addressing work |
| [../../04-memory-map/](../../04-memory-map/) | External RAM/ROM/KAM maps in EEC modules |
| [../../05-hardware-io/](../../05-hardware-io/) | PIP/SPOUT, injectors, sensors, J3 |
| [../../08-emulator-notes/](../../08-emulator-notes/) | Emulator design notes |
| [../../10-sources/](../../10-sources/) | Local PDFs, pocket-guide scans, opcode tables |

## Source quality summary

1. **Highest credibility**: Ford *EEC-IV Custom Integrated Circuits Pocket Reference Guide* (January 1991, First Edition) — scans under `research/10-sources/EEC-IV_hbook/`.
2. **High (community synthesis)**: Tom Cloud *Technical Notes on the EEC-IV MCU* (`eectch98.pdf`) — useful but contains OCR/table errors; always re-check against Ford tables.
3. **Secondary**: Wikipedia MCS-96/8061 pages (derived from above + enthusiast lore); Intel AP-248 *Using the 8096* (ISA shape, **not** 8061 pinout/SFR map).
4. **Historical primary**: SAE 820900 (Hagen & Wilkie, 1982) — design goals; full text not yet extracted here.

## Emulator priority checklist

See [technical-notes.md § Emulator relevance](technical-notes.md#emulator-relevance) and [open-questions.md](open-questions.md).
