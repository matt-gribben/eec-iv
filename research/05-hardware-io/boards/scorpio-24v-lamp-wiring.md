# Cosworth 2.9 24V: the self-test output, and whether each car has an engine lamp

Two different cars carry this engine. The BOA module (EEC-IV) was in the 1991-94 Granada
Scorpio (the Mk3 Granada; "Scorpio" was its top trim, and the name it was sold under in some
markets). The BOB module (EEC-V) was in the 1995-98 Scorpio, a different car that replaced the
Granada. "Scorpio" alone in this note means the 1995-98 car.

**Status:** compiled 2026-12-01 to settle `[self_test] mil` for the BOA ledgers (GTAS4 = 1GAA, BABY)
and the BOB ledger (ABAR0 = EXIT). Labels: FACT (a source states it, cited), INFERENCE (reasons
given, with what would confirm it), UNKNOWN. Source ids are in section 6. Pages that did not load
are listed there as "not read" and are not used as evidence.

## 1. Summary

| | BOA (EEC-IV, EMA-100, 1991-94; 1GAA, 1GAB, BABY) | BOB (EEC-V, 104-pin, 1995-98; EXIT, ABAR0) |
|---|---|---|
| Engine lamp on the car | **None found.** No source names one for the 1991-94 car; UNKNOWN from a primary source, INFERENCE "none" (section 3.4) | **None.** FACT, three fordscorpio pages ([FSCO-EECV], [FSCO-OBD2A], [FSCO-OBDDET]); the Scorpio '95 cluster lists no engine lamp ([WSM95-33]) |
| Module output that would drive it | Only HSO 9 can: port 0x092F bit 5 reaches no pin (FACT, HWREF; section 2.2) | R61 bit 1 on the expander's LSO A (FACT, code: [r-obd.md](../abar0-definition/r-obd.md) section 3); EXIT never sets it (1:577A = 00) |
| Connector pin for the lamp | None | UNKNOWN. The BOB harness description names no lamp pin; on the US 104-pin Contour the lamp is pin 2 ([C421]) |
| STO pin | J1-17 from HSO 9: INFERENCE, strong (section 3.2) | No STO. EEC-V reports over the DLC (pins 13, 15, 16), FACT [FSCO-24V] |
| STI pin | J1-48: INFERENCE, strong (section 3.2) | None |

## 2. What the repository already settles

### 2.1 The strategy side (BOA)

- FACT ([GTAS4.md](../boa-definition/GTAS4.md) sections 4, 8, 16.4): R47.7, the self-test output
  bit, goes to HSO 9 at 0x4A63-0x4A71. The KOEO codes are decoded from HSO 9 (run
  `koeo_sti_only`). The same bit also lands in port 0x092F bit 5 through the store
  `(R47 & 0xEB) >> 2` at 0x4B4F-0x4B58. With a continuous fault the bit is held on (run
  `faults/mil_running_ect_open`).
- FACT (the same file): this is ANY1's code at moved addresses. ANY1.md section 8.3 has the same
  two writes, and in section 9.2 it guesses that HSO 9 is STO and 0x092F.5 is the lamp
  (INFERENCE there). Section 2.2 below shows that guess cannot hold.

### 2.2 Port 0x092F has no bit 5 pin (new here)

- FACT, HWREF section 14-4.11 (PDF p. 316, the 81C61 RAM-I/O and 81C62 RAM/CART chapter): "The
  parallel I/O port consists of five quasi-bidirectional input/output circuits that allow each port
  I/O pin (I/O-0 thru I/O-4) to function as an input, an output, or both."
- FACT, HWREF Figure 14-3 ("81C61 AND 81C62 PARALLEL I/O PORT DATA FORMAT", same page): bits 0-4
  are the five port lines. Bits 5-7 are marked "Don't care. No affect on port operations if
  written. Read as 'ones'."
- FACT ([rom-demand.md](./eec-iv/rom-demand.md) section 3): only the 81C61 and 81C62 have this
  off-chip port. ANY1 is in the list of images that write 0x092F, and 1GAA is ANY1's code
  (GTAS4.md section 1).
- INFERENCE (strong): the EMA-100 carries an 81C61 or 81C62, because its code writes 0x092F and
  reads bit 1 back as a switch input (`cold_idle_sw2`, GTAS4 ledger). On either chip, bit 5 of
  0x092F drives nothing. The R47.7 copy is a side effect of the shift that moves R47 bits 2-6 onto
  port bits 0-4. A9L does the same with `R47 >> 2` at 0x2604-0x2607
  ([ports-sto-path.md](../hsi-koeo-research/ports-sto-path.md) section 2.1), and there too the
  port carries only ShLight, AM1, AM2, Fan and Hi_fan on bits 0-4.
