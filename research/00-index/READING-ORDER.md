# Reading Order

**Last updated:** 2026-08-03  
Guided paths through the corpus. Paths are relative to `research/` unless noted.

Master overview: [`../README.md`](../README.md).

---

## Path A — Diagnostics (service + RE)

**Audience:** Technicians, reverse engineers validating self-test / DCL behavior, emulator authors targeting KOEO/KOER as a golden functional test.

| Step | Read | Why |
|------|------|-----|
| 1 | [`01-eec-iv-system/README.md`](../01-eec-iv-system/README.md) + [`technical-notes.md`](../01-eec-iv-system/technical-notes.md) (skim) | Module context, KAPWR/KAM, LOS concepts |
| 2 | [`01-eec-iv-system/strategy-vs-calibration.md`](../01-eec-iv-system/strategy-vs-calibration.md) | What self-test code lives in strategy vs cal |
| 3 | [`06-diagnostics/README.md`](../06-diagnostics/README.md) | Scope of diagnostic notes |
| 4 | [`06-diagnostics/technical-notes.md`](../06-diagnostics/technical-notes.md) | **Main:** KOEO/KOER, continuous, STI/STO, FMEM/HLOS, DCL §14 |
| 5 | [`06-diagnostics/tables.md`](../06-diagnostics/tables.md) | Pinouts, pulse timing, DTC lists, DCL PIDs |
| 6 | [`05-hardware-io/signal-characteristics.md`](../05-hardware-io/signal-characteristics.md) + harness tables | Pins 17/46/48, sensors exercised by tests |
| 7 | [`04-memory-map/kam-and-adaptive.md`](../04-memory-map/kam-and-adaptive.md) | KAM clear, adaptive loss on battery disconnect |
| 8 | [`06-diagnostics/open-questions.md`](../06-diagnostics/open-questions.md) | Procedure conflicts (e.g. cylinder-balance pass codes) |
| 9 | [`00-index/GLOSSARY.md`](./GLOSSARY.md) | STI, STO, STAR, DCL, CART, FMEM, HLOS, … |
| 10 | Local service PDFs | [`10-sources/pdfs/self_test_standard_motor_1998.pdf`](../10-sources/pdfs/self_test_standard_motor_1998.pdf), [`DCL_communication_map.pdf`](../10-sources/pdfs/DCL_communication_map.pdf) |

**Optional depth:** Cloud narrative in `10-sources/ford_eectch98.pdf` (diagnostics / pin sections); community procedure dumps cited in `06-diagnostics/sources.md`.

---

## Path B — Emulator implementers (CPU → dump)

**Audience:** People building an 8061/8065 core that can run genuine dumps.

### B0 — Orientation (1 sitting)

| Step | Read |
|------|------|
| 1 | [`../README.md`](../README.md) — purpose, dump status, top blockers |
| 2 | [`08-emulator-notes/readiness-report.md`](../08-emulator-notes/readiness-report.md) — what is ready vs missing |
| 3 | [`08-emulator-notes/README.md`](../08-emulator-notes/README.md) + [`technical-notes.md`](../08-emulator-notes/technical-notes.md) §1–3 |
| 4 | [`00-index/CROSS-REFERENCE.md`](./CROSS-REFERENCE.md) §4 (dependency graph) |

### B1 — Instruction-accurate core (M0–M1)

| Step | Read | Why |
|------|------|-----|
| 1 | [`03-instruction-set/README.md`](../03-instruction-set/README.md) | ISA checklist |
| 2 | [`03-instruction-set/tables.md`](../03-instruction-set/tables.md) | Opcode map, PSW, timing |
| 3 | [`03-instruction-set/addressing-modes.md`](../03-instruction-set/addressing-modes.md) | Six modes + encodings |
| 4 | [`03-instruction-set/interrupt-vector.md`](../03-instruction-set/interrupt-vector.md) | Entry/exit, RETI vs RETEI |
| 5 | [`02-processors/8061/technical-notes.md`](../02-processors/8061/technical-notes.md) | Register file, SFR, reset |
| 6 | [`02-processors/8096/8096-vs-8061-delta.md`](../02-processors/8096/8096-vs-8061-delta.md) | What **not** to copy from MCS-96 |
| 7 | [`10-sources/8061_opcodes.txt`](../10-sources/8061_opcodes.txt) + pocket scans `EEC-IV_hbook/` | Primary opcode authority |
| 8 | [`10-sources/SAD_Core.cpp`](../10-sources/SAD_Core.cpp) | Community decode oracle |

### B2 — Memory, load, timers, peripherals (M2–M3)

