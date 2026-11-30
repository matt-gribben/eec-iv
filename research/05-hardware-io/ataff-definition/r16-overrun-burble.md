# RUTH (ATAFF) R16: the overrun, traced, and a "burble" remap

Research with runs, 2026-11-30, at b2b7dcdc. Labels: **FACT** = code bytes at an address, or a
run; **INFERENCE** = reasoned, with what would confirm it; **UNKNOWN** = not traced, bounded where
possible. Addresses are `bank:addr` in `research/09-calibrations/ATAFF/roms/RUTH.bin`. RAM base
registers as in `r2-io-monitors.md` (Rd4 = 0x0380, Rd6 = 0x0680, Rde = 0x1080, Re4 = 0x1380,
Rec = 0x1780; short offsets of 0x80 and above are negative). Calibration bases Rf4 = 1:25C8,
Rf6 = 1:36DE, Rfc = 1:4F56, Rfe = 1:63F4.

Tools: `eec-dis` through `tools/ruth_sd.py`; runs with `probes/probe_ruth.rs` (copied to
`emulator/tests/` for the run and removed after; it needs `task_done: false` added to its
`RunLimit` on current main) and the test `emulator/tests/ruth_overrun_burble.rs`.

The goal: a tuner's remap that makes RUTH "burble and pop" on the overrun as pops-and-bangs maps
do (delay the decel fuel cut for a window after the throttle closes, keep fuelling, fire very
late so the charge is still burning when the exhaust valve opens), applied as calibration bytes
plus the checksum and shown working on the engine plant. Simulation rule 1: the calibration edit
is the subject, so it is the only change to the module. Probe runs marked **experiment** poked
calibration before settling the remap (AGENTS.md simulation rule 5); none is a test's method.

## Summary

1. **Stock RUTH requests the cut at once on a hard lift-off but takes about 2 s to stop the
   fuel.** The cut flag Rc3 bit 7 is set 0.2 s after the throttle closes at 4350 rpm in third.
   It does not stop the injectors directly. It starts a decel torque request (0x0762, limit
   source 6) that ramps down at 1:642E = 400 (800 counts a second). The torque controller meets
   it first with spark (47 down to -0.5 degrees in 1.1 s) and then by taking cylinders out
   (6, 3, 2, 1, 0). The injectors stop 2.1 s after the lift (FACT, code and run).
2. **There are two routes to the cut request (Rc3 bit 1).** The quick route fires at once on a
   release that is not "gentle" while the speed at the release is inside a per-gear band. The
   timed route needs a low load and the closed-throttle timer above 1:34B5 = 3 s (FACT, code
   9:7546-9:75D9; runs).
3. **RUTH has no overrun spark retard of its own beyond that ramp.** In the decel mode (0x0286 =
   FF) its spark is the base table's lowest-load row (about 37-47 degrees at 4000-4600 rpm) x
   1:319E = 127/128 (FACT).
4. **The remap is four calibration edits and the checksum word** (section 5). It blocks the
   quick route (fn 1:794C), sets the timed route to 2 s (1:34B5) and puts 9 degrees ATDC in the
   base spark tables' lowest-load row from 2000 rpm (1:426E, 1:42D1). The checksum is restored at
   1:9FFE.
5. **The run with the remap.** All six injectors fire through a 2.2 s window at -9.0 degrees
   commanded and -9.06 fired. The stock ramp then cuts the fuel (dry at 3.8 s). The cut holds to
   1050 rpm as before, and the scan tool finds no MIL and no pending code (FACT, run).
6. **The ignition stage limits the retard.** Its valid SAW window ends at 1792 us = 10 degrees
   ATDC. RUTH's own floor (1:3EF1 = -40 counts) gives 1796 us, which the plant's stage rejects,
   falling back to LOS at 10 degrees BTDC (FACT on the plant, experiment run E1). The remap
   therefore stops at -9 degrees. A real stage's behaviour between 1792 and 2048 us is UNKNOWN.
7. **Afterfire is not modelled.** Section 7 proposes the plant and sound model. Nothing is built.

## 1. The decel fuel cut, traced

