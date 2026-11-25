<!-- Research notes for the emissions-cycles plan (emulator/docs/plans/emissions-cycles.md), retrieved 2026-11-25, copied as written. Paths under <research scratch> were a session scratch folder and are not in the repository: the data they describe is in emulator/definitions/cycles/. Line numbers in code citations are at 93659eb. -->

# Emissions test cycles: speed traces, test sequences and gear-shift rules

Research for adding emissions-test "routines" (UK, EU, US federal + California, Australia) to the
EEC-IV/EEC-V emulator. Retrieved 2026-11-25. Labels: **FACT** = the cited source states it;
**INFERENCE** = my reasoning; **UNKNOWN** = not established from a primary source.

Rebuild / re-verify (python only, nothing executed from downloads):

```
python3 -I <research scratch>/tools/build_traces.py <research scratch>/emis
python3 -I <research scratch>/tools/check_traces.py
python3 -I <research scratch>/tools/cmp_r154_wltc.py <research scratch>/emis
```

`build_traces.py` parses the downloaded primary texts (in `../dl/`, one directory per source),
asserts contiguous 1 Hz time bases, diffs each against EPA's own .txt renditions, asserts the WLTC
checksums exactly, and writes `tools/build_report.txt`. `tools/check_traces.py` checks every CSV against
published duration / distance / speed figures (output saved in `traces/check_output.txt`): **0 failures,
9 KNOWN mismatches** (all explained in section 6). A KNOWN check passes only while the computed value
stays at its documented (pinned) value, so a corrupted trace still fails. `tools/cmp_r154_wltc.py`
diffs the WLTC CSVs sample-for-sample against the UN R154 tables in ADR 111/00: 0 differences. Distances are trapezoidal integrals of the 1 Hz
samples (identical to the rectangular sum here because every trace starts and ends at 0).

## 1. Files

| File | Cycle | Unit | Rows (t range) | Primary source | Computed distance / avg / max |
|---|---|---|---|---|---|
| us_udds.csv | EPA UDDS (LA-4) | mph | 0..1372 | 40 CFR 86 App I(a) | 7.450 mi, 19.55 mph, 56.7 mph |
| us_ftp75_drive.csv | FTP-75 drive trace (bags 1-3, soak NOT included) | mph | 0..1874 | built from App I(a); identical to EPA ftpcol.txt | 11.041 mi, 21.21 mph |
| us_hwfet.csv | HWFET / HFET | mph | 0..765 | 40 CFR 600 App I | 10.257 mi, 48.27 mph, 59.9 mph |
| us_us06.csv | US06 (SFTP) | mph | 0..600 | 40 CFR 86 App I(g) | 8.008 mi, 48.05 mph, 80.3 mph |
| us_sc03.csv | SC03 (SFTP, A/C) | mph | 0..600 | 40 CFR 86 App I(h) | 3.580 mi, 21.48 mph, 54.8 mph |
| us_im240.csv | IM240 (US I/M) | mph | 0..239 | 40 CFR 51 Subpart S App E | 1.959 mi, 29.4 mph over 240 s, 56.7 mph |
| nedc_ece15.csv | ECE-15 urban, manual gearbox | km/h | 0..195 | DERIVED from UN R83 Annex 4a Table 1 | 1.0183 km |
| nedc_eudc.csv | EUDC, manual gearbox | km/h | 0..400 | DERIVED from UN R83 Annex 4a Table 2 | 6.9549 km, 62.59 km/h, 120 |
| nedc_full.csv | NEDC 4xECE + EUDC, sampling from engine start (Euro 3+) | km/h | 0..1180 | DERIVED, R83 Annex 4a | 11.028 km |
| nedc_full_pre2000_40s.csv | NEDC with 40 s post-start idle (91/441/EEC = Euro 1; Euro 2 by inference) | km/h | 0..1220 | DERIVED, 91/441/EEC | 11.028 km |
| nedc_ece15_auto.csv, nedc_eudc_auto.csv, nedc_full_auto.csv | NEDC automatic-gearbox form | km/h | as above | DERIVED, R83 Annex 4a 6.1.3.2 | 1.0057 / 6.9139 / 10.937 km |
| nedc_eudc_lowpower_epa.csv | EUDC for low-powered vehicles (90 km/h) | km/h | 0..400 | EPA rendition (see 6.4) | 6.609 km |
| wltc_class3b.csv | WLTC Class 3b | km/h | 0..1800 | Reg (EU) 2017/1151 Annex XXI Sub-Annex 1 (UK retained) | 23.266 km, 46.53 km/h, 131.3 |
| wltc_class3a.csv | WLTC Class 3a | km/h | 0..1800 | same | 23.194 km |
| wltc_class2.csv | WLTC Class 2 (bonus: low-power cars) | km/h | 0..1800 | same | 22.649 km, max 123.1 |

