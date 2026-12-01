# r5: EXIT's variable intake (VIS): the state machine, its output, its readers and its breathing (research item R5)

Research item R5 of `emulator/docs/plans/bob-plant-models.md` (owner's answer 7: trace the VIS before the breathing
build). Image `research/09-calibrations/ABAR0/roms/EXIT.bin` (EXIT, strategy ABAR0, EEC-V, on the BOB engine of the
1995-98 Scorpio). Labels FACT / INFERENCE / UNKNOWN. Addresses `bank:addr`; RAM below 0x2000 unbanked. Base registers
at run time: Rf2 = 1:2288 (no writer), R94 = 0x1280 (`program`, run v3). The rpm word 0x010C counts rpm x 4; the
throttle word 0x00A4 is the throttle reading above its closed reading at 64 a count (ledger `function.f_22ec` axis).

Runs (`r5-probes/`, run from that folder with `../../../../../emulator/target/release/eec-bench --script vN.jsonl`;
deterministic, outputs not kept):
- **v1-static**: calibration bytes 1:2288-1:22B3, xrefs of 0x12C8, R59, Rda, R61, the calibration block.
- **v2-dyno-holds**: warm start (20 °C ambient, coolant 88 °C), 30 s idle, then dyno holds (a real test-cell
  condition) of 2 s at each rpm from 1500 to 6500 and back, at 100 % and at 30 % throttle; then holds of 1 s at each
  throttle from 10 to 100 % and back at 2200, 2800, 3000 and 5500 rpm. A log point at the state store 8:6DD6 records
  rpm, the throttle word, the new state, R59, Rda, R61 and the two temperature bytes on every pass.
- **v3-readers**: the program database, a code search for the state's operand, a byte search for its address,
  xrefs around it.
- **v4-cold-window**: cold soak (engine 20 °C, 20 °C ambient), start, 10 s idle, then a dyno hold at 2500 rpm wide
  open for 90 s while the coolant warms, then 4000 and 5500 rpm wide open and 2500 rpm at 10 %; a log point on each
  state change; read heat on throughout.

## Summary

1. The VIS task (8:6CD7-8:6DF9) has four inputs: rpm, throttle above closed, the coolant byte and the air byte. It
   has no load, speed, gear or timer input. With 1:22AC set (1 here), at high throttle and with both temperatures in
   their windows, it energises the solenoid in **two bands: 2000-3400 rpm and 5025-6100 rpm rising** (1950-3350 and
   4975-6050 falling). In every other condition it leaves the solenoid off, part throttle included. FACT (code, runs
   v2, v4).
2. Run d1-drive's 3000-3375 rpm window was the drive, not a single switch at 3200 rpm. At 30 % throttle the throttle
   curve passes only between 2803 and 3124 rpm. At 80 % the band runs from 2000 rpm, and it ends at 3400. FACT
   (arithmetic on the curve, runs v2).
3. **Energised (R61 bit 4 set, LSO A bit 4 on, state 2) means vacuum to the actuator and the secondary ducts closed.
   Off means the ducts open.** INFERENCE (strong), from three independent lines (section 2). What would settle it:
   watch the actuator rod or a vacuum gauge on its hose at 3000 rpm wide open (energised) and at 4000 rpm (off).
4. **Nothing reads the VIS state.** 0x12C8 has one access, its own write. R61 bit 4 is read only by the expander write
   1:6419. Rda bit 0 is read only by the HSO14 write 8:29BC. R59 bit 3 and Rda bits 1-7 are read only inside the
   task. No calibration word or byte holds 0x12C8. Read heat shows 0 reads of 0x12C8 over a 110 s run with the state
   changing. EXIT has **no runner-dependent air, load, VE, spark or fuel term.** FACT (section 3).
5. **EXIT carries no per-state breathing.** Its one wide-open air row (1:2374 row 9) is the engine as EXIT schedules
   the VIS, with the dip at 3500 rpm. The plant has no module-sourced split. FACT (section 4).
