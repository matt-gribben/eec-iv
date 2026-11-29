# R12: the Duratec 25's cam phase, and every strategy's injector-close angle

2026-11-29, RUTH full build step R12 (`emulator/docs/plans/ruth-full-build.md`). Labels: FACT =
code, a run or a fetched document; INFERENCE = reasoned, with what would confirm it; UNKNOWN.

## 1. Hardware evidence for the cam phase: none found (UNKNOWN stays)

Wanted (`r7-decel-stall.md` section 3.2): a scope trace of a running Duratec 25's cam and crank
signals, or the manual's drawing of the cam sensor and its target against cylinder 1. Public,
freely downloadable sources only.

**What was found (FACT, fetched 2026-11-28).** The 1997 Mondeo workshop manual, 303-14
Electronic Engine Controls, description and operation
(https://workshop-manuals.com/ford/mondeo_1997_08.1996-09.2000/mechanical_repairs/3_powertrain/303_engine/303-14_electronic_engine_controls/description_and_operation/electronic_engine_controls/):

- "The camshaft position sensor is an inductive pulse generator which scans a reference cam on
  the camshaft." It "sends an alternating voltage signal to the powertrain control module"
  "from which the position of number one cylinder is calculated."
- "The signal from the camshaft position sensor is required only during starting." "When the
  engine is running, the profile ignition pick-up (PIP) signal is used" "to sequentially control
  the fuel injectors."
- "The crankshaft position sensor is an inductive pulse generator which scans 36-1 cast
  protrusions on the flywheel." "Minus one means that one of the cast protrusions is missing and
  this gap is located at 90° before top dead centre."

The page gives no angle for the cam sensor's reference cam and has no drawing of it. The 2001
Mondeo manual's page for the 2.5 Duratec-VE (303-14C) lists the two sensors in its component
illustration with no description.

**What agrees with RUTH's code.** That the cam signal is needed only to find cylinder 1 at the
start, and that fuel then runs from the PIP, is how RUTH uses it: it sets its PIP counter Rcc
from the cam level (6 on one, 3 on the other, 0:27E5-0:283F) and then counts PIPs (FACT, code;
`r7-decel-stall.md` section 3.2). The manual does not say which level belongs to which
revolution, which is the one thing the phase needs.

**Searched without result (2026-11-28 and 2026-11-29).** Scope captures of a Contour, Mystique,
Cougar or Mondeo 2.5 V6 cam and crank (the iATN waveform library's entries are for other Ford
engines; its Probe GT 2.5 entry is the Mazda engine with its sensors in the distributor);
stand-alone ECU set-ups (a Link ECU forum thread, "trigger scope duratec v6", refuses a fetch,
HTTP 403; its search summary is about a 3.0 with a weak cam signal and gives the crank gap as
about 70 degrees before TDC, no cam angle; other threads are the four-cylinder Duratec, one cam
tooth "50 degree ATDC cyl 1", a different engine); Ford's PC/ED and OBD summaries (no page
found with this engine's cam signal against the crank).

**A lead for another engine, not this one.** For the 4.0 OHV's cam synchroniser, a forum quotes (search summary of https://www.explorerforum.com/forums/posts/3760679/, not fetched)
Ford's setting as "the Rising Edge of the CMP at 26 degrees ATDC" of cylinder 1 (and another
post gives 26 before; the wording is unresolved). The 4.0's engine file takes the plant's 20
degrees; that file's own trace is not this step's.

**Result.** The Duratec's `cid_rise` 380 stays INFERENCE (strong), resting on RUTH's calibrated
injection angle, as the engine file says. No CONFLICT: nothing found contradicts it, and nothing
found confirms it. What would settle it is unchanged: a two-channel scope trace of the cam and
crank sensors on a running engine with cylinder 1's TDC marked, or the sensor's and the
reference cam's drawing.

