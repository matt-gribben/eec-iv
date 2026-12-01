# 08 — Emulator Notes

**Topic ID:** `emulator-design`  
**Status:** Research complete; the emulator built from it is in [`../../emulator`](../../emulator/README.md) (Rust; status table there)  
**Last updated:** 2026-11-21  
**Depth:** deep

## Purpose

Design and implementation notes for an **8061/8065-oriented EEC-IV emulator** capable of running genuine Ford EEC-IV (and banked EEC-V 8065) ROM dumps. This folder specifies what to build; it does **not** contain emulator source. The source is in [`../../emulator`](../../emulator/README.md); its plans are in [`../../emulator/docs/plans/`](../../emulator/docs/plans/).

## Key questions this area answers

- What is in/out of scope for a working dump-running emulator?
- How should the CPU core, memory, interrupts, and peripherals be modeled?
- How much cycle accuracy is required, and where can we stub I/O?
- How are genuine dumps structured and loaded?
- What debugging hooks and test strategy make regression feasible?
- What unknowns still block a correct emulator?

## Files in this directory

| File | Contents |
|------|----------|
| [readiness-report.md](readiness-report.md) | **Honest readiness** — what supports a CPU core vs dump bring-up; milestones; test plan |
| [technical-notes.md](technical-notes.md) | **Main design deliverable** — deep synthesis of emulator requirements |
| [implementation-findings.md](implementation-findings.md) | Facts learned by running real ROMs in `../../emulator` (I-bit on vectoring, SKIP length, A/D format, A0-toggle odd words, …) |
| [tables.md](tables.md) | Memory maps, register maps, interrupt vectors, opcode summary, pin/J3 notes |
| [sources.md](sources.md) | Bibliography with URLs, access dates, reliability notes |
| [open-questions.md](open-questions.md) | Unknowns, conflicts, next verification steps |
| [interrupt-and-timer-model.md](interrupt-and-timer-model.md) | HSI/HSO/timer/interrupt model for emulation |
| [`../05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) | Port and timing limits (8061 and 8065), the emulator's I/O model and its timing gaps D1-D19 (§9.2) |
| [rom-load-and-bin-format.md](rom-load-and-bin-format.md) | Dump formats, load addresses, banking layouts |
| [egr-and-bob-sensors.md](egr-and-bob-sensors.md) | EGR feedback sensors, back pressure and orifice flow of EXIT and the BOA in SI; Ford's DPFE, PFE, EVR and valve figures; the BOB throttle sensor, idle air and the heated-windscreen search |

## Related corpus folders

| Path | Relevance |
|------|-----------|
| [../02-processors/](../02-processors/) | 8061 / 8065 / 8096 core facts |
| [../03-instruction-set/](../03-instruction-set/) | Opcode encodings, addressing modes |
| [../04-memory-map/](../04-memory-map/) | Address space, KAM, banking |
| [../05-hardware-io/](../05-hardware-io/) | HSI/HSO, ADC, actuators, sensors |
| [../06-diagnostics/](../06-diagnostics/) | KOEO/KOER, STI/STO, DCL — emulator self-test targets |
| [../07-tools-and-community/](../07-tools-and-community/) | SAD, Ghidra-806x, Moates, community simulators |
| [../09-calibrations/](../09-calibrations/) | Test ROMs (A9L, etc.) and dump manifests |
| [../10-sources/](../10-sources/) | Primary PDFs (eectch98, eectec10, manuals) |

## Emulator goal (working definition)

> Load a genuine EEC-IV/V binary, execute from the documented reset vector, correctly interpret the 8061/8065 ISA and on-chip register file, advance the master I/O timer, service HSI/HSO/ADC/watchdog side effects sufficiently for strategy code to run, and expose debug traces so results can be compared to real hardware or golden logs.

**Out of scope for v1 (explicitly):** cycle-perfect M-Bus electrical modeling, full vehicle plant model, OBD-II compliance certification, commercial tuning product.

## Legend used in notes

- **FACT** — stated by a primary/secondary source (cited)
- **INFERENCE** — reasoned from facts; may be wrong
- **UNKNOWN** — not found or conflicting; blocks or risks correctness
