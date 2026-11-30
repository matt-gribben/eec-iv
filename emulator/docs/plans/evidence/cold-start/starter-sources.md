# Starter, battery and soak-time friction: sourced values

Research note, 2026-11-30. No code, definition or test file was changed.

Labels:
- **FACT**: read by me in the named source. "Full text" means I read the document itself; "text only" means I read its extracted text but could not see its figures.
- **INFERENCE**: derived by me. Each one gives its reasoning and what would confirm it.
- **REPORTED**: stated only by a search-result summary or a parts listing. Not a FACT.
- **UNKNOWN**: not found.

Graph readings are my own reads of scanned figures: about ±0.1 V, ±0.2 mΩ, ±5 rpm and ±1 N·m.

Why this note exists: the plant's starter is the straight line `torque = stall_torque × (1 − rpm/free_rpm)` (`emulator/src/defs.rs` `Starter`). Every engine file carries `starter_stall_torque` 230 N·m and a placeholder `starter_free_rpm`. With cold-oil friction applied, A9L (the 5.0) cranks at 26 rpm at −20 °C. Separately, the start factor of `[oil]` depends only on the temperature at the start (`OilFriction::start_factor`), so a hot restart gets +4.2 % friction.

## Primary sources

| ID | Source | Access |
|---|---|---|
| S-BOSCH-DW | Robert Bosch, microfiche W-001/501, *DM/DW starting motors*, sections A2-A3 "Test specifications – electrical": https://archive.org/download/warchive/W-001_501_text.pdf | Full text. Page A3 (PDF p. 3) read from a page render |
| S-BOSCH-W1001 | Robert Bosch, microfiche W-001/1001, *Test specifications, starting motors 0 001 ..*: https://archive.org/download/warchive/W-001_1001_text.pdf | Full text. A2 general information (PDF pp. 2-3); A8 table for 0 001 108/110/154/155 (PDF p. 6); C17 table for 111-114 (PDF p. 34) |
| S-SAAB-WIS | Saab 900 WIS, *Starter motor, technical data*: https://saabwisonline.com/900/1995/3-electrical-system/starting-system/technical-data/starter-motor-v6-engine (V6) and https://saabwisonline.com/900/1994/3-electrical-system/starting-system/technical-data/starter-motor-4-cylinderengine (4-cyl) | Fetched pages (fetch summary of the tables) |
| S-BOSCH-AS | Robert Bosch GmbH, *Alternators and Starter Motors* (Bosch technical instruction, 2003 edition), pp. 54-63, read as an HTML text copy: https://pdfcoffee.com/alternators-and-starter-motors-2003pdf-5-pdf-free.html | Text only. Fig. 4 captions and axes are readable; the curves are not |
| S-BUR | J. A. Burrows, *An investigation into the cold start performance of automotive diesel engines*, PhD thesis, Univ. of Nottingham, 1998 (the same document as BUR in friction-sources.md): https://repository.nottingham.ac.uk/server/api/core/bitstreams/c8d341a0-6871-4733-89e9-ec632f3b1b80/content | Full text. Sections 2.4-2.5 pp. 19-23; section 4.2 pp. 33-38; ch. 8 pp. 88-104 and 115-117; Appendix A; Figs 2.4, 4.1, 4.2, 4.4, 8.12, 8.16 (PDF pp. 153, 163, 164, 166, 219, 223) |
| S-AZZ | Azzouz and Jourj (names from the file name), *Modeling and simulation of a diesel engine cranking system*, MSc thesis, Chalmers / Volvo Cars (year not printed in the text I read): https://webfiles.portal.chalmers.se/et/MSc/AzzouzJourjMSc.pdf | Full text. Section 3.7.3 Eq. 3.14 (p. 27); section 3.7.8 and Tables 1-2 (pp. 32-34); section 6 and Diagrams 6.1-6.4 (pp. 66-69) |
| S-CHA14 | E. Johansson, S. Wagnborg, *Analysis of engine cold start simulation in GT-Power*, MSc thesis 2014:13, Chalmers: https://publications.lib.chalmers.se/records/fulltext/201466/201466.pdf | Full text. Section 3.4.3.1, Figs 3.5-3.7 (pp. 22-23) |
| S-F93-START | Ford 1993 Mustang Workshop Manual, Section 03-06 (film-sources.md F93): https://www.fordservicecontent.dealerconnection.com/pubs/content/~WSPB/~MUS~LEN/19/SPB36013.HTM | Fetched page, re-read |
| S-F93-BATT | Ford 1993 Mustang Workshop Manual, Section 14-01 Battery, specifications: https://www.fordservicecontent.dealerconnection.com/pubs/content/~WSPB/~MUS~LEN/19/SPBE1002.HTM | Fetched page |
| S-MOR | T. J. Morgan 2003 (friction-sources.md MOR) | As in friction-sources.md |

Secondary sources, used only where they are marked:
- **S-BU902A**: Battery University BU-902a, a summary of SAE J537: https://batteryuniversity.com/article/bu-902a-how-to-measure-cca. Search summary only.
- Parts listings, cited where they are used: LMR, AmericanMuscle and Speedway for 302 flywheel teeth; Basco and Spareto for the Duratec and Scorpio starters.

