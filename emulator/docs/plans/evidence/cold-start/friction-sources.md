# Engine friction against oil temperature: sourced values

Research note, 2026-11-29. No code or engine file was changed. Labels:
- **FACT**: read by me in the named source. "Full text" means I read the document itself; "abstract" means I only saw the publisher's abstract page or a fetch summary of it.
- **INFERENCE**: derived by me, with the reasoning given and what would confirm it.
- **UNKNOWN**: not found.

Graph readings are my own reads of scanned figures, to about ±0.1 bar or ±0.3 kW on friction and ±3 K on temperature. PDF page numbers are given as "PDF p."; printed page numbers as "p.".

Why this note exists: the plant's rubbing friction (`emulator/src/defs.rs` `PlantFriction`, used at `emulator/src/engine.rs` about line 3003) is Chen-Flynn FMEP = a + b·p_max + c·S_f + d·S_f² with no temperature term, and each engine's `a` is fitted to a warm idle (0.92 bar for the 5.0 V8, 0.66 bar for the 2.5 Duratec). Cold idles therefore run fast (research/05-hardware-io/t4j1-definition/cold-start-plant.md section 4 and section 7 item 2).

## Primary sources

### Read in full

| ID | Source | Access |
|---|---|---|
| DAR | N. J. Darnton, *Fuel consumption and pollutant emissions of spark ignition engines during cold-started drive cycles*, PhD thesis, Univ. of Nottingham, 1997 (Shayler group). **Ford 2 L DOHC 8V SI engine**, measured friction during free warm-ups from −10 and +20 °C. PDF: https://repository.nottingham.ac.uk/server/api/core/bitstreams/d3679b27-dffb-4a58-813a-f13123580fed/content (the same document is `S-DAR97` in the engine files) | Full text. Ch. 6 pp. 56-64 (PDF pp. 67-75); Table 6.1 (PDF p. 132); Table 6.2 (PDF p. 133); Figs 6.1-6.6 (PDF pp. 167-172) |
| MOR | T. J. Morgan, *The modelling of internal combustion engine thermal systems and behaviour*, PhD thesis, Univ. of Nottingham, 2003 (PROMETS, the Nottingham/Ford warm-up model). PDF: https://repository.nottingham.ac.uk/server/api/core/bitstreams/e84e6a01-0a2d-4692-b4fb-001a1aadbd6a/content (record https://eprints.nottingham.ac.uk/12225) | Full text. Section 3.3 pp. 34-38 (PDF pp. 47-51); section 3.7 p. 56 (PDF p. 69); section 5.2.1 p. 81 (PDF p. 94); section 5.4.1 p. 93; Table 3.11 p. 162 (PDF p. 176); Figs 5.33 and 5.36 (PDF pp. 298, 301) |
| BUR | J. A. Burrows, *An investigation into the cold start performance of automotive diesel engines*, PhD thesis, Univ. of Nottingham, 1998 (Ford diesels; one figure pools two Ford SI engines). PDF: https://repository.nottingham.ac.uk/server/api/core/bitstreams/c8d341a0-6871-4733-89e9-ec632f3b1b80/content | Full text. Ch. 7 p. 77 (PDF p. 88); Ch. 8 pp. 90-96 (PDF pp. 101-107); Fig. 7.8 (PDF p. 205); Fig. 8.4 (PDF p. 211) |
| ZAM | J.-P. Zammit, *Managing engine thermal state to reduce friction losses during warm-up*, PhD thesis, Univ. of Nottingham, 2013 (Ford 2.4 L Puma diesel). PDF: https://repository.nottingham.ac.uk/server/api/core/bitstreams/a047dfdc-9783-4663-9570-c8d60c43d0bf/content | Full text. pp. 54-56 (PDF pp. 66-68): Eq. 16-18, Table 2, Fig. 21 |
| ADD | J. E. Addison, *The benefits of thermal management to reduce friction losses in engines*, PhD thesis, Univ. of Nottingham, 2015 (Ford/JLR 2.0 L turbocharged GDI SI engine). PDF: https://repository.nottingham.ac.uk/server/api/core/bitstreams/8a22c91d-34ac-419a-acf7-8654672d3207/content | Full text. Section 2.3 pp. 22-24 (Table 2.1); section 4.1-4.2 pp. 56-61; section 4.9 pp. 84-86 (Tables 4.3, 4.4); Figs 4.12-4.13 p. 76 (PDF p. 77); p. 88 |

### Seen as abstracts or secondary quotes only

