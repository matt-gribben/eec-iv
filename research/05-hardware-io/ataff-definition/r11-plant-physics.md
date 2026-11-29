# R11: the plant physics RUTH's runs exposed, for every engine

2026-11-29, RUTH full build step R11 (`emulator/docs/plans/ruth-full-build.md`). Labels: FACT =
code, a run or a fetched document; INFERENCE = reasoned, with what would confirm it; UNKNOWN;
PLACEHOLDER = a stand-in value, tracked. Runs are on the engine plant through `eec-bench`
(routine text and 0.5 s reads), each strategy on its own engine and vehicle files.

## 1. What changed

| Item | Before | Now |
|---|---|---|
| (a) Rubbing friction | 0.97 + 0.15 x rpm/1000 bar for every engine | the engine file's Chen-Flynn coefficients where it has all of them (5.0, Duratec, BOA); the old line only where it has not (4.0, 3.8 SC, YB, 4.6), a labelled PLACEHOLDER |
| (b) Heat into the coolant | 244 W per kg/h of air, every engine | the first law over the engine: fuel heat less exhaust enthalpy less flywheel work |
| (b) Thermal mass | 70 kJ/K, every engine | coolant, oil and metal from the engine file's `[thermal]` |
| (b) Loss to the air round the engine | 12 W/K | 12 W/K standing, 55 at 50 km/h, 90 at 100 km/h (measured, section 3) |
| (c) Inertia | per engine file, the Duratec's 0.16 kg m2 a PLACEHOLDER | unchanged: no figure found (section 5) |
| (d) Misfire limit | lambda 1.6, INFERENCE | unchanged, with sources that bound it (section 6) |

Nothing was fitted to a test. Each number is a source's, a calculation from sources, or labelled.

## 2. (a) Friction

**The model (FACT, code).** `EngineConfig::friction` holds the file's `[friction] a, b, c, d` with
`geometry.stroke` and `geometry.compression` (`defs::PlantFriction`); the speed balance takes
FMEP = a + b p_max + c S_f + d S_f^2 with S_f = w x stroke / 2, the form `cycle.rs` already uses,
plus the pumping loss (1 - MAP/baro) bar as before.

**The peak pressure (INFERENCE).** The plant has no cylinder pressure, so p_max = MAP x rc^1.3 x
(1 + 2.3 x burn), burn the share of best torque the charge gives. The 2.3 is read off this
repository's closed-cycle runs at best spark
(`emulator/docs/plans/evidence/engine-physics/run_calibrated.txt`: 52-59 bar on the 9.0:1 5.0 and
66-70 bar on the 9.7:1 Duratec at wide-open throttle, 3.0 to 3.6 times the motored peak). With b
= 0.006 the term is 0.07 bar at a warm idle and 0.3-0.4 bar wide open, so a 30 % error in it
moves the friction by 0.02-0.1 bar. A cylinder-pressure model (engine-physics EP4) replaces it.

**Where the old line came from (INFERENCE).** 0.97 + 0.15 N/1000 are the first two terms of the
total motored friction of spark-ignition engines, 0.97 + 0.15 (N/1000) + 0.05 (N/1000)^2 bar
(Heywood, Internal Combustion Engine Fundamentals, 1988, eq. 13.6, after Barnes-Moss; recalled,
not re-read). That correlation holds wide-open pumping and the accessories, so beside an engine's
own coefficients it reads high at idle: 1.08 bar at 725 rpm against the Duratec file's 0.68.

**What the engine files give.** Three files have all four coefficients; four leave `a` UNKNOWN or
have none, and stay on the old line until `a` is fitted from a traced idle balance (open, section
8).

| Engine file | Chen-Flynn | FMEP at warm idle (bar) | old line (bar) |
|---|---|---|---|
| ford-302-ho-1989 (A9L) | 0.81, 0.006, 0.05, 0.001 | 1.02 at 670 rpm | 1.07 |
| ford-duratec-2.5-24v-v6 (RUTH) | 0.45, 0.006, 0.05, 0.001 | 0.68 at 735 rpm | 1.08 |
| ford-cosworth-boa-2.9-24v | 0.50, 0.006, 0.05, 0.001 | (no strategy runs on it) | |
| cologne 4.0 (VET1, ANY1), 3.8 SC (T4J1), YB (ANTI), 4.6 (FTE1) | a UNKNOWN or absent | the old line | the old line |

**Warm idle, every strategy (FACT, runs: a start at 88 degC, 150 s, then the mean of 40 s).**

