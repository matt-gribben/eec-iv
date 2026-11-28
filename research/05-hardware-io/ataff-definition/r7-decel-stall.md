# RUTH (ATAFF) R7: the stall after the decel fuel cut, traced

2026-11-28, branch `claude/affectionate-albattani-xd77hv`, RUTH full build step R7
(`emulator/docs/plans/ruth-full-build.md`). Labels as the other notes: FACT = code bytes, a run or a
fetched document; INFERENCE = reasoned, with what would confirm it; UNKNOWN. Addresses are
`bank:addr` in `research/09-calibrations/ATAFF/roms/RUTH.bin`. An independent second review of the
trace (a separate agent given the runs and the code, not this note's conclusions) agreed on
sections 2 and 3.1 and raised the plant items of section 6; where it differed is said there.

## 1. The symptom

With the engine at 88 °C, coasting in third with the throttle shut (the decel fuel cut on), then
the clutch in and the gear lever in neutral at about 15 mph (1200 rpm), the plant engine stalled.
The built-in routines city-drive, highway and wot-pull stalled the same way after a cut. A Mondeo
driven like this does not stall. The repro: the routine `ambient 20; warmup 1; engine-temp 88;
start; wait 5; gear 1; throttle 25 over 1; wait until mph >= 12; gear 2; throttle 30; wait until
mph >= 25; gear 3; throttle 15; wait 8; throttle 0; wait until mph < 15.5; gear N`, then 25 ms or
5 ms reads.

## 2. The timeline after `gear N` (FACT, runs; plant as it was)

- The cut is Rc3 (0x00C3) bit 7 and, through the torque controller, source 6 (0x079A) with all six
  injectors off (count 0x0782 = 0, mask 0x0780 = 0x3F). It ends when R77 (0x0176, rpm x 4) is at
  or below 1:348A = 4200 (1050 rpm), 9:755E-9:75B1.
- R77 is recomputed once a background loop (about 66 ms at idle; 0x0266 = 65/1024 s). The plant
  passed 1050 rpm at about t = 0.07 s; R77 read 4248, 48 counts above the limit, at 0.085 s, so the
  exit waited a pass: mask and source cleared at 0.155-0.17 s with R77 = 3687 (922 rpm) and the plant
  at 810-855 rpm. Rc3 bit 7 cleared at 0.22 s. This is RUTH's code and timing (the loop time rests on
  the emulator's instruction timing and the 18 MHz clock, INFERENCE).
- RUTH's puddle model holds its puddle at the equilibrium through the cut (8:5995: 1:27AD / 128 x
  0x13B2 = equilibrium), so it adds no refill fuel at the exit. The first-pulse advance after a cut
  (0:3D99-0:3DB2, 2 x 0x03CE earlier) adds nothing: 0x03CE read 0 throughout (the second review:
  1:27B4 = 0 scales it out at 8:5A27, INFERENCE, 8:5B93 not followed).
- The first pulse came at about 0.19 s. Every first pulse began 16-23 ms (55-70 crank degrees)
  after its own port's intake draw (a temporary print in the plant's port code, removed), so it
  waited a whole cycle: the first fuelled charge was drawn at about 0.36-0.38 s, at 370-400 rpm.
- That charge held 0.0040 g of burning fuel against 0.0996 g of air (the air per charge had risen
  about 50 % as the speed fell), λ 1.71, past the plant's misfire limit of 1.6, and the engine
  stopped. Plant torque in the fall was about -39 N m, about 2100 rpm/s.

## 3. The injection angle and the cam phase

### 3.1 What 0x02C4 is (FACT, code and runs)

- Task 46 (8:58DA) calls 9:80AB unless R5F bit 7 (crank). 9:80AB forms the start angle 0x02C4 in
  1/64 crank degree (one cell count is 4 degrees), filters it (1:48D8 = 8) and writes 0x02D2 =
  (0x02C4 + 0x0280) in PIP periods x 256 (9:81D9-9:81F1). The +0x0280 is the PIP's 10 degrees. The
  scheduler starts each pulse at a PIP edge plus a fraction of the period (0:3D7E-0:3D95; per-bank
  slew 0:3873-0:3906, 0:3A3D-0:3A86), so 0x02C4 is a start angle from a TDC, later when larger.
