# EEC-IV Diagnostics and Self-Test — Technical Notes

**Topic ID:** `diagnostics`  
**Last updated:** 2026-11-20 (§14: DCL/CART results from the ROM scan in [dcl-research/](./dcl-research/))  
**Labeling:** **FACT** = multi-source or OEM-attributed; **INFERENCE** = reasoned from facts; **UNKNOWN** = not verified in sources reviewed.

Cross-links: [../01-eec-iv-system/](../01-eec-iv-system/), [../05-hardware-io/](../05-hardware-io/), [../04-memory-map/](../04-memory-map/), [../08-emulator-notes/](../08-emulator-notes/), [tables.md](./tables.md), [sources.md](./sources.md).

---

## 1. Scope and terminology

### 1.1 What “EEC-IV diagnostics” means

**FACT.** Ford EEC-IV (approx. 1983–mid-1990s US market; OBD-I era) implements an onboard **self-test** system distinct from later OBD-II ISO 9141/J1850/CAN. Service information is conveyed primarily as **Diagnostic Trouble Codes (DTCs)** on the **Self-Test Output (STO)** circuit — shared with the dash **Malfunction Indicator Lamp (MIL)** (“CHECK ENGINE” / “SERVICE ENGINE SOON”) on most applications. Codes are **two-digit** on earlier strategies and **three-digit** on later ones; many calibrations can emit either format depending on era and market.  
Sources: Ford service excerpts via FTE; Ranger Station OBD-I guides; GEARS Sep 2000.

**FACT.** Self-Test is **not** a complete diagnosis by itself. Ford places it inside a larger **Quick Test** (visual prep → hookup → KOEO → often computed timing check → KOER → Continuous interpretation → pinpoint tests).  
Source: Ford Service CD excerpt (FTE steve83); TOMCO “EEC-IV Quick Test” outline.

### 1.2 Core terms

| Term | Meaning |
|------|---------|
| **PCM / ECA / EEC** | Powertrain Control Module / Electronic Control Assembly / engine computer (naming varies by era) |
| **Strategy** | Main control program (fuel, spark, diagnostics logic) in ROM/EPROM |
| **Calibration** | Scalars/tables/pointers that specialize strategy for an engine/vehicle (catch code e.g. A9L) |
| **KOEO** | Key On, Engine Off On-Demand self-test |
| **KOER** | Key On, Engine Running On-Demand self-test |
| **Continuous Self-Test / Continuous Monitor** | Background monitoring during normal operation; stores **Continuous Memory** DTCs in **KAM** |
| **STI** | Self-Test Input — pin/line the tech grounds (to SIG RTN) to *request* self-test |
| **STO** | Self-Test Output — pulsed line that carries DTCs (often = MIL driver) |
| **SIG RTN** | Sensor signal return / analog ground reference used as STI return path |
| **DLC / VIP / Self-Test connector** | Under-hood multi-pin test connector + separate STI pigtail (not OBD-II 16-pin) |
| **STAR / Super STAR II** | Ford Rotunda Self-Test Automatic Readout tools |
| **KAM** | Keep Alive Memory — battery-backed RAM for Continuous codes + adaptive data |
| **KAPWR** | Keep-Alive Power — always-hot feed (typically harness pin 1) to KAM |
| **VPWR** | Switched vehicle power to PCM (typically pins 37 & 57) |
| **FMEM** | Failure Mode Effects Management — software substitute strategy for failed inputs |
| **HLOS** | Hardware Limited Operation Strategy (service literature name for severe software/hardware limp) |
| **LOS** | Limited Output Strategy — hardware limp path if CPU/watchdog fails (Cloud notes) |
| **VSN** | Voltage Sense Network — internal monitoring of actuator circuit voltage during KOEO output test |
| **DTM** | Diagnostic Test Mode (wiggle, output state, cylinder balance, etc.) |
| **Quick Test** | Full Ford functional diagnostic sequence of which Self-Test is a part |
| **Pinpoint Test** | Component/circuit tests after a DTC or failed Quick Test |

---

## 2. Architecture of the self-test system

### 2.1 Two categories of testing

**FACT.** EEC-IV self-test divides into:

1. **Continuous Monitor** — while the vehicle operates normally, the PCM monitors inputs (opens, shorts, out-of-range) and related system behavior; qualifying faults are stored in **KAM Continuous Memory**.
2. **On-Demand** testing — technician-initiated **KOEO** and **KOER** sequences that actively exercise memory, sensors, and actuators and report **hard faults present at test time**.

Source: GEARS magazine (Lavallee / TEST tech, citing Hickok Automotive Training); Ford service Continuous Self-Test description.

### 2.2 Continuous Monitor behavior

**FACT.**

- Continuous Memory DTCs are displayed **only during KOEO**, **after the separator pulse**, not as a separate “memory-only” menu on basic tools.
- Faults that have **not recurred** for a calibratable number of **engine warm-up cycles** are erased: commonly **80** cycles, **40** on some applications (service text states both).
- Continuous monitoring emphasizes electrical integrity of inputs (opens/shorts) and selected rationality checks; intermittent issues often appear **only** as Continuous codes if the fault is not present during On-Demand.

Sources: Ford service excerpt (FTE); Ranger Station; GEARS.

**INFERENCE.** Warm-up cycle counting is strategy- and calibration-specific; emulators cannot invent “40 vs 80” without matching the ROM’s adaptive/diagnostic scalars.

### 2.3 On-Demand KOEO — static electrical and memory test

**FACT (procedure order from service theory articles).** During KOEO the PCM roughly:

1. Performs a **limited memory integrity** test (ROM/KAM-related — see codes 15 / 511 / 512 / 513).
2. Checks **input circuits** against KOEO expected ranges (not only open/short — e.g. TPS not at closed-throttle voltage can fail KOEO even if not open).
3. Exercises **output actuators** by briefly energizing drivers and monitoring voltage change via the **Voltage Sense Network (VSN)** — the audible click/clack of relays, solenoids, fuel pump, fans during self-test init.
4. Outputs **hard (On-Demand) DTCs**, then **separator**, then **Continuous Memory DTCs**.

Sources: GEARS; Ford service code output order; technician procedures.

**FACT.** Analog sensors in KOEO typically map to three failure classes:

1. Input **too high** (near VREF).
2. Input **too low** (near 0 V).
3. Sensor **out of range** for KOEO strategy (neither fully open nor short, but not in the KOEO window).

Source: GEARS.

### 2.4 On-Demand KOER — dynamic control test

**FACT.** KOER is a **running** functional test of closed-loop fuel control, air injection (thermactor), EGR, idle speed control, and (on many apps) a **dynamic response / “goose”** check of TP, MAP/MAF, RPM, and knock.

Typical KOER internal sequence (GEARS synthesis, order may vary by strategy):

1. **Sensor range** check under operating conditions.  
2. **Fuel test** — force lean then rich injector pulse and watch HO2S response.  
3. **Thermactor / secondary air** — divert air upstream/downstream and watch HO2S.  
4. **EGR test** — command EVR/EGR and watch EVP/PFE and/or RPM response.  
5. **ISC / IAC test** — command idle actuator and verify RPM control (low and high RPM checks → codes 411/412 class).  
6. **Goose / Dynamic Response** — store baseline RPM/MAP/TP; pulse STO; operator performs brief WOT; verify sufficient change and knock path.