Every CSV begins with `#` comment lines naming its source URL and licence, then `time_s,speed_<unit>`.
Units are kept as published (US: mph; UN/EU: km/h). 1 mile = 1.609344 km.

## 2. United States (federal) and California

### 2.1 FTP-75 (UDDS + soak + hot 505)
- FACT: "The FTP consists of one Urban Dynamometer Driving Schedule (UDDS) as specified in paragraph (a) of appendix I to 40 CFR part 86, followed by a 10-minute soak with the engine off and repeat driving through the first 505 seconds of the UDDS. Note that the UDDS represents about 7.5 miles". The first 505 s is the transient portion, the rest the stabilized portion. — 40 CFR 1066.801(c)(1)(i), https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-1066/subpart-I/section-1066.801
- FACT: cold start after "a minimum 12-hour and a maximum 36-hour soak"; hot start follows the cold start "by 10 minutes"; bag/particulate split: first 505 s of the cold test, remainder of cold test (including shutdown), hot start test. — 40 CFR 86.135-12(a), https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-86/subpart-B/section-86.135-12
- FACT (EPA guidance, draft; note the text says shift points "must match the 10 Hz drive schedule +/- 1 second" while its own example uses ±0.1 s — internally inconsistent): the FTP driver's trace is "the first 1369 seconds of the 1372 second UDDS followed by the first 505 seconds"; cold phase 0-505, transient 505-1369, hot start 1369-1874 on the trace clock; "t= 15.0 (put trans in gear)". — EPA ssguide.txt, https://www.epa.gov/sites/default/files/2015-10/ssguide.txt (labelled "Draft Guidance")
- FACT: if engine starting is part of the test, start sampling before starting the engine and "Initiate the driver's trace when the engine starts." — 40 CFR 1066.425(d)(2), https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-1066/subpart-E/section-1066.425
- FACT: ambient (20 to 30) °C. — 40 CFR 1066.801(d)(1).
- Routine sequence (INFERENCE from the above): cold soak 12-36 h at 20-30 °C → key on/start at t=0 (sampling already running) → drive us_ftp75_drive.csv t=0..1369 (bag 1 0-505, bag 2 505-1369) → engine OFF at 1369 → 600 s engine-off soak (not idle: do not insert zero-speed rows) → restart, drive file t=1369..1874 (= UDDS 0..505) as bag 3. Optional bag 4 = repeat UDDS 505..1369 (1066.801 allows a full second UDDS).
- FACT: speed tolerance ±2 mph of the highest/lowest trace point within 1 s; excursions allowed under 2 s; full-power operation acceptable when the vehicle cannot keep up. — 40 CFR 86.115-78(b), 1066.425(b).
- FACT: CARB LEV III test procedures (2015+ MY) apply 40 CFR 86 Subpart B, list "86.115-78 EPA urban dynamometer driving schedules" and "Appendix I to Part 86 – Urban Dynamometer Schedules", i.e. California certification uses the same traces. — CARB "California 2015 and Subsequent Model Criteria Pollutant Exhaust Emission Standards and Test Procedures…", as amended 9 Sept 2021, https://ww2.arb.ca.gov/sites/default/files/2022-04/ldtps_2015%2BCP&2017%2BGHG_MY_leviii_12_21_ac.pdf

### 2.2 HWFET (HFET)
- FACT: "about 10.2 miles of rural and freeway driving with an average speed of 48.6 mi/hr and a maximum speed of 60.0 mi/hr" — 40 CFR 1066.801(c)(5). Our App I trace gives 10.257 mi, 48.27 mph over 765 s, max 59.9 (see 6.2).
- FACT: precondition by one HFET run, idle 15 s in gear, then run the HFET again with sampling; engine off at the end. — 40 CFR 1066.840(b),(c). EPA ssguide: warm-up 0-765, sampled 780-1545 on the trace clock.
- FACT: fueleconomy.gov (DOE/EPA): Highway 60 mph top, 48.3 mph average, 10.3 mi, 12.75 min. — https://www.fueleconomy.gov/feg/fe_test_schedules.shtml

