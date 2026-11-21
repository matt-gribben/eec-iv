# Memory Maps, Registers, and Address Tables

All values **hex** unless noted. **FACT** sources: Cloud EECTCH98 (1998), Cloud 1997 notes, GUFB strategy book. See [sources.md](sources.md).

---

## 1. 8061 64 KiB memory map (development / reference)

From EECTCH98 “8061 MEMORY MAP” (sizes as printed 1998).

| Start | End | Size | Region | Access | Notes |
|------:|----:|------:|--------|-------|-------|
| `0000` | `00FF` | 256 | Internal register file | On-chip | SFRs + GP regs; first 256 locations |
| `0100` | `03FF` | 768 | External RAM | R/W volatile | Scratch |
| `0400` | `09FF` | 1536 | Future use | — | Module-dependent |
| `0A00` | `0BFF` | 512 | KAM | R/W, KAPWR | Keep-alive |
| `0C00` | `0FFF` | 4 KiB | Calibration console | Dev | May be absent in production |
| `1000` | `1FFF` | 4 KiB | Engineering console | Dev | May be absent in production |
| `2000` | ~`BFFF` | ~40 KiB | Program memory | R (ROM) | Strategy + calibration |
| `2010` | `201F` | 16 | Interrupt vectors | R | 8 × 16-bit vectors |
| `C000` | `DFFF` | 4 KiB | Calibration console (high) | Dev | |
| `E000` | `FFFF` | 4 KiB | Engineering console (high) | Dev | |

**Reset PC:** `0x2000`  
**Bank note:** “Memory Bank #8” cited at reset on banked systems.

```
FFFF | eng console
E000 | cal console
C000 | program ROM (~40K)
2000 | vectors 2010-201F ; reset
1000 | eng console window
0C00 | cal console window
0A00 | KAM 512
0400 | future
0100 | ext RAM 768
0000 | register file 256
```

---

## 2. On-chip register / SFR map

| Addr | Read | Write |
|------|------|-------|
| `00–01` | ZERO (R/O) | — |
| `02` | L.S. PORT (LSO) | L.S. PORT |
| `03` | I/O PORT (bi-dir) | I/O PORT |
| `04` | A/D LO | A/D channel # |
| `05` | A/D HI | WATCHDOG |
| `06–07` | I/O TIMER (R/O) | — |
| `08` | INT MASK | INT MASK |
| `09` | INT PEND/STATUS | INT PEND/STATUS |
| `0A` | I/O STATUS | I/O STATUS |
| `0B` | HSI sample (R/O) | — / NU on write column |
| `0C` | HSI MASK | HSI MASK |
| `0D` | HSI data hold | HSO COMMAND |
| `0E–0F` | HSI TIME | HSO TIME (word before command) |
| `10–11` | STACK POINTER | STACK POINTER |
| `12–FF` | GP registers | GP registers |

### Interrupt mask/pending bits (`08`/`09`)

| Bit | Function |
|----:|----------|
| 7 | HSI0 |
| 6 | HSI1 |
| 5 | HSO output int 1 |
| 4 | External interrupt |
| 3 | HSI data ready |
| 2 | A/D complete |
| 1 | I/O timer overflow |
| 0 | HSO int 2 |

### I/O status bits (`0A`)

| Bit | Function |
|----:|----------|
| 5 | Interrupt priority hi/low |
| 4 | Int status (service / program) |
| 3 | A/D complete |
| 2 | HSI data ready |
| 1 | HSI input overflow |
| 0 | HSO output overflow |

---

## 3. Interrupt vector table

| Priority | Interrupt | Address |
|----------|-----------|---------|
| Highest | HSI #0 | `201E` |
| High | HSI #1 | `201C` |
| High | HSO output #1 | `201A` |
| Low | External | `2018` |
| Low | HSI data available | `2016` |
| Low | A/D EOC | `2014` |
| Low | Master I/O timer overflow | `2012` |
| Lowest | HSO output #2 | `2010` |

Each entry: 16-bit little-endian target address.

---

## 4. KAM size / base by module family

**Resolved 2026-08-03** from Ford Architecture Manual + GUFB (see [kam-and-adaptive.md](kam-and-adaptive.md) §3).  
**FACT** vs prior Cloud-only conflict (128 B chip text vs 512 B map label).

### 4.1 Physical devices (Ford Architecture)