- Three values, all read in runs:
  - **276 degrees** when R56 bit 6 is set (9:80B8 jumps to 9:80D6): table 1:2BE4, every cell 69, plus
    fn 1:2AE8(ECT), flat 0. This is the drive and the decel (R56 = 0xCC or 0x4C there). 0x02C4 = 17664.
  - **152 degrees** at closed throttle (R56 bit 6 clear) once Rc8, the seconds since the start, is at
    or above 1:260C = 75 (with the start coolant 0x02DF at or above 1:36EB = 75): 1:2604 = 0x26 = 38,
    and 1:2605 = 0 clears the adder. Run: 0x02C4 = 9728 at 90 s.
  - **0 degrees** at closed throttle in the first 75 s. 9:806D returns its answer by editing the carry
    (bit 3) of the PSW it pushed: R20 is the stack pointer (0x015A-0x015E in the run), `ldw R46,[R20]`
    then `an2b`/`orb R46,8` and `stw R46,[R20]` (9:8099-9:80A6), and `popp` restores it. That leaves
    the PSW word (0xE410, 0xE418) in R46, which 9:80B5 had loaded with the coolant adder. On the
    no-carry path the table cell goes to 9:81F7 with that R46: 69 + 0xE410 is negative and clips to 0
    (a positive word would clip to 180 counts, 720 degrees, the same angle). Run: register dumps at
    9:806D-9:81D5 (an experiment build), and 1:2BE4 looked up about 16 times a second while 0x02C4
    fell 17664, 204, 0.
- So the 0 degrees is not a calibrated angle: the calibration asks for 276 and 152. Whether the
  original module behaves the same depends only on the stacked PSW word's high byte (the interrupt
  mask), which with RUTH's mask has bit 7 set; INFERENCE that a real 8065 stacks it as the emulator
  does, since the code's own use of bit 3 as the carry needs that layout.

### 3.2 Which TDC (INFERENCE, strong)

RUTH sets its PIP counter Rcc to 6 on one cam level and to 3 on the other (0:27E5-0:283F), so the
cam signal's phase decides which crank revolution RUTH takes for cylinder 1's firing stroke. The
plant's convention put the rise 20 degrees after cylinder 1's compression TDC. Where the pulses
land (runs, the port print; degrees against the cylinder's own intake BDC):

| Case | Angle | cid_rise 20 | cid_rise 380 |
|---|---|---|---|
| Warm cruise, 3rd | 276 | starts at intake BDC, ends about 105 after it, on the compression stroke: about 620 before the next intake BDC | starts near the exhaust stroke's BDC, ends about 255 before intake BDC, 75 before the exhaust TDC: closed-valve injection |
| Warm idle, after 75 s | 152 | starts 37 before intake BDC, valve open | starts 143 after firing TDC, valve closed |
| Closed throttle, first 75 s | 0 | starts 10 before the exhaust TDC (178 before BDC at the close; the figure in `fte1-cold-start-v4r.md`) | starts 10 before firing TDC |

Reasons for 380:
1. RUTH's calibrated part-throttle angle then ends injection about 255 degrees before intake BDC,
   inside the range the plant's other Ford strategies give with their own conventions (A9L 185,
   VET1 235, T4J1 153, ANTI 333, FTE1 207; `fte1-cold-start-v4r.md`). With 20 it ends on the
   compression stroke, a cycle early, which no calibration would choose.
2. The sync default 0x5780 (350 degrees, 0:3A28) and the cap in the cut 0x5500 (340, 9:813E) then
   start the pulse at about intake valve opening (the second review's point).
3. The only angle that looked right with 20 is the 0 of section 3.1, which is a by-product of R46.
4. FTE1 had the same symptom for the same reason (a cycle of port lag, a warm tip-in at λ 1.70 and
   a stall), fixed by `cid_rise` 380 (`fte1-cold-start-v4r.md`).

What would confirm it: a scope trace of a running Duratec's cam and crank signals, or the manual's
drawing of the cam sensor and its target against cylinder 1. The engine file says so.

Experiment (labelled, not the method of any test): `cid_rise` 380 with the plant's general film,
case C still stalled; with the film of section 4 as well, it recovered (section 5).

## 4. The port film from RUTH's own model (INFERENCE, strong)

The engine file's film curves were the same general figures in every engine file (one inline-4 at
0.79 bar for 30-80 degC). The plant then held about 2.5 injections of film at 88 degC; a warm tip-in
at 2000 rpm went to λ 1.80 for about 0.5 s on the plant while RUTH's own model expected about 1.1.

