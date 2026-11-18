# EEC-IV Diagnostics — Open Questions

**Last updated:** 2026-08-03  
Items to verify next for emulator fidelity and corpus accuracy.

---

## 1. Conflicting claims to resolve

| Topic | Claim A | Claim B | Lean / why | Verification plan |
|-------|---------|---------|------------|-------------------|
| Cylinder balance **pass code** | Ford service excerpt: **90** | Standard Motor / some popular guides: **99** | Prefer **90** as Ford-attributed; 99 also used for other meanings on 2-digit charts | Capture STO from SFI KOER cylinder balance on known PCM (e.g. A9L SEFI) |
| Continuous erase warm-up count | **80** cycles | **40** on some apps | Both true per service; which apps? | Collect PCED notes by year/engine |
| Separator timing | 6–9 s (Ford) | 10–15 s (TurboBird informal) | Prefer Ford 6–9 s | Scope STO on 2–3 modules |
| Output State excluded actuators | “Most actuators” (Ford) | Except fuel pump, fan, injectors (SMP) | Application-specific likely | PCED Output State list per vehicle |
| KAM size | 128 bytes (Cloud early) | Larger / integrated in later modules | **LEAN resolved** in `04-memory-map/` — 6303=128 B; window=512 B; 81C61=2K | Board probe still for mask option per PCM |

---

## 2. Hardware / protocol unknowns

1. **Exact STO electrical stack** — open-collector vs push-pull; pull-up location (PCM vs cluster); voltage when “flash on” for all platforms.  
2. **Fast-code bit timing** — service says ~100× slow; need measured pulse widths for Super STAR II compatibility.  
3. **STI debounce / sample rate** — how long must STI be low before self-test arms? Edge vs level?  
4. **DCL / serial PID path** on late EEC-IV — **partially resolved 2026-08-03** (see [technical-notes.md §14](./technical-notes.md), [tables.md](./tables.md) §13–16). Still open:  
   - Confirm PCM **pins 18/19** vs Cloud **DATA+/SCP** labels on US harness drawings.  
   - Catch-code list of DCL-capable bins (A9L typically no; which CBAZ\*/European/94–95 yes).  
   - OEM ICD / full PID dictionary beyond FDS/WDS RE map.  
   - Electrical deviations from RS-485 (bias/termination) — unanswered on babroval issue #1.  
5. **Knock threshold modulation on STO** (Cloud note) — which calibrations, pulse encoding?  
6. **VIP vs Self-Test connector** naming across F-series years — pin maps per chassis.

---

## 3. Strategy / ROM unknowns (emulator-critical)

1. **Self-test state machine entry points** in published strategies (GUFB, A9L, CBAZA, etc.).  
2. **DTC storage bitmap** layout in KAM (addresses, bit packing, freeze data if any).  
3. **ROM checksum algorithm** used for KOEO code 15/511 (community knows symptoms; need formal algorithm per strategy family).  
4. **Calibration scalars** for:  
   - KOEO sensor min/max windows  
   - Goose min ΔTP / ΔMAP / ΔRPM  
   - Cylinder balance percentages  
   - Continuous warm-up erase count  
5. **Whether all SFI strategies** implement multi-level cylinder balance as Ford text describes.  
6. **HLOS vs hardware LOS** — single path or distinct? Service “no DTCs in HLOS” vs Cloud LOS forcing STO ON.  
7. **Tasker interaction** — can self-test starve fuel/spark tasks? Priority of STO HSO commands.

---

## 4. Procedure / service literature gaps

1. Obtain **full PCED** Self-Test + Pinpoint index for at least one high-interest vehicle (1989–93 Mustang 5.0 A9L; 1994–96 F-series 5.0/5.8).  
2. **Computed timing check** exact steps and pass criteria.  
3. **Diesel 7.3 IDI** EEC-IV self-test special cases beyond WOT-hold note.  
4. **Continental message center** and **TCIL-as-MIL** diesel paths — secondary but useful for connector variants.  
5. Official **STAR / Super STAR II** button sequences for wiggle and output state (vs jumper equivalents).

---

## 5. Failure-mode research gaps

1. Catalog Ford **TSBs** for false codes, capacitor-related PCM failures, STI corrosion patterns.  
2. Document **aftermarket chip / emulator** interactions that break self-test (twEECer, Moates, etc.) — link [../07-tools-and-community/](../07-tools-and-community/).  
3. **No-code driveability** trees (OEM “codes not present” pinpoint) — only fragments found (grandmarq PDF).

---

## 6. Emulator validation experiments (proposed)

| # | Experiment | Pass criterion |
|---|------------|----------------|
| E1 | KOEO pass with nominal ADC plant | STO emits 11/111 only (hard section) |
| E2 | Open SIG path on TPS | Expect TP high/low code class |
| E3 | Force Continuous bit, KOEO | Separator + Continuous block |
| E4 | Drop STI mid-output | Continuous cleared; adapts retained |
| E5 | Drop KAPWR | After restore, KAM interrupt Continuous code |
| E6 | KOER ID | Pulse count = cyl/2 |
| E7 | Skip goose when prompted | 77/538 class |
| E8 | SFI cylinder balance | Injector cut sequence + 90/cyl codes |
| E9 | Fast codes present | High-rate burst before slow; tools decode match |
| E10 | Checksum corrupt ROM | 15/511 without false other hard codes |

---

## 7. Search attempts already made (this pass)

Web queries included (non-exhaustive): KOEO/KOER/STI/STO/STAR; Continuous Memory; KAM clear; FMEM/HLOS; cylinder balance; Voltage Sense Network; 2- and 3-digit code lists; eectuning self-test; adaptive fuel; Quick Test PCED; Super STAR II; site-specific broncodata/bronco/ranger/ford-trucks.

**Still weak after search:** cycle-accurate STO waveforms; named-BIN self-test disassembly; full OEM PCED PDFs free of paywall/scanned completeness.

---

## 8. DCL mining pass (2026-08-03)

### Queries used

- `babroval ford-eec-iv-diagnostic DCL`
- `Ford EEC-IV DCL protocol baud PID data stream`
- `site:eectuning.org DCL OR "data communication" OR PID stream EEC-IV`
- `github babroval ford-eec-iv-diagnostic EECIVParameters`
- `Ford DCL CART RS-485 pins 18 19 EEC-IV protocol`
- `"DCL" OR "CART" Ford diagnostic protocol 2400 baud Mondeo OR Scorpio OR "EEC-IV"`
- `Ford EEC-IV pin 18 pin 19 DATA+ DATA- DCL`
- Local: `pdftotext` on `10-sources/pdfs/DCL_communication_map.pdf`
- Opened: babroval README + `ParameterServiceImpl.java` + `StartController.java` + `EEC-IV_asm`; doncreat0r `Diag324.c` + `tables.h`; FCOM Mondeo DCL/CART page; Corral live-data thread; eectuning serial-chip notes

### Resolved into notes

- Physical RS-485-class half-duplex; 2400 8N2 wakeup; Go CART; multi-baud CART; VP word encoding; cmd tokens A–R; default PID list; FAULTS/KOEO/DATA families from map PDF; babroval 17 live parameters + decode pointers.

### Still UNKNOWN after this pass

- OEM DCL ICD; definitive US pinout for DATA pair; complete PID dictionary; which production catch codes implement DCL; scope capture of idle bus vs command traffic on a known module.
