# The 4.0 OHV engine behind ANY1: physical constants

Scope: the physical engine of strategy 58665f2f (ANY1, '93-94 Explorer/Ranger 4.0, EDIS-6), for
the EDIS E4 build (plan `emulator/docs/plans/evidence/edis-e4/build-plan.md`, D5 and step R2). The
definition file is `emulator/definitions/engines/ford-cologne-4.0-ohv-1993.toml` (schema
`engine/1`). This note records what was fetched, the conflicts, and the facts that belong to the
hardware or the strategy rather than to the engine file.

Labels, as in `engine-sim-a9l.md`:
- **FACT**: quoted from a fetched source that covers 1993-94, or agreed by several sources across
  the OHV's run (1990-2000).
- **INFERENCE**: deduced, or from a source for another year; the reason is given.
- **UNKNOWN**: no fetched source. Nothing below is from recall.

Fetched 2026-11-22. Source keys are the file's `[sources]`.

## 1. Which engine

- **FACT**: the 4.0 OHV pushrod V6 of the Cologne family. S-WIKI-COLOGNE: "The pushrod 4.0 L
  (4,000 cc; 244.1 cu in)", "1993-2000 Ford Ranger/Mazda B-Series", "1991-2000 Ford
  Explorer/Mazda Navajo". S-TRS-40: "found its way into the Ford Ranger in 1990", produced "until
  2000". CONFLICT, not affecting any value: S-WIKI-COLOGNE starts the Ranger at 1993, S-TRS-40 at
  1990.
- The SOHC 4.0 replaced the OHV after ANY1's years. S-F150HUB-40: "A single overhead camshaft
  variation of the engine replaced the original overhead valve (standard cam-in-block) design for
  the 2001 model year" (the Explorer had the SOHC earlier: S-FORD2000's 2000 sheet has an SOHC
  column). The same page's "The 4.0L V-6 was introduced for the 1997 model year in the Ford
  Explorer" conflicts with every other source and is wrong for the OHV.
