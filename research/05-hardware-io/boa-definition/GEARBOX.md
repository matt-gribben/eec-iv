# The BOA modules' automatic: 1GAA (GTAS4) and BABY (7af4e252) on the A4LD

**Images:** `research/09-calibrations/GTAS4/roms/1GAA.bin` and `7af4e252/roms/BABY.bin`.
**Ledgers:** `GTAS4/ledger.toml`, `7af4e252/ledger.toml` (`[signals]` tcc, ss34, trans_sw, nds,
vss, boo; `[plant.transmission] connector`; `[plant.inputs] switches`; the vehicle link).
**Car:** `emulator/definitions/vehicles/ford-scorpio-24v-auto-1991.toml` with
`emulator/definitions/transmissions/a4ld.toml`. **Proof:** `emulator/tests/boa_trans.rs`.
Addresses are 1GAA's unless marked; BABY's are in section 6. Labels as in [GTAS4.md](./GTAS4.md):
**FACT** = code, bytes or a cited run on the image; **INFERENCE** = reasoned, reason given;
**UNKNOWN**; **PLACEHOLDER** = a stand-in value, labelled where it is used.

Runs: eec-bench scripts in [`runs/gearbox/`](./runs/gearbox/) and [`runs/gearbox/baby/`](./runs/gearbox/baby/),
written by [`tools/gearbox_runs.py`](./tools/gearbox_runs.py) and taken with
`tools/run.sh IMAGE runs/gearbox/NAME.jsonl`; [`tools/summ.py`](./tools/summ.py) prints a log as
one line per engine status. The first line of each script says what it is for.

## 1. What the module has of the gearbox

The gearbox code is one routine, **0x974B-0x9AD5**, called each pass, that returns at once unless
the gearbox switch [0xD700] is 2 (`ldb R3e,[Rfe+e]; cmpb R3e,2` at 0x974B-0x9752). Its outputs
are the two solenoids; its inputs road speed (R1c = Ra9 at 0x9755), engine speed Ra6 (rpm x 4),
the kickdown switch (Re5.2) and the brake (Rea.1). FACT (code).

No other gearbox input or output exists in the image: the A/D scan table 0x46C5 gives every
converted channel a role (GTAS4.md section 4) and none is a range sensor or a fluid temperature;
no HSI is a turbine or output shaft speed; no HSO, LSO or BIDI write site other than HSO 1 and
LSO 4 serves the box (ANY1.md section 8.5 for the shared code). FACT. So the A4LD's 1-2 and 2-3
shifts are its own hydraulics (governor and throttle valve), as the transmission file has them:
INFERENCE from the module having no output for them.

## 2. Pins (FACT unless marked)

