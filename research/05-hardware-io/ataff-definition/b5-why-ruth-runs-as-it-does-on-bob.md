# RUTH on BOB B5: why stock RUTH runs as it does on the BOB

2026-11-29, branch `claude/affectionate-albattani-xd77hv`, step B5 of
`emulator/docs/plans/ruth-on-bob.md`. It takes each symptom of B4
(`b4-stock-ruth-on-bob.md`) to its cause. Labels as the other notes: FACT = code bytes, a run or a
fetched document; INFERENCE = reasoned, with what would confirm it; UNKNOWN; PLACEHOLDER.
Addresses are `bank:addr` in `research/09-calibrations/ATAFF/roms/RUTH.bin`. The RAM bases:

| Base | Address |
|---|---|
| Re0 | 0x1180 |
| Re8, Rea | 0x1580 |
| Rf2 | 1:2348 |
| Rf4 | 1:25C8 |
| Rf8 | 1:3EE4 |

The runs read RAM through `eec-bench` `read_word` on the engine plant, with nothing written to
the module. The probe scripts (`b5spark.py`, `stall2.py`) are kept in the session scratchpad.

## 1. The WOT spark lost without the VIS switch (B4 section 3.2)

**Cause, FACT (code and runs).** RUTH runs closed-runner spark once it decides the runners are
stuck shut. The chain, in RUTH's code:

1. **The stuck-closed filter.** The runner monitor's filter for "pin high while the runners are
   commanded" is 0x113C (`r9-inputs.md` section 1). Its limit is 1:2362 = 0. Once the filter passes
   it, bit 7 of 0x1141 is set (8:EE73-8:EE81); bit 6 comes the same way from 0x1138 against
   1:2364 = 0.
2. **The monitor state.** Bit 7 of 0x1141 or 0x1142 makes the monitor state 0x15C4 = 1; bit 6 of
   either makes it 2 (8:EBD1-8:EBED).
3. **The runner state.** 0x15C4 = 1 gives the runner state 0x15C0 = 1 (8:EC95-8:ECDF), unless the
   monitor words 0x1234 say otherwise. The state is cleared at 8:ED29-8:ED45 on the path the
   monitor's own enable conditions open; when that runs in a drive is not traced.
4. **The weights.** In state 1, task 54 clears both runner weights 0x1653 and 0x1654
   (8:EA01-8:EA18, `clrw R40`).
5. **The adders.** Task 60 multiplies three spark tables by the weights:

   | Table | Weight | Word written | Sum it joins |
   |---|---|---|---|
   | 1:47B0 | 0x1654 | 0x1656 | base spark |
   | 1:47CE | 0x1653 | 0x1658 | borderline, added at 8:60D9 |
   | 1:47EC | 0x1654 | 0x165A | MBT |

   Each product is cell x weight / 4, capped at 0x0F00 (0:8C9F-0:8D26). With the weights at 0, all
   three adders are 0.

Runs at WOT on the dyno (`b5spark.py`):

| rpm | Spark, BOB (no switch) | Spark, BOB + switch | 0x15C0 no switch / switch | 0x1658 with the switch (/128 deg) |
|---|---|---|---|---|
| 2500 | 5.0 | 5.0 | 0 / 0 | 0 (runners not commanded) |
| 3000 | 8.0 | 8.0 | 0 / 0 | 0 |
| 3500 | 9.75 | 21.0 | 1 / 0 | 0x0560 = 10.75 |
| 4000 | 9.0 | 18.75 | 1 / 0 | 0x04E0 = 9.75 |
| 5000 | 14.0 | 23.0 | 1 / 0 | 0x0480 = 9.0 |
| 6000 | 19.0 | 28.0 | 1 / 0 | 0x0480 = 9.0 |

From 4000 rpm the spark difference equals the borderline adder 0x1658 to the quarter degree
(9.75, 9.0, 9.0). The weights read 0x80 each with the switch and 0 without. The adder's scale
then works out as 1/128 degree: the cell in 1:47CE (0.25 degree a count) x 0x80 / 4 = cell x 32.

