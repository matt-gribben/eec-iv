# Glossary

**Last updated:** 2026-11-21  
Terms drawn from notes across `research/01`–`09`. Prefer corpus technical notes over this table for full definitions.

| Term | Definition | See also |
|------|------------|----------|
| **12A650** | Ford engineering part number family for the EEC/PCM module assembly; letter suffix tracks engineering revision (e.g. 91GB-12A650-AA). | Catch code; `09-calibrations/` |
| **1GAA / 1GAB / BABY** | European Cosworth **BOA** 2.9 24V EMA-100 catch codes (priority corpus targets). Dumps not in repo (public EEC-IV/EEC-V images are, each beside its strategy ledger in `09-calibrations/<strategy>/roms/`, catalogued in `09-calibrations/roms/public/catalog.tsv`). | `09-calibrations/comparison.md` |
| **8061** | Intel (Ford-custom) 16-bit MCU for classic EEC-IV; M-Bus, 64 KiB, 8 IRQ sources. Second-sourced Toshiba 6126/6127, Motorola. | `02-processors/8061/` |
| **8063** | Documented CMOS derivative of 8061; never high-volume production. Same chapter as 8065 in Ford hardware manual. | `02-processors/8065/` |
| **8065** | CMOS enhanced EEC-IV/EEC-V core: banked memory, dual stack, ~40 IRQs, larger HSI/HSO/ADC. | `02-processors/8065/` |
| **8096 / MCS-96** | Commercial Intel family derived from 8061 technology; **not** pin/SFR/bus compatible with EEC CPUs. | `02-processors/8096/` |
| **A9L** | Well-documented US catch code (89–93 Mustang 5.0 MAF manual class); GUFB strategy. Primary public RE reference. | `04-memory-map/a9l-calibration-addresses.md` |
| **ACT / IAT** | Air charge / intake air temperature thermistor input. | `05-hardware-io/` |
| **Adaptive (KAM)** | Learned fuel/idle (and related) trims stored in keep-alive memory. | `04-memory-map/kam-and-adaptive.md` |
| **ADC / A/D** | On-chip multi-channel 10-bit successive-approximation converter. | SFR `0004`/`0005`; `05-hardware-io/` |
| **ALT / ASP** | 8065 alternate stack path; alternate stack pointer at `0022`; `FE` can select ALT ops. | `02-processors/8065/`, `03-instruction-set/` |
| **BANK0–BANK3** | 8065 opcodes (`F4`–`F6`, `FD`) selecting internal register RAM bank via PSW. | `8065/emulator-deltas.md` |
| **Bank (external)** | 64 KiB program/data window selected by BS pins / bank register / ROMBANK on multi-bank modules. Tool sizes often 56/112/256 KiB images. | `09-calibrations/strategy-structure.md` |
| **BE / Binary Editor** | Clint Garrity strategy/calibration editor; Excel-era `.xls`/`.cry` definitions. | `07-tools-and-community/` |
| **BOA / BOB** | Cosworth Scorpio 2.9 24V engine generations (BOA early, BOB later). BOA uses 1GAA/1GAB/BABY; BOB uses different catches (e.g. EXIT). | `09-calibrations/` |
| **BOO** | Brake On/Off switch input. | Harness tables |
| **Calibration** | Data layer (scalars/functions/tables) that parameterizes a strategy; identified by **catch code**. | Strategy; `01-eec-iv-system/strategy-vs-calibration.md` |
| **CAM (HSO)** | Content-addressable memory of pending high-speed output events (8061: 12 slots; 8065: 30). | `05-hardware-io/`, `08-emulator-notes/interrupt-and-timer-model.md` |
| **CART** | Companion serial / I/O expander family used on some modules (not classic 8096 on-chip UART). | `02-processors/8065/`, pcmhacking notes |
| **Catch code** | Short factory calibration ID on module sticker (e.g. A9L, 1GAA, BABY). | Strategy name |
| **CCD TFI** | Computer Controlled Dwell Thick Film Ignition variant (vs push-start TFI). | `05-hardware-io/` |
| **Closed loop** | Fuel control using HEGO feedback toward target A/F. | Open loop; KAM adaptive |
| **Continuous Memory / Continuous Monitor** | Background diagnostics that store DTCs in KAM; reported after KOEO separator. | `06-diagnostics/` |
| **DARC / EBC** | Timer-capture / bus companion ASIC naming (community DARC; Ford manuals emphasize EBC/SCP on some parts). | `02-processors/8065/open-questions.md` |
| **DCL** | Data Communication Link — late EEC-IV streaming diagnostic serial (CART) on **some** modules; PID/DTC over RS-485-class bus. | `06-diagnostics/technical-notes.md` §14 |
| **Definition file** | Tool sidecar mapping addresses/scales (BE XLS, TunerPro XDF, Moates DEF). Not executed by MCU. | `07-tools-and-community/definition-formats.md` |
| **DI / IT / ST (STROBE)** | M-Bus control signals: direction, instruction transfer, strobe. | J3; `02-processors/8061/` |
| **DLC / VIP / Self-Test connector** | Under-hood diagnostic connector + STI pigtail (not OBD-II 16-pin). | `06-diagnostics/` |
| **DTC** | Diagnostic Trouble Code (2-digit early, 3-digit later). | `06-diagnostics/tables.md` |
| **DTM** | Diagnostic Test Mode (wiggle, output state, cylinder balance, …). | `06-diagnostics/` |
| **DUCE** | Duty Cycle Expander companion (PWM outputs) on some late modules. | `02-processors/8065/`, `05-hardware-io/` |
| **ECA / EEC / ECU / PCM** | Module naming by era: Electronic Control Assembly / Electronic Engine Control / Engine Control Unit / Powertrain Control Module. | `01-eec-iv-system/` |
| **ECT** | Engine coolant temperature sensor. | `05-hardware-io/` |
| **EDIS** | Electronic Distributorless Ignition System (36-1 crank, SAW command, wasted spark). | PIP; `05-hardware-io/` |
| **EEC-IV / EEC-V** | Ford product generations; V often 8065 multi-bank + heavier OBD — classify by CPU/banks/strategy, not only box stamp. | `01-eec-iv-system/` |
| **EI / DI** | Enable / disable global interrupts (PSW I bit). | PSW; RETI/RETEI |
| **EMA-100** | Hardware family code for BOA Cosworth EEC-IV modules (1GAA/1GAB/BABY). | `09-calibrations/` |
| **EPC** | Electronic Pressure Control (transmission). | Integrated PCM |
| **/EPROMDIS** | Signal (J3) that disables onboard program store so external image can substitute. | J3 |
| **EVR / EVP / PFE** | EGR vacuum regulator solenoid; EGR valve position / pressure feedback sensors. | `05-hardware-io/` |
| **FMEM** | Failure Mode Effects Management — software substitute strategy for failed inputs. | HLOS; `06-diagnostics/` |
| **FN###** | Ford strategy-book function IDs (1-D curves), e.g. FN070 normalizers on 1GAA discussions. | GUFB strategy book |
| **FPM** | Fuel pump monitor input. | `05-hardware-io/` |
| **Function (cal)** | One-dimensional X→Y calibration curve. | Scalar; Table |
| **GUFB** | Widely reverse-engineered SFI-MA strategy family (A9L etc.). | `10-sources/pdfs/GUFB-strategy-book.txt` |
| **GTAS4 / GTAS6** | European Cosworth strategy names; GTAS4 FACT for 1GAA. | `09-calibrations/1GAA/` |
| **HEGO / HO2S** | Heated Exhaust Gas Oxygen sensor (narrowband). | Closed loop |
| **HLOS** | Hardware Limited Operation Strategy (service name for severe limp). Distinct wording from Cloud’s discrete **LOS**. | `06-diagnostics/` |
| **HSI** | High-Speed Input co-processor: edge capture + timer stamp into FIFO. | `05-hardware-io/` |
| **HSO** | High-Speed Output co-processor: timed pin events via CAM. | Injectors; spark assist |
| **ICM** | Integrated Controller Module (power distribution / fan / pump on many ~1991+ vehicles). | VPWR |
| **IDM** | Ignition Diagnostic Monitor (coil primary sense feedback on some apps). | TFI |
| **ISC / BPA / IAC** | Idle speed control / bypass air / idle air control actuator. | `05-hardware-io/` |
| **J3** | Module edge service port exposing M-Bus, /EPROMDIS, PAUSE, bank selects on some units. | Moates; TwEECer |
| **KAM** | Keep-Alive Memory — battery-backed RAM for DTCs and adaptive data. Physical size is **module-dependent**: first-gen **6303 = 128 B**; map **window** often `0A00–0BFF` (512 B); second-gen **81C61-class ≈ 2 KiB** KAPWR RAM. | KAPWR; `04-memory-map/kam-and-adaptive.md` |
| **KAPWR** | Keep-Alive Power — continuous battery feed to KAM domain (often harness pin 1). | KAM |
| **KAVDD** | 8065 keep-alive supply domain for on-chip RAM retention. | `02-processors/8065/` |
| **KE-memory** | **UNKNOWN** formal Ford term in English sources searched; treat as possible KAM/KAPWR shorthand until primary doc found. | `01-eec-iv-system/open-questions.md` Q9 |
| **KOEO / KOER** | Key On Engine Off / Key On Engine Running on-demand self-tests. | `06-diagnostics/` |
| **Ledger (strategy ledger)** | Per-strategy TOML file (`09-calibrations/<STRATEGY>/ledger.toml`) holding identity, member images, vehicles, ECU features, table/curve definitions and the emulator profile, each entry labelled and sourced. | `emulator/docs/plans/ledger-format.md`; `09-calibrations/strategy-catalog.md` |
| **LOS** | Limited Output Strategy — hardware limp if CPU/watchdog fails (fixed injector PW from PIP, etc.). | `01-eec-iv-system/` |
| **LSO** | Low-Speed Output port bits (relays, slow solenoids). | SFR `0002` class |
| **M-Bus / MBUS** | 806x multiplexed 8-bit burst memory bus with **slave PC** in companion ROM/RAM chips. | `02-processors/8061/` |
| **MAF / MAP / VAF** | Mass air flow; manifold absolute pressure (often frequency on Ford); vane air flow. | Load calculation |
| **MCU** | Microcontroller unit (CPU + on-chip I/O as discussed in community notes). | 8061/8065 |
| **MIL** | Malfunction Indicator Lamp; often driven from STO. | STO |
| **Moates QH / F3 / Jaybird** | Aftermarket J3/emulation hardware for dump/tune. | `07-tools-and-community/hardware-tools.md` |
| **NDS / CES** | Neutral drive switch / clutch engage switch class inputs. | Transmission/idle |
| **Open loop** | Fuel/spark without HEGO closed-loop trim (cold, WOT, fault, etc.). | Closed loop |
| **OTP** | One-time programmable program store used in later manufacturing. | ROM types |
| **PATS** | Passive Anti-Theft System (later modules; not on BOA 1GAA/BABY field reports). In the public EEC-V images it is a PCM flag that cuts fuel (or PIP processing) until the key is accepted. | `06-diagnostics/pats.md` |
| **PCORG** | SAD/community convention: program origin `0x2000`. | `10-sources/SAD_core.h` |
| **PIP** | Profile Ignition Pickup — crank/distributor position pulse into EEC (from TFI or EDIS). | SPOUT; SAW |
| **PSW** | Program status word (I, Z, N, V, VT, C, ST, composites; 8065 bank fields). | `03-instruction-set/` |
| **Quick Test** | Full Ford service diagnostic sequence of which Self-Test is one part. | `06-diagnostics/` |
| **RALU** | Register arithmetic logic unit — no accumulator architecture. | ISA |
| **RETEI** | 8065 return-from-interrupt that re-enables interrupts (`F1`). | RETI |
| **RETI** | 8061 return-from-interrupt (`F1`); clears service status bits per Ford docs. | `03-instruction-set/interrupt-vector.md` |
| **ROMBANK** | 8065 prefix (`10 nn`) temporarily selecting external memory bank for following access/branch rules. | `8065/` |
| **SAD / SAD806x** | Community 8061/8065 disassemblers (tvrfan SAD; OpenEEC SAD806x). | `07-tools-and-community/disassembly-toolchain.md` |
| **SAW** | Spark Angle Word — EDIS advance command (PWM width formula). | EDIS |
| **Scalar** | Single calibration constant. | Function; Table |
| **SEFI / SFI** | Sequential electronic fuel injection. | Batch fire |
| **SFR** | Special function register (ports, timer, HSI/HSO, ADC, interrupt). | Memory map |
| **SIGND / FE prefix** | Prefix for signed multiply/divide; on 8065 also dual-use with ALT stack ops. | `03-instruction-set/` |
| **SIG RTN** | Sensor signal return / analog ground; STI is grounded here for self-test. | STI |
| **Slave PC / SPC** | Program counter inside companion memory tracking instruction stream on M-Bus. | M-Bus |
| **SPOUT** | Spark Output — EEC command to TFI for dwell/fire. | PIP; TFI |
| **STAR / Super STAR II** | Ford Rotunda Self-Test Automatic Readout tools. | `06-diagnostics/` |
| **State time / ST** | Machine cycle = 3 oscillator periods on 8061/8065. Instruction timings in ST. | `02-processors/8061/` |
| **STI / STO** | Self-Test Input (enter test) / Self-Test Output (code pulses). | `06-diagnostics/` |
| **Strategy** | Algorithms + parameter memory map (code structure), e.g. GUFB, GTAS4. | Calibration |
| **Table (cal)** | 2-D calibration map (typically 4-point interpolation). | Function |
| **Tare tag** | Synonym for catch code / calibration ID in some tooling prose. | Catch code |
| **TCC** | Torque converter clutch control. | Transmission PCM |
| **TFI / TFI-IV** | Thick Film Integrated ignition module companion (PIP/SPOUT/IDM). | EDIS |
| **TPS** | Throttle position sensor (ratiometric on VREF). | `05-hardware-io/` |
| **TwEECer** | J3 calibrator hardware + CalEdit software; can dump bins. | `07-tools-and-community/` |
| **VREF** | ~5 V sensor reference (same rail as CPU +5 on classic modules — shorting risk). | KAPWR; VPWR |
| **VPWR** | Switched vehicle power to module logic/drivers. | KAPWR |
| **VSN** | Voltage Sense Network — KOEO output test senses actuator circuit voltage. | `06-diagnostics/` |
| **VSS** | Vehicle speed sensor. | HSI uses |
| **Watchdog / WDT** | On-chip timer serviced by write to `0005` (8061); overflow reinitializes system / LOS path. | `02-processors/8061/` |
| **XDF** | TunerPro definition format. | `07-tools-and-community/definition-formats.md` |
| **Zero register** | Address `0000`/`0001` always reads 0; enables absolute addressing via indexed modes. | ISA |

## Reliability tags used in notes

| Tag | Meaning |
|-----|---------|
| **FACT** | Supported by cited primary or multi-source secondary |
| **INFERENCE** | Reasoned from facts; may be wrong |
| **UNKNOWN** | Not verified in corpus sources |
| **CONFLICT** | Sources disagree — see [`CONFLICTS.md`](./CONFLICTS.md) |
| **VERIFY** | Working value pending silicon or primary-table check |