| Strategy | rpm | air kg/h | MAP kPa | lambda | idle valve % | spark deg | air before |
|---|---|---|---|---|---|---|---|
| A9L | 673 | 19.3 | 26.4 | 1.00 | 37.5 | 19.9 | 19.4 at 667 rpm |
| RUTH | 734 | 15.6 | 32.4 | 1.00 | 40.5 | 5.6 | 17.1 at 741 rpm, spark 7.4 |
| VET1 | 799 | 18.9 | 27.3 | 1.00 | 44.2 | 20.2 | 18.9 |
| ANY1 | 753 | 18.8 | 28.4 | 1.01 | 40.3 | 17.7 | 18.8 |
| FTE1 | 801 | 24.7 | 30.0 | 1.00 | 43.2 | 14.9 | 24.8 |
| ANTI | 867 | 12.4 | 29.2 | 1.00 | 40.6 | 13.5 | 12.4 |
| T4J1 | 708 | 15.9 | 26.5 | 1.00 | 31.3 | 20.5 | 15.9 (not re-run: its file has no coefficients) |

- A9L hardly moves: its `a` = 0.81 was fitted to this balance (the ROM's 0.75 lb/min, 20.4 kg/h,
  at 672 rpm; the plant gives 19.3).
- RUTH idles on 9 % less air and retards two degrees more to hold its speed: with the lower
  friction the same idle-valve opening makes more torque than the engine needs, and RUTH takes
  it out with spark (its idle spark feedback), not with the valve. Its closed-loop fuel holds
  lambda 1.00 on both banks. Whether a real Duratec idles at 5.6 or at 12 degrees is not known:
  the file's `a` = 0.45 is a prototype value, not fitted to an idle balance (INFERENCE; RUTH's own
  expected idle air, traced, would fit it: open, section 8).
- The five on the old line are unchanged in air and fuel.
- Every strategy's coolant settles 3 to 4 degC higher at idle (95 degC for A9L, was 91): the idle
  heat is larger (section 3) and the thermostat opens further to pass it.

## 3. (b) The thermal model

**Heat in (FACT for the form, INFERENCE for the exhaust law).** `coolant_heat_w` in `engine.rs`:
heat to the lump = fuel burned x 43.4 MJ/kg x 0.97, less the exhaust's enthalpy above the intake
air, less the work at the flywheel. Friction heat is in it (at idle no work leaves, so all the
indicated work ends in the lump), and on the overrun the car's energy the engine brakes away
warms it. This is "method 2" of Haury and Volkering's warm-up model, Qwall = Qfuel - Qexh - Pout
(eq. 2.15; their combustion efficiency 0.96-0.97, section 3.2). The exhaust temperature is the
plant's mean-value law (`emulator/docs/plans/evidence/boost/model.md` section 5.5, after
Eriksson): 650 K at no flow rising to 1200 K, the flow constant the turbocharged 2.0's 0.03 kg/s
taken per litre, 12 K hotter per degree of spark behind best torque; values INFERENCE. The
exhaust cannot carry more than the heat the cycle rejects.

**Thermal mass (data).** `[thermal]` in each engine file: `coolant_volume` (the engine's side of
a shut thermostat), `oil_volume`, `metal_mass`, `metal_specific_heat`; the lump is their sum.

| Engine file | coolant L | oil L | metal kg | c J/kg/K | lump kJ/K | Labels |
|---|---|---|---|---|---|---|
| ford-duratec-2.5-24v-v6 | 4.75 | 5.5 | 165 | 574 | 121 | fills and mass from the 1997 manual (FACT); half the fill and the metal split INFERENCE |
| ford-302-ho-1989 | 6.7 | 4.7 | 209 | 513 | 139 | mass from the weights table; fills PLACEHOLDER (recalled) |
| ford-modular-4.6-sohc-2v | 7.0 | 5.7 | 223 | 578 | 164 | mass from the weights table; fills PLACEHOLDER |
| ford-essex-3.8-sc-1994 | 6.0 | 4.7 | 171 | 578 | 128 | mass of the unblown 3.8 from the weights table; fills PLACEHOLDER |
| ford-cologne-4.0-ohv-1993 | 4.5 | 4.7 | 172 | 513 | 113 | PLACEHOLDER: the 2.0-2.8 Cologne's mass, a lower bound; fills PLACEHOLDER |
| ford-cosworth-yb-2.0-turbo | 3.5 | 4.5 | 145 | 556 | 101 | mass from the weights table (YBF); fills PLACEHOLDER |
| ford-cosworth-boa-2.9-24v | 4.5 | 4.5 | 172 | 578 | 123 | PLACEHOLDER: the pushrod Cologne's mass; fills PLACEHOLDER |