| ID | Source | What I saw |
|---|---|---|
| PNH | Patton, Nitschke, Heywood, *Development and evaluation of a friction model for spark-ignition engines*, SAE 890836. https://saemobilus.sae.org/papers/development-evaluation-a-friction-model-spark-ignition-engines-890836 | Abstract (fetch summary): no viscosity or temperature term mentioned. Its terms are reproduced in MOR section 3.3 and DAR Table 6.1. |
| SH03 | Sandoval, Heywood, *An improved friction model for spark-ignition engines*, SAE 2003-01-0725. https://saemobilus.sae.org/papers/improved-friction-model-spark-ignition-engines-2003-01-0725. The MIT S.B. thesis behind it (D. Sandoval, 2002, https://dspace.mit.edu/handle/1721.1/80657) returned HTTP 429 | Abstract (fetch summary): adds "oil viscosity scaling" to the hydrodynamic terms and predicts cold friction about twice warm. ADD p. 23 (FACT, secondary): the Heywood revision uses "a universal value of 0.5" as the viscosity index on hydrodynamic terms only. |
| SL05 | Shayler, Leong, Murphy, *Contributions to engine friction during cold, low speed running and the dependence on oil viscosity*, SAE 2005-01-1654. https://saemobilus.sae.org/content/2005-01-1654 | Abstract (search summary): **four ~2 L diesel engines**, motored, starts from −20 °C, 200-1000 rpm, mostly 10W-30; adapts PNH. Per-component indices quoted in ADD Table 2.1 (below). Not an SI source. |
| SC93 | Shayler, Christian, Ma, *A model for the investigation of temperature, heat flow and friction characteristics during engine warm-up*, SAE 931153. https://saemobilus.sae.org/content/931153 | Abstract (search summary): lumped-capacity warm-up model with friction correlations; no numbers. Christian's 1992 Nottingham PhD thesis (the source of n = 0.19-0.24) is not in the Nottingham repository. |
| SA07 | Shayler, Allen, Leong, Pegg, Brown, Dumenil, *Characterising lubricating oil viscosity to describe effects on engine friction*, SAE 2007-01-1984. https://saemobilus.sae.org/content/2007-01-1984 | Abstract (fetch summary): 2.4 L diesel, −20 to ~60 °C; "effective viscosity" from CCS at −30 °C, HTHS at 150 °C and three kinematic points, as a modified Vogel equation (the form is in ADD Eq. 4.13-4.15). |
| HD89 | Haahtela, Decker (VW), *Present and future fuels and lubricants in cold climate operation*, SAE 890032. https://saemobilus.sae.org/content/890032 | Abstract (fetch summary): 1.3 L engine, warm-up from −10 °C, friction by motoring. Its motored FMEP curve is reproduced in DAR Fig. 6.1(a) (section 1b). DAR's text spells it "Raahtela"; its reference list (DAR ref 6.3) gives Haahtela. |
| CB00 | Cockbill, Bennett (Ford), *The effects of crankcase oil viscosity on engine friction at low temperatures*, SAE 2000-01-2052. https://saemobilus.sae.org/papers/effects-crankcase-oil-viscosity-engine-friction-low-temperatures-2000-01-2052 | Abstract (fetch summary): 2 L 4-cylinder diesel, −20/−25/−30 °C, 30 s cranking then 30 s cold idle; least against most viscous oil cut the initial cranking torque by almost 36 %. |
| 971656 | Shayler, Davies, Scarisbrick, SAE 971656 | Not a friction paper: it is "An audit of fuel utilisation during the warm-up of SI engines" (DAR ref 4.1, film-sources.md section 3c). Not read. |
| HEY | J. B. Heywood, *Internal Combustion Engine Fundamentals* | **Not read.** No copy reachable. |

---

## 1. Measured friction against oil temperature (SI engines)

### 1a. Ford 2 L DOHC 8V, fired warm-ups from −10 and +20 °C (DAR)

Test matrix (DAR Table 6.2, PDF p. 133, FACT): fixed-throttle free warm-ups with constant stoichiometric intake AFR at 1000, 1500, 2000 and 2800 rpm; fully-warm brake loads 20, 50 and 80 N·m; start/soak −10 and +20 °C; oils SAE 10W-30 and 20W-50. Friction is total rubbing plus accessory loss and excludes pumping (DAR pp. 58-59, FACT). The lowest speed is 1000 rpm; **there is no test at a 600-800 rpm idle**.

DAR Fig. 6.3 (PDF p. 169), 10W-30, 2800 rpm, imep 6.5 bar, start 20 °C. Friction power is FACT (graph reading); the FMEP column is INFERENCE (P × 2 / (V_s × N), V_s = 2.0 L):

| t (s) | Oil (°C, measured) | Friction power (kW, measured) | FMEP (bar) | Ratio to the 500 s value |
|---|---|---|---|---|
| ≈5 | ≈18 | 14.5 | 3.1 | 2.46 |
| 50 | ≈25 | 9.3 | 2.0 | 1.58 |
| 100 | ≈34 | 8.7 | 1.9 | 1.47 |
| 200 | ≈53 | 7.5 | 1.6 | 1.27 |
| 300 | ≈68 | 6.8 | 1.5 | 1.15 |
| 500 | ≈93 | 5.9 | 1.26 | 1.00 |

DAR Fig. 6.4 (PDF p. 170), **20W-50**, 2800 rpm, imep 4.1 bar, start −10 °C (FACT, graph reading): 22.7 kW at the start (4.9 bar, INFERENCE), 13 kW at 50 s with oil near 0 °C (2.8 bar), 6.1 kW at 560 s with oil 87 °C (1.3 bar). Cold-to-warm 3.7 at the start and 2.1 at 50 s.

