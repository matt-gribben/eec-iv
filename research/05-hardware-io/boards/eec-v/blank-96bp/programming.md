# 96BP-12A650-AA / "P001": how Ford programmed blank engine modules, and what that means for this part number

**Note (2026-11-24):** this is research on a part number. No module of this part number is held here; "this module", "this box", "this blank" and "this unit" below mean a module of this part number.

**Status:** research only, 2026-11-21. Nothing in the repository was changed. Raw downloads are in `dl/` next to this file.

**Labels:**
- **FACT:** a source states it. The URL and a short quote are given. "Search summary" marks a statement seen only through a search engine's summary, not on the page itself. Those are never FACT.
- **INFERENCE:** reasoned. The basis is stated.
- **UNKNOWN:** says what would settle it.
- **CONFLICT:** sources disagree.

---

## 0. Short answer

1. **No source names this part.**
   - FACT: web searches for "96BP-12A650" and "96BP" with 12A650 returned no listing, only 96BB-12A650 Contour/Mondeo modules.
   - FACT: the corpus has no "96BP" and no "P001".
   - "P001" is UNKNOWN. A photo of the full label would show whether it sits where a catch code normally is (four characters, such as ANTI or LAND).
2. **What the number most likely means** (INFERENCE, from the pattern in `boards/eec-v/data/xanthe-eu-modules.tsv`):
   - In the [XA] rows, the first letter after the year marks the car line: A = Escort/Fiesta, B = Sierra/Mondeo, F = Fiesta, G = Sierra/Scorpio.
   - The second letter is B in every [XA] row.
   - So 96BP reads as a 1996 Mondeo-line design, with a second letter that no catalogued module uses.
   - That "P" marks a programmable or service-blank part is a guess (UNKNOWN). A Ford EPC/Microcat entry for 96BP-12A650-AA would settle it.
3. **A module that "can be programmed with FDS2000" is a flash module.**
   - INFERENCE: it carries an electrically erasable program store and a resident loader, and gets its strategy and calibration over the diagnostic link in the car.
   - On a 1996 Mondeo-line box it could be either of two kinds:
     - an EEC-V 104-pin board (8065, SCP link, 18 V FEPS on pin 13). The US Contour 96BB modules are ML2 boxes.
     - a late 60-pin "crossover" box. [XA] files the 96BB Mondeos as SMD-586, connector UNKNOWN.
   - The sources do not favour either. **The connector pin count settles which.**
4. **Without FDS2000 or WDS, the practical route is a J3 emulator or chip** (Moates QuarterHorse/F3-class).
   - It tri-states the on-board store and supplies the image, so a blank store does not matter (FACT for the mechanism, corpus J3 docs).
   - Writing the module's own flash over J3 or SCP is possible in principle but undocumented for European boxes.
5. **Could it run a public corpus image?** Only by INFERENCE, and only if the processor, bank layout, companion-chip generation, crystal, ignition kind, pin map and PATS build all match.
   - The corpus has **no European EEC-V image at all** (FACT, strategy-catalog.md "Public image: none").
   - So any image put on this box is a US or Australian build on a European board. Running it is an experiment, not a fit.

---

## 1. FDS2000 and WDS: what the sources actually say

