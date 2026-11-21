# EEC-IV module families (8061 era): what is on each board

**Status:** 2026-11-21. Labels: FACT, INFERENCE, UNKNOWN, CONFLICT, each with its source. Source
numbers S1-S12 are in [sources.md](./sources.md). Strategy-side facts (crystal, channels,
companion chip) are in [rom-demand.md](./rom-demand.md). Hardware codes are listed in
[hardware-codes.tsv](./hardware-codes.tsv).

## 0. How modules are named

- **Labels.** A module label carries "EECIV", the hardware code, the 12A650 part number and the
  catch code. FACT, label photos:
  - S1: "EECIV EFI-SD24A / F0TF-12A650-BHA / … U0C";
  - S4: "EFI-SD47B / F2TF-12A650-BMA … EEC-IV".
- **The hardware code is the board build.** The catch code is the calibration.
  - FACT, 09-calibrations [strategy-structure.md](../../../09-calibrations/strategy-structure.md):
    "Hardware code | Module electronics".
  - FACT (S1): one PCB artwork carries several hardware codes. The EFI-SD24A board's silkscreen
    reads **"EFI-SD20/24/30/34"** with PCB number **"84D40512M02"**.
  - FACT (S7): the SFI-MA12, SFI-MA12A, SFI-MA13 and SFI-MA15 modules all carry PCB **84D04346M02**,
    with different parts fitted.
- **INFERENCE.** A hardware code names a population variant of a shared PCB. The PCB number
  (84Dxxxxx) is printed on the board, not on the label.
- **Ford board part numbers.** One 1992 board is marked "F0TF-14A608-AG" (S4). FACT. INFERENCE:
  14A608 is a Ford base number for the bare or populated circuit board. UNKNOWN which.

## 1. Summary table