DAR p. 63 (FACT): "The friction power loss at engine start-up is assumed to be 1.5 times the value predicted by equation (6.9). After 50 seconds, the friction power losses are assumed to be fully-dependent on oil viscosity"; for the −10 °C start "the initial friction factor (F) is greater than 1.5 times ... and takes longer than the allowed 50 seconds to decay."

DAR p. 63 (FACT), from Fig. 6.6 (all speeds and loads, −10 °C starts): the slope of ln(friction power ratio) against ln(oil viscosity ratio) "was found to be 0.19 for the 10W/30 oil and 0.16 for the 20W/50 oil". In Fig. 6.6 (PDF p. 172) the points leave the line above ln(viscosity ratio) ≈ 3.5 to 4; those are the first seconds after start. DAR p. 64 (FACT): the comparisons on a Ford Valencia and this Ford 2 L engine "give high confidence in the technique used to scale fully-warm engine friction levels according to oil viscosity."

DAR p. 61 (FACT): Christian validated the same scaling on a Ford 1.1 L Valencia from 20 to 90 °C with 10W-30, and against Haahtela's 1.3 L data, finding measured and predicted friction power "always less than 20%" apart "for temperatures between -10°C and 100°C".

### 1b. VW 1.3 L, motored, against oil temperature (HD89 through DAR Fig. 6.1(a), PDF p. 167)

Motored FMEP is FACT (graph reading of DAR's reproduction). Whether pumping is included, and the oil grade, are UNKNOWN (motored FMEP usually includes pumping). The ratio to 90 °C is INFERENCE, taking 90 °C as midway between the 80 and 100 °C readings:

| Oil °C | 2000 rpm (bar) | 3000 rpm (bar) | Ratio to 90 °C, 2000 rpm | Ratio to 90 °C, 3000 rpm |
|---|---|---|---|---|
| −15 | 3.55 | ≈4.15 | 3.1 | 2.7 |
| 0 | 2.92 | 3.5 | 2.5 | 2.3 |
| 20 | 2.2 | 2.72 | 1.9 | 1.8 |
| 40 | 1.6 | 2.2 | 1.4 | 1.45 |
| 60 | 1.38 | 1.9 | 1.2 | 1.25 |
| 80 | 1.22 | 1.65 | 1.06 | 1.09 |
| 100 | 1.07 | 1.4 | 0.93 | 0.92 |

DAR Fig. 6.1(b) (FACT, graph reading): from 40 to 80 °C oil the crankshaft group (crank, conrods, pistons, rings) falls from 0.80 to 0.40 bar, the oil pump from 0.17 to 0.12 bar, and the camshaft **rises** from 0.24 to 0.31 bar. DAR p. 57 (FACT): "Temperature was found to have the greatest influence on the crankshaft group".

### 1c. Mitsubishi 1.9 L GDI at 1000 rpm, 22 N·m (MOR Fig. 5.33, PDF p. 298)

FACT (graph reading of the "actual" traces): FMEP about 1.2 bar at the start (coolant and oil about 25 °C), about 0.9 bar at 100 s, about 0.75 bar from 300 to 550 s (oil about 50-55 °C). Warm FMEP is not on the plot. MOR p. 93 (FACT): friction "is slightly over-predicted" by PROMETS on this engine. This is the closest SI datum to an idle that I found.

### 1d. Ford/JLR 2.0 L GTDi at 1500 rpm/60 N·m and 1800 rpm/0 N·m (ADD Figs 4.12, 4.13, PDF p. 77)

FACT (graph reading): at 1800 rpm and 0 N·m, FMEP is about 1.4 bar at 60 s and settles at about 0.5 bar by 1000 s; at 1500 rpm and 60 N·m, about 1.0-1.2 bar after the start spike, settling at about 0.35-0.45 bar. The start temperature is not stated near the figures (UNKNOWN; INFERENCE: a test-cell ambient near 20 °C). Friction here is IMEP − BMEP (ADD p. 75, FACT), so whether pumping is in it depends on the IMEP definition, which I did not check. Cold-to-warm about 2.8 at 60 s, which is higher than DAR's 1.6 at 50 s; a modern low-friction engine with a lower warm base (0.5 bar against DAR's 1.26 bar) gives a larger ratio for the same added viscous loss (INFERENCE).

### 1e. What I did not find

- Any SI measurement at a 600-800 rpm idle against temperature (UNKNOWN). The Nottingham SI tests start at 1000 rpm.
- Any SI measurement below −15 °C (UNKNOWN). The −20 and −30 °C data are diesel (BUR, SL05, CB00).
- Ford 5.0 (302) or Duratec V6 friction data at any temperature (UNKNOWN). MOR lists a 2.5 L V6 and a 4.6 L V8 as PROMETS engines (MOR Table 3.10, PDF p. 176, FACT) but gives no friction measurements for them.

---

## 2. Published functional forms and coefficients

### 2a. Global viscosity scaling (Christian; PROMETS; DAR; MOR)

MOR Eq. 3.20, p. 38 (FACT): FMEP_wu = (μ_oil / μ_oil,fw)^n × FMEP_fw, where "μ_oil,fw is the reference oil viscosity at a temperature of 90°C". DAR Eq. 6.9 (p. 60, FACT) is the same with kinematic viscosity ν, and "The reference oil temperature is that at the inlet to the oil pump and is taken as being representative of the mean sump oil temperature."

