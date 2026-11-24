# EEC-IV Research Corpus

**Last updated:** 2026-11-21

## Purpose

This tree is a structured research corpus for **Ford EEC-IV** work with two primary goals:

1. **Diagnostics** — KOEO/KOER self-test, continuous codes, STI/STO, DCL/CART streaming, FMEM/HLOS, and service procedure fidelity.
2. **8061/8065 emulator** — design notes and primary sources sufficient to implement a software emulator that can load and execute **genuine** EEC-IV/V ROM dumps (not toy test vectors alone).

Content is organized by topic so reverse-engineering findings, silicon facts, calibration identity, and raw PDFs stay findable. Notes use **FACT** / **INFERENCE** / **UNKNOWN** labels where claims are graded.

This corpus is **research and specification only** under `research/` — it does not ship emulator source code. The emulator built from it is in [`../emulator/`](../emulator/README.md) (status table there; plans in [`../emulator/docs/plans/`](../emulator/docs/plans/)).

---

## Directory map

| Path | Description |
|------|-------------|
| [00-index/](./00-index/) | Master navigation: glossary, cross-reference, source catalog, conflicts, reading order |
| [01-eec-iv-system/](./01-eec-iv-system/) | System overview: strategy vs calibration, J3/M-Bus context, LOS, harness concepts |
| [02-processors/](./02-processors/) | CPU family notes — [8061](./02-processors/8061/), [8065](./02-processors/8065/), [8096](./02-processors/8096/) |
| [03-instruction-set/](./03-instruction-set/) | ISA: opcodes, addressing modes, PSW, vectors, timing tables |
| [04-memory-map/](./04-memory-map/) | Address spaces, SFRs, KAM/adaptive, A9L/GUFB address notes |
| [05-hardware-io/](./05-hardware-io/) | HSI/HSO/ADC/LSO, sensors, ignition (TFI/EDIS), signal characteristics; [io-timing.md](./05-hardware-io/io-timing.md) (I/O ports and timing, 8061 and 8065, emulator gaps D1-D19); board catalogues [boards/eec-iv/](./05-hardware-io/boards/eec-iv/README.md) and [boards/eec-v/](./05-hardware-io/boards/eec-v/README.md) (with the part number 96BP-12A650-AA, [blank-96bp/](./05-hardware-io/boards/eec-v/blank-96bp/README.md)); A9L lookup census and traces in [a9l-definition/](./05-hardware-io/a9l-definition/README.md); native EDIS strategies (ANY1 and others) in [edis-native/](./05-hardware-io/edis-native/README.md) |
| [06-diagnostics/](./06-diagnostics/) | Self-test procedures, DTCs, STI/STO, DCL maps; DCL/CART ROM scan and register map in [dcl-research/](./06-diagnostics/dcl-research/README.md), DCL part 2 (rates, KOER, commands, PIDs) in [dcl-research/resolved/](./06-diagnostics/dcl-research/resolved/README.md); EEC-V reflash and debug in [scp-flash-and-debug.md](./06-diagnostics/scp-flash-and-debug.md), with the flash-routine scan of the EEC-V images in [scp-flash/tools/](./06-diagnostics/scp-flash/tools/README.md) |
| [07-tools-and-community/](./07-tools-and-community/) | SAD, Binary Editor, Moates/TwEECer, definition formats |
| [08-emulator-notes/](./08-emulator-notes/) | Emulator architecture, IRQ/timer model, ROM load rules, [readiness report](./08-emulator-notes/readiness-report.md) |
| [09-calibrations/](./09-calibrations/) | Priority BOA Cosworth catch codes (1GAA/1GAB/BABY), strategy structure, [roms/](./09-calibrations/roms/); [strategy catalogue](./09-calibrations/strategy-catalog.md) of every public strategy: vehicle, engine and ECU features, labelled and sourced ([TSV](./09-calibrations/strategy-catalog.tsv)); one strategy ledger per public strategy (`<STRATEGY>/ledger.toml`; GUFB has the full A9L definition; [58665f2f/ledger-draft.toml](./09-calibrations/58665f2f/ledger-draft.toml) is the ANY1 draft); per-strategy hardware use in [hw-requirements/](./09-calibrations/hw-requirements/README.md) |
| [10-sources/](./10-sources/) | Local primary/secondary PDFs, pocket-guide scans, SAD sources, bibliography |
| [11-j3-interface/](./11-j3-interface/) | J3 service port: MBus protocol + measured timing, pinout/electrical, dump/snoop/emulate procedures, **J3 Bridge hardware spec** (RP2350), golden bus captures |

