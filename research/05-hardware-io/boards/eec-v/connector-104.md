# The 104-pin EEC-V connector: one pin map for 4, 6 and 8 cylinders

**Status:** compiled 2026-11-21 from vehicle pin charts. Labels FACT / INFERENCE / UNKNOWN / CONFLICT with source ids from [sources.md](./sources.md).

**What a pin chart can and cannot show.** A vehicle chart says which pins the harness uses. A pin marked "Not Used" on a 4- or 6-cylinder chart says nothing about whether the module has a driver behind that pin. That is a board question (see [README §4](./README.md#4-what-limits-running-another-cylinder-counts-strategy)).

## 1. Connector parts

- **Housing.** FACT [RUS-104]: "the 104-pin AMP connector used in Ford EEC-V PCMs".
- **Ford and TE numbers.** FACT [EECT-PIN]:
  - female terminal F4SB-14487-AA or XL2T-14487-AA = TE 776235-1;
  - ECU connector end F5SB-14A624-AA = TE 770750-1;
  - harness connector end F5SB-14A464-AA = TE 776557-1;
  - gasket TE 776237-1;
  - housing cover TE 770768-1.
- **Pin numbers.** FACT [PIN-T30]: the numbers are embossed on the wire side of the connector.
- **Fit to EEC-IV cases.** FACT [RUS-104]: "the EEC-V connector does fit the IV boxes, but the screw holes will need to be slotted or moved".
- **Case variants.**
  - FACT [RUS-104]: a 1997 Taurus/Sable PCM has a different case, with no heatsink for the PCB, and "this PCB is physically bigger, with no mounting holes that match up".
  - FACT [STM]: on the 2002 Escape 3.0 PCM the board is "heat sinked to the cast pot-metal chassis with thermal bridging silicone".

## 2. Output and supply pins across cylinder counts

Pin functions are FACT from the cited chart. "—" means the chart marks the pin "Not Used" or leaves it blank.

| Pin | Ranger 2.5 I4, 1998-2001 [PIN-R25] | Taurus 3.0 V6, 1999 [PIN-T30] | Crown Vic 4.6 V8, 1997 [PIN-CV97] | F150 4.6 V8, 1997 [PIN-F97] | F150 4.6/5.4 V8, 2000-01 [PIN-F00] | Scorpio 2.9 24V V6 BOB, non-PATS / PATS [FSL] |
|---|---|---|---|---|---|---|
| 75 | injector 1 | injector 1 | injector 1 | injector 1 | injector 1 | injector / — |
| 101 | injector 2 | injector 2 | injector 2 | injector 2 | injector 2 | injector / — |
| 74 | injector 3 | injector 3 | injector 3 | injector 3 | injector 3 | injector / — |
| 100 | injector 4 | injector 4 | injector 4 | injector 4 | injector 4 | injector / — |
| 73 | — | injector 5 | injector 5 | injector 5 | injector 5 | injector / — |
| 99 | — | injector 6 | injector 6 | injector 6 | injector 6 | injector / — |
| 72 | — | — | injector 7 | injector 7 | injector 7 | — / transmission |
| 98 | — | — | injector 8 | injector 8 | injector 8 | — |
| 70, 96, 20, 95, 93, 94 | (93-96: oxygen-sensor heaters on the US charts) | | | | | — / the six injectors |
| 26 | coil 1 (primary) | coil A, cyl 1+5 | coil 1 | coil 1 | coil 1 | not stated |
| 52 | coil 2 (primary) | coil B, cyl 3+4 | coil 2 | coil 2 | coil 3 | not stated |
| 78 | coil 3 (secondary) | coil C, cyl 2+6 | coil 3 | coil 3 | coil 7 | not stated |
| 104 | coil 4 (secondary) | — | coil 4 | coil 4 | coil 2 | not stated |
| 1, 27, 53, 79 | 1, 27: shift solenoids | 1, 27: shift solenoids | 1, 27: shift solenoids | 1, 27: shift solenoids | coils 6, 5, 4, 8 | 1, 53, 54: transmission (non-PATS) |
| 21 / 22 | CKP + / − | CKP / CKP return | CKP + / − | CKP + / − | CKP + / − | not stated; the CKP goes to the DIS module |
| 85 | CMP | CMP | CMP | CMP | CMP | 76: CMP |
| 23, 48, 49, 50 | 23 not used; 48 tach | 23 not used; 48 tach | 48-50 not used | 48 tach | 48 not used | the DIS module's four wires |
| 83 | idle air control | idle air control | idle air control | idle air control | idle air control | idle speed control valve |
| 47 | EVR | EVR | EVR | EVR | EVR | 47 (valve, EGR by context) |
| 80 | fuel pump relay | fuel pump relay | fuel pump control | fuel pump control | fuel pump control | fuel pump relay / 54 |
| 55 | KAPWR | KAPWR | KAPWR | KAPWR | KAPWR | KAPWR ("voltage is present at pin 55 … with the ignition off") |
| 71, 97 | power | VPWR | VPWR | VPWR | VPWR | power from the fuel pump relay (K4): "Pins 40, 71 and 97 of the PCM (A147) also obtain voltage from the fuel pump relay (K4)" (40 is also "a fuel pump monitor input") |
| 24, 51, 76, 77, 103 | power ground | power ground | power ground (24, 51, 76, 77, 103) | power ground | not read | 24, 51, 77, 103 ground; **76 is the CMP input** |

- **Distributor engines.** FACT [PIN-F96]: on the 1996 F150 4.9/5.0/5.8 104-pin PCM:
  - pins 23, 48, 49 and 50 are "Ignition Ground", "Ignition Diagnostic Monitor (IDM)", "Crankshaft Position (CKP) Sensor" and "SPOUT";
  - pins 21, 22, 26, 78, 85 and 104 are "Not Used".

  INFERENCE: this is the TFI-style interface (PIP on 49, SPOUT on 50, IDM on 48) on the same connector. There are no coil drivers and no CKP input in use.
- **BOB.** FACT [FSL]:
  - "The DIS module (A23) … is connected to pins 23, 48, 49, and 50";
  - "Pin 49 receives a Profile Ignition Pickup (PIP)";
  - "The signal from pin 50 is used to detect intermittent ignition system faults".

  **CONFLICT:** on the US distributor chart, 50 is SPOUT and 48 is IDM [PIN-F96]; on BOB, 50 is the fault-detect line [FSL]. INFERENCE: BOB uses the same four pins as the US external-ignition map. Whether SAW or IDM sits on 48 or 50 is open. Continuity from a BOB module's pins 48 and 50 to the board, or a Scorpio EVTM page, would settle it.

## 3. What the table shows

1. **One map for all cylinder counts.** FACT, from the six charts: injector n sits on the same pin in every chart that uses it (75, 101, 74, 100, 73, 99, 72, 98 for injectors 1-8). This holds for a US 4-cylinder, a US V6, two US V8s and the European BOB V6. A 4-cylinder harness leaves 73, 99, 72 and 98 unused; a V6 harness leaves 72 and 98 unused.
2. **Coil outputs come in two sets.** FACT:
   - wasted-spark charts use 26, 52, 78 and 104 (three for the V6, four for the V8, four for the dual-plug Ranger 2.5);
   - the coil-on-plug F150 adds 1, 27, 53 and 79, which other charts use for shift solenoids (1, 27) and transmission or TCC (53).

   INFERENCE: a board that drives eight coils has eight coil drivers. Whether a wasted-spark board has pads for the second set is UNKNOWN; the Escape observation in [families.md](./families.md#us-late-eec-v-104-pin-boards-with-coil-on-plug) is the only direct hint.
3. **Ignition kind is visible at the connector.** FACT:
   - **Integrated ignition:** CKP on 21/22, coil drivers on 26/52/78/104 and CMP on 85 (Ranger 2.5, Taurus 3.0, Crown Vic and F150 4.6).
   - **External module:** PIP, SPOUT or SAW and IDM on 23/48/49/50 (1996 F150 5.0, Scorpio BOB).

   INFERENCE: a module built for one kind lacks the input conditioning or the drivers of the other. That two board kinds exist is FACT; what is on each board is UNKNOWN.
4. **PATS changes the map on BOB.** FACT [FSL]: with PATS, the six injectors move to pins 70, 96, 20, 95, 93 and 94, the fuel pump relay moves from 80 to 54, and the transmission outputs move to 72 and 80.

   INFERENCE: PATS and non-PATS BOB modules are different board builds, or the same board with different output routing. They are not interchangeable without re-pinning the loom.

   FACT that one poster recalls it, hedged [PF-Z], for the Mondeo Zetec: "From the top of my head I think its got to with the injectors and a +15 feed". INFERENCE: the same pattern may appear there.
5. **Common pins.**
   - FACT, every chart: KAPWR is on pin 55, and VPWR is on 71 and 97 wherever the chart lists it. [FSL] gives 71 and 97 (and 40) as fed from the fuel pump relay K4, the switched supply, so BOB agrees.
   - FACT [FSL] (quoted in [EVT]): "Pins 24, 51, 77 and 103 of the PCM (A147) are connected to [ground]", and pin 76 takes the camshaft sensor.
   - So BOB departs from the US map at 76 (a power ground on the US charts) and at 85 (CMP on the US charts). INFERENCE: the European board routes at least one ground and the CMP input differently, so the 104-pin map is common for outputs and supplies but not pin for pin.

## 4. Not covered

**Update 2026-11-29: the Mondeo 2.5 V6.** Ford's own C421 diagrams for the 1998 Contour 2.5 V6
(the Mondeo's US twin) are in [`c421-contour-1998/`](./c421-contour-1998/README.md). Each C421
pin the Mondeo 1997 workshop manual names agrees with them (15, 16, 41, 69). Its injectors are on
70, 96, 20, 95, 93, 94, the set the Scorpio BOB PATS chart gives ([FSL]), not the US injector
pins. Its coils are on 26, 52, 78, its CKP on 21/22 and its CMP on 85/76. RUTH's map is in
[`../../ataff-definition/connector-c421.md`](../../ataff-definition/connector-c421.md). The same
connector view shows the face itself: four rows of 26, each split 13 and 13 by the centre bolt.

- **A European Zetec 104-pin chart.**
  - The locostbuilders pin thread could not be fetched.
  - [PF-I] gives the transponder wiring only.

  UNKNOWN whether the European 4-cylinder EEC-V uses the US injector pins. A Mondeo Mk2 or Escort '96-on EVTM page would settle it.
- **Australian AU Falcon (NGIC9).** Its connector is UNKNOWN; no chart was found.
- **The 60-pin "EEC-V" boxes reported in Europe.** See [families.md](./families.md#european-60-pin-boxes-1992-98-the-crossover).
