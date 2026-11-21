# Chips on EEC-IV boards: Ford custom ICs, glue logic and power parts

**Status:** 2026-11-21. Labels: FACT, INFERENCE, UNKNOWN, CONFLICT.
- **HWREF** is Ford's *EEC-IV Custom Integrated Circuits Architecture and Hardware Reference*
  (local, gitignored: [`../../../10-sources/LARGE-FILES.md`](../../../10-sources/LARGE-FILES.md)).
  Its text was extracted with `pdftotext -layout`.
- Photo and forum sources are numbered in [sources.md](./sources.md).

## 1. The custom family (HWREF Table 1-1)

FACT, HWREF Table 1-1 ("fifteen different chip configurations"):

| Group | Part | What it is | Package (HWREF) |
|---|---|---|---|
| CPU | **8061** | 16-bit HMOS CPU. 68-lead flat-pack (full I/O, 41 channels) or 40-pin DIP (reduced I/O, 18 channels: only HSO 5-9, A/D A7-A12, no external INT) | 68-lead / 40-pin |
| CPU | 8063, **8065** | HCMOS, 68-lead only. Not code-compatible with the 8061 ("programs written for the 8061 will not run on either the 8063 or 8065 without modification") | 68-lead |
| Program store | **8361** | 8 KB mask ROM + 128 B RAM; CON0/CON1 straps choose one of three 512 B calibration blocks | — |
| Program store | **8762 / 8763** | 16 KB / 32 KB UV EPROM with a 5-bit read-only "ROM port" | 24-pin |
| Program store | **87C66** | 56 KB EPROM, plus a 4 KB shadow memory for factory test | 24-pin |
| Program store | **87F66** | 56 KB electrically erasable ("flash EEPROM") version of the 87C66, pin-compatible | 24-pin plastic DIP |
| RAM | **6303** | 128 B keep-alive RAM; two chip-select straps put it in one of four 128 B windows | 18-pin DIP |
| RAM | **81C61** | 2 KB RAM + 5-bit quasi-bidirectional off-chip port (OCP) | 24-pin DIP |
| RAM | **81C62** | 81C61 + CART (the DCL serial port) | 24-pin DIP |
| RAM | **81C65** | 81C62 with the OCP replaced by the **DUCE** port: 8 PWM outputs, HLOS limp-home circuit, VFS serial outputs, crystal oscillator (EOSC), overvoltage cut-out | 40-pin DIP |
| RAM | **81C66** | 81C65 with the CART replaced by the EBC (SCP network controller) | 40-pin DIP |
| Peripheral | FX-61 | MBus to standard-memory / VME interface (development) | chapter "to be supplied" |
| Peripheral | **85C61** | "Sequential Fuel Injection (SFI) and I/O Expander". "provides the EEC-IV microprocessor with additional memory-mapped I/Os for engine sequential fuel injection and/or other engine functions" | chapter "to be supplied" |

- **Every** memory chip is mask-programmed with its own address range. No address decoder is
  needed, so the board needs no address decoding to change. FACT, HWREF §2-3.
- **85C61.** HWREF Table 1-2 lists 16 HSO channels in "I/O Expander Mode (6 require External
  Decoder)" and 32 + 32 decoded low-speed I/O.
  - That column extracted without its 8061 values. INFERENCE: it belongs to the 8063/8065, so it is
    not cited here for the 8061.
  - UNKNOWN: whether any 8061 board in this corpus carries an 85C61.
    - FACT: no public image touches an address that only an expander would decode
      (dcl-research `accesses.tsv`).
    - What would settle it: a board photo showing a part marked 85C61.

## 2. Memory configurations Ford defined (HWREF §2-4)

FACT, HWREF §2-4, Figures 2-2/2-3, Tables 2-2 to 2-4:

| Configuration | Parts | ROM / RAM | KAM |
|---|---|---|---|
| First generation, primary | 8061 + 2 × 8361 + 6303 | 16 KB ROM (2000-5FFF); RAM 0100-01FF | 6303 in one of four 128 B slots of 0A00-0BFF |
| First generation, alternate | 8061 + 8762 (16 KB EPROM) + 81C61 mask option B | 16 KB; RAM 0100-04FF and 0800-0BFF | — |
| Second generation, primary | 8061 + 8763 (32 KB) + 81C61 or 81C62 | 32 KB; RAM 0100-08FF (mask A) | in the 81C6x (KAVDD) |
| Second generation, alternate | 8061 + 87C66 (56 KB) or 2 × 8762, + 81C61/81C62 | up to 56 KB | same |
| 8065 "pilot" | 8065 + 81C65/81C66, banked | up to 1 MB | same |