Sources: the 1997 Mondeo manual (303-01B specifications, as `r7-cold-start.md` read it; 165 kg
from its description); D. Williams' engine weights table as quoted at
forums.hybridz.org/topic/32264-complete-engine-weights-table/page/3 (fetched 2026-11-28; a
community compilation); the metal's specific heat from 470 J/kg/K for iron and steel and 900 for
aluminium (handbook values, recalled) by an estimated split per engine. The whole engine is
taken to warm with the coolant, as the thesis lumps it.

**The measured engine (FACT, fetched 2026-11-28).** A. Haury and J. Volkering, "Modelisation of
the engine coolant warming-up behavior", master's thesis 2011:13, Chalmers University of
Technology, https://publications.lib.chalmers.se/records/fulltext/152895.pdf (5.2 MB, SHA-256
85da933840d820e18dd7971f3ea1b89a44edf6196a545c9454580fdc4f9d0195; read as text and as page images, not executed). A production Volvo S60 with
a five-cylinder turbocharged engine in a climatic wind tunnel:

- Its lumped block, coolant and oil: "Total heat capacity: 125kJ/K", 77 % block metal, 13 %
  coolant, 10 % oil (figure 3.15). The Duratec's 121 kJ/K from its own fills and mass is beside it.
- Heat from the block to the air: 12 W/K standing, about 55 at 50 km/h, 90 at 100 km/h, fitted
  to measured cool-down curves (eq. 3.10, figure 3.6). The plant's 12 W/K standing was already
  this; the rise with road speed is new (`block_loss_w_per_k`; INFERENCE that another car's
  engine bay loses about as much).
- Figure 5.5, "Minlast 700rpm 10Nm 20C": a warm-up from 20 degC at idle speed in first gear, the
  cabin heater on. Read off the figure (about +-30 s, +-2 degC): the measured coolant passes 40
  degC at about 100 s, 50 at 250 s, 60 at 480 s, 70 at 900 s, 80 at 1500 s, 85 at 2300 s. The
  engine's power is about 2.5 kW; the heater takes 1.5 kW at the start and 6 kW at the end; of
  the fuel's heat about 20 % leaves in the exhaust and 20 % at the crankshaft, and the other 60 %
  is the heater, the air and the coolant's own warming.

**The check.**

1. The split. On the plant, RUTH a minute after a warm start burns 0.165 g/s (6.9 kW): 1.5 kW (21 %) leaves in
   the exhaust, nothing at the flywheel, 5.5 kW (79 %) stays in the lump (run, a temporary print
   since removed). At the thesis's point, with 20 % leaving at the crankshaft, the same law gives
   59 % to the lump, against the measured 60 %.
2. The curve. RUTH's Duratec from 20 degC at its own idle, no heater (the plant has none): 40
   degC at 250 s, 60 at 670 s, 80 at 1180 s, 88 at 1350 s. Against the measured car: slower in
   the first minutes (40 degC at 250 s against 100 s) and faster at the end (80 degC at 1180 s
   against 1500 s).
   - Slower early is the single lump: the measured sensor sits in the coolant, which leads the
     bulk metal while the thermostat is shut; the thesis's own lumped model shows the same error
     ("the model's prediction in the first part of the warm has quite an error").
   - Faster late is the heater: by then the measured car loses 5 to 6 kW through it, about what
     the lump receives.
   - The measured engine also burns more (about 12.5 kW of fuel at 2.5 kW of crankshaft work)
     than RUTH's plant idle (7 to 9 kW).
   So the plant's warm-up is of the measured order with the differences explained, not matched
   point for point. A second node (coolant leading the metal) and a cabin heater would close the
   two differences: open, section 8.

**Warm-up times now (FACT, runs at 10x; seconds of engine time).**

| Strategy | 20 to 88 degC at idle | -7 to 80 degC at idle | -7 to 80 before |
|---|---|---|---|
| A9L | 610 | 880 | 1240 |
| VET1 | 610 | 750 | 1350 |
| ANY1 | 520 | 620 | 1100 |
| FTE1 | 710 | 860 | (not read) |
| ANTI | 930 | 1150 | 2590 |
| RUTH | 1350 | 1480 | 2050 |

