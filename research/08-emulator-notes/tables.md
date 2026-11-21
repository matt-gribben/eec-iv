# Tables — Emulator Reference Data

Extracted and normalized for emulator implementers.  
**FACT** sources cited as `S#` from [sources.md](sources.md).  
**INFERENCE** / **UNKNOWN** labeled.

---

## 1. 8061 vs 8065 vs 8096 (emulator-relevant deltas)

| Feature | 8061 (EEC-IV) | 8065 (EEC-V / late) | 8096 (commercial) |
|---------|---------------|---------------------|-------------------|
| Address space | 64 KB flat | Up to ~1 MB via banking | 64 KB |
| External bus | M-Bus (8-bit multiplexed + slave PC) | Enhanced M-Bus + bank control | Conventional mux AD bus |
| Zero register | 0x0000 | 0x0000 | 0x0000 |
| Stack pointer | 0x0010 | 0x0020 | 0x0018 (8096 family) |
| Register file | 0x0012–0x00FF (~238 GPR) | 0x0020–0x03FF, 4 banks | Similar to 8096 map |
| SFR / I/O window | 0x0002–0x000F | 0x0002–0x001F | Different layout |
| Reset PC | 0x2000 | 0x2000 (bank-dependent) | 0x2080 typical 8096 |
| Interrupt vectors base | 0x2010 | Expanded; 40 channels claimed | 0x2000 region |
| HSI channels | 8 | Enhanced (more events) | 4 shared with HSO pins often |
| HSO channels | 10 | Enhanced | Fewer / shared |
| ADC | 13×10-bit, non-sampling | Enhanced | Fewer channels typical |
| Extra opcodes | RETI (F1), signed prefix FE | + BANK0–3, ROMBANK, RETEI | BR (E3), RST (FF), unsigned mul/div as base |
| State time vs XTAL | **÷3** (S1) | **÷3** (Ford; `../00-index/CROSS-REFERENCE.md` §2, `../05-hardware-io/io-timing.md` §1); higher clocks | Classic 8096 ÷3; 80C196 ÷2 |

Sources: S1, S9, S10, S11.

---

## 2. 8061 memory map (CPU view)

From S1 eectch98 (OCR-normalized; uncertain ranges marked).

| Region (hex) | Size (approx) | Contents | Emulator action |
|--------------|---------------|----------|-----------------|
| `0000`–`0001` | 2 | Zero register (R/O constant 0) | Always read 0; writes ignored or **UNKNOWN** |
| `0002`–`000F` | 14 | Special function registers (see §3) | Full model or stubs per register |
| `0010`–`0011` | 2 | Stack pointer | Read/write; used by PUSH/POP/CALL/INT |
| `0012`–`00FF` | 238 | General register file | Fast RAM; all addressing modes |
| `0100`–`03FF`? | ~768 | External RAM (uncertain bound) | Map dump/host RAM |
| `0400`–`09FF`? | — | “Future use” in S1 diagram | Open bus / zero / **UNKNOWN** |
| `0A00`–`0BFF`? | ~512 | KAM (Keep Alive Memory) | Battery-backed RAM model |
| `0C00`–`0FFF`? | — | Calibration console window (dev) | Stub unless console present |
| `1000`–`1FFF` | 4 KB | Engineering console (dev) | Stub |
| `2000` | — | **Reset entry** | Load PC on reset |
| `2010`–`201F` | 16 | **Interrupt vectors** (8 × 16-bit) | Word little-endian vectors |
| `2000`–`BFFF`? | ~40 KB | Program / strategy+cal memory | Primary ROM image |
| `C000`–`DFFF` | 8 KB | Calibration / engineering console | Dev tools |
| `E000`–`FFFF` | 8 KB | Engineering console | Dev tools |

**Note:** Exact external RAM/KAM boundaries vary by module generation and companion chips (8361/8763/81C61). Treat S1 map as **starting template**, refine per dump with RE (SAD symbols, A9L maps).

---

## 3. 8061 special function registers (0x00–0x0F)

From S1 Table 14 (register map). Byte addresses; some are word pairs.

