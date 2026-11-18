# Tables — Tools and Community

Quick-reference matrices. Narrative context is in [technical-notes.md](./technical-notes.md).

---

## 1. Software tool matrix

| Tool | Author / org | Role | Primary formats | Hardware hooks | License / cost | Emulator relevance |
|------|--------------|------|-----------------|----------------|----------------|--------------------|
| Binary Editor (BE) | Clint Garrity / eecanalyzer.net | Cal edit, strategy edit, RT log, emulate via QH | `.bin`/`.hex`, strategy `.xls` / `.cry` | Moates QH/F3/Jaybird/Burn, TwEECer, TI J3, ELM, widebands | Paid app (~$80 class) + optional strategy licenses | Def schema = memory map of cal; QH modes document bank layouts |
| EEC Analyzer (EA) | Same family as BE | Log analysis companion | Logs from BE | Indirect | Paid add-on (~$50 class) | Low (analysis UI) |
| TunerPro / TunerPro RT | Mark Mansur | Generic bin editor + RT | `.xdf` (bin def), `.adx` (stream), `.bin` | Moates QH (limited Ford), burn tools | Free editor; RT donation (~$39) | XDF addresses for tables/scalars |
| EEC Editor | Paul Booth / Moates | Ford-focused editor + DLM | `.def`, DLM payloads | QH, F3, Jaybird | Per-strategy fees (~$20–65) | Alternate def coverage |
| CalEdit / CalCon | TwEECer | Edit + log for TwEECer | Proprietary `.ccf` + stock bins | TwEECer only | Free with hardware | Patch-code model for DCL-less logging |
| Flash & Burn | Moates | Low-level F3 R/W, EEC read (w/ F2E) | Raw `.bin` | Jaybird, Burn1/2 + F2A/F2E | Free | Dump acquisition |
| SAD | tvrfan | Semi-auto 8061/8065 disasm | bin + `_dir` directives | N/A | Open source (research use stated) | **Primary** for code understanding |
| SAD806x | OpenEEC-Project | GUI RE + export | SAD projects, SQLite, XDF/XLS | N/A | GPL-3.0 | Def generation pipeline |
| Ghidra-EEC-806x | mercury64 (+ OpenEEC fork) | SLEIGH processor module | Ghidra project | N/A | Apache-2.0 | Interactive RE / decompile |
| ford-eec-iv-diagnostic | babroval | DCL scanner | Experimental DCL map | AVR + RS-485-like | MIT | DCL protocol for diagnostics emu |
| eec-iv-reader-* | flxkrmr | OBD-I style reader | GUI + Arduino | USB | Open | STI/STO path research |

---

## 2. Hardware tool matrix (J3-centric)

| Device | Vendor | Function | Emulation | Datalog | Read stock EEC | Notes |
|--------|--------|----------|-----------|---------|----------------|-------|
| QuarterHorse (QH) | Moates | J3 ROM substitute + USB | Real-time (bumpless) | Yes (high rate; needs def/patch) | Yes (fw ≥1.6, in-vehicle power) | Modes 0–5; battery-backed RAM |
| F3 / F3v2 / F3v3 | Moates | J3 chip module | No (static image) | No | Via programmer | Clean J3 critical |
| Jaybird | Moates | F3 programmer | No | No | No (F3 only) | Cheap chip path |
| Burn2 + F2A + F2E | Moates | Multi-mfg programmer | No | No | Yes (F2E) | Multi-brand shops |
| Destiny / F8 | Moates / DP Tuner | 8-tune J3 module | No | No | No (encrypted write-only) | In-situ program |
| TwEECer / TwEECer RT | TwEECer | J3 substitute + USB | Limited RT | Yes (16 params / 32-byte modes) | Host strategy locked | CalEdit ecosystem |
| TI Performance J3 | TI Performance | J3 chip + programmer | No | No | Chip path | BE support documented |
| Rotary switch | Moates | Multi-tune select | N/A | N/A | N/A | EEC-IV multi single-bank modes |

**Safety FACT (vendor docs):** Always remove key / power down before mating/unmating J3 devices—risk of frying EEC or adapter.

