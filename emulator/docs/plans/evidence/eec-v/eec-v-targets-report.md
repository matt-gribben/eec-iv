# EEC-V targets (Scorpio Cosworth BOB, Mondeo 2.5 V6) and the vehicle I/O beyond the 8065

Date 2026-11-19. Repo root `/Users/matthew/Development/Personal/EEC-IV-Stuff`. It was only read; nothing in it was edited. Repo paths below are relative to that root.

Scratch root: `/private/tmp/claude-501/-Users-matthew-Development-Personal/2885fd0b-b2a1-44ca-bb0d-be4f7d167239/scratchpad/`, called `SCRATCH/` below. It holds:
- `SCRATCH/eec-v/` (this report, `hwref.txt`);
- `SCRATCH/eec-v/dl1/` (Scorpio PATS PDF);
- `SCRATCH/eec-v/dl2/` (raw fordscorpio pages);
- `SCRATCH/eec-v/dl3/` (104-pin charts);
- `SCRATCH/engine-physics/` (the parallel engine-physics session's files).

Labels:
- **FACT**: a source quote, `file:line`, PDF page or command output. For web pages, FACT means a quote from the raw page text, fetched with curl and HTML-stripped.
- **Web summary**: a WebFetch or WebSearch model summary.
- **INFERENCE** and **UNKNOWN**: as usual.

The "Minimum model" column and §3.2 are design proposals, so they are INFERENCE throughout.

**Caveat for all of section 3:** no EEC-V ROM has ever been executed in this emulator (README: M8 8065 = ⬜, `tables.rs` "EEC-V images are not supported"). Every verdict below of the form "the strategy refuses to start / limps / sets codes" is therefore **INFERENCE** from Ford service literature and the A9L behaviour. None of it is observed.

---

## 0. Summary

1. **BOB is EEC-V, and it still uses an external EDIS-6.**
   - **Generation, FACT:** fordscorpio says of the 95-on BOB: "The new extended EEC V engine management system with sequential multipoint fuel injection was fitted".
   - **Ignition, FACT** (raw page text, curl of fordscorpio pcmupdate.htm): a dealer WDS printout of a 2.9 V6 24V automatic with "(PATS): Equipped" shows "Ignition: External (EDIS) module". It also shows "Strategy: ABAR0 Filename: ABAR0AC Module ID Number: 0X018B Module Part Number: 95GBHD", reflashed to "Part Number: 95GB-12A650-HG Filename: ABAT0VX". The new strategy name is not printed; "ABAT0" is INFERENCE from the filename.
   - **Consequence:** `ignition-edis.md` carries over to BOB almost unchanged. The PCM does **not** read the 36-1 wheel directly on BOB.
2. **The Mondeo hunch conflicts with what was found.** For the Mk1 V6 (1993/94 to 08/1996), every source fetched points to **EEC-IV with EDIS-6**:
   - a FCOM page names a "1993 Mondeo 2.5i" on "Ford EEC-IV system" over DCL/CART (web summary);
   - fordbook says EEC-IV 3-digit codes cover "models manufactured before 08.1996";
   - the corpus MSnS source says EDIS-6 "up to 1995ish Mondeo V6".

   EEC-V for the Mk2 (08/1996 on) is **INFERENCE**. Whether the Mk2 V6 keeps an external EDIS is **UNKNOWN**. Which car the user's "Mondeo example" refers to decides which emulator it needs. That example is the Mondeo-strategy-on-BOA case in the engine-physics scratch (`strategy-on-foreign-engine.md` §4).
3. **PATS is the only EEC-V-era feature that can stop the engine outright.**
   - **What is FACT** (Ford Scorpio '95 manual 33-03, 11/97, extracted text): a separate PATS control module, and with a wrong key "the engine will not crank".
   - **Also FACT** (raw text, fordscorpio 24vlooms): the 24V loom has separate pin numbers "for vehicles not equipped with PATS".
   - **INFERENCE** from that pin table: non-PATS BOB PCMs exist.
   - **What is UNKNOWN:** the link between the PATS module and the PCM (wire and protocol). The obvious route, the EEC Bus Controller, is **missing from the corpus manual**: HWREF PDF p.441, "Chapters 18 (EEC Bus Controller) … are currently unavailable".
4. **Everything else degrades rather than refuses** (INFERENCE): OBD monitors, the auto transmission, the network and EGR set codes or a failsafe, and the engine keeps running. The minimum plant is listed in §3.
5. **New companion hardware, below the vehicle level:**
   - the 81C65/81C66 **DUCE** (0x0940-0x097F);
   - its **HLOS count register**, which acts as a second watchdog (FACT, HWREF p.410);
   - the CART/EBC window (0x0900-0x093F).

   Both windows fall inside today's `EXT_IO` range 0x0900-0x09FF (`emulator/src/bus.rs:15`). That range is plain RAM: writes land and read back. An optional per-address input-port override replaces the read value (`bus.rs:26-27`, `bus.rs:93-97`, `write8` at `bus.rs:120-128`). What is missing is the peripherals' **side effects**: the HLOS countdown, PWM outputs, and EBC status bits. A strategy that polls a "transmit done" bit would read back only what it last wrote, and could wait forever (INFERENCE).

---

## 1. Scorpio Cosworth BOB (1995-98, 2.9 24V)

### 1.1 Identity and catch codes

| Item | Finding | Label |
|---|---|---|
| Engine code | BOA (Granada Mk3) → BOB on the "95-on Scorpio"; BOB 206 bhp at 6,000 rpm, 207 lb ft at 4,250. Adds EGR, variable resonance inlet, simplex chains | Web summary of [fordscorpio 24valve](https://fordscorpio.co.uk/24valve.htm) |
| Generation | "The new engine code is BOB. The new extended EEC V engine management system with sequential multipoint fuel injection was fitted, while a second catalyst, one for each bank of cylinders, i[s fitted]". The PCM also controls the auto gearbox ("line pressure in the gearbox, selects the gear ratio and reduces torque while changing up"). 24vlooms: "The 24V Cosworth engine uses the same Powertrain Control Module (PCM (EEC-V)) as the 16V engines" | FACT for the 24valve and 24vlooms quotes (raw text, `SCRATCH/eec-v/dl2/`). Gearbox quote: web summary |
| Strategy / part (one car) | Strategy ABAR0 (file ABAR0AC) / 95GBHD, reflashed to file ABAT0VX / 95GB-12A650-HG; Module ID 0X018B; car: 2.9 V6 24V, "(PATS): Equipped", automatic, "External (EDIS) module" | FACT (raw text of [fordscorpio pcmupdate](https://fordscorpio.co.uk/pcmupdate.htm), fetched with curl to `SCRATCH/eec-v/dl2/`) |
| Catch code **EXIT** | Corpus claim only: `research/09-calibrations/README.md:60`, `comparison.md:79`, sourced to a fordscorpio forum thread (`1GAA/sources.md:28`, S9). Not re-verified: no fetched page this session mentions EXIT | Corpus claim, not re-verified |
| Catch code **AMOK** | The corpus calls it "EEC-V 2.9 24V" (`README.md:61`), sourced to a Garrett Tuning listing titled "93GB-12A650-AA-1999-granada-scorpio-2-9l-v6-24v … amok" (`BABY/sources.md:32`). A **93GB** prefix is a 1993 design-year part, which fits a late BOA EEC-IV better than a 1999 EEC-V. **CONFLICT**: do not treat AMOK as BOB until a label photo or dump settles it | FACT (URL text) / INFERENCE (prefix reading) |
| Public dump | No public image carries these names: `grep -i -E 'ABAR|ABAT|EXIT|AMOK'` over `research/09-calibrations/roms/public/catalog.tsv` and `skipped.tsv` returns nothing (FACT). The 39 EEC-V images are dantob NGIC9 (an Australian repo), eecanalyzer CCAQA/CDAN4/CDAN6/CQAB1, and mercury64 RZASA. Whether any of these is European was not checked | FACT (grep) / UNKNOWN (markets) |
| Connector | 24vlooms: "Pins 24, 51, 77 and 103 of the PCM (A147) are connected to [ground]". A pin 103 means the 104-pin EEC-V connector, not the EMA-100's 60-pin | FACT (raw text) / INFERENCE (104-pin) |

### 1.2 Ignition

- **FACT** (raw text, fordscorpio 24vlooms):
  - "The DIS module (A23) controls the ignition coil (T1) and the crankshaft position sensor (B43) and is connected to pins 23, 48, 49, and 50 of the PCM (A147)";
  - "The signal from pin 50 is used to detect intermittent ignition system faults";
  - "Pin 49 receives a Profile Ignition Pickup (PIP) value which is used by the PCM (A147) to determine the crankshaft position. The PCM (A147) also uses the PIP-signal to control gear shifting times".

  So the CKP goes to the DIS module, PIP comes from it into PCM pin 49, and pin 50 is IDM-like. Pins 23 and 48 are probably SAW and a return (INFERENCE). The phrase "In the 24V the ignition coil is built into the EDIS" is a web summary only.
- **FACT** (raw text of [fordscorpio eecv](https://fordscorpio.co.uk/eecv.htm)): "Although some Ford models have the EI module built into the PCM, on the 24 valve the EI is mounted on the offside wing behind the headlamp." The PCM "sends it to the EI module in what is known as a Spark Advanced Word (SAW) signal". "If for some reason a SAW signal is not received, the EI module uses the data last stored, but if **five** SAW signals are missed … the trailing edge of the PIP signal is then used to trigger the ignition, giving a fixed timing of **10° BTDC**", and normal timing returns "after **three** successive SAW signals". This bears on `ignition-edis.md` in three ways:
  - **LOS entry count:** a second source for the E2 default of 5 ([DAI]). `research/05-hardware-io/edis*` cites no fordscorpio page (grep), so the two are independent.
  - **Recovery count:** a value of 3, which the plan does not yet have.
  - **The PIP edge:** a data point for the open "which crank angle the PIP edge marks" question, since LOS fires on the PIP *trailing* edge at 10° BTDC. It is a single enthusiast source, so this does not resolve the question.

### 1.3 Sensors and actuators

| Item | Detail | Label |
|---|---|---|
| CMP | "The camshaft position sensor (B41) provides the PCM (A147), pin 76, with a reference point for the number 1 cylinder, which is necessary to ensure the correct sequence of injector opening" | FACT (raw 24vlooms) |
| Fuel pump | "controlled by pin 80 (pin 54 with passive anti-theft system (PATS)) … Pin 40 of the PCM (A147) is used as a fuel pump monitor input" | FACT (raw 24vlooms) |
| Injectors | "(pins 75, 101, 74, 100, 73 and 99 or pins 70, 96, 20, 95, 93 and 94 with passive anti-theft system (PATS)) controls the six fuel injectors continuously and individually" | FACT (raw 24vlooms) |
| Transmission | "The transmission hardware unit (A40) consists of the Transmission Speed Sensor (TSS), the Transmission Oil Temperature (TOT) sensor and five solenoids", driven by "pins 1, 53, 54 (pins 72 and 80 with … PATS)" | FACT (raw 24vlooms) |
| Other | Brake switch "pin 92"; DLC "Pins 13, 15 and 16"; KAM supply "pin 55" | FACT (raw 24vlooms) |
| Other, not seen in raw text | MAF (hot wire); PSP pin 31; ISC valve pin 83, so the throttle is cable driven; HO2S: "two sensors … one before and one after the catalyst" on 1996-standard EEC-V | Web summary (eecv, 24vlooms) |
| Count of HO2S on BOB | Four is an INFERENCE from two catalysts plus pre/post sensors | UNKNOWN |

### 1.4 OBD

- **Web summary** ([fordscorpio eecv](https://fordscorpio.co.uk/eecv.htm), [obdindetail](https://fordscorpio.co.uk/obdindetail.htm)):
  - the module is "built in line with the 1996 standards for OBD II";
  - monitors listed for the Scorpio: MISFIRE, CCM, FUEL, CATALYST, then EGR, HO2S and EVAP;
  - FACT (raw text): "The EECV has fully implemented the OBDII diagnosis system (although there is no MIL or Check Engine light)"; and (web summary of obdindetail) "the EOBD was not enacted during the model production";
  - service tools are WDS and Vehicle Explorer on an OBD lead.
- **Protocol: INFERENCE, SCP (J1850 PWM).**
  - BOB's PCM uses pins 13, 15 and 16 for the DLC.
  - On a US 104-pin EEC-V PCM (1997 F-150 4.6, late production) the chart reads "13 PPL Data Link FEPS … 15 PNK/LT BLU Data Link (-) 16 TAN/ORG Data Link (+)" (FACT, raw text of [troubleshootmyvehicle](https://troubleshootmyvehicle.com/ford/4600-5400/pcm-pin-out-chart), `SCRATCH/eec-v/dl3/`). Same pin numbers and roles as BOB's DLC pins, so: SCP+ and SCP− plus the flash-programming line (INFERENCE that the Scorpio uses the same assignment).
  - The Scorpio '95 manual says the alarm module transmits faults "via the Standard Company Protocol (SCP) or IS0 9141" (FACT, pdftotext of [antitheftdesc.pdf](https://fordscorpio.co.uk/manual/electrical/antitheft/antitheftdesc.pdf) p.33-03-1), so both buses existed on the car.

### 1.5 PATS (immobiliser)

FACT (pdftotext of the Ford "Scorpio '95" manual section 33-03, dated 11/97):

> "The PATS is fully passive in operation … operated by a miniature transponder within the key body, which communicates with the module via a transceiver mounted around the ignition switch lock barrel."

> "The code reading is carried out when the key … is turned from position '0' to position 'I'. If the control module receives the correct coded signal the engine will start. Should the code received not be recognised the engine will not crank as the PATS is still armed and the engine is still immobilised."

> "Up to 98 MY, three keys … Up to a maximum of sixteen keys … From 98 MY onwards, only two keys … Up to a maximum of eight keys"

> "If the engine can not be started (disabled by the PATS) the LED will flash fast for one minute followed by the PATS fault code ten times."

- **Other evidence:**
  - **Pin maps:** PATS and non-PATS PCMs have different ones. FACT, raw 24vlooms: "Note, numbers in square brackets indicate connections for vehicles not equipped with PATS". The injector, fuel pump and transmission pins in §1.3 all move. INFERENCE: non-PATS BOB PCMs (a different hardware or pin variant) were built.
  - **Engine and starter:** fordscorpio says "When the ignition key is not present, PATS disables all of the EEC V engine management, and on some models the starter as well" (FACT, raw [fordscorpio pats](https://fordscorpio.co.uk/pats.htm)).
  - **Link fault:** the same page's flash-code table includes "1:6 Faulty link between PATS module and EECV" (FACT, raw).
- **INFERENCE:** the key counts (16 with a red master before 98MY, 8 after) match the US "Type A, then Type B" pattern on [therangerstation](https://www.therangerstation.com/tech/understanding-the-ford-pats-passive-anti-theft-system/).
  - **Type A** is a standalone module that sends the validation result over SCP. The PCM runs pump and injectors for about 1 s of cranking, and the validation must arrive in that window.
  - **Type B** needs "proper PATS-PCM initialization" (a stored PCM ID).
  - Applying the US type scheme to a European Scorpio is an **INFERENCE**. It is not documented.
- **UNKNOWN:** the BOB PATS-to-PCM wire, the message, and whether a 98MY car pairs IDs with the PCM.

---

## 2. Mondeo 2.5 V6 (Duratec 25 "SEA", 1994-2000)

| Question | Finding | Label |
|---|---|---|
| EEC generation, Mk1 | **EEC-IV.** obdtester: "1993 Mondeo 2.5i … using Ford EEC-IV system", protocol "DCL/CART" ([page](http://www.obdtester.com/videos/fcom_dcl_cart_eec_iv_diagnostics); corpus `06-diagnostics/sources.md:40`, S20). fordbook: EEC-IV (3-digit codes) for "models manufactured before 08.1996", with a triangular 3-pin connector ([fordbook](https://www.fordbook.ru/en/mondeo/1/engine/fuel/diagnosis-of-fuel-injection-system)) | Web summary (quoted phrases as returned by WebFetch, not re-read raw). **Date doubtful:** [motor-car.net](https://www.motor-car.net/ford-engines/item/13809-ford-duratec-v6-versions) says the 2.5 V6 first appeared in the 1994 Mondeo, while parts catalogues list SEA from 02.1993. "1993" may be the model designation |
| EEC generation, Mk2 (08/96-2000) | EEC-V | INFERENCE: fordbook groups "later models" with "EC-IV and EC-V" and a connector under the steering column. The US 1995 Contour wiki says EEC-V for OBD-II; that is secondary and conflicts with forum records |
| Ignition, Mk1 | EDIS-6, external module. Corpus `research/10-sources/edis/msns-findedis-euro.txt:6`: "EDIS6 module up to 1995ish Mondeo V6 automatic … Ford/Cosworth Granada Scorpio 24v V6 … 90GB-12K072-AB". Same file l.11: "The V6 Mondeo has a 6 post coil" | FACT (corpus source quote) |
| Ignition, Mk2 | UNKNOWN. Wikipedia says the EDIS "was incorporated into the EEC-V ECU, so there is no external module" only for the 1995-2001 4-cylinder Ranger/B-series | FACT for Ranger only; Mondeo V6 UNKNOWN |
| PATS | **Present on Mk1 EEC-IV Mondeos from about 1995.** An Autodata pin table for the Mondeo ('93) 1.8 RKA, 1993-96 (in the engine-physics session's scratch, `SCRATCH/engine-physics/dl-mondeo/flat.txt`; its download URL is not recorded there) lists "with PATS / without PATS" pin variants, PATS on PCM pins 5, 38 and 41, "Starter motor relay - MT, with PATS 32", and DLC pins "MT, with PATS 1995/1996". That is a 1.8, not the V6 | FACT (file text) for the 1.8; V6 INFERENCE |
| Sensor set (Mk1 1.8, as a family proxy) | CKP, CMP, ECT, IAT, MAF, TP, single HO2S, EGR backpressure transducer, PSP, BPP, VSS, octane plug; AT adds TR (resistive ladder: P 4.5 V … 1 0.7 V), TFT, valve block | FACT for 1.8 (same file); V6 INFERENCE |
| Catch codes / strategies | None found. `catalog.tsv` has no Mondeo, Contour or Duratec (FACT, grep; also `strategy-on-foreign-engine.md:38`) | FACT / UNKNOWN |

**Consequence for "the Mondeo example".**
- **If it is a Mk1 (pre-08/96) V6 image:** it is 8061 or 8061-class EEC-IV with EDIS-6. It needs no 8065 work, but possibly PATS (1995-96) and DCL/CART.
- **If it is a Mk2:** it is EEC-V and needs everything in §3.
- **To resolve it:** read the image size (56 KB vs 112/256 KB) and look at the reset stub, or read the module's part prefix (9xBB/9xGB) and catch code.
- **Corpus lines this touches:**
  - `research/05-hardware-io/edis.md:10` ("the Mondeo V6" on EDIS, EEC-IV list);
  - `06-diagnostics/sources.md:40` (S20 FCOM, EEC-IV);
  - `SCRATCH/engine-physics/strategy-on-foreign-engine.md:39`, "EEC-IV is only INFERENCE". That line is now better supported for Mk1 and still open for Mk2.
- **For the engine-physics hardware files** (`SCRATCH/engine-physics/hardware-scorpio-boa-ema100.toml` schema "hardware/1"), a BOB EEC-V file would add these sections:
  - `module` = EEC-V, strategy ABAR0;
  - `[pats]` (fitted, link kind, enable address);
  - `[cmp]`;
  - `[ego]` count 4 with pre/post roles;
  - `[egr]` fitted = true, with the feedback kind;
  - `[transmission]` (TSS, TOT, 5 solenoids, TR);
  - `[intake]` variable resonance;
  - `[network]` (SCP).

  The `[ignition]` block stays EDIS-6 (INFERENCE).

---

## 3. Generic EEC-V vehicle I/O and what the emulator needs

### 3.0 Under everything: 8065 and its companion chips

| Item | Fact | Emulator today | Minimum |
|---|---|---|---|
| CPU | 8065 banking, ROMBANK, 40 IRQs, RETEI, ASP, 30-slot HSO (`research/02-processors/8065/emulator-deltas.md` P0/P1) | 64 KiB flat map (`bus.rs:19`); `load_rom` maps ≤ 56 KB at 0x2000 (`bus.rs:57-65`); identity and tables are 8061-only | M8 as the deltas list; the corpus test programs `test-programs/sfr-0x100` are selectable 8061/8065 at 0x2204, with real P3M/VILE logs |
| Peripheral windows | 81C65 RAM/CART/DUCE and 81C66 RAM/EBC/DUCE memory-map figure, OCR as normalised: "0900-093F (CART Addresses); 0940-097F (DUCE)", "0900-093F (EBC Addresses); 0940-097F (DUCE)", with alternative masks 0F00-0F3F / 0F40-0F7F. HWREF early memory-map figure, `SCRATCH/eec-v/hwref.txt` l.1138-1147 (PDF page not computed; OCR digits normalised). The same split is in Ch.15's address table (l.19889-19899, PDF p.327 area) | `EXT_IO` 0x0900-0x09FF is plain RAM with optional read-only input-port overrides (`bus.rs:15`, `bus.rs:26-27`, `bus.rs:93-97`, `bus.rs:120-128`). README behaviour 5: CBAZA writes `[R54+21]` with R54 = 0x0940, i.e. 0x0961, inside Ford's DUCE range (FACT for the address; that the CBAZA module carries a DUCE is INFERENCE) | Per-image peripheral map with side effects (below); log accesses to unmodelled registers |
| DUCE / HLOS | "The HLOS/DUCE circuit has a HLOS count register which acts as a watchdog timer to default the circuits to the HLOS mode In case software fails to write to the HLOS count register within the HLOS count timeout period" (FACT, HWREF PDF p.410, hwref.txt l.24354). In HLOS mode the chip drives "HLOS ISC" and "HLOS INJ PW", the latter timed from the PIP rising edge (hwref.txt l.23838-23899, Ch.17). The DUCE is "a pulse width generator with eight individually programmable … PWM output channels", plus VFS serial outputs (for EPC-type solenoids) and OVRVTG (HWREF p.327) | None | Accept writes; count down the HLOS register; raise "HLOS" as a fault state when software stops writing. That gives a "module dead" limp mode for `faults.md` for free. Treat the DUCE PWM channels as outputs in the plant profile |
| EBC (SCP controller) | "enables the EEC-IV processor to directly interface to and communicate over the Standard Corporate Protocol (SCP)" (HWREF p.298). Register map: **absent**. HWREF p.441: "Chapters 18 (EEC Bus Controller), 19 (FX-61 MBus Interface), and 20 … are currently unavailable" | None | A stub that accepts transmits and never receives, until the register map is reverse-engineered from strategy code (UNKNOWN) |

### 3.1 Vehicle features: effect on running the strategy and the minimum model

| Feature | On BOB? On Mondeo? | Effect if not modelled (all INFERENCE unless marked) | Minimum model | Plan it belongs in |
|---|---|---|---|---|
| **PATS** | BOB: yes on PATS cars; non-PATS pin variants exist (FACT §1.5), so non-PATS PCMs probably do (INFERENCE). Mondeo: from about 1995, even on EEC-IV (FACT for 1.8, §2) | **Hard stop.** With no valid enable, expect no injector pulses (and on Mk1 Mondeo the PCM also holds the starter relay, which the "Starter motor relay … with PATS" pin suggests). US Type A literature says injectors and pump run about 1 s of cranking, then cut. A P1260-class code and the fast-flashing LED. PATS cannot stop an engine that is already running ("PATS cannot cause a running vehicle to stall", Ranger Station, web summary of a US source) | Four routes, cheapest first. (a) **Use a non-PATS calibration or hardware variant** if one exists for the target. (b) **Poke the strategy's PATS-OK state** at runtime: find it with the workbench, using an A/B run where injectors stop while PIP is present. Record it in the `[plant]` profile. (c) **Calibration flag:** the VID block holds a PATS field on 2- and 4-bank tunes (`research/01-eec-iv-system/strategy-vs-calibration.md:103`). Whether it disables the check is INFERENCE. (d) **Emulate the PATS module message.** This needs the link: SCP via EBC (no register map), or a dedicated line into an HSI or CART (Mondeo PCM pins 5/38/41 suggest a dedicated wire on EEC-IV). UNKNOWN for both. Type B/C PCM-ID pairing would need the secret from KAM or EEPROM | `ignition-switch.md` §1.1 and §3.1: the starter path must be able to go **through a PCM- or PATS-controlled starter relay** and not straight from START. §3.9 already lists "starter dead or slow" as a fault hook, and PATS inhibit is a new cause of it. Add a `pats` input (valid key / none / wrong) to the power layer; its LED belongs on the phase strip. `faults.md`: "PATS link open" as a wiring fault. `definition-workbench.md`: PATS state address in `[plant]` |
| **OBD scan session** (SCP J1850 PWM; ISO 9141 on some modules) | BOB: SCP likely (INFERENCE §1.4), no MIL. Mondeo Mk1: DCL/CART instead | **None on running.** The strategy runs with no tool attached. Missing network partners (cluster, PATS, ABS) can set U-codes and may drop torque-reduction or transmission functions. That depends on the strategy and is UNKNOWN | Phase 1: read DTCs, freeze frame and PIDs **straight from RAM/KAM** through the session, as `sto.rs` does for STO today. Needs the DTC table address per strategy (workbench). Phase 2: an EBC model plus a J1850 PWM frame layer (41.6 kbit/s is the standard J1850 PWM rate; that figure is not sourced in this session), with headers and mode 01/03/04/09 requests, so a real tool or `eec-bench` command can talk. Blocked on the EBC register map | `definition-workbench.md` (DTC table and PID map as ledger entries); `faults.md` §1.2 (A9L code mechanics: on EEC-V the codes become P-codes, not 2-digit; whether a KAM bit-to-code table survives is UNKNOWN) |
| **Misfire monitor** (crank acceleration) | BOB: yes (Scorpio monitor list, web summary). Measured on PIP intervals (INFERENCE: the PCM's only crank input is PIP on pin 49, FACT §1.2) | With the sim's perfectly even PIP, **no misfire is detected and nothing is set**. Ford requires a learned **profile correction** (three 60-40 mph closed-throttle decels) before the monitor runs, and some strategies set P0315 if it cannot be learned ([Snap-on](https://www.snapon.com/Diagnostics/US/KB/Ford-Misfire-Monitor-Neutral-Profile-Correction.htm), [motor.com](https://www.motor.com/magazine-summary/diagnosing-maddening-misfires-may-2000/), web summaries). A decel routine would learn a unity profile | PIP edge times carry **per-cylinder torque**: each expansion stroke's torque modulates the crank speed of its 120° segment (6 cylinders), so a dead coil or lean cylinder slows its segment. Optional tooth-spacing error to exercise profile learning | Engine-physics design (per-cylinder torque into crank angle); `ignition-edis.md` E1 crank-angle scheduler (edge times from continuous crank angle, which is already planned) and E2 "coil n open"; `faults.md` §2.7 `Component(Coil(n))` becomes the misfire stimulus |
| **CKP read directly by the PCM, PCM-driven coils** | BOB: **no**, external EDIS (FACT §1.2). Mondeo Mk2 V6: UNKNOWN | If an image expects it and gets PIP only: no sync, no spark, no fuel | 36-1 tooth edges on the strategy's HSI line (35 × 6000/60 ≈ 3.5 kHz at 6000 rpm, about 290 µs between edges). INFERENCE: that is within the reach of the existing HSI FIFO model, but no test has checked it. CMP on another line; coil drivers as HSO channels; dwell ignored | `ignition-edis.md`: add a third `IgnitionKind::Integrated` that reuses the 36-1 wheel model and drops the EDIS SAW decode |
| **Downstream HEGO / catalyst monitor** | BOB: yes, two catalysts and pre/post HO2S (FACT that the fitment exists; count UNKNOWN) | A fixed downstream voltage most likely reads as a "good" catalyst (low switch ratio) or sets an HO2S "no activity" code. Heater circuits unmodelled → heater codes (P0135/P0141 class). No effect on running | Downstream λ = upstream λ through an oxygen-storage low-pass filter (switching ratio as a parameter for "efficiency"); heater loads as resistive loads whose current or voltage the PCM can see | Engine sim (exhaust model already has per-bank λ and delay); `faults.md` §1.4 load overlay for heater feedback |
| **EGR** (new on BOB) | BOB: yes (web summary, 24valve) | Codes if valve-position or DPFE feedback does not follow the command; EGR monitor fails; engine runs | EGR flow follows duty, feedback sensor (EVP or DPFE, UNKNOWN which) consistent with it; dilution term in torque and NOx not needed | Engine-physics |
| **EVAP** | BOB: monitor listed (web summary); hardware UNKNOWN. Mondeo 1.8: purge valve (FACT) | Purge monitor may want a flow or pressure response (US 1996 used a purge flow sensor; INFERENCE for Europe). Codes only | Purge solenoid as an output; a fuel-vapour term in λ when purging; flow sensor only if the strategy reads one | Engine-physics (λ disturbance); `definition-workbench.md` (discover any purge feedback input) |
| **Auto transmission** (PCM-controlled) | BOB: yes. FACT (24vlooms): TSS, TOT and "five solenoids"; the one documented car is automatic | **Failsafe gear and transmission codes** without TR, TSS/VSS, TOT and solenoid feedback. Shift torque reduction (spark retard) runs without effect. Engine runs | TR as a resistive ladder (the Mondeo values above as a template), TFT thermistor, output shaft speed into an HSI line, shift solenoids as on/off loads, EPC (likely a DUCE or VFS output) driving line pressure; a 4-speed with a torque-converter slip model | Engine-physics vehicle model (today a 5-speed manual) |
| **CMP / sequential injection** | BOB: CMP on pin 76 (FACT, §1.3) | Without CMP: no cylinder-1 identification, so batch fallback or a P0340-class code (INFERENCE) | Single CMP pulse per cycle on the profile's HSI line | `ignition-edis.md` E1 geometry and profile |
| **Variable resonance intake** | BOB: yes (web summary, 24valve) | None; an output with no feedback | Output on the profile; optional VE step at the switch RPM | Engine-physics |
| **Electronic throttle** | Neither: BOB has an ISC valve on pin 83 (web summary), the Mondeo 1.8 an IAC (FACT, Autodata file). Late EEC-V only | Not needed for these targets | — | — |
| **Returnless fuel** | Neither, INFERENCE: BOB has a pump relay and an FPM input (FACT §1.3), which says nothing directly about the return line | Not needed | Existing A9L FPM model | — |
| **Coil-on-plug** | Neither | Not needed | — | — |

### 3.2 What to build first for BOB (INFERENCE, ordered by what unblocks a run)

1. **M8 CPU and banked loader**, tested on the corpus 8065 test programs, then on a public 2-bank image.
2. **Peripheral side effects:** the HLOS countdown, DUCE PWM outputs, and CART/EBC status bits that do not just echo the last write. The registers are already plain RAM. Run the 39 public EEC-V images to a health verdict as M6 did for EEC-IV. That run shows which windows each strategy touches.
3. **EDIS-6 plant profile for BOB** (E4) plus a CMP line. Add the "3 good SAWs to recover" parameter.
4. **PATS:** route (a) or (b) above. Route (d) only if the BOB link turns out to be a simple line rather than SCP.
5. **Transmission inputs**, to avoid failsafe.
6. **Catalyst and EGR plant**, for clean code runs.
7. **SCP scan session.**

Nothing here can be validated without a BOB dump (ABAR0/ABAT0 family, 95GB-12A650-Hx). None is public (FACT §1.1).

---

## 4. Open items

1. EXIT as the BOB catch code: re-fetch the fordscorpio forum thread (corpus S9) or get a label photo.
2. AMOK: settle EEC-IV or EEC-V from the 93GB prefix conflict.
3. BOB PATS link: wire, protocol, and whether the 98MY PCMs pair IDs.
4. Mondeo Mk2 V6: EEC-V confirmation, external EDIS or integrated, catch codes.
5. EBC register map (HWREF Ch.18 never issued in the corpus scan). Reverse-engineer it from a public EEC-V strategy's accesses in 0x0900-0x093F / 0x0F00-0x0F3F once M8 runs.
6. Which output drives EPC on BOB: a DUCE PWM channel or VFS serial.

## Sources

**Local**
- `research/10-sources/8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf`, via pdftotext to `SCRATCH/eec-v/hwref.txt`: PDF pp.298, 327, 410 and 441, map at l.1138-1147.
- `emulator/src/bus.rs:15,19,26-27,57-65,93-97,120-128`.
- `emulator/README.md` (M8, behaviour 5).
- `research/02-processors/8065/emulator-deltas.md`.
- `research/01-eec-iv-system/strategy-vs-calibration.md:103`.
- `research/09-calibrations/{README.md:60-61, comparison.md:79-80, BABY/sources.md:32, 1GAA/sources.md:28}`.
- `research/10-sources/edis/msns-findedis-euro.txt:6,11`.
- `research/06-diagnostics/sources.md:40`.
- `roms/public/catalog.tsv` (grep).
- Engine-physics scratch: `SCRATCH/engine-physics/strategy-on-foreign-engine.md`, `dl-mondeo/flat.txt`, `hardware-scorpio-boa-ema100.toml`.
- Raw web captures: `SCRATCH/eec-v/dl1/pats.pdf`, `SCRATCH/eec-v/dl2/*.htm.txt`, `SCRATCH/eec-v/dl3/*.txt`.

**Web**
- [fordscorpio 24valve](https://fordscorpio.co.uk/24valve.htm)
- [eecv](https://fordscorpio.co.uk/eecv.htm)
- [24vlooms](https://fordscorpio.co.uk/24vlooms.htm)
- [obdindetail](https://fordscorpio.co.uk/obdindetail.htm)
- [pats](https://fordscorpio.co.uk/pats.htm)
- [pcmupdate](https://fordscorpio.co.uk/pcmupdate.htm)
- [Scorpio '95 anti-theft manual PDF](https://fordscorpio.co.uk/manual/electrical/antitheft/antitheftdesc.pdf)
- [fordbook Scorpio immobiliser](https://www.fordbook.ru/en/other/scorpio-2/electrics/device/elektronnaya-protivougonnaya-sistema)
- [fordbook Mondeo diagnosis](https://www.fordbook.ru/en/mondeo/1/engine/fuel/diagnosis-of-fuel-injection-system)
- [obdtester FCOM Mondeo](http://www.obdtester.com/videos/fcom_dcl_cart_eec_iv_diagnostics)
- [Wikipedia Ford EDIS](https://en.wikipedia.org/wiki/Ford_EDIS)
- [Wikipedia Ford EEC](https://en.wikipedia.org/wiki/Ford_EEC)
- [Ranger Station PATS](https://www.therangerstation.com/tech/understanding-the-ford-pats-passive-anti-theft-system/)
- [Snap-on profile correction](https://www.snapon.com/Diagnostics/US/KB/Ford-Misfire-Monitor-Neutral-Profile-Correction.htm)
- [motor.com misfires](https://www.motor.com/magazine-summary/diagnosing-maddening-misfires-may-2000/)
- [troubleshootmyvehicle 104-pin chart](https://troubleshootmyvehicle.com/ford/4600-5400/pcm-pin-out-chart)
- [motor-car.net Duratec V6](https://www.motor-car.net/ford-engines/item/13809-ford-duratec-v6-versions)
