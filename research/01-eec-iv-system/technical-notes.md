# Ford EEC-IV System Architecture — Technical Notes

**Topic:** `eec-iv-architecture`  
**Last updated:** 2026-08-03  
**Epistemic labels:** **FACT** (cited), **INFERENCE** (reasoned from facts), **UNKNOWN** (not verified / conflicting)

---

## 1. Scope and terminology

This note covers **system-level** architecture of Ford’s Electronic Engine Control IV (EEC-IV) family as used on production vehicles from first introduction (~1983) through the mid-1990s transition into EEC-V. Chip microarchitecture deep-dives live under [`../02-processors/`](../02-processors/); opcode tables under [`../03-instruction-set/`](../03-instruction-set/); diagnostics under [`../06-diagnostics/`](../06-diagnostics/).

### 1.1 Naming conventions used in this corpus

| Term | Meaning |
|------|---------|
| **EEC / ECU / PCM** | Engine/powertrain control module (Ford often used EEC, later PCM) |
| **MCU** | Microcontroller unit (8061/8065 chip + companion memory) as used in community notes |
| **Strategy** | Algorithms + memory map + control logic (community “definition”); e.g. **GUFB** |
| **Calibration** | Data tables/scalars that parameterize a strategy; also “catch code”, “tare tag”, “binary”; e.g. **A9L** |
| **KAM** | Keep-Alive Memory — battery-backed RAM for DTCs, adaptive data |
| **KAPWR** | Keep-Alive Power — always-hot low-current battery feed to KAM |
| **VPWR** | Switched vehicle power to the module (via EEC power relay / ICM on later cars) |
| **HSI / HSO** | High-Speed Input / High-Speed Output co-processors on 8061 family |
| **LSO** | Low-Speed Output (slower digital outputs) |
| **PIP / SPOUT** | Profile Ignition Pickup / Spark Output (TFI path) |
| **TFI / TFI-IV** | Thick Film Integrated ignition module companion |
| **EDIS** | Electronic Distributorless Ignition System (36-1 CPS preprocessor) |
| **KOEO / KOER** | Key On Engine Off / Key On Engine Running on-demand self-test |
| **LOS** | Limited Output Strategy (limp-home when CPU/watchdog fails) |
| **J3** | Service/test edge connector exposing M-Bus for external PROM/calibrator |
| **M-Bus** | 8061 multiplexed burst memory bus (MB0–MB7 + control) |
| **Catch code** | Short factory calibration ID stamped/used in service (A9L, DA1, …) |

**KE-memory:** **UNKNOWN** as a formal Ford part name in English service literature searched for this note. Searches for “KE memory” / “KE-memory” / “KE RAM” in EEC-IV context did not yield a distinct non-KAM device. **INFERENCE:** community or non-English notes may use “KE” as shorthand for keep-alive energy/memory (KAM/KAPWR). Treat KAM as the battery-backed RAM class unless a primary datasheet for “KE” appears. See [open-questions.md](./open-questions.md).

---

## 2. Historical placement in the Ford EEC lineage

### 2.1 Predecessors (context only)

**FACT** (Wikipedia *Ford EEC*, secondary):

- **EEC-I / EEC-II:** Toshiba TLCS-12 12-bit processor; external memory module; feedback carburetor era.
- **EEC-III (≈1980–83):** Motorola custom 8-bit-ish processor with paged address space; Duraspark III ignition; TBI or feedback carb.

### 2.2 EEC-IV introduction

**FACT** (Cloud *Technical Notes*, 1998; Wikipedia *Ford EEC*):

- Design work began **~1978**; production introduction **1983** (often cited first application: **1.6L Escort/Lynx/EXP/LN7 EFI**).
- Rapid expansion: 1984+ multi-cylinder truck/car engines; became the dominant Ford US gas-engine controller through the early/mid 1990s.