RUTH is the slowest because it burns the least: 9 to 10 kg/h of air through most of its warm-up
(its cold idle retards the spark instead of opening the valve), against 20 to 35 on the V8. The
owner's estimate for a Cosworth YB (about 10 minutes to 88 degC) is beside ANTI's 15.5 minutes
here; before it was 32.

## 4. The decel cut to neutral (case C of r7-decel-stall.md), re-run

FACT (run; the repro of that note, 25 ms reads after `gear N` at 15.5 mph, 1218 rpm, 92 degC):

| t (s) | rpm | plant torque N m | lambda (banks) | Rc3 | R77 |
|---|---|---|---|---|---|
| 0.025 | 1171 | -31.4 | cut | C2 | 4885 |
| 0.125 | 986 | -30.3 | cut | C2 | 4294 |
| 0.175 | 897 | -29.7 | cut | C2 | 3714 |
| 0.250 | 766 | -28.8 | cut | 40 | 3395 |
| 0.300 | 698 | -18.9 | 3.70, 3.67 | 40 | 3395 |
| 0.350 | 657 | -8.5 | 1.95, 1.93 | 40 | 2894 |
| 0.400 | 644 | -0.9 | 1.95, 1.35 | 40 | 2661 |
| 0.500 | 673 | 5.5 | 1.38, 1.36 | 40 | 2580 |
| 1.000 | 919 | 4.9 | 0.98, 0.97 | 40 | 3608 |
| 1.300 | 961 | 0.4 | 0.92, 0.93 | 40 | 3829 |

The lowest speed is **644 rpm at 0.40 s** (it was about 420 rpm at 0.45 s), and the engine is
back at 960 rpm by 1.3 s.

**The dip explained.** It is the fall rate times the time with no torque:

- The fall: -31 N m on 0.16 kg m2 is 194 rad/s2, 1850 rpm/s (it was -39 N m, 2100 rpm/s, with the
  old friction line). Of the 31 N m, 15 is the Duratec's rubbing friction (0.74 bar at 1170 rpm) and 16.5 the pumping
  loss at 19 kPa.
- The module's part (FACT, `r7-decel-stall.md` section 2, unchanged): the cut ends when R77 is at
  or below 4200 (1050 rpm); the plant passes 1050 rpm at about 0.09 s, R77 is recomputed once a
  background loop and first reads below the limit at 0.175 s (3714), and Rc3 bit 7 clears at
  0.25 s: 0.16 s, about 300 rpm of fall.
- The engine's part: the first fuelled charges burn from 0.275 s, lean while the port film
  refills (lambda 3.7, then 1.9: past the misfire limit; 1.35 by 0.4 s), and the torque turns
  positive at 0.41 s: another 0.16 s, in which partial torque holds the fall to about 120 rpm.

So the dip's depth is set by the loss over the inertia. The loss is now the engine file's; the
inertia is still the PLACEHOLDER 0.16 kg m2 (section 5), so the 644 rpm is a figure of this
plant, not of a Mondeo: with twice the inertia the same sequence would dip about half as far.

## 5. (c) Rotating inertia: no source found

Searched 2026-11-28 and 2026-11-29: flywheel weights for the Contour / Mondeo 2.5 (sellers of
aluminium flywheels give "40-60 percent lighter than stock" and no stock figure; the LuK listing
found is the later car's dual-mass flywheel, 12.6 kg, not this engine's); measured engine
inertias (a paper with a table of them, Ubysz, "Problems of rotational mass in passenger
vehicles", was found but its host answered HTTP 503; a forum figure of 0.1-0.2 kg m2 for a
light-duty car engine is unsourced). No part's mass with its dimensions, and no logged neutral
run-down, was found for any of the seven engines.

