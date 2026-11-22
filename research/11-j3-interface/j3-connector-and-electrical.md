# J3 Connector, Pinout and Electrical Characteristics

**Labels:** FACT / INFERENCE / UNKNOWN. "HWREF" = Ford *EEC-IV Custom ICs Architecture & Hardware Reference*.

---

## 1. Physical

- **FACT:** J3 is card-edge fingers on the module PCB, not a socket:
  - 15 per side, 30 total
  - 0.100" (2.54 mm) pitch
  - odd numbers on the component side, even on the wiring side
- **FACT (Cloud):** "Looking at the MCU facing the service port … numbered from right-to-left with odd numbers on the component side." Andrew March's J3 simulator places the odd fingers copper-side-up "the same way as an EEC's J3 port".
- **FACT:** The fingers are **solder-tinned copper, not gold**.
  - TI Performance: "smooth, silver terminal… Do not over sand, or you will remove the protective silver coloured solder."
  - Moates: polish "to a nice crosshatch, not down to the copper."
- **FACT:** The fingers are conformal-coated and greased at the factory, behind a black plastic cover in the case slot. Remove the goo, then cross-hatch lightly (Moates, eectuning t=13989).
- **FACT (anecdotal):** Some cases need the slot ground out for an add-on to seat. The QuarterHorse sits mostly inside the case with ~¼" protruding, and nearby components may need bending aside.
- **INFERENCE: PCB thickness at J3 is 0.054–0.070" (1.37–1.78 mm), most likely standard 0.062" (1.6 mm).** No source states the thickness directly. It follows from the connectors known to work:
  - The 2×17 IDC floppy plug (see below) was made for 5.25" floppy-drive card edges, which are 0.062" board. Card-edge sockets of this class (3M/AMP IDC, Sullins EBC) are rated for 0.062" ± 0.008".
  - A thinner board (e.g. 0.031") would not get enough spring contact, and a thicker one (e.g. 0.093") would not go in without spreading the contacts.
  - March used that plug to log the bus over J3 on EEC-IV (SD20) and on a '98 EEC-V (VFA2). Those captures need clean contact on all 30 lines.
  - Moates F3/QuarterHorse and TI Performance chips grip J3 with their own female card-edge connectors. They are sold as fitting nearly every J3-equipped box from 1987 to 2004, which points to one standard thickness.
  - Limits: this proves the thickness is in range, not the exact figure. It does not cover European 104-pin boxes, where J3 itself is barely reported. Tinning, coating and sanding change the effective thickness by a few thousandths, well inside the tolerance.
  - **Order any 0.1" card-edge rated for 0.062" board.** A caliper check is still worth doing, mainly to confirm the module has a J3 edge at all.
- **UNKNOWN:** keying. No source mentions a key slot or blocked position. Polarise the mating connector yourself (see below).

### Mating connector

| Option | Status | Notes |
|---|---|---|
| **2×17 (34-way) 0.1" IDC card-edge connector** (the classic floppy-drive cable connector) | **FACT — proven** | Timmermann/March J3 adaptor PL1 is 34-way, with every J3 pin at PL1 position = J3 pin + 2. J3 occupies positions 3–32, leaving one empty pair at each end. March's EECSucka used a floppy-cable edge connector with the ribbon peeled off and a right-angle header soldered to the IDC knives. |
| 2×15 0.1" card-edge (e.g. AMP 650118-1 R/A, 0.15" row spacing) | FACT (March notes) | Hard to source in small quantities. March's PCB expected 0.2" row spacing. |
| Ford XF-251351-C "SMP Remote Box Edgecard Connector Assembly" | FACT (Ford 1988 course text) | Ford tooling. Not obtainable. |
| Modern 2×15 or 2×17 0.1" card-edge, PCB-mount (e.g. Sullins EBC-series; choose 0.062"/1.6 mm board) | **INFERENCE** | Not cited by any J3 source. Thickness rating matches the inferred 0.062" J3 board (above). Cut-down longer connectors also work. |

**INFERENCE, recommended for the interface PCB:**
- Use a **2×17 0.1" IDC card-edge on a short (≤150 mm) ribbon** to a 2×17 box header on the interface. This copies the proven Timmermann layout and uses cheap floppy-style parts.
- Mark pin 1 and the J3-1 position clearly. Off-by-one-pair insertion is the main hazard: it would put VPWR (12 V) on logic pins.
- **Polarize** by blocking positions 1–2 or 33–34 to suit the measured slot.

## 2. Pinout

