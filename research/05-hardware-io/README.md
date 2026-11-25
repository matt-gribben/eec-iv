# 05 — Hardware I/O

## Purpose

Deep notes on EEC-IV vehicle and on-chip I/O: sensors, actuators, signal characteristics, how strategy typically samples/controls them, and what an 8061/8065 emulator must model for genuine ROM dumps to run.

This folder is oriented toward **peripheral models** (not CPU ISA). Cross-link processor details to `../02-processors/` and register addresses to `../04-memory-map/`.

## Key questions this area answers

- Which on-chip peripherals (HSI, HSO, A/D, LSO, ports) attach to which sensors/actuators?
- What are the electrical/timing characteristics of each major I/O path? (Port and timing limits: [io-timing.md](./io-timing.md).)
- How does strategy typically sample inputs and schedule outputs (PIP-synced fuel/spark, background A/D, PWM idle, etc.)?
- What side effects, timers, and interrupt paths must an emulator implement so ROM code does not hang, limp, or fault?

## Files in this topic

| File | Contents |
|------|----------|
| [technical-notes.md](./technical-notes.md) | Main deep body: architecture, sensors, actuators, strategy patterns, emulator notes |
| [tables.md](./tables.md) | Pinouts, register maps, transfer functions, signal tables |
| [sources.md](./sources.md) | Bibliography with URLs, access dates, reliability notes |
| [open-questions.md](./open-questions.md) | Conflicts, unknowns, next verification targets |
| [signal-characteristics.md](./signal-characteristics.md) | Quick reference: voltage/frequency/timing per channel |
| [io-timing.md](./io-timing.md) | **Port and timing reference**, 8061 and 8065 side by side: crystal scaling, master and alternate timers, HSO, HSI, LSO, BIDI/expander, A/D, interrupts, watchdog, I/O status, reset/pause, SFR maps, MBus AC timing, CART/DCL and DUCE/HLOS; per-strategy software rates (tick, queue horizon, port write rate, A/D schedule, watchdog kick, background pass vs RPM) for A9L, ANY1, X1L, ZA0, DZA1, DC, ANTI; the emulator's model of each item; conflicts and open questions. Reports, runs and tools in [`io-timing/`](./io-timing/) |
| [hsi-sti-sto.md](./hsi-sti-sto.md) | 8061 HSI unit, STI input, LSO/STO output, HSO command rules, A9L KOEO inputs and STO code timing; implemented in the emulator. Source reports in [`hsi-koeo-research/`](./hsi-koeo-research/) |
| [engine-sim-a9l.md](./engine-sim-a9l.md) | What an engine simulator must generate for A9L (PIP and signature PIP, IDM, VSS, BP, sensor transfer tables from the ROM) and how to measure its outputs (injector and SPOUT channels, spark-advance formula); closed-loop and KOER requirements. Implemented in `emulator/src/engine.rs` |
| [engine-4.0-ohv.md](./engine-4.0-ohv.md) | ANY1's physical engine, the 1993-94 Explorer/Ranger 4.0 OHV V6: sourced geometry, firing order and banks, ratings, the rod-length conflict, and the hardware facts (injectors, MAF at zero flow) left UNKNOWN. Definition file `emulator/definitions/engines/ford-cologne-4.0-ohv-1993.toml` |
| [a9l-tables-and-idle.md](./a9l-tables-and-idle.md) | A9L tuning tables (spark, open-loop fuel and their axes), where to hook a live table cursor (PC 0x36EA), the load and pulse-width equation (MAF 0.3168 kg/h per count, two-slope injector model), the idle-speed target and the idle-air (ISC) loop |
| [a9l-definition/](./a9l-definition/README.md) | The traced A9L (GUFB) definition: a census of every calibration table, curve and timer set the strategy looks up (139 rows; 137 have a GUFB ledger entry, the other two are RAM), with the listing traces and poke runs behind each entry |
| [t4j1-definition/](./t4j1-definition/README.md) | The T4J1 (CZAW0) lookup census: 143 lookups read in seven runs, each with an entry in the CZAW0 ledger (108 functions, 35 tables), and 82 gated or unread lookups with a reason; the traces and poke runs behind each entry |
| [vet1-definition/](./vet1-definition/README.md) | The VET1 (50a1cbf8) lookup census: 146 lookups read in seven runs, each with an entry in the VET1 ledger (105 functions, 41 tables), and 37 gated lookups with a reason; the traces and poke runs behind each entry |
| [anti-definition/](./anti-definition/README.md) | The ANTI (GHAJ0) lookup census: 138 lookups read in seven runs, each with an entry in the GHAJ0 ledger (106 functions, 32 tables), and 52 gated lookups with a reason; the traces and poke runs behind each entry, including the boost controller |
| [ataff-definition/](./ataff-definition/README.md) | The ATAFF (RUTH, EEC-V 8065) static trace: the engine verdict (six cylinders, firing order 1-4-2-5-3-6, injectors on HSO0-5, an EDIS-style spark pulse on HSO8; Duratec 25 2.5 V6 and a manual gearbox by INFERENCE), a lookup census of 488 rows, and draft definitions for every row (466 functions, 115 tables) that no loader reads until EEC-V V3. Engine and car files `emulator/definitions/engines/ford-duratec-2.5-24v-v6.toml` and `vehicles/mondeo-2.5-v6-mtx75-1997.toml` |
| [edis.md](./edis.md) | EDIS-4/6/8 module behaviour (36-1 wheel, PIP per variant, SAW transfer function, read point, LOS, multi-spark, IDM, coil pairing), the EEC-side SAW code, which public strategies drive EDIS, and the scope list. Reports and tools in [`edis-research/`](./edis-research/) |
| [j3-service-port.md](./j3-service-port.md) | J3/MBus protocol, bus modes, ROM dump procedures (8763 vs 87C66), checksum, emulation and live-data routes |
| [edis-native/](./edis-native/README.md) | Native EDIS strategies (ANY1, GHAJ0/ANTI, VET1, CZAW0, CZAJL/DZA1): how each selects and emits the SAW, and what an engine plant needs from them; draft ledger entries |
| [boards/eec-iv/](./boards/eec-iv/README.md) | EEC-IV (8061) boards: module families, a transcribed board schematic, the Ford custom ICs, and what each public strategy requires of its board (crystal, channels, companion chip) |
| [boards/eec-v/](./boards/eec-v/README.md) | EEC-V and crossover (8065) boards: families, chipset, the 104-pin connector, ROM evidence, and the owner's blank module 96BP-12A650-AA ([blank-96bp/](./boards/eec-v/blank-96bp/README.md)) |