| Device | Size | Role | Address notes |
|--------|-----:|------|---------------|
| **6303** | **128 B** | Dedicated keep-alive (1st gen KAM) | One of four slots in `0A00–0BFF` (CS0/CS1); up to 4 chips → 512 B |
| **81C61 / 81C62 / 81C65 / 81C66** | **2 KiB** | Keep-alive capable external RAM + I/O (2nd gen) | Mask options map `@0100+`; KAPWR/standby retention |
| Spec ES-N7700010FBCADA | 128 B | Formal “Custom Keep-Alive R/W Memory (KAM)” | Matches 6303 class |
| Spec “2K-Byte Keep-Alive RAM with parallel I/O” | 2 KiB | 81C61-class | Architecture referenced engineering specs |

### 4.2 6303 hardwire slots (Architecture Table 13-1)

| CS1 | CS0 | Range | Size |
|-----|-----|-------|-----:|
| GND | GND | `0A00–0A7F` | 128 |
| GND | VDD | `0A80–0AFF` | 128 |
| VDD | GND | `0B00–0B7F` | 128 |
| VDD | VDD | `0B80–0BFF` | 128 |

### 4.3 Strategy / map windows

| Map source | Region | Size | Meaning |
|------------|--------|-----:|---------|
| Cloud EECTCH98 figure | `0A00–0BFF` “KAM (512)” | 512 | Address **window** (not always one chip) |
| Architecture Table 2-2 (1st gen) | `0800–0BFF` / `0A00–0AFF` KAM rows | 128–1K class | Strategy assignment labels |
| Architecture Table 2-4 mask A | `0100–08FF` RAM; `0A00–0BFF` reserved B/C | 2K + 512 res. | 2nd-gen primary |
| GUFB Ch.22 QA | `0B80`, `0BC9`, `0BF6` | 3 bytes | Patterns `AA`, `C6`, `75` |
| GUFB EMR 7-371 (historical) | `0700–07FF` | 256 | Development-only move |

### 4.4 Emulator profile defaults

| Profile | Physical KAPWR | Software KAM base | Min span | QA |
|---------|----------------|-------------------|----------|-----|
| Early Continuous (~’83) | 128 B 6303 | slot-selected `0A00+` | 128 | strategy-dep. |
| **GUFB / A9L** | **2K** 81C61-class | `0A00` high window | through `0BFF` | `0B80/0BC9/0BF6` |
| Truck PCM (mature IV) | 2K class typical | strategy-specific | **UNKNOWN** exact cells | not GUFB |
| CBAZA | module-dep. | **≠ GUFB** | — | own def |

### 4.5 GUFB KAM qualification addresses

From FoMoCo GUFB strategy book Chapter 22.

| Name | Address | Pattern | Role |
|------|---------|---------|------|
| KAMQA | `0B80` | `0xAA` (`10101010`) | Qualification pattern byte 1 |
| KAMQB | `0BC9` | `0xC6` (`11000110`) | Qualification pattern byte 2 |
| KAMQC | `0BF6` | `0x75` (`01110101`) | Qualification pattern byte 3 |

Other named KAM items (absolute adaptive table addresses not fully listed in extracted chapter pages): ISCKAM1–3, ISKSUM, KWUCTR, EPTZER, LTMTB1/2 (86 cells each → **≥172 B** dual adaptive alone), CHKSUM.

**INFERENCE:** Dual LTMTB alone exceeds one 6303 → GUFB production needs 2nd-gen KAPWR RAM.

---

## 5. CPU I/O budget (8061 silicon)

| Resource | Count (Cloud) |
|----------|---------------|
| Analog inputs | 13 |
| High-speed digital inputs (HSI) | 8 |
| High-speed digital outputs (HSO) | 10 |
| Low-speed digital outputs (LSO) | 8 |
| Bi-directional I/O | 2 |
| Total I/O lines cited | 41 |
| On-chip RAM | 256 bytes |
| A/D | 13-ch × 10-bit |
| HSI FIFO | 11 × 24-bit |
| HSO CAM | 12 × 24-bit |

---

## 6. Custom memory devices (chipset)

| Part | Function | Notes |
|------|----------|-------|
| 8061 | CPU | Intel / Toshiba (6127) / Motorola |
| 8361 | ROM + RAM companion | Early; 8K + 128 RAM cited |
| 8763 | EPROM / program mem | Slave PC; J3 bus pins |
| 81C61 / 87C61 | RAM–I/O | KAPWR pin on some packages |
| 8065 | Enhanced CPU | Banking opcodes |