---

## Quick-start reading order

Full guided paths: **[00-index/READING-ORDER.md](./00-index/READING-ORDER.md)**.

### (a) Diagnostics

1. [01-eec-iv-system/README.md](./01-eec-iv-system/README.md) — system context (KAM, strategy vs cal)
2. [06-diagnostics/technical-notes.md](./06-diagnostics/technical-notes.md) — KOEO/KOER, STI/STO, continuous codes
3. [06-diagnostics/tables.md](./06-diagnostics/tables.md) — pinouts, pulse timing, DTC lists
4. [05-hardware-io/](./05-hardware-io/) — pins 17/46/48 and sensor paths that self-test exercises
5. [04-memory-map/kam-and-adaptive.md](./04-memory-map/kam-and-adaptive.md) — KAM clear / adaptive behavior
6. [00-index/GLOSSARY.md](./00-index/GLOSSARY.md) — acronyms (STI, STO, FMEM, HLOS, …)

### (b) Emulator implementers

1. [08-emulator-notes/readiness-report.md](./08-emulator-notes/readiness-report.md) — honest scope of what is known
2. [08-emulator-notes/technical-notes.md](./08-emulator-notes/technical-notes.md) — architecture and milestones
3. [03-instruction-set/](./03-instruction-set/) — opcode map, addressing modes, interrupt vectors
4. [02-processors/8061/](./02-processors/8061/) then [8065/emulator-deltas.md](./02-processors/8065/emulator-deltas.md)
5. [04-memory-map/](./04-memory-map/) + [08-emulator-notes/rom-load-and-bin-format.md](./08-emulator-notes/rom-load-and-bin-format.md)
6. [08-emulator-notes/interrupt-and-timer-model.md](./08-emulator-notes/interrupt-and-timer-model.md)
7. [10-sources/](./10-sources/) — Ford pocket guide scans + Architecture/Software manuals under `10-sources/8065/`
8. [00-index/CONFLICTS.md](./00-index/CONFLICTS.md) — resolved vs open claim conflicts

Also use: [00-index/CROSS-REFERENCE.md](./00-index/CROSS-REFERENCE.md) (topic map + dependency graph) and [00-index/SOURCE-CATALOG.md](./00-index/SOURCE-CATALOG.md) (inventory of every major source).

---

## Status of ROM dumps (`09-calibrations/roms/`)

| Catch | Strategy (community) | Dump in repo? | Notes |
|-------|----------------------|---------------|-------|
| **1GAA** | GTAS4 | **No** | No public binary after 2026-08-03 hunt; private TwEECer J3 dumps historically existed |
| **1GAB** | unknown (same family) | **No** | Physical EMA-100 modules still in hobbyist hands |
| **BABY** | unknown (same family) | **No** | Field units common on late BOA |

**Present under `roms/`:** no BOA image. Since 2026-11-18 the repo holds 113 EEC-IV, 51 EEC-V and 4 unknown-layout public images (size, sha256, validation and source URL in [`roms/public/catalog.tsv`](./09-calibrations/roms/public/README.md)); each EEC-IV and EEC-V image sits beside its strategy ledger, in `09-calibrations/<strategy>/roms/`, and `roms/test-programs/` holds synthetic CPU tests. Do **not** substitute Escort Cosworth ANTI/GHAJ0 or US A9L for BOA validation of EDIS-6 Cosworth tables.

