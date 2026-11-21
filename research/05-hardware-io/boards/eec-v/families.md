# EEC-V and crossover module families

**Status:** compiled 2026-11-21. Labels FACT / INFERENCE / UNKNOWN / CONFLICT with source ids from [sources.md](./sources.md). Pin functions are in [connector-104.md](./connector-104.md), the chips in [chipset.md](./chipset.md), and ROM traces in [rom-evidence.md](./rom-evidence.md).

**How families are keyed.** Each family is keyed on Ford's **hardware (box) code**, the "module type" in [XA] and the "HW" field in FS1 and FoCOM. Vehicle names are secondary.
- FACT [XA][FOC][CAT]: the prefixes SMO/SME/SMD, CSD/CSE, ML1/ML2, MLE/MLF/MLP/MLT, LPE/LEE, LP2/LP4 and MPC/MP2 each cover a span of years.
- INFERENCE: a prefix marks a board generation, and the digits mark the variant.

The SMD prefix appears on both a European Mondeo and a US Mustang Cobra (SMD-333, catch code J4J1 [XA]). The ML prefix appears in both the US (ML1, ML2) and European (MLE, MLF) lists. So the naming scheme is Ford-wide, not regional (INFERENCE).

**Common gaps.** For every family below these are UNKNOWN unless the row says otherwise:
- **Driver population:** how many injector, coil, idle-air, EGR, fuel-pump and relay drivers are fitted, and what parts they are.
- **Empty pads.**
- **Crystal.**

