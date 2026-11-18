# EEC-IV Architecture — Tables

**Parent:** [technical-notes.md](./technical-notes.md)  
**Last updated:** 2026-08-03  

Values marked **[Cloud]** from Tom Cloud *Technical Notes on the EEC-IV MCU* (1997/1998). Values marked **[WP]** from Wikipedia *Intel 8061* / *Ford EEC*. Verify against silicon before treating as golden for emulator certification.

---

## 1. Processor comparison (system view)

| Feature | 8061 | 8065 | 8096 (commercial) |
|---------|------|------|-------------------|
| Primary use | EEC-IV | Late EEC-IV / EEC-V class | Non-Ford MCS-96 market |
| Address space | 64 KB | Up to ~1 MB (banked) | 64 KB typical |
| Register file | ~256 B (`00`–`FF`) | Expanded, multi-bank regs [WP] | Similar MCS-96 model |
| Stack pointer | `0x0010` [WP/Cloud] | `0x0020` [WP] | Differs by part |
| Reset vector / PC | `0x2000` | `0x2000` (+ bank context) | Often `2080` family — **different** |
| IRQ vectors | `0x2010`–`0x201F` | Enhanced count [WP] | Different layout |
| HSI channels | 8 | Enhanced | Shared/reduced pins |
| HSO channels | 10 | Enhanced | Fewer discrete pins |
| ADC | 10-bit, many ch | Enhanced | 10-bit, fewer ch typical |
| Bank opcodes | No | Yes (BANK0–3, ROMBANK) | No |
| Memory bus | M-Bus burst + slave PC | Memory controller + banks | Conventional mux bus |
| Second sources | Intel, Toshiba 6127, Motorola | Ford Microelectronics line | Intel commercial |

---

## 2. 8061 on-chip register / SFR map

**[Cloud Table 14]** — read vs write where dual-purpose.

| Address | Read | Write | Notes |
|---------|------|-------|-------|
| `0000`–`0001` | ZERO (R/O) | — | Constant zero register |
| `0002` | Low-speed I/O | Low-speed I/O | Uni-directional LSO port |
| `0003` | Bidirectional I/O | Bidirectional I/O | |
| `0004` | A/D result low | A/D channel select | |
| `0005` | A/D result high | **Watchdog** | Kick WDT on write |
| `0006`–`0007` | I/O timer (R/O) | — | Master timer |
| `0008` | Interrupt mask | Interrupt mask | See bit table |
| `0009` | Interrupt pending/status | (same layout) | |
| `000A` | I/O status | I/O status | HSI/HSO/ADC flags |
| `000B` | HSI sample (R/O) | — | |
| `000C` | HSI input mask | HSI input mask | |
| `000D` | HSI data hold | **HSO command** | Write byte after HSO time |
| `000E`–`000F` | HSI time hold | **HSO time** | Write word before command |
| `0010`–`0011` | Stack pointer | Stack pointer | |
| `0012`–`00FF` | General register file | General register file | |

### 2.1 Interrupt mask bits (`0008`) **[Cloud]**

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

### 2.2 I/O status bits (`000A`) **[Cloud]**

| Bit | Meaning |
|-----|---------|
| 5 | Interrupt priority hi/lo |
| 4 | Interrupt status (service vs program) |
| 3 | A/D complete |
| 2 | HSI data ready |
| 1 | HSI input overflow |
| 0 | HSO output overflow |

---

## 3. Interrupt vector table (8061)

**[Cloud Table 13]**

| Priority order | Interrupt | Vector (addr of ISR pointer) |
|----------------|-----------|------------------------------|
| 1 (highest) | High-Speed Input #0 | `0x201E` |
| 2 | High-Speed Input #1 | `0x201C` |
| 3 | HSO Port Output Interrupt #1 | `0x201A` |
| 4 | External Interrupt | `0x2018` |
| 5 | HSI Port Input Data Available | `0x2016` |
| 6 | A/D End-Of-Conversion | `0x2014` |
| 7 | Master I/O Timer Overflow | `0x2012` |
| 8 (lowest) | HSO Port Output Interrupt #2 | `0x2010` |

**Reset:** PC ← `0x2000`.

---

## 4. External memory map (8061, Cloud synthesis)

**Caution:** Cloud notes OCR uncertainty on several boundaries.

