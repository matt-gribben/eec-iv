# Ford electronically controlled automatics and the EEC: what an engine plant must model

Research note, 2026-11-26 (second pass the same day: pages fetched and read, see §0). Purpose: design input for a data-driven automatic transmission model
(a transmission definition file, and the plant's inputs and outputs). Nothing here is tied to one
strategy in code; FTE1 is the worked example because its inputs were traced
([fte1-extra-inputs-v4r.md](./boards/eec-v/fte1-extra-inputs-v4r.md)).

## 0. Method, labels and limits

- **FACT** = a cited source says it. Three grades:
  - **FACT** (plain, with a source key): the page or PDF was fetched and read in the second pass
    (2026-11-26, network open). The copies are under the session scratchpad `web/` folder, not in
    the repo.
  - **FACT (repo)**: a repo file says it (path given), or ROM bytes traced in a repo note.
  - **FACT (search)**: the search engine's extract of the named page says it; the page itself was
    not read. Still the case for `fordservicecontent.dealerconnection.com` (HTTP 403 "Access
    Denied" to a plain fetch), `ford-trucks.com`, `explorerforum.com`, `manualslib.com`,
    `mercurymarauder.net`, `scribd.com`, `stangnet.com` (all 403 to a plain fetch) and
    `manuals.autorepairshq.com` (connection reset). Treat these rows as "to be confirmed" before
    they go into a definition file as FACT.
- The second pass found two Ford workshop manual copies that replace most of the blocked pages:
  [WM-TB97] (1997 Thunderbird V8-4.6L, the FTE1 car) and [MK8-OBD] (1998 Mark VIII, section
  307-01, 4R70W diagnosis, 56 pages).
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
| C3-based **A4LD** | 1985-95, EEC-IV | Converter clutch solenoid (first EEC-controlled lock-up clutch at Ford; 1985-87 this was the only solenoid). From mid-1988 a second solenoid: the 3-4 / 4-3 shift (overdrive). The module schedules 3-4, 4-3 and the clutch from engine speed and its other inputs; clutch released on brake and at closed throttle | 1-2 and 2-3 shifts and line pressure: governor on the output shaft (speed) and vacuum modulator (load) | FACT [TRS-A4LD] (page read: single solenoid 1985-87, the 3-4 solenoid from mid-1988, "vacuum modulator and mechanical governor for most shifts, with electronics only for the 3-4 shift and torque converter lockup"; the page's older text dates the computer-controlled overdrive on the Ranger/Explorer 4.0 to "93.5", so the year differs by vehicle); FACT (search) [FSC-A4LD]; FACT (repo) for the outputs: with the gearbox switch set, ANY1-family images drive only a converter clutch (HSO 1) and a 3-4 solenoid (LSO 4), no SS1/SS2/EPC, [ANY1 §8.5] |
| **A4LDE** (Europe; "hybrid" A4LD) | Granada/Scorpio, EEC-IV; Scorpio 1995-98, EEC-V | EEC-IV cars: "controls only the 3/4 gear shift and the O/D (4th) gear solenoids" (the source's words; INFERENCE: the second is the lock-up or overdrive solenoid). EEC-V 24V car: a transmission unit with TSS, TOT "and five solenoids" on PCM pins | rest hydraulic on the EEC-IV cars; UNKNOWN on the EEC-V car | FACT (search) [FSCO-12V] [FSCO-24V]; FACT (repo) catalogue row RYAL0 |
| **AOD** | 1980-93, EEC-IV cars | Nothing driven. The module reads only the neutral/drive switch (pin 30 NDS on the A9L column) | All shifts and pressure: throttle-valve (TV) cable and governor ("a true hydromechanical 4-speed ... controlled by a manual shifter and throttle valve (TV) cable"). No converter clutch: a second, inner input shaft drives the gear train straight from the converter cover. 3rd is split torque (Ford: 40 % through the converter, 60 % mechanical); 4th is all mechanical | NDS pin FACT (repo) [ET98 table 16]; TV cable and split torque FACT [CT-AOD] [WIKI-AOD]; "nothing driven" INFERENCE (follows from fully hydraulic control) |
| **AODE / 4R70W / 4R75W** | 1992 on (4R70W from the 1993 Mark VIII), EEC-IV then EEC-V | Everything: SS1, SS2 (on/off), TCC solenoid, EPC (variable force solenoid). Inputs MLPS/TR, TOT/TFT, VSS and OSS; an input (turbine) speed sensor only on the later 4R70E/4R75E | Manual valve (P R N and the manual 2 / 1 circuits), failsafe: both shift solenoids off gives 2nd. The split-torque path of the AOD is gone; a clutch in the converter replaces it | FACT [MK8-OBD] [WM-TB97] [CT-AOD] [ATRA-INT]; inputs FACT (repo) for FTE1 |
| **E4OD / 4R100** | 1989-98 / 1998-2004, EEC-IV then EEC-V | Everything: SS1, SS2, coast clutch solenoid (CCS), TCC (on/off or PWM by solenoid pack: the TransGo guide identifies both kinds by a ball or an open hole in the solenoid; a former Ford engineer's forum post dates the change to 1999), EPC. Inputs MLPS/TR, TOT, VSS/OSS (TSS on later 4R100: INFERENCE GK) | Manual valve | FACT [TG-E4OD]; FACT (search) [SNX-E4OD] [FTE-E4OD] [FTE-EPC]; pins FACT (repo) [ET98 table 16] and FACT [PIN-F92] |
| **4R44E / 4R55E / 5R55E** | 1995 on, EEC-V | Four "shift/coast" solenoids SSA, SSB, SSC, SSD (SSD also called CCS), TCC, EPC. Digital TR sensor (TR1, TR2, TR4, TR3A). TSS and OSS: INFERENCE (GK) | Manual valve; no governor (dropped with the 4R/5R series) | FACT (search) [GTP-4R44] [EXF-5R55] [TRS-A4LD]; TR FACT (search) [ARH-DTR] |
| **5R55W / 5R55N / 5R55S** | 1999 on, EEC-V (and later) | SSA-SSD, TCC, three pressure-control solenoids (PCA, PCB, PCC), TSS, intermediate shaft speed, OSS, digital TR | Manual valve | INFERENCE (GK); nothing fetched |
| **CD4E** (transaxle) | 1994 on, EEC-IV then EEC-V | SS1 (1-2 / 3-4), SS2 (2-3), a 3-2 timing / coast clutch solenoid, a pulsed lock-up (TCC) solenoid, EPC. Lock-up available in 2nd, 3rd, 4th | Manual valve | FACT (search) [SCR-CD4E] [WM-CD4E] |
| **AXOD-E / AX4S / AX4N** (transaxles) | 1991 on, EEC-IV then EEC-V | SS1, SS2, SS3, EPC, TCC (listed as "PWM" on the AX4N), a turbine speed sensor. **The solenoid sequence differs between AX4S and AX4N** (a module for one sets codes on the other: 623 or P1779) | Manual valve | FACT (search) [TSB-0018] [TG-AX4N] [SNX-AXTSS] |
| BTR 85LE / 95LE / 93LE (Australian Falcon) | EA-AU | UNKNOWN from sources. INFERENCE (GK): the EB-EL four-speed has its own transmission module; in the AU the EEC-V controls it | | INFERENCE (GK) |

## 2. Per transmission

### 2.1 AODE / 4R70W / 4R75W

**Shift solenoid truth table.** FACT [MK8-OBD] "Solenoid Operation Chart" (1998 Mark VIII workshop
manual, 4R70W, read in full); [SNX-AODE]/[EXF-4R70] search extracts agree. The 1998 unit has the
same two on/off shift solenoids and valve body logic as 1996-97 (INFERENCE: the 1998 change was the
harness and the digital TR sensor [SNX-VBID]); a 1996-97 Ford chart was not reached.

| Lever | PCM commanded gear | SS1 (A) | SS2 (B) | TCC | Label |
|---|---|---|---|---|---|
| P, R, N | 1 | ON | OFF | HD | FACT [MK8-OBD] (one row "P/R/N") |
| OD | 1 | ON | OFF | HD | FACT |
| OD | 2 | OFF | OFF | EC | FACT |
| OD | 3 | OFF | ON | EC | FACT |
| OD | 4 | ON | ON | EC | FACT |
| OD with overdrive off (TCS) | 1, 2, 3 | as OD 1-3 | as OD 1-3 | HD, EC, EC | FACT (the chart has a "(D) w/OD OFF" block with gears 1-3 only) |
| Manual 2 | 2 | OFF | OFF | EC | FACT |
| Manual 1 | 1 | ON | OFF | HD | FACT |
| Manual 1, pulled in above a calibrated speed | 2 | OFF | OFF | EC | FACT (footnote: "the transmission will downshift from the higher gear until the vehicle speed drops below this calibrated speed") |

EC = electronically controlled, HD = hydraulically disabled: the converter clutch cannot apply in
1st or in P/R/N whatever the TCC output does; it can in 2nd, 3rd and 4th.

**What each pattern gives in each lever position** (FACT [MK8-OBD], worked from its four "Shift
Solenoid Failure Mode" charts, which list the gear obtained for every commanded gear with one
solenoid stuck; all sixteen OD cells agree with the chart above):

| SS1 | SS2 | Lever OD | Lever 2 | Lever 1 |
|---|---|---|---|---|
| ON | OFF | 1 | 1 | 1 |
| OFF | OFF | 2 | 2 | 2 |
| OFF | ON | 3 | 2 (no engine braking) | 2 (no engine braking) |
| ON | ON | 4 | 2 (no engine braking) | 2 (no engine braking) |

**Correction to the first pass:** manual 2 does not hold 2nd "whatever the solenoids". With SS1 on
and SS2 off the gearbox is in 1st in every forward lever position. In 2 and 1 the manual valve only
blocks 3rd and 4th (those patterns give 2nd, without engine braking); the module holds 2nd in
manual 2 by commanding OFF/OFF. Levers 2 and 1 are the same to the hydraulics in these charts;
the difference is the module's command. A plant needs `max_gear = 2` for both, not a held gear.

Decode for a plant: (ON, OFF) = 1st, (OFF, OFF) = 2nd, (OFF, ON) = 3rd, (ON, ON) = 4th, capped at
2nd in levers 2 and 1; R gives reverse and P, N give no drive whatever the solenoids. All off (no
power) = 2nd in any forward position.

| Item | Value | Label, source |
|---|---|---|
| Ratios 4R70W | 2.84, 1.55, 1.00, 0.70; reverse 2.32 | FACT [WIKI-AOD] [GBL-4R70] (pages read; the second gives them for a 1999 Town Car 4.6 with a 3.27 axle); FACT (search) [GS-4R70] [MT-4R70]. **2.32 stands, 2.23 is wrong for the 4R70W**: the gearset is a Ravigneaux set (FACT [WM-TB97]) in which reverse and overdrive use the same sun and ring gears, so 1/reverse = 1/overdrive - 1; 0.70 (0.699) gives 2.32-2.33, while 2.23 would need a 0.690 overdrive (calc; the AOD's 0.667 and 2.00 obey the same rule). 2.23 appears in [AA-AODE] and in lists for the later 4R75W (search extract, unconfirmed) |
| Ratios AOD / AODE | 2.40, 1.47, 1.00, 0.67; reverse 2.00 | FACT [WIKI-AOD]; FACT (search) [F150-AOD] [GS-4R70] |
| SS1, SS2 coil | 20-30 ohm each (Ford); on/off; one shared feed from vehicle power (case connector pin 4), the module switches each low side | FACT [WM-TB97] [MK8-OBD] (Sonnax prints 20-40 ohm [SNX-F095]) |
| TCC solenoid | 10-16 ohm on the 1997 Thunderbird and 1998 Mark VIII. Fed from the same vehicle power pin, low side to the module. Ford's 1998 tester offers only "TCC OFF or ON"; the PIDs TCCMACT/TCCMCMD exist beside it. Whether the 1996-97 strategy pulses it: UNKNOWN from documents (a forum post calls the 1996 solenoid "modulated", and lists a 1-3 ohm part for 1992-95 and the 10-16 ohm part for the 1996-on valve body). Read it from the ROM; a plant should accept a duty and treat a steady output as 0 or 100 % | resistance FACT [WM-TB97] [MK8-OBD]; the rest FACT (search) [EXF-TCC] / UNKNOWN |
| TCC availability | hydraulically disabled in 1st and in P/R/N; available in 2nd, 3rd, 4th. A shorted (always on) TCC circuit stalls the engine "in second (OD, 2 range) at low idle speeds with brake applied"; open circuit = never applies | FACT [MK8-OBD] |
| EPC solenoid | variable force solenoid, 2.48-5.66 ohm (3-6 ohm Sonnax). Open circuit = maximum EPC pressure, harsh engagements and shifts; short circuit = minimum pressure (minimum capacity) and the module limits engine torque. So pressure falls as current rises and the no-current failsafe is full pressure. Tester steps: 0, 15, 30, 45, 60, 75, 90 psi (0-620 kPa) | FACT [WM-TB97] [MK8-OBD] [SNX-F095] |
| EPC and line pressure | EPC 15-25 psi at idle in P, N, OD, 2, 1 (0-7 psi in R) and 83-93 psi at WOT stall; line 55-94 psi at idle (54-92 in R) and 160-210 psi at WOT stall (207-267 in R) | FACT [MK8-OBD] "Line Pressure Chart" |
| EPC current | about 1 A at idle, falling as the throttle opens (an ATSG procedure); "1 amp max" (former Ford engineer, forum). Early Ford EPC drivers chop at about 600 Hz | FACT (search) [ATSG-AXOD] p. 112, [FTE-EPC]; FACT [GEARS-PWM] for the frequency. A current-against-pressure curve: UNKNOWN |
| Range sensor to 1997 (MLPS / TR, analogue) | one resistor ladder between the TR signal (PCM pin 64) and signal return; see the table below | FACT [WM-TB97]; FACT (search) [FSC-MLPS] |
| Range sensor 1998 on (digital TR) | four lines TR4, TR3A, TR2, TR1 (PCM pins 50, 64, 49, 34 on the Mark VIII; its connector table prints 3 for TR1, its pinpoint test and the 1997 truck charts say 34). Scan tool pattern TR_D per position: P 0000, R 1100, N 0110, OD 1111, manual 2 1001, manual 1 0011 (1 = open; the R row agrees with "TR1 and TR2 closed" only in the bit order TR4 TR3A TR2 TR1) | FACT [MK8-OBD] pinpoint test D; levels (closed 0 V, open 9-14 V; TR3A 0 V or 1.3-1.8 V) FACT (search) [ARH-DTR]; the bit order is an INFERENCE from the two |
| TFT / TOT | NTC thermistor between the TFT pin and signal return. Ford table (identical in both manuals): -40 to -20 C 967k-284k; -19 to -1 C 284k-100k; 0-20 C 100k-37k; 21-40 C 37k-16k; 41-70 C 16k-5k; 71-90 C 5k-2.7k; 91-110 C 2.7k-1.5k; 111-130 C 1.5k-0.8k; 131-150 C 0.8k-0.54k ohm. Curve points for a definition (band edges): -40 C 967k, -20 C 284k, 0 C 100k, 20 C 37k, 40 C 16k, 70 C 5k, 90 C 2.7k, 110 C 1.5k, 130 C 0.8k, 150 C 0.54k. Code limits: P0712 at 157 C (315 F) indicated, P0713 at -40 C | FACT [WM-TB97] [MK8-OBD]. Pull-up value in the module: UNKNOWN |
| OSS | variable reluctance pickup, coil 450-750 ohm, reading **six holes machined around the ring gear** to 2003: 6 pulses per output shaft revolution. From 2004 a new sensor reads the 24 parking pawl lugs (4 times the rate; the parts do not interchange) | FACT [ATRA-INT] [WM-TB97] [MK8-OBD]; [MM-OSS] agrees (search) |
| VSS | a separate sensor with its own PCM pair (VSS+ / VSS-), not derived from the OSS on these cars. 8000 pulses per mile is the usual Ford figure for EEC-IV and most EEC-V | separate sensor FACT [WM-TB97]; 8000 per mile FACT (search) [SN-VSS] (forum and parts-seller level, no Ford document found); for FTE1 read the scale from the ROM |
| TSS | none on the 4R70W; the 4R70E/4R75E added an input speed sensor (it reads the forward drum through a non-magnetic sun shell) | FACT [ATRA-INT]; [TOMS-4R70] (search) |
| TCS (overdrive cancel), BOO (brake) | TCS to PCM pin 29, BOO to pin 92, TCIL lamp from pin 79 on the 1997 Thunderbird. Tapping the brake at 50 mph must release the clutch (rpm rises) and it re-applies about five seconds after release | FACT [WM-TB97] |
| Shift monitor | P0781/P0782/P0783 = "Engine rpm drop not detected when [1-2 / 2-3 / 3-4] shift was commanded by PCM" | FACT [MK8-OBD] |
| Converter | Ford stall speed chart, 1998 Mark VIII (4.6 DOHC): **2116-2471 rpm**. A forum copy of the 1997 chart: Mark VIII 2355-2746, Explorer/Mountaineer 5.0 2438-2838 rpm. Converters behind the 5.4 stall lower than behind the 4.6. Stall torque ratio and a K-factor curve: UNKNOWN (nothing published found). INFERENCE (calc): 2100-2500 rpm against roughly 350 Nm of WOT torque at that speed gives K at stall of about 112-134 rpm/sqrt(Nm); use about 120 with a stall torque ratio near 2.0 and coupling near speed ratio 0.85-0.9 (GK for a passenger-car three-element converter) until a ROM or bench figure replaces it | stall FACT [MK8-OBD]; FACT (search) [EXF-STALL]; [WIKI-AOD] for the 5.4 remark; rest UNKNOWN / INFERENCE |
| Case connector (1998) | 2 signal return (TFT), 3 TCC, 4 vehicle power to the solenoids, 5 TFT, 6 EPC, 7 SS1, 8 SS2; circuits 359 GY/R, 473 R/LB, 361 R, 923 O/BK, 925 W/Y, 237 O/Y, 315 P/O | FACT [MK8-OBD] |

**MLPS / TR resistance and voltage per position.** Resistances FACT [WM-TB97] (the 1997
Thunderbird 4.6 manual's "Transmission Position Switch/Sensor: Electrical Specifications", with the
notes "Same values for overdrive or O/D CANCEL (DRIVE) on electronically controlled transmissions"
and "Same values for SECOND (electronic transmission)"); the same numbers and the voltage column
are FACT (search) [FSC-MLPS] (1994 Mustang manual, section 07-14A; the chart serves E4OD 1989-93 and
AODE 1992 on; [VSP-TR] says the sensor behaves the same on E4OD, AXODE, AODE and CD4E). The
Thunderbird copy prints the PARK minimum as 3370; every other row is its mid value plus or minus
10 %, and 4188 less 10 % is 3770, so 3370 is taken as a misprint. The voltages were not found on a
page that could be read: they stay FACT (search).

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
| Truth table (OD range) | 1st SS1 ON, SS2 OFF; 2nd ON, ON; 3rd OFF, ON; 4th OFF, OFF | FACT [TG-E4OD] (PDF read: "Shift solenoid apply sequence"); [JEGS-E4OD] agrees (search). Rows for P, R, N, manual 2 and 1 and the coast clutch column: not on that page, UNKNOWN |
| Failsafe | both off = 4th | INFERENCE (from the table) |
| Coast clutch solenoid | energised = coast clutch applied (engine braking); used in manual 2 and 1 and with overdrive cancelled; it does not lock the converter | FACT (search) [FTE-E4OD] (forum) |
| Ratios | 2.71, 1.538, 1.00, 0.71; reverse 2.18 | FACT [DH-E4OD] [F150-E4OD] (pages read). "E4OD and 4R100 share ratios": FACT (search) |
| Coils | shift, TCC (on/off) and coast clutch solenoids 20-30 ohm; PWM TCC (4R100, 1998 on) 10-20 ohm; EPC 4.0-6.5 ohm | FACT (search) [SNX-E4OD] [FTE-E4OD2] |
| Range sensor | the MLPS chart of §2.1 | FACT (search) [FSC-MLPS] |
| TOT | "around 37K to 100K ohms" cold; EEC-IV codes 66 (TOT) and 67 (MLPS) | FACT (search) [OB-E4OD] |
| EEC-IV pins, 1991 F-series with E4OD | 52 "xmsn throttle valve sol #1" (the table's row label is SS), 55 coast clutch solenoid, 38 electronic pressure control, 53 "clutch sw" (row label CCO, converter clutch override), 41 transmission O/D switch, 32 O/D cancel lamp, 30 manual lever position, 42 transmission oil temperature (7 on the diesel), 2 BOO, 3/6 VSS | FACT (repo) [ET98 table 16] |
| EEC-IV pins, 1992-93 F-150 to F-350 4.9/5.0/5.8 with E4OD | **19 shift solenoid 2** (PPL/ORG), 52 shift solenoid 1 (ORG/YEL), 53 TCC solenoid (PPL/YEL), 55 coast clutch solenoid (BRN/ORG), 38 EPC (WHT/YEL), 37 EPC power / VPWR, 42 TOT (ORG/BLK), 30 manual lever position sensor, 41 and 32 overdrive cancel switch (the chart's label for both; [ET98] has 32 as the lamp), 12 4x4, 2 BOO, 3/6 speed signal from the PSOM | FACT [PIN-F92]. This closes the first pass's unknown: SS2 is pin 19; pin 53 is the converter clutch |

### 2.3 A4LD / A4LDE, 4R44E / 4R55E / 5R55E

| Item | Value | Label, source |
|---|---|---|
| A4LD, 4R44E, 4R55E ratios | 2.474, 1.474, 1.000, 0.750; reverse 2.111 | FACT [TRS-A4LD] (page read: these five A4LD figures); FACT (repo) `emulator/definitions/vehicles/ford-explorer-40-auto-1994.toml` (S-TRS-A4LD, S-GBL) |
| A4LD EEC-IV pins, 1994 Explorer/Ranger 4.0 | **52 = 3-4 shift solenoid** (ORG/YEL), **53 = converter clutch solenoid** (PPL/YEL), 30 = park/neutral switch (clutch switch on a manual), 2 BOO, 3/6 VSS. The 1993 Mustang 2.3 manual has the clutch on "pin 53 or 14" and the 3-4 solenoid on "pin 52 or 51" (search extract) | FACT [PIN-X94]; FACT (search) [FSC-A4LD]. The same two pins carry SS1 and TCC on the E4OD trucks |
| 5R55E | "mechanically a 4-speed": the fifth ratio is the overdrive band applied in 1st, between 1st and 2nd | FACT [TRS-A4LD] |
| 5R55E ratios | 2.47, 1.87, 1.47, 1.00, 0.75 (the extra gear is 1st with the overdrive unit applied) | INFERENCE (GK) |
| A4LD solenoids | converter clutch (2-pin case connector, 1985-87); plus the 3-4 shift (3-pin connector, mid-1988 on). EEC-IV codes 566 or 86 (3-4 circuit), 629 / 626 or 89 (clutch) | solenoids and connectors FACT [TRS-A4LD]; codes FACT (search) [FSC-A4LD]; FACT (repo) [ANY1 §8.5]: KOEO tests 629 and 566 |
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
| Solenoid truth table | §2.1: 1 = ON/OFF, 2 = OFF/OFF, 3 = OFF/ON, 4 = ON/ON; P, R, N = ON/OFF; levers 2 and 1 capped at 2nd | FACT [MK8-OBD] (a 1998 chart; no 1996-97 chart was reached); not yet checked against FTE1's code (the states it writes): UNKNOWN |
| Coils, sensors (1997 Thunderbird manual) | SS1, SS2 20-30 ohm; TCC 10-16 ohm; EPC 2.48-5.66 ohm; OSS 450-750 ohm; the TR ladder and TFT table of §2.1 | FACT [WM-TB97] |
| TR | analogue, A/D channel 2, six windows (table 1:4452). **All six Ford manual voltages fall inside the six ROM windows in the same order**, and the P and N values fall inside the self-test's narrow P (891..912 counts) and N (563..610) windows | windows FACT (repo); voltages FACT (search) [FSC-MLPS]; the match is a calc. It turns the repo note's gear names from INFERENCE into well supported |
| TR resistances | P 3770-4607, R 1304-1593, N 660-807, OD (and OD cancel) 361-442, 2 190-232, 1 78-95 ohm, from this car's own manual | FACT [WM-TB97] |
| TR counts to drive | P 902, R 737, N 599, OD 428, 2 280, 1 139 (from the manual's volts). The repo note's window centres (901, 787, 587, 459, 311, 150) also read correctly; the manual's values are what the car sends | calc |
| TFT | A/D channel 0, thermistor function 1:2132; valid -45 F to 339 F, KOEO 20..240 F | FACT (repo) |
| OSS | device capture 0x0C2C-0x0C2F; speed = constant / period / (4 x [1:4486]); the repo note prints "= 6" there. The ring has six holes on every 4R70W to 2003 (FACT [ATRA-INT]), so 6 pulses per output revolution is the hardware figure; that [1:4486] is that count stays an INFERENCE until the value is re-read | FACT (repo) for the code; FACT [ATRA-INT] for the ring |
| VSS | device capture 0x0C18-0x0C1D; a separate vehicle speed input: the car has a VSS pair on PCM pins 58 (+) and 33 (-) beside the OSS on pin 84 | FACT (repo); FACT [WM-TB97]. Pulses per mile: 8000 is the usual Ford figure (FACT (search) [SN-VSS]); not confirmed for this car |
| TSS | none (no P0715 in the DTC table) | FACT (repo) |
| EPC | command byte 0x12BE to register 0x0F63; a feedback voltage on ext A/D 9 must be at least a value that **falls** as the command rises and rises with VPWR, else P1747 | FACT (repo). INFERENCE: the feedback is the solenoid's low-side voltage or a current sense; the plant answer is a function of command and battery voltage |
| Switches | TCS (0x0F30 bit 1, P1780 in self-test), BOO (P1703 in self-test), 4x4L | FACT/INFERENCE (repo) |
| PCM pins (connector C269, 1997 Thunderbird 4.6) | **1 SS2** (circuit 315 P/O), **27 SS1** (237 O/Y), **54 TCC solenoid** (924 BR/O), **81 EPC solenoid** (925 W/Y), **84 OSS (+)** (970 DG/W), **64 TR sensor** (199 LB/Y), **37 TFT** (923 O/BK), 91 signal return (359 GY/R), 90 reference voltage (351 BR/W), 29 TCS (224 T/W), 79 TCIL lamp (911 W/LG), 92 BOO (511 LG), 58 VSS+ (679 GY/BK), 33 VSS- (676 PK/O), 48 tachometer feed, 71 and 97 VPWR (361 R), 55 keep-alive power, 30 octane adjust | FACT [WM-TB97] "Powertrain Control Module: Connector Views" (two page images, read). The 1996 and 1997 Crown Victoria 4.6 charts give the same pins for all of these (FACT [PIN-CV96] [PIN-CV97]); FACT (repo) [connector-104.md] |
| Axle ratio | 8.8 in axle (3.25 pt fill; a 7.5 in axle also exists in the range) with 3.08 and 3.27 gear sets listed for 1996 and 1997 Thunderbird/Cougar; which one a 4.6 car has: still UNKNOWN (INFERENCE GK: 3.27 on 1996-97 4.6 cars). The 1997 manual copy has no ratio table; an axle tag list has "Cougar, Thunderbird 95-96 3.08 8.8" (search extract, engine not stated). Carry the ratio in the vehicle file as a labelled assumption | FACT [WM-TB97] for the axle sizes; FACT (search) [APP-97] [FPD-96] [CARS-97] [FTE-AXLE] |
| Converter | no stall figure for this car found; use the 4R70W data of §2.1 (Mark VIII chart 2116-2471 rpm) as a labelled stand-in | §2.1 |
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
   (FACT [MK8-OBD]: open circuit = maximum EPC pressure, short = minimum); the failsafe (no current)
   is full pressure.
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
| P0781-P0783 | 1-2, 2-3, 3-4 shift error: "engine rpm drop not detected when [the] shift was commanded by PCM" (FACT [MK8-OBD]) | engine speed must fall by the ratio step after the command, with a shift that completes in well under a second | MPAL6 has them (FACT (repo) catalogue); FTE1 UNKNOWN |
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
   the definition's truth table to get the target gear, then apply the lever's cap (4R70W levers
   2 and 1: at most 2nd); an unknown pattern keeps the gear and is reported. With no electrical power the table's all-off row applies (2nd on the 4R70W, 4th on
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
   allows it (4R70W: 2nd, 3rd, 4th; hydraulically disabled in 1st, P, R, N), a clutch torque ramps in and pulls slip to zero over about 0.5 s; duty between the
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
max_gear = 2                     # 4R70W: 3rd/4th patterns give 2nd; the 1st pattern still gives 1st (§2.1)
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

Closed by the second pass (see the rows above): the 4R70W truth table with its N, manual 2 and
manual 1 rows; reverse 2.32; the MLPS ladder and TFT table from the 1997 Thunderbird manual; the
OSS ring (6 holes); the 1997 Thunderbird PCM pins for SS1, SS2, TCC, EPC, OSS, TR, TFT; the digital
TR table; the E4OD table, ratios and its SS2 pin (19); the A4LD pins (52, 53) and ratios.

1. Still blocked: `www.fordservicecontent.dealerconnection.com` answers 403 "Access Denied" to a
   plain fetch, so [FSC-MLPS] (the voltage column), [FSC-AODE] and [FSC-A4LD] stay FACT (search).
   A 1996-97 Ford solenoid chart was not reached; the 1998 chart is used.
2. FTE1: whether the patterns its code writes per gear and lever equal the §2.1 tables. Trace from
   the P0750/P0755 sites (8:CD9E, 8:CDE3).
3. FTE1: how its shift monitor works (Ford's wording is an engine rpm drop after the command) and
   how it computes converter slip with no TSS (engine rpm against OSS x gear ratio is the likely
   form); the thresholds.
4. FTE1: the meaning of cal value [1:4486] (6 = OSS pulses per revolution?) and the device tick,
   to set OSS and VSS frequency scales; the VSS pulses per mile; the EPC feedback's electrical form.
5. 1996-97 Thunderbird 4.6 axle ratio (3.08 or 3.27); converter stall torque ratio and K-factor
   curve (only stall speed ranges were found, none for this car).
6. Whether the 1996-97 4R70W strategy pulses the TCC solenoid (read FTE1's TCC output code); the
   EPC current-against-pressure curve and the TFT and TR pull-up values in the module.
7. The truth tables for 4R44E/4R55E/5R55E, 5R55W/N, CD4E, AX4S and AX4N; the E4OD rows for P, R, N
   and manual ranges and its coast clutch states per row.
8. Corpus gearboxes marked INFERENCE (GK) in §4, the Australian BTR units above all (which module
   controls them, their solenoids), and MPAL6 (4R70W or 4R100).
9. The Scorpio A4LDE's five solenoids: names and table.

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

Web, read in full in the second pass (2026-11-26):
- [WM-TB97] 1997 Ford Thunderbird V8-4.6L (VIN W) workshop manual copy, index <https://workshop-manuals.com/ford/thunderbird/v8-4.6l_vin_w/fullindex/>. Pages used: PCM connector views <https://workshop-manuals.com/ford/thunderbird/v8-4.6l_vin_w/powertrain_management/computers_and_control_systems/powertrain_control_module_-_engine_control_module/component_information/diagrams/diagram_information_and_instructions/page_4061/> and `page_4062/`; under `transmission_and_drivetrain/automatic_transmission/transaxle/`: `transmission_position_switch/sensor_a/t/component_information/specifications/electrical_specifications/`, `transmission_temperature_sensor/switch_a/t/component_information/specifications/`, `shift_solenoid_a/t/...`, `torque_converter_clutch_solenoid_a/t/...`, `pressure_regulating_solenoid_a/t/...`, `transmission_speed_sensor_a/t/...` (each `component_information/specifications/electrical_specifications/`), `planetary_gears_a/t/component_information/description_and_operation/`, `torque_converter_clutch_a/t/component_information/testing_and_inspection/`
- [MK8-OBD] 1998 Mark VIII Workshop Manual, section 307-01 Automatic Transmission 4R70W, Diagnosis and Testing (56-page PDF, forum attachment): <https://www.lincolnvscadillac.com/forum/attachments/mark-viii-transmission-on-board-diagnostics-pdf.828579452/>. Solenoid operation chart and failure mode charts pp. 19-21, TFT table pp. 29-30, digital TR p. 32, line pressure and stall speed pp. 48-50, connector pins pp. 17-18
- [ATRA-INT] ATRA 2009 seminar pages "4R70W/4R70E/75E Interchange Information" (ring gear and OSS, sun shell): <https://atracom.blob.core.windows.net/manuals/individual/2009/2009-85.pdf>
- [PIN-CV96] <https://troubleshootmyvehicle.com/ford/4600-crown-vic/1996-pcm-connector-pinout> and `?start=1`; [PIN-CV97] <https://troubleshootmyvehicle.com/ford/4600-crown-vic/1997-pcm-connector-pinout> and `?start=1`; [PIN-F97] <https://troubleshootmyvehicle.com/ford/4600-5400/pcm-pin-out-chart>
- [PIN-F92] 1992-93 F150-F350 PCM 60-pin chart (4.9, 5.0, 5.8): <https://troubleshootmyvehicle.com/ford/4900-5000-5800/pcm-pin-outs>; [PIN-X94] 1994 Explorer/Ranger 4.0 PCM chart: <https://easyautodiagnostics.com/ford/4000/pcm-connector-pinout>
- [TG-E4OD] <https://res.cloudinary.com/transgo/wbiss/sk/SKE4OD.pdf> (page 4); [DH-E4OD] <https://www.dieselhub.com/transmission/e4od.html>; [F150-E4OD] <https://www.f150hub.com/trans/e4od.html>
- [TRS-A4LD] <https://www.therangerstation.com/tech/ford-ranger-a4ld-automatic-transmission/> (the old `tech_library/a4ld.shtml` address redirects here)
- [SNX-F095] Sonnax F095HD/F098HD valve body tech sheet (coil resistances, clutch application chart): <https://d2q1ebiag300ih.cloudfront.net/uploads/part/4958/F095HD_F098HD_Tech-Install.pdf>; [SNX-VBID] Sonnax AODE/4R70W valve body identification (1996-97 wired harness, 1998-2000 solid harness): <https://www.sonnax.com/tech_resources/369-aode-4r70w-75w-valve-body-identification> (this is what `tech_resources/369` is; it holds no solenoid chart, so [SNX-AODE] below is a different Sonnax page seen only as an extract)
- [CT-AOD] CarTech, "Ford AOD and 4R70W Transmission History and Evolution" (book excerpt): <https://cartechbooks.com/techtips/ford-aod-and-4r70w-transmission-history-and-evolution>; [WIKI-AOD] <https://en.wikipedia.org/wiki/Ford_AOD_transmission>; [GBL-4R70] <https://gearboxlist.com/ford/4r70/>
- [GEARS-PWM] Gears Magazine, "Exploring PWM frequency and duty cycle": <https://gearsmagazine.com/magazine/exploring-pwm-frequency-and-duty-cycle/>

Web (search extracts only, second pass):
- [EXF-STALL] <https://www.explorerforum.com/forums/threads/5-0-torque-converter-stahl-speed.71659/latest>; [EXF-TCC] <https://www.explorerforum.com/forums/posts/1335910/> and <https://www.explorerforum.com/forums/threads/2000-transmission.480210/post-3772567>
- [FTE-EPC] <https://www.ford-trucks.com/forums/1513686-e4od-epc-question.html>; [FTE-AXLE] <https://www.ford-trucks.com/forums/974274-rear-axle-tag-codes.html>
- [SN-VSS] <https://stangnet.com/mustang-forums/goto/post?id=9166326>; <https://www.moderndriveline.com/shop/87-93-mustang-speed-sensor-vss-speedometer-cable-connection/>
- [ATSG-AXOD] p. 112 (EPC current at idle): <https://www.manualslib.com/manual/1317076/Atsg-Axod.html?page=112>

Web (search extracts only, first pass, see §0; keys re-listed above were since read):
- [FSC-MLPS] 1994 Mustang Workshop Manual, section 07-14A Manual Lever Position Sensor: <https://www.fordservicecontent.dealerconnection.com/pubs/content/~WSRB/~MUS~LEN/21/SRB7EA07.HTM> (also SRB7EA05, SRB7EA06)
- [FSC-AODE] 1994 Mustang Workshop Manual, section 07-01 AODE: <https://www.fordservicecontent.dealerconnection.com/pubs/content/~WSRB/~MUS~LEN/19/SRB71026.HTM>
- [FSC-A4LD] 1993 Mustang Workshop Manual, section 07-01A A4LD: <https://www.fordservicecontent.dealerconnection.com/pubs/content/~WSPB/~MUS~LEN/20/SPB71A05.HTM>
- [SNX-AODE] Sonnax AODE/4R70W/4R75W Zip Kit quick guide (the first pass gave <https://sonnax.com/tech_resources/369>, which is the valve body identification page [SNX-VBID]; the zip kit guide's address is not known)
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
