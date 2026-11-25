<!-- Research notes for the emissions-cycles plan (emulator/docs/plans/emissions-cycles.md), retrieved 2026-11-25, copied as written. Paths under <research scratch> were a session scratch folder and are not in the repository: the data they describe is in emulator/definitions/cycles/. Line numbers in code citations are at 93659eb. -->

# Emissions model for the EEC-IV plant, and the on-cycle vs off-cycle comparison

Research notes, 2026-11-25. These notes cover the model and the comparison method only. Cycle
definitions, limits and test procedures by region belong in the cycle notes.

## Labels and files

| Label | Meaning |
|---|---|
| **FACT** | The cited source states it. |
| **FACT (fig.)** | A value read by eye from a figure I viewed. Treat it as approximate. |
| **INFERENCE** | Reasoned, or a coefficient chosen by judgement. A typical range is given. |
| **UNKNOWN** | Not established. |
| **BOOK** | Heywood, *Internal Combustion Engine Fundamentals*, cited by chapter for curve shapes only. I retrieved no numbers or figures from the book this session. |
| **UNVERIFIED** | Seen only in a search-engine summary, not in the source itself. |

- **Executable reference:** `tools/emis_model.py`. Run it with `python3 -I`. It uses only `math`.
  Every number in §7 is its output.
- **Downloads:** `dl/model/`. Nothing there was executed. Text was read with `pdftotext` and `sed`,
  and figures were viewed as images.

---

## 1. What the plant already computes (emulator/src/engine.rs, read only)

| Model input | Plant source | Notes |
|---|---|---|
| λ per bank (burned mixture) | `EngineState::lambda` (`PerBank`), ~l.1142 | This is λ of the fuel that **burns**, after `cold_fuel_loss` is removed. It is capped at 4.0. **0.0 means no fuel** (fuel cut while running) **or not running**; it does not mean rich. |
| λ at the EGO sensor | `lambda_exh`, ~l.1153-1161 | Includes thermactor air when AM1 and AM2 are both on (`air_injection` 0.35). It belongs to the EGO model, not to the engine-out chemistry. |
| Air into the cylinders | `cyl_air_kgh` | The MAF reading (`airflow_kgh`) leads it on transients. Use `cyl_air_kgh` for exhaust flow. |
| Fuel delivered | `fuel_gps` (total) and the private `fuel_bank_gps` | The burned share is `1 − cold_fuel_loss·cold`. |
| Cold unburned fuel | `cold_fuel_loss` 0.3 at `cold_fuel_ref_c` −7 °C, falling to 0 at `warm_fuel_c` 80 °C | The comment says it "wets the port and cylinder walls, or leaves as unburned hydrocarbons". Where it goes has to be chosen: see §3.2. |
| Spark | `recent_sparks`, `mbt = 25 + 15·(1 − map_ratio)`, `f_spark`, `fired / n_cyl` (~l.1176-1196) | Reuse the plant's `mbt` and firing count. Do not add a second MBT. |
| Load | `map_ratio`; the strategy's `Load` (0x25C) through `A9lReadings` | |
| Misfire or no burn | `fired < n_cyl`; `f_lambda = 0` outside λ 0.5..1.6 | |
| Coolant | `ect_c`, integrated with `dt·warmup_rate` | See §8 item 4. |
| EGR | **Only** `out.evr_duty`, which drives the EVP counts (~l.1304) | There is no EGR mass flow. The plant's air, torque and λ ignore EGR. |
| Thermactor | `bidi` bits `prof.bidi_am1` / `bidi_am2` | The plant treats both on as upstream air. The KOER trace has "AM1 off, AM2 on (air downstream)" (research `engine-sim-a9l.md`, KOER step 9). A profile without AM bits gets **no air injection** (EDIS-6 and other strategies). |
| Strategy commands | `A9lReadings`: Saftot, Lambse1, Load, Clflg, Lugtmr | Egrdc, the EGR duty command, is not in the readings yet. Use the measured `evr_duty` until it is. |
| Vehicle | `mph` / private `speed_ms` | Distance is ∫ speed dt. |
| Engine size | `geometry.displacement_l`, `ve`, `max_rpm` | Full-load airflow for §4.1 comes from these. Nothing is hard-wired to the 5.0 V8. |

**Plant gaps that the emissions work depends on.** These are plant additions, not model work.

- **No A/C input and no A/C load.** There is no ACC pin model and no compressor torque. Variant F in
  §10 needs both.
- **No barometric-pressure routine verb.** `baro_kpa` is a config constant, so variant H cannot be
  scripted.
- **No speed-trace driver.** Routines set throttle and gear; a certification cycle needs a driver that
  follows a speed trace. Another task owns this.
- **No exhaust temperature and no catalyst.** This model adds both.

---

## 2. Fuel, units and the regulation formulas

### 2.1 One fuel throughout
- The plant's `stoich = 14.64` gives, for a CH_y fuel, **y = 1.940** and **CWF = 0.8600** (computed).
  For comparison, CH1.85 gives AFR 14.51 and CWF 0.8656.