So every engine file's inertia keeps its label: the Duratec's 0.16 and the 5.0's and 4.6's 0.25
are PLACEHOLDER, the others UNKNOWN (the plant's 0.25 stand-in). What would set one: the
flywheel's and clutch cover's masses and diameters with the crank's, or a logged run-down in
neutral with the fuel cut (the loss of section 2 over the measured fall).

## 6. (d) The misfire limit

The plant gives no torque past lambda 1.6 (`mixture_efficiency`), and falls as the square from
its best at 0.9 (0.70 of best at 1.4, 0.41 at 1.6). Sources found (search summaries of
2026-11-28; the patents' pages were not fetched in full):

- US patent 4,406,254: the combustion of homogeneous mixtures in spark-ignited engines
  "deteriorates to unacceptable levels because of slow and erratic burning for mixtures leaner
  than about 0.7 to 0.8 equivalence ratio": lambda 1.25 to 1.43, where stable running ends.
- Quader (SAE 741055, 760760) and Shiomoto, Sawyer and Kelly (SAE 780235, OSTI 6653175): the lean
  misfire limit is where cycle-to-cycle variation rises sharply; it moves with mixture
  homogeneity, dilution and charge temperature. Their abstracts give no number.
- The lean flammability limit of gasoline in air is near an equivalence ratio of 0.6, lambda 1.7
  (handbook value, recalled).

So 1.6 lies between where running turns erratic (1.25-1.43, which the plant's falling curve
stands in for) and the flammability limit (1.7): it stays INFERENCE, now bounded. A limit that
moves with residual gas and charge temperature, as the papers describe, is the model that would
replace it (engine-physics EP4).

## 7. Tests re-pinned

| Test | Was | Now | Why |
|---|---|---|---|
| `tfi_golden` both traces | 1346 / 1344 / 1345 edges and their hashes | 1347 / 1346 / 1346 (and 1356 / 1354 / 1355 from t = 0) | the 5.0's own friction moves the crank's run-up and the instant it catches |
| `engine_natural::natural_breathing_is_pinned` | A9L 0x84cf..., ANY1 0xc078..., VET1 0x0b0e... | 0x8ba0..., 0xbc95..., 0xa895... | the heat balance and thermal lump move every run's coolant; the 5.0's friction moves A9L's speed |
| `ledger_gufb` goldens (`a9l-config.txt`, `a9l-readings.txt`) | heat capacity 70000, no friction field; ECT 196 degF, MAF 481, pulse 15.79 ms | 139051 J/K and the Chen-Flynn set; 194 degF, 483, 15.63 ms | the new config fields; the coolant and the loss at the read point |
| `engine_any1::any1_desired_idle_is_the_roms` | Dsdrpm 99 at cold-start L11 | 98 | the coolant is warmer 5 s after a -7 degC start, so the ROM's coolant adder is a count lower |
| `engine_anti::routines_anti_cold_start` | 5 passed | 4 passed, L16 fails (lambda 0.94) | the coolant reaches 80 degC at 115 s, ahead of ANTI's loop (210 s); 3 s after the loop closes the mixture is still coming in from 0.90 (0.99 at 6 s) |
| `routines_a9l::highway` | every check passes | L23 fails (lambda 0.945) | the check falls 58 s after the start, before A9L's loop closes at 60 s; it reads the open-loop 0.94. Before it read 0.950, the bound itself |
| `routines_a9l::routines_run_back_to_back` (koer after the stopped test) | koer passes | L9 and L17 fail | A9L enters the engine-running test at about 170 degF; the coolant now gets there inside the stopped first part, and A9L starts no second test in the same key-on |

Two of these are built-in routines whose check is a fixed wait, not a wait for the state it
reads (`cold-start.routine` L15 `wait 3`, `highway.routine` L20 `wait 30`); the routines are the
other step's and were not changed. `eec_v_plant::ruth_fires_the_spark_it_commands` failed once in
the first run after the change (its idle read compares the commanded word with the last firing at
one instant, while RUTH's idle spark was moving: commanded 27.5, fired 27.81) and passed in the
three runs since; its read is a sampling race at that instant and is left as it was.

RUTH's own tests (`ruth.rs`, `ruth_obd.rs`, `ruth_pats.rs`) did not move, the decel-cut recovery
among them.

## 8. Open

1. `a` for the 4.0, 3.8 SC, YB and 4.6: fit each from its strategy's traced idle air, as the
   5.0's was; until then they run the old line (labelled in `EngineConfig::fmep_bar`).
2. The Duratec's `a` = 0.45 is a prototype value; RUTH's own expected idle air would fit it.
3. The thermal lump is one node and the car has no heater: the first minutes read slow against
   the measured curve and the last fast (section 3).
4. Coolant and oil fills marked PLACEHOLDER in six engine files; the 4.0's and the BOA's masses.
5. Inertia for every engine (section 5).
6. The radiator's law (150 + 0.15 rpm + 15 km/h W/K, 3 % past a shut thermostat) is unsourced.
7. The BOB engine file (added by the BOB step) has no `[thermal]` yet and runs the 70 kJ/K
   stand-in.