**FACT** (SAE Mobilus abstract/metadata for **SAE 820900**, Hagen & Wilkie, Ford, 1982; DOI [10.4271/820900](https://doi.org/10.4271/820900); accessed 2026-08-03):

- Primary contemporary OEM design paper: *EEC-IV Tomorrow’s Electronic Engine Controls Today*.
- Announces 1982/1983 introduction of fourth-generation EEC-IV on **1983 1.6L EFI** Escort / Lynx / EXP / LN7.
- Positions EEC-IV as planned for **capability, flexibility, cost/reliability** under Federal + consumer pressure on **emissions, economy, and performance** across Ford powertrain and fuel-delivery systems **through the 1980s**.
- Paper structure (per abstract): (1) electronic engine-control technology trends leading to EEC-IV, (2) review of EEC-IV capabilities and features, (3) projection of future powertrain control requirements that could still fit the EEC-IV design envelope.
- **Full body PDF is not in this corpus** (SAE paywall). Do **not** treat Cloud’s MCU design-goal list as a verified 820900 transcript — Cloud himself lacked a copy in 1997 and only pointed readers at the paper. See [sources.md](./sources.md) S3 and [open-questions.md](./open-questions.md).

**FACT** (Wikipedia *Ford EEC*): Early production modules used a unique edge-card connector and 40-pin DIP with limited I/O and a single 8K MROM + 128B RAM memory device; later abandoned for reliability; subsequent modules used 68-pin packages and larger memory (e.g. 32K MROM + 1K RAM class configurations).

### 2.2.1 Design-goals narrative: SAE 820900 vs Cloud (epistemic split)

| Claim | Label | Source |
|-------|-------|--------|
| First apps: 1983 1.6L EFI Escort/Lynx/EXP/LN7 | **FACT** | SAE 820900 abstract; Cloud overview |
| EEC-IV sized for 1980s emissions/economy/performance across Ford powertrains | **FACT** | SAE 820900 abstract |
| Paper covers trends + capabilities + future requirements within design envelope | **FACT** | SAE 820900 abstract |
| Design started ~1978 | **FACT** (Cloud) / **UNKNOWN** vs 820900 body | Cloud only until PDF |
| Custom 8061+8361 two-chip MCU with HSI/HSO, multi-ch A/D, HW mul/div, multi-level IRQ, bit/byte/word/dword, WDT, register-file architecture, large address space + min off-chip access | **INFERENCE / secondary** as “SAE goals” | Cloud *Hardware* section lists these as design goals for the custom MPU; **not verified** against 820900 body. Prefer citing **Cloud** (or Ford pocket guide for silicon facts), not SAE 820900, until PDF compared |
| Exact timer/HSI/HSO timing numbers in 820900 | **UNKNOWN** | Body not held; may or may not resolve Q1 timer questions |

**INFERENCE:** Once the PDF is acquired, priority extract targets are: (a) stated MCU/system design goals (vs Cloud’s 8-item list), (b) any block diagrams of 8061/8361 and HSI/HSO, (c) any quantitative timing or throughput claims, (d) projected 1980s feature set (diagnostics, fuel modes, ignition) for goals/timing narrative.

### 2.3 EEC-V relationship

**FACT** (Wikipedia *Ford EEC* / *Intel 8061*):

- **8065** developed by Ford Microelectronics as enhanced continuation of EEC-IV technology: memory expanded toward **1 MB** class addressing, higher clock, more I/O, more interrupts; intended to extend EEC-IV-family software lifetime.
- EEC-V modules often run multi-bank binaries; community tools treat 1-bank (≈56K), 2-bank (≈112K), 4-bank (≈256K) images.

**INFERENCE:** Many “late EEC-IV” and early “EEC-V” modules share software DNA; strategy names and bank layouts matter more than the plastic box label for reverse engineering.

---

## 3. Overall system architecture (vehicle level)

```
                    ┌──────────────────────────────────────────┐
  Battery ──KAPWR──►│  KAM / keep-alive domain                  │
                    │                                          │
  Battery ──► Relay/ICM ──VPWR──►│  EEC-IV MODULE                  │
                    │  ┌─────────┐  ┌──────────┐  ┌──────────┐ │
                    │  │ 8061/65 │◄►│ ROM/EPROM│  │ Ext RAM  │ │
                    │  │ CPU     │  │ (+ slave │  │ /KAM     │ │
                    │  │ HSI/HSO │  │  PC)     │  │          │ │
                    │  │ ADC WDT │  └──────────┘  └──────────┘ │
                    │  └────┬────┘                             │
                    │       │ power drivers / LSO / HSO        │
                    └───────┼──────────────────────────────────┘
                            │
        ┌───────────────────┼───────────────────┐
        ▼                   ▼                   ▼
   Sensors            Actuators            Ignition companion
   TPS, ECT, ACT,     Injectors (low-side), TFI (PIP/SPOUT)
   MAP/MAF/VAF,       ISC/BPA, EVR,         or EDIS (SAW/etc.)
   HEGO, VSS, KS,     fuel pump relay,
   PIP (via TFI),     thermactor, WAC, …
   switches
                            │
                    J3 service port (M-Bus + /EPROMDIS)
                    STI / STO-MIL diagnostic
                    (later: DCL data link wires)
```

### 3.1 Power domains

**FACT** (Cloud pinouts; service wiring tables):

| Domain | Typical pin role | Behavior |
|--------|------------------|----------|
| **KAPWR** | Pin 1 on many 60-pin harnesses | Continuous battery; powers KAM; module retains adaptive/DTC data with key off |
| **VPWR** | Often pins 37 & 57 | Key/relay switched main logic/driver power |
| **PWR GND** | Often pins 40 & 60 | Power grounds |
| **CSE GND / SIG RTN** | Case / signal returns | Sensor reference grounds |
| **VREF** | ~5 V sensor reference out | Power for TPS, MAP (analog), etc. |
| **IGN GND** | Dedicated ground to TFI path | Noise isolation for ignition |

**FACT** (Cloud, software section): On many **~1991+** vehicles, an **Integrated Controller Module (ICM)** (basic number family **12B577**) in the engine bay controls cooling fan, fuel pump, and EEC power distribution.

### 3.2 Module packaging evolution

**FACT** (Cloud intro):

- Early: simple **two-board** through-hole construction.
- Mid: mother/daughter board variants.
- Late EEC-IV: denser **SMT**, more complex appearance.
- All still branded EEC-IV despite P/N generation changes.
- Module thermal rating cited in notes: **80 °C continuous, 100 °C intermittent** — passenger compartment mounting preferred for longevity and J3 access.

### 3.3 Bus topology (vehicle electrical, not CAN)

**FACT:** Classic EEC-IV is **not** a CAN-based powertrain network.

Primary “buses”/links:

1. **M-Bus (internal):** CPU ↔ companion ROM/RAM; also brought out on **J3**.
2. **Sensor/actuator star wiring:** hardwired harness to PCM 60-pin (common) connector.
3. **Ignition link:** PIP in, SPOUT out to **TFI**, or SAW-style command to **EDIS**.
4. **Diagnostics:** STI / STO-MIL pulse codes; continuous monitor; later **DCL** (two additional data wires on some early-1990s models) for streaming data.
5. **Transmission:** some PCMs integrate electronic transmission control (shift solenoids, EPC, TCC) on same module (PCM rather than engine-only ECU).

**INFERENCE:** For emulator work, “bus topology” means modeling M-Bus timing + discrete I/O, not modern vehicle networks.

---

## 4. Processor variants: 8061 vs 8065 vs commercial 8096

Detail folders: [`../02-processors/8061/`](../02-processors/8061/), [`../02-processors/8065/`](../02-processors/8065/), [`../02-processors/8096/`](../02-processors/8096/).

### 4.1 Intel 8061 (primary EEC-IV core)

**FACT** (Wikipedia *Intel 8061*; Cloud *Technical Notes*):

| Attribute | Value / note |
|-----------|----------------|
| Role | Custom Ford engine controller CPU; MCS-96 family origin |
| Second sources | Toshiba (e.g. **6127**), Motorola (Ford-only production arrangement) |
| Process | ~3 µm N-MOS silicon-gate (early) |
| Packages | 40-pin DIP (reduced I/O), 68-pin LCC/flatpack (full I/O) |
| Address space | **64 KB** unified program/data |
| On-chip register file | ~**256 bytes** (addresses `0x00`–`0xFF` region; zero register at 0) |
| Stack pointer | `0x0010` (word) |
| Reset PC | **`0x2000`** |
| Interrupt vectors | **`0x2010`–`0x201F`** |
| Memory bus | **M-Bus**: 8-bit multiplexed, burst-mode, needs **slave program counter in memory devices** |
| Clock | Crystal ÷ 3 = state time; community cites **12–18+ MHz** crystals; bus ~1/3 processor clock |
| ADC | Multichannel **10-bit** (Cloud: **13** analog channels on full 68-pin class) |
| HSI | **8** pulse-measurement inputs, FIFO capture with timer |
| HSO | **10** timed outputs, CAM of pending events |
| LSO | **8** low-speed digital outputs (68-pin class) |
| Interrupts | **8** vectored priority sources |
| Watchdog | On-chip; software must kick to avoid reset / LOS path |
| Multiply/divide | Hardware; Cloud quotes ~0.8 µs 16-bit add, ~5.2 µs 16×16 mul / 32÷16 div at 15 MHz crystal |

**FACT** (Cloud design goals attributed to Ford custom MPU program):

1. I/O-intensive with high-speed digital I/O  
2. Fast multi-channel A/D  
3. Hardware multiply/divide  
4. Multi-level prioritized interrupts  
5. Bit/byte/word/double-word data types  
6. Watchdog timer  
7. Regular software architecture  
8. Large address space with minimum off-chip access penalty  

**FACT** (Cloud): Original companion was **8361** ROM (+128 B RAM); later **8763** EPROM-class and **81C61/87C61** RAM/I/O companions; OTP/UVEPROM logistics replaced pure mask ROM for multi-calibration manufacturing.

### 4.2 Intel/Ford 8065 (enhanced / multi-bank)

**FACT** (Wikipedia *Intel 8061* derivatives; Cloud opcode tables; Binary Editor docs; eectuning):

| Attribute | 8065 vs 8061 |
|-----------|--------------|
| Address reach | Memory controller → up to **~1 MB** class (vs 64 KB) |
| Register file | Expanded; Wikipedia cites **`0x0020`–`0x03FF`** in **4 banks** of registers |
| I/O map | I/O from `0x0002`–`0x001F` (expanded vs 8061) |
| Stack pointer | Wikipedia: **`0x0020`** |
| Bank opcodes | **BANK0–BANK3** (`F4`–`F6`, `FD` as BANK3 on 8065 maps), **ROMBANK** |
| Process | CMOS-class derivatives with 8063 (never production) / 8065 / later EPIC |
| Interrupts | Wikipedia: **40** channels (32 tied into HSI/HSO event system) on later part |
| Software | Enhanced ISA; intended **backward use of EEC-IV code** where possible |
| Binary sizes (community) | Often **56K / 112K / 256K** images = 1 / 2 / 4 banks of usable code/cal |

**FACT** (Cloud Table 9 / opcode notes): Bank selection opcodes are **8065-only**; tables in community notes sometimes mislabel “8063” vs “8065” — treat **8065** as the production multi-bank part.

**INFERENCE:** Emulating multi-bank EEC-V-era dumps requires 8065 bank model; pure single-bank fox-body A9L-class dumps are 8061/single-bank image space.

### 4.3 Commercial Intel 8096 (MCS-96) — cousin, not pin-compatible

**FACT** (Wikipedia *Intel 8061*; Intel MCS-96 materials):

- MCS-96 marketed as commercial derivative of 8061 technology, but **memory interface and peripherals differ substantially**.
- 8096 uses more conventional multiplexed bus / pin sharing tradeoffs; **fewer separate HSI vs HSO pins** than 8061’s fully split 8 HSI + 10 HSO.
- Much of the **instruction set is transferable** with renames/splits; Cloud documents opcode-by-opcode differences (see [`tables.md`](./tables.md) and [`../03-instruction-set/`](../03-instruction-set/)).
- **Emulator pitfall:** Do not assume 8096 HSI FIFO depth, HSO CAM size, ADC channel count, or interrupt vector map match 8061.

### 4.4 Clock / state time (emulator critical)

**FACT** (Cloud): Clock generator divides crystal by **3**; one **state time** = 3 oscillator periods. Master I/O timer clocked every state time; at **15 MHz** crystal → **2.4 µs** per state time (as stated for HSI/HSO discussion).

**FACT** (MCS-96 commercial docs, analogy): 8096 also uses crystal ÷ 3 state time; HSO CAM scan is one CAM entry per state time.

**FACT** (Cloud HSO): 12-slot CAM rotates one position per state time → full scan **12 state times** → time resolution **12 × state time** (2.4 µs × 12 = 28.8 µs at 15 MHz if those numbers apply consistently — verify against silicon notes).

**Crystal per image:** decided from the ROMs for the 8061 images (12, 15 or 18 MHz: `05-hardware-io/boards/eec-iv/rom-demand.md` §1) and for most 8065 images ([io-timing.md](../05-hardware-io/io-timing.md) §1.3, §1.3.1). **UNKNOWN:** Motorola vs Intel edge-timing differences at temperature (Cloud warns Motorola parts “slip spec” / bus loading sensitivity at high temp on 15–18 MHz parts).

---

## 5. Memory architecture

### 5.1 Unified address space (8061)

**FACT** (Cloud memory map; Wikipedia):

- Single **64 KB** address space for code and data.
- First **256** locations are on-chip register/I/O file.
- Can execute from any memory address.
- External memory required for program store (no large on-chip ROM on production 8061s per community observation).

Canonical high-level map (Cloud, cleaned; addresses hex):

| Region (approx.) | Content | Notes |
|------------------|---------|-------|
| `0000`–`00FF` | On-chip registers / special function | Zero reg, ports, ADC, timer, HSI/HSO, interrupts, SP @ `0010` |
| `0100`–`03FF`? | External RAM window (maps vary) | Cloud labels “EXTERNAL RAM (768)” etc. with uncertainty |
| `0A00`–`0BFF`? | **KAM** region (Cloud: 512 B labeled; also cites 128 B KAM chip) | **Conflict** — see below |
| `0C00`–`0FFF` | Calibration / engineering console windows (dev tools) | Lab consoles map here |
| `1000`–`1FFF` | More console / reserved | |
| `2000` | **Reset entry** | |
| `2010`–`201F` | **Interrupt vectors** | 8 vectors × 2 bytes |
| `2020`+ | Program / data ROM image | Strategy + calibration |
| `C000`–`DFFF` | Calibration console (dev) | |
| `E000`–`FFFF` | Engineering console (dev) | |

Full register-level table: [`tables.md`](./tables.md).

### 5.2 M-Bus and companion memories

**FACT** (Ford Architecture Manual Appendix A; Wikipedia *Intel 8061*; Cloud):

- M-Bus is an **interruptible burst-mode** 8-bit multiplexed bus (**MB0–MB7**) plus **STB**, **DI**, **IT**.
- Transfer rate = **f_XTAL / 3** (15 MHz → 5 MB/s peak; STB width ≈ one crystal period).
- Memory devices hold a **16-bit slave program counter (SPC)** and **16-bit data address register (DAR)**.
- **Mode matrix (DI, IT):** Load DAR / write data `(0,0)`; read data `(1,0)`; load SPC `(0,1)`; read program `(1,1)`.
- Addresses always **low then high** on two STB↓; sequential instruction fetch increments SPC; data R/W uses DAR without losing SPC.
- Word data: STB toggles DAR **A0** only; high byte of a read often sampled on **IT↑/DI↓** (not a second STB). Aligned words only.
- After branch/reset **PAT**, first new opcode is followed by **one machine state without STB** (internal wait for pipeline).
- **/EPROMDIS** tri-states onboard PROM drivers for J3/console substitute; PAUSE/RESET select ROM-dump and test-equipment Hi-Z modes.

**Deep timing + AC tables:** [`../02-processors/8061/technical-notes.md` §5](../02-processors/8061/technical-notes.md) · [`tables.md` §17](../02-processors/8061/tables.md).

**FACT** (Cloud chipset):

| Device | Role |
|--------|------|
| **8361** | Original ROM companion (8 KB program + 128 B RAM class description) |
| **8763** | EPROM-class program store with M-Bus slave PC; /EPROMDIS for J3 override |
| **81C61 / 87C61** | RAM–I/O companion; KAPWR pin on some variants |
| Later OTP / Flash | Logistics simplification; PLCC flash speculated (81C65/81C62 labels mentioned as possibilities) |

**Emulator relevance:**

- A **memory image emulator** can ignore physical M-Bus signaling if it presents a correct 64K (or banked) image and timing model.
- A **hardware-in-the-loop / ROM-substitute emulator** (J3 or pin-level) **must** implement SPC + DAR + DI/IT/STB modes and meet App. A AC numbers (~160 ns access / ~10 ns hold class at 15 MHz). Community interest example: BeagleBone PRU M-Bus slave proposal (Grey, eectuning / beagleboard forum, 2018).

### 5.3 ROM / EPROM / OTP / EEPROM / Flash

| Type | Production use | Notes |
|------|----------------|-------|
| **Mask ROM (MROM)** | Early mass production | Cheap at volume; long lead; strategy+cal fixed at fab |
| **UVEPROM / custom EPROM (8763 class)** | Development & some production | Erasable; custom M-Bus interface — **not** JEDEC 27Cxxx drop-in |
| **OTP** | Later modules | One-time programmable for calibration variety |
| **Flash** | Later EEC-IV/V era | Field reprogramming / manufacturing flexibility; community notes PLCC candidates |
| **EEPROM** | **UNKNOWN** as large program store on classic EEC-IV | Small serial EEPROM may exist on some boards for config — not verified here |
| **External J3 PROM** | Aftermarket / dealer calibrator | Asserts **/EPROMDIS**, substitutes image |

**FACT** (Wikipedia): OTP substitution for mask ROM simplified multi-code logistics.

### 5.4 Keep-Alive Memory (KAM)

**FACT** (Cloud diagnostics section):

- Introduced production-wide roughly **late 1983** for continuous DTC retention.
- Powered by **separate low-current battery connection (KAPWR)**.
- Stores fault codes (including intermittent) for service recall; also used for **adaptive** fuel/spark learning and related retained parameters.
- Cloud chip description: **128 bytes** R/W KAM chip.
- Cloud memory map diagram: **KAM (512)** at ~`0A00h` — **layered, not contradictory** (see below).

**FACT / LEAN resolution (Architecture Manual + GUFB, 2026-08-03):** 128 B = first-gen **6303** keep-alive IC; 512 B = address **window** `0A00–0BFF` (four hardwire slots); second-gen **81C61** = up to **2 KiB** KAPWR RAM (A9L class). Full matrix: [`../04-memory-map/kam-and-adaptive.md`](../04-memory-map/kam-and-adaptive.md) §3.

**FACT** (service practice, widely documented): Disconnecting battery / KAPWR clears KAM → adaptive learning and continuous codes lost; idle/fuel trims relearn after drive cycle.

**Emulator:** Need non-volatile (or optionally volatile) KAM region; power-loss semantics; software that checksums/validates KAM on boot may enter relearn or set codes if KAM corrupt (**UNKNOWN** exact validation algorithms per strategy).

### 5.5 Strategy vs calibration separation

**FACT** (Binary Editor documentation; eectuning.org community standard):

Ford EEC software is conceptualized as two layers co-resident in the binary:

1. **Strategy** (also “definition” in tools)  
   - Algorithms: fuel, spark, idle, EGR, diagnostics, transmission, scheduling.  
   - Fixed structure of code paths, table formats, pointer layouts.  
   - Named with strategy IDs: e.g. **GUFB** for many 5.0 Mustang MAF manuals (A9L family).  
   - Tooling uses strategy definition files (Excel-era `.xls` defs) to map addresses and scales.

2. **Calibration** (catch code / tare tag / tune / bin data)  
   - Scalars (injector size, idle RPM targets, limiters, …)  
   - Tables/functions (spark vs RPM×load, MAF transfer, crank fuel, …)  
   - Example catch code: **A9L** (1989–93 5.0 Mustang 5-speed MAF, Motorsport conversion base).

**FACT** (Cloud software intro):

- EEC-IV programs often described as ~**57K** class length; EEC-V larger (~114K source discussions).
- Many images begin with `FF NOP` / `FA DI` style reset prologue patterns (community observation).
- Cal pointers / table segment addresses live early after `0x2000` (strategy-dependent).
- Ford scaling heavily uses **binary point** fixed-point formats.

**INFERENCE for emulator:**

- Running a genuine dump requires correct **CPU + peripherals**, not a strategy interpreter.
- Changing “tune” without strategy change = patching data regions only (J3 chip / Moates path).
- Changing algorithms = strategy-level reverse engineering (hard; Grey’s 2018 PRU proposal aims to replace strategy with external logic while keeping EEC I/O).

**Cross-link:** [`../09-calibrations/`](../09-calibrations/), GUFB strategy notes in community sources under [`../10-sources/pdfs/`](../10-sources/pdfs/).

### 5.6 J3 service port (memory override path)

**FACT** (Cloud J3 section):

- 30-pin (15/30) **card-edge** service connector on module side.
- Exposes **M-Bus data**, control (**DI, IT, STROBE**), **/EPROMDISABLE**, **/MRESET**, **/PAUSE**, bank selects on some modules (**BS0/BS3**), KAPWR domain pins, etc.
- Aftermarket chips (Hypertech, Superchips, Moates QuarterHorse/J3, etc.) disable onboard PROM and supply alternate image — **does not break closed-loop** the way piggyback sensor spoofers do.

**Emulator relevance:** J3 is the natural **external program store** interface for development; protocol must match companion memory timing.

---

## 6. On-chip real-time I/O architecture

### 6.1 High-Speed Input (HSI)

**FACT** (Wikipedia *Intel 8061*; Cloud):

- **8 channels** of transition capture.
- On enabled edge: captures **16-bit master timer** value + **new state of all 8 pins** into a **FIFO** (Cloud: **11-deep** FIFO of 24-bit entries for 8061 notes).
- FIFO implemented in small dynamic RAM (Wikipedia).
- Can interrupt when first FIFO entry available or when next would overflow.
- Primary engine uses: **PIP / crank events**, vehicle speed, other pulsed sensors depending on calibration.

**Emulator:** Must model FIFO depth, overflow sticky bits in I/O status, co-processor timing relative to CPU reads of holding registers (`0x000B`–`0x000F` region).

### 6.2 High-Speed Output (HSO)

**FACT** (Wikipedia; Cloud):

- **10 channels** of timed output events.
- Pending events in **CAM** (Cloud: **12 slots × 24 bits**: 16-bit time + 8-bit command).
- Shared **master I/O timer** with HSI.
- Used for **injector pulse edges**, spark-related timing assistance, scheduled digital events.
- Community reverse-engineering note (Cloud, Taurus hacker quote): strategies can **run out of HSO slots** and implement software schedulers as workarounds — **undefined/fragile if emulator CAM capacity wrong**.

**Emulator:** Content-addressable match each scan; command decode side effects on pins; dual HSO interrupt priorities.

### 6.3 ADC

**FACT:**

- **10-bit** successive approximation.
- Cloud: **13 channels** on full I/O CPU.
- Non-sampling relative to some 8096 variants (Wikipedia contrast).
- Typical sensors: TPS, ECT, ACT, MAP, MAF (voltage), EVP/PFE, battery (via dividers), etc.

**Emulator:** Conversion time, channel select register, EOC interrupt, read of AD HI/LO; ratiometric VREF behavior under low VPWR is vehicle-level, not just core.

### 6.4 Low-speed and bidirectional I/O

**FACT** (Cloud 68-pin class inventory): **8 LSO**, **2 bidirectional** I/O lines, external interrupt pin, plus analog.

Used for slower actuators: relays, solenoids that are not HSO-timed, discrete switches.

### 6.5 Watchdog

**FACT** (Cloud):

- 16-bit counter increments each state time.
- Overflow **reinitializes system**.
- Software must periodically write/reset watchdog (register at write to `0x0005` region per map).
- Hardware path couples into **LOS** (below).

### 6.6 Interrupts (8061)

**FACT** (Cloud Table 13):

| Priority | Source | Vector address |
|----------|--------|----------------|
| Highest | HSI #0 | `0x201E` |
| High | HSI #1 | `0x201C` |
| High | HSO output interrupt #1 | `0x201A` |
| Low | External interrupt | `0x2018` |
| Low | HSI data available | `0x2016` |
| Low | A/D end-of-conversion | `0x2014` |
| Low | Master I/O timer overflow | `0x2012` |
| Lowest | HSO output interrupt #2 | `0x2010` |

**FACT:** Reset PC = `0x2000`. Cloud also notes “At Reset, PC = 0x2000 in Memory Bank #8” in multi-bank context — bank numbering scheme needs 8065-specific confirmation.

**Emulator:** Mask/pending registers, two-level priority hierarchy, software stack anywhere in memory for context save.

---

## 7. Power stages and actuators

### 7.1 Architecture principle

**FACT** (Cloud contributor quote): “All of the functions within the EEC, **apart from the actual power drivers**, are now found within the microcontroller…” — i.e. classic EEC-IV still uses **discrete power stages** on the PCB for high current.

**FACT** (vehicle wiring + community PCB reverse engineering, e.g. ford-trucks injector driver threads):

- Fuel injectors are typically **low-side switched**: battery/VPWR to injector high side; PCM provides **ground path**.
- Batch fire: **INJ1 / INJ2** bank outputs (pins 58/59 on many 60-pin modules).
- SEFI: per-injector drivers (more channels; may use HSO + external mux/drivers).
- HSO from CPU → logic → **driver transistors/MOSFETs** with flyback protection (zeners, clamps) documented on reverse-engineered schematics.

**UNKNOWN:** Exact silicon part numbers for injector driver arrays on each EEC family (varies widely SMT vs through-hole generations).

### 7.2 Common actuator channels (system view)

| Actuator | Typical control | Notes |
|----------|-----------------|-------|
| Fuel injectors | HSO-timed low-side | Pulse width = fuel mass command |
| Fuel pump relay | Discrete/LSO | Often via ICM on later cars; FPM monitor input |
| ISC / BPA (idle air) | Duty cycle / solenoid | Closed-loop idle |
| EGR vacuum regulator (EVR) | PWM solenoid | Position via EVP/PFE feedback |
| Thermactor TAB/TAD | On/off solenoids | Air injection management |
| Canister purge | Solenoid | Evap |
| WAC (WOT A/C cutout) | Relay/solenoid | |
| Transmission shift solenoids / EPC / TCC | Low-side / PWM | On integrated PCMs |
| Cooling fan | Via ICM/relay | ECT thresholds in cal |
| MIL / STO | Diagnostic output | Also knock threshold pulse abuse on some notes |

### 7.3 Limited Output Strategy (LOS) / limp hardware

**FACT** (Cloud LOS section — detailed hardware path for at least one module family):

- CPU watchdog pulses retrigger a **monostable (e.g. 74001MC class)** on daughterboard.
- If not retriggered in RC time constant → **LOS enable**.
- LOS path can generate **fixed-width injector pulses from PIP**, force **fuel pump ON**, turn **STO ON**, disable many solenoids, ignore inputs.
- Separate path: **low VPWR** can force LOS-like enable.
- TFI provides independent **LOS spark** at base timing if SPOUT lost (see ignition).

**Emulator / hardware dual relevance:** Software watchdog alone is insufficient to model vehicle limp behavior; discrete LOS logic is **module-family specific**.

---

## 8. Sensors and signal conditioning

### 8.1 Inventory (typical EEC-IV gasoline)

| Sensor / switch | Electrical class | Role |
|-----------------|------------------|------|
| **PIP** (via TFI) | Digital pulsed | Crank position / speed; signature tooth for SEFI cyl ID |
| **TPS** | Analog ratiometric | Throttle angle, tip-in, WOT detect |
| **ECT** | Thermistor | Warmup fuel/spark, fan, DFSO enable |
| **ACT / IAT** | Thermistor | Air density / spark pull / fuel |
| **MAP** | Frequency or analog (varies) | Speed-density load; BP snapshot |
| **MAF** | Analog hot-wire | Mass air (later Mustangs etc.) |
| **VAF / AFM** | Vane potentiometer | Early air meter |
| **HEGO / HO2S** | Narrowband voltage | Closed-loop λ trim |
| **VSS** | Digital / mag | Speed limiters, TCC, idle in gear |
| **KS** | Piezo + processing | Spark retard |
| **EVP / PFE** | Analog | EGR position / pressure |
| **PSPS** | Switch | Power steering load idle compensate |
| **NDS / CES** | Switch | Neutral/drive, clutch |
| **BOO** | Switch | Brake on/off |
| **FPM** | Monitor | Fuel pump circuit integrity |
| **IDM** | Feedback | Ignition diagnostic monitor (coil primary sense on some) |

### 8.2 Temperature input network

**FACT** (Cloud; w8ji.com notes): EEC provides bias network for thermistors to ADC; transfer functions are calibration tables (e.g. ACT transfer in Cloud Table 50).

### 8.3 Load calculation modes

**FACT** (Cloud fuel control):

- **Speed-density:** MAP + RPM + IAT + VE tables → air mass.
- **Mass air:** MAF voltage → kg/h transfer function → air mass.
- **Vane air:** AFM pot → flow.
- Desired λ / A/F from tables → injector PW from air mass + injector size/slope + battery offset + transient fuel.

**FACT:** Four-point interpolation on tables; closed-loop target often **14.64:1** (λ=1 with their scale) but calibratable.

---

## 9. Ignition subsystem architecture

### 9.1 TFI / TFI-IV path (distributor)

**FACT** (Cloud ignition writeups; Wikipedia):

```
Hall sensor in distributor → TFI cleans signal → PIP → EEC
EEC computes advance → SPOUT → TFI coil charge/fire
Coil fire on SPOUT falling edge (as described in Cloud)
Base PIP leading edge ≈ 10° BTDC stock
If SPOUT lost → TFI LOS fires at PIP rising edge (base timing)
```

- **Signature PIP** for SEFI: #1 tooth ~35% duty vs ~50% others for cylinder ID.
- PIP frequency scales with cylinders (Cloud: ~45–55 Hz @ 1000 RPM class note for 4/6/8 — treat as approximate; verify with math: 8-cyl 1000 RPM → 66.7 PIP/s if one edge per cylinder event — **possible documentation imprecision**).
- Later **CCD TFI** (Computer Controlled Dwell) variants change dwell control details (**UNKNOWN** full electrical differences in this note).

### 9.2 EDIS path (distributorless)

**FACT** (Cloud):

- Crank **36-1** wheel → **EDIS** module.
- EDIS synthesizes PIP-like 50% signal to EEC, one pulse per cylinder event (EDIS-4 2/rev, EDIS-6 3/rev, EDIS-8 4/rev; corrected 2026-11-19, see `05-hardware-io/edis.md`) for RPM/injection phasing.
- EEC commands advance via **PWM / SAW** (not phase-delayed SPOUT replica).
- EDIS times coil packs (wasted spark) with finer angular resolution (updates every 10° vs EEC seeing coarser PIP).

**INFERENCE:** Emulating TFI vs EDIS vehicles requires different I/O timing models even with similar PCM connectors.

### 9.3 Knock

**FACT** (Cloud): Some strategies pulse **STO** line to set knock sensor threshold hardware — dual-use pin hazard for reverse engineers sniffing STO.

---

## 10. Control strategy concepts (software architecture, not full algorithms)

### 10.1 Real-time objective

**FACT** (Cloud, quoting original objectives): Compute engineering commands and output real-time spark, EGR positioning, and sequential injector on/off within **≤ 2.5 ms** total class budget.

### 10.2 Open vs closed loop fuel

**FACT** (Cloud / Wesley):

- **Closed loop:** HEGO feedback vs target A/F; adaptive KAM trims.
- **Open loop:** WOT, cold, high load timeout, fault modes — pure tables/scalars.
- Piggyback interceptors fight closed loop; **J3 calibration replace** redefines targets so loop still works.

### 10.3 Spark

Tables: base spark vs RPM×load, altitude variants, limp spark, WOT adders vs RPM/ECT/ACT, borderline detonation compensation, rate limits, dwell vs battery.

### 10.4 Adaptive control

**FACT:** Adaptive fuel (and related) stored in **KAM**; bounds gated by ACT/ECT windows and other scalars (Cloud scalar lists).

### 10.5 Diagnostics (system view)

**FACT** (Cloud; service literature class):

| Mode | When | Function |
|------|------|----------|
| **On-demand KOEO** | Key on, engine off | Self-test actuators/sensors static |
| **On-demand KOER** | Engine running | Dynamic tests (idle, HEGO, etc.) |
| **Continuous** | Always when running | Monitors; stores codes in KAM |
| **Wiggle / continuous monitor** | Service | Intermittent wiring |
| **DCL** | Early 90s some models | Streaming data on extra pins |

Codes read via **STO/MIL** pulse width patterns (STAR tester, voltmeter, code readers). Full code lists → [`../06-diagnostics/`](../06-diagnostics/).

### 10.6 Transmission integration

**FACT:** Many truck/car PCMs share EEC-IV hardware with electronic transmission control (E4OD etc.): EPC pressure, shift solenoids, TCC, OSS/TSS inputs — still 8061-class core with more I/O utilization / external ASICs on some boards.

**FACT** (Cloud peripheral rumor): **DUCE** (PWM outputs) and **DARC** (timer capture) companion ASICs appear in late/multi-chip descriptions — may be EEC-V era; Cloud author questions era. Treat as **family-dependent**.

---

## 11. Production vehicle usage patterns

### 11.1 Application span

**FACT:**

- **1983–mid 1990s** primary US Ford/Lincoln/Mercury gasoline (and some diesel interfaces) powertrain control.
- Extremely high production volume (Wikipedia claims likely highest volume EEC design Ford ever used).
- Module variants by cylinder count, SD vs MAF, manual vs auto, emissions package (49-state/CA), transmission type.

### 11.2 Representative examples (not exhaustive)

| Era / example | Notes |
|---------------|-------|
| 1983.5 1.6 Escort EFI | Early multipoint, non-sequential class system |
| Mid-80s 5.0 / 2.3 Turbo / truck | Rapid feature growth |
| 1989–93 Mustang 5.0 A9L/A9P | GUFB strategy; gold-standard RE target |
| Early 90s trucks with E4OD | Integrated PCM functions |
| F1 Cosworth turbo 1980s | Special EEC-IV race modules (SAE 910253 referenced on Wikipedia) |

### 11.3 Transition

**FACT:** EEC-V / 8065 extended architecture; OBD-II era adds heavier diagnostics and different connectors; later PowerPC EEC-VI/VII abandon 806x line.

---

## 12. Development and manufacturing ecosystem (historical)

**FACT** (Cloud):

| Tool | Role |
|------|------|
| **Engineering Console** | Lab real-time debug/monitor |
| **Calibration Console** | In-vehicle cal display/modify |
| **D/A Converter Unit** | Digital outs → analog for logging |
| **Production Code Release System** | Binary verification for ROM suppliers |

**INFERENCE:** Strategy/calibration split and console memory windows (`0x0C00`, `0xC000`, `0xE000`) in the map are remnants of this development model.

---

## 13. Emulator implications (architecture-driven checklist)

| Area | Must model | Failure mode if wrong |
|------|------------|------------------------|
| ISA | 8061 ops + 8065 banks if needed | Wrong decode; hangs |
| Timing | State time = fxtal/3; instruction latencies | Spark/fuel phase errors |
| HSI FIFO | Depth, overflow, timer stamp | RPM/position wrong |
| HSO CAM | Slot count, scan period, pin side effects | Missed injection edges |
| ADC | 10-bit, channels, EOC IRQ | Load/fuel wrong |
| Interrupts | Priority, vectors @ `2010` | Soft lock / no idle |
| Watchdog | Kick period | Continuous reset |
| LOS | Optional discrete model | Bench vs car mismatch |
| KAM | Nonvolatile + KAPWR semantics | Adaptive/DTC wrong |
| M-Bus | Full if pin-accurate; image if functional | J3 tools break |
| Reset | PC=`2000`, DI at start patterns | No boot |
| Undefined | Unused opcodes, simultaneous HSO overflow | Divergent from silicon |

**Do not invent:** Exact µs for every instruction at every crystal without measurement or primary Intel/Ford tables; mark measured data when obtained.

---

## 14. Conflicts and credibility notes

| Topic | Source A | Source B | Assessment |
|-------|----------|----------|------------|
| KAM size | 128 B chip (Cloud text) | 512 B map label (Cloud figure) | **LEAN resolved:** 128 B = 6303 device; 512 B = `0A00–0BFF` window; 2nd-gen 81C61 = 2K KAPWR. See `04-memory-map/kam-and-adaptive.md` §3 |
| Bank opcodes part | “8063” in one Cloud sentence | “8065” elsewhere + Wikipedia | **8065** production; 8063 cancelled |
| 8061 internal RAM 256 B | Cloud / eectch | StackExchange discussion of “256 bytes” vs register file | Register file **is** the 256 B; not separate SRAM pool |
| PIP Hz @ 1000 RPM | Cloud 45–55 Hz for 4/6/8 | Physics of cylinder events | Treat Cloud range as **approximate / possibly confused**; measure |
| Wikipedia EEC-IV section | Useful overview | Self-tagged unsourced/original research | Prefer Cloud + SAE + RE for technical claims |
| HSO CAM 8 vs 12 | 8096 commercial often 8 | Cloud 8061 claims 12 | **Do not mix**; use 8061-specific |

---

## 15. Cross-links for next reading

1. Chip cores: [`../02-processors/`](../02-processors/)  
2. Opcodes: [`../03-instruction-set/`](../03-instruction-set/)  
3. Memory: [`../04-memory-map/`](../04-memory-map/)  
4. Pin I/O: [`../05-hardware-io/`](../05-hardware-io/)  
5. Self-test: [`../06-diagnostics/`](../06-diagnostics/)  
6. Emulator design: [`../08-emulator-notes/`](../08-emulator-notes/)  
7. Saved PDFs: [`../10-sources/ford_eectch98.pdf`](../10-sources/ford_eectch98.pdf), [`../10-sources/ford_eectec10.pdf`](../10-sources/ford_eectec10.pdf)

---

*End of technical notes. Tables extracted to [`tables.md`](./tables.md); bibliography in [`sources.md`](./sources.md); gaps in [`open-questions.md`](./open-questions.md).*
