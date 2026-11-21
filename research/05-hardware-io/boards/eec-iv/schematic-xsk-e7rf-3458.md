# Schematic XSK-E7RF-3458-A1: one complete EEC-IV module, transcribed

**Status:** read on 2026-11-21 from two copies of the same drawing. Labels as in
[`../../../README.md`](../../../README.md): FACT, INFERENCE, UNKNOWN, CONFLICT.

## The drawing

- **What it is.** A full board schematic of a first-generation-style EEC-IV module. The title
  block reads **"NO. XSK-E7RF-3458-A1"**. The drawing uses Ford Electronics Division conventions:
  - "NP indicates no pin, pad or hole";
  - "NU indicates not used";
  - "NC indicates pad and hole, no connection".
- **Where it is.** FACT: it is posted as an image on ford-trucks.com, with no licence stated, so no
  copy is kept in the repo.
  - Copy 1, 2000×1351 px: thread 1654956, post 1
    (<https://cimg4.ibsrv.net/gimg/www.ford-trucks.com-vbulletin/2000x1351/cfhrcxm_e6a2e63523edd9bd2d09e4d950ae7c21caa8dc92.jpg>).
  - Copy 2, 2960×2003 px: thread 1570640, posted by the member "subford"
    (<https://www.ford-trucks.com/forums/attachment.php?attachmentid=284064&d=1683217093>).
  - Thread 1706046 calls it "the only EEC-IV schematic out there that is worth anything, its old,
    may or may not be same as what you have".
- **Vehicle.** UNKNOWN.
  - INFERENCE: the "E7" prefix is Ford's 1987 design-year code. The I/O includes an automatic
    transmission (LUS, LPS, OCV1/2, GSS1/OSS2, PRNDL), speed control (SCVNT, SCVAC, SCCS) and a
    trip-computer data line (DOL).
  - One poster (thread 1570640) says it is "close" to their E9ZF-12A650-E2A board, but "not the
    exact" one.
  - What would settle it: the 12A650 part number this drawing belongs to.

## Chips and clock

| Ref | Part as drawn | Role | Label |
|---|---|---|---|
| IC1 | 8061, 68-lead pinout | CPU | FACT |
| Y1 | **12 MHz** crystal, 15 pF to ground on each side | CPU clock. The master timer is then 3.0 µs per tick (tick = 36 / f_xtal, HWREF Table 5-4) | FACT (drawing). The tick is FACT (arithmetic) |
| IC7 | RAM-I/O pinout (OCP0-OCP4, RCV, XMT, ENABLE, X1/X2 N.C.) | 2 KB RAM with a 5-bit off-chip port: the 81C61/81C62 pin-out of HWREF ch.14 | FACT (pinout). INFERENCE: 81C61, because RCV/XMT are not connected |
| IC8 | Two alternative footprints drawn: "32K ROM" and "32K/16K EPROM" | Program store with the ROM port RP0-RP4 | FACT |
| J6, H1-H3, W4, W5 | "CALIB SELECT MODULE" | Jumpers on the IC8 ROM-port pins RP0-RP4. The strategy reads them at 0x0930 to choose a calibration ([rom-demand.md §4](./rom-demand.md#4-the-rom-port-0x0930-and-calibration-select-straps)) | FACT (drawing) |
| IC3, IC12 | 54157 ("MUL/PLX") | Quad 2-to-1 multiplexers. Their select input switches the outputs between the CPU and the limp-home (LOS) path | FACT |
| IC4 | 14538 (½ IC4 twice) | Dual retriggerable monostable. One half is the watchdog timer, the other makes the PIP-triggered LOS injector pulse | FACT |
| IC2, IC5 | "QDD" (pins ENA, IN1-IN4, OUT1-OUT4, DS4/D12, four GND pins) | Quad low-side drivers with a diagnostic output | FACT (drawing). The part number is UNKNOWN |
| IC15, IC16 | "V4", 5 terminals | Injector bank drivers | FACT (drawing). INFERENCE: a Motorola MC3484-class integrated injector driver. MC3484 is Motorola's single-channel injector driver, 2.4 A ("S2") or 4.0 A ("S4"), 5-lead case 314D ([custom-ics.md §4](./custom-ics.md#4-discrete-and-driver-parts)). Whether "V4" is an MC3484 suffix is UNKNOWN |
| IC17 | "ENA M+ M-" | Idle-air (ISC) motor or solenoid drive stage | FACT |
| HY1E, HY30, HY4D, HY8C, HYB3C, HYB3D, HYB4D, HYB11B, HYB12, HYB1E, HYB2-1, HYB2-2 | thick-film hybrid networks | Input conditioning (PIP/IDM, ECT/TP/ACT, VSS, EGO, MAP/STI, knock), the KAPWR supply, the ISC and SPOUT output stages | FACT |
| IC6 | three-terminal shunt reference (C, A, R pins) | Reference for the discrete 5 V regulator | FACT |
| IC11, IC13 | small regulators or references | IC11 pin 3 "NC" | FACT; their function is UNKNOWN |

## Power and keep-alive

- **VPWR.** J1-37 and J1-57 enter the board. Q1 (2N6107 PNP), Q2 (MPS-A56), Q3 (MPS-A06) and IC6
  form a discrete linear +5 V regulator. FACT.
- **VREF.** J1-26 is tied straight to the regulated +5 V. This matches Cloud's warning that VREF is
  the CPU's own 5 V. FACT.
- **Grounds.**
  - J1-20 is CASE GND;
  - J1-46 is SIG GND;
  - J1-40 and J1-60 are PWR GND;
  - J1-62 and J1-63 are drawn as "COMM. MTG HOLE".

  FACT.
- **KAM.** J1-1 KAPWR feeds the hybrid HY4D, which makes **KA5V** (47 µF hold-up, C111). KA5V
  supplies IC7 pin 7 and J3-3. So the keep-alive memory is the RAM-I/O chip itself, on its own
  supply. FACT (drawing). There is no separate KAM chip on this board.

## 60-pin connector (J1) as drawn

Signal names are the drawing's. "8061" is the CPU pin or channel the trace reaches. Every row is FACT
from the drawing.

| J1 | Name | Path | 8061 |
|---|---|---|---|
| 1 | KAPWR | HY4D → KA5V | — |
| 2 | BOO | divider + 6.2 V zener | HSI 6 |
| 3, 6 | VSS.DIF+, VSS.DIF− | HY8C differential receiver | HSI 5 |
| 4 | IDM | HY1E | HSI 7 |
| 5 | KEYPWR | divider R213/R214 | A2 |
| 7 | ECT | HY30 | A8 |
| 10 | ACC | divider + 6.2 V zener | HSI 4 |
| 13 | SOL (as read) | Q7/Q8 MPS-A06 → Q5 MPS-A56 → Q6 2N6107 (high-side) | from IC2 |
| 14 | LPS | option board J8: Q200 2N6668 / Q201 2N6388, 27 V 5 W zener | HSO 4 via IC12 |
| 16 | IGN GND | — | — |
| 17 | STO | Q10 TIP121 | HSO 9 ("STO/KTS") via IC3 |
| 18, 19 | PSS1, PSS2 | dividers | — |
| 20 | CASE GND | — | — |
| 21 | BPA/DC-ISC+ | Q14 TIP121 via HYB12 | HSO 3 ("ISC+DCM") |
| 22 | FP | Q11 TIP121 | LSO 7 via IC3 |
| 23 | KS | HYB11B | HSI 1 ("KNK") |
| 24 | ITS | divider + 6.2 V zener | I/O 0 |
| 25 | ACT | HY30 | A9 |
| 26 | VREF | +5 V | — |
| 27 | EVP | 3.3 k | A12 |
| 29 | EGO | HYB3C | A11 |
| 30 | PRNDL | diode + divider | A10 |
| 31 | CANP | IC5 | I/O 1 |
| 32 | GSS1 | option board J9, 27 V zener | — |
| 33 | EVR | IC2 | HSO 0 (jumper W7) |
| 34 | DOL | IC2 | HSO 2 |
| 35 | SCVNT | IC2 | LSO 1 |
| 36 | SPOUT | HYB1E, 390 Ω, 24 V zener | HSO 5 |
| 37, 57 | VPWR | regulator | — |
| 38 | OSS2 (as read) | option board J9 | — |
| 40, 60 | PWR GND | — | — |
| 41 | DC-ISC− | IC17 | — |
| 42 | SCVAC | IC2 | LSO 3 |
| 45 | MAP | HYB3D | HSI 2 |
| 46 | SIG GND | — | — |
| 47 | TP | HY30 | A7 |
| 48 | STI | HYB3D | HSI 3 |
| 49 | EGO/GND | 18 V zener | — |
| 50 | SCCS | divider network | A6 |
| 51 | AM | IC5 | LSO 0 |
| 52, 55 | OCV2, OCV1 | option board J9 (27 V zeners) | LSO 5, LSO 4 via J10 |
| 53 | LUS | option board J10: Q202 2N6668 / Q203 2N6388 | HSO 1 via IC12 |
| 54 | CPU-OK/AMC | IC5 | LSO 6 |
| 56 | PIP | HY1E | HSI 0 |
| 58 | BANK1 | IC15 "V4", 36 V 5 W clamp zener | HSO 6 via IC3 |
| 59 | BANK2 | IC16 "V4", 36 V 5 W clamp zener | HSO 7 via IC3 |
| 62, 63 | COMM. MTG HOLE | — | — |

- Other 8061 inputs:
  - A0 = TAR (internal);
  - A1 = VCAL;
  - A3 = OCC;
  - A4, A5 not connected;
  - HSO 8 = "ISC BPA-EN";
  - EXT INT is grounded.

  FACT.
- **Two injector drivers.** The board has exactly two injector output stages, one per bank, on
  pins 58 and 59. FACT. HSO channels 6 and 7 drive them. These are the two channels every bank-fire
  strategy in the corpus pulses ([rom-demand.md §2](./rom-demand.md#2-injector-and-spark-channels)).
- **Option-board connectors J8, J9 and J10.** They carry the transmission outputs (LUS, LPS, OCV,
  GSS, OSS). INFERENCE: a daughter board or an optional section is fitted only on modules for
  automatic transmissions.

## Limp-home path (LOS)

- IC3 and IC12 (54157) route four CPU outputs through one input and the LOS signals through the
  other: STO, BANK1, BANK2 and FP on IC3, and LUS/LPS/ISC-enable on IC12. FACT.
- IC4 (14538):
  - one half is retriggered by the CPU (the watchdog);
  - the other half is triggered by PIP (pin 12) and times the LOS injector pulse (R52 30.1 k,
    C33 0.1 µF film).

  FACT.
- The LOS line also reaches J3-4 (labelled "HLOS" in March's EECSucka schematic; drawn here as
  "MLOS"/"HLOS", hard to read). FACT.
- This agrees in kind with Cloud's LOS description. The part numbers differ: Cloud names a
  74001MC monostable, this drawing a generic 14538 ([families.md §3](./families.md#3-the-two-board-sd-family-1987-dc-lux0)).

## J3 (service edge) as drawn

The drawing agrees with Cloud's Table 15 (DA1 module) pin for pin. It adds three things. FACT:

- **J3-22 is "DUMPST"**, the dump strobe, wired to EPROM pin 1 (TSTB).
- J3-6, 14, 18, 20, 24 and 26 are "N.C.":
  - EXTINT;
  - ERASE;
  - RAMDISABLE;
  - PROGRAM;
  - BS3 and BS0.
- J3-1 is +5 V and J3-2 is +5 V; J3-3 is KA5V; J3-27/28 are VB; J3-29/30 are ground.
- Pull-ups:
  - R46 10 k on DIS1 (EPROM disable);
  - R100, R47 and R45 1 k on MRESET, DUMPST and PAUSE.

## Sources

- Images, threads and access dates are in [sources.md](./sources.md) (S1-S3).
- HWREF tick formula: [`../../../02-processors/8061/tables.md`](../../../02-processors/8061/tables.md).