Task 39 (9:7206) runs the decel logic each pass. With 1:34BB = 01 it calls 9:747E, 9:7546 and
9:75DD; then 9:7F55, then 9:73EC (FACT, 9:720B-9:7221). 1:34BC = 00 clears Rc3 bit 3, so the
per-gear functions of "set 2" are read and R46 = 1:34A8 is the threshold block (FACT, 9:7228-9:72CD;
`r2-io-monitors.md` section 5.4).

### 1.1 The inputs task 39 keeps (9:72CE-9:737F, 9:747E-9:7545, 9:7F55; FACT)

| RAM | What | Site | Calibration |
|---|---|---|---|
| 0x06D8 bit 6 | road speed 0x1019 at or above, cleared below | 9:72D2-9:72E7 | 1:34B6 = 0x16, 1:34B9 = 0x13 (11 and 9.5 mph; 0x1019 is mph x 2 by run, `r5-engine-vehicle.md` section 5) |
| 0x06D8 bit 5 | load 0x1314 at or below, cleared above | 9:72EA-9:72FE | 1:34A8 = 0x0AE1 (0.085), 1:34AE = 0x228F (0.27) |
| 0x06D8 bit 3 | ratio 0x100F at or below, cleared above | 9:7301-9:7316 | 1:34B7 = 0x4A, 1:34BA = 0x4A |
| 0x06D8 bit 2 | RPM above the idle target by more than 1:348C, cleared below 1:348E | 9:7319-9:7339 | |
| 0x06D8 bit 0 | byte 0x67 bit 0 and RPM at or above 1:36DC = 0x11F8 (1150 rpm) | 9:7F5D-9:7F6A | UNKNOWN what R67 bit 0 means; it read clear in every run here |
| 0x06C4, 0x06C6, 0x06D2, 0x06D3 | fn 1:78E8, 1:7910, 1:7938, 1:794C of the ratio 0x100F (set 2) | 9:727D-9:72B9 | per gear |
| 0x06C8, 0x03C8 | the TP above closed at the release and its rate (TP x 1024 / time, 0xFFFF on overflow) | 9:747E-9:7510 | 1:3488 = 0x0140 band |
| 0x06D1 | road speed kept when the throttle first closes in gear (0x03AB bit 5) | 9:751B-9:7541 | |
| 0x1784 | closed-throttle timer, 1/8 s (timer list, `r2-io-monitors.md`) | | runs: 8 counts a second |

### 1.2 The block and wait flags, 0x03AC (9:7546-9:75B9, FACT)

The routine starts from 0x03AC with bit 7 set and bit 3 clear, and keeps bit 6 as it was.

- **Bit 6 set (block):**
  - the throttle is open (Rca bit 7 clear), or
  - the speed 0x1019 is at or below 1:34C0 = 0, or
  - R77 is at or below 1:348A = 0x1068 (1050 rpm).

  Otherwise (9:759A-9:75B1):
  - with 0x06D1 at or above 0x06D3, bit 6 is cleared;
  - with 0x06D1 + 1:34C1 (0x0E, 7 mph) below 0x06D3, bit 6 is set;
  - in between, it keeps its old value.
- **Bit 3 set (the timed route):** 0x06D8 bit 5 (low load) and the timer 0x1784 above
  1:34B5 = 0x18 (24 counts, 3 s).
- **Bit 7 kept (a gentle release, wait):** all three of:
  - 0x06C4 is above 0x06C8 (a small TP at the release);
  - 0x06C6 is above 0x03C8 (a slow release);
  - 0x1784 is below 0x06D2.

  Otherwise bit 7 is cleared.

### 1.3 The request and the cut (FACT)

- **Rc3 bit 1, the cut request** (9:75BD-9:75D9). With R73 bit 4 (in gear, driving) or
  1:63C0 non-zero, it is set when 0x03AC bit 3 is set, or when neither bit 7 nor bit 6 is set.
  - **Quick route:** a hard release inside the speed band, so bits 7 and 6 are clear and the
    request comes on the same pass.
  - **Timed route:** bit 3, at least 3 s after the throttle closed, and only at low load.
