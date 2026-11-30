# RUTH on BOB B4: stock RUTH on the Cosworth 2.9 24v BOB, run as an owner and a dyno operator would

2026-11-29, branch `claude/affectionate-albattani-xd77hv`, step B4 of
`emulator/docs/plans/ruth-on-bob.md`. Labels as the other notes: FACT = code bytes, a run or a
fetched document; INFERENCE = reasoned, with what would confirm it; UNKNOWN; PLACEHOLDER = a
stand-in value, tracked. Symptoms Y1-Y8 are those of `b0-bob-swap-evidence.md` section 3.
Addresses are `bank:addr` in `research/09-calibrations/ATAFF/roms/RUTH.bin`.

Nothing here writes RUTH's memory or holds a plant input. The runs use the image as it is, on
the engine plant, through `eec-bench` and its `plant_files` command (B3), and read what a
datalogger reads: the engine's measured state, RUTH's own readings, the adaptive cells
(words 0x0890 and 0x0892) and the stored codes.

## 1. What was run

Three engines, each in its car:

| Run set | Engine file | Car file |
|---|---|---|
| Duratec | `ford-duratec-2.5-24v-v6` (the ledger's own link) | `mondeo-2.5-v6-mtx75-1997` (the ledger's own link) |
| BOB | `ford-cosworth-bob-2.9-24v`: the BOB as built, its VIS with no position switch | `ford-scorpio-24v-mt75-1995` |
| BOB + switch | `ford-cosworth-bob-2.9-24v-vis-switch`: the same engine with the position switch the swaps fitted to the VIS (Y4) | `ford-scorpio-24v-mt75-1995` |

The files as of this step:

- **BOB `[thermal]`**: the BOA file's, PLACEHOLDER (the same block family). The heavier mass, against
  the Duratec's, is why the BOB's loop closes at a lower coolant temperature in the cold run
  (39 degC against 61 degC in the earlier run without `[thermal]`).
- **BOB VIS**: `runner_kind = "VIS"` (FACT: S-FS-VIS, S-FS24V; no position switch in the parts the
  Scorpio manual lists, S-WSM95-IDX). Travel 0.5 s, PLACEHOLDER. With no switch the plant leaves
  RUTH's runner input at the open line's level (`r9-inputs.md` section 1).
- **The switch variant**: rest 3.3 V and moved 0.8 V, PLACEHOLDER levels inside RUTH's two
  windows (FACT, 8:EFEF; `r9-inputs.md` section 1). A working swap's switch has to sit inside
  them.
- **BOB injector**: 2.393 g/s, PLACEHOLDER within 2.29-2.62 g/s (section 4).
- **Scorpio `[ac]` and `[steering]`**: the Mondeo file's figures, PLACEHOLDER, so that the A/C and
  steering steps have a car to act on.

What each run did:

- **Scenarios** (harness `run.py`, kept in the session scratchpad, not in the repo; each is a
  routine through `eec-bench`):
  - hot idle 60 s and 300 s from 88 degC;
  - a cold start at -7 degC, read at 5 s and 30 s and once the loop has closed;
  - a drive through the gears to a top-gear cruise, read at 60 s and 180 s;
  - a WOT pull in second to the rated speed and then to the limiter;
  - WOT on the dyno at 2000-6000 rpm, 5 s settled at each speed.
- **Every built-in routine** on each engine, then the stored codes.
- **A key cycle** after 300 s of warm idle, to see the learned cells survive.

## 2. Results

### 2.1 Idle, cruise, cold start, key cycle

