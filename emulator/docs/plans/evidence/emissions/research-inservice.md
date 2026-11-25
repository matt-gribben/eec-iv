<!-- Research notes for the emissions-cycles plan (emulator/docs/plans/emissions-cycles.md), retrieved 2026-11-25, copied as written. Paths under <research scratch> were a session scratch folder and are not in the repository: the data they describe is in emulator/definitions/cycles/. Line numbers in code citations are at 93659eb. -->

# In-service (periodic / roadside) emissions tests for a 1985-2005 petrol car

Scope: UK MOT, EU roadworthiness (2009/40/EC then 2014/45/EU), US federal I/M (idle, two-speed idle,
loaded, IM240, ASM, OBD), California Smog Check (ASM, TSI, OBD), Australia (NSW, Victoria, Queensland).
Petrol spark-ignition light vehicles only. Diesel smoke tests are out of scope apart from passing mentions.

Labels: **FACT** = the cited source states it. **INFERENCE** = my reasoning from cited facts.
**UNKNOWN** = not found in a primary source during this pass.

Research date 2026-11-25. All downloads are under
`<research scratch>/dl/inservice_*`
(never executed). HTML was converted with my stdlib script `.../emis/tools/is_html2text.py`; PDFs were converted
with `pdftotext -layout`; the three MOT flowchart PNGs (Charts 1-3) were read visually as images; tables were then
parsed with the stdlib scripts in `.../emis/tools/is_*.py`.

## Machine-readable data extracted (this directory)

| File | Content | Source |
|---|---|---|
| `im240_trace.csv` | IM240 speed trace, 240 rows (s 0-239, mph) | 40 CFR 51 Subpart S App. E (cross-checked against EPA420-R-00-007 at 12 points: identical) |
| `asm_hc_ppm.csv`, `asm_co_pct.csv`, `asm_no_ppm.csv` | EPA ASM5015/ASM2525 cutpoint tables by ETW 1750-7500 lb (47 rows), column numbers as in the guidance | EPA-AA-RSPD-IM-96-2 s85.1(a)(3) |
| `ca_asm_vlt_ford_examples.csv` | California BAR VLT row-specific ASM pass and gross-polluter cutpoints for Ford Mustang 1986/1990/1993/1995/1999 | BAR cutpoint API (`/api/cutpoints/getcutpointsdetail?vltRowId=`) |
| `uk_mot_ford_limits.csv` | 204 Ford rows of UK MOT vehicle-specific catalyst limits (idle CO, idle rpm window, fast-idle CO/HC/lambda/rpm window, min oil temp) | DVSA In-service exhaust emission standards, 19th ed., Annex Section I |

Tools: `is_html2text.py`, `is_im240_extract.py`, `is_asm_tables.py`, `is_bar_vlt_rows.py`, `is_bar_vlt_table.py`, `is_isees_marque.py`.

---

## 1. United Kingdom: MOT (England, Scotland, Wales)

Sources:
- [U1] DVSA MOT inspection manual, cars and passenger vehicles, section 8 Nuisance (8.2.1 spark ignition emissions), with Charts 1-3 (images):
  https://www.gov.uk/guidance/mot-inspection-manual-for-private-passenger-and-light-commercial-vehicles/8-nuisance
  Chart 1: https://assets.publishing.service.gov.uk/media/5cf8f36eed915d736fe72a11/Chart_1._Emissions_limits_for_vehicles_first_used_on_or_after_1_August_1975.png
  Chart 2: https://assets.publishing.service.gov.uk/media/5cf8f391e5274a5f19d6c583/Chart_2._Emissions_limits_of_passenger_cars_first_used_on_or_after_1_August_1992.png
  Chart 3: https://assets.publishing.service.gov.uk/media/5cf8f3a340f0b664039dcfed/Chart_3._Emissions_limits_of_non-passenger_cars_first_used_on_or_after_1_August_1992.png
- [U2] DfT/DVSA, In-service exhaust emission standards for road vehicles, 19th edition (publication page and PDF):
  https://www.gov.uk/government/publications/in-service-exhaust-emission-standards-for-road-vehicles
  https://assets.publishing.service.gov.uk/media/5a81bcf5ed915d74e6233d90/in-service-exhaust-emission-standards-for-road-vehicles-19th-edition.pdf
- [U3] GOV.UK, Getting an MOT: https://www.gov.uk/getting-an-mot/when-to-get-an-mot

### 1.1 When
- FACT [U3]: first MOT by the third anniversary of registration, then yearly ("An MOT lasts for a year").
- FACT [U1]: emissions testing applies to spark-ignition vehicles first used on or after 1 Aug 1975. Kit cars first used before 1 Aug 1998, Wankel engines first used before 1 Aug 1987 and Q-plated vehicles are treated as pre-1 Aug 1975.

### 1.2 Common preconditions [U1]
- FACT: the engine must be hot. If it is not, hold 2,000-3,000 rpm until normal operating temperature. Evidence of hot: temperature gauge, cooling fan cut in, or hot hoses.
- FACT: well-ventilated area; daily analyser leak test done; HC hang-up check, HC < 20 ppm before inserting the probe.
- FACT: an unstable reading must exceed a limit continuously for at least 5 s before failing.
- FACT: dual exhaust (two pipes from manifold): average the two tailpipe readings.
- FACT (LPG): HC reading is divided by the analyser's propane/hexane equivalency factor (PEF).
- FACT: the vehicle must not idle "clearly above its normal idle speed". This is a major defect (8.2.1.2(e)).
- FACT: visual smoke check for all vehicles: raise to about 2,500 rpm (or half max rpm if lower), hold about 20 s, return to idle. Fail if dense blue or clearly visible black smoke for 5 s at idle, or excessive smoke on acceleration.

### 1.3 Which test applies (decision flow) [U1 Charts 1-3, U2 Tables 1-2]
FACT (Charts 1-3 and booklet Tables 1-2):