The manual's crank figure is a second open item it raises: the gap 90 degrees before TDC, where
the plant's EDIS stage takes 60 (`gap_btdc`, labelled FACT from the EDIS sources). On RUTH the
stage is inside the module (`ignition-hardware.md`) and, INFERENCE, the PIP the processor sees is made from
the wheel by the module's own input stage, so the ROM does not see the gap; the difference is
recorded in `README.md` (the BOB section's crank-wheel CONFLICT) and is not settled here.

## 2. Injector-close angles, every engine-plant strategy

The earlier check (`fte1-cold-start-v4r.md`, and RUTH's in `r7-decel-stall.md`) read each
strategy in its cold-start window. Re-read here warm, at two steady points.

**Method (FACT, runs).** The plant now reports where each cylinder's latest injection ended
(`inj_close_deg` in the engine status: `EngineOutputs::inj_close_deg`): the crank angle at the
injector pin's falling edge, as degrees before that cylinder's intake bottom dead centre, where
the plant's port model draws the charge. 0 to 720; a pulse that ends as the charge is drawn
reads near 0 or 720, and a larger number is an earlier end. Each strategy on its own engine:
start at 88 degC, idle 150 s (closed loop), twelve reads 0.37 s apart; then the dyno at 2000 rpm
and 10 % throttle for 40 s, twelve reads. The mean over cylinders and reads, with the range.

| Strategy (engine) | Warm idle | Warm cruise, 2000 rpm | Cold-start figure before |
|---|---|---|---|
| A9L (5.0, sequential) | 188 (188-189) at 673 rpm, 26 kPa | 169 (167-171) at 48 kPa | 185 |
| VET1 (4.0, sequential) | 238 (237-239) at 798 rpm, 27 kPa | 239 (236-241) at 38 kPa | 235 |
| FTE1 (4.6, sequential) | 205 (204-205) at 801 rpm, 30 kPa | 207 (204-209) at 56 kPa | 207 |
| RUTH (2.5 V6, sequential) | 388 (388-389) at 732 rpm, 31 kPa | 264 (264-264) at 63 kPa | 178 (the uncalibrated 0 of its first 75 s) |
| ANTI (2.0 turbo, sequential) | 339 (339-339) at 867 rpm, 29 kPa | 338 (333-341) at 65 kPa | 333 |
| T4J1 (3.8 SC, sequential) | 158 (157-158) at 709 rpm, 27 kPa | 259 (257-261) at 47 kPa | 153 |
| ANY1 (4.0, bank fire) | no one angle: each bank's pulse, once a revolution, ends 57, 297 and 537 or 176, 416 and 656 before its three cylinders' intakes | the same pattern, 19, 259 and 499 or 138, 378 and 618 | not sequential |

Every run idled and cruised at lambda 0.99 to 1.01, none stalled.

**What the table says.**

- Every sequential strategy ends its pulse on a closed intake valve, 158 to 388 degrees before
  the intake BDC, warm, at both points. None ends on the open valve or on the compression stroke.
- RUTH's two calibrated angles land where `r7-decel-stall.md` section 3.2 reasoned they would with
  `cid_rise` 380: the part-throttle angle (276 degrees, 1:2BE4) ends 264 before intake BDC, and
  the warm closed-throttle angle (152 degrees, 1:2604, after 75 s) ends 388 before, on the
  expansion stroke of the same cylinder. The earlier 178 was the by-product angle of its first
  75 s, not a calibrated one, as that note found.
- A9L, VET1, FTE1 and ANTI hold their cold-start figures within 6 degrees at a warm idle. T4J1
  holds its idle figure (158 against 153) and ends 100 degrees earlier at the cruise (259): its
  angle is scheduled against speed or load, which the cold-start check could not show.
- A9L moves the other way, 19 degrees later at the cruise (169).

The plant's convention for the cam phase of each engine is the engine file's `cid_rise` (20 by
default; 380 for the Duratec and the 4.6). The angles above are in that convention: for an
engine whose module takes the cam's level for its cylinder count, the other choice would move
every figure by 360.
