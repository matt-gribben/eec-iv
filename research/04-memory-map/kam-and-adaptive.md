# KAM (Keep-Alive Memory) and Adaptive Storage

## 1. Purpose

KAM is the EEC-IV **battery-backed** memory region used to retain:

- Continuous diagnostic trouble codes (and related history).
- Adaptive fuel corrections (long-term trims).
- Idle speed adaptive corrections.
- Learned sensor baselines / offsets.
- Warm-up and qualification counters.

It is **not** the same as:

- On-chip register file (lost on reset/power-down of VPWR).
- External scratch RAM (volatile with key-off).
- ROM calibration (fixed unless flash-reprogrammed).

---

## 2. Power and hardware

**FACT**

- Powered by **KAPWR** (keep-alive power) from the vehicle battery.
- Survives key-off; cleared by battery disconnect or KAM hardware failure.
- Vehicle harness: KAPWR typically pin 1 on 60-pin EEC-IV connectors (application-dependent pinouts in Cloud tables).
- Early literature: dedicated custom memory chip with KAM portion; later modules integrate KAPWR-backed RAM in RAM–I/O devices (e.g. 87C61 pin tables show KAPWR).

**INFERENCE:** Emulators should persist a KAM image across simulated key cycles and provide a “battery disconnect” that reinitializes KAM and forces qualification failure.

---

## 3. Address placement and size by module family

**Labeling:** **FACT** = Ford Architecture Manual / GUFB / Cloud as cited · **INFERENCE** · **UNKNOWN**.  
Primary silicon map: Ford *EEC-IV Custom ICs Architecture / Hardware Reference* (local `../10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf`).  
Access date for this resolution: **2026-08-03**.

### 3.1 Conflict resolution (128 B vs 512 B)

| Claim | Source | What it actually means |
|-------|--------|------------------------|
| **128 bytes** KAM chip | Cloud diagnostics (EECTCH98); Ford **6303** device; ES **N7700010FBCADA** “128-Byte Custom Keep-Alive R/W Memory (KAM)” | **Physical** dedicated keep-alive IC size on **first-generation** modules |
| **KAM (512)** at `0A00` | Cloud EECTCH98 map figure | **Address window** reserved for keep-alive placement (`0x0A00`–`0x0BFF` = 512 B) — not necessarily one physical 512 B chip |
| Up to **2 KiB** KAPWR-backed RAM | Ford Architecture: **81C61 / 81C62 / 81C65 / 81C66** family | **Second-generation** modules: entire external RAM device is keep-alive capable |

**FACT (Architecture Manual §2-4, Ch.13):** Both claims are true at different layers:
- Early product: one (or more) **6303 × 128 B** keep-alive device(s).
- Address decode reserves **`0x0A00`–`0x0BFF` (512 B)** for 6303 placement (four hardwire-selectable 128 B slots; up to four 6303s → full 512 B).
- Later modules: **2K × 8** RAM-I/O with KAPWR/standby; strategy software still often treats a **high KAM region** near `0A00–0BFF` for qualification cells and adaptive storage, while lower `0100+` holds volatile working RAM **or** the same physical KAPWR chip maps both (mask option dependent).

**INFERENCE:** Cloud’s “128 vs 512” conflict is **not** a map error; it confuses **device size** with **window size**. Emulators must parameterize **physical KAPWR size + base** per module profile.

### 3.2 First-generation hardware (primary config)

**FACT (Architecture §2-4.1, Table 2-2, Figure 2-2a):**

| Device | Role | Size | Typical map |
|--------|------|-----:|-------------|
| 2× **8361** MROM/RAM | Program + working RAM | 8K ROM + 128 B RAM each | ROM `@2000` / `@4000`; RAM `@0100–017F`, `@0180–01FF` |
| 1× **6303** | **Keep-alive (KAM)** | **128 bytes** | One of four slots in `0A00–0BFF` (see §3.3) |