| | Duratec | BOB | BOB + switch |
|---|---|---|---|
| hot idle 60 s: rpm, lambda (lambse) | 732, 0.88 (0.985) | 730, 0.97 (0.98) | as BOB |
| hot idle 300 s: rpm, lambda, spark | 751, 0.99, 4.8 deg | 748, 1.00, 8.3 deg | as BOB |
| adaptive cells at 300 s (256 = none) | 244, 244 (leaning) | 265, 265 (enriching 3.5 %) | as BOB |
| cruise 180 s: rpm, lambda, load, spark | 3446, 0.98-1.00, 0.46, 21.7 deg | 3160, 0.99, 0.54, 19.4 deg | as BOB |
| adaptive cells at the end of cruise | 255 | 271 (enriching 6 %) | as BOB |
| cold start -7 degC at 5 s: rpm, lambda (lambse) | 1577, 0.54 (0.56) | 1345, 0.61 (0.56) | as BOB |
| loop closed: ECT | 18.6 degC (no `[thermal]` change) | 38.9 degC, lambse still 0.93 | as BOB |
| key cycle: cells before and after | 244 and 244 | 265 and 265 | 265 and 265 |
| stored codes after these | none | none | none |

The cells kept across the key cycle on every engine (FACT, runs: RUTH keeps them in keep-alive
memory). Twenty seconds after the restart all three idle at about lambda 0.91-0.92 against
lambse 0.94. That is RUTH's after-start enrichment, the same on its own engine.

### 2.2 WOT and the limiter

| | Duratec | BOB | BOB + switch |
|---|---|---|---|
| rated speed reached (WOT pull, second gear) | 6251 rpm | 6005 rpm | 6004 rpm |
| limiter | fuel cut at 6900 rpm | fuel cut at 6900 rpm | fuel cut at 6900 rpm |
| dyno WOT at 2000 / 3000 / 4000 / 5000 / 6000 rpm: spark, deg | 5.5 / 7.8 / 21.7 / 22.8 / 28.3 | 4.8 / 8.0 / **10.6 / 13.6 / 18.6** | 4.8 / 8.0 / 20.5 / 22.8 / 27.8 |
| dyno WOT torque, N m | 123 / 129 / 161 / 155 / 146 | 137 / 149 / **156 / 160 / 164** | 137 / 149 / 183 / 178 / 170 |
| dyno WOT lambda, against lambse 0.77 / 0.79 / 0.83 | 0.75 / 0.75 / 0.81 / 0.80 / 0.80 | 0.81 / 0.82 / 0.86 / 0.86 / 0.86 | as BOB |
| RUTH's load at WOT | 0.75-0.77 | 0.85-0.86 | 0.85-0.86 |
| injector pulse at 6000 rpm WOT (duty of the 20 ms cycle) | 12.9 ms (64 %) | 14.5 ms (72 %) | 14.5 ms (72 %) |
| stored codes after WOT or the dyno | none | **P1519** intake runner stuck closed | none |

### 2.3 The built-in routines

All three engines pass these routines with no stored code, except as listed below:
- cold-start;
- cold-start-key;
- key-start;
- hot-restart;
- city-drive;
- edis-los;
- flood-clear;
- stall;
- dyno-sweep;
- scan-codes.

The exceptions:
- **P1519 on stock BOB.** On the stock BOB, dyno-sweep and wot-pull store P1519.
- **koeo and koer.** These fail the same way on all three. The RUTH tests expect this
  (`tests/ruth.rs`, koeo lines 7 and 8, koer lines 9 and 22): the routines wait for flash codes,
  which RUTH does not send. RUTH reports through the scan tool.
- **The stall back to idle.** **highway** (line 34: idle error -725 rpm) and **wot-pull** (line 26:
  stalled) fail on both BOB files. Both pass on the Duratec. Section 3.3.

## 3. Against the swap reports

### 3.1 Y1: it starts and runs

FACT (runs): unmodified RUTH starts, idles, drives through the gears, cruises and pulls to its
limiter on the BOB files. Two exceptions:
- the runner code of Y4;
- the stall back to idle of section 3.3, which no report mentions.

### 3.2 Y4: the VIS needs a position feedback, and what happens without it