---

## 1. Starter torque-speed and current-speed at 12 V

### 1a. Bosch DW 12 V 1.4 kW (0 001 108 ..), permanent-magnet with planetary reduction

This is the class of the starters asked about (about 1.4 kW, permanent-magnet, gear-reduction). Bosch 1.4 kW DW-type units are REPORTED as fitted to the Scorpio and to the Mondeo 2.5 V6.

**S-BOSCH-DW, page A3 (FACT, read from the render):**
- **No load:** 11.5 V, **< 75 A**, **> 2900 min⁻¹**.
- **Short circuit** (locked), "2 × 143 Ah in parallel with 10 Ω resistor":
  - 3.5 V, 475-600 A, **> 12.5 N·m**;
  - 4.5 V, 625-800 A, **> 16.0 N·m**.
- **Same, "1 × 143 Ah with 10 mΩ resistor":**
  - 3.2 V, 430-550 A, > 11.5 N·m;
  - 4.2 V, 580-750 A, > 15.0 N·m.
- Footnote 1: torque is given "only for test benches with torque tester". The model line reads "DW 1.4 kW (1.1 kW)".
- The torque and current figures are limits (minimum torque, current band), not typical values.
- S-BOSCH-W1001 page A8 (FACT) repeats the same figures for "0 001 108 .. DW 12V 1.4 kW". It also gives:
  - armature braking torque 0.9-1.4 N·m;
  - overrunning-clutch torque 0.12-0.18 N·m;
  - testing with 2 × 143 Ah batteries, ¾ charged (A2, PDF p. 2).

**S-SAAB-WIS, Bosch DW 12 V 0 001 108 080 (V6) and 0 001 108 151 (4-cyl), 1.4 kW (FACT, fetch summary):**

| Test | Voltage | Current | Speed |
|---|---|---|---|
| No load | 12 V | 80 A | 3300 rpm |
| Load 1 | 9 V | 295 A | 1650 rpm |
| Load 2 | 7.5 V | 510 A | 910 rpm |

- Pinion **9 teeth**, ring gear **135 teeth**; "ratio between engine and starter motor 1:15".
- Minimum solenoid voltage 7 V.
- No torque is listed. Whether the speeds are limits or typical values is not stated.

**Bosch DW 12 V 1.7 kW (0 001 110 ..), the next size up (FACT, S-BOSCH-DW A3):**
- No load: 11.2 V, < 95 A, > 2800 min⁻¹.
- Short circuit: 3.8 V, 650-840 A, > 17.5 N·m; 3.0 V, 510-660 A, > 14.0 N·m.

**Fitted motor line, pinion-referred (INFERENCE).** I use a permanent-magnet DC motor with a constant source:
- V = V_x + R_m·I + k_e·n
- T = k_t·(I − I₀)

This is S-BOSCH-AS Eqs 1-3, p. 62-63 (FACT for the form): "M = c1·B·l·d·I"; "n = (U − U_br − (R_i + R_perm + R_S)·I) / (2π·c2·B·l·d)". The book calls permanent-magnet motors a "shunt characteristic".

| Parameter | Value | How |
|---|---|---|
| R_m (motor, brushes, internal) | 5.7 mΩ | slope of the two 1.4 kW locked points at mid-band current: (4.5 − 3.5 V) / (712.5 − 537.5 A) |
| V_x (brush and contact offset) | 0.43 V | intercept of the same line. S-BOSCH-AS p. 62 gives about 2.4 V for both brushes "regardless of the current"; that does not fit Bosch's own 1.4 kW locked points, so I use the fitted offset over the cranking range |
| k_t at the pinion | 0.025-0.027 N·m/A | minimum torques / (mid-band current − 75 A); a minimum |
| k_e at the pinion | 3.37 mV/rpm (0.032 V·s/rad) | Saab no load: (12 − 0.43 − 80 × 0.0057) / 3300 |
| I₀ | 75-80 A | Bosch and Saab no-load currents |

Checks:
- The model gives 2040 rpm at 9 V/295 A and 1230 rpm at 7.5 V/510 A, against Saab's 1650 and 910. The Saab figures read as minimums with a 25-35 % margin. INFERENCE: the true speed under load sits between the two.
- k_t / k_e(SI) ≈ 0.8: the pinion torque is the gear-reduction output, so gear and commutation losses are inside k_t (INFERENCE).