Total first-gen external working RAM cited: **384 B** (2×128 from 8361 + 128 KAM) + 238 B on-chip 8061 register file.

**FACT:** KAPWR stays applied with key off so historical data (continuous codes, learned values) survive ignition cycles.

**Alternate first-gen:** 16K EPROM + **2K RAM-I/O** (mask option B: `@0100–04FF` and `@0800–0BFF`) — replaces 8361s + 6303; up to **2K** keep-alive-capable working memory.

### 3.3 6303 address slots (physical 128 B KAM)

**FACT (Architecture Table 13-1):** CS0/CS1 hardwire selects one 128-byte range in the KAM window (OCR of printed table; confirmed ranges are the four quarters of `0A00–0BFF`):

| CS1 | CS0 | Address range | Size |
|-----|-----|---------------|-----:|
| GND | GND | `0x0A00`–`0x0A7F` | 128 |
| GND | VDD | `0x0A80`–`0x0AFF` | 128 |
| VDD | GND | `0x0B00`–`0x0B7F` | 128 |
| VDD | VDD | `0x0B80`–`0x0BFF` | 128 |

**FACT:** Up to **four** 6303 devices can coexist (one per slot) → full **512 B** KAPWR window. Floated CS pins default to the highest slot (device chapter: auto-selects `0B80–0BFF` class range).

**INFERENCE for early Continuous-Memory (~1983):** Single 6303 → **128 B** physical KAM, matching Cloud prose.

### 3.4 Second-generation hardware (A9L / mature EEC-IV class)

**FACT (Architecture §2-4.2, Tables 2-3 / 2-4):**

| Configuration | Program | R/W device | External RAM class |
|---------------|---------|------------|--------------------|
| Primary 2nd gen | 32K EPROM (**8763**) or 56K (**87C66**) | **81C61** RAM-I/O or **81C62** RAM/CART | Up to **2 KiB** |
| RAM Mask Option A | — | 81C6x | Working RAM **`0x0100`–`0x08FF` (2K)**; **`0x0A00`–`0x0BFF` reserved** for mask options B/C |
| RAM Mask Option B (1st-gen strategy on 2nd-gen mem) | — | 81C6x | RAM `@0100–04FF`; region `@0800–0BFF` used; `@0500–07FF` reserved for option A |

**FACT (Architecture device intro):** 81C61/62/65/66 RAM is **designed for keep-alive storage** (standby current &lt; 100 µA, wide VDD retention; 81C65/66 have explicit keep-alive power pins).

**FACT (Cloud EECTCH98 map):** Labels **`0A00–0BFF` as KAM (512)** on the development/reference diagram — aligns with Architecture “reserved for RAM mask options B/C” / first-gen KAM window, not with a separate 512 B-only chip on every board.

### 3.5 GUFB / A9L software placement (strategy)

**FACT (GUFB Ch.22):** Qualification cells:

| Register | Address | Purpose | Pattern (binary) |
|----------|---------|---------|------------------|
| KAMQA | `0x0B80` | Pattern check #1 | `10101010` (`0xAA`) |
| KAMQB | `0x0BC9` | Pattern check #2 | `11000110` (`0xC6`) |
| KAMQC | `0x0BF6` | Pattern check #3 | `01110101` (`0x75`) |

All three sit in the **highest 128 B slot** (`0x0B80`–`0x0BFF`). GUFB states they are “assigned to **different areas** of the KAM” to catch partial failures — true relative to the full software KAM image, which also holds adaptive tables, idle cells, etc. outside those three bytes.

**FACT (GUFB adaptive fuel):** LTMTB1 + LTMTB2 are **86 cells each** (8×10 + idle cells), init to `0.5` = `0x80` (byte cells) → **≥ 172 bytes** for dual adaptive fuel alone, before ISCKAM×3, ISKSUM, KWUCTR, EPTZER, continuous codes, CHKSUM, etc.