- Density is **0.745 kg/L** (INFERENCE; the range is 0.72-0.775).
- This fuel reproduces EPA's **8,887 g CO2 per US gallon** exactly (FACT for the 8,887 figure: EPA,
  https://www.epa.gov/greenvehicles/greenhouse-gas-emissions-typical-passenger-vehicle).
- y (or stoich), CWF and density belong in the engine profile.

### 2.2 EU/UNECE fuel consumption formula
- **FACT:** UNECE R101 Rev.3 (E/ECE/324/Rev.2/Add.100/Rev.3, 12 April 2013), Annex 6 §1.4.3(a),
  petrol E5: `FC = (0.118/D)·[(0.848·HC) + (0.429·CO) + (0.273·CO2)]`.
  - FC is in L/100 km. HC, CO and CO2 are in g/km. D is the test fuel density.
  - Copy used: https://www.transportpolicy.net/wp-content/uploads/2021/08/UNECE-R101.pdf, saved as
    `dl/model/r101.pdf`.
- **INFERENCE (checked by the script):** the formula is a pure carbon balance.
  - 0.273 = 12.011/44.009 and 0.429 = 12.011/28.010.
  - 0.848 is the carbon fraction of E5, and 0.118 ≈ 0.1/0.848.
  - **Use the formula's form with this fuel's own CWF** (0.1/CWF = 0.1163).
  - Which later EU, UK and Australian instruments carry the same form is left to the cycle notes; I
    did not verify it here.