- **Rc3 bit 7, the cut** (9:73EC-9:7424). The function starts from Rc3 with bit 7 clear. It sets
  the bit when:
  - ECT Rc5 is at or above 1:34B8 = 0x2D (90 degF), and
  - 0x13CA bit 7 is clear, and
  - either 0x06D8 bit 0 is set, or all of these hold:
    - 0x06D8 bit 4 is clear;
    - Rc3 bit 1 or bit 4 is set;
    - the throttle is closed;
    - 0x06D8 bit 6 (road speed) is set.

  Setting it clears the PIP count 0x0789 (9:741F).
  - Rc3 bit 4 is the neutral and automatic route (9:73B8, 9:75DD). It needs R73 bit 4 clear and
    gearbox type 1:36F4 at or below 3. Not traced further: RUTH's file is a manual.
- **The cut ends** in either of two ways:
  - the throttle opens (bit 6, so Rc3 bit 1 clears, then bit 7 on the next pass);
  - RPM falls to 1050 or the speed below 9.5 mph.

  The coast-down with the remap ended between 1055 and 1015 rpm, as stock did
  (`r5-engine-vehicle.md` section 5).

### 1.4 How the cut stops the injectors (resolves `r3-closed-loop.md` section 6's UNKNOWN in part)

- **FACT (code):**
  - 9:2321-9:23C6 writes the decel torque request 0x0762, which is limit source 6
    (`r2-spark.md` section 7.2).
  - With Rc3 bit 7 set and 1:6431 = 01 (not 00), the code goes to 9:2398. The ramp then runs
    when all of these hold:
    - the throttle is closed;
    - R56 bit 6, Rc3 bit 6 and R69 bit 4 are set;
    - Rc3 bit 7 is set or Rc3 bit 1 is clear.
  - The ramp routine is 9:23F9, chosen by 1:6430 = 01. While Rc3 bit 1 is set it steps 0x0762
    down by 1:642E x loop time 0x0266 / 512 a pass. That is 400 x 1024 / 512 = 800 counts a
    second. It is held between -0x079E and 0x0774.
  - With 1:6431 = 00 the request would be -0x079E at once (9:2335-9:235E): a cut with no ramp.
- **The torque controller** (`r2-spark.md` section 1.4) meets the request in two stages:
  - first with spark, down to the ratio 0x079C = fn 1:6CA0 of source 6 = 64 (0.5);
  - then with the injector count 0x0782 and the cut mask 0x0780, which the injector gate at
    0:3AC0 applies.
- **Run (stock, 4400 rpm in third, run P2):**

  | t after lift (s) | Rc3 | 0x0762 | 0x079A | 0x0793 | 0x0782 | 0x0780 | fired spark (deg) |
  |---|---|---|---|---|---|---|---|
  | 0.1 | 0x00 | 0x7F80 | 0 | 128 | 6 | 0x00 | 39 |
  | 0.2 | 0x82 | 0x7F80 | 0 | 128 | 6 | 0x00 | 47 |
  | 0.8 | 0xC2 | -192 | 6 | 128 | 6 | 0x00 | 37 |
  | 1.5 | 0xC2 | -721 | 6 | 65 | 6 | 0x00 | -1.9 |
  | 1.6 | 0xC2 | -809 | 6 | 48 | 3 | 0x0E | 10 |
  | 2.1 | 0xC2 | -1216 | 6 | 0 | 0 | 0x3F | 37 (no fuel) |

  The ramp starts when Rc3 bit 6 sets, 0.6 s after bit 7. Bit 6 is set at 9:231B from
  fn 1:391A of RPM above the idle target plus 1:6432, against the dashpot air [Rd2+EE] =
  0x026E (FACT, code). **So "no injector pulses while the cut flag is set" in `r5` section 5
  holds only after the ramp, about 2 s in.**
- **INFERENCE: the ramp is a driveline-shunt damper.** It is the same machinery as the tip-in
  ramp (`r2-spark.md` section 7.4), run the other way. Confirmation: the torque output to the
  wheels in a run against the ramp at 1:6431 = 00 (not done).

