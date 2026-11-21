# EEC-IV Sensors, Actuators, and I/O Hardware — Technical Notes

**Topic:** hardware-io  
**Depth:** deep  
**Last research pass:** 2026-08-03  
**Audience:** diagnostics tooling + 8061/8065 emulator peripheral models that run genuine ROM dumps

## Labeling convention

- **FACT** — stated in a citable primary or high-quality secondary source (see [sources.md](./sources.md)).
- **INFERENCE** — synthesis from multiple sources or strategy behavior; may be wrong on some strategies.
- **UNKNOWN** — not found after search; do not invent numbers.

---

## 1. Architecture overview

### 1.1 Where I/O lives

**Port and timing limits** (every unit below, 8061 and 8065 side by side, with crystal scaling, per-strategy software rates and the emulator's model) are in **[io-timing.md](./io-timing.md)**. Figures on this page that disagreed with it were corrected on 2026-11-21 ([io-timing.md §11.2](./io-timing.md#112-statements-elsewhere-in-the-corpus-that-this-work-contradicts)).

**FACT:** The EEC-IV MCU is built around the Intel 8061 (and later 8065) microcontroller with dedicated high-speed I/O co-processors and a multi-channel A/D converter on-chip. Wikipedia and Tom Cloud’s technical notes agree on the major blocks:

| Block | 8061 capability | Typical vehicle use |
|-------|-----------------|---------------------|
| HSI (High-Speed Input) | 8 channels, event capture into FIFO with master timer stamp | PIP, VSS, frequency MAP/BAP, Signature PIP edges, sometimes MAF frequency variants |
| HSO (High-Speed Output) | 10 channels, timed events via CAM (content-addressable) | Injector pulse start/stop, SPOUT timing, some timed solenoids |
| A/D | Multichannel 10-bit successive approximation (Cloud: 13 channels) | TPS, ECT, ACT, HEGO, EVP, knock (conditioned), battery/VBATT, some analog MAF |
| LSO / low-speed ports | 8 low-speed digital outputs + bidirectional I/O | Relays (FP, EDF/HEDF), on/off solenoids (TAB/TAD, CANP, LUS), ISC drive (PWM or stepper interface), diagnostic STO |
| Master I/O timer | Shared 16-bit timer for HSI/HSO | Timebase for all high-speed pulse I/O |

**FACT (Cloud eectch98 / Wikipedia):** HSI captures a 16-bit timer value plus the new state of all 8 pins whenever a transition is detected on an enabled pin; FIFO is implemented in small dynamic RAM. HSO stores event times + command bytes in a CAM (Cloud: 12-slot × 24-bit; Wikipedia: CAM-like); when timer matches, the event fires and the slot frees.

**FACT (Cloud):** Master I/O timer clocks every **2.4 µs** with a **15 MHz** crystal (one “state time” = 3 oscillator periods; timer tick related to that).

**INFERENCE:** Emulator must model the master timer, HSI FIFO overflow behavior, HSO CAM fill/empty, and A/D EOC interrupt or the strategy will hang waiting for events that never complete.

### 1.2 Register window (I/O space)

**FACT (Cloud eectch98 register map):** On-chip I/O registers occupy low addresses. Key read/write map:

| Addr | Read | Write |
|------|------|-------|
| 00 | Zero register | (NU) |
| 02 | L.S. Port | L.S. Port |
| 03 | I/O Port | I/O Port |
| 04 | A/D LO | A/D command (channel #) |
| 05 | A/D HI | Watchdog |
| 06–07 | Timer | (NU / R-O) |
| 08 | Interrupt mask | Interrupt mask |
| 09 | Interrupt pending | Interrupt pending |
| 0A | I/O status | I/O status |
| 0B | H.S. Data (HSI sample) | (R/O related) |
| 0C | H.S. Mask | HSI input mask |
| 0D | H.S. Buffer / HSI hold | HSO command hold |
| 0E–0F | H.S. Time | HSO time hold |

**FACT (Cloud interrupt vectors, 8061):**

| Priority | Source | Vector |
|----------|--------|--------|
| Highest | HSI #0 | 0x201E |
| High | HSI #1 | 0x201C |
| High | HSO output interrupt #1 | 0x201A |
| Low | External interrupt | 0x2018 |
| Low | HSI data available | 0x2016 |
| Low | A/D end-of-conversion | 0x2014 |
| Low | Master I/O timer overflow | 0x2012 |
| Lowest | HSO output interrupt #2 | 0x2010 |

**FACT:** Reset PC = 0x2000.

See also [`../04-memory-map/`](../04-memory-map/) for full external map (KAM, program, consoles).

### 1.3 Power rails and sensor supplies (vehicle side)

**FACT (Cloud pinout tables, service literature patterns):**

| Name | Typical role |
|------|----------------|
| **KAPWR** | Keep-Alive Power — battery feed for KAM (~128–512 bytes class) and continuous memory; stays hot with key off |
| **VPWR** | Vehicle Power — key-switched / relay-fed 10–14 V to module logic and many actuators (after ICM/relay on later cars) |
| **VREF** | Regulated ~5 V (Cloud glossary: “4–6 volts” reference; practice is ~5.0 V) to ratiometric sensors (TPS, EVP, some potentiometers) |
| **SIG RTN** | Signal return (sensor ground) for VREF-referenced sensors — **not** chassis power ground |
| **PWR GND / CSE GND** | Power/case grounds |
| **IGN GND** | Dedicated ignition ground path (TFI/EDIS reference) |

**FACT (Cloud eectch98 warning):** Sensor +5 V (VREF) is the **same** rail as CPU +5 V. Shorting VREF to battery via a test light can destroy the module (“spitzensparken und poppencorken”).

**INFERENCE for emulator:** Model KAPWR loss (KAM clear), VPWR brownout (strategy may shut down below ~8 V — Cloud notes EEC stops working when input drops below about 8 V), and VREF integrity (TPS/EVP scale with VREF).

### 1.4 Vehicle harness connector

**FACT:** Production EEC-IV modules use a **60-pin** main connector (bolt-retained). Pin functions are **strategy- and vehicle-dependent**. Cloud documents several overlays (Mustang A9L, 1991 Ranger 2.3, F-Series with/without E4OD, etc.). Representative assignments appear in [tables.md](./tables.md).

**Do not treat any single pinout as universal.** Always verify against the EVTM / PC/ED for the calibration under study.

---

## 2. High-speed digital I/O (HSI / HSO)

### 2.1 HSI — pulse measurement

**FACT (Wikipedia + Cloud):**

- 8 HSI channels.
- On any transition of an enabled pin, hardware records master-timer time + pin state into an 11-deep FIFO plus a holding register: **12 events** before further captures are ignored (FACT, HWREF 5-3.7, 5-3.7.3; [io-timing.md §2.3](./io-timing.md#23-hsi-high-speed-input)). The 8061 has no per-pin edge selection; the 8065 has.
- Interrupts: dedicated HSI#0 / HSI#1 (high priority), and HSI data-available (lower).
- I/O status bit 1 is a *potential* overflow flag: set at 8 or more items of 11, cleared at 7 or fewer (FACT, HWREF Table 5-8).

**Typical HSI consumers (INFERENCE + multi-source practice):**

| Signal | Edges of interest | Why strategy needs it |
|--------|-------------------|------------------------|
| **PIP** | Rising and/or falling | Engine position, RPM, fuel scheduling, spark phase |
| **VSS** | Period between pulses | Road speed, dashpot, fan inhibit, cruise, some shift scheduling |
| **MAP/BAP (frequency)** | Square-wave period | Load / baro (Ford frequency MAP family) |
| **Signature PIP** | Duty-cycle anomaly | Cylinder #1 identification (SEFI) |
| **IDM** | Coil fire confirmation | Diagnostics (misfire/no-spark codes) |

**Emulator notes (FACT/INFERENCE):**

- Strategy often assumes PIP arrives periodically; loss of PIP triggers **LOS** (Limited Operation Strategy) spark/fuel.
- HSI timer is free-running; period measurement = delta of successive captures (handle wrap of 16-bit timer).
- **CONFLICT (C14 in [io-timing.md](./io-timing.md#10-conflicts)):** Cloud says the HSI can interrupt on the first FIFO entry or when the next entry would overflow. Ford gives the 8061 neither interrupt (only HSI0/HSI1 pin interrupts and "data available"); the 8065 adds a FIFO 50 % full interrupt. Ford preferred.

### 2.2 HSO — pulse generation

**Primary silicon detail:** [`../02-processors/8061/tables.md`](../02-processors/8061/tables.md) §7 and [`../02-processors/8061/technical-notes.md`](../02-processors/8061/technical-notes.md) §6.4 (Architecture Manual §5-3.8). Summary here for vehicle I/O context.

**FACT (Architecture + Cloud):**

- 10 HSO outputs (HSO0–HSO9).
- 24-bit entries = **16-bit time-tag** + **8-bit command** in a **12-slot CAM** + 1-deep hold buffer.
- Write **time** to `0x0E`/`0x0F` **then** command to `0x0D`. Both loads required to commit.
- Command bits: **b3–0 channel**, **b4 level S**, **b5 IRQ-T (Int #1)**, b7–6 not stored. Channel `0xF` = Int #2 only; `0xA`–`0xE` unassigned / Int #1 path.
- Match: carousel compares **one slot per machine state**; full scan 12 states = **one master timer tick**. Pin updates apply **after** full scan of all slots that match that tick.
- Overflow: I/O Status bit 0 = hold full and/or CAM full; writing while full **overwrites** the hold entry (lost event). Strategies poll bit 0 before schedule.
- Two HSO IRQs: #1 high priority (`0x201A`), #2 lowest (`0x2010`). IRQs once in CAM **cannot be cancelled**.
- Program time-tag **one timer count early** of desired edge; need ≥2 timer counts of lead time from hold write to edge (Architecture latency).

**Typical HSO consumers:**

| Actuator | Pattern |
|----------|---------|
| Injectors (bank or sequential) | Separate **ON** and **OFF** edges (S=1 then S=0) vs PIP/timebase — not a duration field in the command |
| **SPOUT** (TFI) | Delayed edge relative to PIP for spark advance |
| **SAW** (EDIS) | Pulse-width coded advance word as timed high/low edges (see §4.2) |
| Software clocks | Channel `0xA`–`0xF` style timed IRQs without pin change |
| Some PWM-ish loads | Series of on/off edges if not driven from LSO PWM hardware |

**FACT (eectuning / mpaton RE):** On 8061, strategy code issues discrete injector on and off HSO commands. Injector PW scalars (e.g. “Injector_PW_Offset_Ticks”) adjust the time-tags, not a pulse-width field in silicon.

**FACT (Cloud / Taurus RE quote):** Some strategies **run out of HSO slots** and implement clever software schedulers — emulator CAM depth **must** be 12 for 8061 or fuel/spark paths hang/limp.

**Emulator notes:**

- Must execute HSO events at correct master-timer ticks or fuel/spark phase drifts.
- Model hold+CAM fill, bit 0, overwrite-if-full, uncancellable IRQ, opposite-level cancel for pins.
- Software often chains HSO events every PIP; under-run (no free slot / late schedule) or over-run (full CAM) causes real-world misfires / rich-lean faults.
- **Cycle timing:** state = 3/f_xtal; master I/O timer = 12 states/tick (**2.4 µs @ 15 MHz**). Emulator peripheral timebase must track this.

### 2.3 Low-speed outputs and relays

**FACT / INFERENCE:** LSO and port bits drive:

- Fuel pump relay coil (low-side).
- Electro-drive fan (EDF) and high-speed fan (HEDF).
- Thermactor TAB/TAD solenoids.
- Canister purge (CANP).
- A/C clutch control paths (often with WAC / ACCS inputs).
- Transmission shift solenoids / TCC / EPC on electronically controlled transmissions (E4OD, AODE, etc.) when the same EEC owns the trans.

**FACT (diagnostics literature):** Output State Check / OCC modes ground or energize many of these for KOEO testing.

---

## 3. Analog I/O (A/D converter)

### 3.1 Converter characteristics

**FACT (Cloud eectch98):** A/D is a **13-channel, 10-bit** successive-approximation unit on the 8061.

**FACT (Wikipedia):** Non-sampling 10-bit ADC with more channels than the commercial 8096.

**FACT:** Software starts conversion by writing channel number to A/D command (addr 04); result appears in A/D LO/HI (04/05); EOC interrupt at vector 0x2014.

**FACT (HWREF 5-3.10.1-2, Table 5-4 note 6):** 8061 conversion = **176 machine states** from the channel write (35.2 µs at 15 MHz, 44.0 µs at 12, 29.3 µs at 18); I/O status bit 3 clears 2 states after the write; a second write aborts and restarts. The converter is an 8-bit resistor ladder with capacitive interpolation of the 2 LSBs and **no sample-and-hold**. 8065: 174 states, sample-and-hold, immediate and HSO-timed starts. Detail: [io-timing.md §2.6](./io-timing.md#26-ad-converter).

### 3.2 Ratiometric sensors (VREF)

Sensors powered from VREF and returned to SIG RTN are **ratiometric**: reading scales with VREF. Strategy typically:

1. ADC channel → 10-bit counts.
2. Scale using calibration transfer functions / slopes / intercepts.
3. Apply filtering (first-order digital filters common in GUFB-class strategies).

---

## 4. Ignition systems

EEC-IV ignition is almost always **distributed intelligence**: the module does **not** drive coil primary current directly in stock TFI/EDIS cars; it provides a logic-level timing command.

### 4.1 TFI-IV (Thick Film Ignition)

**FACT (Cloud eecttec10 / eectch98; TFI service writeups):**

1. Hall-effect stator in distributor produces **PIP** (Profile Ignition Pickup).
2. PIP is battery-level ~**50% duty** square wave (exceptions: Signature PIP for SEFI).
3. Frequency scales with RPM: Cloud states **45–55 Hz at 1000 RPM** for 4/6/8-cylinder engines (because PIP rate = cylinder-event rate: N_cyl/2 pulses per revolution × rev/s).
4. Stock base edge relationship: leading edge of PIP ≈ **10° BTDC** (distributor set).
5. TFI conditions Hall signal, charges coil, fires coil.
6. EEC receives PIP, computes desired spark, outputs **SPOUT** (SPark OUT) with same electrical class as PIP.
7. Coil fires on **falling edge of SPOUT** (when SPOUT present). Advance = phase shift of SPOUT falling edge vs PIP reference.
8. If SPOUT is lost, TFI enters **LOS / limp** and fires from PIP rising edge at base timing (~10° BTDC if distributor not moved).
9. TFI can track acceleration rates up to **~250 Hz/s** (Cloud).

**IDM (Ignition Diagnostic Monitor):**

**FACT (TFI tech literature mirrored widely):**

- **Push-start (gray) TFI:** coil negative flyback filtered through external **~22 kΩ** resistor into EEC pin (often pin 4 / IDM). Flyback can be hundreds of volts at coil; filtered IDM is a lower-voltage pulse.
- **CCD (computer-controlled dwell, black) TFI:** IDM generated/processed inside module, sent digitally to EEC; pin functions differ (start pin vs IDM).

**Signature PIP (SEFI):**

**FACT (Cloud):** #1 cylinder vane duty is altered (~**35%** vs ~**50%** for others) so strategy can identify cylinder 1 for sequential injection.

**PIP voltage thresholds (service community):**

**FACT / secondary:** Reports that PIP must exceed ~**6.5 V** to trigger the computer, while TFI may trigger nearer ~**5.75 V** (StangNet etc.). Treat as diagnostic rule of thumb; exact silicon thresholds **UNKNOWN** without TFI datasheet.

**Emulator model for TFI path:**

1. Generate PIP stream from engine RPM model (edges at correct crank angles).
2. Strategy measures PIP period (RPM) and phase via HSI.
3. Strategy schedules SPOUT edges via HSO.
4. Optional: IDM echo after SPOUT/coil fire for diagnostics path.
5. SPOUT disconnect → expect base timing / code 18 class behavior in many strategies.

### 4.2 EDIS (Electronic DIStributorless)

**FACT (Cloud + EDIS reverse-engineering community):**

- Crank **36-1** toothed wheel + variable reluctance (VR) sensor feed the **EDIS module** (not the EEC directly).
- EDIS synthesizes a **PIP** square wave to the EEC: **one pulse per cylinder event, N_cyl/2 per revolution** (EDIS-4 = 2, EDIS-6 = 3, EDIS-8 = 4), ~50% duty, rising at 10° BTDC (same electrical role as TFI PIP for RPM/fuel). *Corrected 2026-11-19: this line said "2 pulses per revolution" for all EDIS, which holds only for EDIS-4; see [edis.md §2](./edis.md).*
- EEC commands spark advance via **SAW** (Spark Angle Word): a **pulse-width-coded** signal, **not** a phase-shifted SPOUT.
- EDIS fires wasted-spark coil packs; has finer crank resolution (tooth every 10°) than the EEC’s PIP (every 90° on V8).

**SAW timing formula (FACT — widely reproduced from Ford/aftermarket EDIS docs):**

```
SAW_pulsewidth_µs = 1536 − (25.6 × desired_advance_degrees)
```

| Quantity | Value |
|----------|-------|
| Range | ~64–1792 µs → ~57.5° BTDC to ~10° ATDC |
| Resolution | 4 µs (~0.156°) |
| Example | 29° advance → 1536 − 742.4 = **793.6 µs** |

**IDM / CTO:** EDIS provides diagnostic / tach-related outputs (IDM to PCM; CTO clean tach out on some pinouts).

**EDIS pinouts (FACT — community pin tables for 4/6/8 cyl modules):** PIP, IDM, SAW, VRS±, VPWR, grounds, coil drives. Exact pin numbers differ by cylinder count — see [tables.md](./tables.md).

**Emulator relevance:**

- For EDIS ROMs, model **SAW as pulse width**, not phase delay.
- Still provide PIP edges into HSI at N_cyl/2 pulses/rev (2, 3 or 4 for EDIS-4, -6, -8).
- The strategies compute **1540** − 25.6×° and clip to 68–1796 µs (A9L 0x2AEA, all 15 SAW groups in the public set); the module's nominal zero is 1536 µs. Full EDIS model: [edis.md](./edis.md).
- Missing tooth handling lives **inside EDIS**, not EEC — EEC never sees raw 36-1.

### 4.3 Strategy use of ignition inputs

**FACT (Cloud):** Spark tables use load (MAP/MAF-derived), RPM, ECT, ACT, TPS, EGO/closed-loop modifiers, knock retard, etc.

**FACT (GUFB change log):** Extensive PIP filter, Signature PIP, PIP↔IDM diagnostic, and LOS paths exist in production strategies.

---

## 5. Fuel injectors

### 5.1 Electrical drive

**FACT / INFERENCE:** EEC-IV modules drive injectors as **low-side switches** to ground; injectors are powered from VPWR/fuel-pump-fed +12 V. Early bank-fire systems often use **two banks** (INJ1 / INJ2 harness pins — Cloud pinouts). SEFI uses individual drivers (or driver IC channels) for each injector.

**UNKNOWN (exact):** Peak-and-hold vs saturated driver IC part numbers vary by module generation; not fully catalogued in open Cloud notes. Do not assume a single current waveform for all EEC-IV.

### 5.2 Timing model

**FACT (Cloud fuel control section):**

- Strategy does **not** merely “lookup injector on-time” as a sole table; it computes pulse width from desired lambda, air mass (MAF or speed-density VE×MAP×RPM), and injector size/slope.
- **4-point interpolation** on tables is standard (Cloud).
- Open loop vs closed loop: HEGO feedback trims fuel only in closed loop; WOT and many cold conditions are open loop.

**FACT (strategy community):** Final pulse is scheduled as HSO events referenced to PIP / crank position (bank simultaneous or sequential per cylinder).

**Scalars of interest (Cloud list / GUFB):** injector size, injector slope, minimum pulse width, battery-voltage offset (dead time), cranking PW vs ECT, acceleration enrichment.

### 5.3 Fuel pump and FPM

**FACT (Cloud pinouts):**

- **FP** output: low-side drive of fuel pump relay coil.
- **FPM** (Fuel Pump Monitor): sense of pump power circuit for diagnostics.
- KOEO: pump typically runs briefly then stops; continuous run when engine running / RPM known.
- DLC fuel-pump ground slot (service): grounding forces pump on for pressure tests (MechRick / FordSix).

**Emulator:** If FP never asserted, SEFI strategies may set fuel-related codes; some strategies require FPM feedback.

---

## 6. Air metering

### 6.1 MAP / BAP (speed-density)

**FACT (multiple service sources, FordSix MechRick writeup):**

- Classic Ford EEC-IV **MAP is frequency-output**, not 0–5 V analog (unlike many GM units).
- Sensor powered from VREF (~5 V), SIG RTN ground, signal is **~5 V square wave**, frequency ∝ absolute pressure.
- Typical band often cited: roughly **~100 Hz idle manifold vacuum** to **~150–160 Hz** near atmospheric / WOT (exact transfer is sensor-specific).
- Sea-level atmospheric (engine off) often near **~150–160 Hz** range; vacuum reduces frequency.
- A DC voltmeter on the signal pin often reads **~2.5 V** (50% duty average) regardless of pressure — **do not use voltage as the load metric**.
- Frequency is measured on **HSI** (or equivalent capture), not A/D.

**BAP (Barometric Absolute Pressure):**

**FACT (Cloud):** Some systems sample MAP as baro at key-on before cranking and/or update at WOT; some have a separate BAP sensor. Cloud notes BAP characteristics changed around 1993.

**INFERENCE:** Speed-density LOAD = f(MAP, RPM, ACT, …) feeds spark and fuel tables.

### 6.2 MAF / AFM (mass air)

**FACT (Cloud MAF sections):**

- Hot-wire / hot-film MAF used on later Mustang and many cars (A9L family etc.).
- Analog voltage output common on Ford EEC-IV MAFs: roughly **0.25–0.5 V no flow** to **~4.75–5.0 V full flow** (bench test guidance).
- Cloud publishes Mustang MAF transfer (kg/h vs volts) and lab AFM calibration tables (see [tables.md](./tables.md)).
- Wiring classically 4 wires: VPWR, PWR GND, signal, signal return (exact pin colors vehicle-specific).

**FACT (GUFB):** MAF repeater/filter modules, MAF failure modes (forced stall, DESMAF substitutes), VIP MAF tests.

**Emulator:** Provide either:

- Analog voltage → A/D channel with transfer matching calibration FN (MAF transfer function), or  
- Frequency if the specific MAF is frequency type (**UNKNOWN** which EEC-IV apps used digital-frequency MAF vs analog — many US 5.0 MAFs are analog voltage).

### 6.3 TPS (Throttle Position Sensor)

**FACT:**

- 3-wire potentiometer: VREF, SIG RTN, TP signal → A/D.
- Closed throttle typically ~**0.5–1.2 V** acceptable band; WOT near **~4.0–4.5 V** (varies).
- **FACT (eectuning / service consensus):** EEC-IV strategies **self-learn closed-throttle voltage** at key-on; forcing a magical 0.99 V is a myth for stock logic. Important is smoothness and that closed is below strategy thresholds and WOT exceeds WOT TPS scalar.

**Strategy uses:** idle mode entry, WOT open-loop, tip-in accel enrichment, dashpot, transmission TV/shift (with TP tables), A/C cutout, etc.

### 6.4 ECT and ACT/IAT

**FACT:**

- NTC thermistors to SIG RTN; pulled up inside EEC (often toward VREF).
- High resistance when cold → high voltage; low resistance when hot → low voltage.
- ACT and ECT often share similar transfer curves (same thermistor family).

**FACT (Cloud ACT transfer table):**

| °F | 50 | 68 | 86 | 104 | 122 | 140 | 158 | 176 | 194 | 212 | 230 | 248 |
|----|----|----|----|-----|-----|-----|-----|-----|-----|-----|-----|-----|
| V  | 3.52 | 3.06 | 2.62 | 2.16 | 1.72 | 1.35 | 1.04 | 0.80 | 0.61 | 0.47 | 0.36 | 0.28 |

**Strategy uses:**

- ECT: open/closed loop enable, fan control, idle RPM targets, cranking fuel, spark modifiers, DFSO (decel fuel shutoff) enables.
- ACT: air density correction, spark and fuel modifiers, IAT-based enrichment.

**INFERENCE (input network):** Cloud/W8JI show EEC has an internal resistor network; voltage at pin is divider between pull-up and thermistor. Emulator should present voltages consistent with the calibration’s expected transfer, not raw resistance alone.

### 6.5 Oxygen sensors (EGO / HEGO)

**FACT (Cloud sensors section):**

- Switching zirconia sensor: rich → high (~0.8–0.9 V), lean → low (~0.1 V), stoich switch near ~0.45 V class.
- **HEGO** includes heater for faster closed-loop.
- Response time **300–1500 ms** for Δλ≈0.1; can take seconds to recover from deep rich/lean saturation.
- EEC applies **low-pass filtering** (~−3 dB at 1–20 Hz, application dependent) to reject “HEGO buzz” at stoich.
- Closed loop: target A/F historically **14.64:1** class (Cloud), trims injector PW; open loop ignores HEGO for fuel base.

**Hardware path:** Typically A/D channel with possible analog filter network; heated sensors have separate heater power (often VPWR-side, not HSO).

**Emulator:** Simple toggle model is enough for closed-loop entry; high-fidelity needs transport delay + sensor lag or strategy will over-correct.

### 6.6 EGR sensing (EVP / PFE)

**FACT:**

- **EVP** (EGR Valve Position): potentiometer on valve, VREF-referenced, A/D.
- **PFE** (Pressure Feedback EGR): differential pressure sensor, analog.
- Controlled by **EVR** (EGR Vacuum Regulator) solenoid: duty-cycle / PWM from EEC (LSO or HSO depending on design).

**Strategy:** Commands EGR percent vs load/RPM tables; diagnostics compare commanded vs EVP/PFE (codes 31–34 family common).

### 6.7 Knock sensor

**FACT (Cloud):** Piezo knock sensors with application-specific resonance; Cloud lists part numbers and resistances (~5.4–9.5 kΩ class) for various engines. Signal is conditioned (band-pass / integration) before A/D or digital detection path.

**INFERENCE:** Strategy retards spark on knock detect; borderline detonation tables in calibration.

### 6.8 VSS (Vehicle Speed Sensor)

**FACT (Cloud):**

- Differential pair **VSS+ / VSS−** into EEC (often from transmission or rear axle tone wheel / PM generator).
- Used even on many manual transmissions for: dashpot, fan inhibit above road speed, idle-in-drive behaviors, cruise (when integrated), some spark/fuel vs speed strategies.

**INFERENCE:** Period measured via HSI; counts → MPH via tire/axle calibration scalars.

---

## 7. Idle speed control (ISC / IAC)

**FACT (GUFB change log + Cloud functions lists):**

- EEC-IV idle control is a major software subsystem (DESMAF / desired airflow, N/D idle RPM, dashpot, throttle follower, A/C bump, power steering, etc.).
- Actuator types across the era:
  - **Bypass air solenoid / duty-cycle ISC** (PWM % open).
  - **Stepper IAC** (later applications; step counts).
  - Early vacuum dashpots / throttle kicker hybrids on some apps.

**FACT (GUFB entries):** “100% ISC duty cycle in crank”, ISC failure mode strategy, VIP ISC duty cycle tests.

**INFERENCE:** PWM ISC is typically a low-side drive with duty cycle written periodically (not necessarily HSO CAM for every edge — may be LSO toggled on timer interrupt). Exact hardware path is module-specific.

**Emulator:** If ISC is stuck closed in the plant model, RPM will not track desired idle and strategy may set ISC failure flags / elevated idle fuel.

---

## 8. Transmission interfaces

EEC-IV spans mechanical, AOD (hydraulic), and electronic automatic transmissions.

| Interface | Type | Notes |
|-----------|------|-------|
| **NDS / NGS / MLP** | Switch / analog | Park/neutral for start and idle strategy |
| **BOO** | Switch | Brake On/Off — TCC unlock, idle |
| **TSS / OSS** | Frequency | Turbine / output shaft speed on electronic units |
| **TOT** | Thermistor | Transmission oil temp |
| **SS 3/4, 1/2, etc.** | Solenoid outputs | Gear selection (E4OD/AODE/4R70W class) |
| **TCC / LUS** | Solenoid | Converter clutch |
| **EPC** | PWM solenoid | Line pressure control on some units |
| **TV cable** | Mechanical | AOD — EEC may still use TP tables for “electronic TV” equivalents on later units |

**FACT (Cloud function list):** Transmission TV pressure vs TP, TCC lock vs TP, upshift/downshift speed vs TP — calibration-driven.

**Emulator scope:** For pure engine ROM bring-up, stub NDS=neutral and VSS may suffice; electronic-trans ROMs will fault without plausible TSS/solenoid feedback.

---

## 9. How strategy samples and controls (patterns)

These patterns recur across Cloud notes, GUFB, and community RE:

### 9.1 Foreground (PIP / HSI driven)

1. HSI interrupt on PIP edge.
2. Update RPM (period filter / PIP filter — GUFB has explicit PIP noise filter work).
3. Schedule next injector HSO event(s) and SPOUT/SAW.
4. Advance fuel/spark state machines (bank or sequential index).
5. Signature PIP decode for SEFI cylinder ID.

### 9.2 Background / clocked

1. Round-robin A/D conversions (TPS, ECT, ACT, HEGO, EVP, VBATT…).
2. Digital filtering and transfer-function evaluation.
3. Closed-loop fuel trim update (when enable conditions met).
4. ISC duty / stepper update.
5. EGR EVR duty update.
6. Fan, purge, thermactor state machines.
7. Diagnostic continuous monitors (write KAM codes).
8. Watchdog kick (write watchdog register).

### 9.3 Key-on / self-test special paths

**FACT (Cloud + FordSix):**

- **KOEO:** module self-test, actuator exercise, hard + continuous codes via STO/MIL.
- **KOER:** running test, engine ID flashes, operator actions (throttle stab, BOO, PSP, OD cancel).
- **Output State Check:** latched actuator toggle via throttle or STI protocol.
- **STI** grounded to SIG RTN enters self-test; **STO** is output pulse train.

See [`../06-diagnostics/`](../06-diagnostics/) for protocol detail.

### 9.4 LOS (Limited Operation Strategy)

**FACT (Cloud):** On critical sensor loss (e.g., PIP path / major A/D failures), strategy substitutes defaults (limp spark, open-loop fuel). TFI hardware also has independent LOS spark if SPOUT lost.

---

## 10. Emulator peripheral requirements (summary)

Minimum viable model to boot many ROMs without immediate fault loops:

| Peripheral | Minimum model | Better model |
|------------|---------------|--------------|
| Master timer | Free-run 16-bit @ 12 states/tick (2.4 µs at 15 MHz) | Crystal per image (12/15/18 MHz), overflow IRQ ([io-timing.md §1.3](./io-timing.md#13-which-crystal-each-image-expects)) |
| HSI | Accept writes to mask; return synthetic PIP/VSS captures | Full 8-ch FIFO + overflow |
| HSO | Accept CAM commands; fire IRQs on match | 10 outputs, CAM depth 12, level tracking |
| A/D | Instant convert + EOC; fixed voltages | Timed SAR; noise; VREF scale |
| Ports/LSO | R/W bits | Relay side effects (FP state) |
| Watchdog | Accept kick; optional reset | Real timeout reset |
| KAM | Battery-backed RAM image | KAPWR loss semantics |
| Ignition | PIP generator + SPOUT/SAW sink | IDM, Signature PIP, LOS |
| Sensors | Static A/D voltages + PIP RPM | Dynamic plant (throttle, load, O2 lag) |

**Undefined / vehicle-specific — do not hardcode globally:**

- Exact HSO channel ↔ injector pin map.
- Exact A/D channel ↔ sensor map.
- Driver IC peak current waveforms.
- 8065 DUCE/DARC companion PWM/timer chips on late modules (Cloud quotes speculation these may be EEC-V era).

**Side effects that break naive emulators:**

1. Waiting forever for A/D EOC or HSI FIFO data.
2. HSO CAM overflow (no free slot).
3. Watchdog not serviced.
4. Missing PIP → LOS / no fuel schedule.
5. KAPWR/KAM zeroed every boot → adaptive learning never settles (usually OK for smoke test).
6. STI left asserted → permanent self-test mode.

---

## 11. Cross-links and further reading

- Processor HSI/HSO silicon: [`../02-processors/8061/`](../02-processors/8061/)
- Register addresses: [`../04-memory-map/`](../04-memory-map/)
- KOEO/KOER/STI: [`../06-diagnostics/`](../06-diagnostics/)
- Strategy fuel/spark tables: [`../09-calibrations/`](../09-calibrations/)
- Saved primary PDFs: [`../10-sources/pdfs/ford_eectec10.pdf`](../10-sources/pdfs/ford_eectec10.pdf), [`../10-sources/pdfs/ford_eectch98.pdf`](../10-sources/pdfs/ford_eectch98.pdf), GUFB strategy text

---

## 12. Conflicting claims (brief)

| Topic | Claim A | Claim B | Assessment |
|-------|---------|---------|------------|
| MAP signal | Frequency (Ford classic) | Voltage 0–5 V (generic MAP lore) | **A is correct for classic EEC-IV Ford MAP**; voltage MAP exists on other makers and some later Ford apps — verify per vehicle |
| TPS set to 0.99 V | Required | Myth; self-learns closed | **B more credible** for stock EEC-IV (eectuning consensus + self-test min/max band) |
| PIP @ 1000 RPM | 45–55 Hz (Cloud) | Depends on cylinder count formula | Both consistent: f = RPM/60 × (N_cyl/2) → V8 = 66.7 Hz at 1000? **Conflict:** Cloud’s 45–55 Hz band may be approximate or for specific engines — **verify with crank geometry**. Formula for 8-cyl 4-stroke distributor PIP: 4 pulses/rev → 66.7 Hz at 1000 RPM. Cloud’s 45–55 Hz may be 6-cyl or filtered. Flag as **needs verification**. |
| 8061 A/D channels | 13 (Cloud) | “more than 8096” (Wikipedia) | Compatible; **13 is FACT** (HWREF 5-3.10, Fig 5-19: A0-A12, codes 13-15 read AVss) |

See [open-questions.md](./open-questions.md) for full list.