Sources: GEARS; Ford Engine Running Self-Test special notes.

**FACT.** Engine must be **fully warm**; service commonly requires ~**2000 rpm for 2 minutes** (or hot pressurized upper radiator hose) so HO2S is active before KOER.  
Sources: Ford service; Ranger Station; GEARS.

### 2.5 Where self-test lives in the ROM

**FACT (Cloud *eectch98*).** Early product description: On-Demand during key-on/engine-off and engine running; Continuous always; **KAM** (stated as **128 bytes** of R/W memory on a special keep-alive chip in early designs) powered by low-current battery connection remembers continuous faults after key-off. Beginning latter 1983 for continuous fault storage across key cycles.

**FACT (community RE note in Cloud).** Disassembly work has “looked briefly at the self-test”; timer scheduler and HSO resource pressure are noted as complex — self-test reuses the same HSI/HSO/ADC infrastructure as normal strategy.

**UNKNOWN.** Exact subroutine entry points, state-machine labels, and DTC bitmaps are strategy-family specific (e.g. GUFB vs later) and were **not** extracted from a named BIN in this research pass. See [open-questions.md](./open-questions.md).

**FACT (since traced from the ROMs).** A9L's KOEO entry, step index, STO encoder and STO timing: [../05-hardware-io/hsi-sti-sto.md](../05-hardware-io/hsi-sti-sto.md) §4. X1L's and ZA0's KOEO/KOER step tables, test flags and code lists: [`emulator/docs/plans/dcl.md`](../../emulator/docs/plans/dcl.md) §4 and [dcl-research/resolved/](./dcl-research/resolved/README.md). Other strategies: not traced yet.

---

## 3. Hardware interface: STI, STO, DLC

### 3.1 Vehicle connectors

**FACT.** Classic EEC-IV under-hood layout:

- A **multi-pin Self-Test / DLC / VIP** connector (often trapezoidal 6-pin style on many light trucks/cars of the era).
- A **separate single-pin STI** pigtail (or STI cavity) nearby.

To **activate** Self-Test without a STAR tool: **jumper STI to SIG RTN**.

Sources: Ford service (FTE); Standard Motor Tech Tips diagram; Ranger Station; TurboBird.

### 3.2 PCM harness pins (typical 60-pin EEC-IV)

**FACT** (Cloud pin table for A9L and several F-series applications; consistent across listed columns for these functions):

| PCM pin | Signal | Diagnostic role |
|---------|--------|-----------------|
| **1** | **KAPWR** | Keep-alive power for KAM; loss → Continuous code (e.g. 15/512 class) after reconnect |
| **17** | **STO / MIL** | Self-test output and check-engine lamp driver |
| **37, 57** | **VPWR** | Switched power; loss related to code 19 / VPWR DTCs on some lists |
| **40, 60** | **PWR GND** | Power grounds |
| **46** | **SIG RTN** | Sensor return; **STI jumper return** at DLC |
| **48** | **STI** | Self-test input from under-hood STI connector |

Sources: `../10-sources/ford_eectch98.pdf` Table 16; forum continuity checks (F150forum) matching pin 17→STO, 46→SIG RTN, 48→STI.

**INFERENCE.** STO is an active driver that pulls the MIL circuit; analog VOM method measures voltage swings on STO relative to battery positive (needle sweeps as STO grounds the circuit). Exact electrical polarity of “high/low for flash” can depend on whether you watch MIL lamp vs STO pin with meter — procedures specify meter + to battery, − to STO.

### 3.3 Reading codes without a scan tool

**FACT.** Three common methods:

1. **MIL flash** — jumper STI–SIG RTN; count CHECK ENGINE flashes.  
2. **Analog VOM** — 0–15 V DC; + to battery +, − to STO; same activation; count needle sweeps.  
3. **LED / test light** — similar to VOM, often from battery + to STO.

Sources: Ford service; Ranger Station; TurboBird; Standard Motor.

### 3.4 STAR / Super STAR II / Super STAR

**FACT.**

- **STAR** (Self-Test Automatic Readout) — original Rotunda tool; latched button activates STI; displays codes.
- **Super STAR II** (e.g. Rotunda 007-0041A class) — LCD, EEC-IV/MECS switch, can interpret **fast codes**; required for reliable **3-digit** display where original STAR was 2-digit oriented.
- Aftermarket OBD-I readers (Innova/Equus, etc.) implement similar STI drive and STO decode.

Sources: Chilton/self-diag excerpts; Innova/forum notes; Ford Super STAR references.

### 3.5 Code pulse format (slow codes)

**FACT (service timing consensus).**

- A **digit** is a group of **½-second** pulses (flashes / needle sweeps), one pulse per count.
- **~2 second** pause between digits of the same code.
- **~4 second** pause between successive codes (TOMCO cites 4 s between service codes; some technician writeups say “slightly longer” than inter-digit pause).
- Codes typically **repeat** (output twice) so the tech can confirm.
- **Separator** between KOEO hard faults and Continuous Memory: **6–9 seconds** idle, then a **single ~½-second pulse**, then **6–9 seconds**, then Continuous Memory codes.
- **Fast DTCs** precede slow DTCs at roughly **100×** rate (assembly-line / Super STAR II); **do not exit self-test during fast or early slow output** or Continuous Memory may be erased unintentionally.

Sources: Ford service (FTE); TOMCO tip; Ranger Station; TurboBird.

**FACT.** Pass code: **11** (2-digit) or **111** (3-digit).

**FACT.** Separator is sometimes described as code **10** on STAR tools (single pulse interpreted as “10”); it is **not** a fault code.

### 3.6 Engine ID codes (KOER)

**FACT.** At start of Engine Running Self-Test, PCM emits a **one-digit ID** as pulse count:

- Gasoline: **ID = number of cylinders / 2** (e.g. 4-cyl → 2 pulses; 8-cyl → 4 pulses).
- **7.3L diesel** applications in service text: ID = **5**.

Used to confirm correct PCM and that KOER was entered.

Source: Ford service excerpt (FTE).

### 3.7 STO dual use (knock threshold)

**FACT (Cloud community note).** On some knock-equipped systems, the **SES/STO line may also be pulsed to set knock sensor threshold** during normal operation — a “rogue use” of STO beyond diagnostics.

**INFERENCE for emulator.** STO is not necessarily quiet outside self-test; modeling STO only as MIL may miss knock-path side effects on specific calibrations.

---

## 4. Quick Test diagnostic flow (service procedure)

### 4.1 Visual check and vehicle preparation

**FACT (Ford Quick Test prep).** Before Self-Test:

1. Air cleaner and inlet ducting.  
2. Vacuum hoses — damage, leaks, routing.  
3. EEC harness — connectors, corrosion, routing.  
4. PCM, sensors, actuators — physical damage.  
5. Coolant level/mixture; transmission fluid.  
6. Repair obvious issues first.  
7. Safety: park/neutral, parking brake, wheels blocked.  
8. All electrical loads **off** (A/C, blower, radio, lights).  
9. Engine **at operating temperature** before KOEO/KOER sequences as specified.

Source: Ford service (FTE); TOMCO Quick Test steps.

**FACT.** Visual/basic checks are credited with solving a large fraction of complaints in tech literature (TOMCO: “over 50%” claim — treat as industry heuristic, not measured dataset).

### 4.2 Key On Engine Off Self-Test — procedure