| Claim | Label | Source and quote |
|---|---|---|
| WDS replaced FDS2000 | FACT | fordscorpio.co.uk/fds2000.htm (titled "WDS 2000"): "It replaced the earlier FDS2000." |
| WDS dates from 1996, for OBD-II cars | FACT | same page: "WDS2000 is Fords latest World Diagnostic System released in 1996 for all OBD2 equipped vehicles" |
| WDS can re-program the engine module | FACT | same page: "It can also be used to upgrade the engine management system with revised engine timings … (The EECV PCM can be completely wiped and reprogrammed from scratch.)" The sentence is about WDS, not FDS2000. |
| FDS2000 reflashes EEC-V and programs keys | INFERENCE (search summary only) | talkford thread "Ford FDS200 diagnositc": the summary quotes a user saying the unit "scans any ford between 1990 and 2000" and "can reprogram keys and reflash the ECU (EECV)". The page itself is paywalled (HTTP 402) and could not be read. |
| FDS2000 refuses a flash unless its PATS and diagnostic checks pass | FACT that one owner reports it | passionford.com/forum/technical-help-q-and-a/459083-ford-fds-2000-a.html, Dave2302, 24 Aug 2013: he wants it to "reflash the ECU's without doing all the 'Idiot Mechanic Proof' PATS / No Pats and Diagnostic checks", and "Idea is so in reality I can use FDS to flash anything onto any ECU without it keep telling me it will not do it". INFERENCE: FDS2000 chose the file itself and checked the vehicle before writing; there was no "load any file" option. |
| FDS2000 is old and superseded | FACT | same thread: "this is an old machine that has been superseeded by WDS and now IDS" |
| A real WDS reflash of a European EEC-V | FACT | fordscorpio.co.uk/pcmupdate.htm (Scorpio 2.9 24V BOB, auto, PATS). Printout: "Strategy: ABAR0 Filename: ABAR0AC Module ID Number: 0X018B Module Part Number: 95GBHD", then "A later calibration is available. Do you want to Program the (PCM) with it? YES Part Number: 95GB-12A650-HG Filename: ABAT0VX Module Part Number: 95GBHG". Also: "it was a 20 minute job"; "The umbilical cable is simply connected between the connector under the dash and the WDS - no other connections required." |
| US dealers flashed EEC-V from 1995 | FACT (US) | Motor magazine 11/1999 (motor.com/magazine/pdfs/111999_05.pdf): "Ford dealer techs use the New Generation STAR (NGS) scan tool to download new programs from their SBDS or SBTS service bay consoles. Reflashing capability is available for EEC-V PCMs, as well as for other Ford on-board computers for most 1995 and later models." |

**INFERENCE: the tool picks the file, not the technician.**
- WDS identified the vehicle and module, then offered "a later calibration". FDS2000 would not "flash anything onto any ECU".
- So for a blank, the tool would select a file from the vehicle data and the module's hardware or Module ID.
- Which inputs FDS2000 used for a blank (VIN, a catch code, a tear-tag-style code, or a menu choice of engine and gearbox) is UNKNOWN. An FDS2000 user manual or a session printout would settle it.

---

## 2. What a "blank" module contains

No source describes the contents of a Ford European service-blank engine module. Everything below is INFERENCE or UNKNOWN, built from what the programming parts can do.

1. **It must hold something that can talk to the tool.** INFERENCE.
   - The module is programmed in the car over the diagnostic lead with "no other connections" (FACT, pcmupdate.htm).
   - So a blank cannot be all-erased. It must keep a resident loader that answers on the link and writes the store.
   - Where that loader lives is UNKNOWN. Candidates:
     - a protected boot block of a commodity flash part;
     - the 4 KB shadow memory of an 87F66. FACT: the HWREF says it is "intended for … EEC-IV module manufacturing test purposes", not normal operation. This candidate is weak: the 87F66 ERASE input clears "the 87F66 56K-byte memory and 4K-byte shadow memory" together (§5), so a loader there would not survive a full erase;
     - mask ROM in a companion chip.
   - A J3 dump of a blank would settle it: look for all-0xFF except a small loader.
   - Later evidence (2026-11-21): a static scan of the 39 public EEC-V strategy images found no flash erase or program routine in them (INFERENCE, static; code the walk never reached is not covered). So the writer is not part of a downloaded strategy; it is resident outside the strategy image or supplied by the tool. [`../../../../06-diagnostics/scp-flash/tools/README.md`](../../../../06-diagnostics/scp-flash/tools/README.md).
2. **Hardware identity.** INFERENCE.
   - The printout above carries a "Module ID Number: 0X018B" beside the strategy.
   - That the ID is a hardware or loader property that survives a reflash, rather than a field in the downloaded image, is UNKNOWN. On the printout, the module part number changed with the file (95GBHD → 95GBHG) but only one Module ID was printed.
