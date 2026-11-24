# Cross-Reference

**Last updated:** 2026-11-21  
**Role:** Topic map, chip/calibration matrices, emulator dependency graph, and conflict index for the research corpus.

---

## 1. Topic map (concepts → files)

Paths are relative to `research/`.

### System & software architecture

| Concept | Primary notes | Supporting |
|---------|---------------|------------|
| EEC-IV system overview | `01-eec-iv-system/technical-notes.md` | `01-eec-iv-system/tables.md`, `README.md` |
| SAE 820900 design paper (abstract only; body paywalled) | `01-eec-iv-system/sources.md` S3, `technical-notes.md` §2.2.1 | `open-questions.md` acquisition log; `02-processors/8061/` design goals |
| Strategy vs calibration | `01-eec-iv-system/strategy-vs-calibration.md` | `09-calibrations/strategy-structure.md`, `07-tools-and-community/definition-formats.md` |
| Catch code / strategy name / part number | `09-calibrations/README.md`, `strategy-structure.md` | Per-cal `1GAA/`, `1GAB/`, `BABY/` |
| Scalars / functions / tables | `09-calibrations/strategy-structure.md` | Cloud notes; `04-memory-map/a9l-calibration-addresses.md` |
| GUFB / A9L reference strategy | `04-memory-map/a9l-calibration-addresses.md` | `10-sources/pdfs/GUFB-strategy-book.txt`, `10-sources/GUFB.xdf` |
| J3 / M-Bus override | `11-j3-interface/README.md` (protocol, procedures, hardware spec) | `01-eec-iv-system/technical-notes.md` §5.6, `02-processors/8061/pinout.md`, `07-tools-and-community/hardware-tools.md` |
| **M-Bus protocol / electrical timing (DI·IT·STB, SPC/DAR, AC)** | `05-hardware-io/io-timing.md` §7.2-7.3 (AC tables re-read from the images, 12-20 MHz); `02-processors/8061/technical-notes.md` §5, `tables.md` §17 | Arch. Manual App. A (`10-sources/8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf`); `01-eec-iv-system/` §5.2; BeagleBoard PRU thread |
| KAPWR / KAM | `04-memory-map/kam-and-adaptive.md` | `01-eec-iv-system/`, `06-diagnostics/` |
| LOS / limp hardware | `01-eec-iv-system/technical-notes.md` §7.3 | `05-hardware-io/`, `06-diagnostics/` (FMEM/HLOS) |

### Processors

| Concept | Primary notes | Supporting |
|---------|---------------|------------|
| 8061 core | `02-processors/8061/technical-notes.md` | `tables.md`, `pinout.md`, `interrupt-vector.md` |
| 8065 core & banking | `02-processors/8065/technical-notes.md` | `emulator-deltas.md`, `tables.md` |
| 8096 / MCS-96 cousin | `02-processors/8096/technical-notes.md` | `8096-vs-8061-delta.md` |
| PSW / zero reg / SP | `03-instruction-set/technical-notes.md` | Per-CPU technical notes |
| Register file size wording | `02-processors/8061/open-questions.md` §11 | `01-eec-iv-system/` conflict table |

### Instruction set

| Concept | Primary notes | Supporting |
|---------|---------------|------------|
| Opcode map / mnemonics | `03-instruction-set/tables.md` | Ford pocket scans `10-sources/EEC-IV_hbook/` |
| Addressing modes | `03-instruction-set/addressing-modes.md` | `technical-notes.md` |
| Interrupt vectors (ISA view) | `03-instruction-set/interrupt-vector.md` | `02-processors/8061/interrupt-vector.md` |
| **IRQ entry/exit micro-sequence (PC-only frame, RETI vs RETEI, I bit)** | `03-instruction-set/interrupt-vector.md` §2.3–4, §3.3–6 | `03-instruction-set/technical-notes.md` §6; `08-emulator-notes/interrupt-and-timer-model.md` §5; pocket C9–C10 |
| RETI / RETEI / BANK* / ROMBANK | `03-instruction-set/technical-notes.md` | `02-processors/8065/emulator-deltas.md` |
| State times / timing tables | `03-instruction-set/technical-notes.md` §1.3 | Ford pocket guide; `02-processors/8061/`; crystal scaling and I/O times in `05-hardware-io/io-timing.md` §1 |
| SAD decoder oracle | `07-tools-and-community/disassembly-toolchain.md` | `10-sources/SAD_Core.cpp`, `SAD_core.h` |

### Memory map