| Family | Hardware codes | Era, vehicles | Construction | CPU / store / RAM | Crystal | Injector stages | Evidence |
|---|---|---|---|---|---|---|---|
| A. First generation | EFI-TC, EFI-TC5, EFI-VM100-120, EFI-SD8A, EFI-SD10, EFI-SD1xx (Europe) | 1983-89: 2.3 turbo (SVO, Merkur, T-bird), Granada/Sierra, 1988-89 2.3 Ranger/Mustang | "two board design with through hole soldered components" (Cloud, S9) | INFERENCE: 8061 + two 8361 + 6303, or 8762 + 81C61-B (RAM pages only; §A) | ROM: 12 MHz for 8SD, T23B (LA3 family), LA, LB2; 15 MHz for T23A (PE family), AA | 1 channel (2.3 turbo) or 2 banks (AA, 8SD), ROM | ROM only; no board photo |
| B. Second-generation SD, two-board | EFI-SD (US 1986-88), the DA1 module | 1986-88 Mustang 5.0 SD (DA1/E7SF-12A650-A1B) | Cloud describes "a variety of mother/daughter board" designs and an LOS circuit "on the daughter PCB" via J2, module not named (FACT); that DA1 is one is INFERENCE | P8061BH-3, D8763-1, 81C61-A (Cloud parts list, module not named; DA1 by INFERENCE) | 12 MHz (ROM: DC/LUX0, set by calibration byte 0x8E13) | 8 SEFI channels (ROM) | S9, ROM |
| C. E7 schematic board | UNKNOWN code | 1987-type truck/automatic (INFERENCE) | one board + option connectors J8-J10 | 8061, 32K ROM/EPROM, RAM-I/O | 12 MHz (drawing) | **2** "V4" bank drivers | S1-S3 |
| D. SFI-MA (Fox Mustang / T-bird SC / Falcon) | SFI-MA12, -12A, -13, -15 | 1988-93 Mustang 5.0 (GUFB family), 1989-90 T-bird SC (GURE), Falcon (1DDB/1DHA) | one board, PCB 84D04346M02 (also 84D43110T03); ten clamp positions on two rails (A9P photo; that each holds a TO-220 is INFERENCE) | 68-lead 8061, labelled EPROM, RAM (S5) | 15 MHz (ROM) | 8 (SFI-MA12/12A, INFERENCE from the A9L ROM and the photo); **6** (SFI-MA13, S7) | S5, S7, ROM |
| E. EFI truck / van | EFI-SD20, -24, -30, -34 (one PCB), EFI-SD42, EFI-SD47B | 1990-96 F-series, Bronco, E-series, 4.9/5.0/5.8 | one board on clamp rails; mixed through-hole and SMT | Toshiba / Motorola / Intel 8061, 81C61-A then 81C62A | 12 MHz (1990), 15 MHz (1992, 1995) (photos) | 2 banks (ROM: JOY0 = EFI-SD42) | S1, S4, ROM |
| F. EFI-MA 2.3/3.0 | EFI-MA35C, EFI-MA35G, EFI-MA39C | 1990-93 Ranger 2.3 (M0M2) and 3.0 (X1L), 1992-93 Mustang 2.3 (C1A1/D1L1) | UNKNOWN | UNKNOWN | 15 MHz (ROM) | 2 banks (ROM) | S7, ROM |
| G. Late US SMT, OCP type | SMO-101, SMO-104, SMD-112 | 1991-92 T-bird 5.0/3.8 (GSALC, GSALI), 1992 Crown Victoria 4.6 | UNKNOWN (no photo) | ROM: 81C61/81C62 (writes 0x092F) | 15 MHz (ROM) | 8 or 6 SEFI channels (ROM) | S7, ROM |
| H. Late US SMT, DUCE type | SMD-331, SMD-333 (and the CBAZ0/AHAC truck, CZAW0, CZAJL boxes, codes UNKNOWN) | 1994-95 Mustang (CBAZA), Explorer 4.0 (VET1), trucks, T-bird SC (CZAW0), Mark VIII (CZAJL) | UNKNOWN | ROM: 81C65 RAM/CART/DUCE | 15 or 18 MHz (ROM) | 8, 6 SEFI channels on the 0-7 map (ROM) | S7, S8, ROM |
| I. European late | CSD-201, SMO-270, SME-1xx/4xx/5xx, SMD-190, SMD-286, SMD-357/457/490/586, ESD-402, EMA-100 | 1991-99 Escort, Fiesta, Mondeo, Sierra, Scorpio Cosworth (EMA-100), Escort RS Cosworth (SMD-190/490) | UNKNOWN | ROM (GHAJ0 only): 81C65 DUCE | 15 MHz (GHAJ0) | 4 SEFI channels (GHAJ0) | S8, ROM |
| J. 1996 F-350 (late EEC-IV truck) | UNKNOWN code | 1996 | SMT logic ICs, through-hole passives, DIP EPROM | Intel P8061BH "56EA", SOIC 81C62A, 74HC157N | 15 MHz | UNKNOWN | S4 |

## A. First generation (1983-89)

- **Construction.** "the earliest using a fairly simple two board design with through hole
  soldered components". FACT, Cloud (S9). No board photo was found. What would settle it: a photo
  of a 1984-86 SVO or Merkur module (EFI-TC5, catch PE/PK1).
- **Memory set, from the ROM.** PE, LA3, LA, LB2, AA and 8SD use RAM pages 0x01-0x02 and 0x08 or
  0x0B only, and never touch the 0x09xx window. FACT, dcl-research `scan.tsv`.
  - INFERENCE: HWREF's first-generation set (two 8361 ROM/RAMs with RAM at 0100-01FF, plus a 6303
    KAM in 0800-0BFF), or its 8762 + 81C61-B alternate.
  - **AA** (1985 Granada 2.8) is an 8 KB file: one 8361's worth. FACT (catalogue size).
  - **8SD** checksums 2000-5FFE (16 KB). FACT.
