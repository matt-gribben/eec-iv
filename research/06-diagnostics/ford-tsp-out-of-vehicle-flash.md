# Out-of-vehicle EEC-V reflashing through the 104-pin connector (Ford TSP DVD)

**Status:** research only, 2026-11-29. Nothing in the emulator was changed.
**Source:** Ford Technical Service Publications DVD, 2007/08, US English. See [../10-sources/ford-tsp/README.md](../10-sources/ford-tsp/README.md). The text below was extracted with `research/10-sources/ford-tsp/tools/tsptext.py`.
**Labels:** FACT = the source states it (quoted). INFERENCE = reasoned, basis given. UNKNOWN = says what would settle it.

## 1. TSB 99-04-03 (archive `TX0403`, 19 February 1999, supersedes 98-26-3)

Title: "REPROGRAMMING POWERTRAIN CONTROL MODULES (PCMS) - OUT-OF-VEHICLE - EEC V VEHICLES ONLY".

- FACT, the reason:
  - "The Federal Environmental Protection Agency (EPA) has mandated that all aftermarket service centers shall be able to either reprogram Powertrain Control Modules (PCMs) or obtain reasonably priced, timely PCM programming services at dealerships."
  - "PCMs are reprogrammable to update calibration levels or to reprogram a common hardware type to a new calibration in order to fill a service need without ordering a new PCM."
  - "Currently, EEC V modules must be installed in a vehicle to reprogram a new calibration in the module."
- FACT, the hardware and the procedure:
  - "The new 15- to 104-Pin Flash Cable works with the New Generation Star (NGS) Tester to provide the capability to reprogram a calibration on a PCM out of the vehicle."
  - "The 15- to 104-Pin Flash Cable connects between the NGS Tester and PCM 104-pin connector."
  - "The proper calibration must be downloaded to the Data Transfer Card through Service Bay Technical System (SBTS). Once the card is inserted into the NGS Tester and the cable is connected, follow the calibration download instructions displayed on the NGS screen."
  - "The 15- to 104-Pin Flash Cable (007-00587) can be ordered from Rotunda".
- FACT, the application chart: it lists every 1994–99 EEC-V car and truck line. It includes "1996-99 Contour All", "1996-99 Mystique All" and "1999 Cougar All". No Mondeo; the disk is the US edition.
- The TSB has **no** cable pinout, voltages or protocol. UNKNOWN: the wiring of Rotunda 007-00587. A cable, a Rotunda drawing or the NGS reprogramming manual would settle it.

## 2. FEPS in the 2007 PC/ED (archives `V72`, `V82`)

- FACT (glossary): "FEPS: Flash EEPROM Programming Signal. An 18-volt DC signal input from the scan tool used by the PCM to initiate programming."
- FACT (connector tables): "Data Link Connector (DLC) Pin Circuit 13 FEPS (Flash EEPROM Programming Signal)".
- FACT: "One feature of the EEPROM is that it can be electrically erased and then reprogrammed without removing the PCM from the vehicle. … the current one can be reprogrammed through the data link connector (DLC)."
- FACT, from Pinpoint Test A (No Start), step A6: "CHECK THE FLASH EEPROM PROGRAMMING SIGNAL (FEPS) CIRCUIT FOR A SHORT TO VOLTAGE IN THE HARNESS … Key ON, engine OFF. Measure the voltage between: ( + ) DLC, Harness Side … FEPS - Pin 13 ( - ) … Negative terminal. Is the voltage less than 9 V?" If not: "REPAIR the short circuit."
  - INFERENCE: a FEPS line held above about 9 V is a known cause of a no-start. The PCM takes it as a request to enter programming rather than run. Basis: Ford puts this check in the No Start test. What the strategy does with FEPS is UNKNOWN until traced in a ROM.
- These are 2007 manuals, so their PCM connector pin names (e.g. `FEPS B44`) are for later PCMs, not the 104-pin box. The DLC side (pin 13) is the same as on the 1996-on cars.

## 3. How this fits the 104-pin EEC-V box

- FACT (1998 Contour EVTM, [../05-hardware-io/boards/eec-v/c421-contour-1998/README.md](../05-hardware-io/boards/eec-v/c421-contour-1998/README.md)): PCM C421 pin 13 is wired to DLC pin 13. Pins 15 (SCP−) and 16 (SCP+) go to the DLC bus pins. So the 104-pin box receives FEPS on its own pin 13.
- INFERENCE (medium): to flash a box on the bench, the 15- to 104-pin cable must give it what the car gives it:
  - battery and switched power (KAPWR 55; VPWR 71 and 97 on the Contour)
  - the grounds (24, 51, 77, 103)
  - SCP on 15/16 and FEPS on 13
  
  Basis: these are the only DLC-side and power signals the EVTM shows reaching the PCM. The cable's real wiring is UNKNOWN (§1).
- This agrees with [../05-hardware-io/boards/eec-v/blank-96bp/programming.md](../05-hardware-io/boards/eec-v/blank-96bp/programming.md) §"US EEC-V: SCP (J1850 PWM) plus FEPS", and adds Ford's own wording. The row "Out-of-vehicle reflash cable" in [../05-hardware-io/boards/eec-v/blank-96bp/part.md](../05-hardware-io/boards/eec-v/blank-96bp/part.md) was graded INFERENCE (a search summary, the page returned 403). TSB 99-04-03, quoted in §1, now makes it FACT, with part number 007-00587.
- Not on the disk:
  - the SCP flash protocol (security unlock, download and erase sequence)
  - the NGS/SBTS calibration file format
  - how the module turns 18 V FEPS into its flash programming voltage
  
  [scp-flash-and-debug.md](./scp-flash-and-debug.md) holds what the CDAN2 strategy book shows of the SCP side. Those questions stay open there.
