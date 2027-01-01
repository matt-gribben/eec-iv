# EEC-V and crossover boards: hardware catalogue

**Status:** first pass, 2026-11-21; board photographs and identification notes added 2026-12-30 (research only). Labels follow the corpus:
- **FACT:** a quote from a source, a chart cell, or the output of a run in this repo.
- **INFERENCE:** a reasoned reading.
- **UNKNOWN:** a fact outside the ROM that no source settles; each one names what would settle it.
- **CONFLICT:** sources disagree.

Source ids are defined in [sources.md](./sources.md). Anything a ROM decides is traced in [rom-evidence.md](./rom-evidence.md) or listed there as open work.

## Files

| File | Contents |
|---|---|
| [Board photographs](./images/README.md) | 33 full-resolution views of BLX3, VVE4, KRS0, GSF5, LUA3, RXR1 and JQP4, licensed CC BY 4.0 |
| [Photo identification](./photo-identification.md) | Label-to-strategy matches, chip markings, conflicting service records and unresolved identifications |
| [families.md](./families.md) | One table per module family, including the single-bank 8065 image P3M, keyed on Ford's hardware (box) code: vehicles, processor, companions, connector, injector and ignition outputs, KAM, J3, PATS and cylinder-count variants |
| [connector-104.md](./connector-104.md) | The 104-pin connector: Ford/TE part numbers, and one pin map compared across a 4-cylinder, a V6, three V8s and the European BOB (with its PATS remap) |
| [blank-96bp/](./blank-96bp/) | The part number 96BP-12A650-AA / P001, reported as a blank box MLE-126, 104-pin: part number, FDS2000/WDS programming, what a module of it could settle |
| [chipset.md](./chipset.md) | 8065, program store, the 81C6x companions (CART, DUCE, EBC), the later parts outside the Hardware Reference (AICE, DARC, UPOD, SSPOD, SCCD, IMP), power drivers, KAM and immobiliser storage |
| [rom-evidence.md](./rom-evidence.md) | ROM traces: the cylinder count is compiled into CDAN4's code; CCAQA shares one build; hardware codes split by cylinders and gearbox; untraced ROM questions |
| [sources.md](./sources.md) | Every source with URL and what it gives; searches that found nothing |
| [`data/`](./data/) | Extracts: [XA] European module codes, [FOC] EEC-V hardware codes, and the outputs of the ROM runs |
| [`tools/`](./tools/) | HTML-to-text and pin-table parsers, and the ROM comparison scripts (`v6v8_banks.py`, `cyl_diff.py`, `executed_sites.py`, `executed_diff.py`); usage in [`tools/README.md`](./tools/README.md) |

## 1. Families at a glance

