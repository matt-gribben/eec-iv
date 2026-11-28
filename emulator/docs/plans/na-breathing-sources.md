# N1b: sources for the breathing values of four naturally aspirated engines

**Date: 2026-11-28.** Follows `na-breathing.md` (step N1), which could read the web only as search
summaries. This step fetched the pages it could and re-read each breathing value of four engine
files against them: `ford-302-ho-1989`, `ford-cologne-4.0-ohv-1993`, `ford-modular-4.6-sohc-2v`
and `ford-cosworth-boa-2.9-24v`. The Duratec file is not part of this step.

**Result in one paragraph.** No number in the four files changed: no source reached decides a
different one. What changed is what each number rests on. The 5.0's 58 / 60 mm CONFLICT is settled
by the model year (58 mm is the 1986 body, the 1989 body is 60 mm). The 4.0's and the 4.6's
volumetric efficiency are no longer PLACEHOLDER: each engine's own ratings, turned into air, give
the value the file already had. The BOA's bore is still a PLACEHOLDER, and its `src` was wrong
about which body was carried over. The ratings also show that every one of these engines fills
4 to 12 % worse at its power peak than at its torque peak, which one value per engine cannot
hold: section 4 gives the data and the proposal. No Rust was changed and no test moved.

## 1. What could be fetched

