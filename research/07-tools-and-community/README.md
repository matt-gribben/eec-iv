# 07 — Tools, Reverse-Engineering, and Community Knowledge

## Purpose

Catalog public software, hardware, definition formats, disassemblers, strategy documentation, forums, and GitHub projects used to reverse-engineer and tune Ford **EEC-IV** (and adjacent EEC-V) systems. Focus is on material useful for **diagnostics** and for building an **8061/8065 emulator** that can run genuine ROM dumps—not on end-user tuning recipes.

## Key questions this area answers

- What tools exist for dumping, disassembly, logging, and flashing EEC-IV?
- How are **strategy** vs **calibration** represented in community software (BE `.xls`/`.cry`, TunerPro `.xdf`, EEC Editor `.def`)?
- Where do Ford-internal strategy books and technical notes live in public archives?
- What open-source RE tooling exists for 8061/8065 (SAD, SAD806x, Ghidra modules)?
- What community knowledge bases (forums, archives) are durable vs fragile?
- What can an emulator project reuse vs must reimplement?

## Contents of this folder

| File | Role |
|------|------|
| [technical-notes.md](./technical-notes.md) | Deep technical body (main deliverable) |
| [tables.md](./tables.md) | Tool matrix, strategy support lists, definition-format fields, bank-size rules |
| [sources.md](./sources.md) | Bibliography with URLs, access dates, reliability |
| [open-questions.md](./open-questions.md) | Unknowns, conflicts, next verification steps |
| [definition-formats.md](./definition-formats.md) | BE strategy XLS, TunerPro XDF, ADX, EEC Editor DEF |
| [disassembly-toolchain.md](./disassembly-toolchain.md) | SAD, SAD806x, Ghidra-EEC-806x, Bill Lawrence notes |
| [hardware-tools.md](./hardware-tools.md) | J3 ecosystem: QuarterHorse, F3, TwEECer, Jaybird, Destiny |

## Related corpus folders

- [`../02-processors/8061/`](../02-processors/8061/) — 8061 MCU
- [`../02-processors/8065/`](../02-processors/8065/) — 8065 multi-bank
- [`../03-instruction-set/`](../03-instruction-set/) — opcodes / MCS-96 relation
- [`../04-memory-map/`](../04-memory-map/) — maps used by defs and SAD
- [`../05-hardware-io/`](../05-hardware-io/) — HSI/HSO, J3, peripherals
- [`../06-diagnostics/`](../06-diagnostics/) — KOEO/KOER, DCL, STI/STO
- [`../08-emulator-notes/`](../08-emulator-notes/) — emulator design targets
- [`../09-calibrations/`](../09-calibrations/) — catch codes / ROM inventory
- [`../10-sources/`](../10-sources/) — saved PDFs, strategy books, XDFs
- [`../00-index/`](../00-index/) — glossary and source catalog

## Quick start for RE / emulator work

1. Read **strategy vs calibration** terminology in [technical-notes.md](./technical-notes.md#1-terminology-strategy-vs-calibration).
2. Install/use **SAD** (`tvrfan/EEC-IV-disassembler`) on a known bin (e.g. GUFB/A9L family).
3. Cross-check scalars/tables against a **BE free def** (GUFB.xls) or **TunerPro GUFB.xdf**.
4. Use Ford **GUFB strategy book** text under `../10-sources/pdfs/GUFB-strategy-book.txt` for PID naming and control logic.
5. Consult Tom Cloud **eectch98** for J3, chipset, and opcode-difference tables (verify against Intel MCS-96 docs).

## Research status

- **Depth:** deep survey of public tools and community sources (2026-08-03).
- **Local artifacts saved:** Binary Editor Help/Getting Started PDFs, DCL map PDF, GUFB strategy book (text), GUFB.xdf, TwEECer install guide, Cloud technical notes PDF (partial/intro+TOC extract).
- **Gaps:** full multi-part Cloud document; live eectuning.org scrape (site intermittent); licensing status of commercial defs for archival.

## Added 2026-11-18

| Tool / repo | What it is | Relevance |
|---|---|---|
| [mercury64/EEC-IV_8061_PocketSim](https://github.com/mercury64/EEC-IV_8061_PocketSim) (last commit c4102a7, Jun 2023) | Java 8061 simulator (`src/main/java`: ALU, bus, debugger window, Diag324), bundled bins, `PID_MAP.txt`. Also includes "EEC Story.txt", a first-hand history from a former Ford Electronics Division engineer (8061/8361/8065 origins). | Prior art for our emulator: compare ALU/flag behaviour and HSIO modelling. Its bins sit beside their strategy ledgers, in `../09-calibrations/<strategy>/roms/` (`catalog.tsv` keeps the source URL). |
| [dantob/aus-eec](https://github.com/dantob/aus-eec) | Commented disassemblies + bins for Australian Falcon EEC-IV/V | Reference disassemblies for 0DDB/7DAC/… families |
| EEC Analyzer "Free Strategies and Calibrations" | ~110 stock-strategy bins grouped by strategy | Bulk reference images (each beside its strategy ledger, `../09-calibrations/<strategy>/roms/`; `catalog.tsv` keeps the source URL) |
| OpenEEC `EEC-IV-and-EEC-V-Test-Bins` (SF-R+100 Test) | Synthetic addressing-mode test programs + real-ECU result logs | CPU conformance tests (`../09-calibrations/roms/test-programs/sfr-0x100/`) |
| Andrew March EECSucka archive ([OpenEEC-Project/EECSucka-Archive](https://github.com/OpenEEC-Project/EECSucka-Archive)) | J3 dumpers, J3 adaptor, J3 simulator, logic-analyser captures | See `../11-j3-interface/` |