INFERENCE (the code's intent): the runner-open adders are spark the runners' open charge
tolerates. With the runners believed stuck shut, RUTH stops adding it, as a guard against knock
on the closed-runner charge. So the switch the swaps fitted does more than silence P1519: it gives
RUTH back about 9-11 degrees of borderline spark above 3500 rpm.

Two limits for B6:
- 1:2362 = 0 makes the flag a hair trigger.
- 1:235C and 1:235D are both 0 (the weights of states 3 and 4).

Calibration routes to the same end exist: the monitor's enable, its limits, or the runner adders.
B6 chooses between the switch (hardware, as the swaps did) and those, with each edit followed by
the module seen to follow it.

### 1.1 The self-tests through the scan tool (FACT, runs, 2026-11-29)

RUTH has no STO or STI pin. The built-in koeo and koer routines, which ground STI and read flash
codes, therefore fail on every engine (`tests/ruth.rs`). RUTH's own self-test is mode 0x31 on the
SCP bus (`tests/ruth_obd.rs`, `scan self-test`), so it was run that way here.

**KOEO** (key cycle, 8 s, then `scan self-test koeo`). Asked 2 s after the key cycle it is refused,
`7F 31 81 00 00 22`, because RUTH refuses for its first four seconds (0x138C, 0:4A28). Asked at
8 s:

| Engine | Self-test codes |
|---|---|
| Duratec | none |
| BOB + switch | none |
| BOB | **P1519** |

So the engine-off test finds the missing VIS position feedback too: its output states drive the
runner output, and the input does not follow.

**KOER** (warm idle 30 s, then `scan self-test koer`): **P1650 and P1703 on all three engines.**
By Ford's published meaning these are the steering-pressure and brake switches not operated
during the test (`r3-obd-runs.md` run 8; INFERENCE from general knowledge, the state of 0x1568
each comes from is not traced). They are not engine-specific.

Confirmed (FACT, runs, 2026-11-29). With the routine steps `scan start JOB` and `scan wait`
(added for this), a routine starts the test, turns the wheel (`steer on`, 2 s), presses the brake
(`brake 50`, 2 s), then waits. The test then reports no code on all three engines: Duratec, BOB
and BOB + switch (`tests/ruth.rs`, `ruths_engine_running_self_test_wants_the_wheel_and_the_brake`).
So P1650 and P1703 are the operator's part of the test. Which state of 0x1568 checks each is
still not traced.

## 2. The stall back to idle after a high-speed run (B4 section 3.3)

**Cause, FACT for the plant (arithmetic, runs and the experiment in 2.3); whether the real BOB does it is UNKNOWN.** It is the BOB file's port
fuel film against RUTH's transient-fuel calibration, which was made for the Duratec's ports.

### 2.1 The runs (FACT, `stall2.py`, 50 ms reads)

The run: a WOT pull, then throttle shut, neutral, braking.

| | Duratec | BOB + switch |
|---|---|---|
| decel cut (Rc3 bit 7) ends, R77 / 4 and plant rpm | 904 and 841 | 920 and 827 |
| plant lambda 0.05 / 0.10 / 0.15 s after the exit | 3.47, 1.86, 1.29 | 3.35, 2.29, 2.16 |
| lambda 0.2-0.4 s after | 1.29 to 1.15, engine back up to 960 rpm | 2.05 to 1.85, engine falls through 466, 333 rpm and stops |
| RUTH's pulse over the same time | 2.1 to 2.5 ms | 2.5 to 3.8 ms, rising as the speed falls |
| closed-throttle drag during the fall | -29 to -33 N m | -33 to -38 N m |

RUTH's exit is the same on both: 1:348A = 1050 rpm, seen a background pass late
(`r7-decel-stall.md` section 2). What differs is the mixture that follows it.

### 2.2 The film

The engine files' warm port film (`[plant.fuel_vapour_share]`, the share of the fuel reaching the
port that joins the next charge as vapour):

| File | Vapour share at 75 / 88 degC | Source |
|---|---|---|
| Duratec | 0.73 / 0.83 | fitted to RUTH's own transient-fuel model (the file's src) |
| BOB, copied from the BOA | 0.43 at 70 degC, 0.47 at 80 degC, held above | a single-spray injector study at 1000 rpm and 0.79 bar (S-COL96) |

During the cut no fuel arrives, and the plant's film drains at its time constant (0.57 s on the
BOB at 80 degC). RUTH's puddle model holds its puddle at the equilibrium through a cut and adds no
refill fuel at the exit (8:5995, `r7-decel-stall.md` section 2). For the first charges after the
exit, the cylinder therefore gets about the vapour share of what RUTH injects, and the rest goes to
re-wet the walls. Lambda is then about 1 / share:

| | 1 / share | Lambda seen |
|---|---|---|
| BOB | 1 / 0.47 = 2.1 | 2.05-2.29 for 0.4 s |
| Duratec | 1 / 0.83 = 1.2 | 1.21-1.29 |

Past the plant's misfire limit (1.6) the BOB's charges do not burn, and the engine stops. The
Duratec's burn and catch it at 765 rpm.

The smaller inertia of B4's experiment made it worse because the engine then falls through the
film's refill time faster.

### 2.3 Experiment: the Duratec's film on the BOB

**Experiment, not a fix** (FACT, runs). The switch file's `[plant.fuel_vapour_share]` and
`[plant.fuel_film_tau]` were replaced by the Duratec file's for one run and then restored
(`git status` clean after). Nothing else changed.