**FACT (canonical steps):**

1. Warm engine; shut off; wait **~10 seconds**.  
2. Activate Self-Test (STI→SIG RTN, or STAR latch, or scan tool).  
3. Key **ON**, engine **not** started.  
4. Optional: ignore **fast codes** burst if watching MIL/VOM.  
5. Record **hard fault** DTCs.  
6. Observe **separator**.  
7. Record **Continuous Memory** DTCs.  
8. Do **not** depress throttle during KOEO on gasoline apps (exceptions below).

**Special notes (FACT from Ford service):**

- **4.9L** engines: **clutch depressed** during KOEO (manual).  
- **7.3L diesel**: **throttle held WOT** entire KOEO.  
- Deviation from procedure can cause **false DTCs**.

Sources: Ford service (FTE); Ranger Station.

### 4.3 Engine Running Self-Test — procedure

**FACT:**

1. Deactivate Self-Test; start engine; run **~2000 rpm for 2 minutes** to warm HO2S if needed.  
2. Key off **10 seconds**.  
3. Activate Self-Test; start engine.  
4. After **ID code**:  
   - **BOO**: depress and release brake (if equipped).  
   - **PSP**: turn steering wheel ≥½ turn and release within 1–2 s of ID (if equipped).  
   - **TCS / OD cancel**: cycle Transmission Control Switch (E4OD etc.) after ID if required.  
5. On **Dynamic Response** prompt (single pulse / STAR “10”): brief **WOT “goose.”**  
6. Record KOER DTCs.  
7. Do **not** goose unless prompted.

Sources: Ford service (FTE); Ranger Station; TurboBird.

### 4.4 Computed timing check

**FACT (Quick Test outline).** Many Ford procedures insert a **computed timing** check (SPOUT connected/disconnected base timing vs computer-controlled advance) between KOEO and KOER or as part of running tests. Exact step placement is PCED-section specific.

**UNKNOWN.** Full PCED timing-check flowchart not captured in this pass.

### 4.5 Diagnostic order of attack

**FACT / service practice.**

1. Fix **KOEO hard faults** first (electrical “now”).  
2. Obtain **pass (11/111)** in KOEO **and** KOER before treating Continuous Memory as primary (some manuals state Continuous service after both On-Demand pass).  
3. Continuous codes without hard faults → intermittents, road-test, **wiggle test**.  
4. Code **98 / 998** style “hard fault present / FMEM” or “did not pass KOEO” means **do not trust KOER** until KOEO passes.  
5. After repairs, **rerun Quick Test**.

Sources: Ford notes; Innova/manual paraphrases; GEARS FMEM notes; code lists.

---

## 5. Continuous Memory, KAM, adaptive learning

### 5.1 What lives in KAM

**FACT.**

- **Continuous Memory DTCs**.  
- **Adaptive fuel** (“shift” / trim) so closed-loop bias corrections survive key-off.  
- Other learned values (idle, etc., calibration-dependent).

Sources: Ford Adaptive Fuel Self-Test note (FTE); Cloud KAM description; technician KAM clear warnings.

**FACT (Cloud).** Early KAM described as **128 bytes** on a dedicated keep-alive memory device; later modules may integrate differently but **KAPWR pin 1** concept remains.

### 5.2 Adaptive fuel

**FACT (Ford service excerpt).** Adaptive fuel accounts for normal fuel-system component variability. When steady-state closed-loop operation is biased rich or lean, Adaptive Fuel shifts delivery calculations toward unbiased operation. The shift is stored in **KAM** (battery-backed).

**FACT.** Related Continuous / rationality codes include adaptive-limit and in-range comparison codes (examples from 3-digit lists): **171**, **179**, **181**, MAF/TP/injector in-range set **121, 124, 125, 184–187**, etc. Exact definitions vary by list and year.

**INFERENCE.** Clearing KAM after major fuel-system repair is intentional so new components are not fighting old trims; drive cycle relearn (service often cites **~10 miles**, application-dependent) restores driveability.

### 5.3 Clearing Continuous Memory only (preserve KAM adapts carefully)

**FACT (Ford “How to Clear the Continuous Memory”).**

1. Run **KOEO** Self-Test.  
2. **While DTCs are being displayed**, **deactivate** Self-Test:  
   - STAR: unlatch button.  
   - Jumper: remove STI–SIG RTN.  
   - Scan tool: STOP.  
3. Continuous Memory erased.

**WARNING (FACT).** Do **not** use battery disconnect as the routine Continuous-clear method if you only want codes cleared — disconnect clears **entire KAM** (adapts + codes) and typically stores a **KAM power interrupt** Continuous code (2-digit **15** memory / 3-digit **512** class).

Sources: Ford service (FTE); Ranger Station.

### 5.4 Clearing Keep Alive Memory (full KAM)

**FACT.**

- Disconnect **negative battery** for a **minimum of five minutes** (service text).  
- After KAM clear, expect temporary driveability issues until relearn.  
- Service: drive **10 miles or more** (distance application-dependent).

Source: Ford service (FTE).

**INFERENCE for emulator.** KAPWR must be modeled as independent of key/VPWR; zeroing KAM image on “battery disconnect” should set the same interrupt flag path the ROM uses for code 15/512.

### 5.5 Continuous vs On-Demand: diagnostic meaning

| Observation | Interpretation |
|-------------|----------------|
| KOEO hard fault only | Fault present **now** with key on, engine off (wiring/sensor static) |
| Continuous only | Fault occurred in past / intermittent; may not be present in bay |
| KOER only | Dynamic/control issue under running conditions |
| Pass KOEO/KOER + Continuous | Historical intermittents or cycle-not-yet-expired codes |
| Code 98/998 | FMEM active or KOEO not passed — hierarchy issue |

---

## 6. Extended Diagnostic Test Modes (DTMs)

### 6.1 Continuous Monitor DTM — Wiggle Test

**FACT.**

**KOEO Wiggle:**

1. Hook STAR/VOM/scan tool.  
2. Key ON.  
3. Activate → deactivate → **reactivate** Self-Test → Continuous Monitor DTM.  
4. Wiggle harnesses/sensors; fault → Continuous DTC stored; indicated by tone/LED/MIL/needle.

**KOER Wiggle:** Similar, but engine running; activate, deactivate, reactivate **without** shutting engine off; useful on road test.

Sources: Ford service (FTE); GEARS.

### 6.2 Output State DTM

**FACT.** After KOEO (and Continuous) code output completes, with Self-Test still active:

1. Brief **WOT** → many EEC outputs **energize**.  
2. Another brief **WOT** → outputs **de-energize**.  
3. Toggle as needed for actuator electrical checks.

**Note:** Fuel pump relay / injectors / some fan paths may be excluded or special-cased (tech tips say most outputs except fuel pump relay, cooling fan, injectors in some descriptions — **conflict**: Ford Output State text says “most system output actuators”; Standard Motor says activates all controlled outputs **except** fuel pump relay, cooling fan, injectors. Prefer vehicle-specific PCED).

**LFC/HFC special (FACT, Ford):** hold throttle after code end — MIL flash once (~10 s) for LFC, twice (~15 s) for HFC on equipped vehicles.

Sources: Ford service (FTE); Standard Motor Tech Tips.

### 6.3 Cylinder Balance DTM (SFI only)

**FACT (Ford service detailed algorithm).**