| Index n | Engine / oil | Source | Label |
|---|---|---|---|
| 0.19-0.24 | "depending on engine type" (SI) | Christian 1992 thesis, quoted in MOR p. 38 and DAR p. 60 | FACT (secondary) |
| **0.19** | Ford 2 L DOHC 8V, **10W-30**, 1000-2800 rpm, −10 and +20 °C starts | DAR p. 63, Fig. 6.6 | FACT (full text) |
| 0.16 | same engine, 20W-50 | DAR p. 63 | FACT |
| 0.24 | 1.6 L Sigma (Ford SI) setting in PROMETS | MOR p. 131 ("the friction index is specified as 0.24") | FACT (a model setting, not a measurement) |
| 0.25-0.32 | Ford diesels | BUR p. 77 | FACT |
| 0.24 | diesel setting | ZAM p. 54 | FACT |
| n = (1 + 0.006 N)^−0.9 | 1.9 TDi, 0-1000 rpm (0.17 at 1000 rpm) | Baylis 1999, quoted in MOR Eq. 5.1, p. 81 | FACT (secondary; diesel) |

MOR pp. 82 and 95 (FACT): a change of n from 0.16 to 0.20 raises the predicted initial FMEP by 9.4 %, and 0.20 to 0.24 by another 10.4 %; "The sensitivity of the model is greater at higher engine speeds and lower start temperatures"; further work is needed "to clarify the dependence of the friction index, n, on engine speed".

ADD p. 56 (FACT): the index is low "as the original correction is applied to the entire friction prediction and not all components of engine friction depend on oil viscosity in the same way".

### 2b. Start transient on top of 2a (Burrows; PROMETS)

- MOR Eq. 3.21-3.22, p. 38 (FACT): C_f0 = 1 + 0.55·e^(−T_oilfeed/35), with T_oilfeed the initial oil temperature in °C; C_f = (C_f0 − 1)·e^(−t/τ) + 1 multiplies Eq. 3.20; "Using a value of τ = 50 seconds provides a reasonable approximation". The same equation is ZAM Eq. 18 (p. 56), attributed to Burrows.
- BUR Fig. 8.4 (PDF p. 211, FACT): the measured initial friction ratio FR_I (friction at 5 s over the quasi-steady value at that temperature) at **1000 rpm**, "Firing and compressed motoring", "All engine types, various oil types", pooled data including the Ford 1.1 L Valencia and Ford 2.0 L DOHC SI engines (BUR p. 92, FACT). Linear fit read from the graph: FR_I = 2.1 at −30 °C, 1.8 at −10 °C, 1.37 at 20 °C, 1.0 from 45 °C up. BUR p. 92 (FACT): FR_I "becomes virtually independent of engine type and oil viscosity grade, and dependent only on test temperature at a given speed".
- BUR p. 93 (FACT): no significant change with speed at or above 500 rpm; at 250 rpm about 12 % lower.
- BUR p. 96 (FACT, diesel P-type, 10W-30): the decay time constant τ_FR rises "from about 7 seconds at +40°C to 36 seconds at -20°C" at 1000 rpm, and is longer at lower speed.
- BUR p. 94 (FACT): FR_I for the crankshaft and pistons is 1.9-2.4, valvetrain 1.0-1.5; the highest values belong to "components which operate predominantly in the hydrodynamic lubrication regime".
- DAR p. 62 (FACT, SI): a factor of 1.5 decaying linearly to 1 over 50 s fitted the 20 °C start; at −10 °C the factor was larger and lasted longer.

| T_oil at start | C_f0 (MOR Eq. 3.21) | FR_I (BUR Fig. 8.4 fit) |
|---|---|---|
| −30 °C | 2.30 | 2.10 |
| −20 °C | 1.97 | 1.95 |
| −10 °C | 1.73 | 1.81 |
| 0 °C | 1.55 | 1.66 |
| 20 °C | 1.31 | 1.37 |
| 40 °C | 1.18 | 1.07 |

(Computed by me from the published equation and my fit reading: INFERENCE in the arithmetic only.)

### 2c. Component-wise scaling on hydrodynamic terms only

- **Sandoval and Heywood (SH03):** index 0.5 on the hydrodynamic terms only (ADD p. 23, FACT, secondary). The reference temperature and oil are UNKNOWN (paper not read).
- **Shayler and Leong (SL05, diesel)**, ADD Table 2.1 p. 24 (FACT, secondary): crankshaft 0.4, piston 0.3, valvetrain 0.7, oil pump 0.3, water pump 0.7, fuel pump 0.5.
- **Addison's local-temperature model** (ADD pp. 60-61 and p. 88, FACT): journal bearings scaled with index 1 (Petroff), each term on its own *local* oil temperature, with no start correction; this "has required a significant increase in the indices used in the viscosity ratios". These indices only apply with local film temperatures, which this plant does not have.