| Host | Result on 2026-11-28 |
|---|---|
| americanmuscle.com, treperformance.com, fordscorpio.co.uk, workshop-manuals.com, en.wikipedia.org, help.summitracing.com, fordtransit.org, cardone.com | fetched |
| lmr.com | 403 behind a bot check (DataDome); search summaries only |
| www.explorerforum.com, stangnet.com, www.ford-trucks.com, passionford.com, www.cjponyparts.com, www.bikesales.com.au | 403; search summaries only |
| www.fordservicecontent.dealerconnection.com (Ford's workshop manuals) | 403 |
| web.archive.org, locostbuilders.co.uk | connection closed by the proxy |
| epi-eng.com | expired certificate; not fetched |

A figure from a page that was not fetched says "search summary" where it is used. The fetch tool
of the session refused lmr.com, explorerforum.com and fordscorpio.co.uk by name resolution; the
pages above were fetched with `curl` through the session's proxy.

## 2. The values

Labels are as in the files. "kept" means the number is unchanged and its `src` was rewritten.

### 2.1 Ford 5.0 HO, 1989 Mustang (`ford-302-ho-1989.toml`)

| Key | Old | New | Label | Source and what it says |
|---|---|---|---|---|
| `throttle_bore` | 60 mm, CONFLICT 58 mm | 60 mm, kept; the conflict is settled | INFERENCE | <https://www.americanmuscle.com/foxbody-air-induction-part-2.html> (fetched): "The stock throttle body is a single blade piece, measuring a marginal 60mm across (58mm for 1986)". lmr.com's table by year gives 60 mm for each of 1987-93, 58 mm for 1986 and 65 mm for the 1993 Cobra (search summary). So 58 mm is the 1986 body, and the 1989 body is 60 mm |
| `throttle_cd` | 0.8 | 0.8, kept | INFERENCE | No source gives a coefficient for this body. A forum table gives the stock 60 mm body 526 cfm (stangnet, search summary; test depression not stated). At 28 inH2O the bare 60 mm bore passes 621 cfm, so that figure would be a coefficient of 0.85. Not used: the depression is unknown |
| `volumetric_efficiency` | 0.82 | 0.82, kept | INFERENCE | The ROM decides it (A9L `Peak_load`, N1). The ratings agree with the ROM's curve: section 3 |
| `manifold_volume`, `filter_box_volume`, `idle_valve_area`, `closed_leak_area` | | kept | | Nothing published was found: section 5 |

Left over on the bore, taken as errors of the pages: the same vendor's
<https://www.americanmuscle.com/fox-body-throttle-bodies-facts-and-fundamentals.html> (fetched)
says "The stock unit, a puny 58 mm" in its text and "Stock 60 mm throttle body" under its picture;
its table "Stock Mustang Throttle Body Sizes" in
<https://www.americanmuscle.com/96-04-throttle-bodies-is-bigger-always-better.html> (fetched) lists
"1986-1993 56mm", and in the same table the 1994-95 GT at 56 mm, where every other page gives
60 mm. That table is the origin of the "56 mm" N1 found. The bore stays INFERENCE and not FACT:
these are vendors' articles. Ford's drawing of the 1989 body or a measured body would confirm it.

### 2.2 Ford 4.0 OHV, 1993-94 Explorer and Ranger (`ford-cologne-4.0-ohv-1993.toml`)

| Key | Old | New | Label | Source and what it says |
|---|---|---|---|---|
| `throttle_bore` | 57 mm | 57 mm, kept | INFERENCE | No page with a bore could be fetched. explorerforum.com (search summaries): "either 56 or 58mm", "55-60 mm", "the stock should be 58 mm", "the existing plate is 58MM dia"; one owner measured 66 mm on a body the thread took for a swapped one. BBK's replacement is 66 mm (<https://treperformance.com/i-23910800-ford-ranger-explorer-4-0l-ohv-v6-1990-2001-bbk-performance-66mm-throttle-body.html>, fetched) and names no stock size. cardone.com lists bores only for later electronic bodies. 58 mm is the likelier figure, but owners' statements read as summaries do not decide it |
| `throttle_cd` | 0.8 | 0.8, kept | INFERENCE | No source |
| `volumetric_efficiency` | 0.80, PLACEHOLDER | 0.80, INFERENCE from the ratings | INFERENCE | Section 3: 0.78 at the power peak, 0.83 at the torque peak |

### 2.3 Ford 4.6 SOHC 2V, 1996-97 Thunderbird (`ford-modular-4.6-sohc-2v.toml`)

| Key | Old | New | Label | Source and what it says |
|---|---|---|---|---|
| `throttle_bore` | 65 mm (search summary) | 65 mm, kept, on a fetched page | INFERENCE | <https://www.americanmuscle.com/96-04-throttle-bodies-is-bigger-always-better.html> (fetched), table "Stock Mustang Throttle Body Sizes": "1996-2004 GTs 65mm (The 1999 2V GT has a 66.8mm)". That the Thunderbird has the same body is INFERENCE: one BBK body is sold for the "1996-2004 Mustang GT", "Fits 4.6L Thunderbird Applications" and "Will Not fit 4.6L Crown Vic or F Series Truck (Different Linkage)" (<https://treperformance.com/i-23910785-ford-mustang-thunderbird-4-6l-1996-2004-bbk-performance-75mm-throttle-body.html>, fetched). The same table is wrong about the 1986-95 cars (2.1), so it is one vendor's word; the Thunderbird's own bore is on no page reached |
| `throttle_cd` | 0.8 | 0.8, kept | INFERENCE | No source |
| `volumetric_efficiency` | 0.80, PLACEHOLDER | 0.80, INFERENCE from the ratings | INFERENCE | Section 3: 0.81 at the power peak, 0.93 at the torque peak |
| `ratings.peak_power`, `ratings.peak_torque` | "general knowledge" | the same numbers, cited | INFERENCE | <https://en.wikipedia.org/wiki/Ford_Thunderbird_(tenth_generation)> (fetched): for 1994 "The 4.6 L V8 was rated at 205 hp (153 kW) at 4,500 rpm and 265 lb ft (359 N m) of torque at 3,200 rpm"; for 1996 "The 4.6 L V8's manifold was upgraded, providing more torque: 280 lb ft (380 N m) at 3,000 rpm" |

### 2.4 Cosworth 2.9 24V BOA (`ford-cosworth-boa-2.9-24v.toml`)

| Key | Old | New | Label | Source and what it says |
|---|---|---|---|---|
| `throttle_bore` | 60 mm, PLACEHOLDER | 60 mm, still PLACEHOLDER; `src` corrected | INFERENCE (PLACEHOLDER) | No bore on any page reached: <https://fordscorpio.co.uk/24valve.htm>, <https://fordscorpio.co.uk/engdata24v.htm> and the BOB workshop manual on workshop-manuals.com (all fetched) carry none; parts listings give part numbers only |
| `throttle_cd` | 0.8 | 0.8, kept | INFERENCE | No source |
| `volumetric_efficiency` | 0.90 (top of Heywood's band) | 0.90, INFERENCE from the ratings | INFERENCE | Section 3: 0.90 at the power peak, 1.02 at the torque peak |
| `closed_leak_area` (0.29 lb/min), `idle_valve_area`, `manifold_volume` | PLACEHOLDER | kept, PLACEHOLDER | | No strategy on this engine is in the corpus, and nothing published was found: section 5 |

**Correction.** The file said the 24-valve engine kept the 12-valve 2.9's throttle body. The page
says something else. Of the 1995 BOB: "a variable resonance inlet system was introduced, carrying
over only the throttle body from the previous design". The previous design is the BOA. So the BOA
and the BOB share one body, and nothing fetched links it to the 12-valve engine's.

**A lead, not used.** An owner offering up a Triumph Daytona 675's throttle bodies to this engine
wrote "the butterflys are as big as those in the cossie throttle body" and "ive read from several
sources that the limiting factor on a NA BOA is the throttle body"
(<https://fordtransit.org/forum/viewtopic.php?p=641231>, fetched). That bike's bodies are 44 mm (a
2006 road test, search summary). A search summary of another forum describes a 2.9 Cologne body as
"54mm ish intake tapering down to a 43?mm butterfly" (not fetched; the engine variant is not
clear). Two 44 mm plates have the area of one 62 mm plate, which is 7 % more than the placeholder;
one 44 mm plate has half of it. How many plates the BOA's body holds is UNKNOWN. A photograph or a
measured body settles both the count and the size. This is the first thing to get for this engine.

**Also on the fetched pages, for other steps:** the first page gives the BOA's power as "195bhp at
4,500rpm", which the file already records as a CONFLICT with 5750 rpm. The BOB's workshop figures
(151.4 kW EEC and 154.5 kW DIN at 6000 rpm, 281 N m EEC and 286.6 N m DIN at 4250 rpm, valve
timing 8 / 62 / 56 / 14, lift 9.5 mm, valves 34 and 30 mm) agree with what the file holds.

## 3. Volumetric efficiency from the ratings

**Method.** Air = power x brake specific fuel consumption x air-fuel ratio. The cylinders displace
`Vd x rpm / 120`. The model's efficiency is that air over the displaced volume at manifold
density, over the pumping term `(rc - (p_exh / p_man)^(1/1.4)) / (rc - 1)` (the definition in
`induction::cylinder_flow`).

**Assumptions, each INFERENCE.**

- Fuel consumption 0.45 to 0.50 lb per hp per hour, middle 0.475:
  <https://help.summitracing.com/app/answers/detail/a_id/5134> (fetched), "Normally Aspirated
  Engines 0.45-0.5" for gasoline, given as general values for calculations.
- Air-fuel ratio 12.5, a best-power mixture (a search summary of epi-eng.com gives 12.6 to 12.9).
  A richer mixture burns no more air, so the product, 5.6 to 6.25 lb of air per hp per hour, is
  the figure that matters.
- Rating air: SAE J1349 net, 99 kPa and 25 degC, for the three American engines; DIN 70020,
  1013 mbar and 20 degC, for the BOA. That the BOA's 195 PS is a DIN figure is INFERENCE.
- Manifold pressure as a share of ambient from the plant's own wide-open table (`na-breathing.md`
  section 6), and the exhaust back-pressure of each file, quadratic in flow.

**Arithmetic at the middle fuel consumption** (band for 0.45 to 0.50 in brackets):

| Engine, point | Power | Air kg/s | Displaced m3/s | Manifold / ambient | Pumping term | Model VE |
|---|---|---|---|---|---|---|
| 5.0, 225 hp at 4200 | 225.0 hp | 0.168 (0.160-0.177) | 0.1730 | 0.954 | 0.988 | 0.89 (0.85-0.94) |
| 5.0, 300 lb ft at 3200 | 182.8 hp | 0.137 (0.130-0.144) | 0.1318 | 0.972 | 0.993 | 0.93 (0.88-0.98) |
| 4.0, 160 hp at 4200 | 160.0 hp | 0.120 (0.113-0.126) | 0.1400 | 0.958 | 0.987 | 0.78 (0.74-0.82) |
| 4.0, 220 lb ft at 2400 | 100.5 hp | 0.075 (0.071-0.079) | 0.0800 | 0.985 | 0.996 | 0.83 (0.79-0.87) |
| 4.6, 205 hp at 4500 | 205.0 hp | 0.153 (0.145-0.161) | 0.1725 | 0.960 | 0.987 | 0.81 (0.77-0.85) |
| 4.6, 280 lb ft at 3000 | 160.1 hp | 0.120 (0.114-0.126) | 0.1150 | 0.979 | 0.994 | 0.93 (0.88-0.97) |
| BOA, 195 PS at 5750 | 192.3 hp | 0.144 (0.136-0.152) | 0.1406 | 0.957 | 0.988 | 0.90 (0.85-0.95) |
| BOA, 275 N m at 4500 | 173.8 hp | 0.130 (0.123-0.137) | 0.1101 | 0.973 | 0.993 | 1.02 (0.96-1.07) |

One line in full, the 4.0 at its power peak: 160 hp x 0.475 lb/hp h x 12.5 = 950 lb/h = 0.1197 kg/s.
Displaced: 4.000e-3 m3 x 4200 / 120 = 0.1400 m3/s. Manifold density: 0.958 x 99 000 Pa /
(287.05 x 298.15 K) = 1.108 kg/m3. Pumping term with 10 kPa of back-pressure and 9.0:1:
(9 - (109.0 / 94.8)^0.714) / 8 = 0.987. VE = 0.1197 / (0.1400 x 1.108 x 0.987) = 0.78.

The 4.0's torque rating is a CONFLICT in its file (220 lb ft at 2400, 305 N m at 2800, 225 at
2750). With 305 N m at 2800 rpm the torque-peak figure is 0.85 (0.81-0.90).