6. One published open-against-closed figure exists. It is a rolling-road chart of a BOB on a BOA EEC-IV, three runs.
   The "closed" pair wins below about 3800 rpm and above about 5400 rpm, the bands EXIT energises. INFERENCE (it is
   one owner's chart, and the run labels are his; section 5).

## 1. The state machine (8:6CD7-8:6DF9)

The task is entered from the background task table (`function`: origin `table`, no direct caller; run v3). It runs
once each background pass. FACT (runs v2): passes 41.7 ms apart at idle (31.440, 31.481, 31.523 s), 44 ms at
2000-2500 rpm (45 passes in 2 s), 50 ms at 3000 rpm and 65 ms at 4000-4900 rpm. It has no timer and no delay of its
own, so the output follows a change within one pass.

### 1.1 Enable

- FACT (code): `cmpb R0,[Rf2+24]` (1:22AC) at 8:6CD7. The task returns at once when the byte is 0. The same byte gates
  the HSO14 write 8:29A5-8:29C2 (the task's second output, Rda bit 0). 1:22AC = 01 (run v1).

### 1.2 Throttle (R59 bit 3, 8:6CDF-8:6CFB)

- FACT (code): curve 1:22D0 on the rpm word (inline `48 20 0C 01` after 8:2821: offset 0x48 from Rf2, input 0x010C).
  R59 bit 3 is set when 0x00A4 is above the curve. It is cleared when 0x00A4 is at or below the curve less 1:22AA
  (1920, 30 counts). Between the two it holds.
- FACT (ROM, ledger reference): pairs (rpm x 4, Y/64 counts above closed): 2500 rpm and below 320; 3000 rpm 150; 3500
  rpm and above 420. The curve is linear between. In the plant's throttle travel (100 % = 724 counts above closed,
  46336/64, run v2) the threshold is 44 % at 2500 rpm and below, 21 % at 3000 rpm and 58 % at 3500 rpm and above. The
  hysteresis is 4.1 % (30 counts). In volts, at 4.89 mV a count on a 5 V reference (INFERENCE: the converter's
  reference is not measured): 1.56 V, 0.73 V and 2.05 V above the closed reading, with 0.15 V of hysteresis.
- FACT (runs v2, throttle steps, rising / falling):

| rpm | Curve (counts) | Set rising at | Cleared falling at | Expected set / clear |
|---|---|---|---|---|
| 2200 | 320 | 45 % (326) | 40 % (290) | > 320 / <= 290 |
| 2800 | 218 | 35 % (253) | 25 % (181) | > 218 / <= 188 |
| 3000 | 150 | 25 % (181) | 15 % (109) | > 150 / <= 120 |
| 5500 | 420 | 60 % (434) | 50 % (362) | > 420 / <= 390 |

### 1.3 Temperatures (Rda bits 7 and 6, 8:6CFE-8:6D3B)

- FACT (code): signed bytes. Rda bit 7 is set with the air byte 0x006B above 1:228F and below 1:2290. It is cleared
  below 1:228E or above 1:228D, and holds between. Rda bit 6 does the same on the coolant byte 0x006A, with 1:2293 /
  1:2294 to set and 1:2292 / 1:2291 to clear.
- FACT (bytes): 1:228D = 100, 1:228E = 0, 1:228F = 5, 1:2290 = 95, 1:2291 = 125, 1:2292 = 45, 1:2293 = 50,
  1:2294 = 125. The bytes count 2 °F. FACT for the coolant (run v2: byte 96 with the plant's coolant at 88-89 °C,
  192 °F = 88.9 °C). The air byte is read by the same curve (ledger).
  - **Air:** on inside 10-190 °F (-12.2 to 87.8 °C); off below 0 °F (-17.8 °C) or above 200 °F (93.3 °C).
  - **Coolant:** on inside 100-250 °F (37.8 to 121.1 °C); off below 90 °F (32.2 °C) or above 250 °F (121.1 °C).
- FACT (run v4): from a 20 °C cold soak, wide open at 2500 rpm, the state went 0 to 2 when the coolant byte reached 51
  (102 °F, 38.9 °C, t = 45.37 s). The air byte was 35. **A cold engine keeps the ducts in their rest state until the
  coolant passes 37.8 °C.**

### 1.4 RPM bands (Rda bits 5-1, 8:6D3E-8:6D9F)

- FACT (code): each bit is set with the rpm word below its lower threshold and cleared above its upper one. They give
  a 50 rpm hysteresis pair (1:2296-1:22A8):

| Rda bit | Set below | Cleared above | Band byte while it is the lowest set bit |
|---|---|---|---|
| 5 | 1950 rpm (1:2298) | 2000 rpm (1:2296) | 1:22AE = 0 |
| 4 | 3350 rpm (1:229C) | 3400 rpm (1:229A) | 1:22AF = 2 |
| 3 | 4975 rpm (1:22A0) | 5025 rpm (1:229E) | 1:22B0 = 0 |
| 2 | 6050 rpm (1:22A4) | 6100 rpm (1:22A2) | 1:22B1 = 2 |
| 1 | 7000 rpm (1:22A8) | 7000 rpm (1:22A6) | 1:22B2 = 0 |
| none | | | 1:22B3 = 0 |

### 1.5 The state and its outputs (8:6DA2-8:6DF6)

- FACT (code): the state 0x12C8 is 1:22AD (0) unless R59 bit 3, Rda bit 6 and Rda bit 7 are all set. When they are,
  it is the byte of the lowest set band bit (table above). State 2 or 3 sets R61 bit 4, else clears it. State 1 or 3
  sets Rda bit 0, else clears it. R61 goes to the expander's LSO A each tick (1:6419). Rda bit 0 selects HSO command
  0x2E over 0x0E for channel 14 (8:29B9-8:29C2 through 8:279E, which writes HSO time 0x0E and HSO command 0x0D).
  - Note: the ledger's 1:22AC name "conversion of A/D 14" read this as an A/D start. 8:279E writes the HSO registers,
    so it is HSO14's level.
- FACT: no band byte is 1 or 3, so HSO14 stays at 0x0E (off) in this calibration. Its load is UNKNOWN (ledger
  `signal.hso14`).
- **Effective schedule (FACT):** solenoid on at 2000-3400 rpm rising (3350-1950 falling) with the throttle over the
  curve, and at 5025-6100 rpm rising (6050-4975 falling) with the throttle over 420 counts (58 %). Both temperatures
  must be in their windows. Off everywhere else.
- FACT (runs v2, rpm steps, 2 s holds, wide open): on from 2025 rpm rising and off at 1950 falling. Off at 3400
  rising (the rpm word passes 3400 in the hold's jitter) and on again at 3348 falling. On from 5025 rising, on at 5000
  falling and off at 4980. Off from 6100 rising and on again at 6058 falling. At 30 % throttle: on only at 3000 rpm
  (both directions), off at 2500, 3200 and in 5025-6100 (30 % < 58 %).

### 1.6 Why run d1-drive showed 3000-3375 rpm

- FACT (arithmetic on 1:22D0): at 30 % throttle (217 counts) the curve is passed rising from 2803 rpm. It is passed
  until 3124 rpm, and cleared at 3180 rpm with the hysteresis. At 80 % (579 counts) the curve is always passed, so
  the state is 2 from 2000 to 3400 rpm.
- d1-drive sampled every 4 s at 30 % and then 80 %. Its first sample in a band was at 3000 rpm, and its 3375 rpm sample
  is inside the falling band top (3400). Its 3495 rpm sample was past 3400. **There is an upper limit (3400 rpm), and
  a second band at 5025-6100 rpm.** The module is not "on above 3200 rpm".

## 2. Which output level opens the secondary ducts

INFERENCE (strong): **energised = vacuum to the actuator = secondary ducts closed. Off = ducts open, the actuator's
rest.** Three independent lines:

1. **Ford's description (FACT, quoted).** S-FS-EECV (https://fordscorpio.co.uk/eecv.htm, updated 10/01/2006):
   - "The VIS vacuum regulator is an electromagnetic switch located in the vacuum line between the inlet manifold and
     the VIS actuator, and is controlled by the PCM."
   - "With the ignition switched on and the revs are less than 3200rpm, the VIS vacuum regulator receives a signal
     from the PCM and opens, exposing the regulator to vacuum and closing the butterfly valves in the secondary inlet
     duct."
   - "At engine speeds above 3,200rpm, the PCM sends a signal to the VIS vacuum regulator and it closes, which opens
     the butterfly valves in the secondary ducts."

   Vacuum closes the butterflies. The regulator passes vacuum when signalled below 3200 rpm. S-FS-VIS (vis.htm,
   08/03/2005) says the same in shorter form.
2. **The code's own schedule (FACT, section 1).** The only switch near 3200 rpm at wide open goes from energised to
   off rising (3400 rpm). With energised = ducts closed, that is "closed below, opened above", as the sources say.
   The other reading (energised = open) would open the ducts at 2000 rpm and close them at 3400 rpm, the opposite of
   both pages.
3. **A rolling-road comparison (INFERENCE, section 5).** The owner's "VIS locked closed" pair has more torque than the
   "open" run below about 3800 rpm and above about 5400 rpm. Those are the two bands EXIT energises (2000-3400 and
   5025-6100 rpm).

- FACT (S-FS-24VLOOMS, https://fordscorpio.co.uk/24vlooms.htm, 11/07/2005): "The intake air control valve (Y67)
  receives voltage from the fuel pump relay (K4) and is controlled by pin 44 of the PCM". The sensor table lists
  "WH Intake Air Control Valve (VIS)" on PCM pin 44 (C768). The PCM switches the valve's ground, so the output on
  energises it. This agrees with the expander's low-side outputs (the shift solenoids' monitors read low with the
  output on, ledger `signal.ss1_monitor`).
- The sources' "below 3200 rpm" takes no account of throttle. EXIT energises only above its throttle curve and only
  from 2000 rpm. At part throttle, at idle and below 2000 rpm the ducts are at rest (open) by this reading. The pages
  do not describe that.
- What would settle it: on a running car, watch the actuator rod or put a vacuum gauge on its hose, at 3000 rpm wide
  open (EXIT energised) and at 4000 rpm (off). A meter on pin 44 confirms the low side is driven only in the first.

### 2.1 The solenoid, the actuator and the vacuum supply (coordinator's items 6-10)

| Item | Answer | Label and source |
|---|---|---|
| 6. Solenoid sense | Normally closed: it passes vacuum only when energised. EXIT energises it (R61 bit 4 set, LSO A bit 4 on, PCM pin 44 pulled low) in state 2 | INFERENCE (strong): S-FS-EECV's "receives a signal ... and opens, exposing the regulator to vacuum", and S-FS-24VLOOMS (fed from the pump relay, switched by pin 44). The page also writes "sends a signal" for the off state, so its wording alone does not prove the sense; section 2's three lines do |
| 7. Actuator sense | Vacuum closes the secondary butterflies; a spring opens them, so with no vacuum the ducts are open | FACT for vacuum closing (S-FS-EECV quote). INFERENCE for the spring: a single-acting vacuum actuator; no source names it |
| 8. Vacuum supply | Manifold vacuum from the upper inlet stubs, one pipe shared with the EGR regulator, through a vacuum canister beside the VIS solenoid. Check valve UNKNOWN | FACT: S-FS-VACPIPES (https://fordscorpio.co.uk/vacuumpipesg.htm, Rob, 05/12/2007): "2 vacuum stubs ... provide vacuum to the EGR, VIS and CANP solenoids. The VIS and EGR run off one pipe". FACT: Ford's under-bonnet drawing on https://fordscorpio.co.uk/ubconns.htm (images/ubconns.gif) labels a "Vacuum Canister" beside the "Vacuum Control Solenoid (VIS)". INFERENCE (strong) that it is a reservoir held by a check valve: EXIT energises only above its throttle curve (150-420 counts above closed), where manifold vacuum is small, so the actuator can only stroke closed at wide open on stored vacuum. No check valve is drawn or described |
| 9. Vacuum thresholds and travel | Start of travel, full stroke, travel time: none found | UNKNOWN: PLACEHOLDER in the engine file (the existing `runner_travel` 0.5 s is already a PLACEHOLDER) |
| 10. Parts | PCM pin 44 (WH), valve Y67, connector C768; the actuator is between the fronts of the two plenums, removed by Ford operation 23 400 0. No part numbers found. No position switch named | FACT: S-FS-24VLOOMS; S-FS-VACPIPES ("the VIS control valve on the front of the plenum", "Wriggle out the VIS unit between the front of the two plenums"); the 1995 workshop manual's EGR valve sheet (https://www.fordscorpio.co.uk/manual/engineman/cosworth/24vEGRvalve.pdf: "Remove the VIS actuator (refer to Operation Number 23 400 0)"), read by a delegated search, not re-read here. UNKNOWN: part numbers, hose routing beyond the shared EGR pipe |

- **The conversion bypass (the owner's note).** With the solenoid bypassed open, the actuator always sees the manifold
  and canister. By this reading the ducts are then closed whenever there is vacuum: at idle, at part throttle and,
  while the canister holds, at wide open. That is the low-rpm state at every speed. With a check valve, wide open
  draws the canister down only by the actuator's leakage. With no check valve, the canister follows the manifold and
  the ducts fall open at wide open. Both are UNKNOWN. The conflict between S-FS-VIS (each runner divided into two
  ducts) and S-FS-VACPIPES (one unit between the two plenums) is also unresolved. It does not change the sense.

## 3. Every reader of the VIS state

- FACT (xrefs, run v1): 0x12C8 has one reference, the write `stb R34,[R94+48]` at 8:6DD6. A code search for
  `R94+48` finds only that instruction. A byte search for `c8 12` (the address as a word constant) finds nothing in
  the image (run v3). No table or pointer list carries the address.
- FACT (xrefs and disassembly of every R61 access, run v1): the bits touched are 0 (8:2D48, 8:2D4B, 8:386B, 1:95DD), 1
  (8:78A4-8:78BB, 8:8E76, 8:8EB9), 2 (1:A088, 1:A08D), 3 (the secondary-air code 8:A33F-8:A89B, 1:7CE0, 8:921C) and
  5-7 (1:62CB, 8:BFBB). Bit 4 is written only at 8:6DDF / 8:6DE9 and read only by the whole-byte copy to the expander
  at 1:6419 (`ldw R48,R60`). The word accesses at 8:D50C-8:D5D8 are 0x0160 under the odd-register rule. No LSI bit
  monitors the VIS output, and no code is reported for it (no P-code record near the task; the self-test override
  helper 8:DC89 is not called).
- FACT (xrefs): Rda is read outside the task only at 8:29BC (bit 0, HSO14). R59 bit 3 is read only at 8:6DA6. The other
  R59 readers test bits 0, 1, 2, 4, 5, 6 and 7 (8:62DF copies R59 to R24, which is tested for bit 7 at 8:63BA).
- FACT (run v4, read heat): 0 reads of 0x12C8 in 110 s with the state changing four times. R61 had 130315 reads, Rda
  26565, R59 104398 (the readers above).
- **Bound on pointer reads:** the program database has 823 unresolved pointer accesses (run v3). One could reach
  0x12C8 only by an index computed to 0x1280 + 0x48, since no constant holds the address. The run saw none. A tester's
  read-memory-by-address request is a scan tool, not engine control. UNKNOWN beyond that, and bounded.
- Against RUTH (`ataff-definition/r15-imrc-air.md`): RUTH selects its throttle-air table (1:41CA / 1:249A) by the
  runner position and weights spark adders and a surface-fuel word by the runner state. **EXIT has none of these.**
  Its throttle-air table 1:2374, the load, the spark tables and the transient fuel read no VIS bit. FACT (no reader
  above).

## 4. Per-state breathing in the calibration

- FACT (bytes, run v1 and the ledger's `table.t_2374`): EXIT's one throttle-air table has no runner selector. Its
  wide-open row (row 9, TP 800 counts above closed) at 1000, 1500, 2000, 2500, 3000, 3500, 4000, 4500, 5000 and 6000
  rpm is 0.742, 0.742, 0.742, 0.781, 0.859, 0.820, 0.906, 0.953, 0.891 and 0.844 (1/128).
- INFERENCE: the dip at 3500 rpm (0.820 between 0.859 and 0.906) falls just past EXIT's 3400 rpm switch to open. It
  matches the brochure's dip "caused by changes in the inlet manifold" (S-FS-BROCH94). The row is the engine
  breathing through the VIS as EXIT schedules it: closed 2000-3400 and 5025-6100 rpm, open elsewhere. It is not a
  per-state curve.
- **Answer: EXIT carries no air per runner state.** The plant has no module-sourced split. The 1:2374 row 9 the owner
  chose as the breathing source (answer 1) already contains the scheduled switching.

## 5. Published sources

| Source | What it gives | Label |
|---|---|---|
| S-FS-EECV, https://fordscorpio.co.uk/eecv.htm (10/01/2006) | The regulator's and the butterflies' sense, 3200 rpm (section 2) | FACT (quoted); a secondary source restating Ford |
| S-FS-VIS, https://fordscorpio.co.uk/vis.htm (08/03/2005) | Primary resonance chamber below 3200 rpm, secondary duct opened above; "Significant gains in maximum power are made together with enhanced low-end torque." No open or closed figures | FACT (quoted) |
| S-FS-BROCH94, https://www.fordscorpio.co.uk/flatspot.htm | Ford's torque curve with the change-over dip; "Beyond 3200 rpm ... drop in torque ... as the VIS valve opens ... lasts for only about 500 rpm ... soars from 253 Nm to 281 Nm in only 700rpm" (quoted by the delegated search; the curve itself is already in the engine file) | FACT; scheduled states only, no split |
| S-PF-VIS, https://passionford.com/forum/general-car-related-discussion/416832-scorpio-cosworth-lumps.html | robrs2, 18 Oct 2016: "2 runs done with the vis locked closed 1 run with the vis open", chart https://cimg0.ibsrv.net/gimg/passionford.com-vbulletin/800x525/dscf0328_da894b0afe9c78999e4b0c525da64fabd5a02dfd.jpg. The car is a BOB on the BOA loom and EEC-IV ("Runs on the boa loom ecu", 16 Jan 2012) in a Sierra, on rollers (wheel figures). The module does not drive the VIS, so both states run the same calibration | FACT (quotes, thread re-read here); the readings below are INFERENCE |
| SAE / IMechE / magazine tests of the BOB intake | None found | UNKNOWN |

Readings of the S-PF-VIS chart, by eye from the photographed screen, to about 2 lbf ft and 50 rpm (INFERENCE). Which
trace is which comes from "2 runs ... 1 run": the matched pair is "closed", the single trace "open". Torque, lbf ft:

| rpm | 2500 | 3000 | 3250 | 4000 | 4250 | 4500 | 4700 | 5000 | 5500 | 6000 | 6250 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Closed (pair) | 177 | 190 | 192 | 170 | 163 | 166 | 168 | 173 | 179 | 184 | 183 |
| Open (single) | 175 | 174 | 175 | 185 | 192 | 197 | 201 | 195 | 180 | 177 | 174 |
| Open / closed | 0.99 | 0.92 | 0.91 | 1.09 | 1.18 | 1.19 | 1.20 | 1.13 | 1.01 | 0.96 | 0.95 |

- The curves cross at about 3800 and 5400 rpm. EXIT switches at 3350/3400 and 4975/5025 rpm. Peak power: closed about
  219 bhp, open about 208 bhp, at 6300 rpm.
- Limits: one owner's car on rollers, a modified installation (BOA module and meter, Sierra intake path), three runs,
  readings from a photograph. robrs2's 2012 post gives "220bhp 200ft/lbs" for the locked-closed car. The 200 lbf ft
  matches the "open" trace's peak, not the pair's, so either the dates differ in build or the labels are swapped.
  UNKNOWN which.
- **Not read:** https://www.fordscorpio.co.uk/manual/engineman/ (directory, 403); guessed 24V VIS actuator sheets
  under manual/engineman/cosworth/ (404); https://www.motor-talk.de/forum/v6-2-9-aus-cosworth-t1768091.html (403);
  https://workshop-manuals.com/ford/Scorpio_1995_10.1994-06.1998/fullindex/ (index not returned); SAE Mobilus
  (paywalled, none specific to the BOB). Ford's "FDS2000 Vehicle System Test Manual (CG1591)", which the 24V engine
  description (manual/engineman/cosworth/24vDescript.pdf) names for the full VIS description, was not found.

## 6. Recommendation for the plant (piece 1, the breathing build)

- **Runner row:** output-only, signal `vis` on `lso_x:A.4`. **Active (the bit set, the solenoid energised) = vacuum
  to the actuator = secondary ducts closed** (INFERENCE, strong, section 2). Rest (off) = ducts open. "Moved" is the
  closed position. No position feedback: the stock car has no switch (engine file), and EXIT has no monitor.
- **The vacuum chain** for the faults panel's bypass: solenoid normally closed (INFERENCE); actuator closed by
  vacuum, opened by a spring (FACT / INFERENCE); a canister on the supply (FACT); check valve, actuator vacuum
  thresholds and travel time UNKNOWN, so PLACEHOLDERs in the engine file. This task did not change the engine file.
- **Per-state breathing source:**
  - EXIT gives none; its row 9 is the scheduled mix.
  - The only published split is S-PF-VIS, an INFERENCE of limited weight. A way to use it if the owner accepts it:
    take row 9 as the scheduled state at each rpm, and derive the other state with the chart's open / closed torque
    ratio at that rpm. This holds at equal spark and mixture, which the BOA module gives both runs to first order.
  - Otherwise the split stays **UNKNOWN**: one VE curve, the runner row output-only.
  - Either way the curve the plant breathes when the module follows its schedule is row 9's.

## Blockers and open items

- The output sense rests on secondary sources and one owner's chart. A vacuum gauge or a look at the actuator on a
  running 1995-98 Scorpio 24V would make it FACT.
- Actuator thresholds, travel time, check valve and part numbers: UNKNOWN.
- HSO14 (states 1 and 3, unused here): its load is UNKNOWN (ledger `signal.hso14`, unchanged).