3. **VID block.** INFERENCE: empty or default on a blank.
   - FACT (pmiguide.pdf, Ford FCS-13822-03, 2003, US): "The NGS will first attempt to read the VIN from the PCM VID block. If the VIN cannot be read, the NGS will ask the user to enter the VIN".
   - FACT (strategy-catalog.md): two public EEC-V images carry a 17-character VIN in their VID block. No EEC-IV image has a VID block.
   - So the VIN and vehicle options are written into the module's store, and a blank would ask for them.
4. **What "blank" means at Ford.** FACT: Ford's parts listing for an EEC-V service ECM (ford.com, product p4000070563) says "Module Must Be Reprogrammed To The Vehicles Calibration Strategy" and "Module May Be Used On Many Applications Of The Same Hardware Type Must Reprogram".
   - That listing's SKU is CV6Z12A650CANP: a CV6Z prefix, so a 2010s-era US service part, not a 1996 European one. Applying it to 1996 is INFERENCE.
   - INFERENCE: a "blank" is one hardware build (box code) that serves every calibration Ford released for that hardware. It is not universal across box codes.

---

## 3. What is downloaded

| Item | Label | Basis |
|---|---|---|
| Strategy and calibration together, as one file | INFERENCE (strong) | The WDS reflash changed the file from ABAR0AC to ABAT0VX. The strategy-name prefix changed (ABAR0 → ABAT0), not just the calibration suffix, so the code was replaced too. The printout gives the before-strategy only, so this rests on the file name. |
| Choice of file by vehicle data | FACT (WDS, one car) | "Once the WDS is powered up it runs through it's diagnostics and identifies the vehicle." The printout lists engine, capacity, PATS, transmission, ignition, fuel and emission level. INFERENCE: these select the file. |
| Choice by tear tag, calibration number or VIN (US practice) | FACT (US, aftermarket) | Cardone's "Ford EEC-V Calibration Codes Explained" (cardone.com PT78-0002.pdf): "Ford EEC-V Programmable Powertrain Control Module (PCM) for model years 1994 and above. Note: These applications use FLASH technology to update calibration numbers"; calibrations "are identified by the vehicle Calibration Number, Tear Tag, or VIN Label". Whether European tools used a tear tag is UNKNOWN. |
| VIN and configuration (VID block) | FACT (US, NGS-era) | the pmiguide quote in §2. INFERENCE: a European blank also gets a VIN; the corpus [XA] list has no VIN field to check. |
| PATS pairing data | INFERENCE | see §8. |
| Old program not kept: a reflash replaces it entirely | FACT (US) | Motor 11/1999: "Once the old program is erased and replaced, it's gone for good". |

---

## 4. Which link

1. **US EEC-V: SCP (J1850 PWM) plus FEPS.**
   - FACT: derivepower.freshdesk.com article 72000612804: "The SCP(Comms) network setup has a Flash EEPROM Programming Signal (FEPS), which is pin 13 on the OBD-II port. It's nothing more than an 18-volt signal to the powertrain control module (PCM)". "Vehicles Affected: 1996 through 2007 Fords".
   - FACT (glossary, forum.forscan.org/viewtopic.php?p=70008): "FEPS: Flash EEPROM Programming Signal (18V on pin 13 of the OBDII connector, reguired for old ECU programming)". FORScan does not yet do first-generation FEPS flashing: "Implementation for the 1st generation is still in progress".
2. **The chip that does the flashing.**
   - FACT (corpus chipset.md §3, [RUS-CHIP], a 2014 forum quote of a Ford 8061/8065 pocket reference): the "SCP chip … handles external J1850 communications and flashing".
   - FACT (corpus chipset.md §2, HWREF): the EBC is the SCP (J1850 PWM) network controller, and the 81C66 combines "EBC + DUCE". HWREF chapter 18 (EBC) is missing from the corpus copy.
   - INFERENCE: an SCP-flashable 1996 box carries an EBC/SCP-class companion. That is a board check: look for an 81C66 or an unmarked SCP part.
