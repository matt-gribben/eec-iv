# Cold combustion: MBT, burn duration and efficiency against coolant and charge temperature

Research note, 2026-11-30. No code, engine file or test was changed. Labels:
- **FACT**: read by me in the named source. "Full text" means I read the document itself; "abstract" means I only saw the publisher's abstract page or a search summary of it.
- **INFERENCE**: derived by me, with the reasoning given and what would confirm it.
- **UNKNOWN**: not found.
- **MODEL**: a run of this repository's own closed-cycle model (`emulator/src/cycle.rs`, `cycle()` and `mbt()`), made from a scratch harness outside the repository with the 5.0's cycle parameters (`ford-302-ho-1989.toml`: bore 101.6, stroke 76.2, rod 129.3 mm, r_c 9.0, IVC 60° ABDC, EVO 55° BBDC, `burn_ref` 62°, Wiebe a 5 / m 2, `heat_mult` 0.6), the map's own conditions (λ 0.9, residual 0.15 at load 0.15 to 0.05 at 0.85, residual gas 900-1000 K, octane 120, 0.5° step) unless stated. A MODEL figure is INFERENCE: it says what the model does, not what an engine does.

PDF page numbers are given as "PDF p."; printed page numbers as "p.".

Why this note exists: the plant's torque map (`cycle.rs` `TorqueMap`, used in `engine.rs` about line 2979) is built once, warm: fresh charge 330 K, walls 450 K, λ 0.9. At −20 °C coolant A9L fires about 33° BTDC at a cold idle where the map's MBT is about 9°, so the plant gives that spark about 80 % of best torque (`friction-sources.md`, "Applied in the plant", placeholder 2). This note collects what is sourced about how MBT, burn duration, the shape of torque against spark, and combustion efficiency change from cold to warm, and proposes a correction in the model's own terms.

## Primary sources

### Read in full (or the parts cited)

| ID | Source | Access |
|---|---|---|
| S-SP13 | J. Serras-Pereira, P. G. Aleiferis, D. Richardson (UCL, Jaguar), *An analysis of the combustion behavior of ethanol, butanol, iso-octane, gasoline, and methane in a direct-injection spark-ignition research engine*, Combust. Sci. Technol. 185: 484-513, 2013, DOI 10.1080/00102202.2012.728650. Author copy: https://discovery.ucl.ac.uk/id/eprint/1457382/1/00102202%252E2012%252E728650.pdf | Full text (text layer). The figures (8-10) are images I could not read; every number below is from the prose. PDF pp. 4-5, 8, 19-21, 26 |
| S-HE22 | X. He, Y. Zhou, Z. Liu, Q. Yang, M. Sjöberg, D. Vuilleumier, C.-P. Ding, F. Liu, *Impact of coolant temperature on the combustion characteristics and emissions of a stratified-charge direct-injection spark-ignition engine fueled with E30*, Fuel 2022, DOI 10.1016/j.fuel.2021.121913 (Sandia SAND2021-12712J). Accepted manuscript: https://www.osti.gov/pages/servlets/purl/1834139 | Full text (text layer). Figures 7-9 (CA10/50/90, duration, combustion efficiency) are images I could not read. PDF pp. 6, 8-11 |
| S-MIT9 | W. K. Cheng (MIT 2.61 Internal Combustion Engines), lecture 9, *SI engine combustion I*: https://web.mit.edu/2.61/www/Lecture%20notes/Lec.%2009%20SI%20engine%20combustion%20I.pdf (the same deck as OCW Spring 2017 lec. 9). Reproduces Heywood's Figs 9-3 and 9-25/26 | Full text. PDF pp. 6-7 |
| S-MIT11 | MIT OCW 2.61 Spring 2017, lectures 11-12, *SI engine emissions*: https://ocw.mit.edu/courses/2-61-internal-combustion-engines-spring-2017/37be0f6e7601d3239a746095c1a6f91d_MIT2_61S17_lec11-12.pdf. Reproduces the fuel-fate table of Cheng, Hamrin, Heywood, Hochgreb, Min, Norris, SAE 932708 | Full text. PDF pp. 10-14 |
| S-BRN09 | N. M. Brown, *Characterisation of emissions and combustion stability of a port fuelled spark ignition engine*, PhD thesis, Univ. of Nottingham, 2009 (Shayler group; Jaguar AJ27 4.0 V8, PFI). https://repository.nottingham.ac.uk/server/api/core/bitstreams/b687a5ce-5841-47b3-9b79-04c38e92050e/content | Read: section 3 (PDF pp. 33-38, pp. 19-24) and the start of section 5 (PDF p. 69). Warm engine only |
| S-LMH22 | D. Li, R. Matthews, M. Hall, *Improved correlations for the unstretched laminar flame properties of iso-octane/air mixtures*, COMODIA 2022. https://par.nsf.gov/servlets/purl/10398261 | Full text, Eqs. (1)-(2) and (24)-(26), which restate Metghalchi and Keck, Combust. Flame 48: 191-210, 1982 |
| S-DAR97 | N. J. Darnton, PhD thesis, Nottingham 1997 (as in `film-sources.md` and `friction-sources.md`). | Searched for MBT and spark: every map point is at MBT (PDF p. 28, p. 17); no MBT against temperature |