| Signal | Pin | What the module does | Evidence |
|---|---|---|---|
| `tcc`, the converter clutch | HSO 1 | Rcb.3 is the command; 0x4AF6-0x4B0F loads the HSO command 0x11 (set) with Rcb.3 set, 0x01 (clear) without: on/off, no duty | code; run road_auto_plugged (Rcb.3 with the clutch applied); KOEO 629 when its load is gone (run koeo_auto_unplugged) |
| `ss34`, the 3-4 shift solenoid | LSO 4 | R46.4: set at 0x9AC7, cleared at 0x9ABB | code; run road_auto_plugged (on from about 42 mph); KOEO 566 when its load is gone |
| `nds`, neutral/drive | A/D 10 | Re7.7 set at 512 counts and above (`cmpw [0x0116],0x8000` at 0x664D; the word is counts x 64), read only when [0xD6FF] is not 0 | code; test `the_boa_modules_read_every_lever_position`: 256 counts in P and N, 512 in R, OD, 2 and 1 (the KOEO bench's levels, GTAS4.md section 8) |
| `vss`, road speed | HSI 5 | Ra9 = 0.9 per Hz (ANY1.md section 11) | code; run road_auto_plugged: Ra9 83 at 41.9 mph with the car's 8000 pulses per mile (2.0 per mph) |
| `trans_sw`, the kickdown switch | port 0x0930 bit 3 | debounced into Rc7.5, copied to Re5.2 when [0xD4B0] is not 0 (0x673B-0x6745) | code; run kickdown_auto (section 4) |
| `boo`, the brake | port 0x0930 bit 4 | Rea.1 when [0xCBED] = 1; the routine tests it at 0x97B7 and 0x9A1B | code (GTAS4.md section 6) |

Pin polarity: a set LSO bit is the driver on, as the fuel pump's LSO 7 is set while the pump runs
(GTAS4.md section 4); a set HSO is the pin high. So "R46.4 set" is the 3-4 solenoid energised and
"HSO 1 set" the clutch solenoid energised: INFERENCE (the board's drivers are not traced; the
plant reads every LSO and HSO this way).

## 3. What the module asks of the box (FACT, code and runs)

- **The 3-4 shift.** On a road run at 25 % throttle (run road_auto_plugged, sampled every 0.5 s
  in the session) the module energises the 3-4 solenoid at about 42 mph (Ra9 83) and the box
  takes 4th, the engine falling from 2290 to 1660 rpm across the shift and the clutch.
- **The converter clutch.** Applied a second later, at about 43 mph in 4th; the plant's slip goes
  to 0. The speed and rpm thresholds are calibration: [0xD718] = 8000, [0xD71A] = 12000,
  [0xD71C] = 16800, [0xD71E] = 23600 (rpm x 4: 2000, 3000, 4200, 5900 rpm), read at 0x9828-0x9832,
  0x9A3C-0x9A4C, 0x9A80, 0x9AAA.
- **A gear check by engine speed over road speed.** 0x9856-0x98A5: above Ra9 [0xCECF] = 46, the
  module divides Ra6 by Ra9 and sorts the quotient: 128 and above, nothing (a low gear); 94 to 127
  with the 3-4 solenoid on sets **Rcb.2** (the 3rd-gear ratio with 4th commanded); 64 to 93 clears
  Rcb.2 and Rcb.1 (the 4th-gear ratio). Rcb.2 is read only in the routine (0x989F, 0x99E4), and the
  routine calls no code logger (its calls are 0x6203, 0x6124, 0x619A, 0x6267 and its own
  0x9AD6-0x9B15): the check changes the routine's own timing and stores nothing.
- **The vehicle file against these bands** (INFERENCE): with 3.64, a 304 mm tyre and 8000 pulses
  per mile the quotient is 16000 x (rpm / mph) / 8000 = 102 in 3rd and 77 in 4th, inside the
  module's 3rd and 4th bands. A product of axle and pulses per mile far from the file's would put
  4th outside 64-93; so the file's assumptions (section 8) are consistent with the calibration,
  though the check cannot separate the axle from the sensor's count.
- **Which way the 3-4 solenoid works** (INFERENCE): energised is 4th. The module energises it to
  go up, drops it to kick down (section 4), and takes the 3rd-gear ratio with it on as a failed
  shift. No A4LD source read says which way; `a4ld.toml` has `gate_on = true` with this reason.

## 4. The kickdown switch (port 0x0930 bit 3)

- **Code** (FACT): with Re5.2 set, 0x9A7D-0x9A84 clears the 3-4 solenoid while Ra6 is at or below
  [0xD71C] = 16800 (4200 rpm), and 0x97E4 and 0x9825-0x9838 take the clutch out. KOEO step 0x3B0B
  asks for the switch after a one-pulse prompt (GTAS4.md section 6).
- **Run kickdown_auto** (FACT): cruising at 60 mph in 4th with the clutch locked, the pedal to the
  floor: the port bit sets, Re5 = 0xCC (bit 2), R46.4 and Rcb.3 clear within 0.5 s and the box drops
  to 3rd (3250 rpm and rising); back at 12 % the switch opens, 4th and the clutch return within 4 s.
  No code. BABY the same (runs/gearbox/baby/kickdown_auto).
- **What it is** (INFERENCE): the kickdown switch. It does what a kickdown does (a 4-3 shift and
  the clutch released below 4200 rpm), the self-test asks for it, and codes 576 and 577 are the
  kick-down switch's in the EEC-IV three-digit list ([S-BOT]: "576 Kick down switch (KDS)",
  "577 Kick down switch (KDS) not activated during self test"). **CONFLICT:** the module posts 577
  for the switch closed at the step's start and 576 for it not worked at the prompt (GTAS4.md
  section 8), the list the other way about.