PNH term split for a Ford SI engine (DAR Table 6.1, PDF p. 132, FACT: PNH-model predictions, not measurements, for the 2 L DOHC 8V at 3000 rpm, 30 N·m, total 95.8 kPa). Grouping by lubrication regime is my INFERENCE, following the PNH term names:
- hydrodynamic (main bearing hydrodynamic 4.9 %, turbulent dissipation 4.2 %, conrod bearings 4.4 %, camshaft bearings 5.8 %, piston body 30.7 %, valvetrain oscillating hydrodynamic 0.3 %): **≈ 50 %**;
- boundary or mixed (main seals 2.6 %, rings without gas load 7.6 %, extra from gas pressure 10.1 %, flat follower 4.3 %, oscillating mixed 3.8 %): ≈ 28 %;
- auxiliaries: 21 %.

### 2d. Do 2a and 2c agree? (INFERENCE)

With 10W-30 (section 3) and a hydrodynamic share h = 0.5, Sandoval's form gives 0.5 + 0.5 × (ν/ν90)^0.5 = **2.2 at 20 °C and 5.1 at −10 °C**. DAR's measured global n = 0.19 gives **1.59 and 2.32**. The VW motored data (1b) give 1.8-1.9 and about 2.7. The measured Ford SI data therefore support the global form with n ≈ 0.19 on *bulk sump oil* temperature, plus a start transient; Sandoval's 0.5 on hydrodynamic terms overshoots by about 2× at −10 °C if driven by bulk oil temperature. The probable reason, which ADD p. 61 and ZAM p. 55 both give, is that the oil films at the rubbing surfaces warm much faster than the sump, so a large index on bulk oil temperature over-predicts. What would confirm it: Sandoval's text (its reference temperature and whether its ×2 is at 20 °C or colder).

---

## 3. Oil viscosity against temperature

### 3a. Published constants