**The check on the method: the 5.0, where the ROM also speaks.** A9L's `Peak_load` (ROM FACT, N1)
is 0.825 at 4200 rpm and 0.829 at 3200 rpm, interpolated between its points. With the standard air
N1's conversion implies (1.225 kg/m3) that is 0.175 kg/s at 4200 and 0.134 kg/s at 3200. The
ratings give 0.160 to 0.177 and 0.130 to 0.144. The ROM's air lies inside the band at both points.
So the method is good to the width of its band, about 5 % either way.

**What it decides.**

- 4.0: 0.80 lies between its two rated points (0.78 and 0.83). The value stays and is INFERENCE.
- 4.6: 0.80 is its rated-power point (0.81). The value stays and is INFERENCE. At its torque peak
  the plant's air is about 13 % low.
- BOA: 0.90 is its rated-power point (0.90). The value stays. At its torque peak the plant's air
  is about 11 % low.
- 5.0: N1's 0.82 is the mean of the ROM's curve over 1000 to 5000 rpm, which is 8 % under the
  0.89 of its rated-power point. It stays: the ROM decides it, and N1 chose the mean on purpose
  for the idle. The three other files sit at their rated-power point. The two conventions differ,
  and section 4 removes the need to choose.

## 4. Efficiency against engine speed: the data, and a proposal (not built)

