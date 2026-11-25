# Boost hardware: Escort RS Cosworth (ANTI) and Thunderbird Super Coupe (T4J1)

Research for the boost model (turbo and supercharger) in the engine plant. Hardware facts only. ROM
behaviour is cited from the existing ANTI ledger and traces (`research/09-calibrations/GHAJ0/ledger.toml`,
`research/05-hardware-io/anti-definition/trace-4.md`) and the T4J1 ledger
(`research/09-calibrations/CZAW0-e708e5b1/ledger.toml`) where it cross-checks a published figure. New ROM
tracing belongs to the sibling ROM tasks, not to this file.

## How each row was obtained (evidence tier)

- **R**: read in full by me (PDF text or page body). FACT is allowed when the source states it.
- **F**: a fetched page, read through the fetch tool's summary. FACT only for plain statements.
- **S**: a search-result snippet; the page itself was not retrieved. Never FACT here: at most INFERENCE.
- **ROM**: from the repo ledger or trace (runs and listings); label as given there.

Labels: FACT (a source states it), INFERENCE (derived, or the source is weak or for a sibling car),
CONFLICT (sources disagree), UNKNOWN (nothing found that states it; bounds given where possible).

Downloaded files (never executed) were kept in the research run's scratch folder, one folder per
source, and are not copied here: every source is cited by URL below.

## Source keys