- **In the ledgers:** `[plant.inputs] switches` names it `kickdown`, a new generic driver control:
  on with the throttle wide open (the pedal on the floor). High is the state the self-test asks
  for (FACT, runs koeo_bench_kd and koeo_bench_sw_closed); that the pedal's end of travel works it
  is INFERENCE (a switch's place on this car is not read).

## 5. The codes the gearbox tests set

| Code | Test | Label |
|---|---|---|
| 629 | KOEO output-circuit check of HSO 1 (with [0xD700] = 2): OCC must move when the clutch is switched | FACT (GTAS4.md section 8; run koeo_auto_unplugged posts it) |
| 566 | the same of LSO 4, the 3-4 solenoid | FACT (as 629) |
| 522 | KOEO with neutral/drive reading drive (512 counts or more) | FACT (GTAS4.md section 8) |
| 576, 577 | KOEO's kickdown step (section 4) | FACT (code, runs) |
| 452 | continuous: 0x3088-0x30BC logs it (the inline call 0x30BC, entry 69) after a timer [R72+52] passes [0xD8B2] = 24 while in drive (Re7.7), at Ra6 >= [0xD8B4] = 12000 (3000 rpm), Ra4 >= [0xD8AE] = 25600 and, where the brake is read, the brake off, with R28.4 clear | FACT (code); that R28.4 is a VSS pulse seen and Ra4 a load is INFERENCE; the description "insufficient input from vehicle speed sensor" is the code family's |
| 528 | continuous: 0x26C3-0x26E4 reaches the logger (the inline call 0x26E4, entry 70) with Ra6 at or above [0xD78C] = 400 (100 rpm) and then below [0xD78E] = 1800 (450 rpm), the neutral/drive line reading drive (Re7.7), and only while [0xD790] is not 0; it is 0, so as calibrated it never runs (BABY: the same bytes at [0xD8B4]-[0xD8B8]). Corrected 2026-12-01: these reads are short-indexed on R7E = 0xD7F1 (`[R7e+9b]`, sign-extended), not 0xD88C-0xD890 (fragments/p8-selftest-window.notes.md) | FACT (code, bytes); the family's text is the clutch pedal position switch, a manual car's same line (INFERENCE that the test is that switch's) |

No continuous test of the solenoid circuits or of the gear ratio stores a code: the code table
0x22C2 has no 6xx entry (FACT, bytes: 112-243, 326-339, 452, 528, 536, 542, 543, 556) and the
gearbox routine calls no logger (section 3).

No road run in this note sets any of them: KAM 0x0724-0x072D stays zero in every run here, and
KOEO with everything connected sends only 576 (nobody works the kickdown switch), separator, 111
(run koeo_auto_plugged; test `the_boa_modules_set_no_gearbox_code_at_koeo`).

## 6. BABY

The same code at BABY's addresses (found by 1GAA's bytes; each pattern occurs once in BABY): the
gearbox routine 0x9957, the speed-ratio check 0x9A62, the kickdown's 3-4 test 0x9C89, the clutch
command 0x9C65, the HSO 1 loader 0x4BD4, the 452 test 0x315E, the 528 test 0x2799, the
neutral/drive read 0x673B, the kickdown copy 0x6833. Its calibration: gearbox [0xD828] = 2, the
ratio bands [0xCF62] = 64, [0xCF63] = 128, [0xCF64] = 94, from Ra9 [0xCF81] = 46, the rpm
thresholds [0xD840..0xD846] = 8000, 12000, 16800, **23200** (1GAA 23600). Every run of this note
taken on BABY (runs/gearbox/baby/) gives 1GAA's result; the ISC duty on the dyno differs (BABY's
own idle calibration, BABY.md section 2). FACT.

## 7. The experiment: the gearbox connector unplugged