## Related folders

- [`../01-eec-iv-system/`](../01-eec-iv-system/) — system context, module packaging
- [`../02-processors/8061/`](../02-processors/8061/), [`../02-processors/8065/`](../02-processors/8065/) — HSI/HSO/ADC silicon details
- [`../04-memory-map/`](../04-memory-map/) — MMIO addresses for I/O registers
- [`../06-diagnostics/`](../06-diagnostics/) — KOEO/KOER, STI/STO, Output State Check, FPM
- [`../08-emulator-notes/`](../08-emulator-notes/) — how to implement peripheral models
- [`../09-calibrations/`](../09-calibrations/) — strategy/calibration use of I/O scalars and tables
- [`../10-sources/`](../10-sources/) — saved PDFs (Cloud eectec10/eectch98, GUFB, etc.)

## Scope notes

- **In scope:** Injector drivers, TFI/EDIS ignition, MAF/MAP/BAP, TPS, ECT, ACT/IAT, O2/HEGO, ISC/IAC, EGR (EVR/EVP/PFE), fuel pump relay/FPM, VSS, transmission-related I/O (NDS, TSS, TOT, shift solenoids where EEC-IV drives them).
- **Out of scope here:** Full OBD-I code lists (see diagnostics), full calibration table dumps (see calibrations), M-bus memory companion chips except where they affect I/O.

## Status

Deep research pass completed 2026-08-03. Primary sources: Tom Cloud *Technical Notes on the EEC-IV MCU* (1997/1998), Intel 8061 architecture summaries, Ford service/training material mirrored online, EDIS/TFI community reverse-engineering, GUFB strategy change log cross-check. Many exact on-board driver IC part numbers and HSO channel-to-pin maps remain vehicle-specific — see open questions.

Update 2026-11-21: for the public strategies the ROM side is now traced: per-strategy injector and spark channels and crystal ([boards/eec-iv/rom-demand.md](./boards/eec-iv/rom-demand.md)), port and timing rates ([io-timing.md](./io-timing.md)), and the full A9L calibration definition ([a9l-definition/](./a9l-definition/README.md)). Pin maps at a given connector still need each module's wiring.