| Concept | Primary notes | Supporting |
|---------|---------------|------------|
| 64 KiB map (8061) | `04-memory-map/technical-notes.md` | `01-eec-iv-system/tables.md` |
| SFR map | `04-memory-map/tables.md` | `02-processors/8061/tables.md`, Cloud Table 14 |
| KAM size / adaptive cells | `04-memory-map/kam-and-adaptive.md` | GUFB Ch.22; open questions |
| 8065 banks / ROMBANK | `02-processors/8065/technical-notes.md` §4 | `04-memory-map/`, `08-emulator-notes/rom-load-and-bin-format.md` |
| Companion memories 8361/8763/81C61 | `01-eec-iv-system/technical-notes.md` §5.2 | `02-processors/8061/`, Architecture Manual |

### Hardware I/O

| Concept | Primary notes | Supporting |
|---------|---------------|------------|
| **Port and timing limits, 8061 vs 8065** (timers, HSO, HSI, LSO, BIDI, A/D, interrupts, watchdog, CART/DCL, DUCE; crystal per image; per-strategy software rates; emulator model) | `05-hardware-io/io-timing.md` | reports, runs and tools in `05-hardware-io/io-timing/`; `02-processors/*/` |
| HSI / HSO / ADC / LSO | `05-hardware-io/technical-notes.md` | `05-hardware-io/io-timing.md`, `02-processors/*/`, `08-emulator-notes/interrupt-and-timer-model.md` |
| **HSO command encode + CAM match (8061)** | `02-processors/8061/tables.md` §7 | `02-processors/8061/technical-notes.md` §6.4; emulator `08-emulator-notes/interrupt-and-timer-model.md` §4 |
| Sensors (TPS, ECT, MAF, MAP, …) | `05-hardware-io/technical-notes.md` | `signal-characteristics.md`, `tables.md` |
| TFI PIP/SPOUT / EDIS SAW | `05-hardware-io/` | `01-eec-iv-system/` ignition section |
| Injectors / ISC / EGR / FP | `05-hardware-io/` | LOS tables in `01-eec-iv-system/tables.md` |
| 60-pin harness examples | `01-eec-iv-system/tables.md` §9 | `05-hardware-io/tables.md` |
| Board-level hardware (module families, custom ICs, crystals, connectors, ROM demand) | `05-hardware-io/boards/eec-iv/README.md`, `05-hardware-io/boards/eec-v/README.md` | part number 96BP-12A650-AA (reported as a blank EEC-V module): `05-hardware-io/boards/eec-v/blank-96bp/` |
| Native EDIS strategies (ANY1, CZAJL/DZA1, CZAW0, GHAJ0/ANTI, VET1) | `05-hardware-io/edis-native/README.md` | `edis-native/ANY1.md`, `ANY1-vs-BOA.md`; draft ledger `09-calibrations/58665f2f/ledger-draft.toml` |

### Diagnostics

| Concept | Primary notes | Supporting |
|---------|---------------|------------|
| KOEO / KOER / Continuous | `06-diagnostics/technical-notes.md` | `tables.md` |
| STI / STO / MIL / STAR | `06-diagnostics/` | `05-hardware-io/` pins 17/46/48 |
| FMEM / HLOS / hardware LOS | `06-diagnostics/technical-notes.md` | `01-eec-iv-system/` LOS |
| DTC code lists (2-/3-digit) | `06-diagnostics/tables.md` | sources |
| DCL streaming / CART / PIDs | `06-diagnostics/technical-notes.md` §14; `06-diagnostics/dcl-research/README.md` (ROM scan, register map); `dcl-research/resolved/README.md` (part 2: every rate, KOER, commands, PIDs, error bits) | `06-diagnostics/tables.md` §13–16; `emulator/docs/plans/dcl.md`; local `10-sources/pdfs/DCL_communication_map.pdf`; babroval + doncreat0r tools |
| EEC-V reflash / SCP download-execute / DMR | `06-diagnostics/scp-flash-and-debug.md` | `06-diagnostics/scp-flash/tools/` (static scan of the 39 EEC-V images: no flash erase/program routine in the strategy images) |
| EEC-V PATS / immobiliser | `06-diagnostics/pats.md` | `06-diagnostics/pats/tools/`; `emulator/docs/plans/eec-v.md` §3.7 |

### Tools & community