- Enter by **depress and release throttle within two minutes** after Engine Running Self-Test DTC output.  
- IAC duty cycle **fixed**; engine stabilizes; baseline RPM stored.  
- Injectors cut **one at a time** (order from high cylinder count down to 1 on multi-cylinder description); RPM drop measured per cylinder.  
- Maximum RPM drop × calibratable percentage = minimum drop required to **pass**.  
- Pass → code **90** (service text; some secondary sources say **99** for pass — **CONFLICT**, see below).  
- Fail cylinder → code = **cylinder number** (e.g. 30 = cylinder 3).  
- Repeat within 2 minutes for **second** and **third** stringency levels (lower percentages: Ford examples **65%**, **43%**, **20%** of max drop).  
  - Fail level 1 only → “weak”.  
  - Fail level 1–2 pass 3 → “very weak”.  
  - Fail all three → “non-contributing.”  
- Further repeats stay at third-level threshold.

Sources: Ford service (FTE) — primary for percentages and code 90.

**CONFLICT.** Standard Motor / some popular articles cite pass code **99** and a simpler “rev +600 rpm then cut injectors” description.  
**Credibility:** Ford service algorithm with multi-level percentages is more authoritative for SFI PCM behavior; **99** may be application-specific, misremembered, or a different test (2-digit lists also use 99 for ISC learn / transmission EPC in other contexts).  
**UNKNOWN** without capturing a specific SFI strategy’s cylinder-balance output table.

### 6.4 Data stream / PIDs

**FACT (GEARS).** Later EEC-IV applications support **PID data stream** display (10–40+ parameters depending on vehicle) via enhanced scan tools — much faster than breakout-box-only diagnosis. Early EEC-IV often has **no** useful live data, only Self-Test.