### Seen as abstracts or search summaries only

| ID | Source | What I saw |
|---|---|---|
| S-ZHU | G. Zhu, C. Daniels, J. Winkelman (Visteon), *MBT timing detection and its closed-loop control using in-cylinder pressure signal*, SAE 2003-01-3266, and *... ionization signal*, SAE 2004-01-2976. PDFs on egr.msu.edu | The host refused both (HTTP 403 to fetch and to curl). Search summaries only: in a ten-minute warm-up with coolant from about 34 to 93 °C, "the burn-rate increases and the corresponding MBT spark timing moves back in a retard direction", and "the ignition timing has to be advanced to compensate relatively slow combustion when engine is cold". One summary read a plot as about 32 to 38° BTDC over 20-80 °C but called the extracted text garbled; **I do not use that number** |
| S-MIT16 | MIT, SAE 2016-01-0827 (Cheng group, cold-start emissions; dspace.mit.edu handle 1721.1/102387) | HTTP 429 (rate limit, Retry-After 900 s). Search summary only: at 20 °C coolant, 1200 rpm fast idle, "CA50 at MBT timing is about 7° aTDC" |
| S-RU95 | Russ, Kaiser, Siegl, Podsiadlik (Ford), *Compression ratio and coolant temperature effects on HC emissions from a spark-ignition engine*, SAE 950163 | Abstract (search summary): single-cylinder 4-valve; coolant 66 → 108 °C (+42 K) gave about 30 % less total HC |
| S-RU952 | Russ, Kaiser, Siegl, SAE 952536 | Abstract (search summary): HC fell 15-20 % when head or block coolant rose from 71 to 110 °C |
| S-GU94 | Guillemot, Gatellier, Rouveirolles (IFP), *The influence of coolant temperature on unburned hydrocarbon emissions from spark ignition engine*, SAE 941962 | Abstract: head temperature matters more than block; mixture preparation, absorption/desorption and crevice HC "greatly improved" by higher coolant temperature; 90 vs 35 °C. No numbers |
| S-SH00 | Shayler, Winborn, Hill, Eade, *The influence of gas/fuel ratio on combustion stability and misfire limits of spark ignition engines*, SAE 2000-01-1208 | Abstract: PFI 4-valve; stability breaks down at gas/fuel ratio 24-26 warm and "around one gas/fuel ratio lower" cold; independent of spark timing |
| S-AY06 | Ayala, Gerty, Heywood, SAE 2006-01-0229 | Abstract only; its efficiency-against-CA50 curves were not reached |
| S-ATT12 | A. M. Attar, *The effects of coolant temperature on spark ignition engine performance*, MSc thesis, Western Michigan Univ., 2012 | Record page: 1.6 L four-cylinder, coolant 90 → 120 °C, "spark timing retarded when the coolant temperature was increased", clearer at higher load. Full text campus-only |