### 2.3 US06 and SC03 (SFTP, federal and California)
- FACT: US06 is "a single, 600 second test"; preconditioning then "a 1 to 2 minute idle period that proceeds directly into the US06"; optional split: seconds 0-130 and 495-596 = US06 City bag, 130-495 = US06 Highway bag. — 40 CFR 86.159-08(a), https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-86/subpart-B/section-86.159-08 ; 1066.831(a).
- FACT: US06 "represents about 8.0 miles of relatively aggressive driving". — 1066.801(c)(2).
- FACT: SC03 is "a single, 600 second test"; preconditioning, then "a 10 minute vehicle soak (engine off)", then the SC03 with A/C on; nominal 95 °F, 100 grains water/lb dry air, 850 W/m² solar load. — 40 CFR 86.160-00(a). Place in gear 15 s after start (3 s before first acceleration); engine off 2 s after the last deceleration; soak 9-11 min. — 1066.835(c)(6),(d)(1)-(2).
- FACT: SC03 "about 3.6 miles of urban driving with the air conditioner operating". — 1066.801(c)(3).
- FACT: California composite for LEV III SFTP: Composite = 0.28 × US06 + 0.37 × SC03 + 0.35 × FTP (NMOG+NOx and CO). — CARB LEV III TP above, Eq. 1.
- INFERENCE: US06/SC03 entered Appendix I with the SFTP rule (Appendix I history cites 61 FR 54901, Oct. 22, 1996). These cycles post-date the EEC-IV era; FTP-75 is the cycle an EEC-IV car was certified on.