### 1.5 What the injectors do on the overrun (FACT, run)

Before the ramp takes cylinders out, every injector fires each cycle at 2.0-2.9 ms. The pulses
counted on the pins are 21-22 every 0.1 s at 4300 rpm, which is the full sequential rate of six
cylinders. The loop stays closed (R60 bit 4 clear). The plant's lambda swings from 0.53 at the
lift (the closing throttle) back to 0.93-1.0. The ledger's open-loop closed-throttle multiplier
fn 1:352C (flat 128) is not in use while the loop is closed.

## 2. Spark on the overrun (FACT)

- **The decel mode.** 0x0286 = FF with the throttle closed outside the idle window (8:6AB4-
  8:6B76, `r2-spark.md` section 3.2). It read FF from 0.2 s after the lift in every run.
- **The base and borderline sums.** In mode FF each is multiplied by fn 1:319E / 128, a signed
  multiply (`sml2w` at 8:6007 and 8:60F1). The function is flat 127.
- **The final spark** is the lowest of three, plus the adder [Rd2+24] (8:6183-61C5):
  - borderline [Rd2+14] = 0x0294;
  - the torque term [Rd2+26] = 0x02A6;
  - base [Rd2+10] = 0x0290.

  The sums are in 1/128 degree. 0x121E is in 1/4 degree, held to 1:3EF1 = -40 and 1:3EF2 = 220
  (0:2F56-0:3048).
- **The base tables.** 1:426A (high barometric pressure) and its blend twin 1:42CD are 11 x 9
  signed bytes of 0.5 degree. The row is by load (fn 1:4588: row 0 at 0.1 and below, about 0.1
  a row). The column is by RPM (fn 1:45AC: 750, 850, 1000, 1500, 2000, 2500, 3000, 3500, 4000,
  5000, 6000).
  - Row 0, high pressure: 30.5, 15, 15, 15, 17, 17, 20, 32, 36.5, 37, 39 degrees.
  - Overrun at 4300-4600 rpm and load 0.08 reads row 0, columns 8-9. Base 0x0290 = 4731 (37
    degrees) by run, which is what fired before the ramp.
- **Tip-out retard.** No separate table. The only retard on the overrun is the torque ramp of
  section 1.4, and it ends with the cut.

## 3. The ignition stage's window

- **FACT [P874]** (`emulator/src/ignition.rs`, `valid_max_us`): SAW widths of 64-1792 us are
  valid, which is 57.5 degrees BTDC to 10 degrees ATDC.
- **RUTH's SAW** is about 1540 - 6.4 us x counts (`r2-spark.md` section 2.2).
  - The floor of -40 counts is therefore about 1796 us, just past the window.
- **Experiment E1** (probe, base row 0 from 2000 rpm poked to -20, -10 degrees):
  - the module commanded -40 counts;
  - the stage read 1796-1800 us and rejected every SAW (rejects 6 to 382 in 1.9 s);
  - it went to LOS and fired at **10 degrees BTDC**.

  On this plant, a tuner who asks for RUTH's own floor gets 19 degrees less retard than asked.
- **UNKNOWN:** what RUTH's in-module stage (`ignition-hardware.md`) does with 1792-2048 us.
  - The plant's rule is P874's window.
  - A bench scope of a real PCM with a SAW past 1792 us would decide it.
  - The remap stays inside the window at -9 degrees (about 1770 us).

## 4. Runs

| Run | Image | What |
|---|---|---|
| P1 | stock | warm start, 70 s, pull to 4400 rpm in third, lift, 4 s at 0.1 s, coast: 0x03AC = 0 at the lift (quick route), Rc3 = 0x82 at 0.1 s, the ramp, dry at 2.1 s |
| P2 | stock | P1 with 0x0762, 0x079A, 0x0782, 0x0780, 0x0793 watched (section 1.4 table) |
| E1 | experiment: the remap with base cells -20 | section 3: LOS at 10 degrees BTDC |
| E2 | experiment: the remap by `PROBE_POKE` | the window, -9 degrees fired, dry at 3.8 s, cut ends below 1050 rpm |
| T1 | `ruth_overrun_burble.rs`, stock | below |
| T2 | `ruth_overrun_burble.rs`, the patch file applied | below |

