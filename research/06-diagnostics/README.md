# 06 — EEC-IV Diagnostics and Self-Test

**Topic ID:** `diagnostics`  
**Depth:** deep  
**Last updated:** 2026-11-22  
**Status:** research notes populated from service literature, technician long-form articles, and community RE notes

## Purpose

Document Ford EEC-IV (OBD-I) self-diagnostics for reverse engineering, service procedure fidelity, and eventual 8061/8065 emulator validation. Focus is KOEO/KOER self-test, continuous memory codes, STI/STO hardware, STAR/scan-tool procedures, adaptive learning / KAM, FMEM/HLOS (and hardware LOS), and common failure modes.

## Key questions this area answers

- How does the PCM enter, run, and exit On-Demand vs Continuous self-test?
- What is the STI → SIG RTN trigger and STO/MIL code pulse format (timing, fast vs slow, separator)?
- How do KOEO hard faults, Continuous Memory, and KOER dynamic tests differ in what they prove?
- How are Continuous Memory and KAM cleared, and what is lost when the battery is disconnected?
- What secondary Diagnostic Test Modes (wiggle, output state, cylinder balance) exist after Quick Test?
- How do FMEM / HLOS / hardware LOS relate to self-test output and limp-home behavior?
- What must an emulator implement so genuine ROMs can run self-test and emit correct STO sequences?
- How does late-EEC-IV **DCL/CART** live data / serial DTC access work (optional streaming path)?

## Files in this folder

| File | Contents |
|------|----------|
| [technical-notes.md](./technical-notes.md) | **Main deliverable** — deep multi-section diagnostics notes (FACT / INFERENCE / UNKNOWN); §14 DCL/CART |
| [tables.md](./tables.md) | DLC/pinout, pulse timing, 2-/3-digit codes, DTMs, DCL link/PID/command tables, CART register map and DCL by strategy (§17) |
| [sources.md](./sources.md) | Bibliography with URLs, access dates, reliability notes |
| [open-questions.md](./open-questions.md) | Unknowns, conflicting claims, next verification steps |
| [dcl-research/](./dcl-research/README.md) | DCL/CART ROM scan of 2026-11-20: which public strategies carry DCL ([dcl-by-strategy.md](./dcl-research/dcl-by-strategy.md)), the CART register map read from the code ([cart-register-map.md](./dcl-research/cart-register-map.md)), the scan report, TSV data, run logs and the `dclscan` tools. DCL part 2 (2026-11-21, [resolved/](./dcl-research/resolved/README.md)): every rate, KOER, every command, the error word and the PIDs of X1L and ZA0; the emulator side is [`emulator/docs/plans/dcl.md`](../../emulator/docs/plans/dcl.md) |
| [scp-flash-and-debug.md](./scp-flash-and-debug.md) | **EEC-V / SCP (J1850):** what the CDAN2 strategy book (O06) reveals about the flash EEPROM ID block (FF00h/9F00h), the SCP diagnostic message set, the DMR memory-read and Download&Execute code-run primitives, the seed/key gate, and how to use them to investigate reflashing and on-module debugging |
| [scp-flash/tools/](./scp-flash/tools/README.md) | `flashscan`, the static 8065 scanner behind scp-flash-and-debug.md §6-A, with its 39-image `summary.txt`: no flash erase/program routine in any public EEC-V strategy image |
| [pats.md](./pats.md) | **EEC-V PATS (immobiliser)** traced in every public EEC-V image: three designs (NGIC9 challenge/response on HSI4 with a serial EEPROM; RZASA/RZAU1 key transceiver driven by the PCM; CDAN SCP query to a PATS module), the enable switch, RAM state, what immobilised stops, DTCs, per-image values and the cheapest emulator route per family. The VID byte 9:FF13 is not a switch |
| [pats/tools/](./pats/tools/README.md) | `patsscan.py`, which prints the per-image PATS values of pats.md from the committed images |
| [README.md](./README.md) | This navigation page |

## Related corpus folders

| Path | Relationship |
|------|----------------|
| [../01-eec-iv-system/](../01-eec-iv-system/) | System architecture, KAPWR/KAM, strategy vs calibration |
| [../02-processors/8061/](../02-processors/8061/) | Core that runs self-test strategy |
| [../02-processors/8065/](../02-processors/8065/) | Later multi-bank modules, same service concepts |
| [../04-memory-map/](../04-memory-map/) | KAM region, ROM checksum relevance to codes 15/511/512 |
| [../05-hardware-io/](../05-hardware-io/) | Pin 17 STO/MIL, pin 48 STI, pin 46 SIG RTN, Voltage Sense Network |
| [../07-tools-and-community/](../07-tools-and-community/) | STAR, Super STAR II, Innova, BE, eectuning |
| [../08-emulator-notes/](../08-emulator-notes/) | Emulator must model STI edge, STO timing, KAM, actuator sense |
| [../09-calibrations/](../09-calibrations/) | Catch codes / strategies affect which DTCs and DTMs exist |
| [../10-sources/](../10-sources/) | Saved PDFs (`ford_eectch98.pdf`, `self_test_standard_motor_1998.pdf`, etc.) |
| [../00-index/](../00-index/) | Glossary, cross-reference |

## Research method notes

Primary synthesis relies on:

1. **Ford service literature excerpts** transcribed by technicians from Ford Service CD / PCED-style Quick Test (notably the steve83 FTE compilation attributed to Ford service docs).
2. **GEARS magazine (Hickok / Rotunda-adjacent)** theory-of-operation article on Continuous Monitor vs On-Demand KOEO/KOER, Voltage Sense Network, FMEM/HLOS.
3. **Technician how-tos** (Ranger Station, TurboBird/NATO, Standard Motor Products Tech Tips 4Q1998) for practical procedure and DLC diagrams.
4. **Tom Cloud *Technical Notes on the EEC-IV MCU*** (local `../10-sources/ford_eectch98.pdf`) for harness pin 17/46/48 and internal-diagnostics overview / LOS hardware.
5. **Community RE** (eectuning, Corral, SN95 forums) for adaptive strategy and calibration interaction with self-test — treated as secondary unless corroborated.

**Not obtained as full OEM PCED PDF:** official Ford Powertrain Control/Emissions Diagnosis volumes. Procedures below reconstruct service flow from multiple secondary transcriptions; treat vehicle-specific special notes (diesel WOT, clutch hold, etc.) as application-dependent.

## Emulator relevance (one-line)

A ROM-capable emulator must accept STI grounded to SIG RTN as self-test enter, run strategy memory/input/output checks with plausible ADC and actuator-sense feedback, pulse STO/MIL with factory slow (and optionally fast) timing including separator and Continuous Memory blocks, preserve KAPWR-backed KAM across “key-off,” and support post-test DTMs (output state, wiggle, cylinder balance) via throttle/STI state machine — or genuine dumps will hang, emit nonsense codes, or never clear Continuous Memory correctly. **DCL:** CART/DCL half-duplex on equipped modules (pins often cited 18/19) for PID stream and serial DTC — see technical-notes §14. The emulator has a CART model and DCL session commands for X1L and CBAZA ([`emulator/docs/plans/dcl.md`](../../emulator/docs/plans/dcl.md)).