**INFERENCE (strong):** GUFB/A9L **cannot** run full adaptive strategy on a lone **128 B 6303**. Production A9L-class modules use **2K KAPWR-backed RAM-I/O** (81C61-class), with software KAM including (at least) the high window through `0x0BFF`. Cloud’s 512 B label is a lower bound on the **strategy-visible** keep-alive region for this family, not the whole physical chip.

**FACT (A9L image, 2026-11-21):** the A9L code keeps its KAM at `0x0700`–`0x07FF`, not in `0x0A00`–`0x0BFF`: the listing header gives KAM 700-7FF, `Check_Kam_1` verifies 0x0702-0x07AF and `Check_Kam_2` 0x07E4-0x07EC (listing 2094-2097), the adaptive cells are at 0x0704/0x075A, and the GUFB ledger's `[profile] kam` is `0x0700..0x07FF`. So the working model below (base `0x0A00`, QA at `0x0B80`) is the GUFB book's layout and does not match the A9L image; the emulator follows the image.

**Historical:** EMR **7-371** moved “external RAM area designated as Keep Alive Memory” to `0x0700`–`0x07FF` during strategy development — intermediate layout; GUFB Ch.22 supersedes for GU-level docs.

**Working model for GUFB/A9L emulator profile:**

| Parameter | Value | Confidence |
|-----------|------:|------------|
| KAM base (software high window) | `0x0A00` | High (Cloud + Architecture + GUFB QA) |
| Minimum strategy KAM span | through `0x0BFF` (512 B window) | High |
| Physical KAPWR device | **2K** 81C61-class (often `@0100`+) | High for 2nd-gen boards |
| Persist across key-off | entire KAPWR domain on chip | High |
| QA cells | `0B80` / `0BC9` / `0BF6` + patterns above | **Primary** (GUFB) |

### 3.6 Module-family matrix (emulator profiles)

| Family / example | Hardware gen | Physical KAPWR | Strategy KAM base (typical) | Notes |
|------------------|--------------|----------------|-----------------------------|-------|
| Earliest Continuous Memory (~1983) | 1st: 8361+**6303** | **128 B** (one 6303) | Slot-selected in `0A00–0BFF` | Cloud “128-byte KAM chip” |
| Multi-6303 / full window | 1st | up to **512 B** | `0A00–0BFF` | Architecture allows 4×6303 |
| **A9L / GUFB** (’89–’93 5.0 MAF class) | 2nd: 8763 + **81C61** | **2K** device | High region through `0BFF`; QA at `0B80+` | Adaptive tables require ≫128 B |
| Truck PCM (mature EEC-IV, 81C61 on board) | 2nd | **2K** class | Strategy-specific; often same `0A00` window convention | Pin/KAPWR same class; **cell map ≠ GUFB** |
| CBAZA / SN95-class | late 2nd | KAPWR RAM (size module-dep.) | **Different RAM map** vs GUFB | Community: defs not interchangeable |
| 8065 / EEC-V | banked | On-chip **KAVDD** keep-alive regfile + external | Beyond classic `0A00` model | See `02-processors/8065/` |

**UNKNOWN (hardware probe still needed):** Exact mask option (A/B/C) and which bytes of the 2K chip are treated as “KAM” vs “scratch” on a **specific** A9L PCB vs a **specific** truck catch-code PCM. Strategy dumps + BE defs give software addresses; KAPWR net list gives physical retention.

### 3.7 Strategy variance

**FACT (community):** CBAZA RAM/KAM layout differs from GUFB. Definitions are not interchangeable.

**FACT (GUFB EMR history):** External RAM / KAM bases **moved** during development (`0700` era, short-index VIP work, etc.). Never assume one absolute base for all strategies.

---

## 4. Qualification logic (GUFB)

**FACT (strategy book):**

1. On KAM initialize, write special binary pattern to KAMQA, KAMQB, KAMQC.
2. Each background loop, test for proper pattern.
3. **Pass:** adaptive/KAM data considered valid.
4. **Fail:** overwrite KAM with initial defaults; use initials when strategy references KAM; set error indicators (e.g. KAM_ERROR, VIP_KAM).