| Family (box code prefix) | Years | Connector | Processor | Main examples |
|---|---|---|---|---|
| European SMO / SME / SMD, CSD / CSE, ESD | 1992-98 | 60-pin for SME-101 (INFERENCE); the 1995-on boxes UNKNOWN | 8061 for SMD-490 and SMD-333 (FACT, ROM); the rest INFERENCE 8061 | Escort/Fiesta/Mondeo Zetec, Mk1 Mondeo V6 (SMD-357), Escort Cosworth (SMD-190/490), US Cobra J4J1 (SMD-333) |
| US ML1 | 1994-95 | 104-pin (INFERENCE) | 8065, 2 banks (FACT) | Mustang 3.8 (ML1-111/112), Thunderbird/Cougar 4.6 (ML1-101), CCAQA |
| US ML2 | 1996-2000 | 104-pin (FACT) | 8065, 2 banks (FACT) | Mustang 3.8/4.6 (ML2-304/309/334/335, CDAN4), Town Car (ML2-333), Explorer 5.0 (ML2-4D1), Ranger (ML2-212/512/102/30D) |
| US MPC / MP2 | 2000-04 (catalog years) | 104-pin (FACT for the vehicles charted) | 8065, 4 banks (FACT for RZASA/RZAU1) | Crown Vic, Marauder; coil-on-plug F150; [Taurus / Sable examples](./photo-identification.md#label-and-strategy-cross-reference) |
| European MLE / MLF / MLP / LPE / LEE | 1995-2000 | 104-pin (FACT for BOB and a '97 Mondeo 2.0) | "EEC V" for BOB (FACT); the rest UNKNOWN | Scorpio BOB (MLE-221A), Mondeo/Cougar V6 (MLF-427/4G7), Mondeo Zetec (LPE-3xx, MLP-417) |
| European LP2 / LP4 | 1998-2006 | UNKNOWN (one 60-pin report) | PowerPC on a 2003 Focus (INFERENCE) | Focus, Puma, Fiesta, Ka |
| Australian AU Falcon | 1998-2002 | UNKNOWN | 8065, 4 banks (FACT) | NGIC9, hardware id 1R23/2R23 |

## 2. What varies between modules

1. **Processor generation, not the label.**
   - FACT: the SMD-490 (Escort Cosworth ANTI) and SMD-333 (Cobra J4J1) boards run 8061 code, yet each uses the CART and DUCE windows of an 81C65 ([families.md](./families.md#european-60-pin-boxes-1992-98-the-crossover)).
   - FACT: FoCOM calls Delphi diesel units (DPC-xxx) and the 1998-2006 Focus units (LP2/LP4) "EEC-V" [FOC].
   - FACT: a 2003 Focus "EEC-V" board is captioned "Motorola MCP509 processor" [HPT]. INFERENCE: that is the MPC509 PowerPC [MPC], so that board is not an 8065 board.
   - So "EEC-IV" and "EEC-V" on a label or in a scan tool do not fix the processor. The image size and reset vectors fix it ([EVP] §1.2), or the marking on the 68-lead flatpack.
2. **Companion chipset.** FACT [SCAN]: the 1994-95 ML1 images (CCAQA) use only the 81C6x CART and DUCE windows. Every 1996-on image (ML2, MPC, AU Falcon) also uses a 0x0C00/0x0C80 device that the Hardware Reference does not map. INFERENCE: two board generations, the later one with the AICE/DARC-class parts named in a Ford pocket reference [RUS-CHIP] ([chipset.md §3](./chipset.md#3-later-companion-parts-not-in-the-hardware-reference)).
3. **Ignition kind.** FACT (pin charts): some 104-pin boards read the crank sensor on pins 21/22 and drive the coils:
   - 26/52/78/104 for wasted spark;
   - plus 1/27/53/79 for coil on plug.

   Others take PIP and IDM from an external module and send SPOUT or SAW on 23/48/49/50 (1996 F150 5.0, Scorpio BOB). INFERENCE: these are different board builds ([connector-104.md §3](./connector-104.md#3-what-the-table-shows)).
4. **Cylinder count.** FACT [CAT]: within one strategy the hardware code changes with the cylinder count:
   - CDAN4: ML2-304/309 for the 3.8 V6, ML2-334/335 for the 4.6 V8;
   - CCAQA: ML1-111/112 for the V6, ML1-101 for the V8.

   It also changes with the gearbox (304 manual / 309 automatic; 334 automatic / 335 manual).
5. **PATS.** FACT [FSL]: the PATS BOB module puts its six injectors on pins 70, 96, 20, 95, 93 and 94 instead of 75, 101, 74, 100, 73 and 99, and moves the fuel pump relay from 80 to 54. FACT that one poster recalls it, hedged [PF-Z]: "From the top of my head I think its got to with the injectors and a +15 feed", i.e. Zetec PATS and non-PATS looms may differ in the injector wiring (INFERENCE).
6. **Code build per cylinder count.**
   - FACT [RUN]: CDAN4's V6 and V8 images (RCX5 against FTE1) differ in 5,891 bytes of bank 1 and 321 bytes of bank 8. The cylinder count is an instruction immediate at 42 sites in the two banks (27 `ldzbw`, plus `ldb`, `ad2b`, `cmpb` and `divb`, each with 6 against 8; a 43rd byte decodes as `cplw` and is probably data), ten of which execute in a headless run, in both banks.
   - FACT [RUN], executed code only: the code CCAQA's V6 and V8 images execute in a headless run is byte-identical except one operand, and their bank 8 differs in 11 bytes, none a cylinder count. Interrupt-driven code was not run.
7. **Case and board outline.** FACT [RUS-104]: the 1997 Taurus/Sable PCM has a larger PCB with different mounting and no heatsink.

## 3. What is common

- **One 104-pin map for every cylinder count.** FACT, six charts: injectors 1-8 sit on pins 75, 101, 74, 100, 73, 99, 72, 98 on a US I4, a US V6, US V8s and the European BOB (non-PATS).
  - KAPWR is pin 55.
  - The map is not identical pin for pin: on BOB, pin 76 is the CMP input and the grounds are 24, 51, 77 and 103, where the US charts have CMP on 85 and a ground on 76 (FACT [FSL], [connector-104.md §3](./connector-104.md#3-what-the-table-shows)).
  - VPWR is 71 and 97. On BOB, 71 and 97 (and 40, the fuel pump monitor) "obtain voltage from the fuel pump relay (K4)" [FSL].
  - Idle air is 83, EVR 47 and the fuel pump relay 80.
- **The connector part.** FACT [EECT-PIN]: F5SB-14A624-AA = TE 770750-1, terminals TE 776235-1.
- **J3 on US EEC-V.** FACT [J3C][J3E][EECT-J3]: the card edge carries the same 30 signals as on EEC-IV, with BS0 and BS3 for the banks and ERASE to an 87F66.
- **8065 keep-alive.** FACT [EVP] §3.5 X6: the 8065 keeps its register file alive from KAPWR (KAVDD).
- **DUCE.** FACT [SCAN]: all 39 public 8065 images except the ten AU Falcon images use the DUCE window. INFERENCE: DUCE PWM outputs and the HLOS hardware limp mode are on most EEC-V boards.

## 4. What limits running another cylinder count's strategy

**INFERENCE: the evidence points to the board, not the code, as the limit wherever Ford built both versions.**

1. **The code exists for both counts, but it is not interchangeable by calibration.**
   - FACT [RUN]: in CDAN4 the cylinder count is an instruction immediate at 42 sites, 10 of which execute with 6 in the V6 image and 8 in the V8 image.
   - INFERENCE (high), as in [rom-evidence.md §1](./rom-evidence.md#1-cylinder-count-is-compiled-into-cdan4s-code): a V8 image is a different build from a V6 image of the same strategy, so a V6 image cannot be made to run eight cylinders by editing calibration. Only background code ran (the V1 8065 core stops at "FAIL no-interrupts"), so that the interrupt-driven paths do not read the count from calibration is not shown by a run.
   - FACT [CAT]: Ford shipped both builds (ten V6 and thirteen V8 public images).
   - CCAQA's executed code is the same for both counts (FACT [RUN]), so there the count comes from calibration (INFERENCE; where CCAQA reads it is not traced yet).
2. **The board build changes with the cylinder count.** FACT [CAT]: hardware codes split V6 from V8 within both strategies.
   - INFERENCE (medium): the difference is the population of injector 7 and 8 drivers and the fourth coil driver behind pins 72, 98 and 104, which the V6 charts mark unused ([connector-104.md](./connector-104.md#2-output-and-supply-pins-across-cylinder-counts)).
   - This is exactly what a board photo would confirm.
3. **Depopulated pads exist on at least one board type.**
   - FACT that one observer reports it [STM]: wrecker boards "similar (but not identical)" to a 2002 Escape 3.0 V6 PCM had 8 pads with 6 TO-220-style parts fitted. The author guessed the parts are the coil drivers.
   - INFERENCE: a V6 board laid out for eight high-current drivers.
   - If the same holds for injector drivers, a V6 board could be brought up to V8 by fitting parts. That is UNKNOWN until a board is inspected.
4. **One European box may carry six drivers on four-cylinder cars.**
   - FACT [XA]: SMD-586 is listed for both 4-cylinder (ELBA, PIPE, PLOT) and V6 (LAND, LIFE) Mondeos.
   - CONFLICT: FoCOM gives MLF-427/4G7 for the 1997-98 Mondeo V6 [FOC], and the list admits errors.
   - INFERENCE (weak): a 4-cylinder SMD-586 has the V6's injector drivers.
   - Its connector size is also UNKNOWN. Continuity from a 4-cylinder SMD-586's injector-5 and injector-6 pins settles it.
5. **Ignition kind is a board property.** FACT (charts): integrated-ignition boards read the CKP and drive coils; external-module boards do neither. INFERENCE: an integrated-ignition strategy (36-1 in, coils out) cannot run on an external-EDIS board without that hardware, and the reverse leaves the coil drivers idle. For EDIS-4/6 engines, an external-EDIS board needs only PIP in and SAW out at any cylinder count.
6. **PATS and pin maps.** FACT [FSL]: on BOB the injector pins depend on whether the module is a PATS build. A strategy built for one map drives the wrong pins on the other board unless the loom is re-pinned (INFERENCE).

## 5. Unknowns and what would settle them

| UNKNOWN | What would settle it |
|---|---|
| Injector, coil, idle-air, EGR, fuel-pump and relay driver count, type and part on any 8065 board | One clear photo per family (ML1, ML2-30x, ML2-33x, MPC, MLE-221A, MLF-4xx, SMD-586) with the parts legible, plus continuity from pins 72, 73, 98, 99 and 104 to the board |
| Empty injector-driver pads on V6 and 4-cylinder EEC-V boards | The same photos; compare an ML2-304 board with an ML2-334 board |
| The processor in the European SM*, LPE/LEE and MLF/MLP boxes, and in LP2/LP4 boxes | The flatpack marking, or any dump: 56/64 KB with 8 vectors means 8061; 112/256 KB or 40 vectors means 8065 ([EVP] §1.2) |
| The device at 0x0C00-0x0C9F (AICE?) and the DARC and power-driver parts | A photo of a 1996-on board with the companion chips legible, the missing Hardware Reference chapters, or the EEC-V pocket reference quoted in [RUS-CHIP] |
| J3 on European 104-pin boxes (BOB, Mondeo) | A photo of the board edge or the case slot |
| Connector pin-out of the European 60-pin boxes and of the AU Falcon | An EVTM page or a pin chart (the locostbuilders thread, if it returns) |
| BOB pins 48 and 50: which is SAW and which is IDM | A Scorpio EVTM page, or continuity on a BOB board |
| CPU clock and oscillator routing | [BLX3](./photo-identification.md#blx3) and [VVE4](./photo-identification.md#vve4) have cans marked `12.000` and `18.0` respectively. Identify the clock consumer and any multiplier before inferring CPU speed. |
| A serial EEPROM for immobiliser or configuration data on any EEC-V board | A board photo; a 2000 Focus is the obvious candidate ("The immobilisor is inside the ECU" [PF-I]) |
| The "two 8065s in one box" claim | A photo of the board it describes; no source names the module |

ROM-decided questions not traced yet are listed in [rom-evidence.md §5](./rom-evidence.md#5-rom-decided-questions-not-traced-yet): the injector and coil output channels per image, the KAM range, CDAN4's 36-1 input and the DUCE channels in use.

## 6. Images

The [board gallery](./images/README.md) contains **33 contributed photographs of seven modules**. The [identification notes](./photo-identification.md) connect each label to the applicable catalog entries and show which package markings can be read. The [CC BY 4.0 license and credit](./images/README.md#license-and-attribution) apply to these photographs only.

The original web survey found no reusable photographs. The HP Tuners and DIYEFI references remain descriptions from their captions, not sources for the contributed gallery.