- **So on the BOA only one output carries the self-test bit to a pin: HSO 9.** What would confirm
  it: a photo of an opened EMA-100 showing the companion chip's part number. Any chip that decodes
  0x092F has only five lines, so the photo would only confirm the chip, not change the answer.

### 2.3 The board side (EEC-IV, 60-pin)

- FACT ([schematic-xsk-e7rf-3458.md](./eec-iv/schematic-xsk-e7rf-3458.md), a 1987 US board): J1-17
  is "STO", driven by Q10 (a TIP121 Darlington) from HSO 9, which the drawing labels "STO/KTS".
  That is the same HSO channel the BOA strategy uses for STO.
- FACT ([eectch98], the repo's `research/10-sources/ford_eectch98.pdf`, the pin table): pin 17 is
  "STO/MIL" on the 1989-93 Mustang (A9L) and the 1991 Ranger. On three 1991 F-series charts that
  the author took from Ford wiring diagrams, it is "check engine lamp". The description column
  reads "Self-test output check Engine". [eectec10] gives the same row. So on US EEC-IV cars the
  lamp and the self-test output are **one line**, pin 17.
- FACT ([EFIDY]): the community 60-pin table has pin 17 as "MIL" for every US strategy column
  (CBAZA, CZAJL, CZAW0, GSALI, GURE, LUX0, GUFB, T23B, CBAZ0) and "STO/MIL" for the 1988 Mustang
  speed-density column. The GHAJ0 (Escort RS Cosworth) column gives "Self Test" and pin 48 "STI".
- FACT (repo): `emulator/definitions/connectors/eec-iv-60.toml` maps only supplies and grounds. It
  leaves signal pins to each ledger's `[signals] <id>.connector`.
- On this board the STO driver is an open-collector Darlington, so "lamp lit" means the line is
  pulled to ground. That is INFERENCE, already in
  [hsi-sti-sto.md](../hsi-sti-sto.md) C9. It conflicts with [FSCO-STAR]'s hobbyist description of
  STO as "a 5V output, that can drive, for example an LED or voltmeter". The board drawing is the
  better source. The EMA-100's own driver is UNKNOWN.

## 3. BOA (1991-94 Granada Scorpio 24V, EEC-IV)

### 3.1 Sources read

No BOA (pre-1995) wiring diagram or pin table was found on any page that loaded:
- fordscorpio's loom pages cover the 1995-on cars only: 12V EEC-IV, 16V/2.3/24V EEC-V.
- The granada-and-scorpio.com forum threads on BOA fault codes (t=421, t=526) did not resolve, and
  the Wayback Machine was offline.
- The LocostBuilders thread that a search summary says lists the 24V EMA-100 refused the
  connection.
- The fordmods EEC-IV thread returned an SQL error page.
None of these is evidence. Section 6 lists them.

### 3.2 The STO and STI pins: J1-17 and J1-48

**INFERENCE, strong.** STO is on J1-17, driven by HSO 9, and STI is on J1-48. The reasons:

1. The strategy's only self-test output with a pin is HSO 9 (section 2.2).
2. The 1987 board drives J1-17 STO from HSO 9 (section 2.3).
3. Every 60-pin table read puts STO on 17 and STI on 48 ([eectch98], [EFIDY], [AUTODIAG]).
4. FACT [ESCOS-PINS]: on a European EEC-IV Ford of the same era, the 1995 Escort RS Cosworth
   (GHAJ0, SMD-490 and SMD-190), the harness schematic sends pin 17 (BU/RD) and pin 48 (BU/WH) to
   "D19 Self Test Input Connector", and pin 60 to "Ground, D19". The 60-pin table's poster says
   this was "From electrical schematics checked against actual vehicle and spare harness". No lamp
   appears in either list.
5. FACT [FSCO-12V]: on the 1995-on Scorpio 2.9 12V (the later car, not the Granada Scorpio), which keeps an EEC-IV 60-pin module, "Pins 17
   and 48 of the PCM (A147) lead to the Data Link Connector (DLC) (D20)". [FSCO-STAR] gives that
   DLC's pins as 3 "Start Test Output" and 11 "Start Test Input" for the "2.9 12v" column, marked
   "Non EEC-V", and asks for "pins 3, 5, 11 & 16, these being, STO, Signal Ground, STI & +12V
   Battery Power". That is a Ford Europe EEC-IV harness in the same body family, with 17 and 48
   going to the diagnostic socket and no lamp.

What would make it FACT: a BOA harness page (a Ford EVTM for the 1992-94 Granada Scorpio 2.9 24V,
or the Haynes Granada/Scorpio 1985-94 wiring diagram) showing J1-17 and J1-48, or a continuity
check on an EMA-100 from J1-17 to Q-driver to HSO 9.

### 3.3 Where the self-test connector is on the BOA car

UNKNOWN. The '95 car uses the 16-pin DLC in the cubby right of the steering column ([FSCO-STAR],
[FSCO-EECV]). The Escort Cosworth uses a separate connector, D19. The pre-1995 Granada's connector
was not found.