| First used | Passenger car (Chart 1/2, Table 1) | Non-passenger car (Chart 1/3, Table 2) |
|---|---|---|
| before 1 Aug 1975 | no gas test (smoke only) | same |
| 1 Aug 1975 - 31 Jul 1986 | non-cat: idle CO <= 4.5 %, HC <= 1200 ppm | same |
| 1 Aug 1986 - 31 Jul 1992 | non-cat: idle CO <= 3.5 %, HC <= 1200 ppm | same (Class 5: same to 31 Jul 1994) |
| 1 Aug 1992 - 31 Jul 1995 | BET first. If BET fails: vehicle-specific cat test if exact match in EGA database / booklet Annex, else non-cat 3.5 % / 1200 ppm | BET first (Class 5 from 1 Aug 1994). If BET fails: first used before 1 Aug 1994: non-cat 3.5 %/1200 ppm; from 1 Aug 1994: specific cat test if matched, else (before 1 Sep 2002) non-cat 3.5 %/1200 ppm |
| 1 Aug 1995 - 31 Aug 2002 | BET; if fails: specific cat test if matched, else **default cat test, looser tier**: fast idle CO <= 0.3 %, HC <= 200 ppm, lambda 0.97-1.03; idle CO <= 0.5 % | (see above) |
| from 1 Sep 2002 (Table 2: 1 Jul 2002) | BET; if fails: specific if matched, else **default cat test, tight tier**: fast idle CO <= 0.2 %, HC <= 200 ppm, lambda 0.97-1.03; idle CO <= 0.3 % | default tight tier |

- FACT: "Class 5" vehicles (large passenger) first used 1 Aug 1986 - 31 Jul 1994 use the 3.5 %/1200 ppm non-cat limits (Chart 1). The gas-fuel branch of Chart 1 applies to vehicles reaching it (first used from 1 Aug 1992, or Class 5 from 1 Aug 1994): LPG uses 3.5 %/1200 ppm, CNG CO <= 3.5 % only. Gas vehicles first used before those dates fall in the general date bands.
- Source disagreement (FACT both): the tight default tier starts 1 Sep 2002 in MOT Charts 2-3 (passenger and non-passenger) but 1 Jul 2002 in booklet Table 2 (other petrol vehicles). Table 1 (passenger cars) says 1/9/2 (1 Sep 2002). INFERENCE: follow the current MOT manual (1 Sep 2002) for both.
- FACT [U2 Table 1 note 2]: passenger cars first used before 1 Aug 1995 and not in the Annex are tested to non-catalyst standards.
- FACT [U1]: if an exact match is found other than by model or engine code, use the lesser of the specific and default limits. No exact match: default limits.
- FACT [U1]: personal import with a manufacturer letter saying the engine cannot meet cat limits drops to the next lower standard (example: 1995 car, non-cat 3.5 %/1200 ppm).
- FACT [U1]: vehicles first used before 1 Sep 2002 fitted with an older engine are tested to the engine's standard (proof of engine age needed).
- **Simulator point (INFERENCE):** the BET is a screen, not the pass limit. A 1995-2002 car with no exact match that fails the BET (for example idle CO 0.4 %) can still pass the default cat test (idle CO <= 0.5 %). The routine must run BET, then the right follow-on test, or it will fail cars the MOT passes.

### 1.4 Non-catalyst test (procedure) [U1, U2]
1. FACT: engine warm, choke/enrichment off, no significant electrical load (heated screen, seats).
2. FACT: engine at normal idle (light throttle allowed if it will not idle). Measure for at least 5 s at idle.
3. FACT: record CO (% vol) and HC (ppm, hexane). Deduct residual HC (analyser reading on clean air).
4. FACT: if CO passes but HC fails at idle, apply light throttle and re-check HC at about 2,000 rpm. HC <= 1200 ppm there means both CO and HC requirements are met.
5. FACT [U2]: booklet wording: idle test, "Once a stabilised figure is achieved the tester will record the result."

### 1.5 Basic Emissions Test (BET) [U1, U2]
1. FACT: daily leak test done; engine hot (as 1.2); engine idling normally, checked by vehicle tachometer or analyser rpm pick-up.
2. FACT: HC hang-up check, HC < 20 ppm. Insert probe.
3. FACT: raise to 2,500-3,000 rpm and hold steady. Record CO, HC, lambda.
4. FACT: return to idle (450-1,500 rpm). Record CO.
5. FACT pass limits: fast idle CO <= 0.2 %, HC <= 200 ppm, lambda 0.97-1.03; idle CO <= 0.3 %.
6. FACT [U2]: lambda is defined in the booklet as "the ratio of the mass of air/mass of fuel divided by 14.7".
7. UNKNOWN: BET hold durations at each speed. The manual says "follow the EGA prompts". INFERENCE: use the cat-test 30 s window (1.6) as the default.
8. UNKNOWN: which lambda equation MOT analysers compute from gas readings (Brettschneider is common practice but no DVSA source was found).

### 1.6 Full catalyst test (vehicle-specific or default) [U1, U2]
1. FACT [U1]: connect engine-speed and oil-temperature devices (oil probe in dipstick tube).
2. FACT [U1]: if oil is below the vehicle-specific minimum, hold 2,000-3,000 rpm until reached. FACT [Chart 2/3]: default minimum oil temperature 60 °C. FACT [U2 Annex]: Ford entries show 80 °C.
3. FACT: HC hang-up < 20 ppm. Insert probe. If idle is clearly above the vehicle limit and easily adjustable, it may be adjusted (not part of the test).
4. FACT [U2]: fast idle at the Annex speed window (typically 2,500-3,000 rpm). Once speed is stable between the limits, emissions are measured for a **continuous 30-second period** and compared with the limits. A fast-idle failure makes the analyser schedule a repeat (the booklet says this is to make sure the catalyst is at operating temperature).
5. FACT [U2]: then the normal-idle test (as the BET idle step). Both must pass.
6. FACT [U2 Annex, Ford, see `uk_mot_ford_limits.csv`]: many EEC-IV-era UK Fords (Escort/Orion CVH, Fiesta HCS/CVH/Zetec, Sierra CVH/DOHC/V6, Granada/Scorpio, Mondeo Zetec) have idle CO <= 0.5 %, fast-idle CO <= 0.3 %, HC <= 200 ppm, **lambda 0.95-1.09**, fast idle **2,800-3,100 rpm**, min oil 80 °C, and per-engine idle rpm windows (for example Sierra 2.9 V6 code B4: 850-950 rpm; Escort 1.6 CVH code LJ: 850-950 rpm).
7. FACT [U1]: defects: emissions over specific limits; over default limits; lambda outside range; test cannot be completed; idle clearly above normal; smoke (all Major).