| Range (hex) | Label (Cloud) | Notes |
|-------------|---------------|-------|
| `0000`–`00FF` | Internal registers | On-chip |
| `0100`–`03FF`? | External RAM (~768 B label) | Family-dependent |
| `0400`–`09FF`? | Future use (~1536 B label) | |
| `0A00`–`0BFF`? | **KAM** (512 B label) | Conflicts with 128 B chip text |
| `0C00`–`0FFF` | Calibration console (4K) | Development tools |
| `1000`–`1FFF` | Engineering console (4K) | Development tools |
| `2000` | Reset entry | Start of ROM image logical base |
| `2010`–`201F` | Interrupt vectors | |
| `2020`–`BFFF`? | Program memory (~40K class) | Strategy + calibration |
| `C000`–`DFFF` | Calibration console | |
| `E000`–`FFFF` | Engineering console | |

---

## 5. HSI / HSO hardware parameters (8061 notes)

| Parameter | Value | Source |
|-----------|-------|--------|
| HSI channels | 8 | WP, Cloud |
| HSI FIFO depth | 11 × 24-bit | Cloud |
| HSO channels | 10 | WP, Cloud |
| HSO CAM slots | 12 × 24-bit (16 time + 8 cmd) | Cloud |
| Master timer | 16-bit, +1 per state time | Cloud |
| State time | 3 oscillator periods | Cloud, MCS-96 analogy |
| Example: 15 MHz crystal | State = 0.2 µs? **Wait** — Cloud states timer every **2.4 µs** at 15 MHz | Cloud HSI section: “clocked every 2.4 microseconds (15 MHz crystal)” → implies **effective timer tick** may be 8× state or documentation equates differently — **VERIFY** (see open questions) |
| HSO CAM full scan | 12 state events | Cloud |
| ADC resolution | 10-bit | WP, Cloud |
| ADC channels (68-pin class) | 13 | Cloud |
| LSO outputs | 8 | Cloud |
| Bidirectional I/O | 2 | Cloud |
| Total I/O lines cited | 41 | Cloud |

**Emulator note:** Resolve 2.4 µs vs fxtal/3 with scope measurement on real module before locking timing model.

---

## 6. 8061 CPU pinout (68-pin, Cloud Table 4)

Partial listing — full table in Cloud PDF. Orientation as in source.

| Pin | Signal | Pin | Signal |
|-----|--------|-----|--------|
| 1–2 | unused | 35–42 | A4,A5,A7,A6,A2,A0,A1,A3 |
| 3 | /RESET | 43 | AVCC |
| 4–13 | HSO9…HSO0 | 44 | VSS |
| 14 | GND VSS | 45 | NC |
| 15–16 | xtal2, xtal1 | 46 | VBB |
| 17–24 | LSO7…LSO0 | 47–54 | HSI0…HSI7 |
| 25–26 | I/O1, I/O0 | 55 | VCC |
| 27 | EXT INT | 56 | NC |
| 28 | VCC | 57 | DI |
| 29 | AVSS | 58 | IT |
| 30–34 | A10,A11,A9,A8,A12 | 59 | /ST |
| | | 60 | /PAUSE |
| | | 61–68 | MB0…MB7 |

**M-Bus controls:** DI (direction), IT (instruction transfer), /ST (strobe), /PAUSE.  
**Modes (DI,IT):** load DAR / write data `(0,0)`; read data `(1,0)`; load SPC `(0,1)`; read program `(1,1)` — full protocol + AC: `../02-processors/8061/tables.md` §17.

---

## 7. Companion memory pin highlights

### 7.1 8763 EPROM class **[Cloud Table 7]**

| Function | Notes |
|----------|-------|
| MB0–MB7 | M-Bus |
| /EPROMDIS | From J3 — disable onboard ROM |
| /TSTSTB | Test strobe |
| RP0–RP4 | ROM port bits |
| /MRESET | Memory reset |
| DI, IT, /ST | Bus controls |
| /CE | Chip enable |

### 7.2 87C61 RAM/IO **[Cloud Table 6]**

| Function | Notes |
|----------|-------|
| KAPWR | Keep-alive power pin on some assemblies |
| MB0–MB7 | M-Bus |
| DI, IT, /ST | Bus controls |

### 7.3 Chipset legend **[Cloud Table 8]**

| Abbr | Meaning |
|------|---------|
| RP | ROM port |
| OCP | Off-chip port |
| MB | External memory bus |
| EER | Execute enable register |
| DAR | Data address register |
| DI | Direction indicator |
| IT | Instruction transfer |
| STB | Strobe |

---

## 8. J3 service port pinout (example: ’87 Mustang DA1)

**[Cloud Table 15]** — view facing connector on PCM; odd pins component side.