- The id is `ford-cologne-4.0-ohv-1993`, as the plan proposed; the research supports that family.
- **FACT**: a 1994-specific source exists. workshop-manuals.com carries the 1994 Explorer 2WD
  V6-245 4.0L factory manual pages (S-WM94-*). They give the valve, cam-lift, rod and piston
  figures and the firing-order diagram, but print no bore, stroke or compression as text (the
  compression page's table is an image with only "PSI of lowest cylinder must be within 75% of
  highest" as text).
- **FACT**: S-FORD2000 is Ford's own MY2000 specification sheet ("2000 ENGINES, Gasoline Engine
  Specifications", New or Revised 10/11/99, pp. 8-10), with an OHV column. Where it alone gives a
  value, the file labels it INFERENCE for 1993-94.

## 2. Values in the definition file

| Field | Value | Label | Evidence |
|---|---|---|---|
| cylinders, bank angle | 6, 60° | FACT | S-WIKI-COLOGNE "a series of 60° cast iron block V6 engines produced by the Ford Motor Company from 1962 to 2011" (covers 1993-94); S-FORD2000 "60° Overhead Valve (OHV), V-6"; S-WM94-FO numbers 1-6; ANY1 PIPsC idx 6 (`09-calibrations/ignition-by-strategy.md:40`) |
| bore × stroke | 100.33 × 84.33 mm | FACT | S-WIKI-COLOGNE "100.33 mm × 84.33 mm (3.950 in × 3.320 in)"; S-FORD2000 "3.95 x 3.32"; S-TRS-40 "3.95 x 3.31 inches" (rounding); auto-data (1995-2003) and cararac "100 mm", "84 mm" (rounded). 100.33 mm is the nominal bore: S-WM94-PISTON's "Standard Piston Diameter ... 3.9524-3.9531" plus "Piston-To-Bore Clearance 0.0008-0.0019" give a finished bore of 3.9532-3.9550 in (calc; 100.41-100.46 mm), about 0.1 mm over nominal. With 100.43 mm the displacement is about 4008 cm³, still inside the 1 % check |
| displacement | 4000 cm³ | FACT | calc: π/4 × 10.033² × 8.433 × 6 = 4000.2 cm³, which agrees with S-WIKI-COLOGNE's "4,000 cc" and is 0.4 % under "245" cu in (4015 cm³, S-FORD2000). The 1 % check of the plan passes. auto-data's (1995-2003) "3958 cm3" is its rounded 100 × 84 |
| rod length | 146.05 mm | INFERENCE, CONFLICT | see §3 |
| compression | 9.0 | FACT | S-TRS-40 "9.0:1" (1990-2000 OHV); S-FORD2000 "Nominal 9.0" (OHV column; 9.7 for the SOHC); auto-data (1995-2003) "9:1". S-F150HUB-40's "9.0 : 1" row is not marked OHV, so it is not cited |
| firing order | 1-4-2-5-3-6 | FACT | S-FORD2000 "Firing Order 1-4-2-5-3-6"; S-TRS-40; S-REREV "the Ford 4.0L OHV firing order is 1-4-2-5-3-6" |
| bank of cylinder | 1,1,1,2,2,2 | FACT (grouping) | S-WM94-FO diagram, read from its image: 1, 2, 3 front to rear on one bank and 4, 5, 6 on the other; 1-3 sit right of the arrow (INFERENCE that the arrow marks the front). S-REREV: "cylinders 1 to 3 on the left, and cylinders 4 to 6 on the right, looking from the radiator towards the rear end of the engine", the viewer's left, so the same side |
| coil pairs | 1/5, 2/6, 3/4 | INFERENCE | S-WM94-FO coil pack (FACT, the terminal layout): terminals 5 6 4 down one side, 1 2 3 down the other. The diagram draws no coil boundaries, so the pairing is deduced: the terminals facing each other are the cylinders 360° apart in 1-4-2-5-3-6, and match `EngineGeometry::standard(6)` and the BOA hardware file's `coil_pairs`. Hardware, not in the engine file |
| valves | 2 per cylinder; heads 43.5 / 34.5 mm | FACT | Count, by several sources across the run: auto-data (1995-2003) "Number of valves per cylinder 2"; S-FORD2000 one intake and one exhaust valve column for the OHV; S-WM94-VALVE (1994) gives one intake and one exhaust valve specification but prints no count. Heads: S-WM94-VALVE "Intake Valve Head Diameter 43.5 mm (1.71 Inch)", "Exhaust Valve Head Diameter 34.5 mm (1.36 Inch)"; S-FORD2000 "1.7166", "1.36" |
| valve lift | 10.22 mm in and ex | FACT | S-WM94-CAM "Theoretical Intake Valve Lift @ Zero Lash 0.4024", the same for the exhaust (no unit printed; inches by size); calc 0.4024 × 25.4; S-FORD2000 ".405" |
| cam timing (IVO, IVC, EVO, EVC) | none | UNKNOWN | neither S-WM94-CAM page (page 2 holds only a torque) nor S-FORD2000 gives them |
| cam drive | chain | FACT | S-FORD2000 "Chain Drive"; the 1994 manual's chapter index (S-WM94-INDEX) lists "Timing Chain, Service and Repair" |
| aspiration | NA | INFERENCE | S-F150HUB-40 "Naturally aspirated", but that page covers 1997 on and its unmarked rows mix the OHV and SOHC (it gives the SOHC's aluminium head). No 1993-94 source states it. ANY1's ledger carries it as INFERENCE too |
| manifold volume, runner length | none | UNKNOWN | no source found |
| peak power | 160 hp at 4200 rpm | FACT | S-KBB-93 "160 @ 4200 RPM" (1993 Ranger); S-CARARAC "160 hp @ 4200 rpm" (1991-1994 Explorer); S-FORD2000 "160 @ 4200" (a representative 1999 rating: "typical and not precise for every model/engine calibration"). S-TRS-40: "typically 155hp is quoted as horsepower for 1990-1992 applications" |
| peak torque | 298.3 N·m at 2400 rpm | INFERENCE, CONFLICT | S-KBB-93 "220 @ 2400 rpm" (1993 Ranger; calc 220 × 1.35582). Others: S-CARARAC "305 Nm @ 2800 rpm" (1991-1994 Explorer, 225 lb ft); S-FORD2000 "225 @ 2750"; S-F150HUB-40 "225 lb-ft @ 2,400 rpm"; S-TRS-40 table "220 @ 2400 RPM" but text "225 ft·lb"; Consumer Guide 1993-97 Ranger "220" (no rpm). The year-specific Ranger figure is used; the Explorer may be rated apart |
| BMEP at peak torque | 9.37 bar | INFERENCE | calc: 4π × 298.3 / 4.0002e-3 / 1e5 (9.58 bar with 305 N·m) |
| redline / rev limit | none | UNKNOWN | no engine source; a rev limiter is the strategy's (R1) |
| idle speed | none | UNKNOWN as an engine figure | S-WM94-IDLE: "Curb and fast idle speeds are controlled by the Powertrain Control Module (PCM) and Idle Air Control (IAC) valve assembly", "The IAC valve and idle speed is not adjustable". The target is ANY1's own (R-trace: traced from the ROM, not sourced here). A 1997 SOHC manual's "Hot Idle 750 - 830 rpm" turned up in a search summary only and is another engine |
| octane | none | UNKNOWN | no 1993-94 source fetched |
| friction a, inertia | none | UNKNOWN | a is fitted per engine (the 5.0's 0.81 bar comes from its idle balance); S-XENG's example "A = 0.3 bar" is generic |
| friction b, c, d | 0.006, 0.05, 0.00085 | INFERENCE | S-XENG example values "B = 0.006", "C = 0.05 bar·s/m", "D = 85·10⁻⁵ bar·s²/m²" |
| `[model]` | burn_ref 62, Wiebe 5/2, heat_mult 0.6, knock_tau_mult 1.0 | INFERENCE | the loader refuses an UNKNOWN `[model]` field at parse, so the generic values of the other engine files stand, each saying it is not fitted to this engine |

`EngineDef::from_doc` refuses the file for exactly `cam.ivc_abdc`, `cam.evo_bbdc`,
`induction.manifold_volume`, `friction.a` and `friction.inertia`, each "UNKNOWN in the file"
(test `defs_files::the_4_0_ohv_engine_lacks_only_its_unsourced_fields`).

## 3. Rod length: the conflict

- S-WM94-ROD (1994): "Connecting Rod Length (Center-To-Center) ... 5.1386-5.1413", no unit (130.5
  mm if inches).
- S-FORD2000 (MY2000 OHV): "Length Center-to-Center (in.) 5.75" (146.05 mm), with "PISTONS ... Length
  (in.) 2.26" and pin "Diameter (in.) 0.947".
- A search summary of an Explorer forum post quoting the 2000 workshop manual gave "145.965-146.035
  mm" and an OHV piston compression height of "1.442"; the forum page itself returned 403, so this
  is not a fetched quote.
- Check (calc): deck height 225 mm (S-F150HUB-40 "8.858\" (225 mm)") − half stroke 42.17 mm − rod
  leaves the compression height. With 146.05 mm it is 36.8 mm (1.45 in), inside a 57.4 mm (2.26 in)
  piston with a 24.1 mm pin. With 130.5 mm it is 52.3 mm, which puts the pin centre 5.1 mm above
  the skirt of that piston, less than the pin's radius.
- Limits of the check. The 225 mm deck height is not marked OHV: S-F150HUB-40 marks its power and
  torque lines "(OHV)" and "(SOHC)" but not "Deck height", and the page centres on the later engine
  ("introduced for the 1997 model year in the Ford Explorer"; applications from 1997). The 2.26 in
  piston and 0.947 in pin are MY2000 figures, and S-FORD2000's first column does not show them
  OHV-only, since the sheet also leaves shared rows such as "Bore and Stroke 3.95 x 3.32" blank under
  SOHC. S-WM94-PISTON (1994, both pages) prints no compression height, and its "Piston Pin Bore
  Diameter 0.9450-0.9452" is under the MY2000 pin's 0.947, so no 1993-94 dimension ties the 1993-94
  piston to the MY2000 one. No 1993-94 source gives deck height, compression height or a rod length
  in stated inches.
- One 1994 figure bears on the deck stack: S-WM94-PISTON "Piston Height (above cyl block surface @
  TDC) 0.0015-00205" (printed so, no unit). It puts the crown about at the deck at TDC and adds
  about 0.04-0.52 mm to the compression height above (calc). It does not change the result.
- So the file carries 146.05 mm, labelled INFERENCE, with the CONFLICT and these limits in its
  `src`. It holds if the deck height is the OHV's and the 1993-94 piston is the MY2000 one. The 1994
  figure may be another engine's row; that is not established.

## 4. Facts outside the engine file

These are hardware or strategy facts. The plan keeps R2 to one engine file; the hardware file is
not written here.

| Fact | Value | Label | Evidence and consequence |
|---|---|---|---|
| Ignition | EDIS, SAW from the module | FACT | S-WM94 "SPOUT/SAW connector operation" page (1994): "The Spark Angle Word (SAW),or Spark Output (SPOUT) connector is used to open and close the circuit between the Powertrain Control Module (PCM)and the Ignition Control Module (ICM) for checking base timing"; S-FORD2000 (2000): "Electronic Distributorless Ignition System (EDIS)". URL: `https://workshop-manuals.com/ford/explorer_2wd/v6-245_4.0l/engine_cooling_and_exhaust/engine/tune-up_and_engine_performance_checks/ignition_timing/ignition_timing_connector/component_information/description_and_operation/spout/saw_connector_operation/` |
| Base timing | 10° BTDC | FACT | S-TRS-40 "Ignition timing: 10 degrees BTDC" (the EDIS base, PIP only) |
| Injection | sequential per the press, bank-fire in ANY1 | CONFLICT | S-TRS-40 "Sequential Fuel Injection"; S-FORD2000 "Sequential Electronic Fuel Injection — Six Port-Mounted Fuel Injectors" (EEC-V, 2000). ANY1's ROM drives two bank channels, HSO 6 and 7 (FACT, `edis-native/ANY1.md` §8.6). The ROM decides: S8 and S9 use `injector_cylinders = [3, 3]` |
| Fuel pressure | 39-40 psi (30 at idle) | FACT | S-TRS-40 "39 – 40 PSI (30 PSI @ idle)"; a hardware value (regulator), not used by R2 |
| Injector flow | none | UNKNOWN | search summaries only: forum posts saying stock OHV injectors are "19#" (pages return 403, not fetched); a Ranger Station thread reply "Looks like 15lb according to that chart" (fetched, a third-party chart); a Bosch part rated 24.7 lb/hr not tied to the 1993-94 OHV. No Ford source. S9's fallback applies: the ROM's own slopes from R1, labelled INFERENCE |
| MAF output at zero flow | none | UNKNOWN | no fetched source gives a resting voltage. A search summary of a forum post gave a KOEO code-159 limit of ".70 volts" (page 403, not fetched), which is a bound, not a value. ANY1's own limit is FACT: fewer than 20 counts or it posts 158/159 ([0xD874], 0x389F; `edis-native/ANY1.md` §9.4). S8's fallback applies: 16 counts, INFERENCE, bounded by that limit |

## 5. Sources

The URLs are in the definition file's `[sources]`. Also fetched and quoted above:
- Consumer Guide, 1993-97 Ranger: `https://consumerguide.com/used/1993-97-ford-ranger` ("Engine
  Torque (lb-ft) 220"; "delivering 160 horsepower").
- The Ranger Station thread on stock injector flow:
  `https://www.therangerstation.com/forums/threads/what-is-the-flow-rate-of-stock-1992-4-0-fuel-injectors.201011/`.
