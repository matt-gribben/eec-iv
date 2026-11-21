# EEC-IV Memory Map and Hardware Registers — Technical Notes

**Topic:** memory-map  
**Depth:** deep  
**Access date for web sources:** 2026-08-03  
**Labeling:** **FACT** (cited primary/secondary), **INFERENCE**, **UNKNOWN**, **CONFLICT**

---

## 1. Scope and emulator goals

This note describes the address map an **8061 or 8065** core sees when running a genuine Ford EEC-IV (and early banked) binary:

1. On-chip register file and special function registers (SFRs).
2. External volatile RAM (scratch).
3. Battery-backed **KAM** (Keep-Alive Memory).
4. Masked ROM / UVEPROM / flash holding **strategy + calibration**.
5. Development-only regions (engineering / calibration consoles).
6. Interrupt vector table and reset vector behavior.
7. Side effects of I/O-mapped registers (HSI/HSO/A-D/watchdog).

An emulator that only implements a flat ROM dump without SFR behavior, KAM qualification, or correct external-RAM placement will not execute production strategies correctly.

Cross-links: [`../02-processors/8061/`](../02-processors/8061/), [`../05-hardware-io/`](../05-hardware-io/), [`../08-emulator-notes/`](../08-emulator-notes/).

---

## 2. Architectural memory model (8061)

### 2.1 Unified address space

**FACT** (Cloud / EECTCH98): The 8061 uses the **same address space for program and data**, can execute from any address, and has a **64 KiB** addressing range. The **first 256 locations** are on-chip and refer to the **internal register file**. All other memory resides externally.

This matches the Intel MCS-96 family model (8096 relatives): no classic “Harvard split” for code vs data; load/store and instruction fetch share one 16-bit address space, with on-chip register file as the primary operand space.

### 2.2 Register file (not an accumulator machine)

**FACT** (Cloud / SAE design goals summarized in EECTCH98): The RALU operates **directly on any register** in the register file (no dedicated accumulator). The file is described as **256 bytes**, referenceable as byte / word / double-word (**~120 × 16-bit** view appears in block diagrams).

**FACT** (register map, EECTCH98 Table 14):

| Range | Role |
|-------|------|
| `0000–0001` | Zero register (read as 0; special) |
| `0002–000F` | Special function / I/O registers (ports, A/D, timer, interrupt, HSI/HSO) |
| `0010–0011` | Stack pointer |
| `0012–00FF` | General-purpose register file |

**Emulator relevance:** Most strategy variables live in the register file (short/direct addressing). External RAM is for bulk scratch, buffers, and KAM. Incorrect modeling of zero-reg, SP, or SFR write side effects breaks interrupts and timed I/O immediately.

### 2.3 Multiplexed MBUS and custom memory chips

**FACT** (Wikipedia Ford EEC; Cloud): Ford specified a unique **MBUS** that multiplexes address and data on an **8-bit** external bus, with extra control lines. Custom memory devices were required:

| Device (common markings) | Role (reported) |
|--------------------------|-----------------|
| **8361** | Early ROM + extra RAM companion (8 KiB program + 128 bytes RAM cited) |
| **8763** | EPROM / program memory with slave PC features |
| **81C61 / 87C61** | RAM–I/O |
| Later | Separate **32 KiB MROM** + **1 KiB RAM**; still limited to **two** external memory devices by bus loading |

**FACT** (Cloud): External memory chips implement a **slave program counter (SPC)** that tracks the CPU’s PC. After reset or a branch, the address is latched onto the MBUS; sequential instruction fetches need only data transfer, reducing bus traffic. Word transfers: place low address, then low data, then high data (CPU handles high-byte addressing; OEM code sometimes also presents high address).

**INFERENCE for emulator:** Software-level emulation can treat external memory as a flat array; cycle-accurate bus emulation must model double address strobes and SPC sync on branches. For “run a ROM dump,” a functional memory model + SFR model is usually enough if timing of HSI/HSO uses the master I/O timer.

### 2.4 Clock / state time (for timer-related maps)

**FACT** (Cloud): Crystal frequency is divided by three internally; one **state time** = three oscillator periods. Master I/O timer tick and HSO resolution: **2.4 µs** with a **15 MHz** crystal (HSO CAM rotates one slot per state time; 12 slots → 12 state times resolution).