The same pull and overrun with the Duratec's film:

| Time after the cut's exit | rpm | Lambda |
|---|---|---|
| exit (R77 / 4 = 932) | 851 | 4.00 / 2.06 |
| 0.05 s | 816 | 2.06 / 1.40 |
| 0.10 s | 805 | 1.39 |
| 0.15 s | 803 | 1.37; the torque turns positive |
| 0.75 s | 871, rising | 1.13 |
| 1.15 s | 924, rising | 1.03 |

The engine catches as the Duratec does. Hot idle on the same file is unchanged: 730-736 rpm,
lambda 0.97-1.01, no stored code.

So the film alone decides the stall. The inertia, the drag and RUTH's cut exit are the same in
both runs.

### 2.4 What is known and what is not

- FACT: RUTH's transient-fuel calibration matches the Duratec file's film. The Duratec file's
  film is fitted to it, which is INFERENCE that the calibration matches the real Duratec's ports.
- UNKNOWN: the BOB's own port film. The file's figures come from a different engine's
  single-spray injector at part load, not from the BOB.
  - The BOB's injector sits in a rail "mounted directly on top of the inlet ports" (S-FS-RAIL,
    fordscorpio.co.uk/fuelrail.htm, fetched 2026-11-29).
  - The spray pattern of the 0 280 155 609 is not known.
- The reports argue against the stall on the real car (Y1). That points to a real BOB film closer
  to the Duratec's than to the study's (INFERENCE, weak: the reports are few and describe no
  overrun).

### 2.5 The change made (2026-11-29, at the owner's request)

Both BOB files now carry the Duratec file's `[plant.fuel_vapour_share]` and
`[plant.fuel_film_tau]`, labelled PLACEHOLDER with the reasons above. This is a choice between two
stand-ins, made on the reports' evidence:
- the generic study, which makes every overrun stall;
- the film RUTH's own transient fuel matches, with which it catches.

It is not a measurement of the BOB. Tracked: a BOB transient-fuel figure or a measured film
replaces it.

After the change (FACT, runs), every built-in routine passes on both BOB files as on RUTH's own
engine, highway and wot-pull included. The exceptions are the same as on the Duratec:
- koeo and koer fail the same way (no flash codes on RUTH);
- the stock BOB stores P1519 (section 1).

## 3. The load cells the BOB reaches (B4 section 3.4)

**FACT (code and calibration):**

- **The load.** It is the air charge over the standard air charge 1:3004 = 4803, which is 2544 cm3
  (8:2EBA-8:2EC9, `r3-fuel-scaling.md`). The BOB reads 1.12-1.13 times the Duratec's load for the
  same breathing.
- **The axes.** The base spark (1:426A, 1:42CD) and borderline spark (1:442B) tables stop at load
  0.8 (axis `b3_load9`). The warm open-loop lambda table 1:35EE stops at 27853 / 32768 = 0.85
  (axis `ax_35d6`, the 32768 = 1.0 scale INFERENCE).
- **Whose number the load is.** The loads here are RUTH's own reading (0x1314) of the plant
  engine. They are not a value from the BOB's own module: no BOB strategy image is in the corpus.
  The air charge behind them comes from the BOB file: displacement 2935 cm3 FACT, volumetric
  efficiency 0.88 INFERENCE from the rating, throttle bore and manifold PLACEHOLDER. The plant's
  1.12-1.13 against the Duratec only agrees with the files' own arithmetic,
  (2935 x 0.88) / (2543 x 0.90) = 1.13; it does not measure the real engine. Robust: any engine that
  fills more than RUTH's 2544 cm3 at RUTH's breathing reads past RUTH's top rows; the plant
  BOB passes the spark tables' top row (0.8) at WOT at any VE above about 0.82, against the
  Duratec's 0.90 and its WOT load of 0.76-0.77 (calc 0.8 x 2543 x 0.90 / (0.76 x 2935) = 0.82). How far past is the VE inference.
  A datalog of RUTH's load on a real swap would settle it.
- **At WOT**, RUTH reads the plant BOB at load 0.85-0.86 against its own engine's 0.75-0.77, so it
  reads it on the top row, clamped. Between the 0.75 and 0.8 rows the borderline spark differs by 0.5-1.0 degree (13.0
  against 14.0 at 4000 rpm, 17.0 against 17.5 at 5000, 22.0 against 23.0 at 6000). That accounts
  for the 0-1.2 degree gap at WOT between the switched BOB and the Duratec (B4 section 2.2). The
  lambda target is the same (raw 113 on both rows). **The BOB's extra charge is invisible to
  RUTH's spark and mixture targets at full load.**