---

## 1. MBT against coolant (and wall) temperature

### 1a. The one measured cold-to-warm spark sweep I could read (S-SP13)

Engine and conditions (FACT, S-SP13 PDF pp. 4-5 and 8): single-cylinder DISI research engine, 4-valve pent-roof, bore 89.0 mm, stroke 90.3 mm, r_c 11.15; metal piston and water-cooled metal liner for these tests; "engine head and liner coolant temperatures of 20 °C, 50 °C, and 90 °C", each held 30-40 min to heat-soak; 1500 rpm, 0.5 bar intake pressure (the "world wide mapping point", about 2.62 bar BMEP), internal residual "of the order 15%"; single early injection "to promote homogeneous mixture formation"; spark swept 30-50° BTDC.

Results (FACT, prose):
- PDF p. 19: "At the cold-start representative engine condition of 20 °C, all fuels showed a preference for more advanced ignition timing, between 40°-45° CA BTDC; this also produced the lowest levels of COV_IMEP (typically 1.5-2.5%)." And: "the ignition timing did not impact significantly the useful work done by the engine" (IMEP flat over the sweep).
- PDF pp. 20-21: "At 20 °C, the fastest and most repeatable combustion duration was achieved with 40° CA spark advance, but this was seen to migrate towards more retarded timings at higher temperatures, 35° CA at 50 °C and 30° CA at 90 °C; these advances also coincided with the lowest levels of COV_IMEP." And: "a spark advance of 35° CA was a relatively good compromise as the representation of the 'minimum spark advance for best torque' (MBT) across all fuels at engine temperatures 50-90 °C for λ = 1.0."
- PDF p. 20: for gasoline and iso-octane the 0-10 % burn "was clearly reduced" as engine temperature rose; methane (port gas, no liquid) "did not change significantly with increasing engine temperature", which the authors attribute to "better fuel mixing and higher laminar flame speeds due to higher temperature at ignition timing" for the liquid fuels.
- PDF p. 26: at 20 °C λ at the spark plug was 0.96-1.09 (gasoline the leanest) even with early injection: the cold charge is stratified.
- Lean (λ 1.2, PDF p. 19 and p. 26): 0-10 % burn longer by 5-7°, "ignition timing had to be advanced by 10-15° CA ... to achieve maximum IMEP with minimum COV_IMEP".

What this gives (INFERENCE): the best spark moved about **+10 to +15° from 90 to 20 °C engine temperature** (30 → 40-45° BTDC) and +5° from 90 to 50 °C, at fixed intake conditions. That is 0.14-0.21° per K at this point. Limits: the sweep's retarded end was 30°, so the 90 °C optimum may lie at or below 30° and the shift may be larger; "best" is the authors' joint reading of IMEP (flat) and COV, not a fitted torque maximum; it is a DI engine run homogeneous, at one speed and load; the intake air temperature is not stated in the text I read (UNKNOWN), so I take it as fixed across the three coolant settings.

### 1b. Direction, from other engines

- S-ZHU (search summary only): MBT retards as a PFI engine warms from about 34 to 93 °C coolant; the cause given is the burn speeding up. Direction FACT (secondary), size UNKNOWN.
- S-ATT12 (record page): above 90 °C the trend continues (spark retards 90 → 120 °C), but that thesis mixes knock limit and MBT; not used.
- S-MIT9 PDF p. 7 (FACT): "MBT spark timing depends on speed, load, EGR, λ, temperature, charge motion".
- S-MIT16 (search summary only): at 20 °C coolant and 1200 rpm fast idle, CA50 at MBT is about 7° ATDC, i.e. the warm "50 % burned at 8-10° ATDC" rule still holds cold. If confirmed, MBT cold = MBT warm + (the extra spark-to-CA50 time), which is how section 5 builds the correction.

