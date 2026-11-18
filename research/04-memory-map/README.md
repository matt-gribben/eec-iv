# 04 — EEC-IV Memory Map and Hardware Registers

## Purpose

Document the **8061/8065 address space** as used in Ford EEC-IV modules: on-chip register file and special function registers (SFRs), external RAM, Keep-Alive Memory (KAM), program/strategy ROM, calibration data regions, development console windows, interrupt vectors, banking (8065), and later flash/EEPROM.

This folder supports reverse engineering of genuine ROM dumps and design of a cycle-aware 8061/8065 emulator.

## Status

Deep research pass completed (primary sources: Tom Cloud technical notes 1997/1998, GUFB strategy book, Wikipedia EEC-IV hardware summary, Binary Editor / Moates community practice, MCS-96 family literature). Public **absolute table addresses are strategy-specific** (A9L/GUFB extensively documented; others vary).

## Key questions this area answers

- What lives at each region of the 64 KiB CPU address space?
- How do banks, mirrors, slave PCs, and external custom memory (8361/8763/81C61) attach?
- Where do **strategy** vs **calibration** data typically sit in a dump?
- What are the SFR side effects critical for emulation (HSI/HSO, A/D, watchdog, ports)?
- Where is KAM mapped, how is it qualified, and what adaptive data lives there?
- How do public A9L (GUFB) spark/fuel/injector table addresses map into ROM?

## Files in this folder

| File | Contents |
|------|----------|
| [technical-notes.md](technical-notes.md) | Main deep synthesis (architecture → map → SFR → KAM → dumps → emulator notes) |
| [tables.md](tables.md) | Memory maps, register lists, interrupt vectors, A9L address tables |
| [sources.md](sources.md) | Bibliography with URLs, access dates, reliability |
| [open-questions.md](open-questions.md) | Conflicts, unknowns, verification plan |
| [a9l-calibration-addresses.md](a9l-calibration-addresses.md) | A9L/GUFB public cal table/scalar addresses (emulator + RE convenience) |
| [kam-and-adaptive.md](kam-and-adaptive.md) | KAM layout, qualification, adaptive fuel/ISC cells |

## Related research

- [`../02-processors/8061/`](../02-processors/8061/) — 8061 core architecture
- [`../02-processors/8065/`](../02-processors/8065/) — banking / ROMBANK / larger address space
- [`../03-instruction-set/`](../03-instruction-set/) — opcodes, short vs long addressing
- [`../05-hardware-io/`](../05-hardware-io/) — HSI/HSO, ports, TFI/EDIS side effects
- [`../08-emulator-notes/`](../08-emulator-notes/) — implementation guidance
- [`../09-calibrations/`](../09-calibrations/) — dump examples (1GAA, 1GAB, BABY, …)
- [`../10-sources/`](../10-sources/) — local PDFs/text (Cloud, GUFB, BE help)

## Quick facts (FACT, multi-source)

- Unified 64 KiB program/data address space; first 256 bytes are the **on-chip register file** (includes SFRs at low addresses).
- Reset PC = **0x2000** (Cloud; commonly cited as bank 8 on banked systems).
- Interrupt vectors: **0x2010–0x201F** (8 vectors, 16-bit each).
- Typical development memory map places program ROM ~**0x2000–0xBFFF** (~40 KiB), cal/eng consoles, KAM near **0x0A00**, external RAM from **0x0100**.
- Strategy GUFB documents KAM qualification bytes at **0x0B80 / 0x0BC9 / 0x0BF6**.
- Custom multiplexed **MBUS** requires Ford memory chips (8361/8763 EPROM/MROM, 81C61/87C61 RAM-I/O); J3 service port can disable internal EPROM and substitute external image.
- 8065 adds **BANK0–3 / ROMBANK** opcodes for multi-bank images (EEC-V and late EEC-IV multi-bank); classic single-bank EEC-IV dumps are often ~56 KiB.

## Terminology (see also glossary)

- **Strategy** — control algorithms + memory map of parameters (e.g. GUFB, CBAZA).
- **Calibration** — numeric tables/scalars for a catch code (e.g. A9L); same strategy, different cal.
- **KAM** — Keep-Alive Memory; battery-backed via KAPWR; holds DTCs, adaptive cells.
- **HSI / HSO** — High-Speed Input / High-Speed Output co-processors (time-stamped I/O).
- **PAT** — in strategy docs often *parameter / table* naming convention used by calibrators; not a single fixed address.