| Key | Source | Tier |
|---|---|---|
| FAF285 | Stewart Sanderson, "Small v large turbo Escort Cosworths", Fast Ford, November 2009: https://www.motorsport-developments.co.uk/tech_articles/FAF285_tech.pdf | R |
| WP-ESC | Wikipedia, Ford Escort RS Cosworth: https://en.wikipedia.org/wiki/Ford_Escort_RS_Cosworth | F |
| RSOA | RS Owners Club Australia, Escort RS Cosworth: https://rsownersclubaust.com.au/rs-cars/escort-rs-cosworth/ | F |
| RC-H | rallycars.com, Escort RS Cosworth history: https://rallycars.com/cars/ford-escort-rs-cosworth/history/ | F |
| RC-S | rallycars.com, street version specs: https://rallycars.com/cars/ford-escort-rs-cosworth/escort-rs-cosworth-street-version/myspecs/ | F |
| EVO | evo, Escort RS Cosworth 1992-1996: https://www.evo.co.uk/ford/ford-escort-rs-cosworth/18710/ford-escort-rs-cosworth-1992-1996-history-review-and-specs-of | F |
| YB-T | "Cosworth YB Manual - Section Turbocharger" (Sierra Cosworth, Weber-Marelli), PassionFord archive: https://passionford.com/forum/ford-article-archive/t-9786.html | F |
| YB-S | "Cosworth YB Manual - Section Management - Sensors & Actuators" (Sierra era), PassionFord archive: https://passionford.com/forum/ford-article-archive/t-9785.html | F |
| PF-AMAL | PassionFord thread 41257 (1995 Escort Cosworth, EEC IV), Feb 2005: https://passionford.com/forum/technical-help-q-and-a/41257-cosworth-boost-control-amal-valve-problem.html | F |
| PF-TECH | PassionFord "technical discussion on boost, and how its controlled" (2005): https://passionford.com/forum/technical-essay-archives/85882-technical-discussion-on-boost-and-how-its-controlled.html | F |
| CORR | the-corrado.net "Garrett T3 and T25 Cossie turbo specs" (Dec 2007): https://the-corrado.net/topic/35737-garrett-t3-and-t25-cossie-turbo-specs/ | F |
| WP-ESSEX | Wikipedia, Ford Essex V6 engine (Canadian): https://en.wikipedia.org/wiki/Ford_Essex_V6_engine_(Canadian) | F |
| WP-TB10 | Wikipedia, Ford Thunderbird (tenth generation): https://en.wikipedia.org/wiki/Ford_Thunderbird_(tenth_generation) | F |
| SF-BLOW | Isaac Martin, "Super Ford's Blower Build" (Magnuson/Eaton), SCCoA literature, archived: https://web.archive.org/web/2016/http://www.sccoa.com/articles/blowerbuild.php | R |
| WM89-IC | 1989 Thunderbird 3.8L SC service manual, Intercooler/Supercharger Description and Operation: https://workshop-manuals.com/ford/thunderbird/v6-232_3.8l_sc/powertrain_management/fuel_delivery_and_air_induction/supercharger/intercooler_supercharger/component_information/description_and_operation/ (and `page_4296/`) | R |
| WM89-MAF | same manual, Air Flow Meter/Sensor Specifications (pages 1-3): https://workshop-manuals.com/ford/thunderbird/v6-232_3.8l_sc/powertrain_management/fuel_delivery_and_air_induction/air_flow_meter/sensor/component_information/specifications/ | R |
| WM89-PLEN | same manual, upper intake manifold service: https://workshop-manuals.com/ford/thunderbird/v6-232_3.8l_sc/powertrain_management/fuel_delivery_and_air_induction/upper_intake_manifold_-_intake_air_plenum/component_information/service_and_repair/ | F |
| WM-TSB-ICR | TSB 90-6B-32 (1989-90 Thunderbird/Cougar, manual illustration revised to include intercooler): https://workshop-manuals.com/ford/thunderbird/v6-232_3.8l_sc/powertrain_management/fuel_delivery_and_air_induction/turbocharger/intercooler/component_information/technical_service_bulletins/all_other_service_bulletins_for_intercooler/906b32/mar/90/intercooler/components_manual_revision/ | F |
| RANGER | The Ranger Station, Eaton M62/M90/M112: https://www.therangerstation.com/tech/eaton-m62-m90-m112-superchargers/ | F |
| DL | Driving Line, Turbo Coupes and Super Coupes: https://www.drivingline.com/articles/turbo-coupes-and-super-coupes-charting-the-history-of-the-forced-induction-ford-thunderbird/ | F |
| S-PULLEY | sccoa.com thread 18276 (pulley diameters), via search snippet only (site returns 403): https://www.sccoa.com/forums/threads/what-is-the-diameter-of-the-jackshaft-pulley.18276/ | S |
| S-TSB98 | Ford TSB 98-23-10 as quoted in a forum, via search snippet. Which ford-trucks.com thread holds the quote is not identified; the candidate https://www.ford-trucks.com/forums/1728202-hz-testing-map.html returned 403 | S |
| S-T3ID | PassionFord "Help with T3 ID" (T3 compressor housing .42, T34 .60), snippet: https://passionford.com/forum/technical-help-q-and-a/463957-help-with-t3-id.html | S |
| S-LECTRON | PassionFord 497651 "Cosworth boost controller help?" (Lectron valve, VW N-57, T-piece), snippet: https://passionford.com/forum/general-car-related-discussion/497651-cosworth-boost-controller-help.html | S |
| S-ACT | PassionFord actuator posts, snippets: "-18" standard Cosworth actuator https://passionford.com/forum/753383-post5.html ; "-31" ~14 psi https://passionford.com/forum/ford-escort-rs-turbo/130300-setting-boost-pressure-please-advise.html ; stock "good to about 10 psi" https://passionford.com/forum/ford-escort-rs-turbo/1347-fueling-limits-for-boost.html (mixed Escort RS Turbo / Sierra context) | S |
| S-KINU | Kinugawa actuator listing "Garrett T3-34 / 430099-0034 Cosworth ESCORT RS 1.0bar" (aftermarket), via a search summary; no URL was given for it | S |
| S-DMAP | PassionFord 246062 "escort cosworth map sensor" (TSB re-running MAP wires on small turbo, "digital map sensor"), snippet: https://passionford.com/forum/technical-help-q-and-a/246062-escort-cosworth-map-sensor.html | S |
| S-BYP | eBay listing, Thunderbird SC bypass actuator (inlet plenum valve), fitment 1989-1995, snippet: https://www.ebay.com/itm/122742272712 (one of two eBay results in that search; which one is the Ford part is not confirmed) | S |
| S-PINTO | Wikipedia Ford Pinto engine snippet (YB 90.82 x 76.95 mm): https://en.wikipedia.org/wiki/Ford_Pinto_engine | S |
| SCP | Super Coupe Performance, stock supercharger pulley: https://www.supercoupeperformance.com/stock-size-supercharger-pulley-632 | F |
| S-GMQ | grandmarq.net Ford MAP frequency table, via search snippet (page 403, not archived): https://grandmarq.net/oldfuelinjection/page27.html | S |
| S-AUTODOC | Autodoc listing Garrett 452059-5001S: https://www.autodoc.de/garrett/9766651 | S |
| ANTI-L | repo: `research/09-calibrations/GHAJ0/ledger.toml` | ROM |
| ANTI-T4 | repo: `research/05-hardware-io/anti-definition/trace-4.md` | ROM |
| T4J1-L | repo: `research/09-calibrations/CZAW0-e708e5b1/ledger.toml` | ROM |