| Step | Read |
|------|------|
| 1 | [`04-memory-map/technical-notes.md`](../04-memory-map/technical-notes.md) + [`tables.md`](../04-memory-map/tables.md) |
| 2 | [`08-emulator-notes/rom-load-and-bin-format.md`](../08-emulator-notes/rom-load-and-bin-format.md) |
| 3 | [`09-calibrations/rom-format.md`](../09-calibrations/rom-format.md) |
| 4 | [`08-emulator-notes/interrupt-and-timer-model.md`](../08-emulator-notes/interrupt-and-timer-model.md) |
| 5 | [`05-hardware-io/technical-notes.md`](../05-hardware-io/technical-notes.md) (HSI/HSO/ADC) |
| 5a | [`05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) — port and timing limits, 8061 and 8065 side by side; crystal per image; what strategies do with each port; the emulator's model and gaps |
| 6 | [`02-processors/8061/tables.md`](../02-processors/8061/tables.md) § HSO / timer (CAM, tick = 12 states) |

### B3 — 8065 / multi-bank (M5)

| Step | Read |
|------|------|
| 1 | [`02-processors/8065/technical-notes.md`](../02-processors/8065/technical-notes.md) |
| 2 | [`02-processors/8065/emulator-deltas.md`](../02-processors/8065/emulator-deltas.md) |
| 2a | [`05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §2 (8065 column) and §9.2 D19 — what the 8065 I/O does and what the emulator does not model yet |
| 3 | [`02-processors/8065/tables.md`](../02-processors/8065/tables.md) §5a–5c (Table 6-6, vectors) |
| 4 | Ford Software Manual + Architecture Manual under [`10-sources/8065/`](../10-sources/8065/) |

### B4 — Validation & conflicts

| Step | Read |
|------|------|
| 1 | [`08-emulator-notes/open-questions.md`](../08-emulator-notes/open-questions.md) |
| 2 | [`00-index/CONFLICTS.md`](./CONFLICTS.md) |
| 3 | [`06-diagnostics/`](../06-diagnostics/) — KOEO as functional golden (when dumps exist) |
| 4 | [`09-calibrations/roms/MANIFEST.md`](../09-calibrations/roms/MANIFEST.md) — what binaries you actually have |

**Do not start 8065 multi-bank until 8061 single-bank fetch/execute + RETI + timer are solid.**

---

## Path C — Calibrations / BOA Cosworth targets

| Step | Read |
|------|------|
| 1 | [`09-calibrations/README.md`](../09-calibrations/README.md) |
| 2 | [`09-calibrations/strategy-structure.md`](../09-calibrations/strategy-structure.md) |
| 3 | [`09-calibrations/comparison.md`](../09-calibrations/comparison.md) |
| 4 | Per catch: [`1GAA/`](../09-calibrations/1GAA/), [`1GAB/`](../09-calibrations/1GAB/), [`BABY/`](../09-calibrations/BABY/) |
| 5 | [`09-calibrations/roms/MANIFEST.md`](../09-calibrations/roms/MANIFEST.md) — acquisition status |
| 6 | US practice reference only: [`04-memory-map/a9l-calibration-addresses.md`](../04-memory-map/a9l-calibration-addresses.md), `10-sources/GUFB.xdf` |

**Anti-substitution:** Do not use ANTI/GHAJ0 (Escort RS Cosworth I4) or EXIT/AMOK as BOA stand-ins. See MANIFEST.

---

## Path D — Primary sources archive

| Step | Read / open |
|------|-------------|
| 1 | [`00-index/SOURCE-CATALOG.md`](./SOURCE-CATALOG.md) — master inventory + reliability grades |
| 2 | [`10-sources/README.md`](../10-sources/README.md) |
| 3 | [`10-sources/bibliography.md`](../10-sources/bibliography.md) |
| 4 | Prefer full manuals: `10-sources/8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf`, `…/EEC-IV-Software-Manual.pdf` |
| 5 | Pocket guide: `10-sources/EEC-IV_hbook/*.jpg` (or `EEC_handbook.zip`) |
| 6 | Cloud: `10-sources/ford_eectch98.pdf` |
| 7 | Avoid LFS stubs: root `EEC-IV_Custom_IC_Architecture.pdf`, `EEC-IV_Software_Manual.pdf`, `MCS96.pdf`, `8096_user_manual.pdf` (~132 B) |

---

## Path E — Tools & disassembly workflow

| Step | Read |
|------|------|
| 1 | [`07-tools-and-community/README.md`](../07-tools-and-community/README.md) |
| 2 | [`07-tools-and-community/disassembly-toolchain.md`](../07-tools-and-community/disassembly-toolchain.md) — SAD / Ghidra-806x |
| 3 | [`07-tools-and-community/definition-formats.md`](../07-tools-and-community/definition-formats.md) — BE / XDF |
| 4 | [`07-tools-and-community/hardware-tools.md`](../07-tools-and-community/hardware-tools.md) — TwEECer, Moates, J3 |

---

## Minimal “weekend” tracks

| Time | Track |
|------|-------|
| 2 hours diagnostics | Path A steps 3–5 + glossary |
| 2 hours emulator | Path B0 + `03-instruction-set/tables.md` + readiness report |
| Half day emulator | B0 + B1 + open-questions B1–B3, B7 |
| Dump hunt day | Path C + MANIFEST + do not invent checksums |

---

## Related index files

- [CROSS-REFERENCE.md](./CROSS-REFERENCE.md)
- [GLOSSARY.md](./GLOSSARY.md)
- [SOURCE-CATALOG.md](./SOURCE-CATALOG.md)
- [CONFLICTS.md](./CONFLICTS.md)