**Cross-check against Ford (S-F93-START, FACT):**
- Minimum stall torque 14.7 N·m at 5 V. This fitted line gives 18.8 N·m at 5 V at the pinion.
- Ford's minimum is therefore 22 % below the Bosch 1.4 kW line, and the same order: a Ford starter of this class sits at or below the Bosch DW 1.4 kW.
- Other Ford figures, for comparison: no load 70 ± 10 A (Bosch < 75 A); max load 800 A (Bosch's locked 4.5 V band is 625-800 A).
- INFERENCE: the 1993 Mustang starter is electrically close to the DW 1.4 kW. Its own torque-speed curve is UNKNOWN.

### 1b. Other measured characteristics (for shape and temperature, not for these engines)

- **Bosch EV 12 V 2.2 kW** (series-wound, diesel; S-BUR Appendix A and Figs 4.2 and 4.4, FACT, graph reading). This is the manufacturer's data [S-BUR ref 4.1, Bosch technical data, 18 Aug 1994] run through S-BUR's battery model with a Motorcraft 650 A battery.
  - Pinion torque at 500 rpm motor speed: 34 N·m at +10 °C, 24 N·m at −29 °C.
  - Peak output: about 2.9 kW at +10 °C and 2.2 kW at −29 °C, both near 1500 rpm motor speed.
  - Gearing to the engine 13.5:1. Starter inertia 0.00292 kg·m².
  - S-BUR p. 35 (FACT): the motor's effective resistance and efficiency "were found to vary only slightly with changing temperature over the range for which data were supplied" (−29 to +10 °C). The output changes with temperature mainly through the battery.
- **Bosch R78-M45** (diesel starter, Volvo NED). S-AZZ Tables 1-2 (FACT) give Bosch's supplied characteristic, which includes its battery:

| Load (N·m, pinion) | +20 °C: I / U_in / n | −30 °C: I / U_in / n |
|---|---|---|
| 0 | 100.5 A / 11.5 V / 5400 rpm | 100.5 A / 10.8 V / 4400 rpm |
| 5 | 265 / 10.8 / 3300 | 230 / 9.9 / 2900 |
| 10 | 410 / 10.2 / 2400 | 355 / 9.0 / 2200 |
| 15 | 560 / 9.4 / 1800 | 475 / 8.2 / 1650 |
| 20 | 730 / 8.6 / 1330 | 610 / 7.3 / 1200 |

  INFERENCE from the table:
  - The source seen by the starter terminals is about (11.5 − 8.6) / 630 = 4.6 mΩ at +20 °C and (10.8 − 7.3) / 510 = 6.9 mΩ at −30 °C.
  - The current per N·m is about 20 % lower at −30 °C: the magnets are stronger cold (next item).
- **Magnet temperature coefficient.** S-AZZ Eq. 3.14, p. 27 (FACT, "the expression for determination K_e and K_t provided by Bosch"): K_e(t) = K_e(T₀)·(1 − 0.002·(t − T₀)), T₀ = 25 °C. That is **+0.2 % per K colder**, about +11 % at −30 °C.
  - S-AZZ p. 8 (FACT): copper resistance coefficient 0.0039 /K, applied to the cable.
  - S-AZZ p. 32 (FACT): Bosch-supplied R78-M45 parameters are armature 1.754 mΩ, brushes and connectors 1.666 mΩ at +20 °C, K_t = K_e = 7.67 mN·m/A at +25 °C (armature side), internal gear ratio 3.92.

### 1c. Pinion and ring gear

| Item | Value | Source | Label |
|---|---|---|---|
| Typical car | "about 130 teeth" on the ring, "typically 10" on the pinion | S-BOSCH-AS p. 54 (text) | FACT |
| Planetary reduction in the starter | about 3.3:1 to 6:1 | S-BOSCH-AS p. 68 (text) | FACT |
| Bosch DW 1.4 kW in a Saab 900 | 9-tooth pinion, 135-tooth ring, 1:15 | S-SAAB-WIS | FACT |
| Small-block Ford, 1979-93 Mustang | **157-tooth** flywheel, "most common for V8"; 164-tooth for some | LMR and AmericanMuscle listings for Ford Performance M-11000-B51 "for 157-tooth flywheel", 1979-1993 | REPORTED (several parts listings agree) |
| 5.0 replacement starters | 10-tooth pinion | AmericanMuscle "mustang starter 10 teeth" listing | REPORTED |
| Pinion-to-crank ratio for the 302 | **15.7** (157/10) | arithmetic | INFERENCE. The OEM pinion count is still not confirmed from a Ford document |
| Duratec 2.5 V6 (Mondeo) | 1.4 kW, pinion given as 22 teeth (implausible; probably a listing error) | Basco listing for Mondeo HC/HD/HE 2.5 ZT25 | REPORTED; ring teeth UNKNOWN |
| Scorpio 2.9 (1995 on) | "pre-engaged starter motors of Bosch and Marrelli manufacture": Bosch 95GB-11000-AA/DA/EA/FA, Marelli 95GB-11000-CA | Ford Scorpio '95 manual 26-01-1: https://fordscorpio.co.uk/manual/electrical/starting/starterdesc.pdf | FACT (part numbers only; no ratings) |
| Scorpio and Sierra | Bosch 0 001 108 132, 12 V 1.4 kW | Autodoc / Spareto search summary | REPORTED |
| Ring gear teeth on the Cologne/Cosworth V6 and the Duratec | — | — | UNKNOWN |

---

## 2. How the starter's output falls with temperature

### 2a. Model form (FACT for the form, S-BOSCH-AS pp. 57-60 and Eqs 2-3)

- S-BOSCH-AS p. 57: "the internal impedance of this type of battery increases as the temperature drops. As a result, the power of the starting system is lower at lower temperatures."
- S-BOSCH-AS p. 60: "The actual power output of a starting system essentially depends on the internal impedance of the battery and the power supply cable."
- With a battery of open-circuit voltage U₀(T) and resistance R_b(T), and a lead resistance R_L, the motor line above stays a straight line at the crank (INFERENCE, algebra):
  - **stall torque at the crank** = G · k_t(T) · [ (U₀ − V_x) / (R_b + R_L + R_m(T)) − I₀ ]
  - **free speed at the crank** = (U₀ − V_x − I₀·(R_b + R_L + R_m(T))) / (k_e(T) · G)
  - G is the ring-to-pinion ratio; k_t and k_e rise 0.2 %/K as it gets colder (S-AZZ); R_m follows copper (0.0039 /K).
- The plant's `Starter::torque` keeps its form; only the two numbers move with temperature.

### 2b. Battery figures against temperature

**S-BUR section 4.2.1 and Fig. 4.1 (FACT).** Motorcraft 12 V 650 A, 130 RC, "approximately 90 Ampere-Hours". These are means of five fully charged batteries, soaked to temperature for several hours. R_b was measured with a resistor load of up to 250 A. Text: V_b rises "from 12.0 V at −29 °C to 12.8 V at +10 °C"; R_b falls "from 7.5 mΩ at −29 °C to 5.9 mΩ at +10 °C". Lead resistance, including the crimped and bolted joints, 1.09 mΩ. Graph readings:

| Battery °C | −29 | −25 | −20 (interpolated) | −10 | 0 | +10 |
|---|---|---|---|---|---|---|
| V_b, open circuit (V) | 12.0 | 12.0 | ≈12.12 | 12.35 | 12.68 | 12.72 |
| R_b (mΩ) | 7.5 | 7.2 | ≈6.9 | 6.3 | 6.2 | 5.9 |

**S-BOSCH-AS Fig. 4, p. 58 (FACT, caption):** "battery with rating of 64 Ah 380 A, PE 20 %" (20 % discharged).
- −20 °C: U₀ = 10.9 V, R_i = 4.5 mΩ, R_zul (supply line) = 1.3 mΩ.
- −24 °C: U₀ = 10.6 V, R_i = 5.6 mΩ.
- INFERENCE: these U₀ are the intercepts of a linear fit over the cranking current range, not open-circuit voltages. That is why they sit below S-BUR's measured open-circuit values.

S-BOSCH-AS p. 60 (FACT): Bosch's rated starter power is stated "with the most powerful battery permitted with a charge level of '20 % discharged' at a temperature of −20 °C and an impedance of 1 mΩ" in the supply cable.

**Ford limits (S-F93-BATT, FACT):**
- 1993 Mustang batteries of 540 CCA and 460 CCA; which engine gets which is not stated.
- Load test at half the CCA for 15 s. Minimum load voltage: 9.6 V at 21 °C and above; 9.5 at 16; 9.4 at 10; 9.3 at 4; 9.1 at −1; 8.9 at −7; 8.7 at −12; 8.5 V at −18 °C.
- INFERENCE: these are pass limits, not typical values. With a 12.6 V open circuit they cap the effective source at about 11 mΩ at 21 °C and 15 mΩ at −18 °C for a 540 CCA battery, a rise of about 1.4×.
- S-F93-START (FACT): "maximum starting circuit voltage drop (battery positive to starter terminal) at normal engine temperature 0.5 volt". At 130-220 A of normal load this is at most 2.3-3.8 mΩ on the positive side (INFERENCE).

**SAE J537 cold cranking amps (S-BU902A, secondary):** the rated current at −18 °C for 30 s with the terminal voltage held at or above 7.2 V. The standard itself was not read (paywalled).

### 2c. Measured cranking speed against temperature

| Engine | Condition | Cranking speed | Source | Label |
|---|---|---|---|---|
| 1993 Mustang (engine not named) | normal | 140-220 rpm | S-F93-START | FACT |
| Gasoline engines, generic | minimum starting speed at −20 °C | **60-100 rpm** | S-BOSCH-AS p. 61, Table 2 | FACT |
| Car engines, generic | minimum starting temperature | −18 to −28 °C | S-BOSCH-AS p. 61, Table 1 | FACT |
| Volvo gasoline engine (stratified-start DI, manual gearbox, 4-cyl per the cover note; size not stated) | steady cranking, no combustion | **≈51 %** of the disengagement speed at 20 °C, **≈20-21 %** at −30 °C: −30 °C cranks at about **0.40×** the 20 °C speed | S-CHA14 Fig. 3.7, p. 23 | FACT (graph reading of normalised speed); absolute rpm not given |
| Volvo NED diesel, Bosch R78-M45, 80 Ah 700 A (SAE) H7 battery, belt accessories removed | climate chamber, steady cranking | 22 °C: mean about 230 rpm (180-320), current about 250 A, about 11.2 V. −19 °C: mean about 145 rpm (110-185), current about 350 A (300-430), about 9.7 V. −19 °C cranks at about **0.63×** the 22 °C speed | S-AZZ Diagrams 6.1-6.4, pp. 68-69 | FACT (graph reading). Tests at −30, −25, −10, 0, +40, +60 °C are in an appendix that is not in the PDF |
| Ford 1.8 IDI diesel | cranking speed "falls progressively with falling temperature due to the increase in frictional losses ... and a simultaneous fall in battery output" (p. 25, Fig. 3.2, 10W-30 to −20 °C); conclusions p. 29: "due to reduced starter output (primarily due to reducing battery performance) coupled with increasing friction" | S-BUR pp. 25, 29 | FACT (text; Fig. 3.2 not read) |

No measured cranking-speed-against-temperature curve was found for a Ford petrol V6 or V8 (UNKNOWN).

### 2d. The plant's starter line from these figures (INFERENCE)

Model: section 2a with the 1.4 kW line of section 1a (R_m 5.7 mΩ at 20 °C, V_x 0.43 V, k_t 0.026 N·m/A, k_e 3.37 mV/rpm, I₀ 75 A), S-BUR's Motorcraft 650 A battery, R_L 1.09 mΩ, the S-AZZ magnet coefficient (taken about 20 °C) and the copper coefficient. My arithmetic; the motor figures are taken as room-temperature values, since the Bosch sheet does not state its test temperature (INFERENCE).

| Battery and engine °C | +10 | 0 | −10 | −20 | −25 | −29 |
|---|---|---|---|---|---|---|
| Stall current (A) | 985 | 976 | 959 | 912 | 890 | 876 |
| Terminal voltage at stall (V) | 5.8 | 5.6 | 5.3 | 4.8 | 4.6 | 4.5 |
| **G = 15.7 (302): stall torque at the crank (N·m)** | **379** | 382 | 382 | **369** | 363 | **359** |
| **G = 15.7: free speed at the crank (rpm)** | **211** | 206 | 196 | **188** | 184 | **182** |
| Same, no magnet or copper coefficient (N·m / rpm) | 364 / 214 | 354 / 213 | 341 / 207 | 318 / 202 | 307 / 199 | 300 / 199 |
| 540 CCA battery (R_b × 650/540) at G = 15.7 (N·m / rpm) | 343 / 209 | 344 / 204 | 344 / 194 | 329 / 186 | 322 / 182 | 318 / 180 |
| G = 13 (Bosch's typical car ratio; Duratec and Cosworth, ring teeth unknown) (N·m / rpm) | 314 / 255 | 316 / 249 | 316 / 237 | 306 / 227 | 301 / 222 | 297 / 220 |

Checks:
- **Warm cranking.** The plant's warm (90 °C) cranking loss on the 5.0 is about 53 N·m (engine-file src). On the +10 °C line that gives 211 × (1 − 53/379) ≈ **181 rpm**, inside S-F93-START's 140-220 rpm. The present placeholder was tuned to 202-210 rpm.
- **Minimum line.** Scaling the torque by Ford's minimum (14.7 / 18.8 = 0.78) gives a stall torque of about 290 N·m at −20 °C with the same free speed. Treat that as the lower bound for a Ford starter that only just passes its spec.
- **The Bosch booklet's own battery** (64 Ah 380 A, 20 % discharged, R_zul 1.3 mΩ) gives 402 N·m / 169 rpm at −20 °C and 355 N·m / 162 rpm at −24 °C on the same motor and G.
- **Shape against measured engines.** On this model the battery alone costs about 3-5 % of stall torque and 11 % of free speed from +10 to −20 °C. The magnets give back most of the torque. Measured cranking speeds fall far more: 0.63× at −19 °C (S-AZZ), 0.40× at −30 °C (S-CHA14). INFERENCE: most of the fall in a cold crank comes from the engine's friction, not from the starter. That matches S-BOSCH-AS p. 58 (both curves move) and S-BUR p. 25.

---

## 3. Soak-time dependence of start-up friction

### 3a. What the start factor actually measured (S-BUR ch. 2 and ch. 8, FACT)

The start factor in the plant is MOR Eq. 3.21-3.22, fitted on S-BUR's FR_I. S-BUR's own description of the tests and the mechanism:

- **The lubrication circuit was primed, and the engine had stood about an hour.** S-BUR pp. 19-20:
  > "the engine was cranked (without fuel injection) to ensure that the lubrication system was fully primed ... A further hour was then allowed ... After changing to the next fully charged battery and waiting a further hour for temperatures to stabilise, the next cold start attempt was made."

  S-BUR p. 23:
  > "With the tests carried out at one hour intervals and a period of pre-cranking before the first test, it was found that the lubrication system remained primed between tests, especially at lower temperatures. Thus the effect of leaving the vehicle to stand overnight is not simulated, where the engine oil would drain to some extent from the engine, oil pump and filter."
- **The mechanism is the oil-film temperature at the rubbing surfaces, not drained oil.** S-BUR p. 89:
  > "Initially the entire system is at the cold-soak temperature, including the oil at the friction surfaces. At these points, frictional heating causes a rapid rise in oil and metal temperature until equilibrium is reached, causing the initially high level of friction to decay to a steady state value."
- **Bearing-film measurement.** S-BUR p. 98 and Fig. 8.12, a Ford 1.8 IDI crankshaft only, motored at 520 rpm from −20 °C, 10W-30. Text: the film was "about 4 °C warmer than the feed ... after one second". Graph readings (FACT):

  | t (s) | 1 | 10 | 50 | 100 | 200 |
  |---|---|---|---|---|---|
  | Film minus feed (K) | 4 | 10 | 13 | 15 | 16 |

  S-BUR p. 98: "crankshaft frictional losses are linearly related to viscosity evaluated at the measured oil temperature in the journal bearing"; with that viscosity the transient disappears (Fig. 8.13).
- **Bearing thermal model.** S-BUR pp. 103-104, Fig. 8.16: oil film → R_om → a local thermal inertia m_m·c_m → R_mb → block. "Along with the thermal resistances, it sets the rate of decay of initial friction." The quasi-steady total R_ob = 0.07 K/W (p. 102). m_m·c_m is calibrated, and its value is not printed.
- **Size of FR_I against temperature.** S-BUR p. 116: "At −20 °C, initial friction was about twice the steady value; at +40 °C this initial increase was not measurable". FR_I is independent of oil grade and engine type and falls about 10 % from 1000 to 250 rpm. The Fig. 8.4 line (friction-sources.md 2b): 2.1 at −30, 1.8 at −10, 1.37 at 20, **1.0 from 45 °C up**.
- **The plant's form does not reach 1.** MOR's form 1 + 0.55·e^(−T/35) gives 1.175 at 40 °C and **1.042 at 90 °C**, where S-BUR measured no transient. Arithmetic:

  | T_start °C | −30 | −20 | −10 | 0 | 20 | 40 | 45 | 90 |
  |---|---|---|---|---|---|---|---|---|
  | S-BUR line, 1 + 0.01467·(45 − T), never below 1 | 2.10 | 1.95 | 1.81 | 1.66 | 1.37 | 1.07 | 1.00 | 1.00 |
  | MOR Eq. 3.21 | 2.30 | 1.97 | 1.73 | 1.55 | 1.31 | 1.18 | 1.15 | 1.04 |

### 3b. Drain-down after a long stand (S-BUR Fig. 2.4, FACT)

Fig. 2.4, p. 21: −20 °C free starts with the engine **not** pre-cranked, after "a period of conditioning and a lengthy standing time". The first test of each day took **0.53×** the average start time, with a standard deviation of 0.21 against about 0.10 for the later tests. S-BUR p. 21 attributes it to "differences in the state of the lubrication circuit at the start of each test series".

INFERENCE: a drained, unprimed circuit made the cold start shorter, not longer. Less cold oil in the clearances shears less. At −20 °C, drain-down therefore does not add friction. What would confirm it: a motored torque trace of a first versus a primed start at the same temperature. None was found.

### 3c. Time since the last stop

No measurement of whole-engine friction against stop time (seconds to hours) was found in any source I could read (UNKNOWN). Related items only:
- A patent states "an increased breakaway torque may thus also be assumed if the last engine start was a certain period of time ago" (search summary of US 10570870, REPORTED). It gives no times.
- A sliding-bearing study (ResearchGate 346647777, not readable) is REPORTED to show friction falling to running levels within about 1 s after a start.
- A forum post claims cylinder-wall film "stabilizes" about 2 h after shutdown. Forum only, not used.

### 3d. What the sources support for the plant (INFERENCE)

- The start transient is a local-temperature effect (3a). A restart sees the transient only to the extent that the bearing films and the metal next to them have cooled back toward the bulk (lump) temperature since the stop.
- In S-BUR's Fig. 8.16 network the local mass relaxes to the block through R_mb with time constant m_m·c_m·R_mb.
  - Running with a fixed frictional heat input, the decaying mode of that node has the same time constant.
  - So the soak recovery time constant equals the running decay time constant at that temperature, to first order. Friction falling as the film warms shortens the running one a little.
  - S-BUR's running decay τ_FR is 7 s at +40 °C to 36 s at −20 °C (diesel, 1000 rpm, p. 96). MOR's 50 s is the value the plant uses.
- A hot restart after a few seconds therefore gets nearly no transient. A cold restart after a stall keeps most of what it had, and the transient grows back toward the full FR_I(T) over about τ.
- This is a model of a sourced mechanism, not a measured soak curve. What would confirm it: motored friction at 5 s after restarts following stops of 5 s, 30 s, 2 min and 10 min at one temperature.

---

## Recommended plant figures

Battery figures belong to the vehicle (or a bench battery), not the engine. Starter figures belong to the engine (its starter and ring gear). All keys and values are proposals; nothing was changed.

### Starter (engine file)

**Option A: keep the two keys and give a reference line at +20 °C, with the battery terms below moving it with temperature.**

| Key | 5.0 (302) | Duratec 2.5, Cosworth 2.9 | Label and src |
|---|---|---|---|
| `starter_stall_torque` (N·m at the crank) | **375** | **310** | INFERENCE: Bosch DW 12 V 1.4 kW test limits (S-BOSCH-DW A3) and Saab no-load point (S-SAAB-WIS) as a permanent-magnet line; Motorcraft 650 A battery at +10 °C (S-BUR Fig. 4.1); lead 1.09 mΩ (S-BUR p. 34); ring/pinion 157/10 (REPORTED) for the 302, 13 (S-BOSCH-AS typical) for the others (UNKNOWN teeth). Surrogate starter: the Ford/Bosch fitted units' own curves are UNKNOWN; Ford's 14.7 N·m at 5 V minimum (S-F93-START) is 22 % under this line |
| `starter_free_rpm` (crank rpm) | **212** | **255** | INFERENCE, as above |

**Option B: motor-level keys, so the plant computes the line from the battery each step.** Proposed names:

| Key | Value | Label |
|---|---|---|
| `starter_ratio` (ring/pinion) | 15.7 (302); UNKNOWN elsewhere (13 typical) | INFERENCE / REPORTED |
| `starter_kt` (N·m/A at the pinion) | 0.026 | INFERENCE (fitted to minimum torques, S-BOSCH-DW) |
| `starter_ke` (V per pinion rpm) | 0.00337 | INFERENCE (S-SAAB-WIS no-load point) |
| `starter_resistance` (Ω, motor) | 0.0057 at 20 °C | INFERENCE (S-BOSCH-DW locked points) |
| `starter_offset_v` (V) | 0.43 | INFERENCE (same fit); S-BOSCH-AS's 2.4 V brush figure does not fit Bosch's locked data |
| `starter_no_load_current` (A) | 75 | FACT (S-BOSCH-DW limit; Saab 80; Ford 70 ± 10) |
| `starter_magnet_tempco` (/K) | −0.002, about 25 °C | FACT (Bosch via S-AZZ Eq. 3.14) |
| copper coefficient | 0.0039 /K | FACT (S-AZZ p. 8); a physical constant, may sit in code |

### Battery (vehicle file or bench)

| Key | Value | Label |
|---|---|---|
| `battery_ocv` table (degC → V) | −29: 12.0, −25: 12.0, −10: 12.35, 0: 12.68, +10: 12.72 (held above) | FACT (S-BUR Fig. 4.1, Motorcraft 650 A 130 RC, means of five batteries; graph reading) |
| `battery_resistance` table (degC → mΩ) | −29: 7.5, −25: 7.2, −10: 6.3, 0: 6.2, +10: 5.9 | FACT (same). Above +10 °C: hold, INFERENCE |
| `battery_lead_resistance` (mΩ) | 1.09 | FACT for S-BUR's rig; for a car, 1-1.3 mΩ (S-BOSCH-AS 1 mΩ rating basis, 1.3 mΩ in Fig. 4). The Mustang's own value: Ford allows up to a 0.5 V drop on the positive side at normal load (S-F93-START) |
| battery size | 650 A (S-BUR). The 1993 Mustang carried 540 or 460 CCA (S-F93-BATT; which engine got which is UNKNOWN) | Scaling R_b by 650/CCA is INFERENCE |

With Option B, the 302's line comes out at 379 N·m / 211 rpm at +10 °C, 369 / 188 at −20 °C and 359 / 182 at −29 °C (section 2d). A simple cross-check after the change: a 90 °C crank should land near 180 rpm, inside 140-220 rpm.

### Start factor (engine `[oil]`)

1. **FR_I(T) as a table, replacing the exponential:** `oil.start_ratio` = −30: 2.10, −10: 1.81, 20: 1.37, 45: 1.00, and 1.00 above 45 °C. FACT for the points (S-BUR Fig. 8.4 fit, friction-sources.md 2b; S-BUR p. 116 "+40 °C not measurable"). The linear form between them is INFERENCE. This alone removes the +4.2 % at 90 °C.
2. **A soak recovery time, a new key `oil.start_soak` (s): INFERENCE = `oil.start_decay` (50 s)**, from the S-BUR Fig. 8.16 thermal network (section 3d).

   Implementation sketch for whoever builds it: hold the excess E = FR − 1 as plant state.
   - **Turning:** dE/dt = −E / start_decay.
   - **Stopped:** dE/dt = (FR_I(T_lump) − 1 − E) / start_soak.
   - **At power-up after a soak:** E = FR_I(T) − 1.

   This replaces resetting `turning_s` and `turning_start_c` when rpm reaches 0 (`engine.rs` about line 3020).
3. **No drain-down term.** The one observation (S-BUR Fig. 2.4) points the other way at −20 °C, and no magnitude was found (UNKNOWN).

---

## Open

1. **The Ford starters' own curves.** Needed: the Motorcraft starter of the 1989-93 5.0 (type PMGR or positive engagement still unresolved; S-F93-START gives 4 in diameter for 1993), the Duratec 2.5 starter, and the Bosch 95GB-11000 units in the Scorpio. Needed for each: no-load speed, stall torque at a stated voltage, pinion teeth. Documents: Ford's starter test specifications (Ford Rotunda or SPC), Bosch W-001/1000 listing by part number, Motorcraft catalogue.
2. **Ring-gear teeth** for the Cologne/Cosworth 2.9 V6 and the Duratec 2.5; the OEM pinion teeth for the 302 (157 and 10 are REPORTED).
3. **Battery above +10 °C** and at 20 % discharge. S-BUR stops at +10 °C. A temperature-dependent CCA derating table from a battery maker would close it.
4. **Mesh loss between pinion and ring:** not in any source I read. The Bosch DW torques are at the pinion, and S-BOSCH-AS p. 60 notes some standards ignore engagement losses.
5. **A measured petrol V8 or V6 cranking speed against temperature:** none found. S-CHA14 gives only a normalised ratio (0.40 at −30 °C against 20 °C) for an unnamed Volvo petrol engine. SAE J1253 (*Low-temperature cranking load requirements of an engine*) is the standard method; not read.
6. **Soak-time dependence:** no measurement found. The proposed `start_soak` is a model inference; the confirming test is in section 3d.
7. **SI start factor at idle speed:** S-BUR's FR_I is at 1000 rpm and about 10 % lower at 250 rpm (p. 116). Cranking speeds of 80-200 rpm are below that.

## Could not find / could not read

- **Kohler RD-441 workshop manual p. 73** (manualslib): Bosch DW(L) 12 V 1.2 kW characteristic curves at −20 °C with a 66 Ah battery (fetch summary, FACT for the caption only). The curve values are images; the page fetch was refused by this session's permission classifier, including after the coordinator relayed approval.
- **S-BOSCH-AS figures** (Fig. 3 phases of starting, Fig. 4 torque against speed at −20 and −24 °C, Fig. 7 rating comparison): only the extracted text and axis labels were readable. The PDF itself is behind a viewer page.
- **Bauknecht et al., *Batteries* 9 (2023) 176**, cold-cranking of lead-acid at 0, −10, −18 and −30 °C: mdpi.com returned HTTP 403 to fetch and curl. Its abstract (search summary) says the lead-acid batteries passed at −18 °C and failed at −30 °C.
- **SAE J537, SAE J544 (starting motor test procedure), SAE J1253, SAE 2007-01-1967 (cold cranking torque requirement), SAE 2016-01-0893 (oil supply time at very low temperature):** paywalled.
- **Delco PG260 data:** only catalogue entries (pinion 8-12 teeth); no test figures found.
- **manuals.autorepairshq.com** (Chevrolet Tracker 1.4 kW starter: REPORTED 23 N·m locked at 4 V, 980 A; 90 A at 11 V and 3000 rpm no load): the host refused the connection, so these stay REPORTED and unused.
- **Sliding-bearing start-stop friction** (ResearchGate 346647777): not readable (ResearchGate HTTP 403 in earlier sessions).
- **Linköping Scania DL5 thesis** (https://liu.diva-portal.org/smash/get/diva2:853186/FULLTEXT01.pdf): read. It is a 24 V truck battery model with no per-temperature battery values I could use.

---

## Applied in the plant (2026-11-30)

- **Starter, Option A.** Every engine file's `starter_stall_torque` and `starter_free_rpm` now hold the surrogate line of the Recommended section, labelled INFERENCE: 375 N·m and 212 rpm for the 302 (157/10 ring and pinion, REPORTED), and 310 N·m and 255 rpm for every other engine (ratio 13, teeth UNKNOWN). They replace the 230 N·m PLACEHOLDER, whose free speeds had been fitted per engine. Option B, the battery and motor model that moves the line with temperature, is **not built**. By section 2d it would take the 302 to 369 N·m / 188 rpm at −20 °C. That is Open.
- **Start factor.** `[oil.start_ratio]` is S-BUR's table (−30: 2.10, −10: 1.81, 20: 1.37, 45: 1.00). It is linear between the points and held past the ends. It replaces MOR's exponential and the keys `start_gain` and `start_temp_scale`. The plant carries the excess E = factor − 1 as state (`EngineState::start_excess`):
  - E decays over `start_decay` (50 s) while the engine turns;
  - E returns toward `start_ratio(T) − 1` over the new `start_soak` (50 s, INFERENCE, section 3d) while it stands;
  - E is set at once by a declared soak (`set_temperature`, the routine's `engine-temp`).
- **Runs** (A9L on the 5.0):
  - **−20 °C:** cranks at 90-100 rpm (26 rpm before), fires by 0.9 s, leaves crank at 1.9 s, sags to about 570 rpm at 7-8 s with λ about 0.54, then idles at about 790 rpm by 17 s.
  - **20 °C:** cranks at 161 rpm.
  - **Hot restart:** `routines_run_back_to_back` (KOER after a hot restart) passes again, since the start factor is 1.0 above 45 °C.
- **Exposed, open: the GUFB phase reader's `no_pip` rule.** The ledger's `[phase] predicates` test "no PIP yet" as Rpmx4 = 0 or Tslpip > Vpiptm (90 ms). In the strategy, Vpiptm is read only for code 14 with Rpmx4 ≥ 500 rpm (engine-sim-a9l.md section 1.6). A crank under 167 rpm, inside Ford's normal 140-220 rpm, leaves more than 90 ms between PIPs. So the reader shows 1-7 ms KeyOn blips between PIPs while cranking at 161 rpm (20 °C) and 122 rpm (−7 °C). `clear_flood_at_wot_cranking` and `phase_follows_a9l_flags_through_a_cold_start` fail on those blips. The module itself is not affected. What is needed is a signal traced in A9L for "no PIP since power-up". Ppctr was tried and is not one: it counts PIPs since the decel fuel cut ended (A9L_lst.txt 286a-2875, 4edb), and it is not 0 at key-on.