**FACT:**
- Tom Cloud Table 15 ('87 Mustang DA1).
- March EECSucka v2.00, Son of EECSucka v5.01 and EA100 schematics agree.
- The channel-name trailer in March's logic-analyser captures (SD20 EEC-IV, VFA2 EEC-V) gives the same pin order and names.
- Earlier (1997) Cloud notes mark 6/14/18/24/26 as NC on that one unit. Signals present vary by module.

| J3 | Signal | Dir (from interface) | Connects to | Pull-up on ECU | Use |
|---|---|---|---|---|---|
| 1 | VREF +5 V | — | sensor ref (CPU 26) | — | Don't load. Sensor supply. |
| 2 | VCC +5 V | power in | logic 5 V | — | Can power interface level-shifter VCCB (EECSucka does). See §4. |
| 3 | KA5V | — | RAM keep-alive 5 V (81C61 p7) | — | Don't load. |
| 4 | **HLOS** | — | hardware LOS logic (74xx IC) | ? | Leave NC. |
| 5,7,9,11,13,15,17,19 | **MB0..MB7** | bidir | CPU 61–68, ROM 17–10, RAM | weak/none | Bus. |
| 6 | EXTINT | out (optional) | CPU INT | — | Leave NC. |
| 8 | **PAUSE\\** | out, open-drain | CPU 60 | **1 kΩ** | Bus takeover. Sinks ≥5 mA. |
| 10 | **RESET\\** | out, open-drain | CPU 3, RAM 9 | CPU passive pull-up | Test-equipment mode. |
| 12 | **MRESET\\** | out, open-drain | ROM 9 (RST) | ? | SPC := 0x2000. |
| 14 | ERASE | — | 87F66 ERS (board-dependent) | — | Leave NC. |
| 16 | **EPROMDIS\\ (ROMDIS)** | out, open-drain | ROM 2 (DIS) | **10 kΩ** | Emulation: tri-state onboard ROM. |
| 18 | RAMDIS\\ | — | RAM disable | ? | Leave NC (future RAM emulation). |
| 20 | PROGRAM | — | (board-dependent) | — | Leave NC. |
| 21 | **STB\\** | in (snoop) / out (master) | CPU 59, ROM 20, RAM 20 | — | Bus clock. |
| 22 | **TSTSTB\\ (DUMPST)** | out, open-drain | ROM 1 (TSTB on 8762/63, **TSEN on 87C66/F66**) | **1 kΩ** | Dump clock (8763 only). |
| 23 | **IT** | in / out | CPU 58, ROM 21, RAM 21 | — | |
| 24 | BS3 | out (8065) | bank select | pulled up | EEC-V/8065 banks. |
| 25 | **DI** | in / out | CPU 57, ROM 22, RAM 22 | — | |
| 26 | BS0 | out (8065) | bank select | pulled up | EEC-V/8065 banks. |
| 27, 28 | VPWR (battery +12 V) | power | module supply | — | Bench: feed 12 V here via diode (EECSucka). |
| 29, 30 | PWR GND | — | ground | — | **Must connect.** |

**FACT (Moates F3v2):** The same J3 hardware serves the EEC-IV 32K, EEC-IV 56K, EEC-V 2-bank and EEC-V 4-bank layouts.

**FACT (tunerpro forum):** "Ford only use the BS0 and BS3 bank select lines."

## 3. DC levels

**FACT (HWREF p.5-65, 8061, VDD = 5 V ±10%):**

| Parameter | Min | Typ | Max | Applies to |
|---|---|---|---|---|
| V_IL | −0.3 | | **0.8 V** | HSI, MB0-7, INT, PAUSE, RESET |
| V_IH | **2.0 V** | | VDD+0.5 | HSI, MB0-7, INT, PAUSE, RESET |
| V_OL | | | 0.45 V @1.6 mA | HSO, LSO, MB0-7 |
| V_OH | **2.4 V** | 3.6 | | MB0-7 @ −1.6 mA |
| I_IN (pin at 0 V) | −0.1 | −1.03 | **−5.0 mA** | PAUSE, RESET |

- **FACT:** The memory devices are TTL-compatible in all modes (HWREF ch.10).
- **INFERENCE:**
  - 3.3 V logic can *drive* every input (2.0 V threshold).
  - Bus lines idle near 5 V where pull-ups exist, and outputs swing to ~3.6–5 V. **Anything that receives must be 5 V-tolerant or level-translated.**
  - PAUSE/RESET need a driver that sinks ≥5 mA (1 kΩ pull-up). Use an open-drain NMOS or an inverting 74LVC06A (so MCU reset = released), not a weak GPIO through a series resistor that would leave V_OL above 0.8 V.

## 4. Power

- **FACT (EECSucka):** The dumper ran its 74HC logic from J3-2 (+5 V). The ECU must be on 12 V, from the vehicle harness or via J3-27/28 through a 1N4001/4002 for bench use.
- **INFERENCE:** Take the **5 V side of the level translators** (VCCB) from J3-2, so translator I/O tracks the ECU's own rail and is unpowered when the ECU is off. Power the interface MCU from USB.
  - Use translators with **Ioff / partial-power-down** protection, so neither side back-feeds the other when one is off.
  - Budget <50 mA from J3-2. It is the ECU logic regulator shared with sensors via VREF; don't overload it.
- **Bench harness for EMA-100 (FACT, corpus `cossie-eeciv-diagnostics`):**
  - pin 1 KAM: battery via 3 A fuse
  - pins 37/57: VPWR (+12 V RUN)
  - pins 40/46/49/60: earths

  INFERENCE: feed a current-limited 12–13.8 V bench supply (1 A limit) to 37/57 and 1, with ground on 40/60, *or* via J3-27/28 + J3-29/30. Don't do both from different supplies.

## 5. Protection (INFERENCE — design rules)

1. Put **series resistors** of 100 Ω on MB0–7 and 33–47 Ω on STB/IT/DI. They damp ringing on the ribbon (March needed 100 Ω + 47–100 pF on STB) and limit contention current if both sides drive.
2. Every J3-facing driver must **power up Hi-Z**: translator OE default-off, with a pull resistor on OE.
3. Use **open-drain drivers** for PAUSE, RESET, MRESET, TSTSTB, EPROMDIS. Never drive these high. The ECU's pull-ups provide the high level.
4. Add **TVS/ESD** protection on the J3 side (e.g. a 5 V-rated low-capacitance array on the signal lines). Use a fuse or PTC plus reverse-polarity diode if the interface ever feeds VPWR.
5. Add an **interlock**. Firmware may enable the MB/STB/IT/DI drivers only after PAUSE has been held low ≥100 µs (and RESET low for full-master mode). It must read STB/IT/DI back first to confirm the expected state (all-high in dump mode, floating/pulled in test mode).
