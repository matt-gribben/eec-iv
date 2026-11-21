# EEC-IV Diagnostics — Open Questions

**Last updated:** 2026-11-21 (§2, §3 and §8 updated from DCL part 2, [dcl-research/resolved/](./dcl-research/resolved/README.md), and the A9L self-test trace, [`../05-hardware-io/hsi-sti-sto.md`](../05-hardware-io/hsi-sti-sto.md)); 2026-11-20 (DCL: §2 item 4 and §8 updated from [dcl-research/](./dcl-research/README.md))  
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
2. **Fast-code bit timing** — service says ~100× slow. **FACT for A9L from the ROM:** 5 ms fast cell, 0.5 s slow ([`../05-hardware-io/hsi-sti-sto.md`](../05-hardware-io/hsi-sti-sto.md) §4.6); other strategies not traced yet. A scope capture on a module is still missing.  
3. **STI debounce / sample rate** — how long must STI be low before self-test arms? Edge vs level? **FACT for A9L:** level, read through 0x0B bit 3; no debounce for KOEO; KOER needs Tsstil ≥ 8 (1 s) ([`../05-hardware-io/hsi-sti-sto.md`](../05-hardware-io/hsi-sti-sto.md) §4.2). Other strategies not traced yet.  
4. **DCL / serial PID path** on late EEC-IV — **partially resolved 2026-08-03** (see [technical-notes.md §14](./technical-notes.md), [tables.md](./tables.md) §13–16). Still open:  
   - Confirm PCM **pins 18/19** vs Cloud **DATA+/SCP** labels on US harness drawings.  
   - ~~Catch-code list of DCL-capable bins (A9L typically no; which CBAZ\*/European/94–95 yes).~~ **Answered 2026-11-20 for the public corpus** ([dcl-research/dcl-by-strategy.md](./dcl-research/dcl-by-strategy.md), [tables.md §17.4](./tables.md)):
     - FACT: A9L no (all 10 images; no CART code, external interrupt never enabled).
     - FACT: CBAZ\* yes, switched on (9600-baud design).
     - FACT: European: GHAJ0/ANTI (Escort RS Cosworth) yes, switched on; aa.bin (1985 Granada) no. No Sierra, Scorpio, Mondeo or BOA image exists in the corpus, so those stay UNKNOWN.
     - FACT: 94-95: yes where the year is known (CBAZA, CZAW0, VEX1, ANY1), but the 1990 and 1991 Rangers (M0M2, X1L) are already switched on and the 87-88 Mustang SD (LUX0/DC) has the code switched off. INFERENCE: DCL follows the strategy family and module hardware, not the year.
     - FACT: overall 63 images (29 strategies) by the scan rule, 64 (30) counting P3M; 57 images (27 strategies) switched on.
     - Still UNKNOWN: whether a given module has the CART chip, transceiver and DCL pins fitted (the scan sees only ROM and calibration).
   - OEM ICD / full PID dictionary beyond FDS/WDS RE map. **2026-11-20:** the 17 command codes and the PID table layout (3 bytes per PID: RAM address, flags) are now read from the ROMs ([dcl-research/cart-register-map.md](./dcl-research/cart-register-map.md) §7); the PID-to-RAM mapping can be read per strategy, but the names of most PIDs still come from FDS/WDS RE. No OEM ICD. **2026-11-21:** X1L's 36 and ZA0's 57 PIDs have what each one is, with units and scales, from the code ([dcl-research/resolved/pids.md](./dcl-research/resolved/pids.md)); Ford's names stay INFERENCE.  
   - Electrical deviations from RS-485 (bias/termination) — unanswered on babroval issue #1.  
   - **New 2026-11-20 (INFERENCE, not measured):** the CART INT pin drives the 8061 external interrupt. The CCR byte lane (a word store to 0928 puts its high byte on the CCR at 0929) is FACT from HWREF Figure 16-7 note 2 ([cart-register-map.md](./dcl-research/cart-register-map.md) §14.7), not measured.  
5. **Knock threshold modulation on STO** (Cloud note) — which calibrations, pulse encoding?  
6. **VIP vs Self-Test connector** naming across F-series years — pin maps per chassis.

---

## 3. Strategy / ROM unknowns (emulator-critical)

1. **Self-test state machine entry points** in published strategies (GUFB, A9L, CBAZA, etc.). **Traced:** A9L ([`../05-hardware-io/hsi-sti-sto.md`](../05-hardware-io/hsi-sti-sto.md) §4); X1L and CBAZA ZA0 step tables, test flags and code lists ([`emulator/docs/plans/dcl.md`](../../emulator/docs/plans/dcl.md) §4). Others not traced yet.  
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

### Update 2026-11-20 (ROM scan, [dcl-research/](./dcl-research/README.md))

**Now answered:**
- **Which catch codes implement DCL**, for the 113 public EEC-IV images: see §2 item 4 and [tables.md §17.4](./tables.md). FACT.
- **The VP word rule** is Ford's (HWREF §16-7: N3 = A ⊕ N0 ⊕ N1 ⊕ N2). FACT.
- **UART framing** (8 data bits, 2 stop bits) and the CART baud rates (2400-19200 from CCR bits 0-1) are in HWREF §16-4.1 and Table 16-4. FACT.
- **The CART register map as used by the strategies**, the frame/block layout, the 17-entry command table and the meaning of doncreat0r's Q and R tokens: [dcl-research/cart-register-map.md](./dcl-research/cart-register-map.md), [tables.md §17](./tables.md). FACT from code, with INFERENCE where labelled.

**Still UNKNOWN:**
- OEM DCL ICD; definitive US pinout for the DATA pair; electrical deviations from RS-485.
- Ford's names for most PIDs (the ROM gives the RAM address per PID, not the name; X1L and ZA0 PIDs are identified from the code in [dcl-research/resolved/pids.md](./dcl-research/resolved/pids.md)).
- ~~Most bits of the DCL error word; command 46; why the frame-1 enable value is 0x0FFF; how the link recovers after command 0x80.~~ Settled 2026-11-21 by DCL part 2 ([dcl-research/resolved/commands.md](./dcl-research/resolved/commands.md)). Bit 0 of the DCL calibration byte: decided by the ROM, not traced yet.
- DCL in the BOA (1GAA/1GAB/BABY) and the Mondeo: no image.
- Hardware: whether the CART INT pin drives the 8061 external interrupt (INFERENCE; the CCR byte lane is FACT from HWREF, not measured); a scope capture of a real module.