| Concept | Primary notes | Supporting |
|---------|---------------|------------|
| Binary Editor / defs | `07-tools-and-community/definition-formats.md` | `technical-notes.md` |
| SAD / SAD806x / Ghidra-806x | `07-tools-and-community/disassembly-toolchain.md` | GitHub links in sources |
| Moates / TwEECer / J3 hardware | `07-tools-and-community/hardware-tools.md` | `09-calibrations/rom-format.md` |
| eectuning / OpenEEC | `07-tools-and-community/sources.md` | `10-sources/` |

### Emulator

| Concept | Primary notes | Supporting |
|---------|---------------|------------|
| Emulator source and status | `../emulator/README.md` | `../emulator/docs/plans/` |
| Emulator architecture | `08-emulator-notes/technical-notes.md` | milestones M0–M9 |
| Emulator readiness assessment | `08-emulator-notes/readiness-report.md` | `00-index/READING-ORDER.md` Path B |
| ROM load / bin layout | `08-emulator-notes/rom-load-and-bin-format.md` | `09-calibrations/rom-format.md` |
| Timer / HSI / HSO model | `08-emulator-notes/interrupt-and-timer-model.md` | `02-processors/8061/` timer § |
| 8065-only emulator work | `02-processors/8065/emulator-deltas.md` | `08-emulator-notes/open-questions.md` |

### Calibrations (priority corpus)

| Concept | Primary notes | Supporting |
|---------|---------------|------------|
| 1GAA / GTAS4 | `09-calibrations/1GAA/` | `comparison.md` |
| 1GAB | `09-calibrations/1GAB/` | `comparison.md` |
| BABY | `09-calibrations/BABY/` | `comparison.md` |
| Every public strategy (catalogue, ledgers) | `09-calibrations/strategy-catalog.md` | `09-calibrations/<STRATEGY>/ledger.toml`; format `emulator/docs/plans/ledger-format.md`; `strategy-identity.md` |
| A9L (GUFB) definition: every calibration lookup | `05-hardware-io/a9l-definition/README.md` | `09-calibrations/GUFB/ledger.toml`; `05-hardware-io/a9l-tables-and-idle.md` |
| Hardware each strategy uses; strategy/module compatibility | `09-calibrations/hw-requirements/README.md` | `hw-requirements.md`, `compatibility.md`, `strategies.md` |
| ROM manifest (113 EEC-IV + 39 EEC-V + 3 unknown-layout public images; no BOA image) | `09-calibrations/roms/MANIFEST.md` | `09-calibrations/roms/public/README.md`, `public/catalog.tsv` |

### Sources archive

| Concept | Primary notes | Supporting |
|---------|---------------|------------|
| Local PDFs / scans | `10-sources/README.md` | `00-index/SOURCE-CATALOG.md` |
| Bibliography stub | `10-sources/bibliography.md` | Per-topic `sources.md` |

---

## 2. Chip feature matrix (8061 vs 8065 vs 8096)

Legend: **K** = known (cited in corpus) · **P** = partial · **U** = unknown / not verified · **N/A**