---

## 3. Binary size / bank rule of thumb (BE Help)

| Years (approx.) | Banks | Typical image size | Notes |
|-----------------|-------|--------------------|-------|
| 1986–1995 | 1 | 56 KB | Classic EEC-IV single bank |
| 1996–1998 | 2 | 88 KB or 112 KB | Early multi-bank / EEC-V transition |
| 1999–200x | 4 | 216 KB or 224 KB | Four-bank |

**FACT:** BE Help states there are exceptions.  
**Emulator:** Bank select and external address decoding must be strategy/hardware specific—see [`../04-memory-map/`](../04-memory-map/).

---

## 4. Free Binary Editor strategies (Moates snapshot, 2018-01-03)

**Source:** Moates Ford strategies page (gathered from eecanalyzer strategies list; **not** guaranteed current).

| Strategy | Typical application notes (Moates) |
|----------|-----------------------------------|
| CBAZA | 94–95 Mustang/Cobra V8 |
| CDAN4 | 96–97 Mustang/Cobra 4.6, others |
| ELK1 | Check |
| U2L1 | Check |
| FBJR3 | Check |
| GUF1 | Fox MAF auto |
| GUFA | Fox MAF (Cali?) |
| GUFB | Fox MAF manual |
| HWAD4 | Check |
| KMAK6 | Check |
| LA | Check |
| LA3 | Check |
| LB2 | Check |
| LHBH1 | Check |
| LUX0 | 87–88 Mustang 5.0 SD |
| NVMG8 | Check (AU often separate) |
| PE | Check |
| VEX1 | 94–95-ish MAF trucks |
| VHAF7 | Check |
| VP1 | Check |

**Premium authors (examples):** Core Tuning (coretuning.net); Derek Fenwick (`.cry`, ~$25/strategy, machine-code registration).

---

## 5. Example catch code ↔ strategy (common US)

| Catch / box code | Strategy | Notes |
|------------------|----------|-------|
| A9L | GUFB | 88–92 Mustang 5.0 manual MAF (community baseline) |
| A9M, A3M, A3M1, A3M2, D3D1, S0Z, X3Z | GUFB | Same strategy family (TunerPro GUFB.xdf list) |
| A9P, A9T, C3W, … | GUF1 | Fox MAF auto family |
| 8LD, A9S | GUFA | Related Fox MAF |
| DA1, DB1 | LUX0 | 87–88 speed density Mustang |
| T4M0, J4J1, U4P0, … | CBAZA | 94–95 SN95 5.0 |
| CDAN4 bins | CDAN4 | 96–97 modular (full bin note on XDF) |

**FACT:** Multiple catch codes share one strategy code; strategy defines algorithms + memory layout; catch code is a calibration data set.

---

## 6. TunerPro official Ford XDF snapshot (tunerpro.net)

| ID | XDF | Applications (catalog text) |
|----|-----|-----------------------------|
| GUFB | GUFB.xdf | A9L, A9M, A3M family, Cobra X3Z, etc. |
| GUFA | GUFA.xdf | 8LD, A9S |
| GUF1 | GUF1.xdf | A9P, A9T, C3W, … |
| LUX0 | LUX0.xdf | DA1, DB1 |
| CBAZA | CBAZA.xdf | T4M0, J4J1, … |
| CDAN4 | CDAN4.xdf | 96–97 4.6/3.8 (256k full binaries) |
| CRAJ0 | CRAJ0.xdf | 98 3.8/4.6 |
| T23B | T23B.xdf | LA3/LB3 2.3 Turbo |
| NVMG8 | NVMG8.xdf | AU Falcon 5.0 |
| HWAD3, N4AGB | … | AU 4.0 |
| FBFG2 | External (efidynotuning) | Broad 1983–2017 claim |

Local copy: `../10-sources/GUFB.xdf`.

---

## 7. BE strategy XLS worksheets (from Help §7)

