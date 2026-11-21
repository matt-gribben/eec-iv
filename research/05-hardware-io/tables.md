# Hardware I/O — Tables

Companion tables for [technical-notes.md](./technical-notes.md).  
**FACT** sources: Tom Cloud *Technical Notes on the EEC-IV MCU* (eectec10 1997, eectch98 1998) unless noted.  
Pinouts are **examples**, not universal.  
Port and timing limits for every on-chip unit (8061 and 8065), crystal scaling and per-strategy rates: **[io-timing.md](./io-timing.md)**; the tables below are corrected against it.

---

## 1. 8061 on-chip I/O register map

| Addr | Read | Write | Notes |
|------|------|-------|-------|
| 0x00 | ZERO | — | Always zero |
| 0x02 | L.S. Port | L.S. Port | Low-speed outputs |
| 0x03 | I/O Port | I/O Port | Bidirectional |
| 0x04 | A/D LO | A/D channel command | Start conversion |
| 0x05 | A/D HI | Watchdog | Kick watchdog on write (whether a read also services it: CONFLICT C26, [io-timing.md](./io-timing.md#10-conflicts)) |
| 0x06–0x07 | Timer | — | Master I/O timer, **word read only**, +1 per 12 states |
| 0x08 | INT MASK | INT MASK | Bit map of enables |
| 0x09 | INT PEND | INT PEND | Pending flags |
| 0x0A | I/O STATUS | I/O STATUS | FIFO/overflow status |
| 0x0B | HSI sample | — | Captured pin state |
| 0x0C | HSI mask | HSI mask | Capture enables (any transition; the 8061 has no edge select) |
| 0x0D | HSI data hold | HSO command hold | CAM command byte |
| 0x0E–0x0F | HSI time hold | HSO time hold | 16-bit event time |

### Interrupt mask bits (addr 0x08/0x09) — Cloud Table 14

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

### I/O status bits (addr 0x0A) — Cloud

| Bit | Meaning |
|-----|---------|
| 5 | Interrupt priority 1/0 hi/low |
| 4 | Interrupt status 1/0 int serv/prog exe |
| 3 | A/D complete |
| 2 | HSI data ready |
| 1 | HSI potential overflow: set at ≥ 8 of 11 FIFO items, clear at ≤ 7 (HWREF Table 5-8) |
| 0 | HSO holding buffer and/or CAM full |

Bits 6-7 read 1; reset value 0xC8 (FACT, HWREF Fig 5-22, Table 5-9).

### HSO command byte fields (write 0x0D) — Architecture §5-3.8 / Cloud

Write order: **time word** (`0x0E`/`0x0F`) **then** command (`0x0D`).

| Bits | Field | Encoding |
|------|-------|----------|
| 0–3 | Channel | `0`–`9` = HSO0–9; `A`–`E` unassigned / Int #1 path; `F` = Output Int #2 (no pin) |
| 4 | **S** (level) | 1 = high, 0 = low (pin channels) |
| 5 | **T** (Int #1) | 1 = raise HSO Output Interrupt #1 |
| 6–7 | — | Not stored |

Full CAM fill/match/latency rules: [`../02-processors/8061/tables.md`](../02-processors/8061/tables.md) §7.

---

## 2. 8061 interrupt vectors

| Priority | Interrupt | Address |
|----------|-----------|---------|
| Highest | High-Speed Input #0 | 0x201E |
| High | High-Speed Input #1 | 0x201C |
| High | HSO Port Output Interrupt #1 | 0x201A |
| Low | External Interrupt | 0x2018 |
| Low | HSI Port Input Data Available | 0x2016 |
| Low | A/D End-Of-Conversion | 0x2014 |
| Low | Master I/O Timer Overflow | 0x2012 |
| Lowest | HSO Port Output Interrupt #2 | 0x2010 |

Reset: PC = **0x2000**.

---

## 3. 8061 CPU package I/O pin summary (Cloud Table 4)

68-pin package highlights (not full pinout):

| Function group | Pins (examples) |
|----------------|-----------------|
| HSO0–HSO9 | Multiple pins (HSO0–HSO9 labeled) |
| HSI0–HSI7 | Pins 47–54 class |
| LSO0–LSO7 | Low-speed outs |
| Analog A0–A12 | A/D channels |
| AVCC / AVSS | Analog supply |
| MB0–MB7 | Memory bus |
| XTAL1/2 | Crystal |
| /RESET, /ST, /PAUSE, DI, IT | Control |

Full pin table: Cloud eectch98 pp. 11–12; also saved PDF `../10-sources/pdfs/ford_eectch98.pdf`.

---

## 4. Example 60-pin ECM cable pinouts

### 4.1 Composite name list (common signals)

| Signal | Typical role | I/O class |
|--------|--------------|-----------|
| KAPWR | Keep-alive battery | Power in |
| VPWR | Switched vehicle power | Power in |
| PWR GND / CSE GND | Grounds | Ground |
| VREF | ~5 V sensor reference | Power out |
| SIG RTN | Sensor return | Ground out |
| PIP | Profile ignition pickup | HSI in |
| SPOUT / SAW | Spark command | HSO out |
| IDM | Ignition diagnostic monitor | HSI/digital in |
| INJ 1…n | Injector drivers | HSO → power stage |
| FP | Fuel pump relay | LSO out |
| FPM | Fuel pump monitor | Digital/analog in |
| ECT | Coolant temp | A/D |
| ACT | Air charge temp | A/D |
| TPS | Throttle position | A/D |
| MAP | Manifold pressure (freq) | HSI |
| MAF / MAF RTN | Mass air | A/D (analog) |
| HEGO / HEGOG | O2 sensor / ground | A/D |
| EVP | EGR valve position | A/D |
| EVR | EGR vacuum regulator | PWM out |
| ISC/BPA | Idle bypass air | PWM/stepper |
| VSS+ / VSS− | Vehicle speed | HSI |
| KS | Knock | Conditioned A/D |
| NDS/CES | Neutral drive | Switch in |
| BOO | Brake on/off | Switch in |
| ACC / ACCS | A/C clutch / request | Out / in |
| PSPS | Power steering pressure | Switch in |
| STI | Self-test input | Digital in |
| STO/MIL | Self-test out / CEL | Digital out |
| TAB/TAD / AM1/AM2 | Thermactor air | Solenoid out |
| IGN GND | Ignition ground | Ground |

### 4.2 Mustang A9L-oriented pins (Cloud Table 16 excerpt)

| Pin | A9L name | Description |
|-----|----------|-------------|
| 1 | Kapwr | Keep-alive power |
| 3 | VSS + | Vehicle speed + |
| 4 | IDM | Ignition diagnostic monitor |
| 6 | VSS − | Vehicle speed − |
| 7 | ECT | Engine coolant temp |
| 8 | FPM | Fuel pump monitor |
| 10 | ACC | A/C compressor clutch |
| 16 | IGN GND | Ignition ground |
| 17 | STO/MIL | Self-test / MIL |
| 20 | CSE GND | Case ground |
| 21 | ISC/BPA | Idle speed / bypass air |
| 22 | FP | Fuel pump relay |
| 25 | ACT | Air charge temp |
| 26 | VREF | Reference voltage |
| 29 | HEGO | Heated O2 |
| 36 | SPOUT | Spark out |
| 37 | VPWR | Vehicle power |
| 40 | PWR GND | Power ground |
| 45 | MAP | Manifold absolute pressure |
| 46 | SIG RTN | Signal return |
| 47 | TPS | Throttle position |
| 48 | STI | Self-test input |
| 49 | HEGOG | HEGO ground |
| 56 | PIP | Profile ignition pickup |
| 57 | VPWR | Vehicle power |
| 58 | INJ 1 | Injector bank 1 |
| 59 | INJ 2 | Injector bank 2 |
| 60 | PWR GND | Power ground |

**Note:** SEFI 5.0 cars have more injector pins / different mapping than dual-bank listings. Always use year-specific EVTM.

---

## 5. Sensor transfer functions

### 5.1 ACT (Cloud Table 52 / 50)

| Air temp °F | Voltage (VREF=5.0) |
|-------------|---------------------|
| 50 | 3.52 |
| 68 | 3.06 |
| 86 | 2.62 |
| 104 | 2.16 |
| 122 | 1.72 |
| 140 | 1.35 |
| 158 | 1.04 |
| 176 | 0.80 |
| 194 | 0.61 |
| 212 | 0.47 |
| 230 | 0.36 |
| 248 | 0.28 |

ECT uses the same thermistor family in most apps (separate table in service manuals; values similar).

### 5.2 Mustang MAF transfer (Cloud Table 54) — kg/h vs volts

| kg/h | V | kg/h | V |
|------|-----|------|-----|
| 13.307 | 0.57 | 160.955 | 2.45 |
| 18.377 | 0.75 | 182.184 | 2.58 |
| 23.446 | 0.88 | 201.511 | 2.69 |
| 32.318 | 1.09 | 243.017 | 2.91 |
| 36.437 | 1.18 | 295.296 | 3.15 |
| 44.358 | 1.32 | 347.258 | 3.35 |
| 53.863 | 1.47 | 399.220 | 3.54 |
| 62.101 | 1.57 | 499.341 | 3.89 |
| 72.557 | 1.69 | 595.661 | 4.18 |
| 82.062 | 1.80 | 695.149 | 4.44 |
| 89.983 | 1.89 | 835.193 | 4.77 |
| 99.805 | 1.99 | | |
| 119.766 | 2.15 | | |
| 141.945 | 2.32 | | |

### 5.3 MAP frequency (service consensus)

| Condition | Typical frequency (Hz) | Notes |
|-----------|------------------------|-------|
| High vacuum / idle | ~90–110 | Vehicle-dependent |
| Mid load | intermediate | |
| Atmosphere / WOT / KOEO | ~150–162 | Sea level class |

**Measure with frequency counter / scope, not DC volts.**

### 5.4 Knock sensor parts (Cloud Table 53)

| Part # | Res. | Color | Usage | Thread |
|--------|------|-------|-------|--------|
| E3AF-AA | 5.4 kΩ | BLK | 5.8L Ford/Mercury | 1/2-13 UNC |
| E3ZSF-AA | 5.7 kΩ | GRY | 2.3L Turbo T-bird | M12×1.5 |
| E6TF-AA | 6.45 kΩ | BLK | 2.9L Ranger/Bronco II | M10×1.5 |
| E5TF-AA | 6.0 kΩ | BLK | 3.0L Taurus/Sable/Aerostar | M10×1.5 |
| 37TF-AA | 9.5 kΩ | WHT | 4.9L Econoline/Bronco | M10×1.5 |

---

## 6. Ignition timing relationships

### 6.1 TFI

| Signal | Characteristic |
|--------|----------------|
| PIP duty | ~50% (Signature PIP: #1 ~35%) |
| PIP base edge | ~10° BTDC (distributor set) |
| SPOUT | Same electrical class as PIP; fire on falling edge |
| LOS | SPOUT open → fire on PIP rising @ base |
| Max accel track | ~250 Hz/s (Cloud) |

### 6.2 EDIS SAW

```
SAW_µs = 1536 − (25.6 × advance_degrees)
```

| Advance | SAW width |
|---------|-----------|
| 57.5° BTDC | ~64 µs |
| 29° BTDC | ~794 µs |
| 0° TDC | 1536 µs |
| 10° ATDC | ~1792 µs |

Resolution: 4 µs.

The strategies in the public set compute **1540** − 25.6×° and clip to 68–1796 µs (0x44–0x704); a +2048 µs offset requests multi-spark. Details and sources: [edis.md](./edis.md).

### 6.3 EDIS module pins (community pin tables)

**4-cyl example**

| Pin | Signal |
|-----|--------|
| 1 | PIP out |
| 2 | IDM |
| 3 | SAW |
| 4 | IGN GND |
| 5 | VRS− |
| 6 | VRS+ |
| 7 | VRS shield |
| 8 | VPWR |
| 9 | PWR GND |
| 10 | COIL 1 |
| 11 | CTO |
| 12 | COIL 2 |

**8-cyl example** (different pin order — verify module)

| Signal | Role |
|--------|------|
| PIP | To EEC |
| IDM | Diagnostic to EEC |
| SAW | From EEC |
| VRS± | Crank VR |
| COIL 1–4 | Wasted spark pairs |

---

## 7. HSI/HSO capacity summary

| Resource | Count / depth | Tick (15 MHz xtal) |
|----------|---------------|---------------------|
| HSI channels | 8 | Capture on edge |
| HSI FIFO | 11 × 24-bit + holding register = **12 events** (**Architecture** 5-3.7) | capture ≥ 16 states apart; min pulse 2 states; data available 42-58 states after the edge |
| HSO channels | 10 | Level set/clear at match |
| HSO CAM | 12 × 24-bit + 1 hold (**Architecture**) | 1 slot/state; full scan = 1 timer tick |
| Master timer | 16-bit, +1 per **12** states | **2.4 µs / count**; wrap 157.3 ms |
| HSO lead | command in the holding buffer ≥ 2 ticks before the event; tag = wanted count − 1 | ≥ 4.8 µs |
| HSO status bit 0 | Buffer and/or CAM full | Overwrite hold if write while full |
| A/D | 13 ch × 10-bit, no sample-and-hold, **176 states** | 35.2 µs; EOC interrupt |
| Watchdog | reference 0x05 every 46,080-49,152 states | 9.22-9.83 ms |

8065 equivalents (30-slot CAM, 15-deep FIFO, 32-state tick, 174-state A/D) and the other crystals: [io-timing.md §1.2, §2](./io-timing.md#12-scaled-values).

---

## 8. Power and reference

| Rail | Nominal | Notes |
|------|---------|-------|
| KAPWR | Battery | KAM, continuous memory |
| VPWR | 10–14 V keyed/relay | Main module power |
| VREF | ~5.0 V | Sensor reference (Cloud glossary 4–6 V) |
| Logic brownout | ~8 V | Cloud: EEC stops below ~8 V |
| Module temp rating | 80°C cont / 100°C int | Cloud |

---

## 9. Common diagnostic connector signals (self-test)

| Signal | Action |
|--------|--------|
| STI → SIG RTN | Enter self-test (KOEO/KOER) |
| STO / MIL | Code flash output |
| Fuel pump DLC pin | Ground to force pump on (service) |
| SCP+/− | Late EEC-IV live data (not all vehicles) |
| DCL DATA pair (often cited PCM **18/19**) | CART/DCL streaming on equipped modules — see [`../06-diagnostics/`](../06-diagnostics/) §14; **verify pinout per harness** |