RUTH's transient fuel (interrupt 0:35F7-0:3711, task 46 at 8:58DA) is an X-tau compensator: the
equilibrium puddle 0x13B2 from table 1:2840 and its multipliers (8:5AC5-8:5B3D), the puddle 0x1204
moving toward it at rates from 1:2890 / 1:28E0 (0x13C6 / 0x13C8, 0x13BE / 0x13C0, 8:5A50-8:5A78).
Measured on the plant's dyno (coolant held, `warmup 0`; speed held; throttle 10 to 40 degrees after
8 s; 20 ms reads), film = equilibrium / fuel per injection (0x0304), tau = the puddle's 63 % rise,
X = film / (tau in cycles) (FACT, runs):

| ECT | rpm | film (injections) | tau (s) | X |
|---|---|---|---|---|
| 35 | 1000 | 2.34 | 0.48 | 0.586 |
| 50 | 1000 / 2000 / 3000 | 2.46 / 2.31 / 2.47 | 0.68 / 0.66 / 0.62 | 0.433 |
| 65 | 1000 | 2.03 | 0.72 | 0.338 |
| 75 | 1000 | 1.65 | 0.74 | 0.267 |
| 88 | 1000 / 2000 / 3000 | 1.15 / 1.09 / 1.06 | 0.80 / 0.66 / 0.60 | 0.173 |
| 100 | 1000 | 0.86 | 0.62 | 0.166 |

- The film in injections barely moves with speed, which is what the plant's film law gives with
  tau held in cycles from 1000 rpm (`fuel_film_ref_rpm`). So the engine file takes v = 1 - X and
  tau at 1000 rpm from 35 to 100 degC.
- At and below 30 degC the general curves stay. RUTH's model has no unburned share (the plant's u),
  and at -20 and -7 degC its puddle steps at once (tau 0.12-0.14 s, one cycle), so its cold values
  are not the film alone.
- That a compensator calibrated for this engine equals its port film is the INFERENCE: an X-tau
  compensator is fitted to cancel the film it sees. A wall-film measurement on a Duratec 25 would
  confirm it.

## 5. Result (runs, repo tree)

- Case C: the exit as before (mask clear at 0.15 s, Rc3 bit 7 at 0.25 s); the first burning charge
  at about 0.3 s; the speed dips to about 420 rpm at 0.45 s with λ 2.1 then 1.5 while the cylinders
  come back, and recovers to 895 rpm by 1.25 s and a settled idle near 820.
- Built-in routines: city-drive 9/9, highway 4/4, dyno-sweep, hot-restart, stall, flood-clear and
  edis-los pass. Still failing, each for an earlier known reason: wot-pull's `airflow > 400` (a
  5.0 L threshold; 370 kg/h; since made per engine: `ve > 0.4`, RUTH reads 0.73 and passes), cold-start's `ect >= 80` at 120 s (49 °C; since traced, `r7-cold-start.md`: the routine's guard was the 5.0's own time),
  key-start and cold-start-key phases (no power-up or after-start phase on RUTH, `r4-profile.md`
  R4e), koeo and koer (RUTH's test runs on the bus, R10).

## 6. Open, not changed here

1. **The plant's running loss is one formula for every engine:** 0.97 + 0.15 x rpm/1000 bar plus
   1 - MAP ratio (`engine.rs`, the loss in the speed balance), about 39 N m in the fall. The
   engine files' Chen-Flynn friction entries are not read on this path; from them the second review
   estimated about 1.45 bar with pumping, about 29 N m. Reading the engine file's friction is
   generic plant work for every engine (the idle air and fuel balance of each strategy to re-check),
   so it is scheduled, not done here.
2. **Inertia** 0.16 kg m2 stays a PLACEHOLDER (no Duratec 25 flywheel, clutch or crank figure
   found). Experiments by the second review, with `cid_rise` 20: 0.22 still stalled, 0.30 dipped to
   700 rpm and recovered. Not a method; a logged neutral run-down or the parts' figures would set it.
3. The dip to about 420 rpm in case C is deep for a warm engine; items 1 and 2 bear on it.
4. The misfire limit λ 1.6 is the plant's INFERENCE; the first charges after the cut sit near it.
5. The cam sensor's place (section 3.2): hardware evidence wanted.