3. **The European BOB box uses the same PCM pins.**
   - FACT: fordscorpio.co.uk/24vlooms.htm (raw text in `dl/24vlooms.htm`): "Pins 13, 15 and 16 of the PCM (A147) lead to the Data Link Connector (DLC) (D20)."
   - FACT (US chart, corpus eec-v-targets-report.md §1.4, troubleshootmyvehicle): "13 PPL Data Link FEPS … 15 PNK/LT BLU Data Link (-) 16 TAN/ORG Data Link (+)".
   - INFERENCE (medium): European 104-pin EEC-V boxes were flashed the same way, over SCP with 18 V FEPS.
4. **What FDS2000 itself used.** UNKNOWN.
   - The tool predates WDS (1996). It was used on 1990-2000 cars (search summary).
   - INFERENCE: to reflash EEC-V it must have had an SCP interface, since that is the link EEC-V boxes are flashed over (points 1-3). Separately, the corpus shows that Mondeo Mk1 and Escort Cosworth EEC-IV boxes speak DCL/CART (FACT, corpus), so FDS2000 needed DCL as well to diagnose them.
   - Whether any DCL-era 60-pin module could be flashed over DCL is UNKNOWN. No source shows a flash write over DCL. The corpus DCL command table (17 commands, `06-diagnostics/dcl-research/cart-register-map.md` §7) was read from production ROMs, not from a loader.
5. **J3.**
   - FACT: Ford's J3 carries ERASE (J3-14) and PROGRAM (J3-20) lines on some boards (corpus `j3-connector-and-electrical.md`).
   - FACT (corpus [EECT-J3], eectuning t=13594): "Up to mid 2000s, even the EEC-V computers have J3 ports".
   - Search summary only (INFERENCE): a 2003 hptuners poster (forum.hptuners.com/showthread.php?p=405) thought the port was probably used for program development and later for factory programming. The fetched page gave "On this bus is the FLASH program store with the callibration tables" and "The latest EECs no longer have the port", but not that sentence.
   - INFERENCE: dealers never used J3. FDS2000 and WDS connect at the dash connector only.

---

## 5. What makes the module flashable