## 5. The remap

Test data: `emulator/tests/data/tunes/ruth-overrun-burble.patch.toml`.

| # | Address | Stock | New | Why |
|---|---|---|---|---|
| 1 | 1:794C-1:7955 (fn 1:794C, throttle-release speed band, set 2) | Y 50, 50, 70, 80, 80 at ratio 255, 190, 120, 80, 0 | Y 255 throughout | 0x06D3 = 255, so 0x03AC bit 6 is set on every release below 120 mph and the quick route never requests the cut |
| 2 | 1:34B5 (closed-throttle time for the timed route, 1/8 s) | 0x18 (3 s) | 0x10 (2 s) | the window: the request comes when 0x1784 passes 16, 2.1 s after the lift |
| 3 | 1:426E-1:4274 (base spark, high baro, row 0, 2000-6000 rpm) | 17, 17, 20, 32, 36.5, 37, 39 deg | -9 deg (0xEE) | the late burn: in mode FF x 127/128 the module commands -36 counts, about 1770 us of SAW, inside the window |
| 4 | 1:42D1-1:42D7 (its low-baro twin) | 17, 17, 20, 34, 37, 39, 41 deg | -9 deg (0xEE) | the same at altitude: the blend must not pull it back |
| 5 | 1:9FFE (checksum balance) | by `fix_checksum` | | **Checksum.** The loop at 8:7E43 sums 8:2000-FFFF, 1:2000-9FFF, 0:2000-FFFF and 9:2000-FEFF to 0000. The word is the ledger's PATS balance word. The session's PATS route lays its delta on top, so both hold. The test checks the tuned image sums to 0 |

What a tuner should know about these edits:

- **The window has no RPM band.** RUTH's overrun logic has no RPM-dependent delay, so the
  window applies on every lift-off in gear from 2000 rpm up (FACT, code: nothing in section 1
  reads RPM except the floors). An RPM band would need code, out of scope here.
- **The timed route still needs a low load.** It needs 0x1314 at or below 0.085 once. In the
  runs the overrun load fell to 0.078 by 0.5 s.
  - A lift-off where the load stays above 0.085 (low RPM in a high gear: the stock run read
    0.086 at 3100 rpm) would never cut with the remap.
  - Raising 1:34A8 would cover it; not done, because it was not reached in the runs.
- **Row 0 also fires at -9 degrees off the overrun.** It applies at any load below 0.2 at 2000
  rpm and up: gear changes with the throttle shut, and very light throttle at those speeds.
  This is how pops maps behave.
  - Idle and the cold fast idle (columns at or below 1500 rpm) are unchanged.
- **No fuel edit.** The loop stays closed in the window, so the window runs near lambda 1.
  - The closed-throttle open-loop multiplier fn 1:352C would only act in open loop.
  - The conditions that open the loop on a closed throttle without a cut (R69 bit 6,
    `r3-closed-loop.md` section 2.5) were not traced for this purpose. A rich window is left
    open.

## 6. The test (`emulator/tests/ruth_overrun_burble.rs`) and its numbers

The test does not write RAM and holds no input. Its steps:

1. A warm start in a 20 degC shop (engine-temp 88).
2. A wait for the loop to close (R60 bit 4 clear on two reads).
3. First to third gear at 40 % throttle.
4. The throttle closed at about 4350 rpm (58 mph).
5. 6 s of rows at 0.1 s: Rc3 bit 7 and 0x121E from RAM, injector pulses counted on the plant's
   pins, and the stage's fired advance.
6. The coast-down: the cut held at 1300 rpm, fuel back below 1050 rpm, running at lambda 0.9-1.1.
7. A scan tool: mode 01 PID 01 and mode 07.

The test applies the patch file the way a tuner's tool would. Every edit's expected bytes are
checked first, then `poke_cal` writes the edits and `fix_checksum` writes the balance word.