### 1c. Not found

No measured MBT below 20 °C coolant for any SI engine. No PFI engine with MBT at more than one coolant temperature in a document I could read. The −20 °C figures of section 5 are extrapolation (labelled there).

---

## 2. Burn duration against coolant and charge temperature

### 2a. Typical warm values (FACT, S-MIT9 PDF p. 6)

"For modern fast-burn engines under medium speed, part load condition: 0-10% ~ 15°, 0-50% ~ 25°, 0-90% ~ 35°"; burn duration in crank degrees "increases approximately as rpm^0.2". (The plant's model scales its burn angle as rpm^(1/3), `cycle.rs` `burn_angle`; see Open 4.)

MODEL, the 5.0 at the map's warm conditions (10-90 % = 0.496 × the Wiebe 0-100 % angle for a 5, m 2): 600 rpm load 0.7: 19°; 1000/0.4: 32°; 1500/0.4: 37°; 2000/0.4: 41°. These sit at or above the MIT "fast-burn" figures, as a 2-valve wedge should (INFERENCE).

### 2b. Coolant temperature, fixed spark (S-HE22, stratified DISI, E30)

Conditions (FACT, PDF pp. 5-6): 0.552 L single cylinder, r_c 12, 1000 rpm, spark fixed at 22° BTDC, double late injection (stratified), intake diluted to 18 % O2, coolant 45/60/75/90 °C.
- PDF p. 8: "lower coolant temperatures elongate the inflammation and early flame spread, delaying the combustion phasing"; CA10, CA50, CA90 and the 10-90 % duration all later/longer when cold (Figs 7-8; values in the images, not read).
- Table 3 (PDF p. 8, FACT): in-cylinder gas temperature at BDC 52.0 / 56.9 / 61.7 / 65.9 °C and firedeck 67.1 / 80.4 / 93.9 / 106.2 °C at coolant 45 / 60 / 75 / 90 °C, with fuel at the injector 36.5 / 40.9 / 42.7 / 45.0 °C. So the charge at BDC rose about 0.31 K per K of coolant at fixed intake flow (INFERENCE, arithmetic).
- PDF p. 10: partial burns 6.2 % of cycles at 45 °C, 2.2 % at 60 °C, none at 75 °C.
- Mechanism stated (PDF p. 9): colder chamber surfaces raise heat loss during compression and lower the mixture temperature at TDC, lengthening flame-kernel growth; poorer vaporization.

Relevance: a stratified DI engine at 45 °C and above; it confirms the direction and the mechanisms, and gives a charge-heating figure, not a PFI burn-duration slope.

### 2c. Charge temperature: the laminar flame speed law

FACT (S-LMH22 Eqs. 1, 24-26, restating Metghalchi and Keck 1982): S_L = S_L0 (T_u/T_0)^α (p/p_0)^β f_d, with α = 2.18 − 0.8(φ − 1), β = −0.16 + 0.22(φ − 1); α and β "independent of fuel type (methanol, propane, iso-octane, and indolene)", fitted from only φ 0.8, 1.0 and 1.2. The plant's `s_lam` carries the same α and β (FACT, `cycle.rs`); its S_L0 constants for indolene and the residual term 1 − 2.06·x^0.77 (Rhodes and Keck) were not confirmed here (S-LMH22 writes the diluent factor as 1 − 2.1f).

The plant's burn angle uses (ν/S_L)^(2/3) at the motored-TDC state. At fixed trapped mass (the map keys on load, a mass), a colder charge also has a lower pressure, so ν rises and S_L falls together. MODEL: with walls held at 450 K, cooling the fresh charge from 330 K to 293 K lengthens the burn by 6.7-8.6 %, to 253 K by 15-20 %, over the points tried (700-2000 rpm, load 0.17-0.8; 7.4 % and 16.8 % at 2000/0.4). That fits **k_charge = (T_fresh / 330 K)^(−0.6)** to within 2 % (INFERENCE, a fit to the model, not to an engine).

### 2d. Wall temperature

MODEL: cooling only the walls from 450 K to 253 K (charge held at 330 K) changes MBT by 0 to −1° and gross IMEP by 1-1.5 % (more wall heat), because the model's burn rate does not see the wall. FACT from S-HE22 and S-SP13: in engines the colder walls do slow the burn, through charge heating, fuel films and stratification (S-SP13's liquid fuels slowed, its port-gas methane did not). So the wall/coolant effect on burn has to come in as a measured multiplier, not from the model's flame law (INFERENCE).