Also related: **ISKSUM** checksum over idle adaptive cells; **ISCKAM** pass requires checksum test (EMR history 6-324 series).

---

## 5. Adaptive content (GUFB-oriented)

### 5.1 Adaptive fuel

- Long-term fuel tables in KAM (LTMTB-style cells referenced in GUFB).
- Used as reference for open- and closed-loop fuel.
- Intended to reduce field product variability.
- Cold-start open-loop benefit before HEGO warm.

**Settled 2026-11-21 (FACT, listing and runs):** A9L's adaptive fuel cells are KAM bytes from `0x0704` (bank 1) and `0x075A` (bank 2), 86 each. The calibration cell map at `0x9E00` (row × 10 + column, rows by load and an idle row) picks each cell, and Kamrf = cell + 128 (256 = 1.0) is interpolated over the four cells around Load and RPM. GUFB ledger `table.adaptive_cells`; [`../05-hardware-io/a9l-definition/trace-2.md`](../05-hardware-io/a9l-definition/trace-2.md) B12. (Earlier: UNKNOWN (public): exact cell addresses and table dimensions; Cloud's A9L tables are ROM calibration, not KAM.)

### 5.2 Idle speed KAM (ISCKAM)

**FACT (GUFB):**

- Four **ISCKAM** cells for idle airflow / IPSIBR corrections.
- **ISKSUM** = checksum of cells.
- Update conditions: RPM stable, timers, flags (HCAMFG, etc.).
- Clip to min/max same as non-KAM idle correction limits.
- Typical update delay constants (e.g. RPMDED ~ 3 s) in calibration.

### 5.3 Other KAM parameters (named)

| Name | Role |
|------|------|
| KWUCTR | Warm-up counter; reset if KAM corrupt |
| EPTZER | Rolling average EPT at idle (KAM register) |
| CHKSUM | Sum word for KAM validation variants |
| KAM_ERROR | Flag: keep-alive invalid |
| VIP_KAM | VIP path KAM invalid indicator |

---

## 6. Diagnostics interaction

**FACT**

- Continuous codes stored across key cycles via KAM (from late 1983).
- KOEO sequence: on-demand codes, then continuous memory codes after separator.
- Clearing codes / battery disconnect clears continuous memory.
- Self-test exercises memory integrity (service literature).

---

## 7. Emulator requirements

| Feature | Priority | Notes |
|---------|----------|-------|
| Separate KAM store | High | File or NVRAM; **profile** base+size (not hardcode 128 or 512) |
| KAPWR vs VPWR domains | High | Model key-off: clear volatile-only regions, keep KAPWR image |
| GUFB profile defaults | High | Window `0x0A00–0x0BFF` minimum; QA @ `0B80/0BC9/0BF6` patterns `AA/C6/75` |
| 2nd-gen 2K RAM profile | High for A9L | Physical chip often maps `@0100+`; mark which subrange is KAPWR |
| 1st-gen 6303 profile | Med | 128 B single-slot or multi-slot |
| Qualification patterns | High for GUFB | Init + each background loop; fail → reinit LTMTB/ISCKAM/… |
| Battery disconnect API | Medium | Wipe KAPWR image + force relearn / Continuous interrupt code |
| Adaptive cell models | Low→Med | Needed for closed-loop long-run fidelity |
| Strategy-specific maps | High | Plug-in layouts per definition — wrong placement **corrupts** adaptive/DTC/self-test Continuous Memory |

---

## 8. Relation to ROM calibration

ROM holds **base** fuel/spark/idle tables (e.g. A9L at `0x7xxx`).  
KAM holds **learned deltas** and diagnostics.  

Emulating only ROM without KAM still “runs,” but adaptive behavior, stored codes, and some idle quality will not match a vehicle that has been driven.