| Pin | Signal | Notes |
|-----|--------|-------|
| 1 | VREF (+5) | |
| 2 | VCC | |
| 3 | KA5V | Keep-alive 5 V domain |
| 4 | access / logic | High for access (IC4 pin) |
| 5–19 odd | D0–D7 | M-Bus data |
| 6 | EXTINT | |
| 8 | PAUSE\ | |
| 10 | RESET\ | |
| 12 | MRESET\ | |
| 14 | ERASE | Flash-era? |
| 16 | EPROMDISABLE\ | Pull-up 10k on some |
| 18 | RAMDISABLE\ | |
| 20 | PROGRAM | |
| 21 | STROBE\ | |
| 22 | TSTSTB\ | |
| 23 | IT | |
| 24 | BS3 | Bank select (multi-bank modules) |
| 25 | DI | |
| 26 | BS0 | Bank select |
| 27/28 | VPWR | |
| 29/30 | PWR GND | |

Exact wiring varies by module generation — always verify for target ECU.

---

## 9. Vehicle harness highlights (60-pin class, A9L-oriented)

**[Cloud Table 16]** — common signals (not complete for all vehicles).

| Pin | Signal | Direction / role |
|-----|--------|------------------|
| 1 | KAPWR | Battery keep-alive |
| 2 | BOO | Brake on/off |
| 3 / 6 | VSS ± | Vehicle speed |
| 4 | IDM | Ignition diagnostic monitor |
| 7 | ECT | Coolant temp |
| 8 | FPM | Fuel pump monitor |
| 16 | IGN GND | To TFI |
| 17 | STO/MIL | Self-test / check engine |
| 20 | CSE GND | Case ground |
| 21 | ISC/BPA | Idle air |
| 22 | FP | Fuel pump control |
| 23 | KS | Knock |
| 25 | ACT | Air charge temp |
| 26 | VREF | 5 V ref out |
| 27 | EVP / HEGO (app-dep) | |
| 29 | HEGO | O2 |
| 36 | SPOUT | Spark out |
| 37 / 57 | VPWR | Switched power |
| 40 / 60 | PWR GND | |
| 45 | MAP | |
| 46 | SIG RTN | |
| 47 | TPS | |
| 48 | STI | Self-test input |
| 49 | HEGOG | O2 ground |
| 56 | PIP | From TFI |
| 58 / 59 | INJ1 / INJ2 | Injector banks |

---

## 10. Opcode differences snapshot (8096 vs 8061/8065)

**[Cloud Tables 9–10]** — abbreviated; full map in Cloud and [`../03-instruction-set/`](../03-instruction-set/).

| Op | 8096 | 8061 | 8065 |
|----|------|------|------|
| `10` | — | — | **ROMBANK** |
| `E3` | BR | not present | not present |
| `F1` | — | **RETI** | **RETEI** |
| `F4` | — | — | **BANK0** |
| `F5` | — | — | **BANK1** |
| `F6` | — | — | **BANK2** |
| `FD` | NOP | — / BANK3 map | **BANK3** |
| `FF` | RST | **NOP** | **NOP** |
| `FE` | signed mul/div prefix | SIGND/ALT | SIGND/ALT |

Many arithmetic ops split 2-operand vs 3-operand encodings; many renames (ADD→AD2W/AD3W, etc.).

---

## 11. Timing performance quotes (15 MHz crystal, Cloud)

| Operation | Time quoted |
|-----------|-------------|
| 16-bit addition | 0.8 µs |
| 16×16 multiply or 32÷16 divide | 5.2 µs |
| Typical instruction mix average | 1–2 µs |
| Real-time control budget (design goal) | ≤ 2.5 ms for spark + EGR + sequential injectors |

Treat as **order-of-magnitude / source claims**, not certified cycle tables.

---

## 12. Strategy vs calibration examples

| Strategy (algorithms) | Example calibration (catch code) | Application class |
|-----------------------|----------------------------------|-------------------|
| GUFB | A9L, A9P, A3M, … | Fox-body 5.0 MAF era |
| (many others) | DA1, … | Speed-density Mustangs etc. |

Binary image size heuristics **[Binary Editor]**:

| File size | Banks |
|-----------|-------|
| ~56 KB | 1 bank |
| ~112 KB | 2 bank |
| ~256 KB | 4 bank |

---

## 13. LOS output state summary (one documented hardware path)

**[Cloud LOS]** when watchdog/LOS engaged:

| Output | LOS state |
|--------|-----------|
| Self-test output | ON |
| Injector banks 1 & 2 | Fixed PW, PIP-triggered |
| Fuel pump relay | ON |
| EGR vacuum regulator | OFF |
| Idle speed control | OFF |
| Air management 1/2 | OFF |
| Many misc pins | OFF |
| Inputs | Ignored |
| TFI (if SPOUT lost, separate) | Base timing fire |

---

*See [sources.md](./sources.md) for provenance of each major table.*