## (a) Escort RS Cosworth: YB 2.0 turbo

ANTI is the small-turbo (T25) car on Ford EEC IV (ANTI-L, catalogue sources). The big-turbo car ran Weber-Marelli
IAW P8, so its rows are context and a possible later variant, not the ANTI plant.

### Engine (both turbos)

| Item | Value | Label | Source (tier) |
|---|---|---|---|
| Displacement | 1993 cc | FACT | WP-ESC (F); RC-S gives 1994 cm3 (F) |
| Bore x stroke | 90.8 x 77.0 mm | FACT | WP-ESC (F), RC-H (F). 90.82 x 76.95 mm appears in S-PINTO (S) |
| Compression ratio | 8.0:1 | FACT | RSOA (F, "The compression ratio of the pentroof combustion chamber is 8.0:1"); RC-S "Compression ratio 8:1" (F) |
| Valvetrain | DOHC 16 valve | FACT | RSOA (F), RC-S (F) |
| Engine codes | YBT (big turbo, 1992-94), YBP (small turbo, 1994-96); the body text also says "YPT" | CONFLICT | WP-ESC (F); ANTI-L carries the same conflict |
| Fuel | 95 RON | FACT | WP-ESC (F) |
| Firing order / coil pairs (small turbo) | wasted spark, coil packs on plugs 2 and 4, each firing 1+4 and 2+3 | FACT | FAF285 (R) |
| Crank trigger (small turbo) | 36-1 | FACT | FAF285 (R) |

### Turbochargers