### 3.4 Whether the BOA car has an engine lamp

UNKNOWN from a primary source. INFERENCE: it has none. The reasons:

- Section 2.2: if a lamp existed, it would have to hang on the STO line itself, the US arrangement
  (pin 17 "STO/MIL", section 2.3). The two European EEC-IV harnesses read here (sections 3.2.4
  and 3.2.5) send that line to the self-test socket and show no lamp.
- fordscorpio says the later EEC-V Scorpio has no lamp because Ford did not fit one ([FSCO-OBDDET]:
  "this was not incorporated into the Ford Scorpio because the EOBD was not enacted during the
  model production"). Nothing suggests the earlier car had one.
- The strategy does hold R47.7 on during a running fault. That is the behaviour of a lamp driver,
  but it is ANY1's US code carried over: on a US car the same pin feeds the check engine lamp. It
  shows what the code can do. It says nothing about how the car is wired.

What would settle it: the 1991-94 Granada Scorpio owner's handbook's warning-lamp page, or the
EVTM's instrument cluster pin list. If the cluster has no input from J1-17, there is no lamp.

### 3.5 What the BOA ledgers (GTAS4, BABY) should declare

- `signal.sto` stays on `hso:9`. Add `connector = { pin = 17, label = "INFERENCE", src = <this note
  section 3.2> }`. Add the same for `signal.sti` with pin 48.
- `signal.sto_port` (`port_out:0x092F.5`) is not a module pin: HWREF Fig. 14-3 says bit 5 has no
  effect. Its `src` and note should say so. The ledgers' current comment, "which of them drives the
  lamp is harness", should change to: "only HSO 9 reaches a pin; 0x092F bit 5 is not a port line
  (HWREF 14-4.11, Fig. 14-3)". The same correction applies to the ANY1 ledger (58665f2f) and to
  ANY1.md section 9.2.
- `self_test.mil`: leave it **undeclared**. The `src` comment should give the reason as "no lamp
  on the car (INFERENCE, this note section 3.4)". The "harness unknown" reason no longer applies.
  If a BOA source ever shows a lamp, it can only be on the STO line, and the declaration is then
  `mil = "signal.sto"`, as GUFB and VET1 have it.
- This closes COMPLETE.md blocker 1 as far as the code and the board decide it. What remains is a
  harness confirmation (sections 3.2 and 3.4), not a code trace.

## 4. BOB (1995-98 Scorpio 24V, EEC-V: the car that replaced the Granada)

### 4.1 Whether the car has a lamp: no

- FACT [FSCO-EECV]: "The EECV has fully implemented the OBDII diagnosis system (although there is
  no MIL or Check Engine light)". The same page says "If any are detected it will turn on a warning
  light in the instrument panel(not installed on the Scorpio)".
- FACT [FSCO-OBD2A]: "the 94 Scorpio was one of the first vehicles to have the new EECV powertrain
  control module - the Scorpio benefits from the OBDII port, even though the vehicle doesn't fully
  comply - there is no MIL (Malfunction Indicator Light), for example". Also: "The MIL light is an
  indicator used on US Spec cars to light a dashboard light that says 'Check Engine' - Scorpios
  don't have one."
- FACT [FSCO-OBDDET]: "It also illuminates a MIL light - but this was not incorporated into the
  Ford Scorpio because the EOBD was not enacted during the model production"; the Executive
  "Manages storage and erasure of Diagnostic Trouble Codes and MIL illumination (where fitted.)"