| | Stock (T1) | Remapped (T2) |
|---|---|---|
| Cut flag Rc3 bit 7 | 0.2 s | 2.2 s |
| All six fuelled (20-22 pulses every 0.1 s) | 0.1-1.3 s | 0.1-3.1 s |
| Spark while all six fuelled | 25, 47, 47, 44, 37 (x4), 20, 14, 9.5, 4, -0.5 deg (the ramp) | 25, 38, 23, 8, -7.5, then -9.0 commanded / -9.06 fired from 0.6 s to 3.1 s |
| SAW rejects in the window | none | none (the count stays at 4, from the start) |
| Lambda while fuelled | 0.53, then 0.63-0.93 | 0.54, then 0.87-1.03 |
| Cylinders taken out | 1.4-2.0 s | 3.2-3.7 s (the spark is already at the floor, so the ramp goes straight to the cut) |
| Injectors stopped | 2.1 s | 3.8 s |
| Coast-down | cut to 1050 rpm, fuel back, running | the same |
| MIL / stored / pending | 0 / 0 / none | 0 / 0 / none |

**Pending codes (INFERENCE).** RUTH sent no mode 07 frame with nothing pending. The test
therefore reads mode 01 PID 01, which answers, for the MIL bit and the stored count, and counts
the mode 07 list as empty when it gets no frame.

**Misfire monitor (UNKNOWN).** Whether it was active in the window is not traced. No P0300-P0306
was pending.

## 7. Proposal: exhaust afterfire in the plant and the sound (not built)

What exists:

- `cycle.rs` integrates each event from IVC to EVO with a Wiebe burn and gives `t_evo_k`,
  `p_evo_pa`, `egt_k()` and the burn angle.
- `engine.rs` gives each `Firing` a `burn` (the torque share) and the sound plays one exhaust
  pulse per firing.

Nothing carries fuel or oxygen past EVO.

### 7.1 Physics and sourced figures

- **Late spark leaves the burn unfinished at EVO.**
  - FACT (source): at large retard, combustion was 25-40 % incomplete at EVO. Port and manifold
    afterburning rose with the hotter exhaust (Russ, Thiel and Lavoie, SAE 1999-01-3507).
  - Retard to after TDC gave 15-37 % HC oxidation in the port and a further 40-50 % in the
    runner (Hallgren, MIT thesis, abstract).
- **Oxidation in the port needs hot gas and time there.**
  - Port HC oxidation of 2-37 % was measured, governed mainly by exhaust temperature and port
    residence time (Mendillo and Heywood, SAE 810019; Caton and Heywood, SAE 800290).
  - Most of the oxidation happens early in the exhaust stroke, above about 1300 K. A cut-off of
    1300-1500 K by species is reported (Yang et al., SAE 2000-01-1945).
- **Ignition in the pipe needs a mixture within its limits and a source.**
  - FACT (sources): in air, the flammability limits are gasoline 1.0-7.6 vol %, hydrogen
    4-75 % and CO 12-75 %. Autoignition temperatures are gasoline 246-280 degC, hydrogen
    500-585 degC and CO 609 degC (EngineeringToolbox; AIChE CEP April 2012; PMC9017651 table
    T7).
  - INFERENCE: these are for still gas and long contact. A moving exhaust pool more likely
    ignites when the next hot blowdown pulse (above 1300 K by the figure above) or a glowing
    surface meets it, so the source term should be the pulse temperature, not the
    autoignition temperature.
- **INFERENCE: crackle against bang.**
  - At lambda 1 with a late burn, each charge carries both unburned fuel and its own oxygen. It
    burns in the port as it leaves, giving many small events, the "crackle".
  - When cylinders are taken out (the ramp of section 1.4, or a cut), their pumped air meets
    fuel left in the pipe from the late burns, which gives fewer, larger events: the "pops".
  - So RUTH's own ramp after the window is where a real car would bang. The remapped run has
    1.5 s of it (3.2-3.8 s).
- **UNKNOWN:** the Duratec's exhaust (manifold and pipe volumes, wall mass and temperature). The
  engine file has no `[exhaust]` or `[sound]` section.

### 7.2 Plant model (proposed)