| Addr | Read | Write | Emulator priority |
|------|------|-------|-------------------|
| 00–01 | ZERO | — | **P0** implement |
| 02 | L.S. PORT (uni-dir outputs) | L.S. PORT | **P1** LSO actuators |
| 03 | I/O bi-directional | I/O bi-directional | **P1** |
| 04 | A/D LO (result low) | A/D channel select | **P1** ADC |
| 05 | A/D HI (result high bits) | Watchdog kick | **P0** watchdog |
| 06–07 | I/O timer (master, R/O) | — | **P0** free-running timer |
| 08 | Interrupt mask | Interrupt mask | **P0** |
| 09 | Interrupt pending/status | (clear behavior **UNKNOWN**) | **P0** |
| 0A | I/O status | I/O status | **P0** HSI/HSO/ADC flags |
| 0B | HSI sample (R/O) | — | **P0** HSI |
| 0C | HSI input mask | HSI input mask | **P0** |
| 0D | HSI data hold | HSO command | **P0** |
| 0E–0F | HSI time hold | HSO time (word before command) | **P0** |
| 10–11 | Stack pointer | Stack pointer | **P0** |

### Interrupt mask bit meanings (S1)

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

### I/O status bits (S1)

| Bit | Meaning |
|-----|---------|
| 5 | Interrupt priority hi/lo |
| 4 | Interrupt service vs program exec |
| 3 | A/D complete |
| 2 | HSI data ready |
| 1 | HSI input overflow |
| 0 | HSO output overflow |

---

## 4. 8061 interrupt vectors and priority

**FACT (S1 Table 13):**

| Priority | Source | Vector address (word) |
|----------|--------|------------------------|
| Highest | High-Speed Input #0 | `0x201E` |
| High | High-Speed Input #1 | `0x201C` |
| High | HSO Port Output Interrupt #1 | `0x201A` |
| Low | External Interrupt | `0x2018` |
| Low | HSI Port Input Data Available | `0x2016` |
| Low | A/D End-Of-Conversion | `0x2014` |
| Low | Master I/O Timer Overflow | `0x2012` |
| Lowest | HSO Port Output Interrupt #2 | `0x2010` |