---

## 7. A9L (GUFB) calibration addresses — quick index

CPU addresses as published for catch code **A9L**. Full detail: [a9l-calibration-addresses.md](a9l-calibration-addresses.md). **Traced (FACT):** these are Cloud's addresses, which are file offsets into A9L.bin (CPU = address + `0x2000`, [`../05-hardware-io/a9l-tables-and-idle.md`](../05-hardware-io/a9l-tables-and-idle.md) §7). The traced A9L definition is the GUFB ledger ([`../05-hardware-io/a9l-definition/`](../05-hardware-io/a9l-definition/README.md)); where they differ, the ledger wins.

### Tables (2-D)

| Name | Addr | Size | Scale |
|------|------|------|-------|
| Accel enrichment fuel | `71CB` | 8×7×1 | ÷4 lb/min |
| Startup fuel A/F | `7C40` | 10×8×1 | ÷8 |
| Base fuel A/F | `7BF0` | 10×8×1 | ÷8 |
| Injector timing | `7160` | 10×8×1 | ×4 deg |
| Injector firing order | `71B9` | 8×1 | raw |
| Base spark | `7574` | 10×8×1 | ÷4 deg |
| Altitude base spark | `75C4` | 10×8×1 | ÷4 deg |
| Limp mode spark | `7614` | 10×8×1 | ÷4 deg |
| Injector output port | `71B1` | 8×1 | raw |

### Functions (1-D interleaved X/Y)

| Name | Addr | Notes |
|------|------|-------|
| Load scaling | `6C62` / row ptr `6CB2` | 24 bytes |
| MAF transfer | `6DE2` | 120 bytes |
| WOT spark vs RPM | `7504` | |
| WOT spark vs ECT | `7532` | |
| WOT spark vs ACT | `7540` | |
| Accel enrich mult vs TP | `71C1` | |
| WOT fuel mult vs RPM | `7B80` / `7680` **check** | see open questions |
| OL fuel mult vs ACT | `7B48` | |
| Spark vs ACT | `74EE` | |
| Spark vs BP | `7528` | |
| Spark advance rate vs RPM | `779C` | |
| Min lo-speed dwell | `7748` | |
| Min hi-speed dwell | `7760` | |
| Max dashpot clip | `7346` | |
| Sea-level lugging OL fuel | `782A` | |
| Altitude lugging OL fuel | `7846` | |
| Crank fuel PW mult | `729A` | |
| Cranking fuel PW vs ECT | `787A` | |
| Injector offset vs VBAT | `7B30` | |
| OL fuel mult vs RPM | `7DE8` | |
| Dashpot decrement rate | `732A` | |

### Scalars / limits

| Name | Addr |
|------|------|
| Idle neutral | `704A` |
| Idle drive | `704C` |
| Half fuel rev ON/OFF | `7A82` / `7A84` |
| Speed limit A ON/OFF | `7A86` / `7A87` |
| Speed limit B ON/OFF | `7A88` / `7A89` |
| PIP filter | `7C16` |

### DA1 (different calibration)

| Name | Addr |
|------|------|
| Fuel table | `7ABE` |
| WOT ignition | `7CC0` |
| Part throttle tables | `7CE0`, `7D30`, `7F08` |

---

## 8. Bank / dump size reference (tooling)

| Class | Typical file size | Notes |
|-------|------------------:|-------|
| Single-bank EEC-IV | 56–64 KiB | 1986–95 class |
| 32 KiB single-chip EEC-IV | 32 KiB | “V5” single chip note in Cloud |
| 2-bank | 88–112 KiB | mid–late 90s |
| 4-bank | 216–224 KiB | late EEC-V |

8065 opcodes: `BANK0–3`, `ROMBANK`, `RETEI` — not on classic 8061.

---

## 9. Endianness and fixed-point (for table decode)

- **Little-endian** 16-bit words (Intel).
- Ford **binary point** scaling: e.g. spark often raw/4 = degrees; fuel A/F raw/8; RPM raw/4; multipliers /64, /128, etc.
- 2-D tables: rows sometimes stored **last-first** (A9L accel enrich explanation). CONFLICT: A9L's table routine stores row 0 as the lowest breakpoint, row-major, no header ([`../05-hardware-io/a9l-tables-and-idle.md`](../05-hardware-io/a9l-tables-and-idle.md) §0.1).
- Functions: X/Y **interleaved**, often stored in reverse order in ROM.