| Part | Label | Source |
|---|---|---|
| 87F66: 56 K × 8 flash EEPROM, pin-compatible with the 87C66 EPROM | FACT | HWREF ch.10 (corpus `10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf`): "The 87F66 is an Electrically Erasable (Flash Bulk Erase) and Programmable Read-Only Memory (EEPROM) version of the 87C66" |
| 87F66 programming voltages and endurance | FACT | HWREF: "+12.75V and +5.0V for the EEPROM. Device erase/programming is guarantee a minimum of … 200 times for the EEPROM" |
| 87F66 erase input | FACT | HWREF Table 10-4: "ERASE: … used to simultaneously flash erase the 87F66 56K-byte memory and 4K-byte shadow memory when the signal is set to +12.75V in the device program mode" |
| 87F66 security lock | FACT | HWREF 10-11.1.4: "The security circuit must be unlocked to enable the erasing and the programming of the device." TSEN at +12.75 V is "part of an electrical key to unlock" it |
| Bank select gates programming | FACT | HWREF Table 10-4: BANK SELECT "When high, this signal enables the device to perform any program operation … When low, it disables all device program operations" |
| Can the CPU write an 87F66 in-system? | UNKNOWN | Every HWREF programming mode is set from outside the chip: voltages on VPP, ERASE, TSEN and DIS, and bank select used "as a chip select input during gang-programming operations". No source shows the CPU writing the part. Ford's separate programming specification (not in the corpus) would settle it. |
| How the 18 V FEPS reaches the 12.75 V program pins | INFERENCE | FEPS (18 V) is above the 87F66's 12.75 V, so a regulator or switch on the board would derive it. No source shows the circuit. |
| EEC-V boards are flashable | FACT (forum) | corpus [EECT-J3], eectuning t=13594: "most of the EEC-V (OBD-II supporting) EECs can be flashed" |
| A Ford-era flash section exists | FACT | corpus `04-memory-map/technical-notes.md` §8: Cloud's EECTCH98 table of contents has a dedicated section "EEC-IV / EEC-V FLASH MEMORY"; "full pin-level programming details not fully recovered" |
| 28F-series flash on Ford boxes | FACT (secondary) / INFERENCE | corpus technical-notes.md: "EEC-V DPC uses **28F200** flash" (Wikipedia, the Delphi diesel box, not an 8065 box); §7.1: "look for 28F010-class PLCC" on late EEC-IV (Cloud, marked speculative there) |
| Commodity flash on later EEC-V boards | INFERENCE | A 2000 Focus J3 pin list in hptuners p=405 (jfunk 2003; paraphrased from the post's table) maps J3 fingers to flash address lines A1-A16, data DQ0-DQ7, CE#, Vpp, RP# and WE#. These are standard parallel-flash pins (28F-series boot-block style). On a 2003 Focus "EEC-V" (hptuners p=7787): "The EEPROM is not a 28F010" but it has a similar package and pinout. The Focus is an LP2/LP4 box, PowerPC on one 2003 board (corpus chipset.md). An AB28F400 on one batch of 512 KB units is a search summary in the corpus (INFERENCE there). |
| Flash in late EEC-IV | INFERENCE | corpus `04-memory-map/technical-notes.md` §8: "Late EEC-IV / early EEC-V gain flash for dealer reflash and aftermarket." |
| Which part is on a 1996 European 104-pin box | UNKNOWN | Settled by a photo of the board with the memory markings legible. |

---

## 6. What happens if a blank is powered unprogrammed

No source tested this. The reasoning below rests on corpus facts.

1. **An erased store reads 0xFF.**
   - FACT: on the 8061 and 8065, 0xFF is a NOP, not a reset (corpus `02-processors/8065/tables.md`: "`FF` | RST | **NOP** | **NOP** | not system reset").
   - INFERENCE: from the reset address 0x2000 the CPU slides through NOPs, never services its watchdogs, and resets over and over. With a resident loader it would sit in the loader instead, waiting for the tool.
2. **A DUCE board may go to hardware limp mode.**
   - FACT (corpus chipset.md, HWREF ch.17): the DUCE has "the HLOS count register (a second watchdog that drops the outputs to HLOS mode, with HLOS idle and injector pulses timed from PIP)".
   - INFERENCE: on a DUCE board with no running strategy, HLOS can fire injectors from PIP while cranking.
   - **Bench a blank with no injectors connected**, or with the fuel pump relay unpowered.
3. **No communication, no start.**
   - FACT (one case, an interrupted flash, not a factory blank): diag.net "Bricked 2000 F350 EEC-V PCM": "NO comms at all. Truck will crank with all dash warning lights staying on and never start".
   - That is a different state from a factory blank and is not evidence for it.
4. **US GM parallel.** FACT: Motor 11/1999 says of GM: "If you replace a failed GM PCM with an unprogrammed service unit, a program must be written into the PCM before the car will run, but the PCM must be installed in the car to load the program." It is about GM, not Ford.
5. **J3 read tip.** FACT: T.I. Performance's EEC Reader instructions: "If the read comes back blank (all FF's), you may need to try reading the ECU with the ignition switched ON."
   - INFERENCE: an all-FF J3 read is not proof the module is blank. Repeat with VPWR on before concluding.

---

## 7. Programming one today without FDS2000