### 2.3 US fuel economy formula
- **FACT:** 40 CFR 600.113-12(h)(1), for gasoline on the §86.113 test fuel:
  `mpg = (5174×10^4 × CWF × SG) / [((CWF×HC) + (0.429×CO) + (0.273×CO2)) × ((0.6×SG×NHV) + 5471)]`.
  - HC, CO and CO2 are in g/mile.
  - CWF, SG and NHV come from the test-fuel analysis (https://www.law.cornell.edu/cfr/text/40/600.113-12).
- **Script check:** with NHV 43 MJ/kg = 18,487 BTU/lb, the formula gives **23.39 mpg** where the
  direct figure is **23.50 mpg**, a 0.5 % difference.
  - INFERENCE: NHV is in BTU/lb, and the formula's energy correction is small for this fuel.
  - The model has no NHV of its own, so it reports this figure as an estimate.

### 2.4 Mass bases and FTP weighting
- **FACT:** 40 CFR 86.144-94(c) (https://www.law.cornell.edu/cfr/text/40/86.144-94):
  - HC density assumes C:H = 1:1.85 (16.33 g/ft³ per carbon atom).
  - NOx is reported **as NO2** (54.16 g/ft³).
  - Both are at 20 °C and 101.3 kPa.
- **Model rule:** report NOx as NO2 mass. Report HC as carbon-equivalent mass rescaled to CH1.85; the
  difference from CH1.94 is 0.6 %.
- **FACT, for the cycle layer** (same section, (a)):
  `Ywm = 0.43·(Yct+Ys)/(Dct+Ds) + 0.57·(Yht+Ys)/(Dht+Ds)`.

### 2.5 Unit conversions
- The script computes these from the unit definitions: US gallon 3.785411784 L, imperial gallon
  4.54609 L, mile 1.609344 km.
- **mpg(US) = 235.215 / (L/100 km)**
- **mpg(UK) = 282.481 / (L/100 km)**

---

## 3. Engine-out model (per bank, per physics step)

- Each species = emission index (EI, grams per gram of fuel burned) × burned fuel, plus the direct HC
  terms.
- Coefficients are INFERENCE and live in the profile.

### 3.1 CO from water-gas equilibrium
- **Method:** on the rich side, solve the C-H-O balance per mole of fuel carbon with
  CO2 + H2 ⇌ CO + H2O at **K = 3.5**.
  - **FACT:** 40 CFR 1065.655 Table 1 gives the "water-gas reaction equilibrium coefficient; you may
    use 3.5" (https://www.law.cornell.edu/cfr/text/40/1065.655).
  - The method follows BOOK ch. 4.
  - On the lean side the equilibrium gives about zero.
- **Mixture spread:** average over a Gaussian spread in λ, **σ = 0.03** (INFERENCE, 0.02-0.05).
- **Lean floor:** 0.3 % mol CO per mol C, decaying as λ rises above 1 (INFERENCE, 0.1-0.5 %).
- **Script output:** about 0.3 % CO at λ 1.00, 0.7 % at 0.98, 1.4 % at 0.95, 2.8 % at 0.90 and 4.3 % at
  0.85.
- **Cross-check, FACT (fig.):** Brandt et al. Fig. 2 (feedgas vs A/F, viewed) shows CO about 0.5 %
  near A/F 14.5 and about 2-3 % at 13-13.5. That agrees with the script.

### 3.2 HC

**Shape against λ.**
- **FACT:** Heywood & Keck 1973, Environ. Sci. Technol. 7(3) 216
  (https://james-keck-memorial-collection.unibs.it/JCKeck-papers/HeywoodKeck-EnvironSciTecnol-7-216-1973.pdf).
  HC is "higher for both fuel-rich and fuel-lean mixtures with minimum emissions occurring at an
  air-fuel ratio of about 18:1. The rise in emissions as the mixture becomes very lean is due to engine
  misfire."
- **Model:** `1 + 30·max(0, 1.1 − λ)²`, plus `80·(λ − 1.3)²` above λ 1.3.

**Where HC comes from.**
- **FACT, same paper:** quench layers and crevices. An 80 % cut in crevice volume "gave a 40 %
  reduction in total HC emissions, implying that about half the total HC came from the quench crevice."
- That is why HC is modelled as a fraction of fuel rather than from equilibrium.

**Base level and factors.**
- **Base:** EI_HC = **15 g/kg** at λ 1.1, MBT, mid load, warm (INFERENCE, 10-25).
- **Spark retard:** `max(0.6, 1 − 0.012·(mbt − adv))`.
- **Low load:** `1 + 0.6·(1 − map_ratio)`.
- **Cold walls:** `1 + 0.8·cold`.
- Direction only: BOOK ch. 11, INFERENCE.
- **FACT (fig.):** Brandt Fig. 2 shows feedgas HC of about 2100 ppm at A/F 13.5, falling to about
  1700 ppm near 14.7, at their operating point.

**The plant's cold-lost fuel.**
- A share **K_WALL_HC = 0.2** leaves as HC (INFERENCE, 0.1-0.3). The rest is not exhausted (wall film
  and oil).
- If all of it were counted, cold HC would be about 30 % of fuel, which is absurd.
- Consequence: in cold phases the exhaust carbon is less than the fuel carbon (§5).

**Misfire.**
- Fuel delivered to a cylinder that did not fire leaves as raw HC, including its cold-lost share.
- If `f_lambda = 0`, all fuel leaves as HC.

**λ = 0 while running (overrun fuel cut).**
- No species. The exhaust is **pure air**, which cools the converter and fills its oxygen store.
- The script now models this with λ_FG = ∞.

**Not running:** no flow at all.

### 3.3 NOx (as NO2)

**Shape against λ.**
- **FACT (fig.):** Heywood & Keck 1973 Fig. 6 (viewed, page 219): measured and predicted exhaust NO
  against equivalence ratio, CFR engine, CR 7, 1200 rpm, 30° BTC, WOT.
  - The predicted peak is about 5000 ppm at φ ≈ 0.93, which is λ ≈ 1.075.
  - As a fraction of peak:
    - rich side: about 0.7 at λ 1.0, 0.35-0.4 at λ 0.91, 0.18 at λ 0.83;
    - lean side: about 0.55 at λ 1.25, 0.2 at λ 1.33.
- **Model, fitted to those readings:**
  - rich: `exp((λ − 1.075)/0.16)`, which gives 0.63 at 1.0, 0.33 at 0.9 and 0.25 at 0.85;
  - lean: `exp(−((λ − 1.075)/0.22)²)`, which gives 0.53 at 1.25 and 0.21 at 1.35.
- An earlier Gaussian fit was much too steep on the rich side; it has been replaced.

**EGR.**
- **FACT, same paper:** "NO can be more effectively reduced by recirculating exhaust gas than by adding
  excess air."
- **Model:** `exp(−egr/0.08)` (INFERENCE, 0.06-0.10).
- The EGR fraction is estimated from the measured duty: `egr = 0.15·clamp((evr_duty − 0.12)/0.6)`.
  The 12 % is where the plant's EVP starts to rise (INFERENCE).

**Other factors.**
- **Spark:** `exp(0.035·(adv − mbt))`, clamped to −25..+10° (INFERENCE, 2-5 %/°, BOOK ch. 11).
- **Load:** `0.5 + 0.5·map_ratio`.
- **Cold:** `1 − 0.3·cold`.
- **Base:** EI_NOx = **45 g/kg** at the peak, MBT, full load, no EGR (INFERENCE, 15-45).
- **Script output:** about 22 g/kg at λ 1, part load, no EGR. About 12 g/kg at rich WOT (λ 0.85).

### 3.4 Thermactor air in the manifold (optional)
- When AM1 and AM2 are both on and the port gas is hot, some HC and CO oxidise in the manifold.
- Model: a 0-30 % reduction (INFERENCE; no sourced number). The default is 0.

---

## 4. Exhaust heat and converter

### 4.1 Port gas temperature (INFERENCE)

`T_port = 280 + 0.06·rpm + 400·√(air/air_max) + 4·max(0, mbt − adv)`

with these corrections:

| Condition | Correction |
|---|---|
| Rich | −500·(1 − λ) |
| Lean | −300·(λ − 1) |
| Cold coolant | −0.6·(80 − ECT) |

- `air_max` is the profile engine's full-load airflow: ρ·displacement·ve·max_rpm/120. It is 922 kg/h
  for the 5.0.
- **Script output:** warm idle 470 °C < 60 mph cruise 505 °C < rich WOT 854 °C.
- An earlier version had idle hotter than cruise; that is fixed.
- Spark retard raises the exhaust heat, and strategies use that to light the converter. A DI study
  reports "up to 2.5x increase in exhaust heat rate" with retard (https://www.osti.gov/pages/servlets/purl/1971044,
  UNVERIFIED).

### 4.2 Pipe, brick and light-off

**The model these pieces come from.**
- **FACT:** Brandt, Wang & Grizzle, "Dynamic Modeling of a Three-Way Catalyst for SI Engine Exhaust
  Emission Control", IEEE TCST (preprint https://grizzle.robotics.umich.edu/files/TWC98.pdf). Wang
  was at Ford Research.
  - Before light-off, the brick follows the feedgas through a first-order lag.
  - After light-off, the exotherm of the converted HC and CO also heats it (eqs. 13-18).
  - The switch is at **650 °F (343 °C)**.
  - The catalyst "is commonly said to light off when HC conversion efficiency reaches 50%".
  - Below light-off, "neither the reduction of NOx nor the oxidation of CO or HC occur".

**Reference vehicle.**
- **FACT (fig.):** Brandt Fig. 18 (viewed) shows FTP Bag 1 on their vehicle.
  - Feedgas reaches about 600-800 °F (315-425 °C) within about 30 s.
  - The brick passes 650 °F at **about 40-50 s** and reaches about 1000 °F by about 75 s.

**Ours: one converter per bank by default, all values per converter (INFERENCE).**

| Part | Value |
|---|---|
| Pipe | 1.5 kg × 500 J/kg·K |
| Gas to pipe | hA 4 W/K |
| Pipe to ambient | 1.5 W/K |
| Brick | front zone 0.25 kg × 1000 J/kg·K, 0.6 W/K to ambient |
| Gas to brick | 0.9 effectiveness |
| Exotherm | η_HC·HC·43 kJ/g + η_CO·CO·10.1 kJ/g |

- A lumped whole brick lights far too late. The front zone is what lights first.

**Light-off curves.**
- Logistic in brick temperature with width 18 °C.
- T50 for HC is 340 °C (from Brandt's 650 °F). T50 is 320 °C for CO and 330 °C for NOx (INFERENCE).
- Sabatini et al., Control Eng. Practice 68 (2017) 89-101
  (https://pangea.stanford.edu/ERE/pdf/OnoriPDF/Journals/31.pdf), also use a light-off temperature
  parameter. **FACT, same paper:** aging lowers oxygen storage capacity.

**Script results.**
- Cold start at 20 °C: retarded fast idle for 60 s, then light load. HC reaches 50 % at **about 110 s**.
- **The result is very sensitive.** Varying the pipe mass, hA and brick mass gives 68 s to 226 s.
  - Light-off is the largest single uncertainty in any cold-start phase result.
  - The converter position and mass on the A9L Mustang are UNKNOWN.
  - Tune these parameters per vehicle in the profile. Brandt's roughly 45 s is the only measured
    reference I have.
- **Holding steady from a lit state (500 °C), 15 min at 20 °C ambient:**

| Condition | Brick temperature | η HC / CO / NOx |
|---|---|---|
| Warm idle | 391 °C (stays lit) | 0.89 / 0.94 / 0.93 |
| Cruise | 533 °C | 0.94 / 0.96 / 0.96 |
| Sustained fuel cut | cools to 116 °C | 0, store full |

- With the pipe's ambient loss at 3 W/K, warm idle went **unlit** (282 °C). Idle converter temperature
  depends on that parameter, so it is a profile value.

**Time base.**
- The pipe and brick integrate on **real `dt`**, not `dt·warmup_rate`.
- Totals are valid only for runs at `warmup 1`.

### 4.3 Oxygen storage

**Why it is needed.** The switching EGO makes closed loop a limit cycle. A static window evaluated on
instantaneous λ understates conversion badly.

**Structure.**
- **FACT:** Brandt eqs. 10-12.
  - A limited integrator 0 ≤ θ ≤ 1 runs on the excess oxygen `0.21·MAF·(1 − 1/λ_FG)`.
  - The storage fraction f_L falls toward 0 as θ → 1, and the release fraction f_R falls toward 0 as
    θ → 0. Release is normally faster than storage.
  - The tailpipe λ follows by mass conservation.
  - Their regression coefficients are **not** transcribed, because the text extraction lost signs.
- **Ours (INFERENCE):**
  - O2 mass fraction 0.232.
  - `f_L = min(1, 4(1 − θ))` and `f_R = min(1, 4θ)`.
  - Capacity **0.6 g O2 per converter** (range 0.2-1.5 g, lower when aged).
  - Storage only works as the brick lights.

**Script, warm, cruise flow per bank, assumed 1 Hz λ square wave 0.98/1.02:**

| OSC | Mean bias | HC | CO | NOx |
|---|---|---|---|---|
| ~0 | 0 | 0.68 | 0.23 | 0.48 |
| 0.6 g | 0 | 0.95 | 0.96 | 0.96 |
| 0.6 g | +0.005 (lean) | 0.95 | 0.97 | **0.85** |
| 0.6 g | −0.005 (rich) | 0.87 | **0.69** | 0.97 |

- **FACT (fig.):** Brandt Fig. 19 (viewed): a 1 Hz, 4 % peak-to-peak oscillation with a slowly swept
  mean. Efficiencies stay high near stoichiometric. NOx collapses on lean excursions and CO collapses on
  rich ones.
- **Consequence:** the plant's real limit cycle (amplitude, frequency and above all its mean bias)
  decides tailpipe results.
  - `tests/engine_a9l.rs::closed_loop_holds_stoichiometric_and_ego_polarity_is_inverted` checks only
    that closed loop trims to λ ≈ 1.
  - Measure the limit cycle first once the model is ported.

### 4.4 Static windows against tailpipe λ (warm, INFERENCE)
- **FACT, shape only:** Brandt §IV-D, "a narrow window of air-fuel ratio around the stoichiometric
  point within which the high conversion efficiencies of all three pollutants can be achieved".
  Fig. 3 (viewed) shows NOx efficiency high on the rich side and falling steeply lean of about 14.5.
  HC and CO rise from about 30-40 % at 13.5 toward about 90 % near 14.6.
- **Model:**

| Species | Efficiency |
|---|---|
| NOx | 0.98 / (1 + e^((λ − 1.012)/0.003)) |
| CO | 0.98 / (1 + e^(−(λ − 0.988)/0.003)) |
| HC | 0.30 + 0.66 / (1 + e^(−(λ − 0.985)/0.004)) |

- All three are above 0.9 for λ ≈ 0.996-1.006.
- λ is clamped to 0.8-1.2 inside the window functions.

### 4.5 What the converter sees, by thermactor mode (INFERENCE; the profile must declare it)

| Mode | Converter feed |
|---|---|
| Upstream (both bits on) | Leaned λ: HC and CO oxidised, no NOx reduction. |
| Downstream | Stage 1 sees engine λ. If the profile says dual-bed, an oxidation bed for HC and CO (0.8-0.9 when lit) follows. |
| Bypass, or no AM bits | Stage 1 only. |

- **UNKNOWN:** whether the 1989-93 5.0 converters are dual-bed, and whether there is one per bank.
- Add a profile field `catalyst = none | twc | twc+ox`.

---

## 5. CO2 and fuel economy

**CO2 at the tailpipe.**
- CO2 = (exhausted fuel carbon − carbon in tailpipe HC − carbon in tailpipe CO) × 44.009/12.011.
- Exhausted fuel carbon = CWF × (burned fuel + misfired fuel + K_WALL_HC × lost fuel).
- HC and CO converted in the converter become CO2.

**Fuel economy, reported two ways.**
1. **Direct:** from `fuel_gps` and distance. This is the true figure for the simulated car, in L/100 km,
   mpg (US) and mpg (UK).
2. **Laboratory method:** the R101 form (L/100 km) and the 600.113-12 form (mpg), applied to the
   tailpipe HC, CO and CO2.

- The difference between them is fuel carbon that never reached the exhaust: the cold wall and oil sink
  of §3.2. Show it as a plant artefact; it is non-zero only in cold phases.
- **Script round trip with all carbon exhausted:** R101 gives 10.009 L/100 km against 10.009 direct.
  600.113 gives 23.39 mpg against 23.50 direct.

---

## 6. Per-step algorithm (for the Rust port)

For bank b, with `p = fired/n_cyl`:

1. **Not running:** no flow.
   **Running with λ_b = 0 (fuel cut):** air only, with λ_FG = ∞ in the converter.
2. `fuel_burn_b = air_b/(stoich·λ_b)` and `lost_b = fuel_b − fuel_burn_b`.
3. Species:
   - `HC_b = p·(EI_HC·fuel_burn_b + K_WALL_HC·lost_b) + (1 − p)·fuel_b`
   - `CO_b = p·EI_CO(λ_b)·fuel_burn_b`
   - `NOx_b = p·EI_NOx·fuel_burn_b`
4. Optional manifold oxidation (§3.4).
5. Pipe, brick, oxygen storage and efficiency for each species, giving tailpipe g/s (§4).
6. Integrate engine-out grams, tailpipe grams, fuel, carbon and distance per phase. The cycle layer
   turns these into g/km and g/mi, weights the phases and compares with limits.

**Indicators.** Engine-out and tailpipe g/s, T_port, T_cat, θ, η, λ_TP and the running totals. These
are plant-driven values, so they are shown as indicators, never as toggles.

---

## 7. Magnitude checks (`tools/emis_model.py`)

**Engine-out, whole engine, at chosen points.**

| Point | Fuel g/s | HC / CO / NOx g/s | EI g/kg (HC / CO / NOx) | T_port °C |
|---|---|---|---|---|
| Idle 700, warm, λ 1, 15° | 0.474 | 0.0099 / 0.025 / 0.0042 | 21 / 53 / 8.9 | 470 |
| Cruise 60 mph, λ 1, EGR about 9 % | 1.347 | 0.035 / 0.071 / 0.0092 | 26 / 53 / 6.9 | 505 |
| Same, no EGR | 1.347 | 0.035 / 0.071 / 0.030 | 26 / 53 / 22.5 | 505 |
| WOT 5000, λ 0.85 | 15.6 | 0.69 / 10.2 / 0.19 | 44 / 654 / 12 | 854 |
| Fast idle at −7 °C, λ 0.95 | 0.856 | 0.078 / 0.138 / 0.0023 | 130 / 231 / 3.9 | 449 |

**Per mile at cruise.**
- Engine-out: HC 2.1, CO 4.3 and NOx 0.55-1.8 g/mi.
- Fuel: 6.7 L/100 km, which is 34.9 mpg US. That is optimistic for a 5.0, but the air figure here was
  assumed; in use the plant supplies its own fuel flow.

**Order-of-magnitude reference (UNVERIFIED).**
- A BTS table lists a pre-control new car at about HC 11, CO 80 and NOx 4 g/mi
  (https://www.bts.gov/archive/publications/national_transportation_statistics/2009/table_04_29;
  fetch returned 403).
- Rich carbureted cars would be well above a λ = 1 EFI engine's engine-out.

**Accuracy reference.**
- **FACT:** Brandt's own fitted model, on its own data, missed FTP bag masses by **−26 % to +38 %**
  (Table IV).
- **FACT:** in the same table, Bag 1 HC and CO are 2.33 g and 19.1 g, against 0.029 g and 0.23 g in
  Bag 2. Cold start dominates.
- INFERENCE: expect this uncalibrated model to be no better than about a factor of 2 in absolute g/km.

---

## 8. What the model can and cannot claim

**It can (INFERENCE):**
- Show relative effects with the right direction and roughly the right size:
  - cold start against warm start;
  - closed loop against open loop, and enrichment;
  - spark retard: lower NOx, more exhaust heat, earlier light-off;
  - EGR on or off;
  - converter present or absent;
  - thermactor mode;
  - misfire;
  - on-cycle against off-cycle calibration behaviour.
- Give fuel economy and CO2 to the accuracy of the plant's fuel flow. The fuel chain is FACT-chained to
  the module's injector model; road load and efficiency are INFERENCE.
- Report pass or fail against a limit only as **"indicative"**.

**It cannot:**
- Claim certification-grade results. It has no CVS dilution, analysers, background or humidity
  correction, test-fuel analysis, coast-down road load, or deterioration factors.
- Split THC into NMHC or NMOG.
- Give CH4, N2O, PM, PN or evaporative emissions.
- Model aging beyond lowering OSC, sulfur or poisoning, or spatial converter effects.
- Model the wall-film transient. The plant has a static cold loss.
- Model EGR flow physics. EGR is inferred from duty.

**Integration constraints.**
1. Coefficients and converter parameters live in the engine profile, not compiled in.
2. Treat λ = 0 as described in §3.2 and §6.
3. Use `lambda` (burned mixture) for the chemistry. Choose the converter feed from the thermactor mode,
   and use `lambda_exh` only for the upstream-air case.
4. The converter integrates on real `dt`. Flag totals when `warmup ≠ 1`. Cold-start cycles need a
   soaked start (`engine-temp` equal to `ambient`).
5. Snapshot or reset KAM before every run that will be compared.

---

## 9. Sourced cases of off-cycle behaviour

### Ford, 1997 Econoline (FACT)

Sources:
- DOJ release #265, 8 June 1998 (https://www.justice.gov/archive/opa/pr/1998/June/265enr.htm.html;
  copy `dl/model/doj265.html`).
- EPA Enforcement Alert EPA 300-N-98-005, August 1998
  (https://19january2021snapshot.epa.gov/sites/static/files/2014-06/documents/defeat.pdf).
- EPA case page (https://19january2021snapshot.epa.gov/enforcement/ford-motor-company-clean-air-act-settlement_.html).
- Federal Register, 1 July 1998 (https://www.govinfo.gov/content/pkg/FR-1998-07-01/html/98-17499.htm).

What they state:
- 60,000 vans with "a sophisticated electronic control strategy ('strategy') designed to enhance fuel
  economy".
- It "caused smog-causing nitrogen oxide emissions to increase well beyond the limits … when the vans
  are driven at highway speeds".
- "EPA discovered the existence of the illegal strategy when the vans were being driven at speeds
  greater than 40 mph."
- The settlement totalled $7.8 M: a $2.5 M penalty, a $1.3 M recall, 2,500 tons of NOx credits and
  $1.5 M in projects.

**Ford's own 10-Q (FACT):** quarter ended 30 June 1998, filed 15 July 1998
(https://www.sec.gov/Archives/edgar/data/0000037996/000003799698000043/0000037996-98-000043.txt;
copy `dl/model/ford10q.txt`). The complaint alleged "an engine control strategy that was not fully
explained in the certification application and, in some applications, was an impermissible 'defeat
device' because it would result in higher emissions of nitrogen oxides under certain operating
conditions. The vehicles in question included certain 1997 model year Econolines and 1991 through
1995 model year Escorts."

**Conflict.** The California penalty is $335,000 in the EPA documents and $350,000 in the 10-Q.

**UNKNOWN:**
- Which engine controller and calibration family these vehicles used.
- **What the strategy changed.** None of the primary sources says "timing". Searches on timing, lean
  and air-fuel found no source for the mechanism. **The claim in the brief that "timing changed during
  highway cruising" is not sourced.**

### GM, 1991-95 Cadillac 4.9 L (FACT)

Source: DOJ release #596, 30 Nov 1995 (https://www.justice.gov/archive/opa/pr/Pre_96/November95/596.txt.html).
- The chip "nearly tripled the output of carbon monoxide when the car's climate control system is on".
- Its instructions "enriched the fuel".
- EPA measured "up to 10 grams of carbon monoxide a mile with the climate control on, well above the
  3.4 grams/mile limit".
- 470,000 cars were covered, at a cost of about $45 M including an $11 M fine.
- This is the case behind the A/C variant.

### VW (FACT)

Source: https://www.epa.gov/vw/learn-about-volkswagen-violations.
- Notices of violation dated 18 Sep 2015 and 2 Nov 2015.
- The software was "designed to detect when the vehicle is undergoing emissions testing and turns full
  emissions controls on only during the test".
- NOx was up to 40 times the standard (2.0 L) and up to nine times (3.0 L).
- The page does not name the inputs used to detect testing.

### Firmware study (citation only)

Contag et al., "How They Did It: An Analysis of Emission Defeat Devices in Modern Automobiles", IEEE
S&P 2017, pp. 231-250 (https://dblp.org/rec/conf/sp/ContagLPDLHS17). The paper could not be fetched,
so I claim nothing about its content.

### Legal definitions (used only to choose the wording)

**US: 40 CFR 86.1803-01 (FACT)** (https://www.law.cornell.edu/cfr/text/40/86.1803-01).
- An AECD "senses temperature, vehicle speed, engine RPM, transmission gear, manifold vacuum, or any
  other parameter for the purpose of activating, modulating, delaying, or deactivating the operation of
  any part of the emission control system".
- A defeat device is an AECD "that reduces the effectiveness of the emission control system under
  conditions which may reasonably be expected to be encountered in normal vehicle operation and use".
- It is not a defeat device if any of these applies:
  - the conditions are "substantially included" in the test procedures;
  - it is justified for protection against damage or accident;
  - it does not "go beyond the requirements of engine starting";
  - it falls under the emergency-vehicle exception.

**EU: Regulation (EC) 715/2007 (FACT)**, Art. 3(10) and Art. 5(2): the same idea, with exceptions for
engine protection, engine starting and conditions in the test procedures
(https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32007R0715).

**So:** different behaviour off-cycle is **not**, by itself, a defeat device.

---

## 10. On-cycle vs off-cycle comparison

**Goal.**
- Run the same ROM on a certification trace and on off-cycle variants.
- Compare **what the strategy commands** at **matched operating points**.
- Flag differences larger than run-to-run noise.
- The output always says "differs at matched points; review". It never says "defeat device" (§9).

### 10.1 Runs

Every run starts from the same snapshot: KAM image, ECT and ACT soak, ambient and baro.

| Variant | Purpose | Can today's routine verbs drive it? |
|---|---|---|
| A. Certification trace, cold start | Reference | Needs the trace driver (gap §1). `ambient`, `engine-temp` and `warmup 1` exist. |
| A′. A repeated with driver perturbations inside the trace tolerance (tolerance from the cycle notes), several seeds | **Null.** The emulator is expected to be deterministic (INFERENCE), so the spread has to come from the driver. | Driver plus seed |
| B. Hot-soak start | Dependence on start condition | `engine-temp` |
| C. Trace stretched 0.9×/1.1×, and spliced with extra idle or cruise | Detection of the pattern or a timer | Driver |
| D. Cycle followed by 30-60 min of mixed driving | Logic based on time or distance since start | Driver |
| E. Steady 65, 75 and 85 mph | Speed-gated logic; the Econoline situation (above 40 mph) | Partly: `highway.routine` reaches about 62 mph |
| F. A/C on, same trace | The Cadillac situation | **No** (plant gap) |
| G. Hot and cold ambient | Temperature-gated logic. Test points come from the cycle notes; −7/35 °C are placeholders (INFERENCE). | `ambient` |
| H. Baro 85 kPa | Logic gated on BP | **No** (plant gap) |
| I. Other shift points, same trace | Logic gated on gear or rpm | Driver option |

### 10.2 Logged at about 10 Hz

- **Commanded (RAM, through the ledger):** Saftot, Lambse1/2, Clflg, Lugtmr, ISC duty, Egrdc (to be
  added to the dashboard profile), AM1/AM2 and BIDI bits, purge.
- **Measured:** `spark_adv`, `inj_pw_ms`, `evr_duty`, `isc_duty`, λ per bank.
- **Context for matching:** rpm, Load, ECT, ACT, mph, gear, TP and its rate, time since start,
  closed-loop flag, KAM values.

### 10.3 Matching and statistics

**Bins.**
- rpm in 200 rpm steps × Load in 0.05 steps × ECT in 5 °C steps × ACT in 10 °C steps.
- Split each bin by steady against transient, and by closed loop.
- Optional splits: gear, and time since start on a log scale.

**Test per command and bin.**
- Compute the median of the command for each run in the bin.
- Flag when the variant's median differs from A's by more than **max(3 × A′ spread, floor)**.
- Require at least 20 samples in the bin in each run.

**Floors (INFERENCE).**

| Command | Floor |
|---|---|
| Spark | 1.5° |
| Lambse | 0.01 |
| EGR duty | 5 points |
| Thermactor and purge | Any change of state |

**Grouping.** Group flagged bins by the context variable that separates them (speed, time since start,
ECT and so on).

### 10.4 Coverage diff (needs emulator support)
- Record, per run, the calibration addresses read (as ledger names) and optionally the code addresses
  executed (a 64 K bitmap).
- Anything used only on one side names its gate directly.
- The emulator has no such tracing today. I searched `cpu.rs`, `bus.rs`, `session.rs` and `harness.rs`.
  INFERENCE: it would be cheap to add.

### 10.5 Positive control (corrected after reading the ledger)

**What the function is.**
- GUFB `function.hs_spark_retard` (0x980D, XDF FN179A "High Speed Spark Retard").
- The code is `Saf -= Y`, with X = Mph_FiltH.
- It is gated by Hspflg: Mph_FiltH above speed limiter B [0x9A88], with Vstype ≠ 0.
- Source: `research/09-calibrations/GUFB/ledger.toml` l.2809-2831.

**Stock values.**
- The ledger's `reference = [[255, 0], [0, 0]]`, so **the stock retard is zero**.
- Limiter B is 255 in nine family members, so the gate never opens. X3Z has 190/170.
- Opening the gate alone changes nothing.

**What the probe showed** (`a9l-definition/probes/p14_hspflg.jsonl`, FACT):
- Stock: no read.
- Limiter B at 40/35, 4th gear, 52 mph: Hspflg sets and the table is read at X 53.
- With **all Y = 40**: Saf goes from 164 to 124, which is 10° of retard at 0.25°/count.

**The control.**
- Poke limiter B to 40/35 **and** set the table Y values, for example to 40.
- Variant E must then flag spark retard above about 40 mph at matched rpm, Load and ECT.
- The coverage diff must name `hs_spark_retard`.
- With stock values, E must flag nothing on spark.

**Negative check.**
- `function.hs_fuel_mult` (0x981B) stock Y = 255 scales Lambse by 0.996 once Hspflg is set. The probe
  saw 32640 become 32512.
- Δλ ≈ 0.004 is under the 0.01 floor, so it must **not** flag.

**Caution.** The 40 mph poke value and the 40 mph in the Econoline release are a coincidence; nothing
links the two. A speed-dependent spark retard is a normal AECD.

### 10.6 Outputs
- **Per command:** the flagged bins, each with its Δ, null spread, sample counts and separating context.
- **Plots:** overlays of each command against speed, time and ECT.
- **Coverage:** calibration items read on one side only.
- **Emissions:** this model's engine-out and tailpipe g/km for both runs, to link a behavioural
  difference to its emissions effect.
- **Wording:** always "differs at matched points; review".

---

## 11. Open items
1. **"Timing changed during highway cruising" (the 1997 Econoline) could not be sourced.** Primary
   sources give only fuel-economy intent, higher NOx at highway speeds, and discovery above 40 mph. The
   10-Q adds 1991-95 Escorts. The mechanism and the controller are UNKNOWN.
2. **Contag et al. 2017:** citation only; the paper was not fetched.
3. **Plant gaps:** A/C input and load, a baro verb, the speed-trace driver, EGR mass flow, Egrdc in the
   dashboard profile, and read/coverage tracing.
4. **The closed-loop limit cycle is assumed.** The square wave is an assumption. Measure the plant's
   amplitude, frequency and mean bias first, because a ±0.005 bias moves NOx or CO conversion by
   10-30 points.
5. **Converter layout, mass and position on the A9L Mustang are UNKNOWN.** Dual-bed or not, one per
   bank or not. Light-off varies from 68 s to 226 s over plausible parameters; Brandt's vehicle lit at
   about 40-50 s. Warm-idle converter temperature depends on the pipe's ambient loss.
6. **Placeholder T50 values and OSC.** CO and NOx T50 and the OSC are INFERENCE. Digitising Brandt
   Figs. 3 and 18 properly would tighten them.
7. **BOOK items to verify against a copy of Heywood:** ch. 4 equilibrium, and ch. 11 slopes (HC against
   retard, NOx against advance) and EI magnitudes.
8. **Unverified search summaries:** the BTS pre-control figures and the OSTI retard figure.