- **"0930 — Hardware Calibration Select Port".** HWREF Table 2-4 (option A map) names the ROM
  port this way, and says the 8762's port "normally is used for accessing engine calibration codes
  but could be used for other purposes". FACT.
- On the E7 schematic the RP0-RP4 pins go to a "CALIB SELECT MODULE" jumper block
  ([schematic-xsk-e7rf-3458.md](./schematic-xsk-e7rf-3458.md)). FACT.
- **Address clash.** HWREF Figure 2-2 note 2: "Memory contention exists at address 0930 between
  the 8762 ROM port and the 81C61 RAM with mask option B". FACT.

## 3. Markings

### 3.1 Ford's own scheme (HWREF §1-1)

FACT: **`8XC6Yn-DLi`**.
- **X** is the group: 0 CPU, 1 RAM, 3 ROM, 5 I/O, 7 EPROM/EEPROM.
- **C** means CMOS; **F** means flash.
- **Y** is the sequence number within the group.
- **n** is the address mask option.
- **DLi** is a 3-digit non-sequential silicon design level.

The mask letter is what ties a chip to a memory map. 81C61-**A** and 81C62**A** (both seen in photos
below) are mask option A, which puts RAM at 0100-08FF and the off-chip port and CART at 09xx. Every
8061 strategy with a 09xx window in the corpus uses option A ([rom-demand.md](./rom-demand.md)).

### 3.2 What photographed boards actually carry

Read by me from photos fetched to the scratchpad (not kept: no licence). Marking text is quoted as
read; "?" marks characters I could not read.

| Board | CPU | Program store | RAM | Crystal | Ford-numbered logic seen | Source |
|---|---|---|---|---|---|---|
| EFI-SD24A, F0TF-12A650-BHA, catch U0C (1990 F-series), PCB silk "M.Y.90 / 84D40512M02 / EFI-SD20/24/30/34" | Toshiba "T" logo, **"4899-1 RL / 76006CN 180S11"**, square gull-wing package | Brown ceramic 24-pin DIP under a paper label "D357020 © Ford Motor Co 1989 699T69" | Motorola **"81C61-A / 5003SC111 / 9311T02 185"**, 24-pin DIP | **"12.00 / 03S16 / NDK01"**: 12 MHz | "70159FB" (DIP), Motorola "90501 C" and "90501 0" (DIP), at least two 8-pin "190502" (DIP-8 or SOIC-8, not certain), TO-220 "C4S47 K (M) 9002" (removed by the poster), TO-220 "D4574 R001 (M)" | S1 |
| EFI-SD47B, F2TF-12A650-BMA (1992 F-series), PCB marked **"F0TF-14A608-AG"** | **"56EA / P8061BH 9228 / IBA180S08 / 76005CN ST072 / (M) ©'79 L2284422"**, Motorola-made, 68-lead | Ceramic DIP under a label "2HI9090 / © ? 91 / 41 3C5523"; device text "N7?413FE2-A … 1987" | Motorola **"81C62A 185 / 75012SC121 / MCA9311T05"**: RAM/CART | **"15 / SF-AA / NDK9227"**: 15 MHz; plus a small 4-pin oscillator can | **"74001MC H 9223"** (IC4), **"71001FB"** (TI, IC17), **"70019BB"** (IC27), "70015BB?" (IC20), "71001TB?" (IC23), TI "74003PC?" (×2), top-rail power package **"71004SE 4B T25 QWP227"** | S4 |
| 1996 F-350 (late EEC-IV; SMT logic ICs, through-hole passives) | **Intel "56EA / P8061BH 9519 / 7600SCN / IBA180S08 ST072 / (i) ©'79 L5192717"** | Ceramic DIP, label "6105020960 © Ford Motor Co 1995" | SOIC **"P81C62A 9C26 / N7500120F9C121 / MA5931T05"** | "15.000" can | "74HC157N" (the LOS multiplexer), "7015FB?", "71005L?" (Motorola), "70019BB" | S4 |
| A9P (Mustang 5.0, SFI-MA12A family), PCB "84D04346M02" | 68-lead square package, marking not legible at 568 px | Labelled DIP "1093040? © Ford Motor Co 1989" | DIP below it | metal can | not legible | S5 |

FACT (above), with these readings:

- **"56EA"** is printed on both the 1992 Motorola-made and the 1995 Intel-made P8061BH.
  - INFERENCE: a Ford part or design-level code, not a maker's code.
- **Three makers of the same 8061** appear: Toshiba (1990), Motorola (1992) and Intel (1995).
  - FACT (HWREF Fig. 5-2 note): 68-lead 8061s were made by "INTEL, NCR, and Motorola", and Toshiba
    parts have their unused pins "floated and trimmed".