| Route | What it does | Label and source | Fit for this module |
|---|---|---|---|
| **J3 emulator** (Moates QuarterHorse, or the corpus J3 Bridge design) | Pulls EPROMDIS (J3-16) low so the on-board store tri-states. The emulator answers every program fetch from its own RAM. | FACT: corpus `11-j3-interface/procedures.md` §7: "EPROMDIS (J3-16) low … the onboard ROM tri-states its outputs and keeps tracking SPC/DAR". FACT (corpus): Moates F3v2 serves "the EEC-IV 32K, EEC-IV 56K, EEC-V 2-bank and EEC-V 4-bank layouts" | FACT (corpus [EECT-J3]): "Up to mid 2000s, even the EEC-V computers have J3 ports". **Best route if the box has an MBus J3.** A blank store does not matter (INFERENCE: the CPU never reads it). It needs a full strategy image, not only a calibration. |
| **J3 chip** (Moates F3-class, TI Performance J3 chip) | Same mechanism, from a programmed EEPROM on the edge connector. | FACT: a BOB owner ran his own images that way: "I can now edit over 120 PIDs in my V6 Cosworth BOB EECV binary files … by using J3 Port Chip" (passionford 459083, Dave2302, 2013) | Same as above. That post is the first evidence found of a working J3 on a European 104-pin box (see §11). |
| **OBD flash tools** (SCT, HP Tuners and similar, FEPS-capable J2534 boxes) | Unlock and write over SCP with 18 V on pin 13. | FACT (derivepower, US 1996-2007). The diag.net thread shows the failure mode: a flash interrupted, then "NO comms at all". | INFERENCE: these tools expect a known US strategy already in the module. They read its ID before writing, so a blank or European box is unlikely to be supported. UNKNOWN for any specific tool. |
| **FJDS / IDS with a VCM** | Ford's later J2534 dealer software. | Search summary only: FJDS reaches back to MY1996 (gearsmagazine.com programming part II), and diag.net posters believe EEC-V can be "unbricked" with FJDS on the bench. | UNKNOWN whether Ford's server still carries European 1996 EEC-V files. Asking a Ford dealer with IDS/FJDS which modules it lists for a 1996 Mondeo would settle it. |
| **In-circuit write of the module's own store over J3** | Erase/program pins on J3-14/J3-20, 12.75 V, security unlock. | FACT (HWREF) for the 87F66 conditions. FACT (corpus procedures.md §7): the full algorithm "is in a separate Ford 'Functional and Electrical Engineering Specification' that is not in the corpus". FACT (hptuners p=7787): the goal "do a chip erase, maybe a sector erase and a byte write" was never reported done. | Not documented anywhere found. High risk. |
| **Desolder and program the memory part** | Remove the flash and write it in a programmer. | Search summary only (INFERENCE), GM corvetteforum threads: services fit a pre-programmed flash with a socket. | INFERENCE: possible for a commodity 28F part. An 87F66 needs Ford's unlock sequence (HWREF), which a generic programmer does not do. |

---

## 8. Risks

1. **Bricking.**
   - FACT (diag.net F350): an interrupted EEC-V flash left a module with no communication. It was not recovered in the thread.
   - FACT (Motor 11/1999): the old program is "gone for good" once replaced.
   - INFERENCE: on a blank there is nothing to lose, but a failed loader write would remove the only route back short of J3 or desoldering.
2. **Two different J3s.** INFERENCE (from FACT pin lists):
   - The corpus and Moates tools assume the MBus J3: MB0-7, STB, IT, DI, PAUSE, EPROMDIS.
   - The 2000 Focus J3 in hptuners p=405 carries parallel-flash address and control lines and Vpp.
   - **Plugging an MBus tool into the other kind could drive Vpp or WE# lines.** Check the board before connecting.
   - FACT (corpus): an off-by-one-pair insertion "would put VPWR (12 V) on logic pins".
   - Search summary only (INFERENCE), Moates support: turn the ignition off before inserting anything in J3, or risk a fried ECM.
3. **PATS.**
   - FACT (Cardone "No Start After Replacing Ford PCM", 1996-on Ford with PATS): "After replacing the PCM, the engine may crank and even fire initially, but die almost immediately." PATS disables "the fuel pump, injectors and possibly the starter, until the ignition key relearn is performed".
   - FACT (corpus, BOB): "there is NO BYPASS for PATS on an EECV management system … unless it is a really late one it will have a separate PATS Module" [FSF]. Early Mondeos "ran an external PATS unit" [PF-I].
   - FACT (corpus [FSL]): PATS and non-PATS BOB boards use different injector and fuel-pump pins.
   - INFERENCE (search summary only): Ford's rule is no relearn for PATS types A and D, and a "Parameter Reset" for types B, C, F and G. The corpus maps the European pre-98 16-key system to Type A (INFERENCE there).
   - UNKNOWN whether this blank is a PATS build. The pin map (§10) and the [XA]-style note on the label settle it.