HSI FIFO: 11 deep × 24-bit; HSO CAM: 12 slots × 24-bit (16-bit time + 8-bit command).

---

## 3. Canonical 64 KiB development memory map

Primary public map: Tom Cloud, *Technical Notes on the EEC-IV MCU* (1997 short form; 1998 expanded EECTCH98), reconstructed from a difficult factory diagram. Sizes in parentheses are as printed in the 1998 edition (more complete than 1997’s “???” entries).

### 3.1 Overview (high → low)

```
FFFF  ┌─────────────────────────────┐
      │ Engineering console (4 KiB) │  development / debug only
E000  ├─────────────────────────────┤
      │ Calibration console (4 KiB) │  development / field cal tools
C000  ├─────────────────────────────┤
      │                             │
      │  Program memory (~40 KiB)   │  strategy + calibration (ROM)
      │                             │
2000  ├─────────────────────────────┤  reset PC; vectors 2010–201F
      │ Engineering console (4 KiB) │  (also shown mirrored window)
1000  ├─────────────────────────────┤
      │ Calibration console (4 KiB) │
0C00  ├─────────────────────────────┤
      │ KAM (512 bytes)             │  battery-backed via KAPWR
0A00  ├─────────────────────────────┤
      │ Future use (1536 bytes)     │
0400  ├─────────────────────────────┤
      │ External RAM (768 bytes)    │  volatile scratch
0100  ├─────────────────────────────┤
00FF  │ Internal register file      │  on-chip (SFRs + GP regs)
0000  └─────────────────────────────┘
```

**FACT** (EECTCH98 p.14 map):

| Region | Start | End (approx) | Size (stated) | Notes |
|--------|-------|--------------|---------------|-------|
| Internal registers | `0000` | `00FF` | 256 | On-chip; 238 general R/W after SFRs/SP |
| External RAM | `0100` | `03FF` | 768 | Volatile |
| Future use | `0400` | `09FF` | 1536 | May be unused or module-specific |
| KAM | `0A00` | `0BFF` | 512 | Keep-alive (see §5; size conflicts in early literature) |
| Calibration console | `0C00` | `0FFF` | 4 KiB | Development |
| Engineering console | `1000` | `1FFF` | 4 KiB | Development |
| Program memory | `2000` | ~`BFFF` | ~40 KiB | Interrupt vectors at `2010–201F` |
| Calibration console (high) | `C000` | `DFFF` | 4 KiB | Console overlay region |
| Engineering console (high) | `E000` | `FFFF` | 4 KiB | Console overlay region |

**CONFLICT / caveat:** Cloud notes the diagram was hard to read; 1997 edition left KAM/external sizes as `???`. Prefer 1998 numbers but validate against specific module dumps and strategy docs.

**INFERENCE:** Production modules without engineering/calibration hardware may leave `0C00–1FFF` and `C000–FFFF` as open bus, mirrors of ROM, or unused. Code that touches console windows is development-tool-oriented. Emulators for production binaries should allow configurable mapping of those ranges (open bus `0xFF`, mirror, or unmapped fault).

### 3.2 Reset and interrupt vectors

**FACT** (Cloud EECTCH98 Table 13):

| Priority | Source | Vector address |
|----------|--------|----------------|
| Highest | High-Speed Input #0 | `0x201E` |
| High | High-Speed Input #1 | `0x201C` |
| High | HSO Port Output Interrupt #1 | `0x201A` |
| Low | External Interrupt | `0x2018` |
| Low | HSI Port Input Data Available | `0x2016` |
| Low | A/D End-Of-Conversion | `0x2014` |
| Low | Master I/O Timer Overflow | `0x2012` |
| Lowest | HSO Port Output Interrupt #2 | `0x2010` |