No usable board photo of any 8065 board was found ([sources.md](./sources.md#searched-nothing-usable)). What would settle each gap is listed in [README §5](./README.md#5-unknowns-and-what-would-settle-them).

---

## European 60-pin boxes, 1992-98: the crossover

| Field | Value | Label and source |
|---|---|---|
| Box codes | SMO-270 (1992-93 Escort/Orion/Fiesta 1.6 and 1.8 Zetec); SME-101 (1993-97 Mondeo 1.6/1.8/2.0 Zetec); SME-105 (1994-97 Escort/Fiesta Zetec); SME-401 / 405 (1994-99); SME-505 (1997-98 Escort 1.6/1.8); SMD-286 (1993-98 Mondeo 1.8/2.0 automatic); SMD-357 (1993-96 Mondeo 2.5 V6); SMD-457 (1995-99 Mondeo 2.5 V6); SMD-586 (1996-2000 Mondeo, both 4-cylinder and V6); SMD-190 / 490 (Escort RS Cosworth); SMD-333 (US 1994-95 Mustang Cobra 5.0); CSD-201 / CSE-202 (Fiesta/Escort OHV 1.3/1.4); ESD-402 (1994- Escort RS2000); LPE-107 (1994-99 Escort 1.3) | FACT [XA]; full rows in [`data/xanthe-eu-modules.tsv`](./data/xanthe-eu-modules.tsv) |
| Strategies named | GSAZ1 (Escort/Fiesta 1.6 Zetec, SMO-270 and SME-105), GSBA0 (Mondeo 1.6/1.8/2.0, SME-101 and SME-401), GSBB0 (Mondeo 4x4), GSBC1 (Escort 1.6 1998, SME-505), GHAJ0 (Escort Cosworth), CBAZA (SMD-333) | FACT [XA] |
| Generation | [XA] files all of these under "EEC-IV Lista". FoCOM calls LPE-107, SME-314 and SME-324 (Fiesta/Ka/Escort 1.3, 1996-99) "EEC-V" | CONFLICT [XA] \| [FOC]. FoCOM's label is not a processor statement ([sources.md](./sources.md)) |
| Processor | **8061 for SMD-490 and SMD-333**: their public images (GHAJ0/ANTI, part V95AB-12A650-AB, SMD-490 [XA]; CBAZA/J4J1, F4ZF-12A650-JB, SMD-333 [XA]) are single-bank 8061 code that runs on the EEC-IV core | FACT [CAT] (ROM, `eec-run` M6 health check). Every other SM* box: UNKNOWN. INFERENCE: 8061, by shared prefix |
| Companion | ANTI and J4J1 both use the DUCE window at 0x0940 and the CART at 0x0928 (DCL enabled, 9600 baud) | FACT (ROM scan) [`dcl-by-strategy.md`](../../../06-diagnostics/dcl-research/dcl-by-strategy.md). INFERENCE: an 81C65 (RAM/CART/DUCE) beside the 8061, so these "EEC-IV" boards already carry an EEC-V-era companion |
| Connector | 60-pin | INFERENCE. [PF-I] contrasts 104-pin EEC-V Mondeos with "the old DEEP DESK or DEWY non pats ECU's" (SME-101 [XA]); "Early pats looms still had 60 pin connectors" [PF-Z]. Pin-out UNKNOWN in this catalogue (the locostbuilders "60 pin black-top" table could not be fetched) |
| Ignition | Notes in [XA]: "exEDIS" on 3AAB and 2FDC (SMO-270) and on COCO, CANS, ECRU, EDAM, EARS (SMD-286); "EDIS4" on ENVY (SME-105); "PATS EDIS" on SEAL (SME-401). Author's note: "I THINK that ECUs after SME-105 has internal EDIS (after year 94)" | FACT that [XA] says so; the internal-EDIS note is the author's opinion. ANTI (SMD-490) emits SAW for an external EDIS-4 (FACT, ROM, [`ignition-by-strategy.md`](../../../09-calibrations/ignition-by-strategy.md)) |
| Cylinder-count variants | **SMD-586 is listed for 4-cylinder and V6 Mondeos**: ELBA (1.8 automatic), PIPE and PLOT (2.0) and LAND and LIFE (2.5 V6), 1995-2000 | FACT [XA]. INFERENCE: if the list is right, the SMD-586 board carries six injector drivers even when fitted to a 4-cylinder. The list "can contain some errors"; a photo or continuity check of a 4-cylinder SMD-586 board (pins for injectors 5 and 6) settles it. SMD-357 and SMD-457 are V6-only and SMD-286 4-cylinder-only in [XA] |
| PATS | Early Mondeos (to 1996) "ran an external PATS unit", bypassed "by bridging a couple of wires"; PATS-era looms differ from non-PATS in "the injectors and a +15 feed" | FACT [PF-I][PF-Z] (forum) |
| J3 | The ANTI and J4J1 images are public (eecanalyzer; ANTI was also shared in a passionford thread) | FACT that the images exist [CAT]. How they were read, and J3 presence on the European boxes, are INFERENCE (J3 is the usual 8061 read-out route) |
| KAM | Pin 1 on 60-pin EEC-IV harnesses generally | INFERENCE ([`01-eec-iv-system/technical-notes.md`](../../../01-eec-iv-system/technical-notes.md) §3.1); not checked for these boxes |
| Mk1 Mondeo V6 | GAGE, 94BB-12A650-AA, SMD-357, 1993-96 [XA]; EEC-IV over DCL/CART, with an external EDIS-6 and a six-post coil | FACT [CAT] (Mondeo Mk1 rows and [EDS]) |

---

## US EEC-V first generation: ML1 (1994-95), 104-pin

| Field | Value | Label and source |
|---|---|---|
| Box codes and vehicles | ML1-111 and ML1-112: 1994-95 Mustang 3.8 V6 (CCAQA/A4X2, F4ZF-12A650-CC). ML1-101: 1994-95 Thunderbird/Cougar 4.6 V8 (CCAQA/VML0, F4WF-12A650-FA) | FACT [CAT] (FS1); FoCOM agrees: "4.6 2V (EEC-V,ML1-101) 1994-1995" (Cougar) [FOC] |
| Processor and store | 8065, two banks (112 KB), code checksum sums to zero | FACT [CAT] (ROM) |
| Companions | The images access the 81C6x CART windows (0x09xx, 0x12xx, 0x0F00) and the DUCE window (0x0F40); there is no access at 0x0C00 or 0x0C80 | FACT [SCAN]. INFERENCE: 81C65-class RAM/CART/DUCE |
| Connector | 104-pin | INFERENCE: EEC-V era; no ML1 chart was found |
| Cylinder variants | The V6 and V8 images are one code build: bank 8 differs in 11 bytes, none a 6/8 pair. Their hardware codes still differ (ML1-11x vs ML1-101) | FACT [RUN] [rom-evidence.md §2](./rom-evidence.md#2-ccaqa-1994-95-does-it-the-other-way), [CAT] |
| Ignition | UNKNOWN in the ROM (the V1 core has no HSO) | ROM-decided; open work, [rom-evidence.md §5](./rom-evidence.md#5-rom-decided-questions-not-traced-yet) |

---

## US EEC-V main generation: ML2 (1996-2000), 104-pin

| Field | Value | Label and source |
|---|---|---|
| Box codes and vehicles | **CDAN4:** ML2-304 / 304A (Mustang 3.8 manual), ML2-309 / 309A (Mustang 3.8 automatic; Thunderbird/Cougar 3.8), ML2-334 / 334A (Mustang GT 4.6 automatic, Cobra, Thunderbird/Cougar 4.6), ML2-335 (Mustang GT 4.6 manual). **CDAN6:** ML2-333 (1996 Town Car / Crown Vic 4.6). **CQAB1:** ML2-4D1 (Explorer 5.0, F77F-12A650-BLC). **Ranger:** ML2-212 (2.3, 1996), ML2-512 (2.3, 1997), ML2-102 (3.0, 1996), ML2-30D (4.0, 1997), ML2-832 (3.0 Flex Fuel, 2000) | FACT [CAT] for CDAN4, CDAN6 and CQAB1; FACT [FOC] for the Ranger rows (FoCOM lists them under "Courier"). FoCOM also lists "2.0 (EEC-V,ML2-335) 1996" under Probe: CONFLICT with ML2-335 = Mustang GT manual [CAT]; most likely a FoCOM row error (INFERENCE) |
| Processor and store | 8065, two banks (112 KB) for CDAN4, CDAN6 and CQAB1 | FACT [CAT] (ROM) |
| Companions | DUCE window 0x0F40 and the unmapped 0x0C00 / 0x0C80 windows; no CART control-register access | FACT [SCAN]. INFERENCE: a later companion set (AICE/DARC class, [chipset.md §3](./chipset.md#3-later-companion-parts-not-in-the-hardware-reference)) |
| Connector | 104-pin AMP; parts in [connector-104.md §1](./connector-104.md#1-connector-parts) | FACT [RUS-104][EECT-PIN] |
| Injector outputs (at the connector) | 75, 101, 74, 100, 73, 99, 72, 98 for injectors 1-8; 4-cylinder (Ranger 2.5) and V6 (Taurus 3.0) charts leave the upper pins unused | FACT [PIN-R25][PIN-T30][PIN-CV97][PIN-F97] |
| Ignition outputs | **Integrated:** CKP into pins 21/22 and coil primaries on 26/52/78/104 (Crown Vic 4.6 1997, F150 4.6 1997, Taurus 3.0 1999, Ranger 2.5 1998-2001). **External (distributor):** PIP on 49, SPOUT on 50, IDM on 48, ignition ground on 23, coil pins unused (1996 F150 4.9/5.0/5.8) | FACT (charts). INFERENCE: the two kinds are different board builds. CDAN4's own ignition is ROM-decided and not traced yet ([EVP] Q13) |
| Idle air, EGR, fuel pump | IAC on 83, EVR on 47, fuel pump relay on 80, fuel pump monitor input on 40 | FACT (charts) |
| KAM | KAPWR on 55; VPWR on 71 and 97; power grounds 24, 51, 76, 77, 103 | FACT (charts) |
| J3 | Present: March's VFA2 capture is from a '98 Mustang GT 4.6 2V automatic over J3; Moates' F3 serves the EEC-V 2- and 4-bank layouts; "Up to mid 2000s, even the EEC-V computers have J3 ports" | FACT [J3C][J3E][EECT-J3] |
| Program store | Two-bank image; flashable over the network (EBC/SCP) | FACT that EEC-V images are flash-written in service [EECT-J3]; the program-store part on an ML2 board is UNKNOWN. INFERENCE: 87F66-class EEPROM or a flash part |
| Cylinder variants | Separate board codes per cylinder count (30x V6, 33x V8). The V6 and V8 images are separate code builds with the cylinder count as an instruction immediate | FACT [CAT]; FACT [RUN] [rom-evidence.md §1](./rom-evidence.md#1-cylinder-count-is-compiled-into-cdan4s-code) |
| Case | A 1997 Taurus/Sable PCM has a different, larger PCB and case, with no heatsink, from the common EEC-V case | FACT [RUS-104] |

---

## US late EEC-V: 104-pin boards with coil on plug

| Field | Value | Label and source |
|---|---|---|
| Box codes and vehicles | MPC-188 (2003 Marauder, RZASA/JHM1), MPC-195 (2004 Crown Vic / Grand Marquis, RZAU1/MRA0), MPC-198 and MPC-19D (other RZASA codes); MP2-154 and MP2-155 (2002-03 Ranger 2.3) | FACT [CAT] (FS1); [FOC] for MP2 |
| Processor and store | 8065, four banks (256 KB) for RZASA/RZAU1 | FACT [CAT] (ROM) |
| Companions | DUCE window 0x0F40 and the 0x0C00 / 0x0C80 windows (CBR2: about 12,700 reads at 0x0C80-0x0C9F) | FACT [SCAN][EVP] |
| Coil drivers | **2000-01 F150 4.6/5.4 coil on plug:** eight coil outputs on pins 26, 104, 52, 53, 27, 1, 78, 79 | FACT [PIN-F00]. The processor of that PCM is not checked; INFERENCE 8065 by era |
| Empty driver pads | **2002 Escape 3.0 V6 (104-pin) coil-on-plug board:** "there are 8 pads on this EEC-V where they can be soldered to - and only 6 are present". The drivers are in "a modified TO-220 case" with one proprietary part number. The bank's three coil wires "all go in along one edge of the PCM" | FACT for one observer's boards [STM]. This is the only direct report of **depopulated driver pads on a 6-cylinder EEC-V board**. Whether the Escape board is an 8065 board is UNKNOWN |
| Output drivers | Smart drivers on an SPI link from the DARC, returning fault data | FACT (forum quote of a Ford document) [RUS-CHIP]; which boards this covers is UNKNOWN |

---

## European EEC-V, 104-pin (1995-2000)

| Field | Value | Label and source |
|---|---|---|
| Box codes and vehicles | MLE-221A (Scorpio 2.9 24V BOB, 1995-96); MLE-226, MLE-227A, MLE-126, MLE-236 (Scorpio, Galaxy and Transit 2.0 8V/16V, 1995-98); MLF-427 (Mondeo 2.5 V6, 1997), MLF-4G7 (Mondeo/Cougar 2.5 V6, 1998), MLF-521 / 522 (Cougar 2.5, 2000); MLP-417 and MLP-427 (Mondeo 1.8/2.0 Zetec, 1998); LPE-301 / 307 / 311 (Mondeo 1.6/1.8 Zetec-E, 1995-98); LPE-106 / 306 / 516 / 517 / 526 (Scorpio and Galaxy 2.0/2.3, 1996-99); LPE-107 / 307 / 627 and LEE-101 / 107 (Fiesta, Ka, Escort 1.25/1.3, 1996-99) | FACT [FOC], extract [`data/focom-eecv-hw-codes.tsv`](./data/focom-eecv-hw-codes.tsv). MLE-221A and the Mondeo MLF rows also in [CAT] |
| Processor | **BOB:** "The new extended EEC V engine management system". Every other box here: UNKNOWN | FACT for BOB [EVT]. FoCOM's "EEC-V" label does not settle the rest |
| Connector | **BOB:** 104 pins (pin 103 is ground in [FSL]). **'97 Mondeo 2.0 (catch code ICAM):** "the 104pin version with PATS" | FACT [EVT][FSL][PF-Z] |
| BOB pin map | Injectors on 75, 101, 74, 100, 73, 99 (the US positions), **or on 70, 96, 20, 95, 93, 94 with PATS**. Fuel pump relay 80 (54 with PATS); idle valve 83; KAPWR 55; CMP 76; the DIS module on 23, 48, 49 (PIP) and 50 | FACT [FSL]; the 48/50 roles are a CONFLICT with the US chart ([connector-104.md §2](./connector-104.md#2-output-and-supply-pins-across-cylinder-counts)) |
| BOB ignition | External EDIS-6 ("Ignition: External (EDIS) module"; the EI module on the wing); the PCM sees PIP and the fault line, not the crank sensor | FACT [EVT] |
| Mondeo Mk2 V6 ignition | UNKNOWN ([EVP] §10 Q12) | Open |
| PATS | BOB 1996 and 1998 modules with a separate PATS module [CAT]; the PATS BOB board uses a different injector pin map [FSL] | FACT. INFERENCE: PATS and non-PATS BOB boards are different builds |
| J3 | UNKNOWN for every European 104-pin box ([EVP] §10 Q10) | A photo of the board edge settles it |
| Public images | None for BOB, the Mondeo V6 or any European Zetec EEC-V | FACT [CAT] |

---

## European LP2 / LP4 boxes (1998-2006), labelled "EEC-V"

| Field | Value | Label and source |
|---|---|---|
| Box codes and vehicles | LP2-3xx and LP4-3xx on Focus 1.4/1.6 Zetec-SE and Zetec Rocam, Puma, Fiesta 1.25-1.6, Ka 1.3, Galaxy and Transit 2.3, 1998-2006; LP2-110 (Puma 1.7, 1997), LP4-111 (Fiesta/Ka 1.6 Rocam, 1999-2006) | FACT [FOC] |
| Processor | A 2003 Focus "EEC-V" captioned "Motorola MCP509 processor" | FACT for the caption [HPT]. INFERENCE: a PowerPC (MPC509) board [MPC], outside the 8065 families. Whether every LP2/LP4 box is PowerPC is UNKNOWN |
| Immobiliser | "The immobilisor is inside the ECU" (2000 Focus 2.0); a '99 Focus owner reports "a 60 pin ECU" | FACT [PF-I] (forum) |
| J3 | The 2001 Focus photo set includes a "J3 programming port" picture | FACT for that caption [HPT]; the photos no longer load |

---

## Australian AU Falcon EEC-V (1998-2002)

| Field | Value | Label and source |
|---|---|---|
| Strategy and hardware id | NGIC9 (10 images); VID hardware-id field 1R23xx / 2R23xx; 4.0 I6 variants | FACT [CAT] (ROM, dantob, SPUD) |
| Processor and store | 8065, four banks (256 KB) | FACT [CAT] |
| Companions | Mask-option classes A (0x09xx) and D (0x0Fxx), the 0x0C00 / 0x0C80 windows, and no access at 0x0F40-0x0F7F | FACT [SCAN] |
| PATS-like security | "1*** and 2*** codes are S2/3 PCMs (Smartshield); S1 is Smartlock" (unconfirmed rule in SPUD) | FACT that SPUD says so [CAT] |
| Connector, drivers, J3 | UNKNOWN | No chart or photo found |