| Item | Big turbo (1992 - June 1994) | Small turbo (June 1994 - Jan 1996; ANTI) | Label | Source (tier) |
|---|---|---|---|---|
| Model | Garrett T3/T04B hybrid: "Garrett T04B compressor wheel combined with a Garrett T3 turbine"; Fast Ford: "Garrett T3/T04 .63", also called T34/T35 | Garrett T25, "complete with its own internal dump valve"; rallycars: "T2 turbine and a T03 compressor wheel" | FACT (model); CONFLICT on the T35/T34 naming | WP-ESC (F), FAF285 (R), RC-H (F), EVO (F, "T35") |
| Garrett part no. | 452059 (TB3403/TB3402), wastegated, pneumatic actuator; 220 PS application | UNKNOWN: no listing ties a part number to the T25 car | INFERENCE (big), UNKNOWN (small) | S-AUTODOC (S) |
| Turbine housing A/R | 0.63 | UNKNOWN | FACT (big, FAF285 "the .63AR exhaust housing"); UNKNOWN (small) | FAF285 (R); CORR (F) says ".60 turbine A/R and a laggy .63 exh. housing" |
| Compressor housing A/R | 0.60 (T34 housing, forum) | UNKNOWN | INFERENCE (big) | S-T3ID (S) |
| Compressor / turbine trims | UNKNOWN | UNKNOWN | UNKNOWN | No stock trim was found. The "60 trim / A/R 0.80" and "62 trim / A/R 0.64" figures in search results belong to a GT2554R, and "466541" to a GT2560R: neither is the stock unit |
| Turbo speed | up to 103,000 rpm | UNKNOWN | FACT (big) | RSOA (F) |
| Wastegate | internal (integral) wastegate, pneumatic actuator | internal (INFERENCE: T25 family and the ROM's duty loop on a single solenoid) | INFERENCE (both: the only wastegate statement for the big turbo is a listing snippet) | S-AUTODOC (S); YB-T (F) for the Sierra T3 "integral wastegate" |
| Actuator spring | UNKNOWN | UNKNOWN; bound from the ROM (INFERENCE): below the ~1 bar WOT target, since the loop must add bleed duty to reach it and duty 0 is the fail-safe low-boost state | UNKNOWN | No stock figure found. S-ACT (S): stock actuator "good to about 10 psi", "-18" standard, "-31" ~14 psi. S-KINU (1.0 bar) is aftermarket |
| Character | lag from the .63 housing | output "drops significantly above 5'500 RPM" | FACT | FAF285 (R), RC-H (F) |
| Tuned ceiling | 400+ bhp | "just about 300bhp"; 300 bhp at "20psi held boost" with uprated actuator | FACT (as stated) | FAF285 (R) |

### Boost levels and limits

| Item | Value | Label | Source (tier) |
|---|---|---|---|
| Stock boost, big turbo | "up to +0.8 bar" | FACT | RSOA (F) |
| Stock boost (car not split by turbo) | standard 0.8 bar (12 psi), overboost 1.0-1.1 bar | FACT as stated; which turbo it describes is not stated | WP-ESC (F) |
| Stock boost, small turbo | UNKNOWN in print. ROM: WOT target 0x02E4 = 52220 = 59.5 inHg abs, about 1 bar boost (scale INFERENCE) | ROM / INFERENCE | ANTI-L `table.boost_target` 0xC5E0, `function.boost_meas` 0xC5C4 |
| "0.7 bar max" | RC-S says "T35 (T25 post 1994) ... turbo (0.7 bar Max pressure)" | CONFLICT with WP-ESC and RSOA 0.8 | RC-S (F) |
| Sierra Cosworth (Weber, for comparison only) | 0.7 bar operating, 0.9 bar max; fuel cut above 0.9 bar; boost cut to ~0.3 bar above 6000-6500 rpm or ACT > 70 C | FACT for the Sierra, not the Escort | YB-T (F), YB-S (F) |
| Overboost on ANTI | fuel cut through fault 0x43 (FACT, runs); separate load-vs-RPM overboost limit turns the boost controller off (duty 0) | ROM (role INFERENCE per ledger) | ANTI-L `function.load_thresh_2c` 0xD302 (fault 0x0A, R92.7); ANTI-T4 §1 and §6 (0xC584 overboost test, fault 0x43) |

### Boost control solenoid

| Item | Value | Label | Source (tier) |
|---|---|---|---|
| Name on the car | "Amal valve" / "Lectron valve" in owner usage, also on the 1995 EEC IV Escort | INFERENCE | PF-AMAL (F, 1995 EEC IV car with "Amal valve(+ECU-management system ...)"); S-LECTRON (S, "standard Lectron valve", VW N-57 swap "three-port so the T-piece can go") |
| Part number, maker, port count, resistance (small turbo) | UNKNOWN. "Weber/Ford 3-port bleed" is the task's wording, not a source's | UNKNOWN | none found. The snippet above implies the stock valve plus a T-piece (so a two-port bleed with a tee is possible) |
| Principle (Sierra/Weber manual) | solenoid bleed: valve open vents part of the boost to the compressor inlet, closed sends it to the actuator; fail-safe is closed, giving actuator (spring) boost | FACT for the Sierra | YB-T (F), YB-S (F), PF-TECH (F, "With no power, the spring closes the plunger") |
| Duty | fixed frequency, variable width, "at around 50%" normally (Weber cars) | FACT as stated (forum) | PF-TECH (F) |
| Polarity on ANTI | more duty = more boost (bleed): raising the target raised HSO 6 duty; open loop holds 51 %; overboost or faults set duty 0 (lowest boost, fail-safe) | ROM (runs) / role INFERENCE | ANTI-L `table.boost_target`, `table.boost_duty_base`, `table.boost_duty_wot`; ANTI-T4 §2 |
| Output | HSO 6 (HSO 7 when byte 0xD878 = 14) | ROM | ANTI-L, `edis-native/GHAJ0-ANTI.md` pin map |

### Intercooler, sensors, air metering

| Item | Big turbo | Small turbo (ANTI) | Label | Source (tier) |
|---|---|---|---|---|
| Intercooler | two-stage "(air to air/air to water)"; Behr | no source read describes a change; ACT sensor "mounted in the intercooler outlet" | FACT (big); UNKNOWN whether the water stage stayed | RSOA (F), RC-S (F); FAF285 (R). WP-ESC (F) says only "air/water intercooler" for homologation cars: CONFLICT in wording, the two-stage text is fuller |
| Air metering | speed density (no MAF) | MAF "mounted after the airbox and before the turbo intake" | FACT | FAF285 (R) |
| MAF full scale (small turbo) | n/a | ROM: the MAF curve 0xC020 is flat from 20480 (5.0 V at 1/4096) at **2951 counts**, about **935 kg/h** at the ledger's inferred 0.3168 kg/h per count; 4.5 V = 2104 counts (667 kg/h). Forum: "pegs out at 5 volts" (sailorbob); the ~737.75 kg/h figure is only the fetch tool's paraphrase of that post. The same thread logged 4.55-4.65 V at WOT on a 1.4 bar overboost car | ROM FACT (counts), INFERENCE (kg/h scale); CONFLICT on the kg/h ceiling | ANTI-L `function.maf` 0xC020; PF-AMAL (F) |
| MAP sensor | 2.5 bar, Weber unit | "also fitted with a 2.5bar MAP sensor, although this is a Ford unit" | FACT | FAF285 (R) |
| MAP electrical type (small turbo) | n/a | frequency output on HSI2 | ROM FACT | ANTI-T4 §1; S-DMAP (S): a TSB for re-running MAP wires on small-turbo cars because "it uses a digital map sensor" |
| Injectors | Sierra 4x4 blue | high-impedance saturated | FACT | FAF285 (R) |
| Throttle body | Sierra 4x4 | larger, "flow significantly more air" | FACT (no size) | FAF285 (R) |
| Power / torque | 227 PS @ 6250, 304 Nm @ 3500 | 217 bhp @ 6250, 214 lb ft @ 3500 (EVO); 227 bhp @ 5500, 305 Nm @ 2750 (RC-S); "reduced by 5 PS" (WP-ESC) | CONFLICT (small) | WP-ESC, RSOA, EVO, RC-S (all F) |

### MAP sensor transfer (ANTI): ROM curve vs the generic Ford sensor

The ANTI transfer is the ROM's own table, not the generic Ford MAP. The 0xD2D2 values as read by the stock
image (ANTI-T4 §3 "Units of 0x02F8, 0x02F0 and 0x02E4", lines 154-155): **115 Hz = 5.0 inHg abs, 156 Hz = 31.0, 198 Hz = 51.7, 255 Hz = 84.0**. Below 115 Hz it floors and
above 255 Hz it caps. It is piecewise, with slopes 0.63, 0.49 and 0.57 inHg/Hz, and sea level falls near
**154 Hz** (a clean key-on at 153 Hz gave BP 234/8 = 29.25 inHg). ROM FACT; the inHg scale is INFERENCE per ANTI-L.

- Published-versus-ROM agreement (INFERENCE, good): Fast Ford calls the small-turbo sensor a "2.5bar" Ford unit.
  The ROM's boost-controller conversion 0xC5C4 is linear from 5 to **74 inHg and flat above**, and
  74 inHg x 0.033864 = **2.51 bar abs**. The sensor table itself reads to 84 inHg (2.84 bar abs). So the ECU
  treats about 2.5 bar abs as the useful top of the boost range.
- Generic Ford 1-bar MAP/BARO for comparison only (a different sensor): about 159 Hz at sea level
  (29.91 inHg) and 144 Hz at 24.88 inHg (Denver), per TSB 98-23-10 as quoted (S-TSB98, S). The vacuum table
  is 0/159, 3/150, 5/146, 6/141, 8/134, 9/133, 11/126 inHg-vacuum/Hz (S-GMQ, S). That is about 0.33 inHg/Hz.
  T4J1's own BP input agrees with this sensor: byte 0x07E3 = 239 (29.9 inHg at 1/8) at 159 Hz and 189 at 140 Hz
  (T4J1-L line 2308, ROM), which is 0.33 inHg/Hz. Do not use this curve for ANTI.

## (b) Thunderbird Super Coupe / Cougar XR7 3.8 SC (T4J1 is the 1994-95 car)

T4J1 is CZAW0, dated 1994-95 (T4J1-L). So the **1994-95 column is the headline**; 1989-93 (GURE and siblings)
is context.

**Identity caveat.** The T4J1 ledger names the car "Thunderbird 3.8" with aspiration **UNKNOWN**. Its SC
identity rests on its sibling W4D2, which shares strategy CZAW0 and which the Moates chart lists as "T-Bird SC 3.8L"
(`CZAW0-8c36ca25/ledger.toml`, INFERENCE). A naturally aspirated 3.8 Thunderbird was also sold in 1994-95. So "T4J1
is the SC" is INFERENCE until ROM evidence (for example the MAF range or injector slope) confirms it.

| Item | 1994-95 (T4J1) | 1989-93 | Label | Source (tier) |
|---|---|---|---|---|
| Engine | 3.8 L Essex OHV V6, supercharged and intercooled | same | FACT | WP-ESSEX (F), WP-TB10 (F) |
| Bore x stroke | 96.8 x 86 mm (3797 cc computed) | same | FACT (family figure; the SC section does not restate it) | WP-ESSEX (F) |
| Compression ratio | **8.5:1** | 8.2:1 | FACT | WP-ESSEX (F), WP-TB10 (F) |
| Power / torque | **230 hp @ 4400, 330 lb ft @ 2500** | 210 hp @ 4000, 315 lb ft @ 2600 | FACT | WP-ESSEX (F), WP-TB10 (F); DL (F) agrees on both pairs without a year |
| Supercharger | Eaton M90 Roots, "larger, square-style inlet, a larger attaching inlet plenum, and Teflon coated rotors" | Eaton M90, oblong inlet, bare aluminium rotors | FACT | WP-ESSEX (F), SF-BLOW (R: '94-95 case "rectangular opening", 4.250 x 1.500 in = 6.375 sq in; early "oblong" 4 x 1.437 in = 4.319 sq in; '94-'95 rotors "epoxy-coated": CONFLICT in coating name with Wikipedia's "Teflon") |
| M90 displacement | 1.475 L (90 cu in) per revolution | same | FACT (as stated; no Eaton datasheet retrieved) | RANGER (F) |
| M90 rotors | two three-lobe rotors with a 60 degree helix | same | FACT | SF-BLOW (R) |
| M90 efficiency | Eaton data at a 2.5:1 drive: adiabatic efficiency 65 % at 1600-2400 engine rpm; volumetric efficiency 83 % at 10 psi above 4000 engine rpm | same | FACT (as Eaton figures quoted) | SF-BLOW (R) |
| Drive ratio | about 2.4-2.5:1 (INFERENCE: 1989-93 ratio x 3.135/3.275, so 2.6 -> 2.49 or 2.5 -> 2.39, valid only if just the blower pulley changed) | 2.6:1 ("spinning at 2.6 times engine rpm", Wikipedia) | CONFLICT | WP-ESSEX (F) says 2.6 but also "15,000 rpm at the 6000 rpm redline", which is 2.5. SF-BLOW (R) quotes Eaton data "with a 2.5:1 drive ratio" without saying it is the SC's |
| Blower pulley | "the larger '94/95 style stock" pulley (FACT, direction); about 3.275 in (INFERENCE, snippet) | about 3.135 in (INFERENCE, snippet) | FACT (larger); INFERENCE (sizes) | SCP (F); S-PULLEY (S). The drive path (crank, jackshaft or idler) is not confirmed, so no absolute ratio is derived from the crank side |
| Blower speed limit | "Sustained RPM: 12,000" (enthusiast listing); Wikipedia's 15,000 rpm at redline exceeds it | same | CONFLICT | RANGER (F), WP-ESSEX (F). 14,000 rpm in search results is the M62, not the M90 |
| Max boost | no source gives a psi figure. Bounded INFERENCE: about 10-12 psi. The slower blower (about 4 % larger pulley) lowers it; the coated rotors (tighter clearances, less leakage, per SF-BLOW) and the larger inlet raise it. Power rose 210 -> 230 hp, with CR 8.5 and larger injectors | 12 psi (0.83 bar) "at a maximum of 5,600 rpm" | FACT (89-93); INFERENCE (94-95) | WP-ESSEX (F), WP-TB10 (F), DL (F "12 psi" without a year) |
| Boost control | the only boost-path valve the manual describes is vacuum-actuated (FACT, 1989). That the ECU has no boost actuator at all is INFERENCE, for both year groups | same | FACT (valve is vacuum-controlled); INFERENCE (no ECU actuator) | WM89-IC (R) |
| Bypass valve | present (INFERENCE: S-BYP fitment 1989-95; no 1994-95 manual read) | present: "a vacuum-controlled bypass valve is installed at the supercharger outlet. The bypass valve allows a controlled amount of the airflow from the supercharger outlet back into the supercharger. As the throttle opening is increased, the actuator closes the bypass valve ... This occurs as soon as the throttle opens" | FACT (1989); INFERENCE (94-95) | WM89-IC (R); SF-BLOW (R: "recirculates supercharger airflow under non-boost conditions") |
| Throttle position in the path | throttle upstream of the blower (draw-through): the bypass exists because the blower inlet is under vacuum at part throttle | same | INFERENCE | WM89-IC (R) "At low throttle, the engine runs under vacuum ... To prevent supercharger cavitation"; WM89-PLEN (F): the throttle body comes off with the plenum, and the plenum slides into the bypass hose (the throttle and the bypass return share the inlet plenum) |
| Throttle body | 63 mm | 63 mm | FACT | SF-BLOW (R, "a 63mm SC throttle body") |
| Drive coupling | torsional isolator ('91 on) | '89-90 solid coupling with phenolic isolator; '91 on torsional isolator | FACT | SF-BLOW (R) |
| Intercooler | yes; type not stated in any text read | yes, fitted with retaining clips; inlet and outlet tubes from the blower outlet to the manifold | FACT (fitted); **"air-to-air" UNKNOWN in print** (INFERENCE from the tube-and-core layout, no coolant circuit mentioned) | WM89-IC (R, removal and installation), WM-TSB-ICR (F), WP-ESSEX (F, "An intercooler was added") |
| Air metering | MAF (ROM: T4J1 MAF curve 0xD9A6) | MAF: "3.8L Supercharged: Mass Airflow Sensors", "RH Front Of Engine Compartment, In Air Duct" | FACT (1989 manual); ROM INFERENCE (T4J1) | WM89-MAF (R); T4J1-L / catalogue row |
| BP sensor | frequency BP on HSI2 (159 Hz = 29.9 inHg) | UNKNOWN | ROM FACT (T4J1) | T4J1-L line 2308 |
| Injectors | "larger fuel injectors" (no size) | smaller | FACT (no size) | WP-ESSEX (F), WP-TB10 (F) |
| Cougar XR7 SC | not built | 1989-90 (dropped "shortly after the start of the 1991 model year") | FACT | WP-ESSEX (F) |

## Plant-model numbers and sanity checks (INFERENCE unless noted)

- **YB airflow at boost vs the MAF ceiling.** 1.993 L at 6250 rpm with 1.0 bar boost (2.013 bar abs), 50 C charge,
  VE 0.9 gives 0.203 kg/s, which is **730 kg/h**. At 0.8 bar it is 657 kg/h. That sits just under the forum's
  ~738 kg/h MAF ceiling, so the stock T25 car runs near the MAF's top at full boost and peak rpm.
- **T25 pressure ratio.** About 2.0 at about 0.2 kg/s (26-27 lb/min) at peak power. That is the high-flow edge
  of a small T25 compressor and fits "output drops significantly above 5500 rpm" (RC-H). There is no stock map:
  a model should use a generic T25-class compressor map, tagged as an assumption.
- **ANTI control loop.** The solenoid bleeds actuator pressure and a higher duty gives more boost. 0 duty, or a
  dead solenoid, gives spring boost, which is below the target. Wastegate spring: UNKNOWN; set it below the WOT
  target of about 1 bar, and make it adjustable.
- **M90 delivery.** 1.475 L/rev x 2.5-2.6 x engine rpm. At 4000 engine rpm that is 0.25 m3/s swept (0.20-0.21 m3/s
  at VE 0.83). The 3.8 L engine swallows 0.127 m3/s x VE at manifold density. At 12 psi (1.83 bar abs,
  intercooled), mass balance closes within about 20 %. Model the Roots blower as positive displacement with a
  pressure-ratio-dependent VE and the 65 % adiabatic efficiency (lower at high PR). The bypass valve opens with
  manifold vacuum and closes as the throttle opens.
- **Overboost authority (SC).** The 1989 manual describes only a vacuum-controlled bypass valve in the boost path.
  Whether T4J1 drives anything that affects boost (or has supercharger-specific fuel, spark or limits) must be traced
  in the ROM; it is not assumed here.
- **ANTI MAF vs airflow.** On the ledger's inferred MAF scale, 730 kg/h is about 4.65 V. That sits below the 5.0 V
  (2951 counts, about 935 kg/h) flat top of 0xC020 and fits the forum's 4.55-4.65 V WOT log (INFERENCE).

## Gaps (nothing found that states them)

- T25 (small turbo): Garrett part number, compressor and turbine trims, both A/Rs, actuator spring, solenoid part,
  ports and resistance, stock boost in print.
- Big turbo: compressor trim and actuator spring.
- 1994-95 SC: boost in psi and drive ratio in print (both only bounded here), a manual statement of the bypass valve, and "air-to-air" in print.
- Fetches blocked: sccoa.com (403, not archived), grandmarq.net (403), Hagerty (403), Fast Car T25 guide (403).