- **Ford glue-logic numbers** of the form 7xxxxYY appear in Cloud's 1987 parts list and in the
  1992 board:
  - 74001MC, 71001FB, 74003PC, 7007FB, 70002BB;
  - 70019BB, 71004SE.

  FACT. Their functions are UNKNOWN except:
  - **74001MC**: Cloud's LOS monostable;
  - **71001FB**: Cloud's IC3/IC6, disabled in LOS.

  What would settle the rest: a Ford parts cross-reference, or tracing each pin on a bare board.

## 4. Discrete and driver parts

| Part | Where seen | What the datasheet says | Label |
|---|---|---|---|
| TIP121 | E7 schematic: Q10 (STO), Q11 (fuel pump relay), Q14 (ISC) | NPN Darlington, 5 A, 80 V, TO-220 (onsemi TIP120 family datasheet, linked in thread S1) | FACT |
| 2N6107 | E7: Q1 (5 V regulator pass), Q6 (high-side output on J1-13) | PNP power transistor, TO-220 | FACT (drawing) |
| 2N6388 / 2N6668 | E7: Q201/Q203 (low side) and Q200/Q202 (high side) for LPS and LUS | NPN / PNP Darlington power transistors | FACT (drawing) |
| MPS-A06 / MPS-A56 | E7: pre-drivers and regulator | small-signal NPN / PNP | FACT |
| 54157 / 74HC157 | E7 IC3 and IC12; 1996 board "74HC157N" | quad 2-to-1 multiplexer (the LOS output switch) | FACT |
| 14538 | E7 IC4 | dual retriggerable monostable (watchdog and LOS injector pulse) | FACT |
| "QDD" | E7 IC2, IC5 | quad driver with ENA, 4 inputs, 4 outputs, a diagnostic pin | FACT (drawing); part number UNKNOWN |
| "V4" (5-terminal) | E7 IC15, IC16, injector banks, with 36 V 5 W zener clamps | INFERENCE: Motorola MC3484-class. The MC3484 datasheet: "an integrated monolithic solenoid driver. Its typical function is to apply full battery voltage to fuel injector(s) for rapid current rise", ratings "2.4 A — S2, 4.0 A — S4", case 314D (S6) | INFERENCE |
| "C4S47 K", "D4574 R001" (Motorola TO-220) | EFI-SD24A board | Ford-numbered power devices. A forum reply guessed TIP121 for the removed one. The poster traced it to the "3-4 shift solenoid" | FACT (marking); part UNKNOWN |
| "71004SE" (multi-lead power package on the heat-sink rail) | EFI-SD47B board | UNKNOWN | FACT (marking) |
| Electrolytic capacitors | 1994 EFI-SD42 board (JOY0): 47 µF 16 V, 10 µF 63 V, 47 µF 16 V; some boards have only two (47 µF 10 V and 3.3 µF 63 V) | the parts that leak on old truck modules | FACT (S4 posters) |

- **Injector current drive.** UNKNOWN for every family: peak-and-hold or saturated.
  - FACT, MC3484 datasheet text: it applies "full battery voltage … for rapid current rise", which
    reads like a peak-and-hold design; the sentence is cut off in the scan.
  - What would settle it: the full MC3484 datasheet, plus a scope trace of an EEC-IV injector pin
    with a high-impedance (about 14 Ω) injector.

## 5. Companion chip and crystal limits (HWREF)

- **81C65 EOSC range.** "EOSC input frequency range: 15 MHz to 20 MHz", and the EOSC "is a master
  crystal oscillator designed to drive the CPU and the DUCE". FACT, HWREF Table 17-1 and §15.
  - INFERENCE: a DUCE board clocks its CPU from the 81C65. So DUCE boards are 15-20 MHz parts, which
    fits the 2.4 µs and 2.0 µs builds of the DUCE strategies
    ([rom-demand.md §1](./rom-demand.md#1-crystal-the-master-timer-tick-each-image-is-built-for)).
- **HLOS watchdog.** "The HLOS/DUCE circuit has a HLOS count register which acts as a watchdog
  timer to default the circuits to the HLOS mode in case software fails to write to the HLOS count
  register within the HLOS count timeout period." The maximum timeout is "196.6 milliseconds … for
  an EOSC crystal frequency of 18 MHz". FACT, HWREF §17-3.7 and p.17-25.
- **HLOS outputs.** In HLOS mode:
  - DCO0 becomes "HLOS ISC";
  - a separate pin gives "HLOS INJ PW", a pulse "triggered by the rising-edge of the PIP signal";
  - DCO1-DCO7 take a default byte.

  FACT, HWREF Table 17-1. This is the 81C65 version of the 14538 + 74157 limp-home circuit on the
  older boards.
- **ENA pin.** "For EEC-IV applications, this input is normally connected to the system's reset
  circuit". FACT, Table 17-1.