The sources support an efficiency that varies with speed for all four engines:

| Engine | Torque peak | Power peak | Fall from torque peak to power peak |
|---|---|---|---|
| 5.0 | 0.93 at 3200 | 0.89 at 4200 | 4 % (the ROM's curve: 0.675, 0.725, 0.855, 0.79 at 1000, 2000, 3500, 5000 rpm) |
| 4.0 | 0.83 at 2400 | 0.78 at 4200 | 6 % |
| 4.6 | 0.93 at 3000 | 0.81 at 4500 | 12 % |
| BOA | 1.02 at 4500 | 0.90 at 5750 | 12 % |

Two points per engine are not a curve. They say nothing about idle speed, which is where open
item 1 of `na-breathing.md` needs it (the plant's idle vacuum, up to 22.7 inHg, against Ford's 15
to 22). Only the 5.0 has a point at 1000 rpm, from its ROM.

**Proposal.** An optional curve `[induction.volumetric_efficiency_curve]` (x in rpm, y without a
unit), read like `[ratings.curve]`. Without it the scalar `volumetric_efficiency` holds at every
speed, so no shipped file changes behaviour until it gains a curve. `EngineSim` evaluates the
curve at the crank speed of each step and hands the value to the intake model as `ve0`, which the
three intake models already take as a number. The curve of the 5.0 comes from A9L's fn9C90; the
others need their strategies' wide-open load functions traced (VET1, ANY1, CDAN4, and RUTH's TP
air table), with the two rated points above as the check.