### 1.7 MIL [U1]
- FACT: MIL bulb check (on with ignition, then off) on petrol vehicles with up to 8 passenger seats first used on or after 1 Jul 2003. MIL inoperative or showing a malfunction is a Major defect. INFERENCE: a 1985-2005 EEC-IV/EEC-V car first used before 1 Jul 2003 has no MIL requirement.

---

## 2. European Union: roadworthiness testing (Directive 2009/40/EC, then 2014/45/EU)

Sources:
- [E1] Directive 2014/45/EU, Annex I item 8.2.1: https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32014L0045
- [E2] Directive 2009/40/EC, Annex II item 8.2.1: https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32009L0040

### 2.1 When
- FACT [E1 Art 5]: M1/N1: four years after first registration, then every two years (minimum; member states may test more often).
- FACT [E1]: Member States apply the measures from 20 May 2018; Directive 2009/40/EC is repealed with effect from 20 May 2018.
- FACT [E2]: same 4-then-2-year interval for these categories ("Four years after the date on which the vehicle was first used, and thereafter every two years").

### 2.2 Non-advanced emission control (no lambda-controlled three-way catalyst) [E2 8.2.1(a)]
1. FACT: visual check of the exhaust and fitted emission control equipment (complete, no leaks).
2. FACT: "After a reasonable period of engine conditioning (taking account of manufacturer's recommendations)" measure CO at idle, no load.
3. FACT limits: manufacturer's value, or if not available: 4.5 % vol for vehicles first registered between the national 70/220/EEC date and 1 Oct 1986; 3.5 % vol after 1 Oct 1986.
4. FACT [E1 8.2.1.2(b)(i)]: 2014/45 keeps 4.5 % / 3.5 % "according to the date of first registration or use specified in requirements". No HC limit in either directive (HC limits like the UK's 1200 ppm are national additions; INFERENCE).

### 2.3 Advanced emission control (lambda-controlled three-way catalyst) [E2 8.2.1(b)]
1. FACT: visual checks as above.
2. FACT: "For each of the tests the engine is conditioned in accordance with the vehicle manufacturer's recommendations."
3. FACT: idle CO: manufacturer value, else <= 0.5 % vol; <= 0.3 % for vehicles type-approved to row A or B of table 5.3.1.4 of Annex I to 70/220/EEC. Where that cannot be determined, the 0.3 % applies to vehicles first registered after 1 July 2002.
4. FACT: high idle (no load), engine speed **at least 2,000 min^-1**: CO <= 0.3 % vol, or <= 0.2 % for the row A/B vehicles (same 1 July 2002 fallback). Lambda 1 ± 0.03 or the manufacturer's specification.
5. FACT: member states may use an OBD read-out (70/220/EEC OBD) as an alternative to the idle test.
6. INFERENCE: row A/B of 70/220/EEC 5.3.1.4 (as amended by 98/69/EC) are the 2000 and 2005 limit rows (Euro 3 and Euro 4). The UK applies the tighter tier from 1 Sep 2002 (cars) / 1 Jul 2002 (Table 2), consistent with the directive's fallback date.
7. FACT [E1 8.2.1.2]: 2014/45 restates: CO at idle 0.5 % / high idle 0.3 %, or idle 0.3 % / high idle 0.2 %; lambda 1 ± 0.03 or manufacturer's spec; OBD read-out showing significant malfunction is a failure. For up to Euro 5, tailpipe testing is the default; OBD may be authorised by member states.
8. Source anomaly (FACT then INFERENCE): in the EUR-Lex HTML of 2014/45 the footnote mark (7) sits on the "at engine idle: 0,3 %" line. Footnote (7) reads "Type-approved in accordance with Directive 70/220/EEC, Regulation (EC) No 715/2007, Annex I, Table 1 (Euro 5)...", which is the Euro-5-and-earlier class used in the method column, not a description of the 0.3 %/0.2 % tier. Take the tier boundary from 2009/40/EC point 3 above.
9. UNKNOWN: 2014/45 itself does not state the high-idle rpm. INFERENCE: national methods carry the 2009/40 ">= 2,000 rpm" (UK uses 2,500-3,000).

---

## 3. United States: federal I/M (40 CFR 51 Subpart S, 40 CFR 85 Subpart W, EPA guidance)

Sources:
- [F1] 40 CFR Part 51 Subpart S (incl. Appendices B, C, E), eCFR: https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-51/subpart-S
  (downloaded via https://www.ecfr.gov/api/renderer/v1/content/enhanced/current/title-40?part=51&subpart=S)
- [F2] 40 CFR Part 85 Subpart W (OBD test): https://www.ecfr.gov/current/title-40/chapter-I/subchapter-C/part-85/subpart-W
- [F3] EPA-AA-RSPD-IM-96-2 (July 1996), Acceleration Simulation Mode Test Procedures, Emission Standards, Quality Control Requirements, and Equipment Specifications:
  https://webarchive.library.unt.edu/eot2008/20080925084134/http://epa.gov/otaq/regs/im/asmfinal.pdf
- [F4] EPA420-R-00-007 (April 2000), IM240 & Evap Technical Guidance:
  https://webarchive.library.unt.edu/eot2008/20080925084134/http://epa.gov/otaq/regs/im/r00007.pdf
- [F5] EPA ASM revised draft test procedure (1/12/96 draft, used only for the acceleration rate):
  https://19january2021snapshot.epa.gov/sites/static/files/2016-06/documents/asm-revised-draft-test-procedures.pdf

### 3.1 Program model (which test for which car) [F1 51.351]
- FACT (high-enhanced model program): IM240 transient mass testing of 1986+ vehicles, two-speed idle of 1981-1985, idle of pre-1981. Annual. 1968+ LDV/LDT up to 8,500 lb GVWR.
- FACT: OBD-I/M check of MY1996+ LDV/LDT from 1 Jan 2002 (51.357(a)(12)); it may replace tailpipe, purge and fill-neck pressure tests.
- FACT (51.351(g), alternate low-enhanced): idle testing of all covered vehicles, emission standards "Those specified in 40 CFR part 85, subpart W". The current Subpart W [F2] contains only OBD sections (85.2201, 85.2207, 85.2222, 85.2223, 85.2231), so that cross-reference no longer points at idle cutpoints; use App. C (3.2). The basic program standard (51.352) was not read.
- INFERENCE: actual state programs chose among idle, TSI, ASM and IM240. A simulator should offer each test as a routine rather than a single "US" test.

### 3.2 Common rules for the steady-state short tests [F1 App. B]
- FACT: analysis starts 10 s after a mode begins; at least 2 samples/s; the pass/fail value is a simple 5 s running average.
- FACT: a mode passes if any simultaneous HC/CO pair is at or below the standard.
- FACT: void if CO + CO2 < 6 % (dilution) or the engine stalls. Multiple pipes are sampled simultaneously.
- FACT: as-received, neutral/park, accessories off, normal operating temperature; tachometer on pre-1996, OBD rpm on 1996+; probe at least 10 in into the tailpipe.
- FACT [F1 App. C]: short-test standards for 1981+ LDV and LDT: **HC 220 ppm (as hexane), CO 1.2 %**. (51.351(f)(7)(vii) prints "220 gpm"; INFERENCE: typo for ppm, use App. C.)
- FACT: "fast pass" before mt 30 s if HC <= 100 ppm and CO <= 0.5 % applies to the idle modes and the TSI high-speed mode. The loaded mode of the Loaded Test (III) has no fast pass: its pass window is mt 30-90 only.
- FACT (optional fast fail): fail without second chance if no HC reading below 1800 ppm by mt = 30 s.

### 3.3 Idle test [F1 App. B (I)]
1. FACT: first chance, max 145 s overall: mode timer runs while 350-1100 rpm (reset if outside); mode max 90 s.
   - Pass and stop before mt 30 if HC <= 100 ppm and CO <= 0.5 %.
   - Otherwise pass at mt 30 if at or below the standards.
   - Otherwise pass immediately at any point mt 30-90 at or below the standards.
   - Fail at mt 90.
2. FACT: second chance, max 425 s: **preconditioning 2200-2800 rpm for 180 s** (timer resets on a >5 s excursion or >15 s total). Then:
   - **1981-1987 Ford Motor Company vehicles (and 1984-85 Honda Prelude): shut the engine off for no more than 10 s and restart** (may also be used on 1988-1989 Fords, not other makes).
   - Then the idle mode as above.

### 3.4 Two-speed idle test [F1 App. B (II)]
1. FACT: first chance (max 425 s incl. second-chance high-speed mode): idle mode 350-1100 rpm as 3.3, immediately followed by high-speed mode **2200-2800 rpm, max 180 s**. Excursion > 2 s (or > 6 s total within 30 s of the final value) invalidates that value; an excursion > 10 s resets the mode timer.
2. FACT: high-speed pass logic for "other" vehicles: fast pass before mt 30 (100 ppm / 0.5 %); else pass at mt 30 at or below the standards; else pass any time mt 30-180; fail at mt 180. A vehicle that failed idle runs the high-speed mode to mt 180 and passes if any value is at or below the standards.
3. FACT **1981-1987 Ford (and 1988-89 optional) high-speed special:** if still over the standards at mt 90, return to idle, shut off for no more than 10 s, restart; the mode timer stops at 90 and resumes at restart. Pass/fail resumes at mt 100 and runs to mt 180.
4. FACT: second-chance idle (max 145 s) if idle failed but high-speed passed. For 1981-87 Fords: shut off <= 10 s and restart first. Then the idle mode as 3.3.

### 3.5 Loaded steady-state test [F1 App. B (III)]
- FACT: chassis dyno, automatic in Drive, manual in 2nd (or 3rd); then idle in park/neutral. Overall max 240 s.
- FACT: loaded-mode schedule by cylinder count: <=4 cyl: 22-25 mph at 2.8-4.1 bhp; 5-6 cyl: 29-32 mph at 6.8-8.4 bhp; >=7 cyl: 32-35 mph at 8.4-10.8 bhp.
- FACT: timer resets on a >5 s single or >15 s total excursion; mode max 90 s. Pass any time mt 30-90 at or below the standards, then the idle mode as 3.3. Ford/Honda restart optional before each mode.
- FACT: App. B also defines (IV) Preconditioned Idle: 30 s at 2200-2800 rpm then idle, second chance 180 s; (V) Idle with Loaded Preconditioning; (VI) Preconditioned Two-Speed Idle.

### 3.6 ASM (ASM5015 / ASM2525) [F3]
1. FACT: pre-inspection: accessories and switchable traction control off; reject on exhaust leaks, fluid leaks, overheating, bad tyres; inflate drive tyres to about 30 psi if low; vehicle restrained; fan on above 72 °F.
2. FACT: queue > 20 min or engine off > 5 min: 60 s conditioning in an ASM mode. Discretionary preconditioning: up to 4 min at about 2,500 rpm unloaded, or up to 240 s at 30 mph road load, or an ASM mode, or a transient cycle.
3. FACT: analyser auto-zero, ambient reading, HC hang-up check (< 15 ppm HC, 0.02 % CO, 25 ppm NO through probe; residual HC < 7 ppm) within 2 min before the test.
4. FACT: gear: Drive (automatic), 2nd (or 3rd) gear manual.
5. FACT **ASM5015:** mode timer starts once roll speed is held **15 ± 1.0 mph for 5 s**. The dyno applies constant torque (the correct torque for 15.0 mph, ± 5 %) across 14-16 mph. A speed or torque excursion > 2 s consecutive or > 5 s total resets the timer. Max mode length 90 s.
6. FACT: pass/fail from mt 25: pass as soon as the **10 s running averages of HC, CO and NO are simultaneously <= the standards**; fail at mt 90. In the 10 s window speed must not drop more than 0.5 mph.
7. FACT: then accelerate straight to the ASM2525 (dyno load transitions smoothly). **ASM2525: 25 ± 1.0 mph**, same rules; continues to mt 90 if ASM5015 failed. Overall max 290 s.
8. FACT: second chance: repeat the failed mode(s). A vehicle failing only ASM2525 runs it to 180 s.
9. FACT: measured values: HC ppm (as hexane, "ppm C6"), CO %, NO ppm. Readings start 15 s into the mode (or sooner if the analyser response is faster); 1 Hz; 10 s running average; raw values multiplied by the dilution correction factor (DCF, capped at 3.0; gasoline formula `CO2adj = X/(4.644+1.88X)*100`, `X = CO2/(CO2+CO)`, `DCF = CO2adj/CO2meas`); NO corrected for humidity `Kh = 1/(1-0.0047(H-75))`, H in grains of water per lb of dry air.
10. FACT: standards: tables by ETW (equivalent test weight) and model-year column, saved to `asm_*.csv`. Final standards for 1983-1995 LDV use HC column 1, CO column 21, NO column 41. Example at ETW 3000 lb: ASM5015 HC 89 ppm / CO 0.50 % / NO 725 ppm; ASM2525 HC 86 / CO 0.48 / NO 656. Start-up standards (first test cycle) are looser (1983-1990 LDV: HC column 4, CO column 23, NO column 43).
   The NO table title says "% NO" but its values (e.g. 725) are ppm. INFERENCE: title typo.
11. FACT (s85.3(a)(2)(ii)): `IHP = THP - PLHP - GTRL`, `HP = IHP + PLHP`. The look-up table holds **HP**, the "actual horsepower" (indicated + dyno parasitic losses) for the specified roll diameter. THP (total, incl. tyre losses, roll-size independent) and GTRL (generic tyre/roll losses) are the other terms. When the vehicle is not in the table and ETW is unknown, default HP tables by body type and cylinder count apply, for example sedan 4-cyl: 11.4 hp (5015), 9.5 hp (2525) on 8.6 in rolls; 11.8 / 10.1 hp on 20 in rolls.
12. FACT [F5]: nominal acceleration rate between modes 3.3 mph/s. The mode names are commonly read as "50 % load at 15 mph" and "25 % load at 25 mph" of that FTP acceleration. INFERENCE (naming only; no source formula found).
13. INFERENCE (computed by `is_asm_tables.py`): the default tables are consistent with HP5015 ≈ ETW/250 and HP2525 ≈ ETW/300. For each body-type/cylinder cell, HP×250 and HP×300 imply the same ETW to within about 5 % (sedan 4-cyl: 2850 lb both). This is a usable modelling rule, not a sourced formula. The table values are "actual horsepower" (indicated + parasitic), not total road power.

### 3.7 IM240 transient [F1 App. E, F4, F1 51.351]
1. FACT: 240 s trace (`im240_trace.csv`), max 56.7 mph. Theoretical distance = sum of the 1 Hz speeds = **1.959 mi** (computed). Phase 1 = s 0-93, Phase 2 = s 94-239 [F4].
2. FACT [F4]: CVS constant-volume sampling of the whole exhaust; mass emissions in grams and g/mi. Dyno inertia and power from the EPA look-up table.
3. FACT [F4]: engine restarted at least 30 s before the cycle if it was shut off; accessories off. A vehicle below normal operating temperature (less than 180 °F) is not fast-failed and gets a second chance. Discretionary preconditioning: drive s 94-239 of the cycle.
4. FACT [F4]: manual shift schedule: 1-2 at 15 mph (9.3 s), 2-3 at 25 mph (47.0 s), declutch 15 mph (87.9 s), 1-2 15 (101.6 s), 2-3 25 (105.5 s), 3-2 17 (119.0 s), 2-3 25 (145.8 s), 3-4 40 (163.6 s), 4-5 45 (167.0 s), 5-6 50 (180.0 s), declutch 15 (234.5 s).
5. FACT [F4]: speed tolerance ± 2 mph (versus the trace within ± 1 s); excursions allowed for up to 2 s. Distance error > 0.05 mi voids. A stall voids; more than 3 stalls rejects.
6. FACT [F4]: pass a component if the composite g/mi is at or below the composite standard, **or** the Phase 2 g/mi is at or below the Phase 2 standard. Fast-pass on cumulative grams from s 30 (tables in the guidance).
7. FACT [F4] final IM240 standards (g/mi, composite / phase 2), LDV:
   1983-1995: HC 0.80/0.50, CO 15.0/12.0, NOx 2.0/2.0.
   1996+ (Tier 1): HC 0.60/0.40, CO 10.0/8.0, NOx 1.5/1.5.
   1981-1982: HC 0.80/0.50, CO 30.0/24.0, NOx 2.0/2.0.
   Start-up (first two program years) 1983-1990 LDV: HC 2.00/1.25, CO 30.0/24.0, NOx 3.0/3.0; 1991-1995: 1.20/0.75, 20.0/16.0, 2.5/2.5.
   LDT tables are in the guidance (lines 230-400 of the text extract).
8. FACT [F1 51.351(f)(7)], kept separate: the regulatory **model program** assumes 1986-1993 LDV at HC 0.80, CO 20, NOx 2.0 g/mi and 1994+ Tier 1 LDV at 0.70/15/1.4. These are SIP modelling assumptions, not the cutpoints a state lane uses.

### 3.8 OBD-II plug-in test (1996+) [F2]
1. FACT: key on, engine off: the MIL must light (bulb check). Then key on, engine running.
2. FACT: connect to the DLC; Mode $01 PID $01: readiness and MIL status. Readiness: on a first visit with monitors not complete, the customer returns after driving. Exception: MY1996-2000 may have up to two unset monitors, MY2001+ up to one.
3. FACT: MIL commanded on: Mode $03 to read the DTCs; fail. MIL not commanded on: pass even if DTCs are stored. Fail if the MIL is commanded on but not lit, if the DLC is missing or tampered, or if the MIL does not light at KOEO.
4. INFERENCE: EEC-IV (pre-1996, no J1979 OBD-II) cars never get this test. 1996+ EEC-V cars do.

---

## 4. California Smog Check (BAR)

Sources:
- [C1] 16 CCR § 3340.42 (LII): https://www.law.cornell.edu/regulations/california/16-CCR-3340.42
- [C2] 16 CCR § 3340.42.2 OBD test methods (LII): https://www.law.cornell.edu/regulations/california/16-CCR-3340.42.2
- [C3] BAR Smog Check Manual (April 2025): https://www.bar.ca.gov/pdf/smog-check-manual.pdf
- [C4] BAR Two-Speed Idle Cutpoints: https://www.bar.ca.gov/industry/tsi-cutpoints-table
- [C5] BAR ASM cutpoint look-up: https://www.bar.ca.gov/cutpoints (data via `https://www.bar.ca.gov/api/cutpoints/getcutpointsdetail?vltRowId=<id>&weight=0`)

### 4.1 Which test [C1, C3]
- FACT [C1 (a)(1)]: **1976-1999 MY** petrol cars registered in **enhanced** areas get the loaded-mode **ASM** test (HC, CO, CO2, NOx). From 31 Mar 2010 they are compared with the VLT row-specific cutpoints (March 2010); if the vehicle is not in the VLT, Table I or Table II.
- FACT [C1 (a)(2)]: 1976-1999 MY petrol in all other areas get the **two-speed idle** (TSI) test, compared with Table III.
- FACT [C1 (a)(3)]: **OBD-focused test for petrol MY2000 and newer** (diesels 1998+).
- FACT [C3 matrix]: 1996-1999 petrol: ASM or TSI tailpipe **plus** the OBD II functional test. 1976-1995: tailpipe plus ignition timing, fuel cap integrity, LPFET (low-pressure fuel evaporative test), and an EGR functional test when on TSI.
- FACT [C3 note 5]: ASM in enhanced areas unless the car is dyno-incompatible (full-time AWD, traction control that cannot be disabled, etc.), then TSI. TSI in Basic and Change of Ownership areas.
- Note against the task wording: California is not "OBD plug-in for 1996+". 1996-1999 cars still get a tailpipe test, with OBD added; OBD-only starts at MY2000. (FACT, from C1 and C3.)

### 4.2 ASM in California [C3, C5]
1. FACT [C3]: two loaded modes, "50/15" and "25/25". Automatics in the normal drive position (no tow/sport modes); manuals in 2nd gear for both modes (other gears only to hold the EIS rpm range).
2. FACT [C3]: EIS aborts if the ASM is restarted more than twice or the car cannot reach ASM speed.
3. FACT [C5]: per-vehicle pass and gross-polluter cutpoints. The BAR page says BAR may raise or lower standards by 30 % or apply tolerances of HC 150 ppm, CO 1.50 %, NO 350 ppm. Ford Mustang examples (`ca_asm_vlt_ford_examples.csv`), pass limits ASM5015 HC/CO/NO; ASM2525 HC/CO/NO:
   - 1986 Mustang 5.0 manual (ETW 3000): 97 / 0.59 / 804; 79 / 0.45 / 685
   - 1990 Mustang 5.0 manual (ETW 3000): 85 / 0.54 / 807; 67 / 0.45 / 746 (gross polluter 296/2.26/2014; 246/2.15/1814)
   - 1993 Mustang 5.0 manual (ETW 3375): 60 / 0.35 / 488; 41 / 0.34 / 543
   - 1995 Mustang 5.0 manual (ETW 3625): 59 / 0.34 / 484; 34 / 0.32 / 498
   - 1999 Mustang 4.6 (ETW 3625): 52 / 0.49 / 424; 36 / 0.46 / 711
   These are FACT for those VLT rows only.
4. UNKNOWN: 16 CCR Tables I and II (default ASM standards when not in the VLT). The LII and Justia pages give only "Click here to view image" with no link.
5. INFERENCE: the BAR-97 mode timing follows the EPA ASM (3.6), but the BAR-97 specification was not retrieved, so the exact California timers are UNKNOWN.

### 4.3 TSI in California [C3, C4]
1. FACT [C3]: **2500 rpm test first, runs 30 s**; then return to idle and run the idle test "as prompted by the EIS". The inspector must not load the engine (gear, accessories) to reach a testable idle. On failure the EIS prompts extra conditioning and a second-chance test.
2. UNKNOWN: TSI rpm tolerance band, idle-mode duration and conditioning length (EIS-internal; BAR-97 spec not retrieved).
3. FACT [C4] pass/fail (and gross-polluter) standards, passenger cars (idle HC ppm, idle CO %, 2500 HC ppm, 2500 CO %; GP idle HC/CO, GP 2500 HC/CO; min CO+CO2 %; max idle rpm):

| ESC | MY | Pass: idle HC / CO | Pass: 2500 HC / CO | Gross polluter idle | Gross polluter 2500 | min CO+CO2 | max idle rpm |
|---|---|---|---|---|---|---|---|
| 4 | 1975-1980 | 220 / 2.0 | 180 / 1.7 | 470 / 4.5 | 430 / 4.2 | 8.0 | 1100 |
| 5 | 1981-1983 | 120 / 1.5 | 150 / 1.5 | 270 / 3.0 | 300 / 3.0 | 8.0 | 1100 |
| 6 | 1984-1986 | 120 / 1.0 | 150 / 1.2 | 270 / 2.5 | 300 / 2.7 | 7.0 | 1100 |
| 7 | 1987-1992 | 120 / 1.0 | 140 / 1.0 | 270 / 2.5 | 290 / 2.5 | 7.0 | 1100 |
| 8 | 1993+ | 100 / 1.0 | 130 / 1.0 | 250 / 2.5 | 280 / 2.5 | 8.0 | 1100 |

   Light trucks (FACT, values; the vehicle-class column assignments were read from a flattened HTML table, so verify against the page):
   ESC 11, 1984-1987: 150/1.2, 180/1.2.
   ESC 12, 1988-1992: 120/1.0, 180/1.0.
   ESC 13, 1993+ (up to 6,000 lb): 100/1.0, 170/1.0.
   ESC 14, 1993+ (6,001-8,500 lb): 100/1.0, 180/1.1, max idle 1200.
   FACT: the page states the tailpipe standards no longer apply to vehicles requiring an OIS (OBD) inspection, effective 9 Mar 2015.
4. FACT [C3 1.4.4]: ignition timing (1976-1995 with adjustable timing): base timing within ± 3° of the manufacturer specification. If no rpm tolerance is given, idle must be within 100 rpm of the specified idle. INFERENCE: on EEC-IV this is the SPOUT-out base-timing check.

### 4.4 OBD in California [C2, C3]
- FACT [C3 1.4.2]: MIL: KOEO on, KOER off. Fail if it does not light at KOEO, or stays lit or flashes while running.
- FACT [C2 (c)] (on or after 1 Jan 2013): fail on any of:
  - MIL not lit at KOEO; MIL lit or flashing while running; MIL commanded on;
  - **any DTC reported**;
  - "not yet sufficiently operated";
  - no communication; inappropriate data; software not OEM/ARB-exempted;
  - readiness: **MY1996-1999 petrol with more than one incomplete monitor; MY2000+ petrol with any incomplete monitor except EVAP**.
- UNKNOWN: whether the LII text reflects BAR's 2024 readiness-monitor rulemaking (https://www.bar.ca.gov/pdf/regulatory-actions/readiness-monitor-limits-2024/fsor.pdf, not read).

---

## 5. Australia

Sources:
- [A1] Australian Government, Summary of noxious exhaust emission limits for new petrol passenger cars in Australia, 1972 to present (Dec 2023):
  https://www.infrastructure.gov.au/sites/default/files/documents/summary-noxious-exhaust-emission-limits-for-new-petrol-passenger-cars-in-australia-1972-to-present-january2024.pdf
- [A2] Victoria, Environment Protection Regulations 2021 (S.R. 47/2021), authorised version 011, Part 5.6 regs 136-138 and Schedule 9:
  https://content.legislation.vic.gov.au/sites/default/files/2026-10/21-47sra011-authorised.pdf
  (page: https://www.legislation.vic.gov.au/in-force/statutory-rules/environment-protection-regulations-2021/011)
- [A3] Victoria, Environment Protection (Vehicle Emissions) Regulations 2013 (S.R. 159/2013), regs 7-8 and Schedule (predecessor; sunset 10 Dec 2023): https://faolex.fao.org/docs/pdf/vic158806.pdf
- [A4] NSW, Protection of the Environment Operations (Clean Air) Regulation 2022, Part 4 (copy of version current from 17 Dec 2022): https://faolex.fao.org/docs/pdf/nsw217130.pdf
  (official: https://legislation.nsw.gov.au/view/html/inforce/current/sl-2022-0811, which returned HTTP 403 to scripted fetch)
- [A5] Queensland, Transport Operations (Road Use Management—Vehicle Standards and Safety) Regulation 2021, Sch 1 Part 9 (current as at 1 Aug 2026):
  https://www.legislation.qld.gov.au/view/whole/pdf/inforce/current/sl-2021-0114
- [A6] FORS, Motor Vehicle Pollution in Australia: Report on the National In-Service Vehicle Emissions Study (May 1996):
  https://www.infrastructure.gov.au/sites/default/files/migrated/vehicles/environment/emission/files/natinservicestudy.pdf

### 5.1 New-car context (for picking the in-service tier)
- FACT [A1]: ADR 26 (1 Jan 1972): idle CO 4.5 % by volume ("Idle CO test").
- FACT [A1]: ADR 27A (1 Jul 1976): US '72 FTP.
- FACT [A1]: ADR 37/00 (1 Feb 1986): US '75 FTP, HC 0.93, CO 9.3, NOx 1.93 g/km. This is the unleaded/catalyst era start and matches Victoria's 1 Feb 1986 split.
- FACT [A1]: ADR 37/01 (1997-1999): 0.26 / 2.1 / 0.63 g/km.
- FACT [A1]: ADR 79/00 (Euro 2, 2003-2004, UN R83/04 NEDC).
- FACT [A1]: ADR 79/01 (Euro 3, 2005-2006).

### 5.2 Victoria: in-use offence standard with a defined idle and high-idle method [A2, A3]
1. FACT [A2 r136]: smoke visible for a continuous 10 s or more is an offence (heat/condensation excepted).
2. FACT [A2 r137]: spark-ignition passenger cars etc. manufactured 1 Jul 1976 to before 1 Feb 1986: **idle CO <= 4.5 %, idle HC <= 1200 ppm**.
3. FACT [A2 r138]: manufactured on or after 1 Feb 1986: **idle CO <= 4.5 % and high-idle CO <= 1.0 %; idle HC <= 600 ppm and high-idle HC <= 200 ppm**.
4. FACT [A2 Sch 9 Part A, idle test]:
   - Engine at normal operating temperature.
   - Probe inlet 35-50 cm inside the tailpipe.
   - Accelerator not pressed. Manual: neutral, clutch engaged. **Automatic: selector in Drive, handbrake fully on.** Manual choke off.
   - Record the **maximum** CO (% vol) and total HC (ppm) over a **30-60 s window starting no earlier than 60 s after probe insertion**.
   - Multiple pipes: measure each and average.
5. FACT [A2 Sch 9 Part B, high-idle test]: same conditions, except the accelerator is pressed and speed stabilised at **2,500-3,000 rpm**, and automatics are in **neutral or park**, handbrake on. Same max-over-30-60 s rule after at least 60 s.
6. FACT [A2/A3 Part C]: NDIR CO/HC analyser, calibrated within 12 months, zero and span before each measurement.
7. FACT [A3]: the 2013 regulations held the same limits (r8) and the same Schedule method. They sunset on 10 Dec 2023, replaced by [A2].
8. INFERENCE: this is a roadside or on-notice enforcement standard ("must not ... use or permit to be used on a highway"), not a periodic inspection. No source found for a periodic petrol emissions inspection in Victoria.

### 5.3 NSW [A4]
- FACT [A4 s20]: excessive air impurities for non-heavy spark-ignition and diesel vehicles = visible for a continuous period of **10 seconds**, assessed by observation method TM-31 while the vehicle is in operation. s21 offence for the owner.
- FACT [A4 Div 3]: s24: a motor vehicle "is required to be fitted with at least 1 prescribed anti-pollution device specified for the vehicle" (Act ss156, 157, 160). ss25-31 list the devices: evaporative emission control, fuel supply, ignition, engine management, smoke-limiting throttle control, EGR, catalytic converter. Maintenance duties sit in the Act ss156-160, which were not read (UNKNOWN wording).
- UNKNOWN: no gas-concentration (CO/HC) limit was found in the 2022 regulation's motor-vehicle Part (text search of the FAOLEX copy only; not a full read). Treat "NSW has no idle CO limit" as UNKNOWN.

### 5.4 Queensland [A5]
- FACT [A5 Sch 1 s129]: petrol vehicles with 4 or more wheels built after 1971 must prevent crankcase gas escaping.
- FACT [A5 Sch 1 s130]: vehicles built after 1930 must not emit visible emissions for a continuous 10 s or more (heat/condensation excepted).
- UNKNOWN: any gas-analyser limit in Queensland.

### 5.5 Overall Australian status
- INFERENCE (not sourced): no Australian state runs a periodic gas-analyser emissions inspection for 1985-2005 petrol cars. The in-service rules found are visible-smoke (10 s, NSW/Vic/Qld), equipment presence/maintenance (NSW), crankcase (Qld), and Victoria's codified idle/high-idle CO/HC standard. A "positive" source stating that no periodic program exists was not found.
- FACT [A6]: the 1996 FORS study assessed "the need for inspection programs". It compared idle and 2,500 rpm high-idle short tests with the FTP and found the two idle tests correlated least with FTP results. INFERENCE: this matches the absence of a national program.
- Simulator recommendation (INFERENCE): implement "AU-VIC idle + high idle (Sch 9)" as the Australian routine, labelled an in-use roadside standard, plus a 10 s visible-smoke rule.

---

## 6. Cross-cutting notes for building routines (INFERENCE unless marked)

- Measured quantities by test:
  - UK/EU/VIC/TSI/idle: raw concentrations, CO %, HC ppm (hexane-equivalent NDIR), plus CO2 (for the dilution checks: US/CA CO+CO2 >= 6 % (FACT F1) or the BAR table minimum 7-8 % (FACT C4)) and lambda (UK/EU).
  - ASM: HC ppm, CO %, NO ppm, DCF- and humidity-corrected (FACT F3).
  - IM240: mass g/mi via CVS (FACT F4).
  - OBD: MIL state, DTCs, readiness bits (FACT F2/C2).
- Test conditions that drive EEC-IV strategy:
  - hot engine, oil temperature (UK 60-80 °C min);
  - no-load idle in neutral (UK/EU/US/CA TSI) versus **idle in Drive** (Victoria automatics);
  - no-load 2,000-3,100 rpm holds of 20-180 s;
  - loaded steady 15 mph / 25 mph in 2nd gear (ASM);
  - the transient IM240 with a manual shift schedule.
- The US two-speed and idle tests explicitly give **1981-1987 Ford** vehicles an engine shut-off (<= 10 s) and restart before the second-chance idle, and mid-high-speed-mode at mt 90 (FACT F1). UNKNOWN why (not stated in the CFR). A routine for a US-market EEC-IV car should implement this branch.
- Timing windows to implement exactly (FACT):
  - US short tests: 10 s delay, 5 s average, fast pass < 30 s, 90 s idle / 180 s high-speed caps.
  - ASM: start after 5 s stable, evaluate from 25 s, 10 s average, 90 s cap, 290 s overall.
  - UK cat test: 30 s continuous fast-idle window.
  - Victoria: max over 30-60 s after >= 60 s settle.
  - California TSI: 30 s at 2500 rpm.
- Unit trap: Victoria and UK quote HC in ppm hexane on NDIR (FACT A2 "total hydrocarbons", U2 "ppm"). US ASM uses "ppm C6" (FACT F3). Treat all as hexane-equivalent ppm (INFERENCE).

## 7. Open items (UNKNOWN)
1. California 16 CCR Tables I/II default ASM cutpoints (image-only on LII/Justia).
2. BAR-97 EIS timing for TSI (rpm band, idle duration, second-chance conditioning) and California ASM timers.
3. UK BET hold durations and the analyser's lambda equation.
4. Historical UK MOT emissions-test start dates and limits before the current manual. Only the current DVSA rules were sourced; the date bands encode history but not when each test began.
5. Whether any Australian state runs or ran a periodic petrol gas-analyser inspection. NSW/Qld gas limits not found.
6. Exact ASM load formula (ETW/250, ETW/300 is only an inference from the default tables).
7. California readiness rule changes from BAR's 2024 rulemaking.