1. **`cycle.rs`.** Return the burned fraction at EVO, `xb_evo`. The Wiebe form is already there,
   so this needs no extra integration.
2. **`engine.rs`.** Each firing hands the exhaust the following per bank:
   - unburned fuel `m_f,u = (1 - xb_evo) x m_fuel + max(0, m_fuel - m_air / AFR_s)`;
   - free oxygen from the unburned share, from a lean excess, and the whole charge of a cylinder
     with no fuel or no spark;
   - the blowdown temperature `egt_k()`.
3. **A port step** oxidises a share of `m_f,u` at once, with a rate rising from 0 below about
   1300 K (Yang et al.). Its heat raises the gas temperature.
   - It makes no event of its own in the sound beyond a hotter, louder pulse.
   - Its constants are INFERENCE, to be fitted to Mendillo and Heywood's 2-37 %.
4. **A pool per bank** (manifold plus pipe as one well-stirred volume with a wall temperature
   state) collects what is left and loses it to the tailpipe at the gas flow. When the pool's
   fuel-to-air ratio is within the flammability limits and the newest pulse or the wall is
   above the source temperature, the pool burns:
   - an **afterfire event**: bank, state and energy = pool fuel x LHV x completeness;
   - then the pool empties.
   - Every constant here is a PLACEHOLDER until sourced: volumes, wall mass, source temperature
     and completeness.
5. **Definition data.** An `[exhaust]` section in the engine file with volumes, lengths and wall
   mass per bank, never constants in Rust (AGENTS.md rule 2).

### 7.3 How `sound.rs` would voice it (proposed)

- A new event beside `Firing`, `Afterfire { state, bank, energy }`, heard at its own time in its
  bank's pipe:
  - a broadband crack (a noise burst with a very fast attack and a few ms decay);
  - plus a low thump through the pipe's existing delay-line ring and muffler;
  - amplitude rising with energy (INFERENCE: about the square root, as a pressure from an
    energy).
- The port oxidation only scales the normal pulse (a hotter, sharper blowdown).
- A `[sound]` section, already named UNKNOWN in `sound.rs`, would carry the crack's band and
  decay per exhaust.
- **Checks.** Play both of these and read the crack count from the sound:
  - the stock lift-off: no window, about 1 s of retard, then dry;
  - this remap: 2.2 s at -9 degrees, then the ramp.

### 7.4 Built (2026-11-30): a slug per bank, lit by the next hot blowdown

What was built, and how it differs from 7.2:
- **`cycle.rs`.** `CycleOut::xb_evo` is the Wiebe burned fraction at EVO.
  - The torque map keeps it with the blowdown temperature for every speed, load, spark and burn
    multiplier (`burned_at_evo`, `exhaust_k`).
  - A light load's gas, below 1 atm at EVO, leaves at its own temperature. The expansion law
    would heat it.
- **Measured on the Duratec map, which reshaped the model.** The cycle finishes the burn before
  EVO even at large retard:
  - 98 % burned at 9 degrees ATDC (4000 rpm, load 0.1);
  - 95 % at 20 degrees ATDC.

  A late burn at λ 1 therefore leaves about 0.04 % fuel vapour by moles, diluted in its own burned
  gas. That is far under gasoline's 1 % lean limit. A well-stirred pool (7.2 step 4) would never
  light it. What can light is a **whole unburned charge**: a misfire, too rich (λ under 0.5) or
  too lean (over 1.6), or a cylinder with no spark. Such a charge leaves as a slug of vapour and
  air, which then:
  - waits in its bank's pipe, merging with any further unburned slugs;
  - burns when the bank's next blowdown is at least `afterfire_ignition_temp`, the vapour's mole
    fraction is within the limits, and the slug's oxygen is at least `limiting_oxygen`;
  - releases its burnable fuel's heat (air-limited) as the pop;
  - otherwise is pushed on down the pipe.
- **Data.** `[exhaust]` in the Duratec and both BOB files:
  - ignition 1300 K (INFERENCE, S-YANG00);
  - limits 1.0-7.6 % (FACT);
  - vapour 100 g/mol (INFERENCE);
  - limiting oxygen 12 % (INFERENCE, to confirm against Zabetakis and NFPA 69).

  An engine without the section has no afterfire.