- **At part load** the shift matters more. The borderline spark falls steeply between loads 0.5
  and 0.6: 23.0 to 12.5 degrees at 2500 rpm, 23.0 to 13.5 at 3000. A BOB breathing what the
  Duratec breathes at load 0.5 reads 0.565, so it gets about 6-7 degrees less borderline spark in
  that band. Whether the borderline or the base spark wins there decides whether the loss is
  felt; not separated here.
- **1:3004 has seven readers** (FACT, the disassembly): divisions at 8:2EBF (the load), 8:5948
  and 8:6164 and 9:215C; multiplications at 8:2BFC, 8:2C56, 8:2FBA and 8:30AF. INFERENCE from the
  ledger's notes on 8:3077-8:30A5: the multiplications turn a load back into air, as the throttle
  air that replaces the MAF on a fault does. Scaling 1:3004 to the BOB's 2935 cm3 (4803 x 2935 /
  2544 = 5541) would put the BOB's load back in the Duratec's range. It would also change every
  one of those readers, so B6 traces each before any edit.

## 4. The injector flow and the rail pressure (B4 section 4)

Not a ROM matter. The B4 range stands: 2.29-2.62 g/s against RUTH's 2.5505.

Searched on 2026-11-29 (FACT that these pages hold no figure):

- **The Scorpio 1995 workshop manual's V6 24V pages hold no fuel pressure, injector flow or
  injector resistance figure.** Read:
  - 323-04 petrol injection equipment, general specifications (`https://www.workshop-manuals.com/ford/scorpio_1995_10.1994-06.1998/mechanical_repairs/3_powertrain/323_fuel_system/323-04_petrol_injection_equipment_v6_24v_engines/specificationsgeneral_specifications/`):
    torques only;
  - its description and operation: the regulator "controls the fuel pressure in the fuel rail
    with excess fuel being returned to the fuel tank", no value;
  - the BOB engine data page (`https://www.workshop-manuals.com/ford/scorpio_1995_10.1994-06.1998/mechanical_repairs/3_powertrain/321_engine/321-05_29_v6_24v_cosworth_engine/specificationsgeneral_specifications/`).

  The manual's 23-04 regulator removal pages (fordscorpio.co.uk/manual/fuel/Fuel24Reg.pdf, sha256
  6e3f8ef8...2b46) carry none either.
- **No Bosch figure** for the 0 280 155 609 was found. The injector figures stay those of B4:
  191.8, 201 and 210 cc/min.
- **The best pressure figure** remains the forum's quote of Cosworth's BOA documents, 2.75-3.0 bar
  without vacuum (S-FSF-FRP).

Not read: the manual's other 323-04 and 329-04 test pages, which the chapter-2 index lists past
the part that was read. A Ford diagnostic chart for the Scorpio's fuel pressure, or a flow sheet
for the injector, is the open source.

## 5. The ECT sensor curve (Y6)

UNKNOWN still. The Scorpio 1995 manual's 329-04 V6 24V pages give the sensor's torque only (23
N m, `https://www.workshop-manuals.com/ford/scorpio_1995_10.1994-06.1998/mechanical_repairs/3_powertrain/329_engine_management/329-04_engine_management_v6_24v_engines/specificationsgeneral_specifications/`)
and its removal steps; no resistance or voltage table was found.

A Ford dealer pinpoint table that circulates for other Ford EEC sensors (2.80 kOhm at 90 degC,
37.30 kOhm at 20 degC) names no vehicle, so it says nothing about whether the BOB's sensor differs
from the Mondeo's. The report of an out-of-range reading (S-PP100870) is a search summary only.

Not run. It needs a BOB sensor table, or a measured sensor, to give the plant a second sensor
curve.

## 6. Summary for B6

| B4 symptom | Cause | Label | What changes it |
|---|---|---|---|
| WOT spark 7-10 degrees low, P1519, without the VIS switch | the runner monitor's stuck-closed flag zeroes the runner spark adders, chiefly 1:47CE in the borderline sum | FACT | the switch (hardware), or the runner monitor's calibration |
| stall back to idle after a high-speed run | the BOB file's port film (vapour share 0.47, a generic study) against RUTH's Duratec transient fuel, with no refill after a cut | FACT for the mechanism (experiment 2.3); UNKNOWN for the real BOB's film | the files now carry the Duratec's film as a PLACEHOLDER (2.5); the BOB's real film (a source) replaces it; RUTH's transient-fuel tables (1:2840, 1:2890, 1:28E0) if the real film is like the study's |
| load 1.13x, top rows at WOT, lower part-load borderline spark | the standard air charge 1:3004 = 2544 cm3 | FACT | 1:3004 and its seven readers, or the load-indexed tables |
| lean or rich, Y2 | the injector figure and the BOB's rail pressure | UNKNOWN (range) | a flow sheet or test; the BOB regulator figure |
| coolant reading, Y6 | the sensor curves | see section 5 | a BOB sensor table |