### 2.4 IM240 (US state inspection & maintenance)
- FACT: trace in 40 CFR 51 Subpart S Appendix E ("Transient Test Driving Cycle"), 57 FR 52987, Nov. 5, 1992; driver's-trace excursions judged per 86.115-78(b). — https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-51/subpart-S/appendix-Appendix%20E%20to%20Subpart%20S%20of%20Part%2051
- FACT (EPA page): "While no longer required for EPA certification, the IM240 may be useful for Inspection and Maintenance programs." — https://www.epa.gov/vehicle-and-fuel-emissions-testing/dynamometer-drive-schedules
- Published figures: only a secondary source found (DieselNet: 240 s, 1.96 mi, 29.4 mph, max 56.7 mph, https://dieselnet.com/standards/cycles/im240.php); the CFR trace matches (1.9585 mi; 29.38 mph over 240 s). Primary EPA IM240 technical guidance (EPA420-R-00-007) not retrieved: UNKNOWN wording.

### 2.5 US manual-gearbox shift practice
- FACT: "All test conditions, except as noted, shall be run according to the manufacturer's recommendations to the ultimate purchaser" provided they are representative of in-use; manual transmissions "shall be shifted in accordance with procedures which are representative of shift patterns that may reasonably be expected to be followed by vehicles in use, in terms of such variables as vehicle speed or percent rated engine speed"; accelerator released during each shift; decelerations in gear, clutch engaged, no gear change; for decelerations to zero the clutch is depressed below 15 mph (24.1 km/h) or on roughness/imminent stall; idles under 1 min in gear with clutch disengaged (first idle and idles over 1 min may be neutral, in gear ≥5 s before the idle ends). — 40 CFR 86.128-79, https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-86/subpart-B/section-86.128-79
- FACT: EPA example shift files exist (5-speed FTP/HWFET/US06) and shift points are submitted against the 1 Hz CFR schedule "linearly interpolated to 10 Hertz", "+/- 1 second" (its worked example shows ±0.1 s; inconsistent). — EPA ssguide.txt (draft guidance).
- INFERENCE for the sim: the US routine takes a per-vehicle shift schedule (speed thresholds per gear, up/down) as a profile input; there is no regulatory formula.

## 3. EU / UNECE / UK type approval

### 3.1 NEDC (ECE-15 ×4 + EUDC) — Euro 1 to Euro 6b/c (pre-WLTP)
- FACT: Part One = 4 × elementary urban cycle (Table 1), Part Two = extra-urban cycle (Table 2). ECE-15: 195 s, average 19 km/h, "Theoretical distance covered per cycle: 1,013 km", 4,052 km for four. EUDC: 400 s, 62,6 km/h, 6,955 km, max 120 km/h, max accel 0,833 m/s², max decel −1,389 m/s². Total test "19 minutes and 40 seconds", optional unsampled pause ≤ 20 s between Parts. — UN Regulation No 83 (06 series, Suppl. 1) para 5.3.1.2.1 and Annex 4a 6.1-6.1.2, OJ L 42, 15.2.2012, https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:42012X0215(01) ; same figures in Directive 91/441/EEC Annex III Appendix 1, https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:31991L0441
- FACT: the regulation defines NEDC as operation tables (acceleration, speed range, durations, cumulative time, gear), not as a 1 Hz table. The CSVs are DERIVED by linear interpolation of each operation between its start and end cumulative time; gear-change operations hold speed.
- FACT (Euro 1 start, 91/441/EEC; INFERENCE that Euro 2 / 94/12/EC kept it, since 98/69/EC is the act that deletes it): "The engine must be kept idling for a period of 40 seconds. The first cycle must begin at the end of the aforesaid period of 40 seconds at idle." and "Sampling begins at the beginning of the first elementary urban cycle". — 91/441/EEC Annex III 6.2.2 and 7.1.
- FACT (40 s deletion): Directive 98/69/EC recital 12 ("deletion of 40 s") and Annex III item 30: "The first cycle starts on the initiation of the engine start-up procedure"; "Sampling begins (BS) before or at the initiation of the engine start-up procedure". New-type approvals from 1 January 2000 (M ≤ 2 500 kg, N1 class I), registration from 1 January 2001. — https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:31998L0069 Art. 2(2),(3). Same wording in R83 Annex 4a 6.4.1.2 and 6.4.6.
- FACT: 98/69/EC Annex III item 31 corrects the English Table III.1.2 operation 23 to "35-10" (used here) and item 32 deletes the low-powered EUDC (sections 4-4.3, Table III.1.4).
- FACT (pre-conditioning): for PM, three EUDCs 6-36 h before the test (PI indirect-injection may use one Part One + two Part Two), then soak at 20-30 °C for ≥ 6 h until oil and coolant are within ±2 K of room temperature. — R83 Annex 4a 6.3.1.
- FACT: tolerances ±2 km/h and ±1 s; larger speed excursions allowed at phase changes if ≤ 0,5 s each. — R83 Annex 4a 6.1.3.4-6.1.3.5.

### 3.2 NEDC manual-gearbox rules (fixed shift points)
- FACT, from Table 1/Table 2 gear column (R83 Annex 4a): ECE-15: idle 6 s neutral (PM) + 5 s first gear clutch out (K1); 0-15 km/h in 1st; 15-32/35 in 2nd; 35-50 in 3rd; decel 50→35 in 3rd, 2 s change 3→2 at 35, 35→10 in 2nd; clutch out (K) below 10 km/h; idles = 16 s PM + 5 s K1; last idle 7 s PM. EUDC: 20 s K1, 1st to 15, 2nd to 35, 3rd to 50, 4th to 70, steady 70 in 5th, 70→50 decel "4 s in 5 + 4 s in 4", 50 steady and 50→70 in 4th, 70 and above in 5th, final 50→0 clutch disengaged K5, final 20 s PM. Gear changes take 2 s at constant speed.
- FACT: if max speed in 1st < 15 km/h, use 2nd/3rd/4th (urban) and 2nd-5th (EUDC); also when the handbook says start in 2nd or 1st is a crawler gear. Vehicles that cannot follow: full throttle until back on the curve. Overdrive (driver-actuated): off in Part One, on in Part Two. Footnote: additional gears "according to manufacturer recommendations" for > 5-speed boxes. — R83 Annex 4a 6.1.3.1, 6.1.3.3, Table 2 note (2).
- FACT: urban decelerations foot off accelerator, clutch engaged, clutch disengaged at the higher of 10 km/h or the speed corresponding to engine idle; EUDC final decel clutch disengaged at 50 km/h; brakes used if the deceleration is too slow; at a stop: neutral, clutch engaged. — R83 Annex 4a 6.4.4.
- FACT (automatic gearbox): highest gear (Drive); "the gear-change points shown in Tables 1 and 2 … shall not apply; acceleration shall continue throughout the period represented by the straight line connecting the end of each period of idling with the beginning of the next following period of steady speed." — R83 Annex 4a 6.1.3.2 (= 91/441/EEC Annex III 2.3.3). The `_auto` CSVs apply this to accelerations only; decelerations keep the tabled form (INFERENCE: the text addresses accelerations only).

### 3.3 WLTC / WLTP — Euro 6 under Reg (EU) 2017/1151 (UK retained); EU start dates not fetched here (UNKNOWN from primary text)
- FACT: class by power-to-mass (rated power / (mass in running order − 75 kg)): Class 1 ≤ 22 W/kg, Class 2 > 22 and ≤ 34, Class 3 > 34 W/kg; Class 3a v_max < 120 km/h, Class 3b v_max ≥ 120 km/h. Phases: Low 589 s, Medium 433 s, High 455 s, Extra High 323 s. — Reg (EU) 2017/1151 Annex XXI Sub-Annex 1, paras 2-3.4, UK retained version (legislation.gov.uk, version as at 2022-12-31), https://www.legislation.gov.uk/eur/2017/1151/annex/Sub/1
- FACT: Table A1/13 1 Hz checksums (sum of speeds): 3b Low 11 140,3 / Medium 17 121,2 / High 25 782,2 / Extra High 29 714,9 / Total 83 758,6; 3a Medium 16 995,7 / High 25 646,0 / Total 83 496,9; Class 2 Total 81 536,9. All reproduced exactly per phase and in total by the CSVs (asserted in build_traces.py).
- FACT: the WLTC CSVs are identical sample-for-sample (1801/1801 for 3b, 3a and Class 2) to Tables A1/3-A1/12 in Australia's ADR 111/00, whose Appendix A is "Text based on UN Regulation No. 154 (Revision 1, Amendment 2)" (02 series); its Table A1/13 checksums are also identical. — https://www.legislation.gov.au/F2024L00446/asmade/2024-04-15/text/original/epub/OEBPS/document_1/document_1.html ; check: tools/cmp_r154_wltc.py.
- FACT: cycle modifications exist and depend on the vehicle: downscaling (Class 3: seconds 1533-1762, factor from r_max = P_req,max / P_rated with r0 0,867, a1 0,588, b1 −0,510, applied when f_dsc > 0,010) and capped-speed cycles for v_max below the cycle maximum. — Sub-Annex 1 paras 8-9. The CSVs are the base (unmodified) cycles.
- UN GTR No 15 (ECE/TRANS/180/Add.15 and amendments) was not fetched; UN R154 tables were checked via ADR 111/00 (above). The UK text's metadata names the EU consolidation 02017R1151-20200125 as its base (FACT, legislation.gov.uk XML metadata).

### 3.4 WLTP manual-gearbox shift calculation (Sub-Annex 2 / R154 Annex B2)
Sources: Reg (EU) 2017/1151 Annex XXI Sub-Annex 2, UK retained version (as substituted by Reg (EU) 2018/1832), https://www.legislation.gov.uk/eur/2017/1151/annex/Sub/2 ; and UN R154 Annex B2 as published in ADR 111/00 (link above). GTR 15 Annex 2 not fetched. The two texts were compared; differences are listed at the end of this section.
- FACT, inputs the sim must supply: P_rated, n_rated, n_idle (warm, neutral, 1 min average, rounded to 10 min⁻¹), number of gears ng, (n/v)_i per gear, road load f0/f1/f2, test mass TM, full-load power curve P_wot(n) from n_min_drive_set (or lower) to n_max, optional ASM (≤ 50 %, authority approval).
- FACT, derived values: n_max1 = n_95_high (highest speed with 95 % rated power), n_max2 = (n/v)(ng_vmax) × v_max,cycle, n_max3 = (n/v)(ng_vmax) × v_max,vehicle, n_max = max of the three; ng_vmax from intersecting road-load power with P_wot reduced 10 %; n_min_drive = n_idle in 1st; 1,15 × n_idle for 1→2 transitions; 0,9 × n_idle otherwise in 2nd; n_idle + 0,125 × (n_rated − n_idle) for gears > 2 (manufacturer may raise, up to 2×).
- FACT, per second j: P_required = (f0 v + f1 v² + f2 v³)/3600 + 1,03 × a × v × TM/3600 with a_j = (v_{j+1} − v_j)/(3,6 Δt); n_i,j = (n/v)_i × v_j (v < 1 km/h: idle, neutral, except 1st gear clutch out 1 s before a pull-away); possible gears satisfy n_min_drive ≤ n ≤ n_max1 (n_max2 for gears ≥ ng_vmax) and, for gear > 2, P_available = P_wot(n) × (1 − (SM + ASM)) ≥ P_required with SM = 10 %; initial choice = highest possible gear; pull-away in 1st only.
- FACT, definitions (para 4): acceleration phase = more than 2 s with v ≥ 1 km/h and monotonic increase; deceleration phase = more than 2 s with v ≥ 1 km/h and monotonic decrease. Correction rules, UK text:
  - (a) a one-step-higher gear (n+1) needed for only 1 s with the same gear (n) before and after, or one of them one step lower, is corrected to n (i−1,i,i−1 → i−1,i−1,i−1; i−1,i,i−2 → i−1,i−1,i−2; i−2,i,i−1 → i−2,i−1,i−1).
  - (a cont.) in accelerations at v ≥ 1 km/h each gear is held ≥ 2 s (1,2,3,3,3,3,3 → 1,1,2,2,3,3,3), not applied to downshifts in an acceleration; no gear skipping in accelerations, except a 2-gear upshift into a constant-speed phase lasting > 5 s.
  - (b) downshift needed during an acceleration (gear i_DS): from the start point (last previous i_DS second, or start of the acceleration if all earlier gears > i_DS), find the latest 10 s window containing i_DS for ≥ 2 consecutive or ≥ 2 individual seconds; between start and the last i_DS in that window, all gears > i_DS become i_DS; after it, one-step 1 s downshifts are removed; for a two-step downshift, gears ≥ i_DS up to the last i_DS become i_DS + 1 (also applied over the whole acceleration if no qualifying window exists). Not applied to gear 1.
  - (c) a gear i used for 1-5 s, with the gear before one step lower and the gear after one or two steps lower (or before two lower and after one lower), is corrected to the maximum of the gears before and after (requires i−1 ≥ i_min).
  - (d) no upshift at the transition from acceleration/constant speed into a deceleration if the gear after the deceleration is lower than the upshifted gear (worked example in the text); if a 2-gear upshift occurs there, only 1 gear is allowed. No upshift within a deceleration phase.
  - (e) during deceleration, gears > 2 are used while n ≥ n_min_drive; gear 2 within a short trip while n ≥ 0,9 × n_idle (at the end of a short trip while n ≥ n_idle); clutch disengaged below n_idle; a 1 s gear between two ≥ 3 s gear sequences becomes gear 0 (clutch out); a 2 s gear becomes 0 for the first second and the following gear for the second (5,4,4,2 → 5,0,2,2); chains of 1-2 s sequences collapse to i,i,i,0,i−2,i−2 / i,i,i,0,i−3,i−3, with second-step rules for extreme transmissions (j,0,i,i,i−1,k etc.); the manufacturer may request the lower gear instead of gear 0 for downshifts up to 3 steps (recorded).
  - (f) if the last gear > 0 before a stop phase is used for ≤ 2 s, use gear 0 with neutral and clutch engaged (4,0,2,2,0 → 4,0,0,0,0; 4,3,3,0 → 4,0,0,0); no downshift to 1st in those decelerations.
  - Para 5: apply 4(a)-(f) sequentially over the whole trace; re-check the resulting sequences **three times**; report the average gear for v ≥ 1 km/h to 4 decimals (a verification value).
- FACT, differences found in UN R154 Annex B2 (ADR 111/00 text) versus the UK text: 4(a) is applied to the whole trace **twice** before 4(b)-(f); acceleration phase requires "strictly monotonic" increase and v ≥ 1.0 km/h; the 4(b) window search works **forward** from the correction start point (UK text: backwards from the end of the acceleration); the no-upshift-into-deceleration rule also triggers if a gear in the first two seconds after the deceleration is lower or is gear 0; para 5 re-checks **twice** (UK: three times); idle speed rounded per R154 para 6.1.8. Constants match (SM = 10 %, kr = 1.03, ASM ≤ 50 %, n_min_drive factors 1.15 / 0.9 / 0.125, n_95_high).
- INFERENCE: implementable as an offline pass over the CSV trace given the engine profile ([plant] full-load curve, ratios, road load), producing a per-second gear and clutch column; pick one text (R154 for "current UN", UK-retained for "UK/EU as retained") and record which, since the gear sequences can differ.

### 3.5 UK
- FACT: UK type approval kept the EU texts as retained law; the WLTC tables above are from the UK-retained Reg 2017/1151 (legislation.gov.uk). INFERENCE: NEDC applied in the UK through the EU directives (70/220/EEC as amended) during EU membership, so UK routines = EU routines.
- FACT: the UK MOT (periodic roadworthiness) emissions test is a static test, not a drive cycle: for catalyst cars, raise to 2 500-3 000 rpm and read CO, HC, lambda, then idle (450-1 500 rpm) CO; basic-test limits CO ≤ 0,2 % and HC ≤ 200 ppm at fast idle, lambda 0,97-1,03, CO ≤ 0,3 % at idle; non-catalyst example limits CO 3,5 %, HC 1 200 ppm; readings must be exceeded for ≥ 5 s to fail; visible smoke check at ~2 500 rpm for 20 s. — DVSA MOT inspection manual, section 8.2.1, https://www.gov.uk/guidance/mot-inspection-manual-for-private-passenger-and-light-commercial-vehicles/8-nuisance . The full-catalyst test and vehicle-specific limits use DVSA's data book (UNKNOWN values per vehicle).

## 4. Australia

- FACT: Department of Infrastructure "Summary of emission requirements for new petrol passenger cars in Australia" (Aug 2022), https://www.infrastructure.gov.au/sites/default/files/documents/summary-of-emission-requirements-for-new-petrol-passenger-cars-in-australia-august2022.docx — test method by standard:
  - ADR 26 (1/1/72): idle CO test, 4.5 % by vol.
  - ADR 27 (1/1/74): "ECE 'Big Bag'".
  - ADR 27A/27B/27C (1976, 1982, 1983): "US '72 FTP" (2,1 HC / 24,2 CO / 1,9 NOx g/km).
  - **ADR 37/00 (1/2/86): "US '75 FTP"**, 0,93 HC / 9,3 CO / 1,93 NOx g/km.
  - **ADR 37/01 (1/1/97 - 1/1/99): "US '75 FTP"**, 0,26 / 2,1 / 0,63 g/km.
  - ADR 79/00 (1/1/03 - 1/1/04): UN R83/04 (Euro 2); ADR 79/01 (2005-06): R83/05 (Euro 3); ADR 79/02 (2008-10): R83/05 Euro 4; ADR 79/03 (2013), 79/04 (2016): R83/06 Euro 5.
- So ADR 37 used FTP-75 (us_ftp75_drive.csv, with soak). FACT for "US '75 FTP"; UNKNOWN: the ADR 37/00 and 37/01 instrument texts (not on the Federal Register of Legislation: API title search for "Design Rule 37" returns nothing), hence UNKNOWN whether ADR 37 varied soak temperature, bag weighting or tolerances from 40 CFR 86. INFERENCE: '72 FTP (ADR 27A) = UDDS cold start without the hot 505 repeat; not separately produced (use the UDDS file with cold start).
- FACT: ADR 79/00 (F2005L04079) deems UN R83 "incorporating all amendments up to and including the 04 Series" equivalent, and its clause 5.3 says "The requirements of Annex 4A of Appendix A … do not apply" (UNKNOWN what that Annex 4A contained). INFERENCE: R83/04 = Euro 2 era, i.e. NEDC with the 40 s idle (nedc_full_pre2000_40s.csv). — https://www.legislation.gov.au/F2005L04079/asmade/2005-12-15/text/original/pdf/1
- FACT: ADR 79/01 (F2005L04080) Appendix A = R83 05 series; "The first cycle starts on the initiation of the engine start-up procedure" and sampling from start-up, i.e. no 40 s idle (nedc_full.csv). — https://www.legislation.gov.au/F2005L04080/asmade/2005-12-15/text/original/pdf/2
- FACT: ADR 79/05 (F2024L00443, R83 08 series with Type 1 to UN R154) and ADR 111/00 (F2024L00446, UN R154 WLTP, Level 1A or 2) apply from 1 December 2025 to new models and 1 July 2028 to all vehicles. So WLTC reaches Australia through ADR 79/05 / ADR 111/00, not earlier ADR 79 versions.

## 5. Coverage summary for routines (INFERENCE)

| Region | Era of an EEC-IV/EEC-V car | Routine(s) |
|---|---|---|
| US federal | 1983-2003 | FTP-75 (cold, 10 min soak, hot 505), HWFET (fuel economy), US06 + SC03 (SFTP, phased in from MY2000s), IM240 (state I/M) |
| California | same | same traces as federal (CARB LEV TPs adopt 40 CFR 86 Subpart B / App I); SFTP composite weighting 0.28/0.37/0.35 |
| EU | 1992-2000: NEDC with 40 s idle (Euro 1; Euro 2 inferred); 2000+: NEDC from engine start (Euro 3/4) | NEDC manual or auto form; WLTC 3b/3a for modern comparison |
| UK | as EU; MOT static idle/fast-idle check | NEDC/WLTC + MOT idle test (no trace) |
| Australia | 1986-2002: ADR 37 = FTP-75; 2003+: ADR 79 = NEDC (Euro 2 then Euro 3+); 2025+: WLTC | FTP-75, NEDC (40 s / no 40 s), WLTC |

## 6. Errata, discrepancies and derivation notes

1. **eCFR UDDS typo** (40 CFR 86 App I(a)): row prints time 1318 for the 21.5 mph sample between 1217 and 1219; 1218 missing, 1318 duplicated. Corrected to 1218; matches EPA uddscol.txt exactly. EPA uddscol.txt stops at t=1369 (CFR table runs to 1372, three extra zero rows).
2. **eCFR HWFET** (40 CFR 600 App I): column-major 8×50 pages; printed time cells "446" (should be 466), "6.36" (636), "6.39" (639); t=0 reads "Sample On", t=765 "Sample Off" (speed 0 used). Times taken from table position; result equals EPA hwycol.txt exactly. The 1066.801(c)(5) prose ("about 10.2 miles", "48.6 mi/hr", "60.0 mi/hr") does not match the App I table (10.257 mi; 48.27 mph over 765 s, 48.52 over moving time; max 59.9); fueleconomy.gov's 10.3 mi / 48.3 mph / 60 mph match. Three KNOWN checks.
3. **US06, SC03, IM240, FTP**: CFR tables equal EPA .txt files sample-for-sample (IM240 .txt adds a t=240 zero row; FTP built from UDDS equals ftpcol.txt).
4. **ECE-15 distance**: Table 1 operations integrate to 1,0183 km (hand-checked: 3 666 km·s/3 600), not the published "theoretical distance" 1,013 km (−0,5 %); NEDC total therefore 11,028 km vs 4,052 + 6,955 = 11,007 km. EUDC integrates to 6,9549 km (published 6,955). INFERENCE: the published ECE figure uses another convention; the trace was not adjusted. The EUR-Lex HTML of Table 1 states operation 3 duration "9" s while the cumulative time (15→23) gives 8 s; the cumulative column was used.
5. **EPA ececol.txt is not the manual-gearbox ECE-15**: it straight-lines every acceleration and deceleration between steady speeds (e.g. 0→32 km/h over t=49..61, 35→0 over 176..188), while EPA eudccol.txt keeps the manual gear-change holds. The R83 table-derived manual form differs from ececol.txt at 60 samples; the R83 6.1.3.2 automatic form at 31 (decelerations only). EUDC matches eudccol.txt to rounding (7 samples differ by 0,1 km/h).
6. **EUDC low-powered** (max 90 km/h): FACT defined in 91/441/EEC Annex III Appendix 1 s.4 (400 s, 6,594 km, 59,3 km/h, 90 km/h) for vehicles ≤ 30 kW and ≤ 130 km/h, "limited to 90 km/h until 1 July 1994"; deleted by 98/69/EC. Its Table III.1.4 is an image in EUR-Lex (not machine-readable), so the CSV is EPA's rendition (accelerates 70→90 over t=251..275, holds 90 to t=358, then follows the EUDC deceleration). It integrates to 6,609 km / 59,48 km/h vs published 6,594 / 59,3. UNKNOWN which is exact. KNOWN.
7. **Bag/phase boundaries are on the trace clock**; soaks (FTP 600 s, SC03 9-11 min) are engine-off and must not be represented as zero-speed rows.

## 7. Licence / reuse status (per source)

- 40 CFR (eCFR) and EPA/fueleconomy.gov files: US federal government works (no US copyright, 17 U.S.C. 105). CARB documents: California state publication (copyright status not checked; only facts cited, no text reproduced in CSVs).
- EUR-Lex (UN R83 as published in OJ L 42/2012; Directives 91/441/EEC, 98/69/EC): EUR-Lex legal notice: legal documents may be reused "unless otherwise specified"; reuse policy = Commission Decision 2011/833/EU; consolidated texts under CC BY 4.0. https://eur-lex.europa.eu/content/legal-notice/legal-notice.html . The OJ copy of R83 notes "Only the original UN/ECE texts have legal effect"; original UNECE documents are © United Nations.
- legislation.gov.uk (UK-retained 2017/1151): "All content is available under the Open Government Licence v3.0 except where otherwise stated"; EU-derived content reused under Commission Decision 2011/833/EU. Attribution required under OGL. gov.uk MOT manual: OGL v3.0, © Crown copyright.
- legislation.gov.au (ADR 79/xx, ADR 111/00): CC BY 4.0 (https://www.legislation.gov.au/terms-of-use); UN text inside ADR appendices may be third-party material.
- INFERENCE: the speed traces are numeric data from these instruments; keep the per-file source/licence header lines if they are committed, to satisfy OGL / CC BY attribution.

## 8. Open items

- ADR 37/00 and 37/01 instrument texts (procedure deviations from 40 CFR 86, if any): UNKNOWN.
- Content of R83/04 "Annex 4A" excluded by ADR 79/00 clause 5.3: UNKNOWN.
- Exact regulatory EUDC-LP 1 Hz shape (Table III.1.4 is an image): UNKNOWN; EPA rendition used.
- GTR 15 Annex 2 itself not fetched (R154 Annex B2 via ADR 111/00 was compared; see 3.4).
- Primary EPA IM240 guidance figures (distance/average speed): only secondary source found.