- FACT [WSM95-33] (Ford, Scorpio '95 manual 33-01-3, 11/97): the instrument panel component list
  has these lamps:
  - "Warning and control lights";
  - "Direction indicator light";
  - "Main beam indicator light";
  - "Low fuel level/ignition warning light";
  - "Auxiliary warning display";
  - "Anti-theft system control light";
  - "Brake system/oil pressure warning lights".
  None is an engine lamp. [WSM95-AWS] (33-02-1) lists the auxiliary display's warnings as door
  ajar, ice, low fuel, low coolant and low washer fluid.
- FACT (code, [r-obd.md](../abar0-definition/r-obd.md) section 3): EXIT's lamp mode byte
  1:577A = 00 (and 1:577B = 1:5778 = 00), so the code never requests the lamp for a code. This
  agrees with the car having none. The INFERENCE in r-obd.md, "a 1994 European calibration with no
  MIL duty", now has documentary support.

### 4.2 The pin

- FACT [FSCO-24V] (the 24V circuit description) names every PCM pin it uses and names no lamp.
  The pins it sends to the instrument side:
  - 43: "fuel flow" to the cluster (A30), for the trip computer;
  - 10, 79 and 80: "lead to the instrument interface module (A35)". What they carry is not
    stated, UNKNOWN.
  The DLC uses pins 13, 15 and 16. The 16V and 2.3 auto pages ([FSCO-16V], [FSCO-23A]) carry the
  same sentences.
- FACT ([C421] via [connector-c421.md](../ataff-definition/connector-c421.md)): on the US 1998
  Contour 2.5 V6 104-pin PCM, the "Check engine" lamp is pin 2. RUTH's lamp is a device bit
  (dev 0x0C82 channel 0 bit 3, INFERENCE in that research), which differs from EXIT's R61 bit 1 on
  the expander.
- UNKNOWN: which 104-pin connector pin R61 bit 1 (expander LSO A bit 1) reaches on a BOB board,
  and whether the Scorpio harness has a wire on it. INFERENCE: the harness has none, because the
  car has no lamp and the circuit description lists no lamp pin.

### 4.3 What the BOB ledger (ABAR0) should declare

- `self_test.mil`: leave it **undeclared**. The reason is the car having no lamp (FACT, section
  4.1), with the calibration agreeing (1:577A = 00). The missing expander pin kind is not the
  reason. If a lamp signal is ever added for completeness of the module's outputs, name it for the
  expander bit (R61 bit 1, LSO A bit 1). Its `connector` should be UNKNOWN; "pin 2" is the US
  Contour's and is untraced on BOB.
- EEC-V has no STO or STI on this car. Diagnosis is over the DLC (SCP on 15/16, 13 the programming
  line; FACT [FSCO-24V], roles INFERENCE in
  [eec-v-targets-report.md](../../../emulator/docs/plans/evidence/eec-v/eec-v-targets-report.md)).

## 5. Side findings

- FACT [FSCO-STAR]: the KOEO procedure for the 1995-98 Scorpio 12V (EEC-IV, the later car, not the BOA's Granada Scorpio) includes "Wait for 1 pulse /
  Depress fully and release throttle", then the fast codes. That is a single-pulse prompt answered
  at the pedal, the same shape as the BOA's traced KOEO prompt (GTAS4.md section 16.5, the
  kickdown worked for 1.5 s). This is a different strategy, so it corroborates the BOA prompt and
  does not prove it.
- FACT [eectch98]: "It looks like the SES/STO line is used to set the knock sensor threshold by
  pulsing the line". This matches the E7 board's "STO/KTS" label on HSO 9. The BOA's knock
  threshold select is HSO 4 and calibrated off (GTAS4 ledger `kts`), so it does not apply here.

## 6. Sources

### Read

| Id | Source | What was used |
|---|---|---|
| FSCO-24V | <https://fordscorpio.co.uk/24vlooms.htm>, "Wiring Loom Diagrams - 2.9 24V Auto Data", last update 11/07/2005; raw HTML fetched 2026-12-01, sha256 `ec967250…b2808f` | BOB circuit description: DLC 13/15/16, cluster pin 43, A35 pins 10/79/80, no lamp |
| FSCO-12V | <https://fordscorpio.co.uk/12vlooms.htm>, "2.9 12V Auto Data", last update 08/25/2006, sha256 `2328441d…75bb24` | "Pins 17 and 48 of the PCM (A147) lead to the Data Link Connector (DLC) (D20)"; EEC-IV readable "using a STAR tester" |
| FSCO-16V, FSCO-23A | <https://fordscorpio.co.uk/16vlooms.htm>, <https://fordscorpio.co.uk/23loomsauto.htm> | The same A35 and DLC sentences on the other EEC-V engines |
| FSCO-STAR | <https://fordscorpio.co.uk/star.htm>, "EEC-IV Code Reader", sha256 `0c183e81…17975192d` | DLC table: pin 3 "Start Test Output", 11 "Start Test Input", both "Non EEC-V", ticked for the 2.9 12v; STO "a 5V output"; KOEO procedure |
| FSCO-EECV | <https://fordscorpio.co.uk/eecv.htm>, sha256 `4b572037…ec225dd` | "no MIL or Check Engine light"; "warning light in the instrument panel(not installed on the Scorpio)" |
| FSCO-OBD2A | <https://fordscorpio.co.uk/obd2a.htm>, sha256 `631eb41d…88e938f` | "there is no MIL (Malfunction Indicator Light)"; "Scorpios don't have one" |
| FSCO-OBDDET | <https://fordscorpio.co.uk/obdindetail.htm>, sha256 `bd0ce353…c6fc63e4` | "not incorporated into the Ford Scorpio because the EOBD was not enacted" |
| WSM95-33 | Ford, Scorpio '95 manual, Basic Interior Electrical System 33-01-1 to 33-01-4 (11/97), <https://www.fordscorpio.co.uk/manual/electrical/intbasic/BasicIntDesc.pdf> (pdftotext) | Instrument panel component list |
| WSM95-AWS | Ford, Scorpio '95 manual, Auxiliary Warning System 33-02-1 (07/95), <https://fordscorpio.co.uk/manual/electrical/auxwarnsys/auxwarnspecs.pdf> | The auxiliary display's warnings |
| WSM95-329 | Scorpio 1995 WSM 329-04 Engine Management V6 24V, Description and Operation, workshop-manuals.com (WebFetch) | "the 104 pin (EECV) powertrain control module"; no lamp, self-test or pin text |
| ESCOS-PINS | EECTuning.org, "Cosworth EECIV GHAJ0 ANTI.bin pinout", <https://eectuning.org/forums/viewtopic.php?t=21686>, post by jsa, 2015-09-25 | Escort RS Cosworth SMD-490 and SMD-190 pin lists: 17 and 48 to "D19 Self Test Input Connector", 60 "Ground, D19" |
| EFIDY | <http://info.efidynotuning.com/pinouts.htm>, "ECU Pinouts" (Decipha), last updated 1-5-2016 | Pin 17 "MIL" on US strategies; GHAJ0 pin 17 "Self Test" |
| AUTODIAG | <https://www.auto-diagnostics.info/ford_eec_iv> | Generic table: 17 "Self Test Output (STO)", 48 "Self Test Input" |
| eectch98, eectec10 | `research/10-sources/ford_eectch98.pdf`, `ford_eectec10.pdf` (repo) | Pin 17 "STO/MIL" / "check engine lamp"; the SES/STO knock-threshold remark |
| HWREF | `research/10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf` (repo, Git LFS), section 14-4.11 and Figure 14-3, PDF p. 316 | The 81C61/81C62 off-chip port has five lines; bits 5-7 have no effect |
| C421 | `research/05-hardware-io/boards/eec-v/c421-contour-1998/` and `ataff-definition/connector-c421.md` (repo; Ford EVTM images via charm.li) | US 104-pin: "Check engine" lamp on pin 2 |
| Repo notes | GTAS4.md, COMPLETE.md, ANY1.md, r-obd.md, hsi-sti-sto.md, ports-sto-path.md, schematic-xsk-e7rf-3458.md, rom-demand.md, connector-104.md, eec-v-targets-report.md | As cited inline |

Downloaded pages and PDFs are kept as data under the session scratchpad (`dl-fsco/`,
`dl-manual/`, `dl-web/`); nothing from them was run.

### Not read (failed to load; no finding taken from them)

- granada-and-scorpio.com phpBB t=421 ("Poor Running - 24valve Cosworth (BOA)") and t=526 ("Engine
  fault codes"): DNS failure; the Wayback Machine returned "Temporarily Offline".
- LocostBuilders "Ford EEC-IV Module testing" (tid=215236): connection refused. A search summary
  says it names the 24V Scorpio's EMA-100 (91GB-12A650-AA) and gives wire colours for pins 17 and
  48. That is unverified and is not used.
- fordmods.com "EEC IV ECU DIAGNOSTIC" (t39072): the server returned an SQL error page.
- fordscorpio.co.uk/manual/ directory listings: HTTP 403.

### Would settle the open items

1. A Ford EVTM or a Haynes wiring diagram for the 1992-94 Granada Scorpio 2.9 24V. It would give
   the J1-17 and J1-48 destinations and the cluster's inputs (sections 3.2, 3.4).
2. The 1991-94 owner's handbook warning-lamp page (section 3.4).
3. A photo of an opened EMA-100 showing the companion chip and the J1-17 driver (section 2.2).
4. For BOB: continuity from expander LSO A bit 1 to the 104-pin connector on a BOB board, or the
   Scorpio '95 EVTM's PCM connector view (section 4.2). This is only needed if the module's outputs
   are to be wired for completeness. The car has no lamp.