**FACT (community RE + open tools).** When present, streaming is via **DCL** (Data Communication Link) over a **CART** (Custom Asynchronous Receiver-Transmitter) companion serial path — **not** OBD-II J1850/ISO 9141. Full protocol mining is in [§14](#14-dcl--cart-data-stream-late-eec-iv) and [tables.md](./tables.md) §13–15.

---

## 7. FMEM, HLOS, and hardware LOS

### 7.1 Failure Mode Effects Management (FMEM)

**FACT.**

- Alternate **software strategy** when a sensor input is out of limits.  
- Substitutes a **fixed in-limit value** (or related sensor, e.g. TSS for VSS on some AX4S apps).  
- Continues to monitor the failed input; returns to normal if signal recovers.  
- **MIL on** while FMEM active.  
- Engine Running DTC **98** or **998** indicates FMEM / hard fault present hierarchy.  
- Associated DTC remains in Continuous Memory for the warm-up cycle retention period after recovery.

Sources: Ford service (FTE); GEARS.

### 7.2 Hardware Limited Operation Strategy (HLOS) — service name

**FACT (Ford service).**

- Used when fault is **too severe for FMEM**.  
- **Software strategy stops**; operation is **hardware-dominated** with minimal calibration to limp home.  
- **Self-Test DTCs will not be output** in HLOS mode.  
- MIL behavior tied to FMEM/HLOS presence.

Source: Ford service (FTE).

### 7.3 Limited Output Strategy (LOS) — hardware path (Cloud)

**FACT (Cloud hardware description, A9L-class board detail).** CPU watchdog retriggers a multivibrator; if CPU fails to kick watchdog in time, **LOS** enables:

- Self-test output **ON**  
- Injector banks fixed pulse width from PIP  
- Fuel pump relay **ON**  
- Many solenoids **OFF**  
- Inputs ignored  
- Also if **VPWR** below acceptable level

**Terminology note:** Service **HLOS** and board-level **LOS** are related limp concepts but not proven identical wording for every year. Treat Cloud LOS as **hardware safety net** description; service HLOS as **technician-facing** severe mode.

### 7.4 MIL normal operation

**FACT.**

- MIL on at key-on as **bulb check**.  
- PCM turns MIL off when **PIP** (cranking/running) received if system OK.  
- MIL stays on in FMEM/HLOS while fault criteria met (at least ~10 s, then as long as fault present).  
- Rapid flash <10 s may indicate MIL **circuit** concern, not a normal DTC flash pattern.

Source: Ford service (FTE).

---

## 8. DTC landscapes (overview)

Detailed tables: [tables.md](./tables.md).

### 8.1 2-digit vs 3-digit

**FACT.**

- Early EEC-IV: **2-digit** codes (11–99 range used heavily).  
- Later EEC-IV: **3-digit** codes (111–998 class) for finer discrimination.  
- Same physical Self-Test mechanism; interpretation tables differ.  
- Original STAR may not display 3-digit correctly; Super STAR II / modern OBD-I tools do.

### 8.2 Mode tags on code charts

**FACT.** Published lists tag codes:

- **(O)** KOEO  
- **(R)** KOER  
- **(M)** Continuous Memory  

A single number can mean different things by mode (classic example: 2-digit **15** = ROM/KAM test fail KOEO vs KAM interrupt Continuous).

### 8.3 High-value codes for RE / emulator validation

| Code (examples) | Meaning | Emulator note |
|-----------------|---------|---------------|
| 11 / 111 | System pass | Need full pass path with sane sensor models |
| 15 / 511 | ROM / memory test fail KOEO | Checksum/ROM image integrity |
| 15(M) / 512 | KAM power interrupt | KAPWR modeling |
| 19 / 513 | VPWR / internal voltage | Power rails |
| 98 / 998 | FMEM / didn’t pass KOEO | Mode hierarchy |
| 411 / 412 | ISC RPM control KOER | Need RPM + IAC plant model |
| 538 / 77 | Goose not performed | Operator prompt timing |
| 90 | Cylinder balance pass (Ford text) | SFI injector cut scheduling |

### 8.4 In-range MAF/TP/injector self-test

**FACT (Ford).** Continuous comparison of independent estimates from MAF, TP, and injector pulse width; significant disagreement sets Continuous codes **121, 124, 125, 184, 185, 186, 187** (3-digit list).

**INFERENCE.** Emulator “perfect sensors” that are internally inconsistent with fuel model can still set these codes — useful validation of closed-loop plant consistency.

---

## 9. Common failure modes (field + diagnostic)

### 9.1 No codes / no STO activity

**Typical causes (INFERENCE from multi-forum + pin maps; not exhaustive):**

- STI not actually grounded to SIG RTN (wrong pins, corroded STI pigtail).  
- STO/MIL open (bulb out **and** no alternate reader on STO).  
- VPWR/KAPWR/ground faults at PCM.  
- PCM not powering up; failed power relay / CCM / VCRM on later trucks.  
- Broken wire pin 17/48/46.  
- Some aftermarket chips / twEECer configs interfering with self-test entry.

### 9.2 False codes from procedure errors

**FACT / common tech knowledge:**

- A/C on during KOEO → codes like **79 / 539**.  
- Not in park/neutral → **67 / 522 / 654**.  
- Not turning wheel / not hitting brake / not cycling TCS when required.  
- Not goosing when Dynamic Response fires → **77 / 538**.  
- Cold HO2S → lean/rich/AIR false fails on KOER.  
- Throttle touched during KOEO (gasoline).

### 9.3 Capacitors / aging PCM

**INFERENCE (widespread enthusiast practice, not Ford TSB compiled here).** Electrolytic capacitor failure in aging EEC-IV modules causes intermittent no-start, no-comm, weird codes; “recap” is a common repair. Treat as **field lore** until paired with specific Ford TSBs in this corpus.

### 9.4 Adaptive “fight” after repairs

**FACT.** After sensor/fuel repairs, old KAM adapts can cause residual driveability issues until Continuous clear or KAM clear + relearn.

### 9.5 FMEM masking

**FACT.** Vehicle may “run OK but MIL on” in FMEM with substituted values — codes still critical for root cause.

---

## 10. Emulator requirements (diagnostics-focused)

Cross-link: [../08-emulator-notes/](../08-emulator-notes/).

### 10.1 Must model

| Item | Why |
|------|-----|
| **STI input pin** (harness 48) sampled by strategy | Self-test entry |
| **SIG RTN** as STI return | Electrical realism optional; logic-level ground of STI sufficient for many tests |
| **STO/MIL output** (harness 17) with timed pulses | Code emission |
| **Slow-code timing** within service tolerances | Tool/MIL readability |
| **Fast-code burst** (optional but present in real ROMs) | Don’t false-clear KAM if host “exits early” |
| **KAPWR-backed KAM** image | Continuous codes + adaptive |
| **ADC channels** at KOEO-legal voltages for pass | Sensor range checks |
| **Actuator drivers + VSN feedback** | KOEO output circuit codes; click sequence |
| **RPM/PIP timebase** for KOER | ID code, ISC tests, goose, cylinder balance |
| **HO2S switching model** | Fuel/AIR KOER tests |
| **Throttle angle events** | Output state, goose, cylinder balance entry |
| **Watchdog / LOS path** | HLOS/LOS limp; STO stuck behavior |
| **ROM checksum** as strategy expects | Codes 15/511 |
| **DCL/CART** (optional; equipped ROMs only) | Live PID + serial DTC for richer host tests — §14 |

### 10.2 Cycle timing / undefined behavior

**FACT (A9L).** STO is LSO bit 5, changed only at @25fe inside the 1 ms HSO-1 interrupt; cells are 0.5 s (slow), 5 ms (fast) and 2 ms (hyper) from the encoder constants @34e8-34ff (../05-hardware-io/hsi-sti-sto.md §4.3, §4.6). Other strategies: not traced yet.  
**INFERENCE.** STO edges are strategy-timed from the I/O timer / tasker, not a dedicated UART; cycle-accurate HSO is the honest path for perfect Super STAR fast-code decode.

**FACT (Cloud RE).** Self-test was observed as non-trivial; HSO slot exhaustion led to creative scheduling in some strategies — emulator HSO depth matters.

### 10.3 Side effects during self-test

**FACT.** Running KOEO/KOER **commands real actuators** (fuel pump, solenoids, fans, injectors during cylinder balance). Emulator host must either:

- Provide a **plant model**, or  
- Stub VSN/feedback so strategy does not hang in failure loops, or  
- Accept that incomplete I/O yields realistic DTCs (useful for negative testing).

### 10.4 Validation recipe (practical)

1. Boot ROM with KAPWR+VPWR; MIL bulb-check then off on PIP.  
2. Assert STI; key-on KOEO; capture STO waveform; expect pass **11/111** with nominal sensors.  
3. Inject open TPS; expect TPS high/low code class.  
4. Store Continuous fault; verify separator + Continuous block.  
5. Clear Continuous via mid-output STI release.  
6. KOER with RPM plant; ID pulses = cyl/2; goose path.  
7. Battery-drop KAPWR; expect KAM interrupt Continuous code after restore.

---

## 11. Strategy vs calibration impact on diagnostics

**FACT.** Self-test program is part of the **strategy** in permanent memory; **which** sensors/actuators are tested and **pass limits** are **calibration** scalars/tables.

**INFERENCE.**

- Porting a strategy to a different engine without retuning self-test limits produces false KOEO/KOER codes.  
- eectuning notes (e.g. VMAF/PIP limits affecting ability to run self-test) show calibration gates exist for entry/validity.  
- ROM checksum scalars must match for KOEO memory pass when using patched bins (community: code 15 from bad checksum update).

---

## 12. Relationship to OBD-II and late EEC-IV

**FACT.** 1994–1995 transitional vehicles may mix EEC-IV self-test with early OBD-II monitors depending on market. Federal **1996+** OBD-II supersedes STI/STO flash codes as the primary legal diagnostic path. This topic folder focuses on classic EEC-IV Self-Test, not OBD-II mode $03/$07.

---

## 13. Synthesis: recommended diagnostic mental model

```text
                    ┌─────────────────────────┐
                    │   Continuous Monitor     │
                    │  (always, stores KAM)    │
                    └───────────┬─────────────┘
                                │ faults
                                v
┌──────────────┐   STI     ┌──────────────────┐
│ Technician   │──────────>│ On-Demand Self-   │
│ STAR / jumper│           │ Test Engine       │
└──────┬───────┘           └────────┬─────────┘
       │ KOEO                       │
       v                            v
  Hard DTCs ── separator ── Continuous DTCs ──> Output State / Wiggle
       │
       │ pass?
       v
     KOER (dynamic) ──> Cylinder Balance (SFI)
       │
       v
  Pinpoint Tests / repairs ──> Rerun Quick Test
       │
       v
  Clear Continuous (STI drop during output)
  or Clear KAM (battery) if component replace
```

---

## 14. DCL / CART data stream (late EEC-IV)

Mined 2026-08-03 from local `../10-sources/pdfs/DCL_communication_map.pdf`, open-source adapters, and dealer-tool notes. Complements STO flash codes; does **not** replace STI/STO Self-Test.

**2026-11-20:** checked against the strategy code of the 113 public EEC-IV images and against Ford's *EEC-IV Custom ICs Architecture and Hardware Reference* (HWREF, chapter 16, the CART). Reports, data and tools: [dcl-research/](./dcl-research/README.md). The register map and the DCL-by-strategy summary are in [tables.md §17](./tables.md).

**2026-11-21 (DCL part 2):** every rate, KOER, every command code, the error word and the PIDs of X1L and ZA0 traced: [dcl-research/resolved/](./dcl-research/resolved/README.md). The emulator has a CART model and DCL session commands for those two strategies: [`emulator/docs/plans/dcl.md`](../../emulator/docs/plans/dcl.md).

### 14.1 What DCL is

| Term | Meaning |
|------|---------|
| **DCL** | Data Communication Link — Ford’s pre-OBD-II (and early transitional) streaming diagnostic bus on **some** late EEC-IV modules |
| **CART** | Custom Asynchronous Receiver-Transmitter — companion serial/I/O silicon (e.g. 81C61/81C62 family) used for this link; service tools call the mode **DCL/CART** |
| **SCP** | Standard Corporate Protocol — later Ford differential serial; **not** identical to classic DCL (service pinouts may still label DATA+/DATA−) |

**FACT (GEARS, FCOM, open tools).** Enhanced scan tools (NGS, FCOM, Genisys-class, aftermarket) can request continuous **PID** (parameter ID) live data and pull DTCs without counting STO flashes, on modules that implement the bus.

**FACT (babroval README).** Many EEC-IV ECUs **do not** implement DCL at all — mono-point injection, distributor-only mechanical ignition, and diesels are called out as typically lacking the bus. US Fox-body A9L-class early modules generally have **no** useful live stream; later multi-point / European Mondeo-class / some 94–95 transitional PCMs do.

**INFERENCE (2026-08-03).** Presence correlates with CART companion silicon on the module and harness DATA pair. eectuning community notes “last of the EEC-IVs” (e.g. CBAZ\* class) gained a serial chip for DCL.

**FACT (2026-11-20, ROM scan of the public corpus, [dcl-research/dcl-by-strategy.md](./dcl-research/dcl-by-strategy.md)).**
- 63 of the 113 public EEC-IV images (29 of 53 strategies) contain DCL/CART code by the scan's rule, and 49 (23 strategies) contain none. P3M, an 8065 image, also carries the DCL command table and CCR start-up on page 0F but could not be run (no 8065 interrupts in the emulator), so 64 images (30 strategies) contain DCL code.
- 57 images (27 strategies) have DCL switched on by their own calibration: 56 answer the Echo Module ID and Go CART handshake in a synthetic-host run, and CZAJL/DZA1 starts in CART mode. The 6 DC/LUX0 images (the 87-88 Mustang SD strategy) carry CART code that their calibration switches off.
- **A9L: no.** All 10 A9L images, and GUF1, GUFA, GURE, VP1, the PE/LA/LA3/LB2/SD8A/AA strategies and the dantob Falcons, have no CART code.
- **CBAZ\*: yes, switched on** (9600-baud design). **European:** the one late European image, GHAJ0/ANTI (Escort RS Cosworth), is switched on (9600-baud design); aa.bin (1985 Granada) has none. There is no Sierra, Scorpio, Mondeo or BOA image to check.
- **Years:** the 1990 and 1991 Ranger strategies (M0M2, X1L) already have DCL switched on, so DCL is not a 1994-95 feature. INFERENCE: it follows the strategy family and the module hardware, not the model year.
- The scan sees only ROM and calibration. Whether a module has the CART chip, the transceiver and the pins fitted is UNKNOWN.

**INFERENCE (2026-11-20).** Two module designs: a 9600-baud group that drives the DUCE at 0940-096E (probably the 81C65 RAM/CART/DUCE) and a 19200-baud group that uses the off-chip port 092F (probably the 81C61/81C62). The Go CART constant, the DUCE use and the 092F use all agree.

### 14.2 Physical layer

| Item | Value | Confidence |
|------|-------|------------|
| PCM pins (60-pin) | **18** and **19** (differential pair) | **B** — babroval experimental; corroborate per vehicle pinout |
| Electrical | RS-485-class differential (MAX485 / 75ALS176 family); DE/RE direction control required | **B** — babroval, doncreat0r |
| “Minor changes” vs pure RS-485 | Timing-critical half-duplex; plain USB–RS485 dongles often fail to synchronize (host latency) | **B** — babroval README |
| DLC / OBD-style connector | On some late/European apps, bus also appears at under-hood or early OBD-style pins (tool docs: e.g. FCOM “DCL/CART”) | **B/C** — tool documentation |
| Frame format (UART mode) | **8 data bits**, **2 stop bits**, no parity at **2400 baud** (babroval map header; AVR firmware matches) | **A** — FACT, HWREF §16-4.1 (start bit, 8 data bits, 2 stop bits); every DCL strategy starts the CART at 2400 in UART mode (CCR 0x98) |
| CART mode bauds | **2400 / 4800 / 9600 / 19200** (1 stop bit common in CART); some adapters also use **38400** path after switch | **A** for the four rates — FACT, HWREF Table 16-4: CCR bits 0-1 select 2400 × 2^n from the CART's 4.9152 MHz crystal. Go CART selects 19200 (CCR 0x93) or 9600 (0x92) in the ROMs. INFERENCE: 38400 is not a CART rate (the CCR has no code for it) |
| Host↔adapter link (DIY tools) | Often **38400 8N2** (or 8N1) USB-UART to AVR; **not** the ECU baud | **B** — babroval `ConnectionPool` / doncreat0r USART0 |

**CONFLICT / naming.** Cloud and some US pin charts mention **DATA+/DATA−** or **SCP+/−** on late modules; babroval hard-codes **pins 18/19**. Do not assume 18/19 on every 60-pin without verifying that calibration’s harness drawing. [tables.md](./tables.md) §1 currently lists classic STI/STO only.

### 14.3 Session phases (experimental RE)

Both open implementations reverse-engineer the same high-level sequence:

1. **Echo Module ID** at **2400 baud, 2 stop bits** — fixed 11-byte wakeup (doncreat0r):
   - TX: `00 00 00 00 00 01 82 00 00 00 83`
   - Expect response containing `0x01` (tool waits ~1 s, retries on silence).
2. **Go CART** at 2400:
   - TX: `00 00 00 00 00 01 04 00 00 00 05`  
   - Matches the babroval map’s blue “command” column core `01 04 00 00` / `00 05`.
3. **Switch baud** to CART working rate (default often **9600** or **19200**; map also shows **38400** for “vehicles without OBD plug”).
4. **CART framing** — half-duplex **slot/frame** traffic:
   - Sync pattern of **zero words**
   - **Frame ID** nibble with **vertical parity** (see §14.4)
   - Up to **16 frames** (IDs 0–F), multi-slot **16-bit words** per frame
   - Host injects command words in early slots of the next block; PCM returns data words in subsequent slots
5. **Command / response pairing** — capital command letter → wait-for-response = command + `0x20` (ASCII) in doncreat0r’s host protocol abstraction; on the wire this maps to fixed 2-byte command tokens with VP.

**FACT (2026-11-20, strategy code of X1L and CBAZA ZA0; [dcl-research/cart-register-map.md](./dcl-research/cart-register-map.md) §5-§7).**
- The UART message is at least five 0x00 bytes, then six bytes: address (must be 0x01), command, three parameters, and the XOR of the first five. Eleven bytes is the shortest message. 0x82 (Echo Module ID) makes the strategy write 0x01 to the transmit buffer; 0x04 (Go CART) switches the CART to CART mode at 19200 or 9600; 0x80 pauses.
- In CART mode the strategy groups frames into blocks of 16 (frame IDs 0-F). IW0 is the ECU's frame-ID word in every frame. IW1 is a receive slot in frames 0-3, where the host sends four words (`01 B0`, the enable word `FF 5F`, the command token, a parameter), and a transmit slot in frames 4-B, where the ECU sends status bytes (current command, received command, error word, DMR base, ROM bytes 200A/200B). The data slots IW2 onwards carry PID values, DMR values, maps or codes.
- Every strategy examined services the CART from the 8061 external interrupt (vector 0x2018) and does not poll it. HWREF says the CART raises its interrupt once per frame in CART mode and per received or sent byte in UART mode. INFERENCE: the CART INT pin is wired to that input.

**FACT (babroval map).** Three parallel transaction families share the same outer handshake and differ mainly in mid-stream command tokens and returned payloads:

| Family | Purpose | Example returned payload notes |
|--------|---------|--------------------------------|
| **FAULTS** | Continuous / stored DTC pull over DCL | Map shows example real codes **111**, **512** packed in response words |
| **KOEO / KOER** | Trigger on-demand self-test via DCL (still runs strategy self-test; results return as codes on DCL **and/or** STO depending on app) | Map shows multi-code KOEO set (118, 159, 122, 113, 519, 341, 226, 552, 565, 556…) after repeated poll; “10th time / 9th time for KOER” annotation |
| **DATA** | Live PID stream | 32-byte (64 hex-nibble) rolling buffer decoded to engineering units |

Sources: local `DCL_communication_map.pdf`; https://github.com/babroval/ford-eec-iv-diagnostic ; https://github.com/doncreat0r/eeciv

### 14.4 Vertical parity (word encoding)

**FACT (doncreat0r `VPARITY` macro — matches community CART RE).** **FACT (2026-11-20): this is Ford's rule.** HWREF §16-7 gives the parity nibble of a 16-bit CART word as N3 = A ⊕ N0 ⊕ N1 ⊕ N2 with A = 1010; a word is valid when its four nibbles XOR to 0xA. The strategies insert it on transmit (X1L `4311`) and check it on receive (X1L `42f6`, ZA0 `5ad6`, DC `2988`).  
Each 16-bit on-wire word is `{lo_byte, hi_byte}` where the **high nibble of `hi_byte`** is a parity nibble:

```text
vp = (lo_nibble(lo) XOR hi_nibble(lo) XOR lo_nibble(hi_payload) XOR 0xA) 
hi_byte = (vp << 4) | (hi_payload & 0x0F)
```

Frame-start detection uses the same XOR-with-`0xA` rule on the ID word. Tools reject words that fail VP.

**INFERENCE.** Emulator DCL TX must compute VP on every command/data word or real scanners will drop the stream.

### 14.5 Diagnostic mode command tokens (CART)

**FACT (doncreat0r `cmdData[]`, cross-checked with babroval mid-stream bytes).** Host loads a 2-byte mode token (plus VP) into the command slot. Reliability **B** (RE, not OEM ICD).

| Host cmd (doncreat0r) | Wire token (lo, hi before/with VP) | Function |
|-----------------------|-------------------------------------|----------|
| A | `03 81` | Get status |
| B | `26 0E` | Read codes (faults) |
| C | `02 91` | Clear codes |
| D | `25 3E` | Run KOEO/KOER |
| E | `41 96` | Transmit PID map (length in low nibble of 2nd byte) |
| F | `00 5E` | Read PID map |
| G | `21 F6` | Read PID values (live data) |
| H | `01 A1` | Clear DCL error/flag register |
| I | `42 A6` | Transmit DMR map (direct memory read map) |
| J | `24 2E` | Read DMR map |
| K | `22 C6` | Read DMR values / address walk |
| L | `27 1E` | Read both PID and DMR values |
| M | `81 74` | Switch baud rate |
| Q | `41 1E` | Idle / stop PID flow |
| R | `FF 5F` | Idle block (babroval map shows `B1 FF 5F` handshake echoes) |

Babroval map handshake echoes also show recurring `A0 01 B0`, `B1 FF 5F`, `82 81 74` / `82 01 F4` / `82 21 F6`, `93 00 A0` patterns consistent with status/idle/PID-read tokens above.

**FACT (2026-11-20, the strategies' own command table; [dcl-research/cart-register-map.md](./dcl-research/cart-register-map.md) §7).** 58 of the 113 images carry the same 17-entry table of command codes and handler addresses: 01, 02, 03, 21, 22, 23, 24, 25, 26, 27, 41, 42, 43, 45, 46, 80, 81. The token's low byte is the command code; the low nibble of its high byte is the frame length minus 1.
- doncreat0r's A-E and G-M are codes 03, 26, 02, 25, 41, 21, 01, 42, 24, 22, 27 and 81, as listed above.
- F `00 5E`: command 00 is not in the table. The PID map read-back is command 23.
- Q `41 1E` is command 41 (transmit PID map) with length nibble E, not a separate stop command (INFERENCE).
- R `FF 5F` is the frame-1 enable word: unless the host sends 0x0FFF with valid parity in IW1 of frame 1, the strategy sends no data slots (INFERENCE for its purpose; FACT for the code).
- Codes not in doncreat0r's list: 23 (PID map read-back), 43 (memory write), 45 (set an address in RAM to call, with the Execute Enable Register set to 0xAA around the call), 46 (an A/D input override, [dcl-research/resolved/commands.md](./dcl-research/resolved/commands.md) §3), 80 (pause).

### 14.6 Default PID list (FDS/WDS-style)

**FACT (doncreat0r `PIDMap`, noted “same as FDS/WDS for now”).** Each entry is a PID number + VP-bearing high byte. First block (frames 0–3 slots) maps approximately:

| PID code | Typical name (strategy / tool labels) |
|----------|----------------------------------------|
| `0x01` | N — engine speed (RPM) |
| `0x11` | VBAT — supply voltage |
| `0x09` | ITP / TPS-related |
| `0x0D` | LAMBSE1 — short-term fuel / lambda commanded |
| `0x0E` | APT — throttle mode / adaptive TP class |
| `0x06` | IECT — intermediate ECT |
| `0x10` | ECT |
| `0x05` | IACT — intermediate ACT |
| `0x0F` | ACT — air charge / IAT |
| `0x15` | ISCDTY — idle air control duty |
| `0x26` | (MAF slot — app dependent) |
| `0x07` | IEGR |
| `0x0C` | FUELPW1 — injector pulse width |
| `0x04` | SAFTOT — spark advance total |
| `0x08` | IEGO1 — HEGO / O2 input |
| `0x0B` | IVCAL — VREF / sensor supply class |
| `0x17` | VSBAR — vehicle speed |
| `0x1A` / `0x1B` | BITMAP_0 / BITMAP_1 — discrete flags |
| `0x02` / `0x03` | MAP / BP (baro) |
| `0x12` | MAP_FREQ |
| `0x13` | EGRDC |
| `0x18` | VS |
| `0x27` | LOAD |
| `0x28` | KAMRF1 — long-term fuel trim / KAM fuel |
| `0x2A` | DSDRPM — desired idle RPM |
| `0x2B` | RATCH — adaptive idle / ratchet |
| `0x24` / `0x25` | FMEM_FLAGS / FMEM_FLAG2 |
| `0x35`–`0x38` | Trans-related (ETV, TV pressure, etc.) on equipped apps |

**FACT (babroval DATA column + Java decoder).** A working live-data response is treated as a **32-byte** buffer. Example map decode labels (European-leaning names in PDF):

| Parameter (babroval UI) | Notes |
|-------------------------|-------|
| Engine speed (RPM) | Scaled integer |
| Fuel correction (%) | Short-term trim class |
| Heated oxygen sensor (mV) | HEGO voltage |
| HEGO circuit mode | Open/closed flags |
| Air flow meter (mV) | MAF |
| Injection pulse (µs) | PW |
| Throttle position (mV) | TPS |
| Throttle mode | Closed / part / WOT style enums |
| Ignition timing (deg) | Spark |
| Supply voltage (V) | VBAT |
| Coolant / IAT (°C) | From sensor volts via tool formula |
| Idle air control (%) | ISC duty |
| PSP / EVAP / PNP / brake discretes | Mode words |

PDF also lists a **“SOME VEHICLES AFTER 1995”** alternate column order (e.g. throttle mV earlier, lambda later) — **FACT** that layout is **calibration/year-family specific**.

Decode formulas: experimental in `ParameterServiceImpl.java` (nibble-packed hex string offsets). Treat as **B** until validated against a known PCM capture.

Full PID code map table: [tables.md](./tables.md) §14.

### 14.7 Fault codes over DCL vs STO

**FACT.** DCL “read codes” returns the same **2- or 3-digit** strategy DTC numbers technicians know from STO flashes (babroval `EECIVFaults.csv` is a composite 3-digit list). Example map callouts: pass **111**, KAM **512**, ROM **511**, etc.

**INFERENCE.** Emulator can share one DTC store for STO pulse generation **and** DCL code-read responses; format differs (time-domain pulses vs CART words), content should match.

**FACT (babroval PortReader).** Tool reconstructs fault number from received hex as `faultNumber = high_nibble_byte1 + low_byte0` style packing (`substring(4,5)+substring(0,2)` on spaced hex pairs) — packing is adapter-specific; OEM tools may present decimal DTCs directly.

### 14.8 Emulator / self-test tooling relevance

| Capability | Priority | Why |
|------------|----------|-----|
| STI/STO Self-Test | **Required** | Universal; all classic bins |
| DCL physical + CART state machine | **Optional / late** | Only ROMs with CART+DCL; richer host tests |
| PID map E + read G | High among DCL features | Live stream for plant-model validation (RPM, TP, ECT, PW, spark) |
| Fault read B / clear C | Medium | Cross-check Continuous Memory without STO decode |
| KOEO/KOER via DCL command D | Medium | Hands-free self-test automation |
| DMR read K | Low for first emulator | Memory peek useful for RE, not service fidelity |
| Baud switch M | Medium | Multi-baud modules |
| CART register model | Needed for any of the above | Built: `emulator/src/cart.rs` and `emulator/src/dcl.rs`, with DCL session commands for X1L and CBAZA ([dcl-research/cart-register-map.md](./dcl-research/cart-register-map.md) §14.7, [`emulator/docs/plans/dcl.md`](../../emulator/docs/plans/dcl.md)) |

**INFERENCE for plant model.** Streaming PIDs let an emulator host assert “ROM thinks RPM=800, ECT=90°C, TP=0.9 V” without parsing STO — valuable for automated regression once a DCL-capable dump is in the harness.

### 14.9 Explicit unknowns (remain open)

1. **OEM ICD** for DCL/CART — still not in corpus (Ford dealer service tools document use, not full wire ICD).  
2. ~~**Per–catch-code** which bins implement DCL (A9L no; which European/94–95 US yes).~~ **Answered 2026-11-20 for the public corpus** (§14.1, [dcl-research/dcl-by-strategy.md](./dcl-research/dcl-by-strategy.md)). Still UNKNOWN: the BOA (1GAA/1GAB/BABY, strategy GTAS4) and the Mondeo, for which no image exists; whether a given module has the CART chip and transceiver fitted.  
3. **Exact PCM pin mux** vs Cloud DATA+/SCP naming on each 60-pin drawing.  
4. **Full PID set** beyond FDS/WDS default ~0x01–0x6A experimental list; many codes reserved/app-specific.  
5. **RS-485 electrical deviations** (bias, termination, common-mode) — GitHub issue #1 on babroval asks this; no authoritative answer archived.  
6. **Relationship of DCL to SBDS “cart mode”** J3 instructions (eectuning speculation only).
7. **Hardware checks still missing (2026-11-20):** that the CART INT pin drives the 8061 external interrupt (INFERENCE, not measured), and that a word store to 0928 puts its high byte on the CCR at 0929 (FACT from HWREF Figure 16-7 note 2, [cart-register-map.md](./dcl-research/cart-register-map.md) §14.7; not measured).
8. ~~**Not settled in the code (2026-11-20):** most bits of the DCL error word, command 46, the purpose of the frame-1 enable value 0x0FFF, how the link recovers after command 0x80.~~ **Settled 2026-11-21** by DCL part 2 ([dcl-research/resolved/commands.md](./dcl-research/resolved/commands.md) §1, §3, §5, §7). Bit 0 of the DCL calibration byte is decided by the ROM and not traced yet.

### 14.10 Sources for this section

| ID | Source |
|----|--------|
| Local PDF | `../10-sources/pdfs/DCL_communication_map.pdf` (babroval experimental map) |
| S18 | https://github.com/babroval/ford-eec-iv-diagnostic — Java UI + ATmega128 RS-485 bridge + map |
| S19 | https://github.com/doncreat0r/eeciv — ATmega324P DCL/CART firmware (`Diag324.c`, `tables.h`) |
| S20 | http://www.obdtester.com/videos/fcom_dcl_cart_eec_iv_diagnostics — FCOM DCL/CART on 1993 Mondeo |
| S2 | GEARS 2000 PID-stream mention |
| Community | eectuning “serial chip / DCL connector” notes on late EEC-IV (CBAZ\* class) |
| HWREF | *EEC-IV Custom ICs Architecture and Hardware Reference*, chapter 16 (CART), local `../10-sources/EEC-IV_Custom_IC_Architecture.pdf` (gitignored) |
| ROM scan | [dcl-research/](./dcl-research/README.md) (2026-11-20): window scan, DCL by strategy, CART register map, tools and run logs |

---

## 15. Label summary for high-stakes claims

| Claim | Label | Basis |
|-------|-------|-------|
| STI jumper to SIG RTN enters self-test | FACT | Universal service procedure |
| STO is PCM pin 17; STI pin 48; SIG RTN pin 46 | FACT | Cloud harness tables + field continuity |
| Continuous after separator in KOEO only | FACT | Ford service |
| 40 vs 80 warm-up erase | FACT that both exist | Service text “40 on some applications” |
| Cylinder balance pass = 90 | FACT (Ford text) | FTE Ford CD excerpt |
| Cylinder balance pass = 99 | CONFLICT / weaker | Secondary tech tips |
| KAM = 128 bytes always | EARLY FACT only | Cloud early description = **6303** device; map window 512 B; 2nd-gen **2K** 81C61-class — see `04-memory-map/kam-and-adaptive.md` §3 |
| VSN monitors actuator voltage in KOEO | FACT | GEARS / Hickok-associated article |
| Fast codes 100× slow | FACT | Ford service |
| Exact STO bit timing | FACT (A9L ROM); other strategies not traced yet | A9L encoder constants @34e8-34ff, ../05-hardware-io/hsi-sti-sto.md §4.6; no scope capture |
| Self-test subroutine addresses in A9L | FACT | Traced: ../05-hardware-io/hsi-sti-sto.md §4 (KOEO entry @6ec0-6f12, step table @7168) |
| DCL uses CART half-duplex + VP words | FACT | doncreat0r + babroval agree on structure; HWREF §16-3 (frames, slots), §16-7 (parity rule); the strategies' own code |
| Which public images carry DCL code | FACT (corpus) | ROM scan 2026-11-20: 63 by rule + P3M; 57 switched on; A9L none |
| CCR written by a word store to 0928 (high byte to 0929) | FACT (HWREF) | 57 strategies' code; HWREF Figure 16-7 note 2 (cart-register-map.md §14.7); not measured |
| CART serviced from the 8061 external interrupt | FACT (code) / INFERENCE (wiring) | Every DCL strategy examined; pin wiring not seen |
| DCL on PCM pins 18/19 always | B / VERIFY | babroval; confirm per harness |
| Default PID map matches all DCL cars | INFERENCE / weak | FDS/WDS-oriented RE map |
