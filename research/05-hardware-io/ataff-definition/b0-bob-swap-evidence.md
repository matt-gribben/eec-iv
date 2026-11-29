# B0 and B2: real-world reports of a Mondeo module on the Cosworth 2.9 24v, and the BOB data

Written 2026-11-28 for steps B0, B1 and B2 of `emulator/docs/plans/ruth-on-bob.md`. Research only:
nothing was run, no file other than this one was changed. Every claim carries FACT, INFERENCE or
UNKNOWN and an S-id from section 1. "FACT" for a forum report means "the post says so"; the
underlying event is only as good as the poster. Pages marked "search summary" could not be fetched
(blocked or down) and are known only through a search engine's summary: they are leads, never FACT.

Downloads are kept, untouched, under the session scratchpad (`dl-*` folders); nothing was executed.

## 1. Sources

| S-id | Source | How read |
|---|---|---|
| S-FP10169 | fordpower.org.uk, "Raising Funds for a 24V Manual ECU Fund (testing water atm) NEW ADDITION CHOICE", topic 10169, 2 pages, 2013-02-01 to 2017-08-16: <https://www.fordpower.org.uk/index.php?topic=10169.0>, <https://www.fordpower.org.uk/index.php/topic,10169.30.html> | Fetched raw 2026-11-28 (public, no login). This is the thread the owner recalls |
| S-FP8208 | fordpower, "24V BOB Cosworth V6 Puma 4X4 ! :)", topic 8208, Dave2302, 2010-06-12 on: <https://www.fordpower.org.uk/index.php/topic,8208.0.html> | Fetched raw |
| S-FP10480 | fordpower, "4X4 24V BOB Puma in action", topic 10480, 2013-07-23: <https://www.fordpower.org.uk/index.php/topic,10480.0.html> | Fetched raw |
| S-FP9899 | fordpower, "ECU Types", topic 9899, 2012-08-27 (Matt's signature "24v Manual Scorpio") | Fetched raw |
| S-FP9246 | fordpower topic 9246, the Mondeo-module thread Matt cites ("the eecv pin connections are compaired"): <http://www.fordpower.org.uk/forum2/index.php/topic,9246.0.html> | **Login required**: the forum answers "The topic or board you are looking for appears to be either missing or off limits to you. Please login". Not read |
| S-FP10121 | fordpower topic 10121 (Dave2302's EACH stage-1 reflash) | **Login required**, not read |
| S-ET20334 | eectuning.org t=20334 "New Member says Hi", Dave2302, 2012-12-03 to 12-06 | Fetched raw |
| S-ET20343 | eectuning.org t=20343 "Creating Def Files for 2 European ECU's", Dave2302, 2012-12-06 | Fetched raw |
| S-ET20345 | eectuning.org t=20345 "Problem reading bin from ECU", 2012-12-07 to 2013-01-24 (and 2026-11 replies) | Fetched raw (the catalog's ET20345) |
| S-ET20430 | eectuning.org t=20430 "Creating 2 European Def Files From Scratch ???", 2013-01-24 to 01-31 | Fetched raw |
| S-FSF-PINS | fordscorpio.co.uk forum, "ECU pins out", Advice board num=1375651906, 2013-08-04 to 10-15 (Matt's manual-conversion write-up quoted in reply #8) | Fetched raw |
| S-FSF-DIFF | fordscorpio.co.uk forum, "Diff Swap", admin board num=1267895854, Highlander, 2009-07-03 | Fetched raw |
| S-PF441333 | passionford, "Mapping an EECV, is Stu or an expert free ??" (Dave2302's Puma, RUTH) | **Blocked** (Cloudflare 403; Wayback blocked by the session's egress policy). Search summary only |
| S-PP100870 | pumapeople.com, "24V V6 Cosworth Puma Project", showtopic=100870 (pages 21, 35, 36) | **Down** (HTTP 503, connection timeouts; Wayback blocked). Search summary only |
| S-PH1684236 | PistonHeads, "Cosworth 24v HELP", 2017-07 | Fetched raw |
| S-CAPRI506 | capriracing.co.uk, "Cosworth BOB", 2008-03 | Fetched raw |
| S-PH416242 | PistonHeads, "Which is the best of the V6 Duratec family for retrofitting?", 2007-07 | Fetched raw |
| S-FS24V | <https://fordscorpio.co.uk/24valve.htm> (as in the BOA file) | Fetched raw again |
| S-FS-ENG24 | <https://fordscorpio.co.uk/engdata24v.htm> (as in the BOA file) | Fetched raw |
| S-FS-VIS | <https://fordscorpio.co.uk/vis.htm>, "VIS - how it works", 08/03/2005 | Fetched raw |
| S-FS-DIFF | <https://fordscorpio.co.uk/difference.htm> (Granada to '95 Scorpio changes) | Fetched raw |
| S-FS-EECV | <https://fordscorpio.co.uk/eecv.htm>, EEC V explainer, 10/01/2006 | Fetched raw |
| S-FS-MT75 | <https://fordscorpio.co.uk/mt75.htm> (Scorpio '95 MT-75 tables) | Fetched raw |
| S-WSM-BOB | Scorpio 1995 workshop manual 321-05 general specifications (URL in the BOA file) | WebFetch (the site refuses curl) |
| S-WSM95-MT75 | Scorpio 1995 WSM 316-01 MT-75 general specifications: <https://workshop-manuals.com/ford/scorpio_1995_10.1994-06.1998/mechanical_repairs/3_powertrain/316_manual_transmission_and_clutch/316-01_mt_75_manual_transmission_and_clutch/specificationsgeneral_specifications/> | WebFetch |
| S-WSM95-TYRE | Scorpio 1995 WSM 211-01 wheels and tyres specifications: <https://workshop-manuals.com/ford/scorpio_1995_10.1994-06.1998/mechanical_repairs/2_chassis/211_wheels_tyres/211-01_wheels_tyres/specificationsgeneral_specifications/> | WebFetch |
| S-WSM95-IDX | Scorpio 1995 WSM chapter-2 index: <https://workshop-manuals.com/ford/Scorpio_1995_10.1994-06.1998/fullindex/chapter-2/> (329-01 link titles), and 329-04 description <https://www.workshop-manuals.com/ford/scorpio_1995_10.1994-06.1998/mechanical_repairs/3_powertrain/329_engine_management/329-04_engine_management_v6_24v_engines/description_and_operation/description_and_operation/> | WebFetch |
| S-WSM95-AXLE | Ford, Scorpio '95 manual page 00-01-1 (09/97), "Rear Axle, General Specifications, Rear Axle Usage", PDF hosted at <http://www.fordscorpio.co.uk/manual/rearaxle/RAxleSpecs.pdf> (sha256 3f665257c109e0e9586b9ea59dc0e6a7c6dc81b585c7445d9829929ed2b66be3) | Downloaded, text extracted |
| S-ADAC-BOB | ADAC Autokatalog, "Ford Scorpio 2.9 V6 24V Automatik (01/95 - 08/96)": <https://www.adac.de/rund-ums-fahrzeug/autokatalog/marken-modelle/ford/scorpio/ii/255427/> (the Ghia, 983243, gives the same figures) | Fetched raw |
| S-AD8144 | auto-data.net, Scorpio II 2.9i 24V (207 hp) saloon: <https://www.auto-data.net/en/ford-scorpio-ii-gfr-ggr-2.9i-24v-207hp-8144>; S-AD8151 the Turnier (210 hp) | Fetched raw |
| S-WIKI-COLOGNE | <https://en.wikipedia.org/wiki/Cologne_V6> | Fetched raw |
| S-PH444564 | PistonHeads, "Type 9 Gearbox", 2007-09-30 to 10-02 (Haynes quotes) | Fetched raw |
| S-OSF84995 | Old Skool Ford, "Type 9 gearbox ratios", 2017-03-31 | Fetched raw |
| S-PH895657 | PistonHeads, "Ford MT75 gearbox to use with scorpio 24v V6 cosworth engine", 2010-08-25 | Fetched raw |
| S-BK-MT75 | bearingkits.co.uk, "Ford MT75 Gearbox guide", 2025-08-01 (a parts seller) | Fetched raw |
| S-BW770 | bavarianwerke.com listing for the BOA injector (Bosch 0 280 150 770, Ford 919F9F593AA) | Fetched raw |
| S-INJ-BOB | myboschfuelinjectors.com, "Ford Scorpio Cosworth reconditioned fuel injectors 0280155609 2.9 24v V6 BOB" | **Host not allowed** in this session's network; search summary only |
| S-MEGA-EDIS | megamanual.com, "EDIS Ignition Control with MegaSquirt-II": <http://www.megamanual.com/ms2/EDIS.htm> | Fetched raw |
| S-WIKI-EDIS | <https://en.wikipedia.org/wiki/Ford_EDIS> | Fetched raw |
| S-MSX74022 | msextra.com, "MSing and Tuning a Duratec V6", t=74022 | **Unreachable** (tunnel resets, 503). Search summary only |
| S-LB172759 | locostbuilders, "Duratec megasquirt trigger angle MS1-extra", tid=172759 (4-cylinder Duratec) | Unreachable; search summary only |
| WM97-EEC, WM97-IGN, FB | 1997 Mondeo workshop manual 303-14 / 303-07B and fordbook, as quoted in `ignition-hardware.md` | Read in the repo |

Not reachable and not used: retro-rides threads 24550 and 213466 (bot challenge), talkford topic
152306 (bot challenge), skyewheelnuts.co.uk (Dave2302's build log; the domain no longer resolves),
driftworks diff thread (403), carfolio and encycarpedia (403).

## 2. B0: the reports

### 2.1 The fordpower thread (S-FP10169): found, public, read in full

Opening post, **Dave2302, 2013-02-01 10:59**:
> "Right, as some of you may know, 3 of us have put a lot of time getting 2 different V6 Cosworths
> succesfully running on V6 Manual Mondeo EECV ECUs (1997 "RUTH" ECU)."
> "Std Early BOB 24V ECU is an "EXIT""
> "We are now at the stage where we would like to be able to remap them, alter settings etc to
> improve on a few things."

The three are Dave2302 (Dave M, "Barefoot Waterskier", NW Scotland), Dave (Dave H) and Matt
(FACT: S-FSF-PINS #3 "the 3 of us (Dave M, Dave H and my self) on ford power"). The two engines:
Dave2302's Puma and Matt's manual Scorpio (INFERENCE, strong: sections 2.2-2.3).

Key posts, verbatim:

- **Dave2302, 2013-02-04 10:01**, defining the choice: "EXIT" (early 24V BOB Automatic ECU) or
  "RUTH" (Duratec V6 Manual ECU) which BOB 24V will run on) and needs no EDIS module and no postcat
  Lambdas". And: "It it isn't that hard for me to go back to EXIT, just add a EDIS module and alter
  my pin outs slightly".
- **Matt, 2013-02-04 18:14** (about EXIT, the automatic module, on a manual): "you'll need a clutch
  control though to stop the engine spiking when the clutch is depressed".
- **Dave2302, 2013-02-06 11:40** (about EXIT): "EGR delete for example, might have to fudge the
  multipliers with a load of Binary 1's), to lose the "leaning off" effect when ECU thinks EGR is
  "operative"".
- **Dave2302, 2013-02-07 11:18**: "then the Puma will run on EXIT with it's BOB Fuel Map and VIS".
- **Matt, 2013-02-08 17:25**, the main RUTH-on-BOB statement:
  > "TO make a Ruth or Other Mondeo work you'd need to add a control for the VIS or also buy an IMRC
  > which os a faff to make that work to keep the ECU happy and find away of attaching it all up to
  > the BOB engine, They are not the best of unit as Dave and my self found out (or cheap). Only real
  > way would be to do what i did and strip it down and re solder the board to keep the CB in the
  > car by the ECU then unsolder the motor and add wires, which then run to the VIS solenoid, then
  > unsolder the spring switch on the CB and again run wires from that to a micro switch which is
  > then somehow grafted to the BOB VIS. Tweek the base map to get it correct then map it. Rewire the
  > EECV plug and add extra cables to a BOB loom to control the coil pack and Crank sensor as these
  > are wired direct to the ECU. I also found running it in the scorpio the Traction control doesnt
  > work although thats no biggie."
- **Dave2302, 2013-02-09 02:56** (BOB module, BOB engine): "Don't even need to delete post cat
  Lambdas from BOB ECU, after a few miles they run quite happily without them connected" and
  "Similair with Can Purge, Ex Pressure and EGR, if left unplugged they flag a fault code but don't
  go into LOS or affect the running".
- **Dave2302, 2013-02-11 10:54** (BOB engine on the BOA module, for B7): "BOB on BOA ECU doesn't run
  as well as it would with the BOB ECU, controlling the VIS is hit and miss without the BOB ECU, rpm
  switch can be used for this but it is never right all the time." And: "Fords run a very mild tune
  on both BOA and BOB ECU's".
- **REGMCI, 2013-02-02**: "My ST24 MT ECU is RARE (as Matt)" (Matt also holds a RARE, the later
  Mondeo ST24 manual module).

Outcome: by 2013-02-09 the group chose the BOB module (EXIT) for development ("Yeah I agree BOB ECU
is the way to go"); the thread ends with no RUTH definition (FACT). Later posts (2016, 2017) add
nothing about RUTH.

### 2.2 Dave2302's car (S-FP8208, S-FP10480, S-ET2033x, S-ET20345, S-ET20430)

- **Car:** "A wee Ford Puma, converted to 4x4 and BOB Cossie V6, with manual select blast proof auto
  "frankenstein" tranny" (S-FP8208, 2010-06-12). About 1100 kg built ("I'm guessing at around
  1100kg", 2010-06-13). Custom headers that "added about 30HP to an otherwise stock BOB 24V"
  (2010-06-23). In 2013 he ran "a 7.5" 4.27 2.0 Scorpio Diff with welded planets in the Puma set to
  RWD Mode" (S-FSF-PINS #12, 2013-08-17). FACT that he says so.
- **Engine:** "a 3.0 litre V6 24V Cosworth FBE Engine" (S-ET20334, 2012-12-03), not a stock 2.9 BOB;
  "we use freer intake's, de cat them and use freer exhausts too" (2012-12-06). What "FBE" denotes is
  UNKNOWN.
- **Module and running:** "am currently running it on a 1997 "RUTH" Mondeo V6 Manual Trans ECU and
  whist it doesn't run too bad, I need to tweak it" (S-ET20334, 2012-12-03).
- **Wiring:** RUTH and EXIT "pin out's almost the same except the RUTH runs internal coil drivers,
  (no EDIS module)" (S-ET20343, 2012-12-06).
- **Lean report, Dave2302, 2012-12-08 13:15** (S-ET20345): "My car runs very well with Matts RUTH ECU
  but runs lean as heck with my 2 RUTH ECU's. As all 3 RUTHs should be identical I think Matt's one
  has been reflashed at some time in its history". Then, **2012-12-23 09:00**: "I've cleaned the J3
  on Matts ECU and it now reads the same as my 2 RUTHs" (the earlier difference was a corrupt read;
  sailorbob, 2012-12-22: "The RUTH bin from Matts ecu is corrupted"). So the three modules hold the
  same image, and the difference in running is not in the ROM (FACT for the reads as reported;
  cause UNKNOWN, section 3).
- **Later, Dave2302, 2013-01-30 14:46** (S-ET20430): "My car runs and starts pretty well now (2nd
  place out of 30 car entry last time out), however it will definitely benefit from some tweaking."
  And "I need a def file for at least the RUTH ECU (the one the car is running on atm)".
- Search summaries only (S-PP100870, lead): the Puma first read its coolant sensor "out of range" on
  the Mondeo module, cured by fitting a Mondeo sensor ("the Scorpio one works on a different
  resistance range"); "ignition and fuelling sorted" on the Mondeo module; an injector output fault
  on two cylinders traced to the module's wiring; the Puma's dash gauge (digital, fed by the Puma
  module) stayed on cold. (S-PF441333): he chose RUTH because it has no automatic-gearbox functions
  to fool and "only uses 2 Lambdas". None of these was read on the page.

### 2.3 Matt's car (S-FP9899, S-FSF-PINS, S-FP10169)

- **Car:** "24v Manual Scorpio" (signature, S-FP9899); forum title "Manual 24v" (S-FSF-PINS).
- **Gearbox and drivetrain, his write-up** (quoted in S-FSF-PINS #8, 2013-08-05): "V6 MT75 gearbox
  bell housing obtained from either a Granada or sierra 4x4", "2.9 v6 flywheel again from above
  vehicles", "Clutch unit (mine is escort cosworth however I feel this is not up to the job...)",
  "A 2WD MT75 gearbox preferably a TD or late 2.3", "Prop shaft again preferably from a TD",
  hydraulic clutch from a manual Scorpio. "My car has now done over 1500 miles since this was
  carried out". The wiring part of the write-up (a 737 ohm resistor for the range sensor's neutral,
  resistors for the transmission temperature and lock-up, relays for the shift solenoids) serves the
  stock BOB module on a manual, not RUTH (FACT from its content).
- **Mondeo module in the Scorpio:** "I also found running it in the scorpio the Traction control
  doesnt work" (S-FP10169, 2013-02-08); "We had to swap a fair bit when we ran the mondeo st ecu"
  (S-FSF-PINS #3). Which module he ran is a **CONFLICT**: Dave2302 calls it "Matts RUTH ECU" and its
  image reads as RUTH (S-ET20345), while Matt writes "mondeo st ecu" and holds a RARE (ST24) unit
  (S-FP10169, REGMCI).
- **Mixture:** Dave2302, 2012-12-06 (S-ET20334): "I've got 2 Cars running on 2.5 litre V6 Duratec
  Manual Mondeo "RUTH" ECU's at the moment and they don't run too bad, a datalog on a standard car
  shows they are very slightly rich". That "a standard car" is Matt's stock BOB manual Scorpio is
  INFERENCE (moderate): it is the only stock car of the two; S-PF441333's summary describes "a
  mate's stock but manual Cosworth Scorpio with a Mondeo V6 ECU" running "a touch rich".
- Emissions, 2013-08 (S-FSF-PINS #3): "Just had my car put back on an emission tester, still nice and
  clean despite it not having any cats now". Which module it ran then is UNKNOWN.

### 2.4 Other reports (context, mostly BOA or the BOB's own module)

- Most conversions run a BOB engine on the BOA module and loom or on an aftermarket module (S-CAPRI506
  2008-03-16: "BOB is EECV is major drama to use without the auto box - has exhaust sensors after
  catalysts - not realistic. The answer is to use the BOA management"; S-PH1684236 2017-07-15: "with
  minor work a boa ecu can run the bob"). FACT that they say so.
- "on the ford power forum theres detailsd of how to use the factory ecu and loom" (S-PH416242,
  2007-07-19). The fordpower technical boards are login-only today (S-FP9246).
- Nothing found names a Type 9 in a RUTH swap. No report found of a different flywheel or trigger
  wheel being fitted for the Mondeo module (section 4).

### 2.5 What was fitted, per report

| Item | Dave2302 (Puma) | Matt (Scorpio) | Label |
|---|---|---|---|
| Module | 1997 RUTH (MLF427), two of his own and Matt's | RUTH or RARE (CONFLICT, 2.3) | FACT that they say so |
| Engine | 3.0 24V Cosworth "FBE", freer intake and exhaust, no cats, custom headers | stock BOB ("a standard car", INFERENCE) | FACT / INFERENCE |
| Gearbox | modified automatic, manual select; 4x4 then RWD with a 4.27 diff | 2WD MT75 (TD or late 2.3 preferred) with a 4x4 V6 bellhousing front, 2.9 V6 flywheel | FACT that they say so |
| Injectors, MAF | not named; INFERENCE that the BOB engine's own were kept (the BOB loom was kept) | not named, same INFERENCE | UNKNOWN |
| Crank wheel and sensor | BOB's, wired straight to RUTH | BOB's, "wired direct to the ECU" | FACT (S-FP10169, S-ET20343) |
| Coil pack | BOB's coil pack, driven by RUTH's internal drivers, EDIS module out | same | FACT (S-FP10169, S-ET20343) |
| VIS | an IMRC control board rebuilt to drive BOB's VIS solenoid, a micro switch on BOB's VIS for the position feedback | the same, Matt's method | FACT (S-FP10169) |
| Wiring | "Rewire the EECV plug and add extra cables to a BOB loom"; clutch pedal switch on RUTH | same; traction control lost | FACT |

## 3. Symptoms the simulation must reproduce

| # | Symptom | Source | Label | For B4 |
|---|---|---|---|---|
| Y1 | Starts and runs, unmodified RUTH, on the BOB wheel, coil pack and loom; "doesn't run too bad", "runs and starts pretty well", competitive in rallies | S-ET20334, S-ET20430, S-FP10169 | FACT (reports) | stock RUTH must start, idle and drive on the BOB file with no gross fault |
| Y2 | Very slightly rich on a datalog of the stock car | S-ET20334 | FACT that he says so; INFERENCE that it is Matt's stock Scorpio | warm closed-loop and WOT lambda slightly below the target; a stated reason if not |
| Y3 | "Runs lean as heck" on two of three modules with the same image, in the modified 3.0 Puma | S-ET20345 | FACT (report); cause UNKNOWN | not a ROM effect (same image). Leads, none confirmed: adaptive (KAM) state; an injector or wiring fault (the two-cylinder injector fault, S-PP100870 summary); module hardware. B4 should run with fresh and learned adaptives, and report the trims |
| Y4 | VIS: RUTH cannot run BOB's VIS without an IMRC-type position feedback "to keep the ECU happy" | S-FP10169 (Matt) | FACT (report); INFERENCE that "unhappy" means RUTH's IMRC monitor codes (P1516-P1518, R6) | with BOB's VIS and no feedback, RUTH sets its IMRC code(s); with feedback, the VIS opens at RUTH's own speed (about 3275 rpm, R6) against BOB's 3200 rpm (section 5) |
| Y5 | The base map is not right for BOB ("Tweek the base map to get it correct then map it") | S-FP10169 (Matt) | FACT (report, unspecific) | expect fuel or spark errors at some loads; which ones is B5's |
| Y6 | Coolant reading out of range with the Scorpio sensor; normal with a Mondeo sensor | S-PP100870 | search summary, not read: weak | an ECT range code if BOB's sensor curve differs from RUTH's; the sensor curves are UNKNOWN |
| Y7 | Traction control does not work | S-FP10169 (Matt) | FACT (report) | out of scope (Scorpio TCS module), list only |
| Y8 | A wheel or timing problem is never reported | all of the above | FACT (absence in what was read) | see B1, section 4 |

Reported for the BOB's own module, not RUTH (for B7): engine rpm "spiking" when the clutch is
pressed on the automatic module (Matt); EGR, purge, exhaust-pressure sensor or post-cat oxygen
sensors unplugged set codes but do not change the running or enter LOS (Dave2302); a "leaning off"
when the module thinks EGR is operative (Dave2302); BOA module on BOB: VIS "hit and miss"
(Dave2302); large gains from a remap of the BOB module (S-FSF-PINS #11: "the difference in
performance is remarkable").

## 4. B1: where the 36-1 gap sits

The question: RUTH's internal ignition stage decodes the crank wheel; if it expects the gap at 90°
BTDC and the BOB wheel has it at 60°, every spark is 30° out.

| Finding | Source | Label |
|---|---|---|
| EDIS convention, engine at TDC cylinder 1: "EDIS-4 : missing tooth is exactly nine teeth (90°) ahead of the VR sensor, EDIS-6 : ... six teeth (60°) ..., EDIS-8 : ... five teeth (50°)" | S-MEGA-EDIS | FACT (aftermarket documentation of Ford's modules; Ford's own EDIS document not reached) |
| "The European Ford Scorpio 2.9 V6 24V Cosworth also uses the EDIS-6 module" | S-WIKI-EDIS | FACT that it says so |
| BOB: "on the 24 valve the EI is mounted on the offside wing behind the headlamp" (an external ignition module) | S-FS-EECV | FACT that it says so |
| So the BOB (and BOA) wheel has its gap at 60° BTDC | the two rows above | INFERENCE (strong): an EDIS-6 module needs the EDIS-6 wheel; no BOB or BOA wheel drawing was found |
| S-FS-EECV also writes "this gap is situated at 90° before TDC", in a page covering every Scorpio EEC-V engine ("on the flywheel or on a toothed disk attached to the crankshaft, depending on engine") | S-FS-EECV | FACT that it says so; INFERENCE that it is the four-cylinder (2.0/2.3 DOHC, EDIS-4) figure, as with WM97-EEC |
| Mondeo 1997 303-14: "this gap is located at 90° before top dead centre", one paragraph for every variant (Zetec-E, Duratec-VE, diesel) | WM97-EEC via `ignition-hardware.md` | FACT that it says so; INFERENCE (moderate) that it is the four-cylinder figure |
| Contour/Mystique/Mondeo 2.5 Duratec V6 on MegaSquirt: after dyno and timing-light work "48 degrees to tooth #1" lined the marks up; 60 had given low power | S-MSX74022 | search summary only |
| MegaSquirt's "tooth #1 angle" is the crank angle BTDC at which the first tooth after the gap passes the sensor; for a 4-cylinder Duratec (gap at 90°) the usual value is 80° | S-LB172759, search summaries | INFERENCE (search summaries) |
| Hence on the 2.5 V6 the gap passes the sensor about 58° BTDC (tooth #1 at 48° plus one 10° tooth), near the EDIS-6 60°, far from 90° (which would give about 80°) | arithmetic on the two rows above | INFERENCE (moderate; rests on a summarised post) |
| The Mondeo V6 automatic has "a separate unit" for ignition (FB): if that unit is an EDIS-6 on the same engine, the engine's wheel is an EDIS-6 wheel | FB via `ignition-hardware.md` | INFERENCE (weak: the automatic's flexplate trigger and the unit type were not seen) |
| **Swap evidence:** RUTH ran BOB engines on the BOB crank sensor and wheel, wired straight to the module, unmodified, "pretty well", competitive, "very slightly rich"; Dave2302 can "go back to EXIT, just add a EDIS module and alter my pin outs slightly", i.e. the same wheel serves the BOB's EDIS-6 and RUTH | S-FP10169, S-ET20334, S-ET20430 | FACT (reports) |
| A 30° spark error (retarded if RUTH expected 90° on a 60° wheel) would make the engine run hot and weak, not "pretty well"; nobody could correct it, as no definition existed | reasoning on the row above | INFERENCE (strong) |

**Verdict:** RUTH's stage expects the gap where the BOB's EDIS-6 wheel has it, 60° BTDC: INFERENCE,
strong, from the swaps and the MegaSquirt V6 figure. The 90° in WM97-EEC and S-FS-EECV is most
likely the four-cylinder figure in shared text. It stays a **CONFLICT** in name until a V6-specific
Ford page or a scope trace of a running Mondeo 2.5 (crank signal against spark) is found; the V6-only
Mondeo, Contour or Cougar manual pages were not reached. No report says a flywheel or trigger wheel
had to be changed.

## 5. B2: the BOB engine against the BOA file

What the BOB file changes from `ford-cosworth-boa-2.9-24v.toml`. The BOA file already takes its head,
cam and rpm data from the BOB manual; those become FACT for the BOB.

| Key | BOB value | Source | Label |
|---|---|---|---|
| id / name | BOB, Scorpio '95 (01/1995-1998), EEC-V, sequential injection | S-FS24V "The new engine code is BOB"; S-WSM95-IDX 329-04 "Sequential multiport Fuel Injection (SFI)"; S-ADAC-BOB 01/95 | FACT |
| bore, stroke, displacement | 93.0, 72.0 mm, 2935 cm3 | S-WSM-BOB, S-FS-ENG24 | FACT |
| compression | 9.7 (compression pressure 14 bar) | S-WSM-BOB, S-FS-ENG24 | FACT |
| firing order | 1-4-2-5-3-6 | S-WSM-BOB | FACT (BOB) |
| rod_length | **130.55 mm** (centres 130.515-130.585) | S-FS-ENG24 "Connecting rod. distance between bores mm130.515 - 130.585" | FACT for BOB. Also a lead for the BOA file, whose 139.2 mm is an unsourced placeholder (same block and crank: INFERENCE) |
| valves, valve events, lift | 34 / 30 mm; IVO 8 BTDC, IVC 62 ABDC, EVO 56 BBDC, EVC 14 ATDC, overlap 22; lift 9.5 / 9.5 mm | S-WSM-BOB, S-FS-ENG24 | FACT (BOB) |
| cam drive | "two simplex chains", two hydraulic tensioners | S-FS24V; S-FS-ENG24 "2 timing chains" | FACT |
| heads | "Both cylinder heads were shortened at the rear and the sump modified"; oil filter and thermostat housing moved; new exhaust manifolds | S-FS24V | FACT (no effect on the plant's keys) |
| variable_intake | **true**: variable resonance; secondary ducts closed below 3200 rpm, opened above ("As the engine speed rises above 3,200rpm, the VIS regulator receives a signal from the EEC V and closes, which causes the butterfly valves ... to open"); vacuum through an EEC-V solenoid | S-FS-VIS; S-FS24V; S-WSM95-IDX ("Regulator – Variable Inlet System Vacuum") | FACT that the pages say so; whether the switch also depends on throttle is UNKNOWN |
| throttle body | carried over from the BOA ("carrying over only the throttle body from the previous design") | S-FS24V | FACT; bore still UNKNOWN (as BOA file) |
| manifold_volume, runner lengths | new inlet ("silver octopus") | S-FS24V | UNKNOWN; keep PLACEHOLDER |
| EGR | fitted, "to reduce NOx emissions on light load operation"; the manual lists an EGR valve, a vacuum regulator and an "Exhaust Gas Recirculation System Pressure" transducer | S-FS24V; S-WSM95-IDX link titles | FACT for the parts listed; INFERENCE that it is the vacuum valve + EVR + pressure-feedback type that RUTH's EGR loop also uses (R6: DPFE on A/D 7, EVR duty) |
| exhaust | one catalyst per bank (two), post-cat oxygen sensors | S-FS24V; S-CAPRI506 | FACT |
| peak_power | **154.5 kW = 210 PS DIN at 6000 rpm** (151.4 kW EEC at 6000) | S-WSM-BOB, S-FS-ENG24 | FACT. CONFLICT: S-ADAC-BOB 152 kW (207 PS), S-FS24V "206bhp at 6000rpm", S-WIKI-COLOGNE "210 bhp (157 kW; 213 PS)" (a unit slip) |
| peak_torque | **286.6 N m DIN at 4250 rpm** (281 N m EEC); bmep 12.27 bar DIN, 12.03 bar EEC (calc: 4 pi T / 2.935e-3) | S-WSM-BOB, S-FS-ENG24; S-FS24V "207 ft/lb at 4250rpm" | FACT. CONFLICT on the speed: S-ADAC-BOB 281 N m at 4500, S-AD8144 at 4200 |
| max_rpm | **6150 / 6250 rpm** ("Max. engine speed") | S-WSM-BOB, S-FS-ENG24 (two sources, one data set) | FACT that the manual says so; which figure is the cut and which the limit is UNKNOWN |
| idle_rpm | 730 rpm N, 650 rpm D | S-WSM-BOB | FACT (for the automatic car; a manual has no D) |
| octane | Super 95 RON unleaded | S-FS-ENG24 | FACT |
| injectors | Bosch 0 280 155 609, "201cc/min at 3 bar", 14.9 ohm, high impedance | S-INJ-BOB | search summary only. If true, about 137-141 g/min of n-heptane (calc, density 0.684-0.70), the same as the Duratec's 0 280 155 771 at 137 g/min (Duratec file, S-INJ): INFERENCE (weak) that RUTH's injector slope already fits BOB's injectors, which would agree with Y1/Y2. The BOA's are different: 0 280 150 770, Ford 919F9F593AA, "150 g/min ( 214 cc/min )", "these will not work in BOB engine" (S-BW770, FACT that the listing says so) |
| fuel pressure | not found for BOB (the 323-04 specifications page lists only two torques) | S-WSM95-IDX | UNKNOWN |
| MAF meter | not found for BOB; a BOA meter is listed as Ford 91GB-12B579-AA (b-parts, search summary) | — | UNKNOWN |
| ECT sensor curve | not found | — | UNKNOWN (Y6) |
| ratings curve, VE by speed | not found | — | UNKNOWN |

## 6. B2: the gearboxes and the car

### 6.1 MT-75 (the box in Matt's car)

| Box | 1st | 2nd | 3rd | 4th | 5th | Rev | Source | Label |
|---|---|---|---|---|---|---|---|---|
| Scorpio '95 2.5 TCI diesel and 2.3 DOHC 16V MY '98 | 3.61 | 2.08 | 1.36 | 1.00 | 0.76 | 3.26 | S-WSM95-MT75, S-FS-MT75 | FACT |
| Scorpio '95 2.0 DOHC 16V and 2.3 DOHC 16V MY '97 | 3.61 | 2.08 | 1.44 | 1.00 | 0.83 | 3.26 | S-WSM95-MT75, S-FS-MT75 | FACT |
| Scorpio '95 2.0 DOHC 8V | 3.89 | 2.08 | 1.34 | 1.00 | 0.82 | 3.51 | S-WSM95-MT75 | FACT |
| Granada/Sierra 2.9 V6 MT75 ("MT75 ratios in 2.9l models (from haynes V6)") | 3.61 | 2.08 | 1.36 | 1.00 | 0.83 | 3.26 | S-PH444564 (bil, 2007-10-01, quoting Haynes) | INFERENCE (a forum quote of a manual) |

The Scorpio '95 manual lists no MT-75 for the 2.9 24V: the 24V was automatic only (FACT, S-WSM95-MT75
table; S-FS-DIFF "It is standard on the 24Vs"). Matt's box is a hybrid: "A 2WD MT75 gearbox preferably
a TD or late 2.3" behind a V6 bellhousing from a Granada or Sierra 4x4 (S-FSF-PINS); "the bell housings
arent removable, so you will need the front half of the 4x4 box, and the back half 0f the 2.0 box"
(S-PH895657, 2010-08-25). Which half carries the gear set, so which ratios such a hybrid has, is
UNKNOWN. All candidate sets share 1st 3.61, 2nd 2.08, 4th 1.00 and reverse 3.26; 3rd is 1.36 or 1.44,
5th 0.83 or 0.76. Proposed vehicle file: the TD / late 2.3 set (Matt's stated preference, FACT for
those ratios, INFERENCE that his box has them), with the 2.9 V6 set as the alternative.

Torque: BOB's 281-287 N m against an MT75 "Officially rated at 220 Nm, handles up to 300 Nm+"
(S-BK-MT75, a seller; INFERENCE, weak). Clutch: Matt used an Escort Cosworth clutch, later an AP
Racing heavy-duty kit (S-FSF-PINS #9).

### 6.2 Type 9 (no RUTH swap found with one)

| Box | 1st | 2nd | 3rd | 4th | 5th | Rev | Source | Label |
|---|---|---|---|---|---|---|---|---|
| Type 9 "N3", 2.8 V6 (Sierra, Capri, XR4x4) | 3.36 | 1.81 | 1.26 | 1.00 | 0.83 | 3.36 | S-PH444564 (Haynes Sierra V6 82-91, quoted); S-OSF84995 ("5th on 2.8 V6 : 0.825") | INFERENCE (forum quotes of Haynes; two posts agree) |

The V6 Type 9 has a longer input shaft than the four-cylinder box (S-PH444564, INFERENCE) and is
called weak for this engine's torque by builders (search summaries; not verified).

### 6.3 The Scorpio

| Key | Value | Source | Label |
|---|---|---|---|
| final_drive | **3.64**, 7 1/2" axle: "2,9 V6 Cosworth Automatic transmission 3,64 7 1/2''" | S-WSM95-AXLE; S-FSF-DIFF ("2.9 24v 3.64") | FACT for the automatic car; INFERENCE that a manual conversion keeps it (no report says otherwise; Dave2302's Puma used 4.27, a different car) |
| tyre | 205/65R15 (ADAC, 2.9 V6 24V saloon 01/95-08/96 and Ghia 01/95-09/97) | S-ADAC-BOB | FACT that ADAC says so. CONFLICT: the manual lists 195/65 R15, 205/60 R15 and 205/55 ZR16 for the saloon, not 205/65 (S-WSM95-TYRE); auto-data 205/60 R15 (S-AD8144) |
| radius | 0.314 m for 205/65R15 (unloaded 323.8 mm less about 3 %); 0.304 m for 205/60R15 | calc, as the Mondeo file | INFERENCE |
| mass | **1564 kg "Leergewicht (EU)"**, saloon, automatic | S-ADAC-BOB | FACT for that car. CONFLICT: 1618 kg saloon (S-AD8144), 1591 kg Turnier (S-AD8151). INFERENCE that the EU figure includes a 75 kg driver (the EU kerb-mass rule, not stated on the page). The MT75 against the A4LDE changes the mass by an UNKNOWN amount |
| dimensions | wheelbase 2770 mm, length 4825, width 1760, height 1402 mm; 0-100 km/h 9.0 s, 225 km/h (automatic) | S-ADAC-BOB | FACT (a check for the drive model, not a key) |
| cda | not found | — | UNKNOWN (PLACEHOLDER) |
| vss_pulses_per_mile | MT75 VSS differs from the automatic's; the drive pinion is matched to the axle ratio | S-FSF-DIFF | UNKNOWN count. RUTH divides by 8000 (vehicle file of RUTH): if the BOB car's sensor gives another count, RUTH's road speed reads wrong (B4 should state it) |

## 7. B2: swap parts as hardware data

| Part | What the reports say | Label |
|---|---|---|
| Injectors | not named; INFERENCE that the BOB's own were kept; BOB injector data in section 5 | UNKNOWN which; BOB's flow a search summary |
| MAF meter | not named; INFERENCE that the BOB's was kept (BOB loom kept) | UNKNOWN part and curve |
| Coil pack | BOB's six-tower wasted-spark pack driven from RUTH's internal drivers, the EDIS module removed | FACT (S-FP10169, S-ET20343); coil primary resistance UNKNOWN |
| Crank sensor and wheel | BOB's, wired to RUTH | FACT; gap 60° INFERENCE (section 4) |
| VIS actuator | BOB's vacuum solenoid driven through a rebuilt Mondeo IMRC board, with a micro switch on BOB's VIS feeding RUTH's position input | FACT (S-FP10169) |
| Clutch switch | fitted to RUTH ("I've got a clutch pedal switch on the RUTH already") | FACT (S-FP10169, Dave2302 2013-02-04) |

## 8. Open items

1. **fordpower technical threads are login-only:** topic 9246 (the Mondeo-module wiring comparison
   Matt cites) and 10121 (the EACH reflash), and the "technical / engine / 24v" boards. The owner
   (or anyone with an account) could read them; they likely hold the pin map and the running notes.
2. Pages that could not be fetched: S-PF441333 (passionford, Cloudflare), S-PP100870 (pumapeople,
   down), S-MSX74022 (msextra), S-INJ-BOB (host not in the session's allowed network), the Wayback
   Machine (blocked by egress policy), retro-rides and talkford (bot challenges). Their content here
   is search summaries only.
3. **Which module Matt ran** (RUTH or the ST24's RARE): CONFLICT (2.3).
4. **Y3, the lean modules with the same image:** cause UNKNOWN.
5. **B1:** a V6-specific Ford page (Mondeo 2.5 V6, Contour/Mystique or Cougar 2.5 303-14) or a scope
   trace of a running Mondeo 2.5 V6 to turn the 60° INFERENCE into FACT and close the CONFLICT.
6. BOB data not found: injector flow from a datasheet (only a seller's 201 cc/min), fuel pressure,
   MAF part and curve, ECT sensor curve, throttle bore, manifold volume, runner lengths, the
   power/torque curve, EGR valve type confirmed for the 24V, whether the VIS switch depends on load,
   which of 6150 / 6250 rpm is the cut.
7. Car data not found: cd x A, the MT75 VSS pulses per mile, the manual car's mass, the tyre CONFLICT.
8. Gear set of the MT75 hybrid (which half carries the gears): UNKNOWN; offer both sets.
9. Dave2302's "3.0 ... FBE" engine is not a stock BOB; the BOB file models Matt's stock engine, and
   Y3 may belong to the modified engine.