4. **Wrong-hardware images.** INFERENCE: an image built for another box code drives the wrong pins or channels (§9). Any first start should be on the bench with loads, not on an engine.
5. **Network partners.** INFERENCE (corpus eec-v-targets-report.md): with no cluster, PATS or ABS on SCP, the strategy may set U-codes but should still run.

---

## 9. Could it run a public corpus image?

**Starting point (FACT, strategy-catalog.md and catalog.tsv):**
- The 39 public 8065 images are US (CCAQA, CDAN4, CDAN6, CQAB1, RZASA) and Australian (NGIC9).
- The 8061 images are 113 EEC-IV images, including two European crossovers: ANTI (SMD-490) and J4J1 (SMD-333, US).
- There is no BOB, Mondeo V6 or European Zetec EEC-V image.

What decides compatibility, using the limits in `09-calibrations/hw-requirements/compatibility.md` and `boards/eec-v/README.md` §2 and §4:

| Factor | How to read it for this module | Label |
|---|---|---|
| **Processor** (8061 or 8065) | 60-pin crossover boxes ran 8061 code (SMD-490, SMD-333). The 104-pin boxes are 8065. 8065 images will not run on an 8061 (different package and bank opcodes). | FACT for the named boxes; INFERENCE for this one until the flatpack is read |
| **Bank layout and store size** | 8061: 56 KB single bank. ML1/ML2: 2 banks, 112 KB. MPC/NGIC9: 4 banks, 256 KB. A J3 emulator sidesteps the store size but must present the same bank selects (BS0, BS3). | FACT (corpus) |
| **Companion-chip generation** | 1994-95 CCAQA uses only the 81C6x CART/DUCE windows. Every 1996-on image uses a 0x0C00/0x0C80 device the HWREF does not map. A 1996 European board could be either. | FACT for the images; UNKNOWN for this board |
| **Crystal** | A mismatch scales every CPU-timed quantity (limit 4). EEC-V crystal is UNKNOWN on any board (20 vs 24 MHz CONFLICT). | FACT the limit exists; UNKNOWN the value |
| **Ignition kind** | External EDIS boards need only PIP in and SAW out; integrated-ignition boards read the CKP and drive coils. The owner's engine is EDIS-6. | FACT (charts, corpus); INFERENCE which this board is |
| **Pin map and driver population** (box code) | Injector pins move between PATS and non-PATS BOB builds. Hardware codes split by cylinder count and gearbox. CDAN4 compiles the cylinder count into its code. | FACT (corpus) |
| **PATS** | A strategy expecting a PATS partner will not fuel without one. | INFERENCE (Cardone FACT for US cars) |
| **Checksum and VID** | 8065 images sum to zero over their banks. A VID block holds the VIN. A J3 emulator serves the image as-is. | FACT (corpus) |

**Conclusion (INFERENCE):**
- With a J3 emulator, a 104-pin 8065 blank could probably *boot* a US ML2-class two-bank image (CDAN4, CQAB1). Whether it would *drive the right pins* depends on the board build, which is UNKNOWN.
- A US 1996-on image on a 1994-95-style companion set (or the reverse) is unlikely to run its I/O.
- If the box turns out to be a 60-pin 8061 crossover, the candidates are the 8061 images, with ANTI and VET1 the closest DUCE/EDIS pairings already worked through in compatibility.md §4.
- No pairing is FACT. Ford shipped none of them on this part number.

---

## 10. Physical checks that settle most of the above, on a module of this part number if one is obtained

1. **Connector pin count:** 60 or 104.
2. **The full label:** any box code (SMx-, MLx-, LPE-), any catch code, and where "P001" sits.
3. **Is there a J3 edge?** If so, is it the MBus kind? Look for the 30-finger card edge. Continuity from J3-16 to the program-store DIS pin, and from J3-5..19 odd to the store's MB pins.
4. **Chip markings:**
   - the processor (40/68-lead 8061 vs 68-lead flatpack 8065);
   - the program store (87F66, 87C66, 28F-series);
   - the companion parts (81C65/81C66, or unmarked Ford parts);
   - the crystal frequency.
