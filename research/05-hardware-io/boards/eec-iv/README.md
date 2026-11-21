# EEC-IV boards (8061 era): hardware catalogue

**Status:** first pass, 2026-11-21. Labels follow the corpus ([`../../../README.md`](../../../README.md)):
- **FACT**: a cited source states it, or a ROM byte, the disassembly or a headless run shows it;
- **INFERENCE**: reasoned from facts;
- **UNKNOWN**: not settled; each comes with what would settle it;
- **CONFLICT**: sources disagree.

Anything the ROM decides about the board was traced or run. Only board facts stay UNKNOWN:
population, part numbers, wiring. Two strategy-internal points are partial traces, stated in
[rom-demand.md §2](./rom-demand.md#2-injector-and-spark-channels): what RAM word 0x0430 measures
in LHBL0 (it picks the bench fire pattern), and why 91DA/93DA ignore PIP on the bench. Neither
changes what the board must have.

## Files

| File | Contents |
|---|---|
| [families.md](./families.md) | The module families. For each: hardware codes, era and vehicles, construction, chips and markings, crystal, injector and other output stages, empty pads, J3, KAM, connector |
| [schematic-xsk-e7rf-3458.md](./schematic-xsk-e7rf-3458.md) | A complete EEC-IV board schematic transcribed: 60-pin map, every driver, limp-home path, J3 |
| [custom-ics.md](./custom-ics.md) | The Ford custom IC family (HWREF), Ford's memory configurations, chip markings read from board photos, driver and glue-logic parts with datasheet notes |
| [rom-demand.md](./rom-demand.md) | What each of the 53 public EEC-IV strategies requires of the board: crystal, injector and spark channels, companion chip, ROM-port use and calibration straps, program-store size |
| [hardware-codes.tsv](./hardware-codes.tsv) | 129 rows of hardware (module type) codes with catch code, part number, vehicle, strategy, source |
| [sources.md](./sources.md) | Sources S1-S12, graded, with URLs |
| [data/](./data/), [tools/](./tools/) | Run outputs and the `boardscan` crate and scripts that made them |

## Short answer

- **Construction.** Three generations of construction are confirmed by sources:
  - two-board through-hole (Cloud);
  - mother/daughter: Cloud says "there appears to be a variety of mother/daughter board and other
    designs", and describes a limp-home (LOS) circuit "on the daughter PCB" reached through J2
    without naming the module. FACT (S9). That this is the 1987 DA1 module, whose J3 Cloud does
    name, is INFERENCE ([families.md §B](./families.md#b-second-generation-two-board-sd-the-da1-module-1986-88));
  - single boards that mix through-hole and SMT, ending in a 1996 board with surface-mount logic
    ICs but through-hole passives and a DIP EPROM.

  FACT except where marked. The E7 drawing and Cloud's pin tables use the 60-pin harness connector and the J3 card
  edge. The photographed boards show the same header and J3 fingers; their connector pins were
  not counted (INFERENCE: 60). No 8061 module with a 104-pin connector was found.
- **What varies.** The parts that vary are the ones the strategy depends on most:
  - the crystal (12, 15 or 18 MHz);
  - the RAM companion: 81C61 with an off-chip port, 81C62 with a CART, or 81C65 with the DUCE;
  - the program store (16-56 KB);
  - the number of injector stages: 2 bank stages on EFI boards, 6 or 8 on SFI boards, 4 on the
    Escort Cosworth's channel map;
  - how the EPROM's ROM-port pins are wired: as inputs (A9L) or as calibration-select straps
    (DC/LUX0, VP1, the E7 drawing).
- **Shared PCBs.** One PCB serves several hardware codes:
  - "EFI-SD20/24/30/34" on PCB 84D40512M02;
  - SFI-MA12, -12A, -13 and -15 on PCB 84D04346M02.

  FACT. The hardware code is a population variant of a shared board.

## What varies between modules

| Feature | Range seen | Evidence |
|---|---|---|
| Construction | two-board through-hole (1983-86), mother/daughter (module not named by Cloud; DA1 by INFERENCE), single board on clamp rails (1988-96), SMT logic ICs with through-hole passives and a DIP EPROM (1996 truck); 1991+ SMO/SMD/SME codes | FACT: Cloud S9; photos S1, S4, S5. INFERENCE: the mother/daughter module is DA1; SMO/SMD = SMT, from the code letters and era |
| CPU maker | Toshiba (1990), Motorola (1992), Intel (1995); all 68-lead P8061BH-type, "56EA" on the 1992 and 1995 parts | FACT, photos S1, S4 |
| Crystal | 12 MHz (1987 drawing, 1990 EFI-SD24A board; ROM: DC/LUX0, VP1, L2L, 8SD, Falcon 87DA/90DA, 0DDB, first-generation T23B/LA/LB2); 15 MHz (1992 and 1996 boards; most ROMs, including first-generation T23A and AA); 18 MHz (ROM: CBAZ0 HUG2, CZAW0 W4D2, CZAJL DZA1). In DC/LUX0 the choice is a calibration byte, not code | FACT: photos, drawing, [rom-demand.md §1](./rom-demand.md#1-crystal-the-master-timer-tick-each-image-is-built-for) |
| RAM / KAM companion | 6303 + 8361 (first generation, ROM-inferred); 81C61-A (1987, 1990); 81C62A (1992, 1996); 81C65 (1994-95 DUCE strategies, ROM-inferred) | FACT (photos, Cloud), INFERENCE (ROM windows) |
| Program store | 8361 mask ROM (first gen), 8763 32 KB, 87C66-class 56 KB; ROM checksum ranges 16, 32, 40, 48, 56 KB | FACT ([rom-demand.md §5](./rom-demand.md#5-program-store-size-the-image-checks)) |
| Injector stages | 1 channel (2.3 turbo, first gen); 2 bank stages (all EFI codes); 6 (SFI-MA13); 8 (SFI-MA12); 4 SEFI channels (Escort RS Cosworth) | FACT: E7 drawing (2), S7 (6 on SFI-MA13), ROM runs (channels). INFERENCE: 8 on SFI-MA12, from the A9L ROM's eight injector channels and the ten clamp positions in the A9P photo; no source states the SFI-MA12 driver count |
| Spark output | SPOUT on HSO 5 (GUFB-map boards, bank-fire boards) or HSO 8 (0-7-map boards); SAW from the same pin on EDIS calibrations | FACT ([rom-demand.md §2](./rom-demand.md#2-injector-and-spark-channels), [ignition-by-strategy.md](../../../09-calibrations/ignition-by-strategy.md)) |
| Low-side outputs | E7 board: TIP121 Darlingtons (fuel pump, STO, ISC), two "QDD" quad drivers (EVR, AM, CANP, speed control), transmission Darlingtons on option connectors. DUCE boards: 8 PWM outputs from the 81C65. A9L: five extra outputs on the 81C61 off-chip port. LHBL-family trucks: an 8-bit serial output expander on that port | FACT (drawing; ROM) |
| Optional circuits | knock, two-speed fan, cruise, transmission, VSS input type: fitted or left as empty pads per hardware code | FACT (S7 statements; E7 option connectors) |
| ROM-port wiring | inputs (A9L: Ecadi, FPM) or calibration-select straps (E7 "CALIB SELECT MODULE"; DC/LUX0 and VP1 code) | FACT ([rom-demand.md §4](./rom-demand.md#4-the-rom-port-0x0930-and-calibration-select-straps)) |
| Limp-home hardware | 14538/74001MC monostable + 54157/74HC157 output multiplexer (1987-96 OCP boards); 81C65 HLOS (DUCE boards) | FACT (drawing, Cloud, photos, HWREF) |

## What is common

- **CPU and memory bus.** A 68-lead 8061 on the MBus, with Ford custom memories that carry their own
  slave program counters. No address decoding. FACT (HWREF §2-3).
- **J3.**
  - The 30-way card edge has the same pin functions on the 1987 DA1 (Cloud Table 15) and the E7
    drawing. FACT.
  - EPROM disable is J3-16 (10 k pull-up), the dump strobe J3-22, PAUSE J3-8 and HLOS/LOS J3-4.
    FACT.
  - J3 fingers are visible on the A9P and EFI-SD24A boards. FACT (photos).
- **Keep-alive memory.**
  - It is the RAM companion chip on its own KAPWR-derived 5 V: KA5V on the E7 drawing, the 81C61
    KAPWR pin, KAVDD on the 81C65. FACT.
  - The first generation used a 6303 instead. FACT (HWREF).
- **Connector positions common to every source.** FACT for the E7 drawing; the A9L table (Cloud)
  agrees on the same pins:
  - 1 KAPWR, 37/57 VPWR, 40/60 PWR GND, 20 CASE GND, 46 SIG RTN, 26 VREF;
  - 56 PIP, 4 IDM, 36 SPOUT, 16 IGN GND;
  - 17 STO, 48 STI, 22 FP, 21 ISC/BPA;
  - 58/59 injector bank 1/2, 7 ECT, 25 ACT, 47 TP, 45 MAP.
- **No program-store writes from the strategy.** The 8061 images write only to the calibration-
  and engineering-console addresses (0xC000, 0xE003), never in a pattern that would program an
  87F66 ([rom-demand.md §6](./rom-demand.md#6-program-space-writes)). FACT for the images.
  - The boards are UNKNOWN: the 1990 EFI-SD24A board carries at least two identical 8-pin parts
    marked "190502" (package DIP-8 or SOIC-8, not certain from the photo) whose function is not
    identified (S1). INFERENCE: several identical copies make a lone configuration EEPROM less
    likely than a common analogue part (comparator or op-amp). A parts list or a datasheet match
    for that marking would settle it.

## What limits running another cylinder count's strategy on a module

- **Within one strategy, cylinder count is calibration.** CBAZ0, GSALC and GSALI each run 6 and 8
  cylinders from one code. FACT (runs: P5X0/HUG2, W1M/E1X, M2Y/X2P). The limits are therefore on
  the board, and in how the board was wired for the strategy family it was built for.

Each limit pairs what the strategy needs (FACT from the ROM) with what the board has:

| # | Limit | Strategy side (FACT) | Board side | Consequence |
|---|---|---|---|---|
| 1 | **Injector stages fitted** | 8-cyl SEFI uses 8 HSO channels; 6-cyl uses 6; bank fire uses ch6 and ch7 | 2 stages on EFI boards (E7 drawing, FACT); 6 on SFI-MA13 (S7, FACT as stated) on the same PCB as SFI-MA12 (S7, FACT); 8 on SFI-MA12 (INFERENCE: A9L ROM uses 8 channels; the A9P photo shows 10 clamp positions) | INFERENCE: a GUFB (8-cyl) image on an SFI-MA13 (T-bird SC) module has no stage behind HSO ch3 and ch8, the two channels GURE leaves unused. Two cylinders get no fuel unless the empty pads are populated |
| 2 | **Channel-to-stage wiring** | GUFB map: injectors on 0-4 and 6-8, SPOUT on 5. 0-7 map: injectors on 0-7, spark on 8 | E7 drawing (a bank-fire board): HSO5 → SPOUT stage, HSO6/7 → bank stages (FACT). On SFI boards, ch5 → SPOUT is INFERENCE from the A9L code and the GUFB map; no SFI board has been traced | INFERENCE: a 0-7-map strategy on a GUFB-map board sends an injector pulse to the ignition module and its spark to an injector stage. The two families cannot share a board without rewiring |
| 3 | **Bank-fire board, sequential strategy** | SEFI strategies pulse ch0-5 or ch0-8 | EFI boards wire only ch6/ch7 to injector stages, each feeding a bank (FACT, E7) | INFERENCE: only the injectors on ch6/ch7 ever fire. The reverse (a bank-fire strategy on an SFI board) fires only the two injectors behind ch6/ch7 |
| 4 | **Crystal** | images are built for 3.0, 2.4 or 2.0 µs ticks; the same strategy can exist in two builds (CBAZ0, CZAW0); DC/LUX0 pick the tick from a calibration byte | 12 MHz and 15 MHz boards photographed; 81C65 boards take a 15-20 MHz EOSC (HWREF) | INFERENCE: a mismatched image scales every CPU-timed quantity by 1.25 or 1.2: RPM, pulse widths, dwell, spark angle, the 1 ms tick. Whether the DCL baud rate scales too depends on the CART's clock source, which is UNKNOWN |
| 5 | **Companion chip** | DUCE strategies write 0x0940-0x096E; OCP strategies write 0x092F | 81C61/62 has the OCP and no DUCE; 81C65 has the DUCE and no OCP (HWREF) | INFERENCE: outputs on the missing port never reach a pin. An OCP strategy on an 81C65 board never feeds the HLOS count, so the board drops into HLOS within at most 196.6 ms at 18 MHz, about 236 ms at 15 MHz (HWREF §17: 196.6 ms "for an EOSC crystal frequency of 18 MHz"; the timeout is a count of states, so it scales with the clock) |
| 6 | **Ignition interface** | Only in strategies that have a SAW path: SAW when the ignition-type byte is ≥ 4 (ANY1, ANTI, VET1, GSAL) or a guard byte is non-zero (GUFB/GUF1 Hphidres, GURE), else SPOUT, on the same HSO channel (FACT, [ignition-by-strategy.md](../../../09-calibrations/ignition-by-strategy.md)). TFI strategies with no SAW code (CBAZA, AHACA/B, LHBL, LA3, PE and others) need a different image for EDIS | the same pin-36 stage (E7: hybrid, 390 Ω, 24 V zener) | INFERENCE: for strategies with a SAW path, a TFI/EDIS swap is a calibration change, not a board change. The 1992 F-250 I6 report (S4, 2024) describes two modules. (a) A 5.8 V8 module ran the I6 "but not good" ("missing 2 cylinders really confused the V8 ECU"): FACT that it was reported. INFERENCE: a cylinder-count calibration mismatch between two bank-fire truck modules; it says nothing about limits 1 or 3. (b) A module "for a 4.0L V6 with EDIS ignition" "ran the engine fine till I put the SPOUT back in and it stalled": FACT that it was reported. INFERENCE: the fuelling side of a same-cylinder-count module was good enough, and the failure was the ignition type (an EDIS SAW pulse read by a TFI as SPOUT). That bears on this limit |
| 7 | **Input routing** | GHAJ0 reads CID on HSI 6. A9L reads CID on HSI 5 and VSS on HSI 6 ([edis-native README §2](../../edis-native/README.md)) | E7 board: VSS differential receiver → HSI 5, BOO → HSI 6 (FACT) | INFERENCE: a strategy expecting CID or VSS on a different HSI pin gets the wrong signal. Sequential timing then runs unsynchronised (A9L still runs without sync, [engine-sim-a9l.md §5.4](../../engine-sim-a9l.md)) |
| 8 | **Program store and calibration straps** | checksum ranges up to 56 KB; VP1 holds 8 calibrations picked by ROM-port straps | 32 KB 8763 boards; RP pins wired as inputs or straps | INFERENCE: an image larger than the board's store needs a J3 emulator. A multi-calibration image picks whichever calibration the board's RP levels select |

- **Empty driver pads on 4-cylinder boards.** The question was whether 4-cylinder boards have room
  for 6 or 8 injector drivers. No source shows it.
  - The only "room for more" that is evidenced is the 6-driver SFI-MA13 build on the 8-driver
    84D04346M02 PCB (S7 + ROM). INFERENCE.
  - The 4-cylinder SEFI case is the Escort RS Cosworth (SMD-190/490). Its board is UNKNOWN.
  - The US 4-cylinder modules (EFI-MA35C, EFI-MA39C, EFI-SD8A) are bank-fire builds. INFERENCE: a
    bank-fire board is drawn for two injector stages.

## Still UNKNOWN, and what would settle it

| Question | What would settle it |
|---|---|
| Do SMD-190/490 (Escort RS Cosworth) boards have pads or stages for injectors 5-8, and which HSO channels reach them? | a component-side photo of an SMD-190 or SMD-490 board, plus continuity from HSO 4-7 (CPU pins 9, 8, 7, 6) to the driver pads |
| Are the SFI-MA13 (T-bird SC) driver positions behind HSO ch3 and ch8 empty pads? | a close photo of the driver rail of an L0E1/C0S/A0H0 board, or eectuning attachment id 31 |
| What is on EFI-MA35C/35G/39C boards (M0M2, X1L, C1A1/D1L1): number of injector stages, empty pads, crystal, RAM chip? | component-side photos; the ROM already gives 15 MHz and an 81C61/62 |
| What is on an SMO-101 board, for 6- vs 8-cylinder T-birds (GSALI, GSALC)? | photos of a 3.8 SC and a 5.0 SMO-101 board |
| What is on an SMD-333/331 board (CBAZA, VET1), and does it carry one 8061 + 81C65, as the ROM implies? Is there any dual-8065 1994 module (CF-DUAL)? | a photo of any 1994-95 Mustang 5.0 module |
| What is on an EMA-100 board (BOA Cosworth): chips, crystal, companion chip, driver count? | an opened EMA-100 photo, and a J3 read of 1GAA/1GAB/BABY |
| First generation (1983-86): chips, J3 presence, connector size | a photo and the EVTM page of a 1984-86 SVO or Merkur (EFI-TC/TC5) module |
| What are the "V4" injector drivers (an MC3484 variant?), the "QDD" quad drivers, and the Ford numbers 74001MC, 71001FB, 70019BB, 71004SE, 70159FB, 90501? | a Ford-to-industry cross-reference, or reading the die/house markings on desoldered parts; the full MC3484 datasheet for the suffix list |
| Do injector stages peak-and-hold or saturate? | a scope trace of an injector pin with a 14 Ω injector, and the MC3484 datasheet's full text |
| Which vehicle and part number is schematic XSK-E7RF-3458-A1? | the original document's cover sheet, or a matching board's PCB number |
| Is the 81C62A on the 1992 EFI-SD47B board what enables DCL on 1992+ trucks? | a DCL session with that module, or its ROM |
| What are the 8-pin parts "190502" on the EFI-SD24A board (at least two; an EEPROM is unlikely)? | a datasheet match for the marking, or reading the part on a desoldered board |
| Does the 81C62 CART take its baud clock from the CPU crystal, so that DCL baud scales with a crystal mismatch? | HWREF chapter on the 81C62 CART clock input, or a DCL capture from a 12 MHz board |
| Is there a 104-pin 8061 module? | a label or connector photo of a 1994-95 Mark VIII (CZAJL) module |
