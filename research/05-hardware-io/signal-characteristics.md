# Signal Characteristics Quick Reference

One-page electrical/timing cheat sheet for EEC-IV vehicle I/O.  
Details and citations: [technical-notes.md](./technical-notes.md), [sources.md](./sources.md).

Legend: **A/D** = analog to 10-bit ADC · **HSI** = high-speed capture · **HSO** = timed digital out · **LSO** = low-speed digital out

---

## Inputs

| Signal | Levels / waveform | Frequency / rate | Path into MCU | Strategy notes |
|--------|-------------------|------------------|---------------|----------------|
| **PIP** (TFI/EDIS) | ~0 / battery (~12 V) square; ~50% duty (Signature #1 ~35%) | N_cyl/2 pulses per rev (EDIS too: EDIS-4 2/rev, EDIS-6 3/rev, EDIS-8 4/rev; see [edis.md](./edis.md)). Cloud cites ~45–55 Hz @ 1000 RPM (verify vs formula) | HSI | RPM, fuel/spark schedule; LOS if lost |
| **IDM** | Filtered coil primary pulse or digital (CCD) | Same event rate as sparks | Digital/HSI | Diagnostics; PIP↔IDM tests |
| **VSS±** | Differential pulse train | Speed-dependent (tone wheel) | HSI | MPH, dashpot, fans, cruise |
| **MAP/BAP (Ford freq)** | ~5 V square, ~50% duty | ~90–162 Hz typical full range | HSI | Load/baro; **not** DC voltage |
| **MAF (analog)** | ~0.25–0.5 V zero flow → ~4.5–5.0 V max | DC (slow air dynamics) | A/D | kg/h via cal transfer FN |
| **TPS** | ~0.5–1.2 V closed → ~4+ V WOT | DC; fast tip-in | A/D | Idle/WOT/accel; self-learns closed |
| **ECT** | Thermistor divider; cold high V (~3–4 V), hot low (~0.3–0.6 V) | DC slow | A/D | Fans, open/closed loop, crank fuel |
| **ACT/IAT** | Same family as ECT | DC slow | A/D | Density, spark/fuel modifiers |
| **HEGO/EGO** | ~0.1 V lean ↔ ~0.8–0.9 V rich; switch ~0.45 V | Switch rate limited; 300–1500 ms λ step | A/D (+ LPF) | Closed-loop trim only |
| **EVP** | Potentiometer 0–VREF | DC | A/D | EGR position feedback |
| **PFE** | Analog pressure | DC | A/D | Pressure-feedback EGR |
| **KS** | AC knock ring (conditioned) | kHz band after filter | A/D / detect | Spark retard |
| **NDS/MLP/BOO/PSPS/ACCS** | Switch to gnd or V | On/off | Port / A/D | Mode selects |
| **FPM** | Sense of pump power | On/off / voltage | Digital/A/D | Fuel pump diagnostics |
| **STI** | Ground to enter self-test | — | Port | KOEO/KOER |

## Outputs

| Signal | Levels / waveform | Timing | Path from MCU | Strategy notes |
|--------|-------------------|--------|---------------|----------------|
| **SPOUT** (TFI) | Logic square like PIP | Phase-delayed falling edge fires coil | HSO | Advance = delay vs PIP; open = LOS base timing |
| **SAW** (EDIS) | +5 V pulse, width-coded | PW = 1536 − 25.6×° µs (module); strategies send 1540 − 25.6×°, clipped 68–1796 µs; +2048 µs = multi-spark ([edis.md](./edis.md)) | HSO | Not phase delay; EDIS times spark |
| **Injectors** | Low-side to ground; +12 V feed | PW from fuel calc; bank or sequential vs PIP | HSO → drivers | Offset vs battery voltage |
| **FP relay** | Low-side coil drive | On with run/crank rules | LSO | Brief KOEO prime |
| **ISC/IAC** | PWM duty or stepper steps | Background update | LSO/PWM | Idle airflow |
| **EVR** | Duty cycle to vacuum reg | Background | PWM | EGR flow |
| **EDF/HEDF** | Relay low-side | On ECT/VSS rules | LSO | Cooling fans |
| **TAB/TAD/CANP** | Solenoid low-side | Mode-based | LSO | Emissions air / purge |
| **Trans solenoids** | On/off or PWM EPC | Shift schedule | LSO/PWM | Electronic autos only |
| **STO/MIL** | Active low flash / lamp | Codes / continuous | Port | Diagnostics |

## Power rails

| Rail | Nominal | Critical behavior |
|------|---------|-------------------|
| KAPWR | 12 V always | KAM retention |
| VPWR | 10–14 V run | Module power; brownout ~8 V |
| VREF | ~5.0 V | Ratiometric sensors; **do not short to B+** |
| SIG RTN | 0 V sensor | Separate from noisy power ground |
| IGN GND | 0 V ign | TFI/EDIS reference |

## Timing constants (8061 @ 15 MHz)

| Quantity | Value | Source |
|----------|-------|--------|
| Oscillator | 15 MHz (common) / 18 MHz | Architecture Table 5-4; Cloud |
| State time | 3 osc periods | Architecture / Cloud |
| Master I/O timer tick | 12 states = **2.4 µs @ 15 MHz** | Architecture §5-3.6 |
| HSI FIFO depth | 11 × 24-bit | Architecture |
| HSO CAM depth | 12 × 24-bit + hold | Architecture §5-3.8 |
| HSO command | ch nibble + S + T | Architecture Fig 5-14 |
| A/D resolution | 10-bit | Cloud / Wikipedia |
| A/D channels | 13 | Cloud |

## Emulator plant defaults (suggested smoke-test)

| Channel | Idle smoke-test value |
|---------|----------------------|
| PIP | 800 RPM equivalent edges |
| TPS | 0.7 V |
| ECT | ~0.6 V (~180–200 °F class) or cold ~3 V for open-loop |
| ACT | ~1.5–2.0 V ambient-ish |
| MAP freq | ~100 Hz |
| MAF V | ~0.7–1.0 V |
| HEGO | Toggle 0.2↔0.8 V at ~1 Hz if closed-loop desired |
| VSS | 0 Hz (parked) |
| NDS | Neutral asserted |
| SPOUT/SAW | Capture only; optional loopback IDM |

Adjust to match the calibration under test.