FACT (runs):
- On stock BOB, RUTH commands the runners open at WOT above about 3275 rpm (its own table; the
  ledger's "Intake runner opening: TP threshold vs RPM"). It finds its runner input high where it
  expects it low, and stores **P1519**, intake runner stuck closed.
- With the swap's switch the code does not set.
- The code is not all of it: **without the switch RUTH runs 7-10 degrees less spark at WOT from
  4000 rpm** (10.6 / 13.6 / 18.6 deg at 4000 / 5000 / 6000 rpm, against 20.5 / 22.8 / 27.8). The
  torque is 156-164 N m against 170-183, 9-15 % down. The Duratec's spark there, 21.7 / 22.8 /
  28.3, matches the switched BOB.

So "to keep the ECU happy" (Y4) is worth about a tenth of the BOB's top-end torque on stock
RUTH.

INFERENCE: the spark comes from RUTH's runner fault path, not from its load tables. The spark
is the same on the two BOB files below 3275 rpm, and the loads are equal at every speed. The
ledger records a write of 0x80 to both runner spark weights 0x1653 and 0x1654 without a lookup
while the monitor state is 2 (8:EA1C-8:EA25). Which adders those weights scale (0:8C9F-0:8D26),
and whether the fault path also selects other spark, is B5's.

Where RUTH opens the runners (about 3275 rpm) and where the BOB's own module did (3200 rpm,
S-FS-VIS) differ by 75 rpm. The plant does not model the runners' effect on breathing (no VE per
runner state for either engine), so this gap shows nowhere in the torque yet.

### 3.3 Not in any report: the stall back to idle after a high-speed run

FACT (runs; `stall.py` at 0.5 s reads after a WOT pull, throttle shut, neutral, braking):

| | Duratec | BOB + switch |
|---|---|---|
| the engine falls from 6000 rpm at | about 2000 rpm/s, torque -27 to -36 N m | about 1600 rpm/s, torque -35 to -47 N m |
| decel fuel cut (lambda 4) seen at | 1453 rpm | 2058 and 1309 rpm |
| at the cut's end | dips to 785 rpm, catches, idles at 840 | 654 rpm at lambda 2.16 (first fuel), then stops |

RUTH ends its decel cut at 1050 rpm (1:348A = 4200 in rpm x 4, 9:755E-9:75B1). The first fuelled
charge comes a full cycle after the exit (`r7-decel-stall.md` section 2). On its own engine that
already left RUTH at 785 rpm. On the BOB it does not catch.

The BOB plant has more closed-throttle drag (-35 to -47 N m against -27 to -36) and its
inertia is UNKNOWN in its file, so it runs on the plant's 0.25 kg m2 stand-in
(`INERTIA_STAND_IN_KGM2`; the Duratec file gives 0.16).

**Experiment, not a fix** (the switch file edited for one run and restored): with an inertia of
0.18 kg m2, the BOA build's figure, the engine falls faster (2000 rpm/s) and stops sooner, at
318 rpm with first fuel at lambda 1.85. A smaller inertia makes it worse, so the stand-in does not
cause the stall.

Cause UNKNOWN. The swap reports never mention this stall, and Y1 ("runs and starts pretty well")
argues against it on the real car. Each lead names the trace that would settle it (B5):
- the BOB plant's closed-throttle drag: friction a = 0.50 bar (a prototype value), pumping at the
  BOB's 60 mm throttle bore (PLACEHOLDER) and its idle air path;
- the BOB's port film, copied from the BOA file;
- whether RUTH's cut exit or its dashpot or idle-air follow-up depends on a calibrated
  deceleration rate the larger engine breaks.

### 3.4 Y2 and Y5: the mixture

FACT (runs): at the injector figure in the file, RUTH runs **lean** of its command:
- WOT lambda 0.86 against 0.82, about 4.5 %;
- the adaptive cells enrich 3.5 % at idle and 6 % at cruise.

The report is "very slightly rich" (Y2). At the top of the injector range it is (section 4).

FACT, by arithmetic: RUTH's load at WOT is 0.85-0.86 on the BOB against 0.75-0.77 on its own
engine. RUTH divides the charge by its own standard air charge, 2544 cm3 (1:3004,
`r3-fuel-scaling.md`). The BOB's 2935 cm3 at its VE 0.88 against the Duratec's 2543 cm3 at 0.90
gives 1.13, and the runs give 1.12-1.13. Its fuel and spark therefore come from load cells above
any the Duratec reaches at the same throttle. That is the base-map error Y5 reports, in RUTH's
own terms. Which cells, and by how much, is B5 and B6.

### 3.5 Y3, Y6, Y7, Y8