Walther (MOR Eq. 3.73, p. 56; ADD Eq. 4.11; FACT): ν = exp[exp(W1 + W2·ln T)] − 0.6, T in K, ν in mm²/s (cSt). MOR's and ADD's typesetting of the unit divisor differs ("10e06" and "100000"); the formula gives cSt with the constants below (INFERENCE, checked: it returns 10.3 cSt at 100 °C for both oils, inside SAE J300's 9.3-12.5 cSt for an SAE 30 grade).

Vogel (MOR Eq. 3.74; ZAM Eq. 17; ADD Eq. 4.12; FACT): μ = k·exp[θ1 / (T + θ2)], T in °C, μ in Pa·s.

| Oil | Walther W1 | Walther W2 | Vogel k (Pa·s) | θ1 (°C) | θ2 (°C) | Source |
|---|---|---|---|---|---|---|
| SAE 10W-30 | 19.0638 | −3.0724 | 5.68×10⁻⁵ | 1171.2 | 126.9 | MOR Table 3.11 p. 162; ZAM Table 2 p. 54 (k in Pa·s) — FACT |
| SAE 5W-30 | 17.9821 | −2.8894 | 7.8×10⁻⁵ | 1180.3 | 133.2 | MOR Table 3.11. MOR prints θ2 as "1332." and k as 0.078 (that is mPa·s); ADD Table 4.4 lists "Bayliss 5W30" as 7.80E-05, 1180, −133. FACT for the values; reading 1332. as 133.2 is INFERENCE from ADD |
| SAE 10W-30 (Bayliss) | — | — | 5.90×10⁻⁵ | 1160 | 125 | ADD Table 4.4 — FACT |
| Ford 913C 5W-30 (factory fill, 2010s GTDi) | — | — | 7.85×10⁻⁵ | 979 | 115 | ADD Table 4.4 — FACT |

These are 1990s-2000s Nottingham test oils, not certified to any particular Ford specification. Which grade a 1989 5.0 or a 1990s Duratec was filled with is not sourced here (UNKNOWN).

### 3b. Computed values and friction ratios (INFERENCE: arithmetic from 3a)

Kinematic viscosity (Walther, cSt) and dynamic viscosity (Vogel, mPa·s):

| T (°C) | −30 | −20 | −10 | 0 | 10 | 20 | 30 | 40 | 60 | 80 | 90 | 100 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 10W-30 ν (Walther) | 7265 | 2579 | 1068 | 502 | 261 | 149 | 91 | 59 | 29 | 16.3 | 12.8 | 10.3 |
| 5W-30 ν (Walther) | 3779 | 1527 | 702 | 359 | 201 | 121 | 77 | 52 | 27 | 15.9 | 12.7 | 10.3 |
| 10W-30 μ (Vogel) | 10082 | 3255 | 1275 | 579 | 295 | 165 | 99 | 63 | 30 | 16.3 | 12.6 | 9.9 |
| 5W-30 μ (Vogel) | 7371 | 2674 | 1144 | 556 | 299 | 174 | 109 | 72 | 35 | 19.9 | 15.5 | 12.3 |

Quasi-steady friction ratio FMEP(T)/FMEP(90 °C) = (ν/ν90)^n, Walther:

| T (°C) | −30 | −20 | −10 | 0 | 10 | 20 | 30 | 40 | 60 | 80 | 100 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 10W-30, n = 0.19 (DAR) | 3.34 | 2.74 | **2.32** | 2.01 | 1.77 | **1.59** | 1.45 | 1.34 | 1.17 | 1.05 | 0.96 |
| 10W-30, n = 0.24 | 4.58 | 3.58 | 2.89 | 2.41 | 2.06 | 1.80 | 1.60 | 1.44 | 1.22 | 1.06 | 0.95 |
| 5W-30, n = 0.19 (n not measured for 5W-30) | 2.95 | 2.49 | 2.14 | 1.89 | 1.69 | 1.53 | 1.41 | 1.31 | 1.15 | 1.04 | 0.96 |

Using Vogel instead of Walther moves the 10W-30, n = 0.19 ratio to 1.63 at 20 °C and 2.41 at −10 °C (a 2-4 % difference). μ against ν differs only by the oil's density, about 5 % across the range, which changes the ratio by about 1 % at n = 0.19 (INFERENCE).

---

## 4. Oil temperature against coolant temperature during warm-up

All values FACT (graph readings of measured traces) unless marked.

| Engine, condition | Source | Coolant / oil (°C) at the times shown | Lag oil behind coolant |
|---|---|---|---|
| Ford 2.0 L Puma **diesel at idle**, 1000 rpm, 3 N·m, start ≈17 °C | MOR Fig. 5.36(a), PDF p. 301 | 250 s: ≈40 / ≈18 (sump flat for the first ~250 s); 500 s: ≈49 / ≈30; 1000 s: ≈62 / ≈45; 1500 s: ≈72 / ≈57; 2000 s: ≈80 / ≈68; 3000 s: ≈86 / ≈79 | ≈20 K at 250-500 s, ≈15 K at 1000-1500 s, ≈7 K at 3000 s |
| Mitsubishi 1.9 L GDI (SI), 1000 rpm, 22 N·m, start ≈25 °C | MOR Fig. 5.33(a), PDF p. 298 | 250 s: ≈60 / ≈45; 500 s: ≈74 / ≈55; 750 s: ≈83 / ≈67; 1000 s: ≈91 (thermostat) / ≈76; 1500 s: 91 / ≈86 | 15-20 K until the thermostat opens |
| Ford 2 L DOHC 8V (SI), 2800 rpm, imep 6.5 bar, start 20 °C, 10W-30 | DAR Fig. 6.3, PDF p. 169 | 100 s: ≈62 / ≈34; 130 s: ≈80 / ≈40; 200 s: ≈88 / ≈53; 300 s: ≈88 / ≈68; 450 s: ≈88 / ≈88 | ≈30-40 K at 100-150 s |
| same, imep 4.1 bar, start −10 °C, 20W-50 | DAR Fig. 6.4, PDF p. 170 | 100 s: ≈25 / ≈10; 200 s: ≈70 / ≈32; 300 s: ≈90 / ≈52; 560 s: ≈90 / ≈86 | ≈15 K at 100 s, ≈40 K at 200 s |

MOR p. 93 (FACT): "the experimental sump oil temperature experiences a delay in warming up, due to the thermal inertia and slow mixing of the oil, which results in an initial period of steady or slightly decreasing oil temperature." The sump reading also depends on where the thermocouple sits.

What the error is if the plant drives friction off its single lump (`ect_c`, which follows the coolant sensor) — INFERENCE, from the table above and section 3b with 10W-30 and n = 0.19:
- **In the first seconds after a soaked start the error is nil**: oil, coolant and metal all sit at the soak temperature. The T4J1 cold-start checks (seconds after the start) are in this regime.
- During a warm-up at or near idle, oil runs 15-20 K behind coolant from about 1 to 15 minutes. With coolant at 40 °C and oil at 20 °C the plant would take 1.34 where the engine has 1.59, under-predicting friction by about 16 %. With coolant at 60 °C and oil at 40 °C, 1.17 against 1.34, about 13 % low. Near the thermostat the lag shrinks to under 10 K and the error to a few percent.
- At higher speed and load the lag reaches 30-40 K (DAR), so the plant's friction would fall early by up to about 25 % in the middle of the warm-up.
- What would confirm the idle figures for an SI engine: a logged idle warm-up with sump-oil and coolant temperatures. Only the diesel trace above is at a true idle.

---

## 5. Mapping onto the plant's Chen-Flynn terms

The plant's terms at a warm idle (INFERENCE: arithmetic from the engine files):

| Engine | Idle | S_f (m/s) | a | b·p_max | c·S_f | d·S_f² |
|---|---|---|---|---|---|---|
| 5.0 V8 (stroke 76.2 mm) | 672 rpm | 1.71 | 0.92 | ≈0.07 (`defs.rs` comment) | 0.085 | 0.003 |
| 2.5 Duratec (stroke 79.5 mm) | 739 rpm | 1.96 | 0.66 | ≈0.07 | 0.098 | 0.004 |
| 5.0 V8 | 3000 rpm | 7.62 | 0.92 | 0.1-0.4 | 0.38 | 0.06 |

At idle `a` is about 80-85 % of the plant's rubbing friction. Scaling only the speed terms c and d with viscosity, as a "hydrodynamic part", with n = 0.19 would add about 5 % to idle friction at 20 °C and under 20 % at −30 °C, against +59 % and +234 % for the measured whole-engine ratio (section 3b). It cannot reproduce section 1.

Which terms are physically viscous is not decidable from Chen-Flynn (INFERENCE):
- Chen-Flynn's `a` is not "boundary friction". Here it was fitted at one warm-idle point and absorbs everything at idle that the other terms miss: hydrodynamic bearing and skirt losses at idle speed, ring tension, seals, valvetrain, accessories, and any offset in the plant's torque map (the engine files label it "friction and accessories together").
- PNH's hydrodynamic terms scale with speed (bearings with N, the piston skirt with S_p^0.5; MOR Eq. 3.11-3.16). Chen-Flynn's linear `c` term is closer to them, but its value here (0.05, an example value) is not fitted to either engine.
- `b·p_max` (gas loading of the rings) is mixed/boundary in PNH and is not scaled in SH03. DAR's n = 0.19, though, was fitted to *total* friction including gas loading and accessories ("Data from the gasoline engines were collected with all normal ancillaries in place", BUR p. 92, FACT).

Because DAR's n is a fit to the whole friction of a Ford SI engine against sump-oil viscosity, the form that uses the measured coefficient without inventing a split is to scale the plant's whole rubbing FMEP (a + b·p_max + c·S_f + d·S_f²) by one factor. The pumping term (1 − MAP/baro) stays unscaled: DAR's friction excludes pumping (DAR pp. 58-59, FACT).

Risk (INFERENCE): because `a` was fitted to make the plant's own torque map idle on the ROM's air, any error in that map is in `a` too, and it gets scaled with temperature along with the real friction. The T4J1 note measured a slope of about 0.23 % torque per rpm and −22 rpm for +5 % loss (cold-start-plant.md section 4). A ×1.6 to ×2.0 friction at 20 °C is a much larger change than the "hair" by which the checks fail. INFERENCE: the strategies' cold idle air (more air at low ECT) exists to carry this extra friction, so the change should be checked against the ROM's own cold air schedule rather than expected to land on the old margin.

---

## 6. Cold cranking (optional; diesel only)

- BUR Fig. 7.8 (PDF p. 205, FACT, graph reading): Ford 2.2 L P-type diesel, **decompressed** (no compression work), 10W-30. At −20 °C: about 2.2 bar at 100 rpm, 3.1 bar at 200 rpm, 3.8 bar at 300 rpm, about 5 bar from 700 to 1000 rpm. At +85 °C: about 1.1 bar at 100 rpm and 0.8 bar from 200 to 1000 rpm. Ratio at 200 rpm: about 3.9 (INFERENCE).
- BUR p. 90 (FACT): with 20W-50, "initially high friction (here, up to 8 bar at -10°C)" falls to a base level that "falls from about 3½ bar at +5°C to 1½ bar at +60°C".
- CB00 (abstract): the most against the least viscous oil changes initial cranking torque by about 36 % at −20 to −30 °C (2 L diesel).
- SI cranking friction at 100-250 rpm: **UNKNOWN**. Diesel bearings and rings are larger, so these values are an upper bound for a gasoline engine of similar size (INFERENCE).

---

## Recommended plant form

Each choice is labelled. Everything engine- or oil-specific belongs in the engine or vehicle file, not in code (AGENTS.md rule 2).

1. **Scale the whole rubbing FMEP, not the pumping term** (INFERENCE, section 5):
   FMEP_rub(T, t) = [a + b·p_max + c·S_f + d·S_f²] × R(T_oil) × C_f(t).
2. **R(T) = (ν(T) / ν(T_ref))^n** (FACT for the form: DAR Eq. 6.9, MOR Eq. 3.20):
   - T_ref = 90 °C (FACT, DAR and MOR). This matches the plant's warm-idle fit of `a` only if that fit was taken at about 90 °C lump temperature (to be checked against the fitting runs).
   - n = 0.19 for 10W-30 (FACT, DAR measured on a Ford SI engine, 1000-2800 rpm). For 5W-30, n is UNKNOWN; use 0.19 labelled INFERENCE.
   - ν(T) from the Walther constants of section 3a (FACT), read from the file as the oil's two constants.
   - Proposed file keys (names only, for whoever implements): `friction.visc_index` (n), `friction.visc_ref_temp` (90 °C), and the oil's `walther_a` and `walther_b` in whichever file holds the service fill. Both keys absent means R = 1, today's behaviour.
3. **Start transient C_f** (INFERENCE that an SI engine at idle follows it): C_f = 1 + (C_f0 − 1)·e^(−t/τ), C_f0 = 1 + 0.55·e^(−T_start/35), τ = 50 s (FACT: MOR Eq. 3.21-3.22; ZAM Eq. 18; fitted mostly on diesel data, though BUR Fig. 8.4 pools two Ford SI engines at 1000 rpm). BUR's τ_FR (7 s at +40 °C to 36 s at −20 °C, diesel, 1000 rpm) is the alternative if τ should depend on temperature. Keep C_f as a separate, switchable key: it is the least certain part, and it drives the first seconds that the cold-start checks look at.
4. **Oil temperature = the lump temperature for now** (INFERENCE, with a stated error): nil error in the first minute after a soak; 13-16 % under-prediction of friction in the middle of an idle warm-up (oil 15-20 K behind coolant); up to about 25 % at higher load. A separate oil node with its own heat capacity (the engine files already carry `oil_volume`) would remove this. The lag data in section 4 can check it.

Resulting cold-to-warm ratios for 10W-30 (5W-30 in brackets), INFERENCE from the sourced form:

| Condition | ≈20 °C soak | ≈−10 °C soak |
|---|---|---|
| Quasi-steady, R only | **1.59** (1.53) | **2.32** (2.14) |
| At the start, R × C_f0 | 2.08 (2.00) | 4.0 (3.7) |
| 5 s after start (C_f with τ = 50 s) | 2.04 | 3.8 |
| Measured, for comparison | DAR 2.0 L (Ford, 2800 rpm): 1.58 at 50 s, 2.46 at ≈5 s. VW 1.3 L motored: 1.8-1.9 | DAR 2.0 L (20W-50): 2.1 at 50 s (oil ≈0 °C), 3.7 at start. VW 1.3 L motored: ≈2.7 |

---

## Open

1. **No SI friction data at a 600-800 rpm idle against temperature.** All Nottingham SI data start at 1000 rpm. Whether n holds at idle is UNKNOWN; Baylis's diesel fit says n rises as speed falls (MOR Eq. 5.1). To read: SL05 (SAE 2005-01-1654, 200-1000 rpm, diesel); Leong's 2004 Nottingham PhD thesis (*Investigations of friction losses in automotive internal combustion engines*, not found in the repository).
2. **n for 5W-30** is not measured (DAR measured 10W-30 and 20W-50 only).
3. **Which oil grade** the 5.0 (1989) and the 1990s Duratec were filled with: not sourced in this note. Source: the owner's or workshop manual's lubricant specification.
4. **Sandoval and Heywood's full form** (reference temperature, oil, which terms, the "×2" temperature): SAE 2003-01-0725 or the MIT thesis (DSpace HTTP 429 in this session; retry).
5. **Christian 1992 thesis** (the SI source of n = 0.19-0.24): not in the Nottingham repository; SC93 (SAE 931153) is its paper, paywalled.
6. **SI cranking friction at 100-250 rpm below 0 °C**: UNKNOWN; only diesel (section 6).
7. **Oil-to-coolant lag at an SI idle**: only a diesel idle trace and an SI 1000 rpm/22 N·m trace (section 4). A logged SI idle warm-up with a sump thermocouple would close it.
8. **The temperature at which each engine's `a` was fitted** (the 120 s and 200 s warm-idle runs named in the engine files) needs checking against T_ref = 90 °C before R is applied.
9. **Heywood's textbook** was not read.

---

## Applied in the plant (2026-11-29)

- **Keys:** `[oil]` in each engine file the plant runs:
  - `walther_w1`, `walther_w2`, `viscosity_exponent` and `reference_temp`, all four or none;
  - `start_gain`, `start_temp_scale` and `start_decay`, all three or none.

  Every file carries the same 10W-30 figures (the grade is a PLACEHOLDER). `reference_temp` is
  88 °C for the 5.0 and the Duratec, where `a` was fitted to a warm idle run from engine-temp 88
  (open item 8), and 90 °C elsewhere.
- **Code:** `crate::defs::OilFriction` (`ratio`, `start_factor`; viscosity clamped to −40..150 °C).
  It is applied in `engine.rs` to the engine's own Chen-Flynn friction only. The start clock
  (`EngineState::turning_s`, `turning_start_c`) runs from when the crank begins to turn.
- **Not applied to the stand-in line** (0.97 + 0.15·kRPM, used where a file leaves `a`
  UNKNOWN: the 4.0, the 3.8 SC, the YB, the 4.6). That line is a total motored friction that
  already holds pumping and the accessories (section 5 scales rubbing only), and no source
  splits it. Scaled whole, it put ANY1, T4J1 and ANTI 300-620 rpm under their cold idle 5 s
  after a −7 °C start, and FTE1 could not crank at −30 °C (run, 2026-11-29). Those engines keep
  no temperature term until their friction is fitted.
- **Result** (runs):
  - RUTH's cold start and after-start idle now meet their checks; both were open.
  - A9L (the 5.0, its own coefficients) cranks at 165 rpm at 20 °C, 96 at −7 and 26 at −20,
    against 194 and 170 for the Duratec at 20 and −7. The 5.0's checks at −20 °C and its
    cranking phases miss.
- **Two placeholders the cold friction exposes:**
  1. **The starter.** `starter_stall_torque` 230 N·m is S-F93-START's minimum at 5 V on a
     bench, not a 12 V figure. `starter_free_rpm` was chosen so the line meets the warm (90 °C)
     cranking loss at about 200 rpm. A sourced 12 V torque-speed curve per starter is needed.
  2. **Cold combustion.** The torque map is the closed cycle at warm conditions. At −20 °C, A9L
     fires 33° BTDC where the map's best-torque spark is about 9°, so the plant gives that spark
     80 % of best torque (run, 2026-11-29). A cold charge burns more slowly and wants more
     advance; A9L's cold spark is the ROM's own statement of that. The map has no charge or
     wall temperature axis. Burn duration against coolant and charge temperature is open.