**Why it was not built here.** It is not small. `IntakeDef` and the three induction parts carry
one number; a curve changes the definition format and its checks, the configuration golden
(`tests/data/a9l-config.txt`), and every idle: with the 5.0 filling 0.675 instead of 0.82 at
1000 rpm, the idle valve duty, the idle vacuum and the `isc_flow` results of `na-breathing.md`
section 5 all move, and with them the pinned runs (`engine_natural`, `tfi_golden`, the readings
golden). That is a step of its own, with its own list of moved tests.

## 5. Looked for and not found

- **Idle air valve flow.** No flow figure from Ford or a parts maker for any of the four valves.
  <https://fordscorpio.co.uk/iacvdata.htm> (fetched) describes the Scorpio's Hitachi valve, a
  solenoid pintle valve on a duty cycle, with no flow. The values stay each module's own model of
  its valve (ROM FACT for the number, INFERENCE that the valve passes it); the BOA's stays the
  mean of the others, PLACEHOLDER.
- **Manifold, runner and air-box volume.** Nothing published for any of the four. One forum
  estimate of the 5.0's whole runner at 11 in (search summary) is the only figure. All stay as
  they are, PLACEHOLDER where they say so.
- **A discharge coefficient** for any of the four bodies. 0.8 stays, INFERENCE.
- **A stock torque curve on an engine dynamometer** for any of the four. Only chassis-dynamometer
  peaks of a 1989 5.0 with an aftermarket exhaust were found
  (<https://www.thedrive.com/news/34095/heres-how-much-horsepower-a-fox-mustang-makes-after-30-years-and-173000-miles>,
  fetched: "229 horsepower at 4,800 rpm and 293 pound-feet of torque at its peak"), not used.
- **Ford's idle vacuum page** (1994 Mustang workshop manual 03-00) could not be re-read: 403.

## 6. Checks: what has run and what has not

State at the commit that carries this section (2026-11-28; the session was near its usage limit).

| Check | State |
|---|---|
| The four engine files parse as TOML and every `src` string is free of stray quotes | run by the edit script, passed |
| `git diff` of the four files: only `src`, `[sources]` and two `ratings` citations of the 4.6 changed; no `v =` changed | read, true |
| `cargo test --release -j 4 --workspace --no-fail-fast` (includes the EEC-IV regression) | **NOT RUN to an end**: the release build of a fresh worktree was still compiling |
| `cargo clippy --release --workspace --all-targets -- -D warnings` | **NOT RUN** (queued behind the tests) |

Expected, not shown: no number in a definition changed, so no test or golden should move. One
thing to look at when the suite runs: a test that compares a `src` text or a `[sources]` key of
these four files (none was found by `grep` in `tests/defs_files.rs`, which checks labels and
values). No Rust was touched, so clippy has nothing new to read. Whoever merges this runs both
commands first; if they pass, replace this table with the result.

## 7. Open

1. **The BOA's throttle body**: bore and number of plates (2.4). A photograph or a measurement.
   The owner's end-goal engine has no sourced breathing value except its ratings.
2. **The 4.0's bore**: 57 or 58 mm. A measured body, or the forum pages read in full.
3. **The Thunderbird 4.6's own body** (65 mm is the Mustang GT's).
4. **Efficiency against speed** (section 4), which also closes the 1 inHg allowance of
   `tests/breathing_natural.rs`.
5. **The 5.0's single value** (0.82, the mean of the ROM's curve) against its rated-power point
   (0.89): the plant's wide-open air at 4200 rpm is low by that much until item 4.
6. **Hosts to allow or read by hand**: lmr.com, www.explorerforum.com, stangnet.com,
   www.fordservicecontent.dealerconnection.com, passionford.com. All answered 403 to this session.
7. Unchanged from `na-breathing.md` section 8: the throttle opening law, the idle-air units of
   FTE1 and RUTH, the filter and exhaust sizing, the charged engines' closed-throttle areas.