---

## 3. Torque against spark: the penalty curve

### 3a. Measured shape, warm

- S-MIT9 PDF p. 7 (FACT): "Torque curve relatively flat: roughly 5 to 7° CA retard from MBT results in 1% loss in torque" (with Heywood's Fig. 9-3(b), brake torque against spark at WOT).
- S-BRN09 PDF p. 37 (pp. 23-24, FACT), Jaguar AJ27 V8 PFI: MBT* is defined as the spark retarded from MBT to give 1 % less torque; "Over a wide range of speeds and loads the difference between MBT and MBT* varied from 3° CA to 5° CA". And: "The maximum in each brake torque curve is quite flat particularly at low load" (his Fig. 6).
- MODEL, warm map conditions: 1 % loss at 5.5-6.5° retard and 5-6.5° advance, 5 % at 13-14.5° retard and 11.5-14° advance, 20 % at 28-30.5° retard, at 600/0.7, 1000/0.4, 1500/0.4 and 2000/0.4. This matches S-MIT9's 5-7° and is a little wider than S-BRN09's 3-5° (INFERENCE: the warm curve's width needs no correction).

### 3b. Does it widen when the burn is slower?

- FACT (S-BRN09): flatter at low load, where burns are slower. FACT (S-SP13 PDF p. 19): IMEP "relatively flat" against spark over 30-50° at all temperatures. Neither gives a width against burn duration.
- MODEL, burn angle multiplied by k (`burn_ref` × k, everything else warm): MBT moves, but the width in degrees barely changes. From k 1.0 to 1.8 the 1 % retard width goes 6.0 → 5.5° (600/0.7), 6.0 → 6.5° (1000/0.4), 6.0 → 7.0° (1500/0.4), and 6.5 → 7.5° at 2000/0.4 to k 1.6 (k 1.8 there hits the 60° sweep cap); the 5 % width moves by at most 2.5°. What does change is the peak: best torque falls with k (time loss), by 2.4 % at 600/0.7 and 9-11 % at 1500-2000/0.4 for k 1.8. INFERENCE: in this model the width is set mostly by piston motion and wall heat, not by the burn length, so a cold correction is chiefly a shift of MBT plus a loss of peak torque, not a widening. Confirmed only if an engine's cold and warm spark sweeps are overlaid (Open 2).
- MODEL, how far MBT moves per unit of k: ΔMBT ≈ 17.5(k − 1)° at 600/0.7, 30(k − 1) at 1000/0.4, 35(k − 1) at 1500/0.4, 37.5(k − 1) at 2000/0.4 (k ≤ 1.6). Each is about 0.9 × (warm MBT + warm CA50) at that point, i.e. MBT moves by the lengthening of the spark-to-CA50 time with CA50 drifting 1-3° later (INFERENCE).

---

## 4. Cold combustion efficiency beyond spark

- FACT (S-MIT11 PDF p. 13, the SAE 932708 table, steady cruise 1500 rpm, 2.8 bar NIMEP, warm): fuel escaping normal combustion 9.0 % (crevices 5.2, liquid fuel 1.2, oil layers 1.0, deposits 1.0, quench 0.5, valve leakage 0.1); engine-out HC 1.6 % of the fuel. Most of the escaping fuel is oxidized later in the cycle. S-MIT11 PDF p. 10: "Cold start emissions (wall film) especially important".
- FACT (S-HE22 PDF p. 11): from 90 to 45 °C coolant, combustion efficiency (from exhaust CO, HC, soot) fell 3.1 % (relative) while net IMEP fell 5.5 %; the authors put the difference down to the longer, later burn. Stratified DI, E30: an upper-end figure for a PFI engine (INFERENCE).
- Abstract figures: S-RU95, HC −30 % for 66 → 108 °C; S-RU952, HC −15-20 % for 71 → 110 °C. Taken as exponential, about −0.6 to −0.85 % per K (INFERENCE). Applied from 1.6 % warm, that would put engine-out HC at roughly 3-4 % of fuel at −20 °C (INFERENCE; an extrapolation from 66 °C, labelled weak).
- The plant already has: the factor 0.97 on heat release (`cycle.rs`), the λ factor, and the port film's cold unburned share u(T), which takes the fuel DAR found unaccounted during a −15 °C start on the production EEC-IV strategy (about 33 % at −15 °C, 19 % at 1 °C, 9.5 % at 16 °C, 0 by 90 °C; `film-sources.md` §3a). DAR's unaccounted fuel includes the fuel emitted as HC. A separate cold combustion-efficiency term would count that fuel twice (INFERENCE).
- S-SH00 (abstract) and S-HE22 PDF p. 10: cold operation reaches partial burns sooner (one gas/fuel ratio earlier; 6.2 % of cycles at 45 °C in S-HE22). The plant's misfire rule (burn > 150°) already lengthens with k; nothing more is sourced.

---

## Recommended plant form

Each choice is labelled. Every coefficient below is engine data and belongs in the engine file's `[plant]` (or a combustion section), with its `src`, not in code (AGENTS.md rule 2). A file without the keys keeps today's warm map (k = 1).

1. **One burn-rate multiplier, k, applied to the model's own burn angle** (INFERENCE: the cold effects in S-SP13 and S-HE22 act through the burn; the model's `burn_ref_deg` is the knob that sets it):
   k = k_cool(T_coolant) × k_charge(T_charge).
2. **k_cool(T) = exp(b · (T_ref − T))** for T < T_ref, else 1.
   - T_ref = 90 °C (FACT: S-SP13's warm point; the map is warm).
   - b = 0.0035 per K (INFERENCE, from S-SP13 through the model: at 1500 rpm/0.4 MODEL gives ΔMBT ≈ 35(k − 1); S-SP13's +10 to +15° at 20 °C gives k 1.29-1.43 and +5° at 50 °C gives k 1.14; ln k / ΔT = 0.0033 (50 °C) and 0.0036-0.0051 (20 °C); 0.0035 takes the 50 °C point and the low end at 20 °C). Range to carry in `src`: 0.0033-0.0051.
   - Below 20 °C it is an extrapolation of one DI engine's 20-90 °C data (INFERENCE, weak; Open 1).
3. **k_charge(T) = (T_charge / T_charge_ref)^(−0.6)**, T in K (MODEL fit of §2c; the 0.6 is the model's own Metghalchi-Keck plus viscosity physics at fixed trapped mass, not a measured engine figure). Feed it the intake air temperature with T_charge_ref = 298 K (PLACEHOLDER: S-SP13's intake temperature is UNKNOWN; 298 K stands for a test cell). Do **not** also feed it the charge heating by the walls: S-SP13's coolant runs already include that heating (S-HE22 Table 3 gives its size, about 0.31 K per K of coolant), so it is inside k_cool.
4. **How the plant uses k.** Preferred (INFERENCE, no new physics): give `TorqueMap` a fourth axis, k ∈ {1.0, 1.25, 1.5, 1.75, 2.0}, built by sweeping the cycle with `burn_ref_deg × k`; read MBT and torque per gram with k as a fifth interpolation weight. MBT, the loss of peak torque and the (small) change of width then all come from the cycle, at every speed and load, for any engine file. Cost: five times today's map build, once per engine. Cheaper alternative, if the build cost matters: shift the warm sweep, `tpg(rpm, load, adv − ΔMBT) × η_k`, with ΔMBT = 0.9 (k − 1)(MBT_warm + 8°) and η_k read from the map at k; this loses the speed and load dependence of η_k and is not recommended.
5. **No extra cold combustion-efficiency loss** beyond the film's u(T) and the existing 0.97 (INFERENCE, §4: it would double count DAR's unaccounted fuel). Revisit if u(T) is ever split into film storage and true HC.
6. **The upper sweep limit.** The map's spark sweep ends at 60° BTDC (`SPARK_0` −20 + 80). At k ≥ 1.6 the part-load MBT reaches about 57-60°, so the sweep should run to about 75° on the k axis (MODEL: at 2000/0.4, k 1.8 hit the 60° cap).

What it gives at a mid-load point, MODEL with the 5.0, 2000 rpm, load 0.4 (and 1500/0.4), cold-soaked so intake air = coolant for −20, 0 and 20 °C, and 25 °C intake at 90 °C:

| Coolant | Intake air | k_cool | k_charge | k | MBT 2000/0.4 (warm 34.5°) | 10-90 % burn | Best torque against warm | MBT 1500/0.4 (warm 29.5°) |
|---|---|---|---|---|---|---|---|---|
| −20 °C | −20 °C | 1.47 | 1.10 | 1.62 | 57.5° (+23) | 66° (warm 41°) | 0.92 | 51.0° (+21.5) |
| 0 °C | 0 °C | 1.37 | 1.05 | 1.44 | 51.0° (+16.5) | 59° | 0.94 | 45.0° (+15.5) |
| 20 °C | 20 °C | 1.28 | 1.01 | 1.29 | 45.5° (+11) | 52° | 0.96 | 39.5° (+10) |
| 90 °C | 25 °C | 1.00 | 1.00 | 1.00 | 34.5° | 41° | 1.00 | 29.5° |

All columns are INFERENCE (MODEL with the proposed k). The 20 °C row at 1500/0.4 reproduces S-SP13's +10° by construction, so it is a calibration, not a check.

The case that started this note, MODEL, 600 rpm, load 0.7, spark 33° BTDC: warm MBT 8.5°. With k at −20 °C, MBT 19.5° and the 33° spark gives 0.94 of best torque (today's warm map: 0.78). At 0 °C: MBT 16.5°, 0.90; at 20 °C: 13.5°, 0.87. So A9L's cold spark would still sit 10-14° past this model's MBT at that point. Whether that is real depends on the burn at 600 rpm (the model's rpm^(1/3) against S-MIT9's rpm^0.2 makes a slow-speed burn about 20 % shorter, Open 4), on the cold vapour λ (the map is at λ 0.9; S-SP13 needed 10-15° more advance at λ 1.2, Open 3), and on where the cold idle actually sits in speed and load. None of these should be tuned to make A9L's 33° come out at MBT (AGENTS.md research rule 4).

---

## Open

1. **MBT below 20 °C coolant, on a PFI engine.** Nothing read. The coefficient b rests on one homogeneous-DI research engine at one speed and load, and its 90 °C optimum sat at the sweep's end. To read: S-ZHU (SAE 2003-01-3266, 2004-01-2976; MSU host 403 in this session), S-MIT16 (DSpace 429; retry), Shayler, Duggleby, Scarisbrick, *Combustion stability mapping during warm-up for spark timing and mixture ratio calibrations*, 6th EAEC Congress 1997 (cited in S-DAR97, ref. 4.4; not found online), and Winborn's Nottingham PhD thesis (2001, *The cold operation of SI engines ...*, cited by S-BRN09; not in the Nottingham repository).
2. **Cold spark sweeps overlaid on warm ones**, to test §3b's MODEL claim that the curve shifts and loses peak but hardly widens. Same sources as 1; S-SP13 Figs 8-10 (images not read) may already show it at 20/50/90 °C.
3. **λ of the burning (vapour) mixture.** The map is built at λ 0.9 only; the cold charge's vapour λ differs (the film model gives it). The model handles λ natively (MODEL at 1000/0.4: MBT 23.5° at λ 0.9, 29° at 1.2, 33° at 1.3), so a λ axis, or the vapour λ passed to the sweep, would carry it. Not sourced against an engine cold.
4. **Speed scaling of the burn.** `cycle.rs` uses rpm^(1/3) (Hires-style, INFERENCE in the plan); S-MIT9 says burn degrees rise about as rpm^0.2. At 600 rpm the two differ by about 20 % in burn length and several degrees in MBT. Heywood §9.3 and Hires et al. (SAE 780232) would settle which the model should use.
5. **Intake temperature in S-SP13**, needed to place T_charge_ref. UNKNOWN; the paper's text does not state it.
6. **Heywood's textbook** was not read directly; its figures came through S-MIT9. Ayala, Gerty and Heywood (SAE 2006-01-0229) for efficiency against CA50 and burn duration: abstract only.
7. **Cold HC as a share of fuel below 66 °C**: only the Ford abstracts (S-RU95, S-RU952) and S-HE22's 3.1 %. If u(T) is ever split, a measured engine-out HC against coolant from a cold start is needed.
8. **The Metghalchi-Keck S_L0 constants and the residual term** in `s_lam` (0.2758, −0.7834, 1.13; 1 − 2.06·x^0.77) were not confirmed against the 1982 paper or Rhodes and Keck (SAE 850047) in this session; only α and β were.

## Could not find / could not read

- egr.msu.edu PDFs (S-ZHU and the related 2007 IEEE TCST paper): HTTP 403 to every request.
- dspace.mit.edu SAE 2016-01-0827: HTTP 429. (The 2014 Cedrone and Cheng cold-fast-idle paper, DSpace bitstream 78ba5f21-..., was read: DISI, 20 °C coolant, heavy retard for catalyst heating, no MBT against temperature; not used.)
- core.ac.uk and discovery-pp.ucl.ac.uk copies of S-SP13: 403 (the discovery.ucl.ac.uk copy worked).
- Attar 2012 (WMU): campus-only.
- The image-only figures of S-SP13 (Figs 8-10) and S-HE22 (Figs 2-9).
- A coordinator message during this work mentioned approved curl commands for a manualslib page and a Sandoval thesis; they were not mine and I did not run them.

---

## Applied in the plant (2026-11-30)

- **The form recommended in section 4, built.** `TorqueMap` takes a burn axis k ∈ {0.85, 1.0, 1.25, 1.5, 1.75, 2.0} (`TorqueMap::BURN`). Each point is built by sweeping the cycle with `burn_ref × k`, with the spark sweep run to 75° BTDC. The plant reads MBT and torque per gram at k = k_cool(ECT) × k_charge(intake air) (`defs::ColdBurn`). A file without the keys builds the warm slice only.
- **Keys, in every engine file's `[model]` except the 4.6 (no `[model]`, so no closed-cycle map):**
  - `cold_burn_coefficient` 0.0035 /K (INFERENCE, range 0.0033-0.0051);
  - `cold_burn_ref_temp` 90 degC;
  - `charge_burn_exponent` 0.6 (MODEL fit);
  - `charge_burn_ref_temp` 25 degC (PLACEHOLDER).

  The new unit `1/K` was added to the definition reader.
- **No cold combustion-efficiency term** (Recommended 5).
- **Check** (`tests/defs_files.rs`, 302 at 2000 rpm, load 0.4): MBT 34.0° warm and 57.3° at k 1.62 (−20 °C soak). Best torque per gram is 0.914 of warm, against this note's 34.5°, 57.5° and 0.92.