**FACT:** At reset, **PC = 0x2000** (stated “in Memory Bank #8” on banked systems).

**FACT** (software section): Many EEC-IV/EEC-V images begin with:

```
FF  NOP
FA  DI   ; disable interrupts
```

**Emulator relevance:** After reset, fetch from `0x2000`, not `0x0000`. Vector table is **not** at MCS-51/68k-style zero page; it sits at the base of program ROM. Each vector is a **16-bit** address (little-endian, Intel order).

### 3.3 J3 service port and PROM disable

**FACT** (Cloud): J3 exposes multiplexed address/data and a **PROM disable** line. Aftermarket chips / Moates-style devices disable internal EPROM and substitute external memory in the CPU address space.

**INFERENCE:** For dump acquisition, what you read from a chip programmer may need remapping to CPU view; what the CPU executes after PROM disable is the substituted image mapped into program space starting at the reset/vector region. Moates HDR/QuarterHorse community practice often talks in terms of **56 KiB** EEC-IV banks with programmer windows (e.g. start/end hex ranges in tool docs)—those are tool address spaces, not necessarily raw CPU addresses; always convert carefully.

---

## 4. Special function registers (SFR / I/O map)

Source: EECTCH98 Table 14 (Register Map). Dual-column READ / WRITE meanings where they differ.

### 4.1 Address-by-address

| Addr | Read | Write | Notes |
|------|------|-------|-------|
| `00–01` | Zero (R/O) | — | Architectural zero source |
| `02` | Low-speed I/O (LSO) | Low-speed I/O | Uni-directional outputs (8 LSO lines on CPU) |
| `03` | I/O bi-directional | I/O bi-directional | General port |
| `04` | A/D result low | A/D channel select | Channel # on write |
| `05` | A/D result high | **Watchdog** | Writing services / controls WDT |
| `06–07` | Master I/O timer (R/O) | — | Free-running timer for HSI/HSO |
| `08` | Interrupt mask | Interrupt mask | See bit map below |
| `09` | Interrupt pending/status | Interrupt pending/status | Same bit positions as mask |
| `0A` | I/O status | I/O status | FIFO/complete flags, priority |
| `0B` | HSI sample (R/O) | — | |
| `0C` | HSI input mask | HSI input mask | |
| `0D` | HSI data hold | **HSO command** | Write command after time |
| `0E–0F` | HSI time hold | **HSO time hold** | Write **word time before** HSO command |
| `10–11` | Stack pointer | Stack pointer | Software stack anywhere in memory |
| `12–FF` | GP register file | GP register file | Strategy working set |

### 4.2 Interrupt mask / pending bits (addr `08` / `09`)

**FACT** (EECTCH98 Table 14 bit list):

| Bit | Source |
|-----|--------|
| 7 | HSI0 |
| 6 | HSI1 |
| 5 | HSO output interrupt 1 |
| 4 | External interrupt |
| 3 | HSI data ready |
| 2 | A/D complete |
| 1 | I/O timer overflow |
| 0 | HSO interrupt 2 |

Also noted: `0FH` related to **software interrupt** in the same register-map discussion (confirm with MCS-96 / 8061 opcode `F7` TRAP/INT).

### 4.3 I/O status (`0A`) bits (as printed)

| Bit | Meaning (Cloud) |
|-----|-----------------|
| 5 | Interrupt priority hi/low |
| 4 | Interrupt status (service vs program) |
| 3 | A/D complete |
| 2 | HSI data ready |
| 1 | HSI input overflow |
| 0 | HSO output overflow |

### 4.4 HSO programming sequence (side-effect critical)

**FACT** (register map notes):

1. Write **16-bit time** to `0E–0F` (HSO time hold).
2. Write **command byte** to `0D` (HSO command).
3. Command is queued into CAM; hardware compares against master I/O timer and toggles HSO pins / generates interrupts.

**Emulator relevance:** Ordering matters. Writing command without time, or wrong endianness, desynchronizes spark/injector scheduling. HSO overflow bits in status must be raised if CAM is full (production code reportedly ran out of HSO slots on some strategies and used software workarounds—see Cloud software section quote).

### 4.5 Watchdog

**FACT:** 16-bit counter increments every state time; overflow reinitializes the system. User must periodically reset the watchdog (write path at `05`).

**FACT** (LOS discussion): Failure to service watchdog can contribute to **Limited Operation Strategy (LOS)** hardware paths (fixed injector pulses from PIP, etc.)—partly external logic, not pure CPU.

### 4.6 A/D converter mapping

**FACT:** 13-channel, 10-bit successive-approximation A/D on 8061. Result split across `04` (low) / `05` (high on read); channel select on write to `04`.

**INFERENCE:** Channel-to-sensor mapping is **module/calibration-specific** (TPS, ECT, ACT, MAF, etc. on different analog lines). Emulator should expose channel array; strategy reads via A/D complete interrupt or polling status bit 3.

---

## 5. KAM (Keep-Alive Memory)

### 5.1 Power domain

**FACT** (multiple): KAM is powered by **KAPWR** (keep-alive power) from the vehicle battery even with key off. Volatile RAM and the main CPU power domain (VPWR) drop when the key is off; KAM does not (until battery disconnect).

**FACT** (diagnostics literature): Continuous memory DTCs, adaptive baselines, and learned values live in KAM; battery disconnect or KAM failure clears them (and may set KAM-related codes on later OBD systems).

### 5.2 Size: 128 B vs 512 B — **LEAN resolved (device vs window)**

| Claim | Source | Reliability | Interpretation (2026-08-03) |
|-------|--------|-------------|------------------------------|
| KAM chip **128 bytes** R/W | Cloud diagnostics; Ford **6303**; ES-N7700010FBCADA | **High** (primary Architecture Manual) | Physical **first-gen** dedicated keep-alive IC |
| KAM region **512 bytes** at `0A00–0BFF` | EECTCH98 map; Architecture 6303 window / 2nd-gen reserved region | **High** | Address **window** (4×128 B slots; optional multi-6303) |
| External **2K** keep-alive RAM | Architecture **81C61** family + “2K-Byte Keep-Alive RAM” eng. specs | **High** | **Second-gen** modules (A9L-class hardware) |
| Early 8361: **128 bytes** additional RAM with 8K ROM | Architecture + Cloud | **High** | Volatile working RAM companion — **not** the KAM chip |
| Wikipedia “1 KiB RAM” with 32K MROM | Wiki evolution narrative | Medium | Rough late-IV class size; prefer Architecture 2K devices |

**Resolution (working model for corpus):**

| Layer | Early Continuous (~’83, 6303) | Mature GUFB/A9L (81C61-class) |
|-------|-------------------------------|-------------------------------|
| Physical KAPWR size | **128 B** (or up to 512 if multi-6303) | **2 KiB** device |
| Map window `0A00–0BFF` | Where 6303(s) decode | Still labeled/used as strategy KAM high region; mask options vary |
| Software adaptive content | Smaller early strategies | LTMTB1+2 alone **≥172 B** → **cannot** fit one 6303 |

Full matrix, 6303 CS table, mask options A/B/C: **[kam-and-adaptive.md](kam-and-adaptive.md) §3**.

### 5.3 GUFB strategy KAM addresses (primary factory doc)

**FACT** (GUFB strategy book, Chapter 22 — local copy `research/10-sources/pdfs/GUFB-strategy-book.txt`):

| Register | Address | Init pattern |
|----------|---------|--------------|
| KAMQA | `0x0B80` | `0xAA` (`10101010`) |
| KAMQB | `0x0BC9` | `0xC6` (`11000110`) |
| KAMQC | `0x0BF6` | `0x75` (`01110101`) |

These sit **inside** the Cloud/Architecture KAM window `0x0A00–0x0BFF` (specifically the highest 128 B quarter) — strong cross-check that the development map’s KAM base is correct for GU-class SFI-MA strategies.

**FACT** (same chapter): Each background loop tests KAMQA/B/C. Pass → use KAM data; fail → re-initialize KAM (LTMTB cells → 0.5/`0x80`, ISCKAM → 0, etc.) and set VIP_KAM / clear KAMOK.

KAM contents discussed in GUFB include:

- Adaptive fuel tables **LTMTB1/LTMTB2** (86 cells each).
- Idle speed adaptive cells **ISCKAM1–3** + checksum **ISKSUM**.
- Warm-up counter **KWUCTR**.
- Various sensor baselines (e.g. **EPTZER** as KAM parameter).
- Flags such as **KAM_ERROR**, **VIP_KAM**.

**FACT** (change history EMR 7-371): At one point software moved “external RAM area designated as Keep Alive Memory” to `^700–^7FF`. Intermediate layout; GUFB Chapter 22 addresses (`B80`…) supersede for GUFB-level documentation. **Do not assume one KAM base for all strategies.**

### 5.4 CBAZA / truck / strategy variation

**FACT** (eectuning community): CBAZA-class EECs (e.g. mid-90s Mustang T4M0) have a **different RAM memory map** than GUFB; GUFB definitions cannot be blindly applied. Adaptive and RAM variable locations move with strategy.

**INFERENCE (truck PCM):** Mature truck EEC-IV boards commonly use the same **81C61-class** KAPWR RAM family as car modules; **absolute adaptive/DTC cell maps** follow the truck strategy, not GUFB. Pin 1 KAPWR semantics remain.

**Emulator relevance:** Implement physical KAPWR as battery-backed region with **configurable base/size**; strategy-level symbol maps are separate. Wrong placement corrupts adaptive learning, Continuous Memory DTCs, and KAM self-test.

See also: [kam-and-adaptive.md](kam-and-adaptive.md).

---

## 6. Strategy vs calibration in program memory

### 6.1 Definitions

**FACT** (Binary Editor help / Ford calibrator practice):

- **Strategy** (definition): algorithms + **where parameters live** (memory map of tables/scalars/functions). Examples: GUFB, GUFA, CBAZA, …
- **Calibration** (catch code / tare tag / binary): numeric content for a vehicle application. Example: **A9L** is a GUFB calibration for 1989–93 Mustang 5.0 MAF 5-speed.

Both typically occupy the same ROM image region starting near `0x2000`; there is no hard hardware split like “ROM bank A = strategy, bank B = cal” on classic single-chip EEC-IV. The split is **logical** (pointers, segments, definition files).

### 6.2 Locating calibration tables

**FACT** (Cloud software section): EEC-IV tables can be located via **cal pointers** in the **~30–50 bytes of EPROM after `0x2000`**. Table segment addresses appear there. Ford uses **binary-point** fixed-point scaling extensively.

**FACT** (Cloud A9L data pointers section): Example structure near `0x2020`:

- Byte at `0x2020` = count (e.g. 8).
- Words at `0x2022+` = linked list of pointers into cal regions (example targets like `8C00`, `8E5A`, …).

**INFERENCE:** Exact pointer formats vary by strategy generation; always reverse from the specific binary + definition (`.def` / strategy book).

### 6.3 Dump sizes (community rules of thumb)

**FACT** (Binary Editor help):

| Era (rule of thumb) | Banks | File size |
|---------------------|-------|-----------|
| 1986–1995 EEC-IV | 1 bank | ~56 KiB |
| 1996–1998 | 2 bank | ~88 or 112 KiB |
| 1999+ | 4 bank | ~216–224 KiB |

**FACT** (Cloud): “EEC-IV programs are 57k… EEC-V 114k”; also mentions EEC-IV V2 (64k) vs V5 (32k single chip).

**CONFLICT:** 56k vs 57k vs 64k vs 32k — all appear in literature for different modules. Treat dump size as **module-specific**, not universal.

**8065 banking:** BANK0–BANK3 / ROMBANK opcodes (8065 only) select memory banks beyond 64 KiB logical space for multi-bank EECs. Classic 8061 single-bank units do not use these.

### 6.4 Public A9L (GUFB) addresses

Extensive public reverse-engineering (Mike Wesley calibrator demo, Gary Anderson table dumps, Cloud compilation) places major A9L tables in the **`0x6C00–0x7E00`** region of the binary (CPU addresses ≈ ROM file offsets if dump is absolute from 0 or if dump is only the `0x2000+` image — **confirm dump format**).

Highlights (**FACT** from EECTCH98; decimal ↔ hex consistent with `table:ddddd` listings):

| Item | Address (hex) | Notes |
|------|---------------|-------|
| Accel enrichment table | `71CB` | 8×7, ÷4 → lb/min |
| Injector timing | `7160` | 10×8, ×4 crank degrees |
| Injector ports | `71B1` | |
| Injector firing order | `71B9` | 1-3-7-2-6-5-4-8 |
| Base spark | `7574` | 10×8, ÷4 deg |
| Altitude base spark | `75C4` | |
| Limp spark | `7614` | |
| Base fuel A/F | `7BF0` / see conflict | 10×8, ÷8 |
| Startup fuel | `7C40` | |
| MAF transfer | `6DE2` | 120 bytes |
| Load scaling | `6C62` / `6CB2` | see notes |
| Idle neutral/drive | `704A` / `704C` | ×8 → RPM |
| Half-fuel rev limit | `7A82` / `7A84` | |
| Speed limits | `7A86–7A89` | |
| PIP filter | `7C16` | related to rev limit |

Full list: [a9l-calibration-addresses.md](a9l-calibration-addresses.md) and [tables.md](tables.md).

**Traced (FACT):** these are Cloud's addresses, which are file offsets into A9L.bin (CPU = address + `0x2000`, [`../05-hardware-io/a9l-tables-and-idle.md`](../05-hardware-io/a9l-tables-and-idle.md) §7). The traced A9L definition is the GUFB ledger ([`../05-hardware-io/a9l-definition/`](../05-hardware-io/a9l-definition/README.md)); where they differ, the ledger wins.

**CONFLICT:** One prose line says base fuel at `76F0`; table listings and `table:31728` decimal (= `0x7BF0`) agree on **`7BF0`**. Prefer `7BF0`. Accel enrichment once printed as `01CB` (typo); binary explanation uses **`71CB`**.

**DA1** (speed-density Mustang) example: fuel table `7ABE`; WOT ign `7CC0`; part-throttle tables `7CE0`, `7D30`, `7F08` — **different strategy/layout than A9L**.

### 6.5 PAT, spark, fuel, injector tables

**Terminology:** In Ford strategy documentation, calibratable items are named **FN###**, **scalars**, **tables**, **functions**. Community “PAT” usage is inconsistent (sometimes PATS immobilizer on later vehicles, sometimes informal “parameter/table”). For EEC-IV RE, prefer strategy parameter names.

**Spark (A9L public):** base / altitude / limp 3-D tables (`7574`, `75C4`, `7614`); WOT spark vs RPM/ECT/ACT; spark vs ACT/BP; advance rate vs RPM; dwell tables.

**Fuel (A9L public):** base A/F vs ECT/load; startup fuel; open-loop multipliers; WOT fuel multiplier; cranking PW; injector offset vs battery; accel enrichment; MAF transfer; load scaling.

**Injectors:** timing table, output port map, firing order, slopes/breakpoints (scalars).

Addresses are **not portable** across strategies. Always bind addresses to (strategy, catch code, dump base).

---

## 7. Hardware evolution and map variants

### 7.1 Module generations (Wikipedia + Cloud)

| Generation | Memory notes |
|------------|--------------|
| First EEC-IV (edge connector, 40-pin DIP 8061) | Single memory chip: **8 KiB** MROM + **128** RAM |
| Subsequent (68-pin, full I/O) | Two × 8K/128; then **32K MROM + 1K RAM**; max **2** external devices |
| Late EEC-IV / flash | Flash devices appear (Cloud: look for 28F010-class PLCC; labels like 81C65/81C62 speculated) |
| EEC-V (8065) | Up to **1 MB** with banking; multi-bank dumps 112k / 224k class |
| EEC-V DPC (diesel EU) | i196-class + **28F200** flash (Wikipedia) |

### 7.2 RAM map differences by strategy

**FACT:** eectuning reports CBAZA RAM layout ≠ GUFB.  
**FACT:** GUFB EMR history shows KAM and external RAM **moved** during strategy development.  
**INFERENCE:** Treat Cloud map as **development/reference** hardware map for 8061 systems with console support; production overlays are strategy-defined within external RAM + KAM windows.

### 7.3 External RAM short indexing

**FACT** (GUFB change history): VIP software work on “short index external RAM locations.” MCS-96 short/direct addressing is optimized for the register file (`00–FF`). Access to `0100+` typically uses longer forms or special mapping. Exact 8061 short-index external tricks are **UNKNOWN** in public docs here — mark for RE against binary and custom IC manuals if obtained.

---

## 8. Flash / EEPROM on later units

**FACT** (Cloud EECTCH98 external control section TOC): dedicated section “EEC-IV / EEC-V FLASH MEMORY” and PLDs; full pin-level programming details not fully recovered in the extract used here.

**FACT** (Wikipedia): EEC-V DPC uses **28F200** flash; EEC-VI+ move off 806x.

**INFERENCE:** Classic mid-80s–early-90s EEC-IV is **MROM/UVEPROM**, not field-flashed. Late EEC-IV / early EEC-V gain flash for dealer reflash and aftermarket. Emulator should treat flash as ROM unless implementing program algorithms.

**UNKNOWN:** Exact CPU address decode for flash control registers on specific late EEC-IV modules.

---

## 9. Emulator implementation checklist

### 9.1 Minimum for “boots and runs strategy”

1. **64 KiB** address space; load dump so reset vector region lands at **`0x2000`** (or banked equivalent).
2. Register file `00–FF` with SFRs side effects; SP at `10–11`.
3. Interrupt controller: mask/pending, priority, vectors `2010–201F`.
4. Master I/O timer + HSI FIFO + HSO CAM (even simplified).
5. A/D stub (channels return scripted values).
6. External RAM `0100–03FF` (size configurable).
7. KAM `0A00–0BFF` (or strategy-specific), **non-volatile** across “key cycles,” with optional corruption on “battery disconnect.”
8. Watchdog that resets if not serviced (or soft-fail for debug).
9. Optional: open-bus policy for console regions.

### 9.2 Cycle / timing

- State time = 3 oscillator periods; document crystal (often 15 MHz, some 18 MHz Motorola parts noted as timing-sensitive).
- HSO resolution 12 state times; timer 2.4 µs @ 15 MHz.
- Word RMW and bus multiphase timing matter only for cycle-accurate bus slaves.

### 9.3 Undefined / dangerous behaviors

- Writes to R/O registers (zero, timer, HSI sample): **UNKNOWN** exact silicon (ignore vs bus fault).
- Executing from KAM/RAM: allowed architecturally (unified space); production may or may not do this.
- Unmapped external reads: **UNKNOWN** (often `0xFF` on floating bus).
- BANK opcodes on 8061: treat as illegal/nop per opcode tables (BANK* are 8065).

### 9.4 I/O side effects that strategies depend on

- HSO command queue for injectors/SPOUT scheduling.
- PIP as HSI event → RPM and spark timing.
- A/D complete for TPS/MAF/temp.
- Interrupt latency and nested priority (two-level hierarchy per Cloud).
- KAM qualification every background loop (GUFB).

---

## 10. Cross-source reliability summary

| Source | Type | Strengths | Weaknesses |
|--------|------|-----------|------------|
| Cloud EECTCH98 (1998) | Community compilation of Intel/Ford scraps + RE | Best public SFR + map + A9L addresses | Disclaimer: not guaranteed; diagram OCR issues |
| GUFB strategy book (1987–89 FoMoCo) | **Primary** factory strategy | Authoritative KAM logic & some absolute KAM addresses | Not a full silicon memory map; VIP/SFI-MA focused |
| Wikipedia Ford EEC | Secondary | Hardware evolution narrative | EEC-IV section poorly sourced |
| Binary Editor / Moates docs | Tooling | Strategy vs cal, bank sizes | Tool address spaces |
| eectuning.org | Community RE | Strategy variance (CBAZA vs GUFB) | Anecdotal, verify |
| MCS-96 / 8096 Intel docs | Primary for family | Addressing modes, timers, A/D concepts | Pinout/bus/opcodes differ on 8061 |

---

## 11. Recommended reading order for RE

1. This folder’s [tables.md](tables.md) (maps at a glance).
2. Cloud memory map + register map (local PDF `../10-sources/ford_eectch98.pdf` or `pdfs/ford_eectch98_cloud_1998.pdf`).
3. GUFB Chapter 22 KAM (`../10-sources/pdfs/GUFB-strategy-book.txt`).
4. A9L address list + table format explanation (Cloud pp. 39–44).
5. Disassemble a known dump from reset @ `0x2000` with interrupt vectors.
6. Compare RAM usage against strategy variable lists for that definition.

---

## 12. Summary for the research corpus

EEC-IV memory architecture is an **MCS-96-class unified 64 KiB space** with a rich **on-chip register file**, **time-based HSI/HSO I/O registers**, external **volatile RAM**, **KAPWR-backed KAM**, and **program ROM from ~0x2000** holding intertwined strategy and calibration. Development maps document console windows and a **512-byte KAM window** at `0x0A00`; first-gen physical KAM is the **6303 (128 B)**; second-gen modules use **81C61-class 2K** keep-alive RAM. GUFB confirms KAM qualification cells at `0x0B80` / `0x0BC9` / `0x0BF6` (patterns `AA`/`C6`/`75`). Calibration table addresses are **strategy-specific**; A9L/GUFB is the best-publicly-mapped catch code. Emulators must model SFR side effects and **profile-parameterized** KAM persistence, not only ROM bytes.