The owner's question: how do these modules behave when they are not connected to their automatic,
as in a swap into a manual car? The plant condition `gearbox_unplugged`
(`emulator/src/trans_connector.rs`, docs/plans/automatics.md section 6) opens every signal the
ledger lists for the gearbox's connector. For the BOA that is **tcc and ss34** (the A4LD's
solenoid connector; `[plant.transmission] connector`): with it unplugged neither solenoid carries
a load, so the valve body sees both off and the KOEO output check sees no change on OCC. NDS and
VSS are left connected (the starter inhibitor and the road speed sensor, which a manual car wires
as well; section 9 lists the other choices).

Runs on both modules, each the same on 1GAA and BABY:

| Run | Car | Result |
|---|---|---|
| koeo_auto_plugged | automatic, connected | 576, separator, 111 (the baseline) |
| koeo_auto_unplugged | automatic, unplugged | **629, 566, 576**, separator, 111 |
| koeo_manual_unplugged | MT-75 manual, unplugged | **629, 566, 576**, separator, 111 |
| idle_auto_unplugged, idle_manual_unplugged | hot start, 70 s idle | starts first time, 720 rpm, closed loop with lambda 1.00, spark 18 deg, Dsdrpm 45, no stored code: the same as connected (GTAS4.md section 13) |
| drive_away_auto, drive_away_auto_unplugged | automatic: 20 s in OD on the brake, away at 15 %, coast, stop | the same in both: 720 rpm in drive, ISC 47 % against 35 % in P (the converter's load at a stand or a drive adder of the module's: not separated), Dsdrpm 45, no stored code |
| road_auto_plugged | automatic, connected, 25 % | 1-2-3 hydraulic, 4th at 42 mph, clutch at 43 mph; 3490 rpm at 91 mph; no code |
| road_auto_unplugged | automatic, unplugged, 25 % | the box stays in 3rd with the converter open (4810 rpm at 91 mph); the module still energises ss34 from 42 mph and commands the clutch, sees the 3rd-gear ratio with ss34 on (**Rcb.2 set**) and **stores no code**; closed loop throughout; spark 26.25 deg at 4800 rpm |
| road_manual_unplugged | MT-75 manual, unplugged, 25 % through the gears | the module commands ss34 and the clutch at speed as on the automatic, into nothing; no code; closed loop |
| dyno_manual_plugged, dyno_manual_unplugged | MT-75 manual on the dyno: 2550 rpm, rollers 50 mph, 4th, 25 % | spark word, bank-1 pulse, Lambse1, ISC duty, R46, Rcb, the PFE and OCC words **identical to the count** connected and unplugged; no code |

Findings (FACT for these images on this plant, both modules):

1. **KOEO** reports the two solenoid circuits, **629** (converter clutch) and **566** (3-4 shift),
   beside the kickdown switch's 576. They are hard KOEO codes: nothing is stored in continuous
   memory for them (the separator is followed by 111).
2. **Running** nothing changes for the engine: no continuous code (the table has none for the
   solenoids or the gear ratio, section 5), no limp mode, no change to spark, fuel or idle air at
   a given operating point (the dyno pair), the idle and the start the same. The module keeps
   commanding both solenoids by speed and rpm whatever is on the pins.
3. **On the automatic** with the plug off the car has no 4th and no lock-up: the A4LD's failsafe
   is 3rd on its hydraulics (INFERENCE, the transmission file's gate). The module notices the
   3rd-gear ratio with the 3-4 solenoid on (Rcb.2), but only in its own routine; it neither
   stores a code nor stops asking for 4th.
4. **In a manual car** the module behaves as it does on its automatic with the plug off. The one
   gearbox input that differs in a swap, neutral/drive, is not part of this condition: with the
   line wired to a clutch or neutral switch (the plant's manual-car model, in gear with the
   clutch engaged) the module sees drive whenever the car is in gear; left open, its level is not
   traced (section 9). Its clutch-switch test (528) is calibrated off (section 5).

The test `the_unplugged_connector_as_the_modules_answer_it` pins items 1 to 3 and the dyno pair
on both modules. The findings record what the modules do; they are not checks that a module
"passes".

## 8. The car

`ford-scorpio-24v-auto-1991.toml`: the A4LD (INFERENCE: the Mk I Scorpio's automatic [S-WIKI-SCO],
and the modules drive exactly its two solenoids); axle 3.64 (FACT for the 1995-98 2.9 Cosworth
automatic [S-WSM95-AXLE], INFERENCE for the 1991-94 car); 205/60R15 (search extract) against
205/50 R16 [S-US-SCO1]: CONFLICT, the radius 304 mm from the first; 1425 kg [S-US-SCO1]; CdA and
the speed sensor's 8000 pulses per mile PLACEHOLDER (the MT-75 sibling's). Section 3's ratio bands
support the axle and pulse count together. Sources are in the file's `[sources]`.