| Worksheet | Purpose |
|-----------|---------|
| Scalars | Single values: address, size, signed, equation, min/max, enums |
| Functions | X–Y curves; dual addresses/equations for axes |
| Tables | 2D maps; row/col links to function KEYs; config bits |
| Levels | UI filters (1–120) |
| Payload | Datalog PIDs (addresses, equations, bit flags) |
| TwEECer | Patch bytes + polling parameters for TwEECer logging |
| QHorse | Patch bytes + DatalogOffset, LTMTB*, RAM bank, AutoGenerate |
| Config | Checksum range, PCMType (`EEC_56K`…), owner fields, KAM table starts |

---

## 8. QH modes (BE Help §5.2)

| Mode | Behavior |
|------|----------|
| 0 | QH disabled; factory tune; limited monitor (no low internal addresses) |
| 1 | 4× single-bank with physical switch |
| 2 | 4× single-bank, software select (**recommended** single-bank) |
| 3 | Four 2-bank cals, software select (**recommended** 2-bank) |
| 4 | One 4-bank cal (**recommended** 4-bank) |
| 5 | 4× single-bank switch; pos 1 follows BE selection |

**Patch requirement FACT:** Internal CPU RAM (≤0xFF EEC-IV / ≤0x1FF multi-bank) needs patch to shadow to external RAM for QH to log.

---

## 9. Open-source repository index (OpenEEC + related)

| Repo | Content |
|------|---------|
| tvrfan/EEC-IV-disassembler | SAD core + docs + binaries |
| OpenEEC-Project/SAD806x | C# GUI disassembler/analysis |
| OpenEEC-Project/EEC-IV-disassembler | Fork of SAD |
| OpenEEC-Project/Useful-Docs | MCS-96, Cloud notes, EEC-IV manuals |
| OpenEEC-Project/Strategy-Documents | GUFB, CDAN2, LHBH1, CRAI8 |
| OpenEEC-Project/EECSucka-Archive | Andrew March archive |
| OpenEEC-Project/vbf_collection | Later Ford VBF (EEC-V+ era) |
| OpenEEC-Project/Ghidra-EEC-806x | Fork of mercury64 module |
| OpenEEC-Project/EEC-Reader | Python reader (see repo) |
| OpenEEC-Project/EEC-IV-SD44-47 | Board files SD44/47 |
| OpenEEC-Project/Getting-Started | Tuning start docs |
| OpenEEC-Project/ford-eec-iv-diagnostic | Fork of babroval |
| babroval/ford-eec-iv-diagnostic | DCL hardware/software |
| mercury64/Ghidra-EEC-806x | Upstream Ghidra module |
| flxkrmr/eec-iv-reader-gui | Reader GUI |
| flxkrmr/eec-iv-reader-arduino | Reader firmware |

---

## 10. Community knowledge hubs

| Hub | Strength | Weakness |
|-----|----------|----------|
| eectuning.org | Largest EEC DIY + EECGeeks RE | Hosting uptime; aging threads |
| pcmhacking.net | Hardware RE depth (IV/V) | Broader multi-OEM noise |
| Moates support + shop guides | Hardware procedure quality | Strategy lists lag software |
| eecanalyzer.net | BE/EA authority | Commercial focus |
| tunerpro.net | Free XDF aggregation | Accuracy disclaimer; not Ford-first |
| OpenEEC GitHub | Durable primary files | LFS gotchas; uneven activity |
| Historical lists (Cloud era) | Origin of public RE | Defunct mail hosts |

---

## 11. Emulator work products to extract from tools

| From tool | Extract for emulator |
|-----------|----------------------|
| SAD listing | Vector tables, ISR entry, fixed I/O register use, lookup-table walkers |
| BE/XDF addresses | Cal region layout, scalar encodings (e.g. `/512`), table majorness |
| GUFB strategy book | Control law naming, expected I/O behavior |
| Cloud / MCS-96 docs | Opcode differences, HSI/HSO, interrupt priorities |
| QH/TwEECer patch docs | Which addresses are on-chip vs off-chip (I/O side effects) |
| DCL map | Diagnostic transaction sequences |
| J3 pinout (Cloud TOC) | External bus substitution model for “ROM disable” |