- **Y3** (lean on two of three modules with the same image, a modified engine): not reproduced,
  and not expected from one image on one plant. The cells kept across a key cycle and learn
  3.5-6 % in five minutes. A module carried over from another engine with its learned cells
  would run off by that much until it relearned (INFERENCE).
- **Y6** (coolant reading): the BOB sensor's curve is UNKNOWN; the plant gives RUTH the Duratec
  file's sensor. Not run.
- **Y7** (traction control): out of scope.
- **Y8** (no wheel or timing problem): FACT, runs. Spark tracks RUTH's command at every point
  (plant spark against RUTH's within 0.25 deg), with the 60 degree wheel of B1.

## 4. The BOB injector: a range, and what decides it

Figures for the BOB's Bosch 0 280 155 609:
- 191.8 cc/min, the owner (2026-11-29), as the standard BOB injector;
- 201 cc/min, S-INJ-BOB, a search summary: weak;
- 210 cc/min, the owner: other sources.

No Bosch sheet was found. Bosch rate in g/min, so all three figures are conversions or flow tests.

The basis for comparing them, FACT (sources) and INFERENCE (arithmetic):
- **RUTH's own slope.** The ROM gives 20.24 lb/h = 2.5505 g/s (1:32AA).
- **RUTH's own injector.** The Duratec's 0 280 155 771 is listed at 183 cc/min = 137 g/min at 3
  bar. At the 2.5 V6's 3.79 bar across the injector that is 2.57 g/s, within 0.6 % of the slope
  (the Duratec file, S-INJ, S-PCED99).
- **Same basis, so no density assumption.** The BOB figures are therefore compared against that
  injector, both at 3 bar: 191.8 / 183 x 137 g/min = 143.6 g/min.
- **The BOB's pressure.** The BOB's own rail and plenum-referenced regulator stay on the engine in
  a swap. The pressure across its injectors is Cosworth's BOA figure, 2.75-3.0 bar with the vacuum
  pipe off, and a Ford dealer read 3 bar from his book. No BOB figure is documented (S-FSF-FRP, a
  forum thread: weak). The file takes 3.0 bar, so no pressure factor: **2.393 g/s**.

| Figure | g/s at 3.0 bar | Against RUTH's slope |
|---|---|---|
| 191.8 cc/min at 2.75 bar | 2.29 | -10 % |
| 191.8 cc/min (the file) | 2.393 | -6.2 % |
| 201 cc/min | 2.51 | -1.7 % |
| 210 cc/min | 2.62 | +2.7 % |

**Experiment, not a fix:** the switch file was run once with 2.62 g/s (210 cc/min) and restored.
- WOT lambda: 0.74 / 0.75 / 0.79 / 0.78 / 0.78 against 0.77 / 0.79 / 0.83, about 4.5 % rich.
- Idle cells: 242 (leaning 5.5 %).
- Torque: the same within 2 %.

So the sign of Y2 hangs on the injector figure and the BOB's rail pressure. "Very slightly rich"
fits the 201-210 cc/min figures, not 191.8. Both stay open:
- a flow sheet or a flow test of a 0 280 155 609;
- the BOB's own regulator figure (Ford or Cosworth, not a forum).

Either would settle it.

## 5. For B5

1. **The runner fault's spark.** Trace the path that drops the WOT spark when P1519 is set
   (8:E98F task, 0x1653 and 0x1654 at 8:EA1C-8:EA25, the adders at 0:8C9F-0:8D26).
2. **The stall back to idle.** Trace RUTH's cut exit, dashpot and idle-air follow-up against the
   BOB plant's closed-throttle drag and port film, before any plant value changes (section 3.3).
3. **The load-indexed tables the BOB reaches.** Which fuel, spark and runner cells it sits in at
   load 0.85, against the Duratec's 0.77 (section 3.4).
4. **The injector and rail pressure** of section 4 (sources, not a trace).
5. **The ECT sensor curve** (Y6).

## 6. Revisited 2026-11-29: torque against Ford's own curve

> **Update 2026-12-01:** the BOB files' injector flow is now the BOB's own module's figure, EXIT's slope of 2.629 g/s (it was a 2.393 g/s placeholder; `research/05-hardware-io/abar0-definition/README.md` section 13). RUTH meters for its Duratec injectors, so on the BOB it now runs lambda 0.77-0.80 at full throttle (0.85-0.88 below) and makes 95.7 % of Ford's curve at 1000 rpm and 97.8-98.7 % from 4000 rpm with the switch (`tests/plant_files.rs`). The fitted efficiency curve is unchanged: it is the engine at the burn's best mixture.

Section 2.2's torque figures were taken while the plant ran the BOB on its stand-in spark line
and one torque per gram: the closed-cycle reader refused the BOB file for its UNKNOWN
`friction.inertia`, a key the closed cycle does not use (FACT, `PlantDef::torque_model` gave
"cannot read this file (friction.inertia)"). The reader now takes the inertia as optional, so
the BOB, and the BOA, get their torque map (FACT, run).

**Ford's curve** (FACT, graph reading): the December 1994 Scorpio brochure's torque graph for
the 2.9i 24V, reproduced at fordscorpio.co.uk (`images/pow24v.jpg`): 198 N m at 1000 rpm,
212 at 1500, 219.7 at 2000, 261.5 at 3000, the change-over dip to 253 at 3500, 275 at 4000,
the peak 280 at 4300, 276 at 4550, 258.5 at 5000, 247 at 5500, 241.5 at 6000 and 226 at 6250
rpm. The power trace agrees (151.7 kW at 6000 rpm). It is now the engine file's
`ratings.curve`.

**The breathing** (INFERENCE): the file's single efficiency of 0.88 gave RUTH 229 N m at 4250
rpm, 20 % short. The file now carries an efficiency curve fitted to Ford's curve through the
plant's own model at the engine's best-torque spark (RUTH's spark loss divided out), as the
Duratec's was fitted to its published torque. Peak 1.004 of a standard-air cylinder at 4300
rpm, against the Duratec's 0.954; the BOB's 12.0 bar at its peak against the Duratec's 11.1.
Ford's 3.0 Duratec of the same layout and size (Mondeo ST220, 2967 cm3) is rated 280 N m,
11.9 bar: the BOB sits with it, not with the 2.5. A torque test against the brochure is a
regression guard; the friction it carries (a = 0.50 bar) is still the prototype's.

**What the runs measure beyond the fit** (FACT, runs; `tests/plant_files.rs`
`ruth_on_the_bob_makes_fords_curve_with_the_runner_switch`, dyno hold, full throttle, warm,
25 degC):

| rpm | Ford | RUTH, switched | RUTH, stock BOB |
|---|---|---|---|
| 1000 | 198 | 191.6 at -0.8 deg | as switched |
| 2000 | 219.7 | 214.7 at 7.0 deg | as switched |
| 3000 | 261.5 | 257.7 at 10.5 deg | as switched |
| 3500 | 253 | 250.2 at 24.1 deg | 250.5 at 13.1 deg |
| 4000 | 275 | 273.7 at 22.3 deg | 271.3 at 12.8 deg |
| 4300 | 280 | 279.4 at 21.6 deg | 274.8 at 11.9 deg |
| 5000 | 258.5 | 257.7 at 24.2 deg | 255.1 at 15.5 deg |
| 6000 | 241.5 | 239.0 at 28.6 deg | 239.7 at 19.8 deg |

- Below 3500 rpm RUTH's Duratec spark is short of the BOB's best torque, 1.1-3.2 % under
  Ford's curve. From 4000 rpm, with the switch, it is within 1.5 %.
- **Correction to section 3.2:** without the switch RUTH's runner fault path still runs 9-11
  degrees less spark, but on the torque map that costs 1-2.5 % from 4000 rpm (4.6 N m at the
  peak) and nothing by 6000 rpm, not the 9-15 % the stand-in spark line gave. P1519 is still
  stored (section 3.2); the switch is still what keeps the module's runner monitor content.
  The torque map's spark curve is the closed-cycle model's own (its MBT and the loss either
  side), so this cost is as good as that model; a measured spark sweep on a BOB would test it.