5. **A J3 dump with VPWR on:** all 0xFF, or a small loader? Its size and vectors fix the processor (56/64 KB with 8 vectors = 8061; 112/256 KB or 40 vectors = 8065, corpus [EVP] §1.2).
6. **Pins 13, 15, 16** (104-pin): FEPS and SCP present?
7. **Injector pin positions:** 75/101/74/100/73/99 (non-PATS BOB/US map) or 70/96/20/95/93/94 (PATS BOB map).

---

## 11. Conflicts and updates for the corpus

- **J3 on a European 104-pin box. Update; CONFLICT with "UNKNOWN".**
  - The corpus says J3 is "UNKNOWN for every European 104-pin box" (families.md, README §5).
  - FACT that one owner reports running his own BOB EEC-V images "by using J3 Port Chip" (passionford 459083, 2013). The thread also shows he had BOB binary files, while the corpus says there is "no public image" for BOB. The files are not public, so this is not a conflict on that point.
- **"Completely wiped and reprogrammed".** The fordscorpio sentence is about WDS, not FDS2000 (FACT, raw page text).
- **96BB prefix.**
  - [XA] lists 96BB-12A650 Mondeos as SMD-586 (filed under "EEC-IV Lista").
  - FS1 lists 96BB-12A650 Contours as ML2-312 (2.0). FACT, a fetched FS1 page title: "96BB-12A650-BG | 1996 Ford Contour 2.0L … | ML2-312". ML2-321 for the 2.5 appears only in search-result titles (INFERENCE).
  - Not a strict conflict: the suffixes differ. But one 1996 Mondeo-line prefix spans both an SMD box and an ML2 EEC-V box, so the prefix alone does not fix the generation of a 96Bx module (INFERENCE).

---

## Sources (fetched for this note)

- https://fordscorpio.co.uk/fds2000.htm (raw text in `dl/fds2000.htm`)
- https://fordscorpio.co.uk/pcmupdate.htm (raw text in `dl/pcmupdate.htm`)
- https://fordscorpio.co.uk/24vlooms.htm (raw text in `dl/24vlooms.htm`)
- https://eectuning.org/forums/viewtopic.php?t=13594 (via corpus [EECT-J3])
- https://passionford.com/forum/technical-help-q-and-a/459083-ford-fds-2000-a.html
- https://www.talkford.com/threads/ford-fds200-diagnositc.152528/ (paywalled; search summary only)
- https://motor.com/magazine/pdfs/111999_05.pdf (`dl/motor.txt`)
- https://www.ford-trucks.com/ford-manuals/pmiguide.pdf (`dl/pmi.txt`)
- https://www.ford.com/product/eec-v-engine-control-module-p4000070563
- https://www.cardone.com/content/Products/PT78-0002.pdf
- https://www.cardone.com/UserFiles/Resource/PT70-78-0001.pdf (`cardone-pats.txt`)
- https://derivepower.freshdesk.com/support/solutions/articles/72000612804-how-to-check-pin-13-for-18v-on-scp-feps-vehicles-
- https://forum.forscan.org/viewtopic.php?p=70008
- https://forum.hptuners.com/showthread.php?p=405, https://forum.hptuners.com/showthread.php?p=7787, https://forum.hptuners.com/showthread.php?p=2436
- https://diag.net/discussion/stzdhqyjepjpzrrw6d8qdewsnq
- https://www.tiperformance.com.au/Documents/EEC%20Reader%20Instructions.pdf
- https://www.fs1inc.com/oem-engine-computer-programmed-flashed-1996-ford-contour-96bb-12a650-bg-2-0l.html
- Corpus: `05-hardware-io/boards/eec-v/` (families.md, chipset.md, README.md, data/xanthe-eu-modules.tsv), `11-j3-interface/` (README, j3-connector-and-electrical.md, procedures.md), `04-memory-map/technical-notes.md` §8, `09-calibrations/strategy-catalog.md` (BOB, Mondeo), `09-calibrations/hw-requirements/compatibility.md`, `02-processors/8065/tables.md`, HWREF ch.10 (pdftotext in `dl/hwref.txt`), `emulator/docs/plans/evidence/eec-v/eec-v-targets-report.md`.
