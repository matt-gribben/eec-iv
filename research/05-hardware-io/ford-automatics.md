# Ford electronically controlled automatics and the EEC: what an engine plant must model

Research note, 2026-11-26. Purpose: design input for a data-driven automatic transmission model
(a transmission definition file, and the plant's inputs and outputs). Nothing here is tied to one
strategy in code; FTE1 is the worked example because its inputs were traced
([fte1-extra-inputs-v4r.md](./boards/eec-v/fte1-extra-inputs-v4r.md)).

## 0. Method, labels and limits

- **FACT** = a cited source says it. Two grades:
  - **FACT (repo)**: a repo file says it (path given), or ROM bytes traced in a repo note.
  - **FACT (search)**: the search engine's extract of the named page says it. **The pages were not
    read in full**: this session's network allows web search but refused every direct fetch
    (`fordservicecontent.dealerconnection.com`, `therangerstation.com`, `res.cloudinary.com`).
    Treat every FACT (search) row as "to be confirmed against the page" before it goes into a
    definition file as FACT.
- **INFERENCE** = reasoned, or general knowledge of these gearboxes that no fetched source confirmed
  (marked "GK"). **UNKNOWN** = not found.
- Source keys are in §9.
- Repo PDFs checked (`research/10-sources`): `eectch98.pdf` (EEC-IV pin table with E4OD columns,
  table list), `ford_eectec10.pdf`, `pdfs/self_test_standard_motor_1998.pdf`,
  `pdfs/Binary-Editor-Help.pdf`. None holds a solenoid chart, a TR table or a TFT curve
  (FACT, text search of the extracted text).

## 1. How much of each gearbox the EEC controls

| Gearbox | Years, module | Electronic | Hydraulic | Label, source |
|---|---|---|---|---|
| C3-based **A4LD** | 1985-95, EEC-IV | Converter clutch solenoid (first EEC-controlled lock-up clutch at Ford; 1985-87 this was the only solenoid). From mid-1988 a second solenoid: the 3-4 / 4-3 shift (overdrive). The module schedules 3-4, 4-3 and the clutch from engine speed and its other inputs; clutch released on brake and at closed throttle | 1-2 and 2-3 shifts and line pressure: governor on the output shaft (speed) and vacuum modulator (load) | FACT (search) [TRS-A4LD] [FSC-A4LD]; FACT (repo) for the outputs: with the gearbox switch set, ANY1-family images drive only a converter clutch (HSO 1) and a 3-4 solenoid (LSO 4), no SS1/SS2/EPC, [ANY1 §8.5] |
| **A4LDE** (Europe; "hybrid" A4LD) | Granada/Scorpio, EEC-IV; Scorpio 1995-98, EEC-V | EEC-IV cars: "controls only the 3/4 gear shift and the O/D (4th) gear solenoids" (the source's words; INFERENCE: the second is the lock-up or overdrive solenoid). EEC-V 24V car: a transmission unit with TSS, TOT "and five solenoids" on PCM pins | rest hydraulic on the EEC-IV cars; UNKNOWN on the EEC-V car | FACT (search) [FSCO-12V] [FSCO-24V]; FACT (repo) catalogue row RYAL0 |
| **AOD** | 1980-93, EEC-IV cars | Nothing driven. The module reads only the neutral/drive switch (pin 30 NDS on the A9L column) | All shifts and pressure: throttle-valve (TV) cable and governor; lock-up is a mechanical split-torque path in 3rd/4th, no clutch solenoid | NDS pin FACT (repo) [ET98 table 16]; TV cable FACT (repo) [ET98 p. "auto tranny"] and FACT (search) [GS-HIST]; "nothing driven" and the split-torque converter INFERENCE (GK) |
| **AODE / 4R70W / 4R75W** | 1992 on (4R70W name from 1993), EEC-IV then EEC-V | Everything: SS1, SS2 (on/off), TCC solenoid, EPC (variable force solenoid). Inputs MLPS/TR, TOT/TFT, VSS and/or OSS, later TSS | Manual valve (P R N and the manual 2 / 1 circuits), failsafe: both shift solenoids off gives 2nd | FACT (search) [SNX-AODE] [EXF-4R70] [GS-HIST]; inputs FACT (repo) for FTE1 |
| **E4OD / 4R100** | 1989-98 / 1998-2004, EEC-IV then EEC-V | Everything: SS1, SS2, coast clutch solenoid (CCS), TCC (on/off on E4OD; PWM on 4R100), EPC. Inputs MLPS/TR, TOT, VSS/OSS (TSS on later 4R100: INFERENCE GK) | Manual valve | FACT (search) [TG-E4OD] [SNX-E4OD] [FTE-E4OD]; pins FACT (repo) [ET98 table 16] |
| **4R44E / 4R55E / 5R55E** | 1995 on, EEC-V | Four "shift/coast" solenoids SSA, SSB, SSC, SSD (SSD also called CCS), TCC, EPC. Digital TR sensor (TR1, TR2, TR4, TR3A). TSS and OSS: INFERENCE (GK) | Manual valve; no governor (dropped with the 4R/5R series) | FACT (search) [GTP-4R44] [EXF-5R55] [TRS-A4LD]; TR FACT (search) [ARH-DTR] |
| **5R55W / 5R55N / 5R55S** | 1999 on, EEC-V (and later) | SSA-SSD, TCC, three pressure-control solenoids (PCA, PCB, PCC), TSS, intermediate shaft speed, OSS, digital TR | Manual valve | INFERENCE (GK); nothing fetched |
| **CD4E** (transaxle) | 1994 on, EEC-IV then EEC-V | SS1 (1-2 / 3-4), SS2 (2-3), a 3-2 timing / coast clutch solenoid, a pulsed lock-up (TCC) solenoid, EPC. Lock-up available in 2nd, 3rd, 4th | Manual valve | FACT (search) [SCR-CD4E] [WM-CD4E] |
| **AXOD-E / AX4S / AX4N** (transaxles) | 1991 on, EEC-IV then EEC-V | SS1, SS2, SS3, EPC, TCC (listed as "PWM" on the AX4N), a turbine speed sensor. **The solenoid sequence differs between AX4S and AX4N** (a module for one sets codes on the other: 623 or P1779) | Manual valve | FACT (search) [TSB-0018] [TG-AX4N] [SNX-AXTSS] |
| BTR 85LE / 95LE / 93LE (Australian Falcon) | EA-AU | UNKNOWN from sources. INFERENCE (GK): the EB-EL four-speed has its own transmission module; in the AU the EEC-V controls it | | INFERENCE (GK) |

## 2. Per transmission

### 2.1 AODE / 4R70W / 4R75W

**Shift solenoid truth table** (FACT (search) for P, R and the four OD gears: [SNX-AODE] "Solenoid
Application Chart", [EXF-4R70] says the same and "if they are left unpowered, you will get 2nd
gear"):

| Lever | Commanded gear | SS1 (A) | SS2 (B) | Label |
|---|---|---|---|---|
| P | - | ON | OFF | FACT (search) [SNX-AODE] |
| R | reverse (hydraulic) | ON | OFF | FACT (search) [SNX-AODE]; "not used in reverse" [EXF-4R70] |
| N | - | ON | OFF | INFERENCE (as P; the N row was not in the extract) |
| OD | 1 | ON | OFF | FACT (search) |
| OD | 2 | OFF | OFF | FACT (search) |
| OD | 3 | OFF | ON | FACT (search) |
| OD | 4 | ON | ON | FACT (search) |
| OD cancel (TCS) | 1-3 only | as OD 1-3 | as OD 1-3 | INFERENCE (GK): same lever position, the module stops at 3rd |
| 2 | 2 (held hydraulically) | OFF | OFF | INFERENCE (GK); the M2 row was garbled in the extract |
| 1 | 1 (2 above a speed limit) | ON | OFF | INFERENCE (GK); the M1 row was garbled in the extract |

Decode for a plant: (ON, OFF) = 1st, (OFF, OFF) = 2nd, (OFF, ON) = 3rd, (ON, ON) = 4th; the lever
overrides (R gives reverse; P and N give no drive; 2 gives 2nd whatever the solenoids; 1 gives 1st
or 2nd).

| Item | Value | Label, source |
|---|---|---|
| Ratios 4R70W | 2.84, 1.55, 1.00, 0.70; reverse 2.32 | FACT (search) [GS-4R70] [MT-4R70]. CONFLICT: reverse 2.23 in [AA-AODE] and a forum list; 2.32 is the commoner figure |
| Ratios AOD / AODE | 2.40, 1.47, 1.00, 0.67; reverse 2.00 | FACT (search) [F150-AOD] [GS-4R70] |
| SS1, SS2 coil | 20-40 ohm each, on/off, fed 12 V, module switches the low side | resistance FACT (search) [SCR-4R70]; drive side INFERENCE (GK) |
| TCC solenoid | 10-16 ohm. On/off or pulse-width modulated in 1996-97: UNKNOWN | FACT (search) [SCR-4R70] |
| EPC solenoid | variable force solenoid, 2.48-5.66 ohm. Open circuit = maximum pressure (harsh shifts); short = minimum pressure and the module limits engine torque. So pressure falls as current rises. Bench mode ramps 0 to 90 psi in 15 psi steps | FACT (search) [SCR-4R70] [FSC-AODE] [MK8-OBD]; current range (about 0 to 1 A) INFERENCE (GK) |
| Range sensor to 1997 (MLPS, analogue) | one resistor ladder between signal and signal return; see the table below | FACT (search) [FSC-MLPS] |
| Range sensor 1998 on (digital TR) | four switch lines TR1, TR2, TR4 (closed = 0 V, open = 9-14 V) and TR3A (0 V or 1.3-1.8 V). All closed in P, all open in OD; R = TR1 and TR2 closed | FACT (search) [ARH-DTR]; full per-position table not extracted: UNKNOWN |
| TFT / TOT | NTC thermistor to signal return, module pull-up to 5 V. Bands: 100k-37k, 37k-16k, 16k-5k ohm and on down to about 0.5k | FACT (search) [ATSG-AXOD] (an AXOD chart; Ford uses one sensor curve across these units: INFERENCE). Temperatures per band (0-20, 21-40, 41-70 C, then 5k-2.7k for 71-90, 2.7k-1.5k for 91-110, 1.5k-0.8k for 111-130, 0.8k-0.54k for 131-150 C): INFERENCE (GK) |
| OSS | variable reluctance pickup on the output shaft ring; the early ring has "6 holes", the 4R75 ring 24 teeth | FACT (search) [MM-OSS] (a forum thread, anecdotal) |
| TSS | none on early units; "later-model 4R70W units may have both an input and an output sensor" | FACT (search) [TOMS-4R70]; first year UNKNOWN (INFERENCE GK: about 1998) |
| TCS (overdrive cancel), BOO (brake) | momentary switch to the module; brake switch releases the converter clutch | INFERENCE (GK); FTE1 reads both (FACT (repo), §3) |
| Converter | lock-up clutch applied by the TCC solenoid; stall torque ratio and K-factor UNKNOWN (nothing found). INFERENCE: a passenger-car three-element converter multiplies about 1.9-2.3 at stall and couples at a speed ratio near 0.85-0.9 | UNKNOWN / INFERENCE (GK) |

**MLPS resistance and voltage per position** (FACT (search) [FSC-MLPS], the 1994 Mustang workshop
manual, section 07-14A; the chart serves E4OD 1989-93 and AODE 1992 on; [VSP-TR] says the sensor
behaves the same on E4OD, AXODE, AODE and CD4E):

| Position | Resistance, ohm | Volts at the module | Counts of 1023 (calc) | Pull-up implied (calc) |
|---|---|---|---|---|
| P | 3770-4607 | 4.41 | 902 | 561 ohm |
| R | 1304-1593 | 3.60 | 737 | 563 ohm |
| N | 660-807 | 2.93 | 599 | 518 ohm |
| OD (and OD cancel: the same lever position) | 361-442 | 2.09 | 428 | 558 ohm |
| 2 | 190-232 | 1.37 | 280 | 559 ohm |
| 1 | 78-95 | 0.68 | 139 | 550 ohm |

INFERENCE (calc from the two columns, mid resistance, 5 V reference): the module's pull-up is about
560 ohm. A definition file can therefore carry the resistances and the plant derive the voltage, or
carry the voltages.

### 2.2 E4OD / 4R100

| Item | Value | Label, source |
|---|---|---|
| Truth table (OD range) | 1st SS1 ON, SS2 OFF; 2nd ON, ON; 3rd OFF, ON; 4th OFF, OFF | FACT (search), two sources agree [TG-E4OD] [JEGS-E4OD] |
| Failsafe | both off = 4th | INFERENCE (from the table) |
| Coast clutch solenoid | energised = coast clutch applied (engine braking); used in manual 2 and 1 and with overdrive cancelled; it does not lock the converter | FACT (search) [FTE-E4OD] (forum) |
| Ratios | 2.71, 1.54, 1.00; E4OD and 4R100 share ratios | FACT (search) [DH-E4OD]; 4th 0.71 and reverse 2.18: INFERENCE (GK), not in the extract |
| Coils | shift, TCC (on/off) and coast clutch solenoids 20-30 ohm; PWM TCC (4R100, 1998 on) 10-20 ohm; EPC 4.0-6.5 ohm | FACT (search) [SNX-E4OD] [FTE-E4OD2] |
| Range sensor | the MLPS chart of §2.1 | FACT (search) [FSC-MLPS] |
| TOT | "around 37K to 100K ohms" cold; EEC-IV codes 66 (TOT) and 67 (MLPS) | FACT (search) [OB-E4OD] |
| EEC-IV pins, 1991 F-series with E4OD | 52 "xmsn throttle valve sol #1" (the table's row label is SS), 55 coast clutch solenoid, 38 electronic pressure control, 53 "clutch sw" (row label CCO, converter clutch override), 41 transmission O/D switch, 32 O/D cancel lamp, 30 manual lever position, 42 transmission oil temperature (7 on the diesel), 2 BOO, 3/6 VSS | FACT (repo) [ET98 table 16]. The pin of the second shift solenoid is not in the table: UNKNOWN |

### 2.3 A4LD / A4LDE, 4R44E / 4R55E / 5R55E

| Item | Value | Label, source |
|---|---|---|
| A4LD, 4R44E, 4R55E ratios | 2.474, 1.474, 1.000, 0.750; reverse 2.111 | FACT (repo) `emulator/definitions/vehicles/ford-explorer-40-auto-1994.toml` (S-TRS-A4LD, S-GBL) |
| 5R55E ratios | 2.47, 1.87, 1.47, 1.00, 0.75 (the extra gear is 1st with the overdrive unit applied) | INFERENCE (GK) |
| A4LD solenoids | converter clutch; 3-4 shift (mid-1988 on). EEC-IV codes 566 or 86 (3-4 circuit), 629 / 626 or 89 (clutch) | FACT (search) [TRS-A4LD] [FSC-A4LD]; FACT (repo) [ANY1 §8.5]: KOEO tests 629 and 566 |
| A4LD plant decode | gears 1-3 from the plant's own governor rule (speed and load), 4th only when the 3-4 solenoid is on and the hydraulics are in 3rd; lock-up when the clutch solenoid is on | INFERENCE |
| A4LD inputs | neutral/drive switch, VSS, brake switch (clutch release). No TOT, no TR ladder: INFERENCE (the ANY1 code has no such input traced) | INFERENCE |
| 4R44E/4R55E/5R55E solenoids | SSA, SSB, SSC, SSD/CCS (one part number for all four), separate TCC and EPC; the 4R55E and 5R55E EPC differ | FACT (search) [GTP-4R44] [EXF-5R55] |
| Truth table for these | UNKNOWN (chart images were not readable) | |
| Scorpio 2.9 24V (BOB, A4LDE) | TSS, TOT, five solenoids; PCM pins 1, 53, 54 are transmission outputs (non-PATS), moved to 72 and 80 with PATS | FACT (search) [FSCO-24V]; FACT (repo) [connector-104.md §2] |

### 2.4 CD4E, AX4S / AX4N

| Item | Value | Label, source |
|---|---|---|
| CD4E ratios | about 2.84, 1.57, 1.00, 0.69 (a Ford transaxle description); lock-up in 2nd, 3rd, 4th | FACT (search) [WM-CD4E]. Other lists give 2.889 for 1st: UNKNOWN which |
| CD4E 1st gear row | SS1 ON, SS2 ON, 3-2/coast OFF, lock-up OFF (column alignment unclear in the extract) | FACT (search) [SCR-CD4E], weak. Rest of the table UNKNOWN |
| AX4S / AX4N | three shift solenoids; tables UNKNOWN; ratios UNKNOWN (INFERENCE GK: 2.77, 1.54, 1.00, 0.69) | [TSB-0018] names the tables but the extract cuts them |

## 3. FTE1 (CDAN4-1ade4466): 1996-97 Thunderbird / Cougar 4.6

| Item | Value | Label, source |
|---|---|---|
| Vehicle | 1996-97 Thunderbird and Mercury Cougar 4.6, F7SF-12A650-AB | FACT (repo) catalogue per-catch-code table (FS1) |
| Gearbox | 4R70W. The strategy text is "4R70W 4 speed automatic transmission or Tremec 5 speed manual"; the ROM reads an analogue TR ladder, TFT, OSS, an EPC monitor and has shift solenoid and converter clutch codes, so this image is an automatic; the MN12 Thunderbird/Cougar is listed with the 4R70W for 1993-97 and its 4.6 came only with the automatic | strategy text and ROM inputs FACT (repo) [catalogue] [fte1-extra-inputs-v4r.md]; MN12 listing FACT (search) [GBL-4R70]; "4.6 automatic only" INFERENCE (GK; repo [t4j1 profile-trace] says the 1994-95 automatics were the 4R70W) |
| Ratios | 2.84, 1.55, 1.00, 0.70; R 2.32 | §2.1 |
| Solenoid truth table | §2.1: 1 = ON/OFF, 2 = OFF/OFF, 3 = OFF/ON, 4 = ON/ON; P, R = ON/OFF | FACT (search); not yet checked against FTE1's code (which output is SS1, and the states it writes): UNKNOWN |
| TR | analogue, A/D channel 2, six windows (table 1:4452). **All six Ford manual voltages fall inside the six ROM windows in the same order**, and the P and N values fall inside the self-test's narrow P (891..912 counts) and N (563..610) windows | windows FACT (repo); voltages FACT (search) [FSC-MLPS]; the match is a calc. It turns the repo note's gear names from INFERENCE into well supported |
| TR counts to drive | P 902, R 737, N 599, OD 428, 2 280, 1 139 (from the manual's volts). The repo note's window centres (901, 787, 587, 459, 311, 150) also read correctly; the manual's values are what the car sends | calc |
| TFT | A/D channel 0, thermistor function 1:2132; valid -45 F to 339 F, KOEO 20..240 F | FACT (repo) |
| OSS | device capture 0x0C2C-0x0C2F; speed = constant / period / (4 x [1:4486]); the repo note prints "= 6" there. INFERENCE: if [1:4486] is the pulses per revolution this agrees with the 6-hole ring of [MM-OSS]; which number is 6 was not re-read | FACT (repo) for the code; rest INFERENCE |
| VSS | device capture 0x0C18-0x0C1D; a separate vehicle speed input | FACT (repo) |
| TSS | none (no P0715 in the DTC table) | FACT (repo) |
| EPC | command byte 0x12BE to register 0x0F63; a feedback voltage on ext A/D 9 must be at least a value that **falls** as the command rises and rises with VPWR, else P1747 | FACT (repo). INFERENCE: the feedback is the solenoid's low-side voltage or a current sense; the plant answer is a function of command and battery voltage |
| Switches | TCS (0x0F30 bit 1, P1780 in self-test), BOO (P1703 in self-test), 4x4L | FACT/INFERENCE (repo) |
| PCM pins | 1 = shift solenoid 2 on the 1996 and 1997 Crown Victoria 4.6 charts; 27 = the other shift solenoid on US charts; 54 = TCC on the 1997 F-150 4.6 chart. EPC, TFT, TR, OSS pins: UNKNOWN (the extract stopped at pin 14). Thunderbird chart: none found | FACT (search) [PIN-CV96] [PIN-F97]; FACT (repo) [connector-104.md] |
| Axle ratio | 8.8 in axle with 3.08 and 3.27 gear sets listed for 1996 and 1997 Thunderbird/Cougar; which one a 4.6 car has: UNKNOWN (INFERENCE GK: 3.27 on 1996-97 4.6 cars). Spec sites give 3.27 but for the 3.8 | FACT (search) [APP-97] [FPD-96] [CARS-97] |
| Tyres | P215/70R15 on 1997 LX (two VIN decodes of 4.6 cars show it front and rear); 205/70R15 and 225/60R16 with other packages | FACT (search) [GY-97] [FS-97] [DT-VIN] |
| Wheel radius | 0.341 m unloaded for 215/70R15 (215 x 0.70 + 190.5 mm) | calc |
| Check figure | 4th locked, 3.27 axle: engine 1719 rpm at 60 mph; output shaft 2456 rpm, 246 Hz on a 6-pulse OSS | calc (INFERENCE) |

## 4. Automatics in the corpus

From `research/09-calibrations/strategy-catalog.md` (Transmission rows). "Gearbox" is this note's
reading; where the catalogue names none it is INFERENCE (GK: the gearbox Ford fitted to that model
and year) and needs a source before it goes in a ledger.

| Strategy (key) | Vehicle | Catalogue says | Gearbox | Label |
|---|---|---|---|---|
| CDAN4, automatic codes BBS4, DDX3, DDX4, JZP4, KFF4 (4.6), JPA1, NNC1 (3.8) | 1996-97 Mustang | automatic; strategy "4R70W ... or Tremec" | 4R70W | FACT (repo) |
| CDAN4 FTE1, LJC1; RCX5, SPP5 | 1996-97 Thunderbird/Cougar 4.6; 3.8 | no transmission field | 4R70W | INFERENCE (§3) |
| CDAN6 JJE1 | 1996-97 Crown Victoria or Town Car 4.6 | UNKNOWN | 4R70W | INFERENCE (GK: these cars had no manual) |
| CCAQA VML0 | 1994-95 Thunderbird/Cougar 4.6 | UNKNOWN | 4R70W | INFERENCE (repo [t4j1 profile-trace]) |
| CZAW0 W4D2 | 1995 Thunderbird 3.8 SC | UNKNOWN | 4R70W: its transmission bytes select shift solenoids, TR and EPC | INFERENCE (repo [t4j1 profile-trace]) |
| CZAJL DZA1 | Lincoln Mark VIII 4.6 | UNKNOWN | 4R70W | INFERENCE (GK); [MK8-OBD] is a Mark VIII 4R70W manual |
| CBAZA T4M0 | 1994-95 Mustang 5.0 | "Automatic (EOD)" | AODE | INFERENCE (GK) |
| AHACA AKC0; A1C | F-150 Lightning 5.8; 1991 F-150 5.0 | automatic (E4OD) | E4OD | FACT (repo) |
| other truck strategies (AHACB, LHBL0-2, CBAZ0, BAN1, JOY0 ...) | 1991-95 F-series | UNKNOWN | E4OD or AODE or manual | UNKNOWN; [ET98] lists C3P1, C3P2 as Lightning E4OD (FACT (repo), calibration list) |
| GUF1 (A9P, A9T ...) | Mustang 5.0 Fox, automatic | automatic | AOD: nothing to drive, NDS only | INFERENCE (GK) |
| GSALC, GSALI, GURE, P3MA | 1989-93 Thunderbird/Cougar 3.8, 3.8 SC, 5.0 | UNKNOWN | AOD where automatic | INFERENCE (GK) |
| ANY1 members KIP0, LAG0, M3Y, RAT1 | 1993-94 Explorer/Ranger 4.0 | converter clutch + 3-4 solenoid | A4LD | INFERENCE (repo [ANY1 §8.5]) |
| VET1 | 1994 Explorer 4.0 | automatic | A4LD (or 4R55E; same ratios) | FACT automatic; type INFERENCE (repo vehicle file) |
| CQAB1 XDT2 | 1997 Explorer 5.0 | automatic | 4R70W | INFERENCE (GK) |
| MPAL6 | 2000-01 F-150 5.4 | automatic, four-speed by the DTC table | 4R70W or 4R100 | UNKNOWN which |
| PYAF2 | 2002 Explorer Sport Trac 4.0 SOHC | automatic | 5R55E | INFERENCE (GK) |
| CVAF1 BNQ0 (and the patched JCOL image) | 1999-2000 Mustang GT | automatic | 4R70W | INFERENCE (GK) |
| RZASA | 2003-04 Marauder | 4R70W (2003), 4R75W (2004) | as stated | INFERENCE (catalogue, search summary) |
| RZAU1 | 2004 Crown Victoria / Grand Marquis | UNKNOWN | 4R70W / 4R75W | INFERENCE (GK) |
| RYAL0 LUF4 | Scorpio 2.9 24V | automatic (TSS, TOT, five solenoids) | A4LDE | FACT automatic (repo); type FACT (search) [AD-SCO] (a parts catalogue) |
| 87DA 7DBC; 90DA; 91DA 1DCD, 3DBC | EA / EB / ED Falcon | automatic | BTR four-speed (three-speed on early EA): how far the EEC-IV is involved is UNKNOWN | INFERENCE (GK) |
| NGIC9 (auto codes), NGICA, N9XJ6, N9XL1 | AU Falcon 4.0 | automatic; axle 3.08 / 3.23 / 3.45 | BTR four-speed, EEC-V controlled | axle FACT (repo); gearbox INFERENCE (GK) |
| 8BAB, 8BAC | Sierra/Scorpio 2.0 DOHC | UNKNOWN | A4LD if automatic | UNKNOWN |

## 5. How the module commands shifts (general)

All INFERENCE (GK: the common design of these strategies) unless a source is given. The repo
supports the table set: [ET98] lists "Transmission TV Pressure" vs TP, "Torque Converter Lockup" vs
TP, "Upshift Speed" vs TP, "Downshift Speed" vs TP, and "TCC lock/unlock by road speed; TCC disable
by TPS %" (FACT (repo)).

1. **Range.** The lever position (TR/MLPS) sets the highest gear allowed: OD = 4 (3 with TCS
   cancel), 2 = 2, 1 = 1. P/N also feeds idle control and the start logic.
2. **Desired gear.** Per shift (1-2, 2-3, 3-4 and each downshift) a curve of vehicle or output
   shaft speed against throttle position. Above the upshift speed the desired gear steps up; below
   the downshift speed it steps down (hysteresis between the pairs). Modifiers: fluid temperature
   (cold: late shifts, no 4th or no lock-up), altitude, a kickdown at high TP.
3. **Shift.** The module writes the new solenoid pattern (§2 tables), raises or shapes EPC for the
   shift, may cut spark briefly, and for a time window expects the ratio to change.
4. **EPC.** Line pressure command from a torque estimate (load, rpm, converter multiplication) by
   gear, plus temperature terms; converted to solenoid current. More current = less pressure
   (FACT (search) [FSC-AODE]); the failsafe (no current) is full pressure.
5. **Converter clutch.** Apply above a speed by gear and TP, fluid and coolant warm; release on
   brake (BOO), closed throttle, heavy throttle, a shift, low speed. A4LD manual: "should unlock at
   closed throttle", released when the brake is applied (FACT (search) [FSC-A4LD]).
6. **Engine side.** The same lever and gear state feeds idle air (in-gear load), spark and torque
   reduction, and the rev and speed limiters.

### What the module checks (so the plant can answer)

Code meanings: FACT (search) [MOTOR-DTC] [FSC-AODE] [SCR-FTG] [MUS10-DTC] unless marked. "FTE1" =
the code's routine was found in FTE1 (FACT (repo) [fte1-extra-inputs-v4r.md]).

| Code | Meaning | What the plant must give | FTE1 |
|---|---|---|---|
| P0705, P0707, P0708; P1705 | TR circuit; low; high; not in P or N during self-test | a TR voltage inside the window of the lever position; P or N for self-test | yes (P0707/P0708/P1705) |
| P0711-P0713; P1711 | TFT range; low (hot/short); high (cold/open); out of the self-test range | a thermistor voltage that follows fluid temperature; warm enough for self-test (FTE1: 20..240 F) | yes |
| P0715 | TSS circuit: no turbine speed signal while moving | a TSS frequency = turbine rpm x teeth / 60 (units that have one) | none |
| P0720, P0721 | OSS circuit; OSS noise or implausible jumps | OSS frequency proportional to output shaft speed, smooth; zero in P/N at rest is valid | yes |
| P0500, P0503 | VSS missing in gear under load; erratic | VSS consistent with OSS x axle x tyre | yes |
| P0731-P0734 | gear 1-4 ratio error: input speed / OSS does not match the commanded gear (input = TSS, or engine rpm where there is no TSS: INFERENCE) | the plant's ratio must be the one the solenoid pattern selects, within the module's tolerance, once the shift time has passed | not in the note's list: UNKNOWN |
| P0781-P0783 | 1-2, 2-3, 3-4 shift did not happen (ratio did not change after the command) | as above, with a shift that completes in well under a second | MPAL6 has them (FACT (repo) catalogue); FTE1 UNKNOWN |
| P0741; P1741-P1744 | TCC slip too high with the clutch commanded on (a mechanical fault); P1744 system performance | when the TCC output is on (and the gear allows it), engine speed must converge on turbine speed: slip near zero | yes |
| P0740, P0743 | TCC solenoid circuit (open, short, driver) | electrical: the output pin must show a load (the emulator's output monitor), not a plant matter | yes (P0743) |
| P0750, P0755 | SS1, SS2 circuit (electrical) | as P0743: a coil on each pin | yes |
| P0751, P0756 | SS1, SS2 performance / stuck (the ratio seen fits another pattern) | truth table followed | yes |
| P1746, P1747 | EPC open (maximum pressure); EPC short or driver fault (minimum pressure, torque limited) | FTE1: a feedback voltage on ext A/D 9 that falls as the command rises and rises with VPWR | yes (P1747) |
| P1780; P1703; P1781 | TCS not cycled, BOO not cycled, 4x4L, in self-test | switch inputs that the routine can toggle during KOER | yes |
| EEC-IV three-digit | 617-619 shift errors; 621-629 shift solenoids, EPC, TCC circuits; 566 3-4 solenoid; 629 clutch; two-digit 66 TOT, 67 MLPS (E4OD) | as the P-codes above | FACT (repo) `research/06-diagnostics/tables.md`; [OB-E4OD] |

Thresholds (slip rpm, ratio tolerance, timers) are calibration: read them from each ROM, do not put
them in the plant.

## 6. Minimal plant model

INFERENCE throughout (a design sketch).

1. **Lever.** A user control with the positions the definition lists (P R N OD 2 1 ...), replacing
   the manual plant's gear number and clutch. It drives the range sensor outputs (analogue voltage
   through the pull-up, or the digital switch pattern, or a plain neutral/drive switch on
   A4LD/AOD), and the TCS and BOO switch inputs stay separate user controls.
2. **Gear.** Each step: read the shift solenoid output pins; look up (lever, solenoid pattern) in
   the definition's truth table to get the target gear; an unknown pattern keeps the gear and is
   reported. With no electrical power the table's all-off row applies (2nd on the 4R70W, 4th on
   the E4OD), which is the real failsafe. Hydraulic gearboxes (AOD, A4LD 1-3) use a governor rule
   from the definition (shift speed against throttle) instead.
3. **Shift time.** The ratio moves from old to new over a definition time (about 0.3-0.7 s) so the
   module sees a shift in progress and then the new ratio; EPC can scale it later.
4. **Converter.** Engine (impeller) speed Ne, turbine speed Nt, speed ratio SR = Nt / Ne.
   - Impeller torque absorbed = (Ne / K(SR))^2, with K (the capacity factor) rising from K_stall to
     a steep rise near coupling.
   - Turbine torque = TR(SR) x impeller torque, TR falling linearly from the stall torque ratio at
     SR 0 to 1.0 at the coupling point (about SR 0.85-0.9), 1.0 above it.
   - Overrun (SR > 1) uses a weaker reverse capacity, so coasting gives a little engine braking.
   - Two tables in the definition (K and TR against SR) are enough; stall speed follows from K_stall
     and engine torque.
5. **Lock-up.** When the TCC output is on (duty above a threshold for PWM units) and the gear
   allows it, a clutch torque ramps in and pulls slip to zero over about 0.5 s; duty between the
   thresholds can give partial capacity. Off: back to the fluid coupling. This is what P0741 tests.
6. **Driveline.** Nt = output shaft speed x gear ratio; wheel speed = output speed / axle ratio;
   the body, tyre and drag terms of the existing vehicle file are unchanged. In P/N and during the
   neutral part of a garage shift the turbine spins free (small drag), so the engine sees almost no
   load; in gear at rest the engine carries the stall-side converter load (idle drops: the module's
   in-gear idle compensation is then exercised).
7. **Speed sensors.** OSS frequency = output rpm x pulses per rev / 60; TSS likewise from Nt; VSS
   from wheel speed as today (`vss_pulses_per_mile`). Each goes to the pin or device capture input
   the strategy's profile names.
8. **Fluid temperature.** A first-order lag toward a target (coolant temperature plus a term for
   converter slip power), converted through the definition's thermistor table and pull-up to an
   A/D voltage.
9. **EPC and circuit monitors.** Each solenoid is an electrical load with a resistance; the EPC
   feedback follows command current and battery voltage. Line pressure itself is not needed by any
   check found so far; it can scale shift time and clutch capacity later.
10. **Answers needed to stay fault-free** (§5): TR in window, TFT in range and warm, OSS and VSS
    consistent, ratio = the commanded gear after the shift time, slip near zero when TCC is on,
    coils present, EPC feedback, and switch toggles in the KOER self-test.

## 7. Proposed data model (fields only)

A new transmission file, referenced from the vehicle file; every value carries
`{ v, unit, label, src }` as the existing definition files do. Nothing strategy-specific: which
module pin or register carries each signal stays in the strategy's profile or ledger (roles), not
here.

```toml
# a sketch of the fields, not valid TOML as written
schema = "transmission/1"
id     = "..."            # e.g. a 4R70W file, an A4LD file, an AOD file
name   = "..."
kind   = "automatic"      # the manual gearboxes keep vehicle/1 driveline.gears

[gears]
forward = { v = [..] }    # ratios, 1st first
reverse = { v = .. }
shift_time = { v = .., unit = "s" }          # ratio blend time
efficiency = { v = [..] }                    # optional, per gear

[lever]
positions = { v = ["P","R","N","OD","2","1"] }    # order as on the selector
park      = "P"
neutral   = "N"
reverse   = "R"
# per position: the highest gear and whether the solenoids pick the gear
[lever.range.OD]
max_gear = 4
[lever.range.2]
hold_gear = 2                    # hydraulic hold whatever the solenoids
[lever.range.1]
max_gear = 2
overdrive_cancel = { v = true }                    # has a TCS switch; the module does the rest

[solenoids]                                         # roles the profile maps to output pins
# name = { kind = "on_off" | "pwm" | "vfs", resistance, role }
ss1 = { kind = "on_off", resistance = { v = .., unit = "ohm" } }
ss2 = { kind = "on_off", ... }
tcc = { kind = "on_off" | "pwm", apply_duty = .., release_duty = .., resistance = .. }
epc = { kind = "vfs", resistance = .., current_max = .., pressure_at_zero = .., pressure_at_max = .. }
ccs = { ... }                                       # optional (E4OD, 4R44E...)

[[shift_table]]                                     # the truth table: one row per state
lever = ["OD"]                                      # positions the row applies to ("*" = any)
pattern = { ss1 = true, ss2 = false }
gear = 1
# ... rows for each gear; the all-off row is the failsafe
unknown_pattern = "hold"                            # or a gear

[governor]                                          # only for hydraulic shifts (AOD, A4LD 1-3)
upshift   = { x = "throttle", y = "output_rpm", v = [[..],[..]] }   # one curve per shift
downshift = { ... }
electronic_shifts = { v = ["3-4"] }                 # the shifts a solenoid gates (A4LD)

[converter]
k_factor     = { x = "speed_ratio", v = [[..],[..]], unit = "rpm/sqrt(Nm)" }
torque_ratio = { x = "speed_ratio", v = [[..],[..]] }
stall_torque_ratio = { v = .. }                     # if no table
coupling_speed_ratio = { v = .. }
lockup = { gears = [3,4], apply_time = { v = .., unit = "s" }, capacity = { v = .., unit = "Nm" } }
# lockup.kind = "clutch" | "split_torque" (AOD) | "none"

[sensors.range]
kind    = "analog" | "digital" | "neutral_switch" | "none"
pull_up = { v = .., unit = "ohm" }                  # analog
vref    = { v = 5.0, unit = "V" }
resistance = { P = .., R = .., N = .., OD = .., "2" = .., "1" = .. }   # or volts = { ... }
lines   = { P = [0,0,0,0], R = [..], ... }          # digital: one bit list per position
line_names = ["TR1","TR2","TR4","TR3A"]
line_levels = { .. }                                # volts for open/closed per line

[sensors.oss]
pulses_per_rev = { v = .. }         # on the output shaft
[sensors.tss]
pulses_per_rev = { v = .. }         # optional
[sensors.vss]
source = "output_shaft" | "wheels"  # with the vehicle file's pulses per mile
[sensors.tft]
curve   = { x = "temp_c", y = "ohm", v = [[..],[..]] }
pull_up = { v = .., unit = "ohm" }
warm_target = { v = .., unit = "C" }                # steady temperature over coolant
time_constant = { v = .., unit = "s" }

[sensors.epc_feedback]                              # optional; shape UNKNOWN until one unit is measured
```

Vehicle file additions: `driveline.transmission_def = "<id>"` (in place of `driveline.gears`),
and the existing `final_drive`, `wheels.*`, `body.*`. Plant I/O roles to add beside `nds`: `tr`
(analogue), `tr_lines`, `tft`, `oss`, `tss`, `tcs`, `boo` as inputs to the module; `ss1`, `ss2`,
`ss3`, `ss4`, `ccs`, `tcc`, `epc` as outputs the plant reads; `epc_monitor` as an input.

## 8. Open

1. Read the blocked pages in full and turn the FACT (search) rows into FACT: [FSC-MLPS] (MLPS chart),
   [FSC-AODE] (AODE diagnosis and its "Solenoid On/Off chart", including the N, manual 2 and
   manual 1 rows), [SNX-AODE], [TG-E4OD], [FSC-A4LD]. The hosts must be allowed in the session's
   network settings: `www.fordservicecontent.dealerconnection.com`, `therangerstation.com`,
   `res.cloudinary.com` (and `sonnax.com`, `troubleshootmyvehicle.com` were not tried after the
   first refusals).
2. FTE1: which outputs are SS1, SS2, TCC and EPC (pins and registers), and whether the patterns its
   code writes per gear equal the §2.1 table. Trace from the P0750/P0755 sites (8:CD9E, 8:CDE3).
3. FTE1: does it check gear ratio (P0731-P0734 or P0781-P0783) and how it computes converter slip
   with no TSS (engine rpm against OSS x gear ratio is the likely form); the thresholds.
4. FTE1: the meaning of cal value [1:4486] (OSS pulses per revolution?) and the device tick, to
   set OSS and VSS frequency scales; the EPC feedback's electrical form.
5. 1996-97 Thunderbird 4.6 axle ratio (3.08 or 3.27) and the 4R70W converter data (stall torque
   ratio, K-factor, stall speed): no source found.
6. Whether the 1996-97 4R70W TCC solenoid is on/off or pulse-width modulated.
7. Digital TR full table per position (1998 on); the truth tables for 4R44E/4R55E/5R55E, 5R55W/N,
   CD4E, AX4S and AX4N, and the E4OD coast clutch states per row; E4OD's second shift solenoid pin.
8. The TFT curve with temperatures from a Ford chart (the bands are FACT (search), the
   temperatures GK); FTE1's own thermistor function 1:2132 can stand in for FTE1.
9. Corpus gearboxes marked INFERENCE (GK) in §4, the Australian BTR units above all (which module
   controls them, their solenoids), and MPAL6 (4R70W or 4R100).
10. The Scorpio A4LDE's five solenoids: names and table.

## 9. Sources

Repo:
- [ET98] `research/10-sources/eectch98.pdf` (Tom Cloud, EEC-IV Technical Notes, 1998): table 16 "ECM
  cable pinout" (F-series with and without E4OD), the table list, the calibration list.
- [ANY1 §8.5] `research/05-hardware-io/edis-native/ANY1.md`.
- [t4j1 profile-trace] `research/05-hardware-io/t4j1-definition/profile-trace.md`.
- [catalogue] `research/09-calibrations/strategy-catalog.md`.
- `research/05-hardware-io/boards/eec-v/fte1-extra-inputs-v4r.md`, `connector-104.md`.
- `emulator/definitions/vehicles/ford-explorer-40-auto-1994.toml`, `emulator/src/defs.rs` (`VehicleDef`).
- `research/06-diagnostics/tables.md`.

Web (search extracts only, see §0):
- [FSC-MLPS] 1994 Mustang Workshop Manual, section 07-14A Manual Lever Position Sensor: <https://www.fordservicecontent.dealerconnection.com/pubs/content/~WSRB/~MUS~LEN/21/SRB7EA07.HTM> (also SRB7EA05, SRB7EA06)
- [FSC-AODE] 1994 Mustang Workshop Manual, section 07-01 AODE: <https://www.fordservicecontent.dealerconnection.com/pubs/content/~WSRB/~MUS~LEN/19/SRB71026.HTM>
- [FSC-A4LD] 1993 Mustang Workshop Manual, section 07-01A A4LD: <https://www.fordservicecontent.dealerconnection.com/pubs/content/~WSPB/~MUS~LEN/20/SPB71A05.HTM>
- [SNX-AODE] Sonnax AODE/4R70W/4R75W Zip Kit quick guide: <https://sonnax.com/tech_resources/369>
- [EXF-4R70] <https://www.explorerforum.com/forums/threads/aode-4r70w-shifting-issues.192896/latest>
- [SCR-4R70] "4R70W Technical Information": <https://www.scribd.com/doc/281818728/4r70w-Technical-Information>
- [GS-4R70] <https://gearstar.com/blog/4r70w-performance-fundamentals-guide/>; [MT-4R70] <https://monstertransmission.com/blogs/news/4r70w-transmission-specs-strengths-common-failures>; [AA-AODE] <https://advanceadapters.com/4-ford-aode-4r70w>; [F150-AOD] <https://f150hub.com/trans/aod.html>; [GS-HIST] <https://gearstar.com/ford-4r70w-transmission-history-evolution/>; [GBL-4R70] <https://gearboxlist.com/ford/4r70/>
- [MK8-OBD] 1998 Mark VIII 4R70W on-board diagnostics (forum attachment): <https://www.lincolnvscadillac.com/forum/attachments/mark-viii-transmission-on-board-diagnostics-pdf.828579452/>
- [MM-OSS] <https://www.mercurymarauder.net/forums/archive/index.php/t-108820.html>; [TOMS-4R70] <https://tomsoffroad.com/cdn/shop/files/connectorguide-4r70.pdf>
- [ARH-DTR] Digital TR sensor diagnosis chart (2003 Grand Marquis): <https://manuals.autorepairshq.com/Mercury/2003/Grand%20Marquis%20V8-4.6L%20VIN%20W/Repair%20and%20Diagnosis/Diagrams/Connector%20Views/Automatic%20Transmission%2FTransaxle/System%20Diagram/Digital%20Transmission%20Range%20%28TR%29%20Sensor%20Diagnosis%20Chart>
- [VSP-TR] <https://vehicleservicepros.com/tsbs/article/53091038/correcting-resistance-in-ford-transmission-range-sensor-2012-05-01>
- [ATSG-AXOD] ATSG AXOD manual, pages 100-101: <https://www.manualslib.com/manual/1317076/Atsg-Axod.html?page=100>
- [TG-E4OD] <https://res.cloudinary.com/transgo/wbiss/sk/SKE4OD.pdf>; [JEGS-E4OD] <https://www.jegs.com/InstallationInstructions/500/555/555-60937_i.pdf>; [SNX-E4OD] <https://images.carid.com/sonnax/items/pdf/e4od-4r100-zip-guide.pdf>; [DH-E4OD] <https://www.dieselhub.com/transmission/e4od.html>
- [FTE-E4OD] <https://www.ford-trucks.com/forums/1220560-e4od-braking-problem.html>; [FTE-E4OD2] <https://www.ford-trucks.com/forums/1111335-e4od-transmission-problem-2.html>; [OB-E4OD] <https://www.oilburners.net/threads/testing-e4od-solenoid-pack-and-code-referrence.70217/>
- [TRS-A4LD] <https://therangerstation.com/tech_library/a4ld.shtml>
- [GTP-4R44] <https://globaltransmissionparts.com/4r44e-4r55e-5r44e-5r55e-shift-coast-solenoid-1995-up-f5tz-7g484a>; [EXF-5R55] <https://www.explorerforum.com/forums/threads/4r55e-help.196153/post-1762107>
- [SCR-CD4E] <https://www.scribd.com/document/284078446/cd4e>; [WM-CD4E] <https://workshop-manuals.com/ford/mondeo_2001_10.2000-02.2007/mechanical_repairs/3_powertrain/307_automatic_transmission-transaxle/307-01a_automatic_transmission-transaxle_vehicles_with_4-speed_automatic_transmission_(cd4e)/description_and_operation/transaxle_description/>
- [TSB-0018] Ford TSB 00-18 (AX4S / AX4N solenoid sequence), Scribd copy: <https://www.scribd.com/document/671364031/00-18>; [TG-AX4N] <https://res.cloudinary.com/transgo/wbiss/sk/SKAX4N.pdf>; [SNX-AXTSS] <https://sonnax.com/tech_resources/180-ax4s-and-ax4n-turbine-speed-sensors>
- [FSCO-12V] <https://fordscorpio.co.uk/12vlooms.htm>; [FSCO-24V] <https://fordscorpio.co.uk/24vlooms.htm>; [AD-SCO] <https://www.autodoc.co.uk/spares/ford/scorpio/scorpio-i-saloon-gge/970-2-9-i-24v>
- [PIN-CV96] <https://troubleshootmyvehicle.com/ford/4600-crown-vic/1996-pcm-connector-pinout>; [PIN-F97] <https://troubleshootmyvehicle.com/ford/4600-5400/pcm-pin-out-chart>
- [APP-97] <https://autopartsprime.com/p/1997-ford-thunderbird-ring-and-pinion>; [FPD-96] <https://www.fordpartsdeal.com/parts-list/1996-ford-thunderbird/driveline-axles/rear-axle-differential-propeller-shaft>; [CARS-97] <https://www.cars.com/research/ford-thunderbird-1997/specs>
- [GY-97] <https://www.goodyear.com/en-us/vehicles/Ford/Thunderbird/1997/LX>; [FS-97] <https://vehicle.firestonecompleteautocare.com/ford/thunderbird/1997/tires>; [DT-VIN] <https://decodethis.com/web/vin/1FALP62W8VH174426>
- [MOTOR-DTC] <https://www.motor.com/wp-content/uploads/Transmission-DTCs-June-2012.pdf>; [SCR-FTG] <https://www.scribd.com/document/72059584/Ford-Transmission-Troubleshooting-Code-Guide>; [MUS10-DTC] 2010 Mustang transmission trouble codes (forum attachment, themustangsource.com)