**Reset:** PC ← `0x2000` (S1: “in Memory Bank #8” — banking language also used on single-bank 8061 documentation; treat as physical 0x2000 for 8061).

**8065:** Wikipedia (S9) claims **40 channels**, 32 tied into HSI/HSO event system. Full vector table: transcribed from Ford HWREF Table 6-20 in `../02-processors/8065/tables.md` §5b (40 vectors `n2010–n205F`).

---

## 5. Clock / state time (timing baseline)

| Claim | Source | Notes |
|-------|--------|-------|
| Clock generator divides crystal by **3**; 1 state time = 3 oscillator periods | S1 eectch98 | Matches classic 8096, **not** 80C196 (÷2) |
| Master I/O timer clocked every **2.4 µs** at **15 MHz** crystal | S1 | = 12 state times if state = 200 ns |
| HSO CAM resolution: **12 state times** (one full CAM rotation) | S1 | HSO time resolution ≈ 2.4 µs @ 15 MHz |
| HSI FIFO depth **11** × 24-bit | S1 | time + pin state |
| HSO CAM **12** slots × 24-bit (16 time + 8 command) | S1 | |
| 16-bit add ~0.8 µs; 16×16 mul / 32÷16 ~5.2 µs @ 15 MHz | S1 | ~4 and ~26 state times if state=200 ns |
| Average instruction mix 1–2 µs | S1 | Rough; not a substitute for timing table |
| Clocks in field: ~12–24 MHz; bus ~1/3 processor clock | S18 | Hardware PROM emulation context |
| Motorola 8061 timing slightly off-spec vs Intel/Toshiba | S1 | Emulator may need vendor-agnostic timing first |

**Per-opcode state times for 8061:** **UNKNOWN** as complete table. Use Intel 8096 tables as **provisional** (S8) and mark divergence.

---

## 6. Opcode differences (8096 vs 8061/8065)

From S1 Tables 9–12 and local `../10-sources/8061_opcodes.txt`.

| Opcode | 8096 | 8061 | 8065 | Emulator note |
|--------|------|------|------|---------------|
| `10` | (unused/other) | — | **ROMBANK** | Bank select for code |
| `E3` | **BR** indirect | **not present** | not present | Do not implement BR |
| `F1` | — | **RETI** | **RETEI** | Interrupt return (critical) |
| `F4` | — | — | **BANK0** | Data/register bank |
| `F5` | — | — | **BANK1** | |
| `F6` | — | — | **BANK2** | |
| `FD` | **NOP** | **NOP** | **BANK3** | **Conflict:** BANK3 steals NOP encoding on 8065 |
| `FE` | prefix (signed mul/div) | **SIGND/ALT** | same | Prefix for signed arithmetic |
| `FF` | **RST** | **NOP** | **NOP** | Do **not** reset on FF for EEC |
| `4C–4F` etc. mul/div | Unsigned base | Renamed; signed via FE | same | Follow 8061 naming |

Addressing mode suffixes in maps: `d` direct, `=` immediate, `@` indirect, `()` indexed.

Full opcode grid: see S1 Tables 11–12 and [technical-notes.md](technical-notes.md) §CPU core.

---

## 7. HSI / HSO structural parameters

| Parameter | Value (S1) | Emulator impact |
|-----------|------------|-----------------|
| HSI inputs | 8 | Model 8 edge detectors |
| HSI FIFO | 11 deep × 24-bit | Overflow flag; data-ready IRQ |
| HSI capture | Timer + all-pin state on transition | Crank/PIP measurement path |
| HSO outputs | 10 | Injector/spark timing path |
| HSO CAM | 12 × 24-bit | Must scan/rotate each state or batch every 12 states |
| Shared timer | Master I/O timer 16-bit | Free-running; overflow IRQ |

---

## 8. Companion memory devices (module-level)

| Device | Role | Emulator abstraction |
|--------|------|----------------------|
| 8361 | Early ROM + 128 B RAM | External ROM+RAM region |
| 8763 | EPROM-class program memory | Primary strategy/cal image |
| 81C61 / 87C61 | RAM-I/O, KAM path | External RAM + LSO/port expansion |
| Custom M-Bus RAMs | Slave PC + DAR | **Not modeled at bus level** if flat memory OK |

**FACT (S9, S1):** M-Bus requires program counter + data address register **in each memory device**. Software emulator can collapse this to a flat byte array + cycle accounting if no hardware bus co-simulation.

---

## 9. J3 service port (relevant control lines)

From S1 Table 15 (A9L-era / '87 Mustang SD example). Useful for **external ROM override** and dump tools, not pure software CPU emu.

| Function | Notes |
|----------|-------|
| MB0–MB7 (D0–D7) | Multiplexed bus |
| DI, IT, STROBE | Bus control |
| EPROMDISABLE | Disable onboard PROM — aftermarket chips |
| RAMDISABLE, PAUSE, RESET, MRESET | Control |
| BS0, BS3 | Bank select (multi-bank modules) |
| KAPWR / KA5V | Keep-alive power domain |

---

## 10. Typical dump sizes (community practice)

| Class | Approx size | Notes |
|-------|-------------|-------|
| Early 8061 | 8–16 KB | Single small MROM |
| Classic EEC-IV | 32 KB | Common “bin” |
| Later EEC-IV | 56–64 KB | Full window dumps |
| 8065 multi-bank | 64–256+ KB | Concatenated banks; layout convention **varies** |

Exact load maps: see [rom-load-and-bin-format.md](rom-load-and-bin-format.md).

---

## 11. Emulator subsystem priority matrix

| Subsystem | Stub OK for boot? | Required for KOEO self-test | Required for fuel/spark sim | Cycle accurate? |
|-----------|-------------------|----------------------------|-----------------------------|-----------------|
| Register file + ALU | No | Yes | Yes | Soft |
| Decode all legal ops | No | Yes | Yes | Soft |
| SP / CALL / RET / RETI | No | Yes | Yes | Soft |
| Interrupt controller | Partial | Yes | Yes | Medium |
| Master timer | No | Likely | Yes | **Hard** (µs events) |
| HSI FIFO | Partial | Likely | Yes | **Hard** |
| HSO CAM | Partial | Likely | Yes | **Hard** |
| ADC | Return fixed values | Often | Yes | Soft (conversion delay ideal) |
| Watchdog | Must kick or disable | Yes | Yes | Soft |
| LSO / ports | Log writes | Yes | Yes | Soft |
| KAM | Zero or snapshot | Yes | Yes (adaptive) | Soft |
| M-Bus electrical | Yes (omit) | N/A | N/A | Only for HW co-sim |
| Serial / DCL | Yes | Optional | Optional | Soft |
| Plant (engine) | Yes | No | For closed loop | Separate model |