**ISA / emulator practice bins:** GUFB strategy text + XDF live under `10-sources/` (`pdfs/GUFB-strategy-book.txt`, `GUFB.xdf`). Public A9L-class images are the usual community practice target until a BOA dump is acquired via physical EMA-100 J3 read.

See [09-calibrations/roms/MANIFEST.md](./09-calibrations/roms/MANIFEST.md) for the full query log and owner-dump leads.

---

## Top open questions still blocking emulator work

Ranked for a dump-running emulator (detail: [08-emulator-notes/open-questions.md](./08-emulator-notes/open-questions.md)):

1. **Genuine test dumps** — Priority BOA bins (1GAA/1GAB/BABY) are missing. Public images (113 EEC-IV, 51 EEC-V; checksum-verified A9L) are in `09-calibrations/<strategy>/roms/` and run on the emulator; a BOA dump still needs a J3 read.
2. **Full per-opcode state-time table** — Pocket guide has many timings; cycle-accurate (T3) mode still needs measurement or complete handbook extraction.
3. **8061 vs 8096 semantic deltas** — Opcode map is solid; SFR POR values, undefined-opcode behavior, and exact IRQ micro-sequence need hardware/ROM corroboration in places.
4. **8065 multi-bank bring-up validation** — Table 6-6 / 40-vector map transcribed; still needs multi-bank BIN validation and ROMBANK interaction tests.
5. **HSO command / CAM depth on real strategies** — Encoding tables documented in places; full path needs ROM RE + plant stubs (PIP → SPOUT/injectors).
6. **Watchdog kick timing** — Period settled from Ford (46,080-49,152 states on the 8061, 122,880-131,072 on the 8065; [`05-hardware-io/io-timing.md`](./05-hardware-io/io-timing.md) §2.8); whether a read services the 8061 watchdog (C26) and SFR POR defaults remain partially specified.
7. **Module-dependent external map** — KAM/RAM windows vary by companion chips; A9L-centric maps must not be assumed for all ECUs.
8. **Golden traces** — No recovered public logic-analyzer or historical simulator golden logs; self-test progress is the interim functional oracle.

---

## Source authority (short)

| Prefer | For |
|--------|-----|
| Ford pocket guide (F91 scans in `10-sources/EEC-IV_hbook/`) | ISA, PSW, vectors, timing |
| Architecture Manual + Software Manual (`10-sources/8065/`) | M-Bus, 8065 banking, peripherals depth |
| Tom Cloud eectch98 | A9L narrative, harness, secondary map |
| SAD `SAD_Core.cpp` | Community decode oracle |
| GUFB strategy book + XDF | Adaptive/KAM software names, A9L-class addresses |

Full inventory: [00-index/SOURCE-CATALOG.md](./00-index/SOURCE-CATALOG.md).

---

## Status snapshot

| Area | State (2026-11-21) |
|------|--------------------|
| Research notes `01`–`09` | Populated (deep) |
| Primary manuals under `10-sources/8065/` | Present (large full scans) |
| Pocket guide page scans | Present (`EEC-IV_hbook/`) |
| Priority BOA ROM dumps | **Not obtained** |
| Public reference ROMs | 113 EEC-IV + 51 EEC-V beside their ledgers (`09-calibrations/<strategy>/roms/`) + 4 unknown-layout (`09-calibrations/roms/public/unknown-layout/`); catalogue `09-calibrations/roms/public/catalog.tsv` |
| Emulator implementation | **In this repository** at [`../emulator/`](../emulator/README.md) (Rust; 8061 core, A9L KOEO/KOER, engine sim, DCL; 8065 V1) |
| Readiness report | [08-emulator-notes/readiness-report.md](./08-emulator-notes/readiness-report.md) |