## 9. Open

- UNKNOWN: the A4LD's own shift points on this car (the transmission file's hydraulic curves are
  INFERENCE), its converter, and the speed sensor's pulses per mile.
- Traced 2026-12-01 (section 10): the open-wire level of the neutral/drive line reads as drive;
  the condition now opens NDS with the solenoids.
- UNKNOWN: which of the Scorpio's harness connectors carry NDS and VSS (the switch's own connector
  at the case is INFERENCE, section 10).
- INFERENCE to confirm: the 3-4 solenoid's polarity (energised is 4th) against an A4LD service
  source; the kickdown switch's place (pedal end of travel); the roles of R28.4 and Ra4 in the
  452 test.
- The 576/577 CONFLICT (section 4).

## 10. The neutral/drive line open (traced 2026-12-01)

- **The module's reading** (FACT, code; the same in BABY at 0x6741-0x674B): 1GAA compares the NDS
  word 0x0116 (A/D 10) with 0x8000 at 0x6649-0x6653 and sets Re7.7, drive, at or above it (512
  counts); 0x0116 has no other reader (`xrefs`). The test runs only with [0xD6FF] non-zero
  (`cmpb R0,[Rfe+d]` at 0x6643; the same byte selects A9L's transmission type at 0x665E-0x6665). KOEO posts 522 with
  drive seen (runs faults/koeo_nds_0, koeo_nds_1023 and the same on BABY under faults/baby/: none
  at 0 counts, 522 at 1023); running, no code is set (runs faults/run_nds_*).
- **The switch** (FACT, Ford's strategy book, `research/10-sources/pdfs/GUFB-strategy-book.txt`
  line 49525): a non-electronic automatic (the A4LD's 1-2-3 is hydraulic) has a two-state switch
  on the selector; drive is 5 V and neutral 0 V. So the switch closes the line to signal return in
  P and N, and in a drive position the line is left to the module's input network, which takes it
  to the reference.
- **Open wire** (INFERENCE, strong): an open line is the switch's open state, drive. Ford's
  1994-95 text for 522 is "not in park or neutral during KOEO, or P/N switch open"
  (`emulator/definitions/codes/ford-eec-iv-3digit.toml`, code 522), and the strategy book's
  two-digit 67 is "NDS circuit open - A/C on during self-test" (line 72940). The ledgers' signal
  `nds` has class `switch` (a generic class added for this, `emulator/src/ledger.rs`
  `InputClass::Switch`), `open` 1023 (INFERENCE; any count at or above 512 reads the same),
  `short_ground` 0 (neutral, no code), `short_vref` 1023, and `expect` 522 for the open and the
  short to the reference.
- **On the gearbox** (INFERENCE): the switch is the A4LD's, at the selector shaft on the case, on
  a connector of its own; unplugging the gearbox (as in a swap) leaves the module's NDS line open.
  So `[plant.transmission] connector` now lists `nds` with the two solenoids, and the condition
  opens it: KOEO unplugged posts 522 as well as 629, 566 and 576 on the automatic and in the
  manual car (`emulator/tests/boa_trans.rs`). In the manual car on the dyno in 4th the plant's
  in-gear level already reads drive, so spark, the drive flag and the loop are unchanged (run
  gearbox/manual_dyno_nds: Re7 0xA0, R98 0x13 both ways).

## Sources

- [S-BOT] Blue Oval Tech, EEC-IV diagnostic trouble codes, <https://www.blueovaltech.com/tech/eecivcodes.php> (read 2026-12-01).
- The car's sources are in `ford-scorpio-24v-auto-1991.toml` `[sources]`; the A4LD's in `a4ld.toml`.