- **Crystal, from the ROM.** FACT (RPM division in the listing, checked by a run;
  [rom-demand.md §1](./rom-demand.md#1-crystal-the-master-timer-tick-each-image-is-built-for)):
  - 12 MHz: T23B (LA3 family), LA, LB2, 8SD;
  - 15 MHz: T23A (PE family), AA.

  So first-generation boards came with both crystals. INFERENCE: the two 2.3 turbo strategies
  were built for different boards.
- **Injector stages, ROM.**
  - The 2.3 turbo strategies (T23A, T23B) pulse one channel, ch6, once per PIP.
  - AA and 8SD pulse ch6 and ch7 as banks.

  FACT (runs).
- **J3.** UNKNOWN whether first-generation boards have J3. INFERENCE (HWREF Figure 2-2): yes; the
  development tools attach there on every configuration.
- **KAM.** INFERENCE: a 6303 on its own KAPWR supply (HWREF ch.13: "Power is continuously applied
  to the keep-alive memory").

## B. Second generation, two-board SD (the DA1 module, 1986-88)

- **Identity.** Cloud's J3 and parts tables are "derived from the J3 Test Port on a SD unit for an
  '87 Mustang (DA1 / E7SF-12A650-A1B)". FACT (S9). DA1 is in the corpus as LUX0/DA1 (v3-ee58d488).
- **Parts list.** FACT that Cloud eectec10 prints this "MCU PARTS LIST"; it names no module.
  INFERENCE that it is the DA1's: its IC4 = 74001MC agrees with the DA1 J3 table's "IC4-74001
  pin 13".

  | Ref | Part | Description | Package |
  |---|---|---|---|
  | IC1 | P8061BH-3 | CPU | 68-pin |
  | IC2, IC9, IC10 | 74003PC | — | 16-pin DIP |
  | IC4 | 74001MC | — | 16-pin DIP |
  | IC5, IC6 | 71001FB | — | 16-pin DIP |
  | IC7 | 81C61-A | RAM-I/O | 24-pin DIP |
  | IC8 | D8763-1 | EPROM | 24-pin DIP |
  | IC13 | 7007FB | — | TO-92 |

- **Daughter board.** Cloud's LOS text: "The CPU's watchdog timer provides pulses on pin 18
  (J2-15) which periodically retrigger multivibrator IC7 (74001MC) on the daughter PCB". FACT (S9)
  that Cloud describes a daughter-PCB LOS circuit. The LOS section names no module; Cloud's
  overview says only that "there appears to be a variety of mother/daughter board and other
  designs". **INFERENCE** that the DA1 is a mother/daughter module with LOS on the daughter PCB.
  What would settle it: a photo of an opened DA1 (E7SF-12A650-A1B) module.
- **CONFLICT on designators.** The parts list has IC7 = 81C61-A and IC4 = 74001MC. The J3 table
  says J3-4 goes to "IC4-74001 pin 13". The LOS text puts the 74001MC at "IC7 … on the daughter
  PCB" and names IC1 70002BB and IC3/IC6 71001FB.
  - INFERENCE: the LOS text numbers the daughter board's own parts, or comes from another module.
  - What would settle it: a photo of both boards of a DA1 module.
- **LOS outputs.** FACT (Cloud): injector banks 1 and 2 get "fixed pulse width, triggered by PIP";
  the fuel pump relay is ON and STO is ON; EGR, ISC, AM1/AM2 and other solenoids are OFF.
  "pin # 53, not populated". INFERENCE: pin 53 is a connector position the module Cloud describes
  leaves empty; that this is the DA1 is INFERENCE as above.
- **Clock.** The DC/LUX0 code holds both 12 MHz and 15 MHz timer constants and picks them with
  calibration byte +0x13. All five DC/LUX0 images have one calibration, with that byte 0, so they
  run at 12 MHz (3.0 µs) whatever the ROM-port straps read. FACT
  ([rom-demand.md §1](./rom-demand.md#1-crystal-the-master-timer-tick-each-image-is-built-for)).
  It agrees with a 12 MHz crystal on the DA1 board. INFERENCE; no photo shows it.
- **J3.** FACT: present. Cloud's Table 15 is from this unit.
- **KAM.** FACT: the 81C61 has a KAPWR pin (Cloud Table 6: pin 7 "KAPWR").

## C. The E7 schematic board (XSK-E7RF-3458-A1)

Full transcription: [schematic-xsk-e7rf-3458.md](./schematic-xsk-e7rf-3458.md). In short, FACT
from the drawing:
- 8061 with a **12 MHz** crystal;
- RAM-I/O with keep-alive supply KA5V from KAPWR;
- 32K ROM or 32K/16K EPROM with "CALIB SELECT MODULE" jumpers on the ROM port;
- **two** injector bank drivers (IC15/IC16 "V4", 36 V clamps) on pins 58/59;
- SPOUT from HSO5 through a hybrid;
- TIP121 stages for STO, fuel pump and ISC;
- two "QDD" quad drivers for EVR, AM, CANP, speed control and CPU-OK;
- a 54157 + 14538 limp-home path;
- transmission outputs on option connectors J8-J10.

## D. SFI-MA family (Fox Mustang 5.0, T-bird SC 3.8, Falcon)

- **One PCB.** "The circuit boards have a part number on them located between the 2 chips in the
  lower left hand corner. This number is 84D04346M02 on all of them except for one of the A9Ls,
  this has 84D43110T03. The layout of the components is identical on all the 84D0436M02 boards."
  The 84D43110T03 differs "around the 2 small chips on the right side just under the injector
  drivers". FACT (S7, xd41efisc, Dec 2010).
- **Codes.** FACT (S7):
  - A9L = SFI-MA12;
  - A3M1 = SFI-MA12A;
  - L0E1 and C0S (GURE) = SFI-MA13;
  - 1DDB and 1DHA (Falcon) = SFI-MA15.

  xanthe (S8) gives SFI-MA12A for A9L, A9P and X3Z. CONFLICT for A9L. INFERENCE: both builds were
  used.
- **Population differences.** FACT (S7, forum statements, no photo kept):
  - "The GURE ECUs have more hardware on them for things like Cruse control, Knock Sensor, SIL,
    2 speed fan, DIS, Auto Shock Control etc. The GUFBs have all the locations for the extra
    hardware but nothing there."
  - "The Aussie ECUs have even less hardware on them than the GUFBs."
  - "the hardware is there for a single speed fan only" on A9L, and "2 different A9Ls … have
    slightly different board layout".
  - SFI-MA12 vs SFI-MA12A: "minor changes to some capacitors and a resistor network … re-siting of
    a transistor near the central fixing screw" (sailorbob).
- **Injector drivers: 8 vs 6.**
  - T-bird SC modules "only have 6 injector drivers". FACT (S7, xd41efisc).
  - The GURE ROM drives injectors on HSO 0, 1, 2, 4, 6 and 7, the GUFB map without ch3 and ch8.
    FACT (rom-demand.md §2).
  - INFERENCE: on SFI-MA13 boards the driver positions behind HSO ch3 and ch8 (A9L's INJ7 and INJ8)
    are empty pads on the same PCB.
  - What would settle it: a close photo of an SFI-MA13 board's driver rail. A copy may survive in
    eectuning attachment 31 ("pic of his L0E1"), which needs a forum login (403 here).
- **Board view.** FACT, the A9P photo (S5, 568×426, read by me):
  - two clamp bars, top and bottom, with five clamp positions on each (ten in all). The device
    bodies are hidden under the clips. INFERENCE: each holds a TO-220 power device;
  - a 68-lead square CPU in the centre right;
  - a crystal can;
  - two DIPs at the lower right, the upper with a Ford label "… © Ford Motor Co 1989";
  - the J3 card edge on the right (marked by the photographer).
  - INFERENCE: eight of the ten positions hold the injector drivers. The other two are UNKNOWN (fuel
    pump, ISC and SPOUT are candidates).
- **Outputs, from the ROM (A9L).** FACT ([engine-sim-a9l.md](../../engine-sim-a9l.md),
  [ports-sto-path.md](../../hsi-koeo-research/ports-sto-path.md)):
  - HSO: 8 injectors on 0-4 and 6-8; SPOUT on 5; KTS on 9 (unused on A9L);
  - LSO: bit 2 EVR, bit 3 ISC (1 ms delta-sigma PWM), bit 5 STO, bit 7 fuel pump;
  - BIDI: IO0 PSPS input, IO1 CANP;
  - off-chip port 0x092F bits 0-4: ShLight, AM1, AM2, Fan, Hi_fan;
  - ROM port 0x0930: bit 0 Ecadi, bit 2 FPM.
- **Crystal.** 15 MHz. FACT (ROM: 1 ms tick 0x1A1).
- **KAM.** INFERENCE: the 81C61's 2 KB RAM on KAPWR, as on the E7 drawing and in
  [`../../../04-memory-map/kam-and-adaptive.md`](../../../04-memory-map/kam-and-adaptive.md).

## E. EFI truck and van family (1990-96)

- **EFI-SD24A** (S1, photos read by me). Label "EECIV EFI-SD24A / F0TF-12A650-BHA /
  60E524AF05 18743-281", catch **U0C**. FACT:
  - **PCB silk:** "(M) © 1989" (Motorola logo), "M.Y.90", "84D40512M02",
    **"EFI-SD20/24/30/34"**.
  - **Chips:**
    - Toshiba-logo CPU "4899-1 RL / 76006CN 180S11";
    - Motorola "81C61-A / 5003SC111 / 9311T02";
    - a brown ceramic 24-pin program store under a "© Ford Motor Co 1989" label;
    - crystal **"12.00"** (12 MHz);
    - Ford-numbered DIPs "70159FB", "90501 C" and "90501 0";
    - at least two identical 8-pin parts marked "190502 / KKDV / 185 8946", side by side
      (package DIP-8 or SOIC-8, not certain from the photo). INFERENCE: several copies make a lone
      configuration EEPROM unlikely; a comparator or op-amp is more likely.
  - **Power devices:**
    - a four-position clamp bar along the connector-side edge;
    - TO-220 devices on the opposite edge, including Motorola "C4S47 K 9002" (removed and held
      up, 3 leads) and "D4574 R001".
  - **The poster's trace:** "I believe it is the 3-4 shift solenoid".
  - **J3:** visible as card-edge fingers at the lower board edge.
- **EFI-SD42**, 1994 F-150 5.0 SD, catch **JOY0**, F4TF-12A650-AVA. FACT (S4, poster text):
  - two units, both with board text "84D42512M03";
  - three electrolytic capacitors (47 µF 16 V, 10 µF 63 V, 47 µF 16 V).
  - JOY0 is in the corpus (v3-6c2c1f41). Its ROM drives two bank channels (6, 7), 15 MHz, and the
    81C61/62 off-chip port. FACT (rom-demand.md).
- **EFI-SD47B**, F2TF-12A650-BMA (1992). FACT (S4, photo read by me, 2000×1500):
  - **Board marking:** "F0TF-14A608-AG".
  - **Chips:**
    - Motorola-made **P8061BH "56EA" (1992 date code 9228)**;
    - Motorola **81C62A** (RAM/CART: the DCL-capable part);
    - crystal **15 MHz** ("15 / SF-AA / NDK9227") and a small 4-pin oscillator can;
    - Ford logic **74001MC** (IC4), **71001FB** (IC17), **70019BB** (IC27);
    - a multi-lead power package **"71004SE"** on the top rail.
  - **Clip positions:** eight on each long rail. Whether each holds a device cannot be read from
    the photo.
  - The board carries a "TEST PATTERN" area at its lower right.
- **1996 F-350** (S4, photo read by me). FACT:
  - surface-mount logic ICs (CPU flatpack, SOIC 81C62A and logic), with through-hole passives
    (axial resistors and diodes, radial electrolytics) and a ceramic DIP EPROM;
  - **Intel** P8061BH "56EA" (date 9519);
  - SOIC **P81C62A**;
  - **74HC157N**;
  - 15 MHz can;
  - Ford-numbered SOICs;
  - large clamp-mounted power devices along one side.
  - J3 location: an opening in the housing at the board edge. INFERENCE: J3 window.
- **Cross-module experience.** FACT that it was reported (S4, page 5, poster Eddiec1564, May 2024,
  a 1992 F-250 with the I6; quote as re-fetched by the verifier, the page returns 403 to this
  session): "I put in a ECU I had laying around for a 5.8L V8 engine. The I6 engine did run but
  not good( missing 2 cylinders really confused the V8 ECU). I then tried another ECU, It ran the
  engine fine till I put the SPOUT back in and it stalled. I found out that ECU was for a 4.0L V6
  with EDIS ignition …"
  - Two modules, two observations:
    - **5.8 V8 module:** ran the I6 poorly. INFERENCE: a cylinder-count calibration mismatch
      (8-cylinder PIP and fuel arithmetic on a 6-cylinder engine) between bank-fire truck boards.
    - **4.0 V6 EDIS module:** ran the I6 well with SPOUT disconnected, stalled with it connected.
      INFERENCE: a same-cylinder-count calibration fuelled the I6 adequately, and the failure was the
      ignition type: the EDIS calibration's SAW pulse read by the I6's TFI as SPOUT.
  - INFERENCE: bank-fire truck boards are electrically close enough to start another engine. The
    strategy's cylinder count, and SPOUT vs SAW, decide whether it runs well.
- **"Gen 2" claim.** One poster: "the 'Gen 2 EEC-IV', which came around 92 or 93 … added support
  for live serial datastream through the diagnostics port". FACT that it was said (S4).
  - It agrees with the 81C62A seen on the 1992 board.
  - It also agrees with the corpus finding that 19200-baud DCL code sits in OCP-group strategies,
    which need an 81C62 to have a CART
    ([dcl-by-strategy.md](../../../06-diagnostics/dcl-research/dcl-by-strategy.md)).

## F. EFI-MA 2.3 and 3.0 (Ranger, Mustang 2.3)

- **Codes.** FACT:
  - M0M2 (1990 Ranger 2.3) = EFI-MA35C;
  - X1L (1991 Ranger 3.0) = EFI-MA35G;
  - C1A1 and D1L1 (1992-93 Mustang 2.3) = EFI-MA39C.

  Sources: S7 and the catalogue.
- **ROM.** FACT (rom-demand.md):
  - two bank channels (6, 7) for both the 4- and 6-cylinder engines;
  - SPOUT ch5 (TFI);
  - 81C61/81C62 off-chip port;
  - 15 MHz;
  - C1A1, M0M2 and X1L run DCL at 19200 baud, which needs an 81C62 CART.
  - The M0M2 and C1A1 type bytes select SAW when patched to 4: "Flip to 4: SAW on ch5 (tested)"
    ([ignition-by-strategy.md](../../../09-calibrations/ignition-by-strategy.md)).
- **Board.** UNKNOWN. No photo was found. In particular, **whether a 4-cylinder EFI-MA39C or
  EFI-MA35C board has pads for more than two injector stages is UNKNOWN.**
  - INFERENCE: these are bank-fire builds like family C/E, so the board is drawn for two injector
    stages, not 4-8.
  - What would settle it: a component-side photo of an EFI-MA39C (C1A1/D1L1) and an EFI-MA35G
    (X1L) board.

## G. Late US SMT, off-chip-port type (SMO-101, SMO-104, SMD-112)

- **Codes.** FACT (S7):
  - SMO-101 on 1991 and 1992 Thunderbird 5.0 (L1C = GSALC, H2M1 = GSALI);
  - SMO-104 and SMD-112 on 1992 Crown Victoria 4.6.
- **ROM.** FACT (rom-demand.md):
  - GSALC and GSALI each serve 6 and 8 cylinders from one code (W1M/E1X, M2Y/X2P) on the 0-7 map,
    spark on ch8;
  - the off-chip port 0x092F, so an 81C61/81C62;
  - 15 MHz;
  - 19200-baud DCL.
  - On the 6-cylinder images, HSO ch6 is set about 50 times a second and never cleared, so ch6 is
    not an injector there.
- **Board.** UNKNOWN (no photo). What would settle it: photos of SMO-101 boards from a 3.8 SC
  (6-cylinder) and a 5.0 (8-cylinder) T-bird, to see whether the two extra injector stages are
  fitted.

## H. Late US SMT, DUCE type (1994-95)

- **Codes.** FACT:
  - J4J1 (CBAZA, 1994-95 Mustang Cobra) = **SMD-333** (S8 and catalogue);
  - VET1 (1994 Explorer 4.0 auto) = **SMD-331** (S7).
  - The corpus catalogue lists VET1's vehicle as UNKNOWN, so this is new. VET1's ROM is EDIS-6
    with six SEFI channels, which fits an Explorer 4.0.
- **ROM.** FACT (rom-demand.md):
  - DUCE writes (81C65), no off-chip port;
  - injector channels on the 0-7 map;
  - spark on ch8;
  - 15 MHz (CBAZA, AHACA/B, CBAZ0 P5X0, CZAW0 T4J1, VET1) or 18 MHz (CBAZ0 HUG2, CZAW0 W4D2,
    CZAJL DZA1);
  - 56 KB program store (checksum to 0xFFFC/0xFFFE).
- **Cylinder variants in one code.** FACT: CBAZ0 HUG2 (8) and P5X0 (6); CZAW0 (6) keeps ch6 and
  ch7 cleared.
- **Board.** UNKNOWN (no photo). INFERENCE from HWREF: the 81C65 also supplies the CPU clock (EOSC,
  15-20 MHz) and the HLOS limp-home outputs, replacing the 14538/74157 circuit of families C-E.
  - What would settle it: a photo of an SMD-333 board (any 94-95 Mustang 5.0).
- **Dual 8065 claim.** chipsetc.com says some 1994 EEC-IV modules carry two 8065s
  ([`../../../00-index/CONFLICTS.md`](../../../00-index/CONFLICTS.md) CF-DUAL). UNKNOWN; not
  confirmed by any photo. Every 1994-95 8061 image here runs on one CPU's address map. FACT (runs).

## I. European EEC-IV

- **Codes.** FACT (S8): the xanthe list gives module types for about 100 European catch codes. In
  [hardware-codes.tsv](./hardware-codes.tsv). Examples:
  - EFI-VM100/101/110/120 (vane meter, 1985-91);
  - EFI-SD1xx/2xx (Sierra, Scorpio, Escort RS2000, Fiesta);
  - CSD-201;
  - SMO-270 (Zetec, 1992);
  - SME-101/105/401/405/505;
  - SMD-286 and SMD-586 (Mondeo automatic);
  - SMD-357 and SMD-457 (Mondeo 2.5 V6);
  - **EMA-100** (Scorpio Cosworth 24V, 1GAA/1GAB/BABY);
  - **SMD-190 / SMD-490** (Escort RS Cosworth: CARD, QUIK / ANTI).
- **Escort RS Cosworth, GHAJ0/ANTI (SMD-490).** FACT (ROM):
  - 81C65 DUCE type;
  - 4 SEFI channels (0-3);
  - EDIS-4 SAW on ch8;
  - 15 MHz;
  - 9600-baud DCL;
  - checksum to 0xDFFE (48 KB).
  - INFERENCE: ANTI holds ch4 and ch7 low, and ch6 runs at 40 Hz for another function (edis-native),
    so the strategy does not use HSO 4-7 as injectors.
  - **Whether the SMD-490 board has pads for injector stages 5-8 is UNKNOWN.** What would settle
    it: a component-side photo of an SMD-190 or SMD-490 board.
- **EMA-100.** No ROM and no photo in the corpus. UNKNOWN: chips, crystal, companion chip, driver
  count. What would settle it: a photo of an opened EMA-100 and a J3 read
  ([`../../../09-calibrations/1GAA/technical-notes.md`](../../../09-calibrations/1GAA/technical-notes.md)).

## J. Boundary: 8065 and 104-pin modules

- **P3M** (KID2/P3M, "Thunderbird 5.0") is 8065 code in a 56 KB image. It uses the DUCE at 0x0F40
  (mask option D). FACT (scan).
- **CCAQA** (1994-95 Mustang 3.8, Thunderbird/Cougar) is 8065, hardware ML1-1xx. FACT
  (catalogue).
- **Connector size.** FACT for the E7 drawing and Cloud's DA1 tables: 60 pins. The photographed
  boards show one harness header of the same form; its pins were not counted on the photos.
  INFERENCE: 60 pins. No 8061 module with a 104-pin connector was found.
  - A forum reply quoted by a search engine says "All EEC-IVs are 60 pin" and "The Mark VIII was
    EEC-IV thru '95" (lincolnsonline t=42242; the page returned 403, so this is unverified, S11).
  - A reseller lists a 104-terminal module for 1994-95 Thunderbird/Cougar (S11). INFERENCE: that is
    the 8065 CCAQA-type module. 104-pin modules belong to the 8065 generation; EEC-V is covered in
    [`../../../../emulator/docs/plans/eec-v.md`](../../../../emulator/docs/plans/eec-v.md).
  - What would settle it: a label or connector photo of a 1994-95 CZAJL (Mark VIII) module, the
    only 8061 strategy here on a 1994-95 luxury car.