- **Sound.** A firing that lit a slug carries `Firing::afterfire`, its heat as a share of a full
  charge's. The voice adds a crack at that blowdown's time:
  - a noise burst (0.6 ms rise) over a 3 ms thump;
  - level 2.5 times the square root of the share;
  - sound design, INFERENCE.
- **Runs** (`ruth_overrun_burble.rs`, Duratec, lift-off at 4335 rpm in third):
  - On both maps the tip-out's film dump makes the first charges misfire rich (λ about 0.5). Two
    afterfires light at the lift-off, about 3 kJ together.
  - Remapped, **nothing lights in the window or in the ramp after it.** The loop holds λ about 1
    and the burn is complete by EVO. The cut cylinders' film vapour is far too lean.
- **What would make this remap pop: a rich overrun window.** It would leave fuel past the flame
  to meet the air of the cut cylinders. That needs two things not yet done:
  - the closed-throttle open-loop and enrichment path traced in RUTH (Still open);
  - the model's merge extended to carry a rich burned slug (fuel left, no oxygen) until an air
    slug reaches it. Today only unburned slugs merge.

  Rich combustion's CO and H2 are carried as fuel-equivalent, not as their own species.

## 8. Generic gaps in the session (described, not built)

- **No patch file loader.** The test reads its own TOML and applies `poke_cal` and
  `fix_checksum`. `docs/plans/ghost-cam-patch-lab.md` G1 (`Session::apply_patch`, bounded
  loader, expected bytes refused on mismatch) is the generic home.
  - The file here uses the `[edit.<name>]` form, because `src/toml.rs` has no arrays of tables
    and no hex integers.
  - The same edits run as an `eec-bench` script, one `poke_cal` per edit and
    `{"cmd":"fix_checksum","at":"1:0x9FFE"}`.
- **No injector pulse count in the `engine` status.** The test reads `EngineOutputs::inj_pulses`
  through `Session::runtime()`. A datalogger-facing `inj_pulses` key would serve the UI too.

## Still open

- R67 bit 0 (the 0x06D8 bit 0 route to the cut, 1150 rpm): UNKNOWN meaning.
- 0x13CA bit 7 (it blocks the cut): UNKNOWN role (`r3-closed-loop.md` section 6).
- The in-module stage's SAW handling at 1792-2048 us: UNKNOWN (section 3).
- A rich window: the open-loop conditions on a closed throttle are not traced (section 5).
- Whether the misfire monitor was active in the window: UNKNOWN (section 6).
- The afterfire model's constants, from an `[exhaust]` section that does not exist yet.

## Sources

- Russ, Thiel, Lavoie, "SI Engine Operation with Retarded Ignition: Part 2 - HC Emissions and
  Oxidation", SAE 1999-01-3507, https://saemobilus.sae.org/content/1999-01-3507 (abstract).
- Hallgren, "Impact of Retarded Spark Timing on Engine Combustion, Hydrocarbon Emissions, and
  Fast Catalyst Light-off", MIT thesis (abstract via search).
- Mendillo, Heywood, "Hydrocarbon Oxidation in the Exhaust Port of a Spark Ignition Engine",
  SAE 810019, https://saemobilus.sae.org/papers/hydrocarbon-oxidation-exhaust-port-a-spark-ignition-engine-810019 (abstract).
- Caton, Heywood, SAE 800290, https://saemobilus.sae.org/content/800290 (abstract).
- Yang et al., SAE 2000-01-1945, https://saemobilus.sae.org/content/2000-01-1945 (abstract).
- Autoignition: https://engineeringtoolbox.com/fuels-ignition-temperatures-d_171.html;
  flammability: https://engineeringtoolbox.com/amp/explosive-concentration-limits-d_423.html,
  https://www.aiche.org/sites/default/files/cep/20120428.pdf,
  https://pmc.ncbi.nlm.nih.gov/articles/PMC9017651/table/T7.
- EDIS SAW window: [P874] as cited in `emulator/src/ignition.rs`.