| Feature | 8061 | 8065 | 8096 (commercial) | Notes / corpus refs |
|---------|------|------|-------------------|---------------------|
| Primary role | EEC-IV | Late EEC-IV / EEC-V | General MCS-96 market | `01`, `02/*` |
| Process | HMOS (early) **K** | HCMOS III **K** | HMOS→CHMOS **K** | Ford Table 1-2 |
| Package | 40 DIP + 68 lead **K** | 68-lead only **K** | 48/68 JEDEC **K** | Not pin-compatible |
| Address space | 64 KiB **K** | 64 KiB window; 256 KiB–1 MB banked **K** | 64 KiB **K** | |
| Register file | `0012–00FF` (238 GPR) **K**; “256 B” marketing **CONFLICT** | ~992 B, 4 RAM banks to `03FF` **K** | Similar file, different SP base **K** | Prefer Ford layout |
| Stack pointer | `0010` **K** | SP `0020` + ASP `0022` **K** | `0018` typical **K** | |
| Reset PC | `0x2000` **K** | `0x2000` bank 8 **K** | `0x2080` typical **K** | |
| IRQ vector base | `0x2010–0x201F` (8) **K** | 40 vectors `n2010–n205F` **K** (Table 6-20 transcribed) | Different layout @ `2000` region **K** | `8065/tables.md` §5b |
| HSI channels | 8 **K** | 8 + edge/mode reg **K** | 4 (shared pins) **K** | |
| HSI FIFO depth | 11 + holding = 12 events **K** (HWREF 5-3.7) | 15 + holding **K** | Different **K** | `05-hardware-io/io-timing.md` §2.3 |
| HSO channels | 10 **K** | 10 pins; expander to 16 class **K** | 6 **K** | |
| HSO CAM slots | 12 **K** | 32-slot CAM, 30 command slots (#26-#29 usable as event counters) **K** | 8 class **K** | Do not mix; `io-timing.md` §2.2 |
| ADC | 10-bit, 13 ch (68-pin) **K**; 176 states **K** | 16 ch, dual start, S/H **K**; 174 states **K** (8.7 µs table cell resolved) | Fewer ch; sampling later **K** | `io-timing.md` §2.6, §5.1 |
| Master timer | 16-bit; tick every **12** states = 36/f_xtal **K** (Ford) | 24-bit master, tick every **32** states = 96/f_xtal, + 16-bit alt **K** | Timer1 often 8 states **K** | Resolves Cloud 2.4 µs @ 15 MHz; `io-timing.md` §2.1 |
| State time | XTAL÷3 **K** | XTAL÷3 **K** | 8096 ÷3; 80C196 ÷2 **K** | |
| Max clock (docs) | 5–18 MHz **K**; images built for 12, 15 or 18 MHz **K** (ROM) | 7.5–20 MHz **K**; community **24 MHz** EEC-V **CONFLICT** | Family-dependent **K** | Configurable; `io-timing.md` §1 |
| Bank opcodes | No **K** | BANK0–3, ROMBANK **K** | No **K** | |
| RETI family | `F1` RETI **K** | `F1` RETEI **K** | Different exit **K** | |
| Opcode `FF` | NOP **K** | NOP **K** | RST **K** | Emulator trap |
| Opcode `E3` | unused **K** | unused **K** | BR **K** | |
| Memory bus | M-Bus + slave PC **K** | M-Bus + bank selects **K** | ALE/RD/WR mux **K** | |
| On-chip program ROM | None **K** | None (external) **K** | Optional **K** | |
| Serial | Port expander / companion CART **P** | CART / SCP / companions **P** | MCS-51-like UART **K** | |
| Watchdog | Write `0005` **K**; 46,080-49,152 states **K** | 122,880-131,072 states, off until first write, reset-cause bit **K** | Concept transfers **K** | Reset values and conflicts: `io-timing.md` §2.8, §2.12 |
| DUCE / DARC / EBC | Companion late family **P** | Documented companions **P** | N/A | Era / module-dependent |
| Full M-Bus electrical timing | **Measured** from J3 captures (`11-j3-interface/mbus-protocol.md` §3) | DC levels + modes extracted (HWREF 5-65, App. A); AC Tables A-5..A-8 at 12/15/18/20 MHz re-read from the page images (`05-hardware-io/io-timing.md` §7.3) | N/A (different bus) | Blocks J3 slave emu |
| Full per-op state table | Pocket guide **K** for many ops | Pocket + Software Manual **P** | Intel handbooks **K** | Cycle-accurate still **P** |
| Second sources | Intel, Toshiba 6126/27, Motorola **K** | Intel / Motorola marks **P** | Intel **K** | Motorola “slip spec” lore |

---

## 3. Calibration matrix (1GAA / 1GAB / BABY)

| Attribute | 1GAA | 1GAB | BABY |
|-----------|------|------|------|
| Catch code | 1GAA | 1GAB | BABY |
| OE / eng part (12A650) | 91GB-…-**AA** | 91GB-…-**AB** (some reman list OE **AA** — **CONFLICT**) | 91GB-…-**AC** |
| Hardware code | EEC-IV **EMA-100** | EMA-100 | EMA-100 |
| Engine / vehicle | Cosworth **BOA** 2.9 24V; Scorpio/Granada | Same | Same |
| Years (catalog) | 91–93 | 91–93 | 91–93 |
| Market | Europe | Europe | Europe |
| Strategy name | **GTAS4** (FACT, sailorbob / eectuning) | **UNKNOWN** (family INFERENCE: GTAS4/6) | **UNKNOWN** (family INFERENCE) |
| Processor | 8061-class **INFERENCE** (single-bank EEC-IV) | Same | Same |
| PATS | No (field report family) | INFERENCE no | No (field report) |
| Ignition class | EDIS-6 (community BOA) | Same expected | Same expected |
| Public dump | **None** | **None** | **None** |
| Repo path / sha256 | N/A | N/A | N/A |
| Def availability | GTAS4 named; no public download | Unknown | Rumored sailorbob def; not public |
| Notes folder | `09-calibrations/1GAA/` | `09-calibrations/1GAB/` | `09-calibrations/BABY/` |

**Related non-targets (do not confuse):** EXIT (BOB), AMOK (EEC-V 2.9 24V), ANTI/GHAJ0 (Escort RS Cosworth I4 — Moates lists GHAJ0; passionford has historical ANTI bin+def), A9L/GUFB (US Mustang — ISA reference only).

**Acquisition status (2026-08-03 dump hunt):** Public **1GAA/1GAB/BABY** binaries still **missing** (web, GitHub, archive.org CDX). **FACT:** private TwEECer J3 dumps of **1GAA** existed (eectuning t=17477, t=21282) but were never hosted; size/sha256 unknown. Path remains a J3 read of a physical EMA-100, if one is obtained (none is held). Full query log + owner leads: `09-calibrations/roms/MANIFEST.md`. Emulator ISA work can use public **A9L/GUFB** until any BOA dump lands.

---

## 4. Emulator dependency graph

What corpus areas **block** which emulator layers. Arrows mean “depends on / blocked by incomplete knowledge of.”

```
                    ┌─────────────────────────────┐
                    │  Host harness / test ROMs   │
                    │  (09-calibrations, tools)   │
                    └──────────────▲──────────────┘
                                   │
┌──────────────────────────────────┴──────────────────────────────────┐
│                         PERIPHERALS (P1)                            │
│  HSI FIFO · HSO CAM · ADC · WD · LSO · ports · STI/STO · plant stubs│
│  Docs: 05-hardware-io, 08 interrupt-and-timer-model, 06-diagnostics │
└──────────────────────────────────▲──────────────────────────────────┘
                                   │ SFR / IRQ
┌──────────────────────────────────┴──────────────────────────────────┐
│                    INTERRUPT CONTROLLER                             │
│  mask/pending/priority · vectors · RETI/RETEI entry/exit            │
│  Docs: 02/8061 interrupt-vector, 03 interrupt-vector, 08 model      │
└──────────────────────────────────▲──────────────────────────────────┘
                                   │
┌──────────────────────────────────┴──────────────────────────────────┐
│                         CPU CORE (P0)                               │
│  decode · RALU · PSW · register file · prefixes FE/ALT · banks*     │
│  Docs: 03-instruction-set, 02-processors/{8061,8065}                │
└──────────────────────────────────▲──────────────────────────────────┘
                                   │
┌──────────────────────────────────┴──────────────────────────────────┐
│                           MEMORY                                    │
│  ROM image load · ext RAM · KAM · SFR side effects · 8065 banks*    │
│  Docs: 04-memory-map, 08 rom-load-and-bin-format, 09 rom-format     │
└─────────────────────────────────────────────────────────────────────┘
  * 8065 multi-bank path: Table 6-6 + 40-vector map transcribed (2026-08-03); V1 built in the emulator
    (`emulator/docs/plans/eec-v.md`; V2-V5 planned)
```

### 4.1 Blocks **CPU core** (instruction-accurate)

| Dependency | Status | Corpus |
|------------|--------|--------|
| Opcode map + addressing modes | **Strong** (Ford pocket guide) | `03-instruction-set/` |
| PSW flags + zero reg + SP | **Strong** | `02-processors/8061/`, `03/` |
| RETI / interrupt entry stack frame | **Partial** (push order / I-bit) | open questions |
| FE prefix (SIGND / ALT on 8065) | **Partial** | `03/`, `8065/` |
| Odd-address word ops | **Unknown** | open questions |
| Full cycle table per op×mode | **Partial** (tables exist; not all cross-checked) | Ford C-section |
| 8065 BANKn / ROMBANK / dual stack | **Table 6-6 + 40-vector Table 6-20 transcribed** | `8065/tables.md` §5a–5c |

### 4.2 Blocks **peripherals / system run**

| Dependency | Status | Corpus |
|------------|--------|--------|
| Master timer tick (12 states = 36/f_xtal @ 8061; 32 states @ 8065) | **Resolved in Ford notes** | `02-processors/8061/`, `05-hardware-io/io-timing.md` §2.1 |
| HSI FIFO depth + pop order | **Resolved:** 11 + holding = 12 events; pop on the 0x0D read | HWREF 5-3.7; `05-hardware-io/io-timing.md` §2.3 |
| HSO command encoding bitfields | **Incomplete** | open questions **HIGH** |
| ADC conversion protocol | **176 states 8061**; 8065 times **CONFLICT** | `02/`, `05/` |
| Watchdog kick / POR SFR values | **Partial** | open questions |
| KAM base/size per module | **LEAN resolved** — 128 B chip / 512 B window / 2K 2nd-gen | `04/kam-and-adaptive.md` §3 |
| STI/STO self-test timing | **Good secondary** | `06/` |
| DCL / CART streaming protocol | **Traced** (part 2: every rate and KOER on X1L and ZA0; commands, PIDs, error bits) | `06/` §14 + tables §13–16; `06-diagnostics/dcl-research/resolved/`; DUCE MMIO still thin in `05/` |
| M-Bus electrical (J3 slave only) | **Mostly done** | See `11-j3-interface/` (state machine, measured timing, DC levels) |
| Production ROM dumps for priority cals | **Missing** | `09/` |

### 4.3 Suggested build order (from corpus)

1. ISA + register file + timer + RETI → M0–M2 (`08` milestones).  
2. HSI/HSO enough for PIP→injector/spark log → M3.  
3. KOEO / STO on A9L-class dump → M4.  
4. 8065 banking + 40 IRQ → M5.  
5. Cycle/trace validation → M6.

---

## 5. Conflicting claims register (summary)

Full narrative: [`CONFLICTS.md`](./CONFLICTS.md).

| ID | Topic | Claim A | Claim B | Resolution / status |
|----|-------|---------|---------|---------------------|
| CF-KAM | KAM size | 128 B chip (Cloud prose) | 512 B map @ `0A00` (Cloud figure); also 2K 81C61 | **LEAN resolved** — 6303 vs window vs 2nd-gen 2K; see `04/kam-and-adaptive.md` |
| CF-TIMER | Timer tick narrative | Cloud “2.4 µs” without the factor stated | Ford: +1 every **12** states = 36 crystal periods (= 2.4 µs @ 15 MHz); 8065 every 32 states | **Resolved** (CONFLICTS.md CF-TIMER) |
| CF-RAM | “256 bytes RAM” | Marketing = 256 B internal RAM | Ford: 238 GPR + SFR/zero/SP | **Prefer Ford map** |
| CF-MUL | Unsigned mul/div on 8061 | Cloud older: “not in 8061” | Ford: `ML*`/`DIV*` unsigned; signed via `FE` | **Prefer Ford** |
| CF-BANK | Bank opcodes on 8061 | Early Cloud confusion with 8063 | 8065-only in later Cloud + Ford | **8065 only** |
| CF-FF | Opcode `FF` | 8096 RST | 8061/5 NOP | **NOP for 806x** |
| CF-CLK65 | 8065 clock | Ford table 20 MHz | Community 24 MHz EEC-V | **Configurable crystal**; per-image crystal ROM-decidable (`io-timing.md` C21) |
| CF-ADC65 | 8065 A/D time | 8.7 µs table | 26.1 µs prose | **Resolved:** 174 states (`io-timing.md` §5.1) |
| CF-PIP | PIP @ 1000 RPM | Cloud 45–55 Hz all cyl | Geometry → V8 ≈ 66.7 Hz | **Open** — measure |
| CF-FUEL | A9L base fuel addr | Prose `76F0` | Tables `7BF0` | **Resolved: `7BF0`** (CPU 0x9BF0; GUFB ledger) |
| CF-WOT | A9L WOT fuel mult | Prose `7680` | Table `7B80` | **Resolved: `7B80`** (CPU 0x9B80; GUFB ledger) |
| CF-CYL | Cylinder balance pass | Ford service **90** | SMP/popular **99** | **Prefer 90** |
| CF-1GAB | 1GAB part letter | AB on VM lists | Some reman show OE AA | **Open** — photo sticker |
| CF-DUAL | Dual 8065 modules | chipsetc claim | Unverified | **Open** |
| CF-IRQ32 | 32 of 40 IRQs | Wikipedia HSI/HSO | Ford: 32 to HSO functions | **Prefer Ford** |

---

## 6. Quick navigation

| Need | Go to |
|------|-------|
| Glossary | [`GLOSSARY.md`](./GLOSSARY.md) |
| Unified sources | [`SOURCE-CATALOG.md`](./SOURCE-CATALOG.md) |
| Conflict detail | [`CONFLICTS.md`](./CONFLICTS.md) |
| Corpus overview | [`../README.md`](../README.md) |
| Emulator blockers | [`../08-emulator-notes/open-questions.md`](../08-emulator-notes/open-questions.md) |
| 8065 checklist | [`../02-processors/8065/emulator-deltas.md`](../02-processors/8065/emulator-deltas.md) |
