# The 5.0's friction against the sources: warm, cold and at cranking speed

Research note, 2026-12-01. Engine file `emulator/definitions/engines/ford-302-ho-1989.toml`
(the 5.0 HO, strategy A9L). Labels as in `friction-sources.md`:
- **FACT**: read by me in the named source ("full text": I read the document; "fetched page": I
  read the page through a fetch; "search summary": only a search engine's summary).
- **INFERENCE**: derived by me, with the reasoning and what would confirm it.
- **REPORTED**: a forum or retailer statement; not used for a value.
- **UNKNOWN**: not found.
- **Run**: a run of this repository's plant, FACT for the plant (not for the engine).

Why: the 5.0 fails two crank-phase tests on main (`key_a9l::clear_flood_at_wot_cranking` at
20 °C, `phase_follows_a9l_flags_through_a_cold_start` at −7 °C) and three cold starts on the held
cold-start branch (`worktree-agent-a2181282392c835ee`), all since the cold-oil friction (commit
5c9a4f05). This note asks which friction term, if any, the sources say is out.

---

## 1. Sources and their figures

### 1a. Ford's own figures for this car

| Figure | Value | Source | Label |
|---|---|---|---|
| Starter current under normal load | **130-220 A** | S-F93-START (1993 Mustang Workshop Manual 03-06, specifications) | FACT for the values; the pairing of value and heading is INFERENCE (the page's text runs the headings then the values: "Motor Diameter, Current Draw Under Normal Load, Normal Engine Cranking Speed, Min. Stall Torque @ 5 Volts, Max. Load, No Load" against "101.6mm, 130-220 Amps, 140-220 RPM, 14.7 Nm, 800 Amps, 70 ± 10 Amps", fetched page read in source order) |
| Normal engine cranking speed | **140-220 rpm** | same | FACT (same pairing) |
| No-load current | 70 ± 10 A | same | FACT |
| Condition | "at normal engine temperature" is stated for the voltage-drop limit on the same page; that the current and speed are warm figures is INFERENCE | same | INFERENCE |
| Engine oil | Lubricant specifications table: "Engine Oil, MOTORCRAFT: 5W30 Super Premium XO-5W30-QSP ESE-M2C153-E" and "10W30 Super Premium XO-10W30-QSP", "API Category SG", with "5.0L HO Plus" in the same rows | S-F93-LUB (1993 Mustang Workshop Manual 00-03, Maintenance and Lubrication, specifications), fetched page | FACT that Ford lists **both 5W-30 and 10W-30** for this car, 5W-30 first. Which grade the factory filled: UNKNOWN. The owner's guide's temperature chart was not found: a forum thread reports that it gives 5W-30 for freezing weather and 10W-30 otherwise (REPORTED, page refused with HTTP 403) |
| Oil capacity | 5.0 US qt with filter (1994) | search summary of the 1994 specifications | REPORTED, not used |

The 1989 owner's guide itself was not found. Ford's later Mustang guides (2007-2010, fetched
summaries) give 5W-30 only; they are not this engine's.

### 1b. Motoring and friction MEP of a comparable engine

No measured motoring or friction MEP of a Ford 302 or any pushrod V8 of the period was found
(UNKNOWN). Searches for Ford 5.0, GM 5.7 and "pushrod V8" motored FMEP returned no data; the one
5.0 V8 friction figure found (the Jaguar AJ133 NA V8 at the University of Bath, Turner et al., SAE
Int. J. Engines 7(1), 2014, full text read) is warm-only, OHC, and given only as a figure.

The nearest measured data, all from `friction-sources.md` and re-read where marked:

| Engine | Condition | Figure | Source | Label |
|---|---|---|---|---|
| Ford 1.8 IDI diesel, motored, without ancillaries | 82 °C, 1000 rpm | 0.94 bar (Ford's own firing data 1.02 bar) | S-BUR p. 80 | FACT (full text) |
| same | warm, against speed | "just under one bar and almost independent of speed", "a small increase at very low speeds" | S-BUR p. 81 | FACT |
| same | −20 °C, against speed (quasi-steady speed sweeps after a warm-up from −25 °C) | "rises from under 2½ bar at 100 rpm to 4½ bar at 1000 rpm"; crankshaft and pistons "show a considerable dependence on engine speed, consistent with a hydrodynamic lubrication regime" | S-BUR p. 81 | FACT |
| Ford 2.2 P-type diesel, decompressed | −20 °C: 2.2, 3.1, 3.8 and about 5 bar at 100, 200, 300 and 700-1000 rpm; +85 °C: 1.1 bar at 100 rpm, 0.8 from 200 rpm | S-BUR Fig. 7.8 (graph reading in `friction-sources.md` 6) | FACT |
| Initial friction ratio FR_I against speed | "no significant change with speed" at or above 500 rpm; at 250 rpm "significantly lower, reduced by about 12%" (P-type, decompressed) | S-BUR p. 93 | FACT |
| Ford 2.0 DOHC 8V SI, 10W-30, fired warm-up from 20 °C, 2800 rpm | 2.46 × the 500 s value at ≈5 s (oil ≈18 °C); 1.58 at 50 s | S-DAR Fig. 6.3 (`friction-sources.md` 1a) | FACT |
| same engine, 20W-50, from −10 °C | 3.7 × warm at the start, 2.1 at 50 s | S-DAR Fig. 6.4 | FACT |
| same engine | n = 0.19 (10W-30), 0.16 (20W-50), whole friction with ancillaries against sump-oil viscosity, 1000-2800 rpm; start factor "assumed to be 1.5 times" at a 20 °C start, larger at −10 °C | S-DAR pp. 60-63 | FACT |

### 1c. Cranking speed against temperature

| Engine | Measured | Ratio, cold to warm | Source | Label |
|---|---|---|---|---|
| 1993 Mustang, normal | 140-220 rpm | – | S-F93-START | FACT |
| Ford 1.8 IDI diesel, unfuelled, 10W-30, vehicle starter | "typically up to 250 rpm at +20°C and up to 155 rpm at -20°C"; p. 53: at −20 °C "the starter circuit is used unmodified, giving an average speed of 155 rpm" | 0.62 | S-BUR pp. 53-54 | FACT |
| Volvo NED diesel, Bosch R78-M45 | 230 rpm at 22 °C, 145 at −19 °C | 0.63 | S-AZZ (`starter-sources.md` 2c) | FACT (graph reading) |
| Volvo petrol (four-cylinder) | normalised speed −30 against +20 °C | 0.40 | S-CHA14 (`starter-sources.md` 2c) | FACT (graph reading) |
| Ford 1.8 IDI diesel | 5W-30 against 10W-30: "negligible" at higher temperatures, "a 13% rise in cranking speed observed at -25°C" | – | S-BUR p. 28 | FACT |
| Gasoline engines, generic | minimum starting speed at −20 °C 60-100 rpm | – | S-BOSCH-AS p. 61 Table 2 | FACT |
| Generic | cold friction "heavily dependent on the viscosity"; the text's "two or three times greater than at normal engine operating temperature" is said of the oil's viscosity, which is wrong by orders of magnitude for the viscosity, so the intended quantity is unclear | S-BOSCH-AS p. 57 | FACT for the words; not used |

No measured cranking speed or cranking torque of a 5.0, or of any petrol V8, against
temperature was found (UNKNOWN). SAE J1253 and the CRC L-495 cranking data behind ASTM D5293 were
not reachable.

### 1d. Cold-oil scaling measured on V8s

None found (UNKNOWN). Every measured index is from four-cylinder engines: n = 0.19 and 0.16 on
the Ford 2.0 SI (S-DAR), 0.19-0.24 on Ford SI engines (Christian, quoted in S-DAR and S-MOR),
0.25-0.32 on Ford diesels (S-BUR). The S-SH03 per-term index (0.5 on hydrodynamic terms) is still
unread (MIT DSpace answered HTTP 429 again).

---

## 2. The plant's terms (runs and arithmetic, 2026-12-01, main at `5851a442`)

### 2a. Chen-Flynn parts and the oil terms

The file: a = 0.92 bar, b = 0.006, c = 0.05 bar·s/m, d = 0.001 bar·s²/m², stroke 76.2 mm,
compression 9.0, 10W-30 Walther (S-MOR), n = 0.19, reference 88 °C, `[oil.start_ratio]` S-BUR's
line, starter 375 N·m / 212 rpm. Computed with the plant's own `PlantFriction::fmep_pa` and
`OilFriction::ratio` / `start_ratio` (a scratch test, not committed); cranking with MAP 0.95 of
baro and no burn, idle with MAP 0.35-0.40 and burn 0.8:

| T (°C) | ν (cSt) | R = (ν/ν₈₈)^0.19 | start factor | rpm | a | b·p_max | c·S_f | d·S_f² | warm FMEP | rubbing | pumping | loss (N·m) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 88 | 13.4 | 1.000 | 1.000 | 161 | 0.920 | 0.100 | 0.032 | 0.000 | 1.053 | 1.053 | 0.05 | 43 |
| 88 | | | | 800 | 0.920 | 0.120 | 0.160 | 0.010 | 1.210 | 1.210 | 0.60 | 71 |
| 20 | 149 | 1.580 | 1.370 | 161 | | | | | 1.053 | 2.280 | 0.05 | 92 |
| 20 | | | | 800 | | | | | 1.210 | 2.619 | 0.60 | 127 |
| 0 | 502 | 1.991 | 1.663 | 161 | | | | | 1.053 | 3.487 | 0.05 | 139 |
| 0 | | | | 800 | | | | | 1.210 | 4.007 | 0.60 | 181 |
| −7 | 841 | 2.197 | 1.766 | 122 | | | | | 1.045 | 4.054 | 0.05 | 161 |
| −7 | | | | 700-1000 | | | | | 1.17-1.26 | 4.55-4.87 | 0.60-0.65 | 204-215 |
| −20 | 2579 | 2.718 | 1.955 | 90 | | | | | 1.04 | 5.55 | 0.05 | 220 |
| −20 | | | | 800 | | | | | 1.210 | 6.429 | 0.60 | 276 |

(The start factor fades with `start_decay` 50 s once the engine turns: by 2 s it is 0.96 of the
excess shown.) At idle `a` is 76 % of the warm rubbing FMEP and 87 % at cranking speed.

### 2b. Cranking runs (key to START at wide-open throttle, A9L's clear-flood: no fuel)

| Soak | 88 °C | 20 °C | 0 °C | −7 °C | −20 °C |
|---|---|---|---|---|---|
| Crank speed (rpm) | 188 | 161 | 135 | 122 | 89-91 |
| Loss (N·m) | 42 | 90 | 137 | 160 | 217 |
| Ratio to 88 °C | 1 | 2.14 | 3.26 | 3.81 | 5.17 |

### 2c. A9L's own idle air as the anchor (runs on the held branch merged into a scratch branch)

The plant's net torque and combustion through key starts, with A9L's desired air Desmaf (0x158,
1/4096 lb/min), desired speed Dsdrpm (0x166, × 16 rpm) and the meter's air (logged every 0.1-1 s):

| Soak | Time | rpm (desired) | Desmaf / meter (lb/min) | Combustion / loss (N·m) |
|---|---|---|---|---|
| 88 °C | 30-40 s | 719-732 (752) | 0.904-0.914 / 0.75-0.78 | 72 / 72 |
| 20 °C | 3-12 s | 1047-1142 (1216) | 1.99-2.29 / 1.91-2.22 | 123-131 / 123-131 |
| −7 °C | 1.3-1.7 s | 906 → 685 (1024) | 2.00-2.07 / 2.06-2.34 | 190-219 / 205-214, then the sync-gap stall at 1.8 s |

- **Warm (FACT for the plant, INFERENCE as an anchor):** the plant idles 20-30 rpm under A9L's
  desired speed on 0.75-0.78 lb/min of metered air; A9L's warm feed-forward at 730 rpm is
  fn939C × T9366 / 2 = 103 × 64 / 2 / 4096 = 0.80 lb/min (`a9l-tables-and-idle.md` 6.2). The
  plant needs 4 % less air than the module's own model of the engine: **the warm friction fits
  A9L's idle air within about 4 %**, as it was fitted (the file's `a` src). No public A9L datalog
  of warm idle MAF was found; a forum figure of "approximately .6 volt" at idle (REPORTED,
  stangnet, attributed to a Chilton manual) is 0.53 lb/min through A9L's MAF transfer 0x8DE2,
  and the same author reports up to 1.2 V on his own car without fault; not used.
- **20 °C:** A9L commands 2.0-2.3 lb/min for 1216 rpm; the plant runs 75-170 rpm under that on the
  same air. At the plant's own torque per gram there (73 N·m per g a cycle), A9L's command at its
  desired speed carries about 120 N·m against the plant's 131 N·m loss there: **the plant's 20 °C
  idle loss is about 10 % above what A9L's air carries** (INFERENCE).
- **−7 °C:** A9L asks for 1024 rpm on about 2.0 lb/min (1.77 g a cycle at 1024 rpm); at the
  torque per gram the plant gave on the flare (85-87 N·m per g a cycle) that is about 155 N·m,
  against the plant's 215 N·m loss at 1024 rpm: **about 40 % above** (INFERENCE).
- The INFERENCE rests on A9L's feed-forward being Ford's estimate of the engine's need, which the
  integral (Ipsibr) and KAM only trim. It would be confirmed or refuted by a logged cold start of
  a stock 5.0 (Desmaf, MAF and rpm against time).

---

## 3. The plant against the sources

1. **Warm friction (a, b, c, d): consistent.**
   - Cranking: 42-44 N·m at 161-188 rpm. Through the surrogate starter's current line
     (`starter-sources.md` 2d: 379 N·m at 985 A, 75 A no load, so 0.417 N·m per A above no load),
     Ford's 130-220 A is **23-62 N·m** (INFERENCE). The plant sits in the middle (about 175 A),
     and cranks warm at 188 rpm, inside Ford's 140-220.
   - Idle: 1.17-1.21 bar of rubbing friction with accessories at 700-800 rpm; S-BUR's Ford
     diesel measured 0.94-1.02 bar at 1000 rpm without ancillaries and S-DAR's Ford 2.0 SI
     1.26 bar at 2800 rpm with them. A 1989 V8 with a mechanical fan, power steering and an
     alternator at idle can carry 0.2-0.3 bar of accessories (INFERENCE, not sourced).
   - A9L's own warm idle air: within 4 % (2c). **No change.**
2. **Quasi-steady cold ratio R(T) (n = 0.19): consistent where measured.** At 1000-2800 rpm it is
   S-DAR's fit on a Ford SI engine; the VW 1.3 L motored data give 1.8-1.9 at 20 °C and 3.1 at
   −15 °C against the plant's 1.58 and 2.49 (plant lower).
3. **Start factor: consistent where measured.** At 1000 rpm it is S-BUR's line (FACT); at 20 °C
   S-DAR's SI value (1.5) is above the plant's 1.37. At −10 °C S-DAR measured 3.7 × warm at the
   start with 20W-50 at 2800 rpm; the plant gives 4.2 with 10W-30 (R 2.30 × 1.81), 14 % above,
   with a thinner oil. Taken as within the ±20 % S-DAR p. 61 reports for the method.
4. **At cranking speed: the plant's cold excess is too large, by about a quarter (INFERENCE).**
   - The plant applies R and the start factor measured at 1000-2800 rpm unchanged at 90-190 rpm.
     S-BUR measured on two Ford engines that the cold excess falls with speed (−20 °C: under
     2½ bar at 100 rpm against 4½ at 1000; P-type 0.26 and 0.55 of the 1000 rpm excess at 100 and
     200 rpm) while warm friction is flat, and FR_I is 12 % lower at 250 rpm.
   - The cranking speeds agree. With the surrogate starter and the S-BUR battery line
     (`starter-sources.md` 2d) the plant's −20 °C crank is **0.46** of its 20 °C crank (−30 °C:
     0.22); measured: 0.62 and 0.63 at −20/−19 °C (two diesels, S-BUR's 1.8 IDI and S-AZZ), 0.40 at −30 °C (a petrol
     engine). To crank at those ratios the plant's loss would be about 25 % lower at −20 and
     −30 °C (173 against 218 N·m; 231 against 289 N·m).
   - Applying S-BUR's quasi-steady speed shape in full overshoots the other way (0.73 at −20 °C,
     0.63 at −30 °C). The truth lies between, and no SI or V8 measurement at crank speed decides
     where: the shape is the open term.
5. **The oil grade.** Ford lists 5W-30 first, and 10W-30 (1a). With S-MOR's 5W-30 constants and
   n = 0.19, R is 4 % lower at 20 °C, 7 % at −7 °C, 9 % at −20 °C, 12 % at −30 °C. On the plant
   that raises the crank from 87 to 98 rpm at −20 °C and from 120 to 126 at −7 °C: the same
   direction as S-BUR's measured 13 % at −25 °C, and larger (21 % on the plant at −25 °C), as item
   4 expects of a plant that over-weights the viscous part at crank speed.

**Is the start factor the main excess?** Not on the evidence: at 1000 rpm and above it sits
inside the measured SI figures. The excess the sources show is at crank speed (item 4), and it is
in R and the start factor together, both taken from 1000-2800 rpm data. At the −7 °C post-flare
(700-900 rpm), where the start factor and R are inside their measured range, A9L's own air
carries about 40 % less loss than the plant has (2c); that gap is not traced to a friction term
(section 5).

---

## 4. The warm anchor

The warm friction fits A9L's own idle air: the plant needs 0.75-0.78 lb/min at 719-732 rpm where
A9L's feed-forward gives 0.80 (2c), 4 % apart, against the BOB's fit for comparison. Nothing to
refit.

---

## 5. Recommendation and what was built

| Key | Change | Source | Label |
|---|---|---|---|
| `[friction] a, b, c, d` | none | Ford's crank current band, A9L's warm idle air (3.1, 4) | as they are |
| `[oil] grade` | 10W-30 PLACEHOLDER → **5W-30** | S-F93-LUB lists Motorcraft 5W-30 and 10W-30 Super Premium (FACT); 5W-30 taken as the one listed first and the one reported for freezing weather (REPORTED) | INFERENCE |
| `[oil] walther_w1`, `walther_w2` | 19.0638 / −3.0724 → **17.9821 / −2.8894** | S-MOR Table 3.11, SAE 5W-30 | FACT for the constants |
| `[oil] viscosity_exponent` | 0.19, kept | S-DAR measured 10W-30 (0.19) and 20W-50 (0.16), not 5W-30 | INFERENCE for 5W-30 |
| `[oil.start_ratio]`, `start_decay` | none | S-BUR, S-DAR (3.3) | as they are |
| a speed dependence of the cold excess below ~500 rpm | **not built: blocker** | S-BUR (diesel) gives its direction and an upper bound; the cranking ratios (3.4) say about a quarter at −20 to −30 °C; no SI data decide its shape | – |

**Predictions with 5W-30 (arithmetic, before the runs):**
- 20 °C crank: loss 88 N·m, **162 rpm** (161 now). The 171 rpm the phase reader needs is not
  reached, so the reader's flicker stays (`clear_flood_at_wot_cranking` then passed only by where
  its last sample fell: section 6).
- −7 °C crank: 151 N·m, **126 rpm**: `phase_follows_a9l_flags_through_a_cold_start` still fails.
  That test cranks at −7 °C, where passing would need a loss under 72 N·m, 1.7 × the warm crank
  loss: no source supports that.
- −7 °C post-flare at 800 rpm: rubbing 1.21 × 2.04 × 1.74 = 4.30 bar, 169 N·m, plus pumping
  about 23: **about 192 N·m** against 205-214 now, level with the 190-200 N·m of combustion the
  flare made. The sync gap (`module-film-models.md` §6.4 item 2) is unchanged, so the starts are
  expected still to stall there.

**The two `key_a9l` tests are not a friction question (FACT, ledger and ROM notes).** The GUFB
ledger's phase reader tests "no PIP" as Tslpip > Vpiptm (`ledger.toml` 4802), and Vpiptm (0x8ED6,
90 ms) is A9L's code-14 erratic-PIP limit, read only at Rpmx4 ≥ 500 rpm
(`engine-sim-a9l.md`:115). Below 60 / (4 × 0.088) = 171 rpm a cranking V8 always passes it. Ford's
own normal crank is 140-220 rpm (S-F93-START), so a real 5.0 at 20 °C may crank under 171 rpm.
What closes them is a "no PIP since power-up" signal traced in A9L for the phase reader
(`starter-sources.md`, Applied, last item), not a plant change.

**What would settle the crank-speed term:** a motored or cranking torque against speed (80-300
rpm) of a petrol V8 soaked at 20, 0, −10 and −20 °C with a stated oil, or Ford's cranking current
of a 5.0 at those soaks with the starter's own curve (SAE J1253 data; the CRC L-495 engines).

## 6. Results (runs, 2026-12-01)

**On this branch** (main at `5851a442` with `ledgers-complete` merged, plus the 5W-30 change):
`cargo test --release -p eec-emu --no-fail-fast`, before the change 1466 passed and 2 failed (the
`key_a9l` pair); after it and the re-pins below, 1467 passed and 1 failed (`phase_follows_a9l_flags_through_a_cold_start`).
- The change moved five pins, each re-recorded with its reason named beside it:
  `ledger_gufb` `a9l-config.txt` (the oil's constants) and `a9l-readings.txt` (the 85 °C dyno run
  reads 1500 against 1498 rpm), `tfi_golden` `GOLDEN` and `GOLDEN_T0` (the 85 °C crank catches at
  another instant), and `engine_natural`'s macOS pin for A9L (the warm-up run). The TFI and natural
  pins were recorded on macOS only; the Linux natural pin was already stale (its own comment).
- `defs_files::the_plant_reads_the_oil_and_scales_friction_with_it` now expects the 5.0's 5W-30
  ratios (1.53 at 20 °C, 2.14 at −10 °C against 90 °C), the other files' 10W-30 as before.
- **`clear_flood_at_wot_cranking` passes, but only by where its last sample falls.** The crank is
  162 rpm; the phase reader still flickers ClearFlood/KeyOn every 0.1-0.3 s (its log: KeyOn at
  0.29, 0.57, 0.66, 0.93, 1.12, 1.30, 1.48 s), and the 1.5 s read now lands on ClearFlood. The
  test does not assert against the flicker. It is not a fix; the blocker in section 5 stands.
- **`phase_follows_a9l_flags_through_a_cold_start` fails** as predicted (crank 126-128 rpm at
  −7 °C, the same Crank/KeyOn flicker).

**On the scratch branch** (this branch's change on a merge of `worktree-agent-a2181282392c835ee`;
not committed): the three A9L cold starts still fail.
- `routines_a9l::cold_start` and `cold_start_key` (−7 °C): stall. The run (log every 0.1 s):
  cranks at 127-128 rpm (160 before), flares to 961 rpm at 1.3 s, then falls to 748 rpm by 1.6 s
  with combustion 174-196 N·m against a loss of 194-201 N·m (205-214 before; predicted about 192),
  and stalls at 1.7-1.8 s in A9L's sequential-sync gap (`module-film-models.md` §6.4 item 2).
- `engine_a9l::a9l_starts_on_combustion_from_the_key_at_minus_20`: fails as before ("running
  without a stall at 6.00 s").
- So the post-flare balance is about level now and the stall is the sync gap's, as predicted.
  With the loss lower the flare's combustion is lower too (the engine's speed and charge differ);
  the remaining gap is the 40 % the module anchor shows at −7 °C (2c), not traced to a term.

## 7. Blockers

1. **Closed 2026-12-01 (`phase-no-pip.md`): the reader now reads First_pip, R2D.4.** **The `key_a9l` pair: the phase reader's "no PIP" test**, not friction (section 5). Needed: a
   signal traced in A9L for "no PIP since power-up" (or a crank test the strategy itself makes), so
   the reader does not depend on the crank being above 171 rpm. Tried: every sourced friction and
   grade figure; none brings the −7 °C crank above 171 rpm, and the 20 °C one reaches 162.
2. **The cold excess at cranking speed** (3.4): about a quarter too large at −20 and −30 °C on the
   cranking-speed evidence; S-BUR's diesel speed shape bounds it but over-corrects; no SI or V8
   data. Settled by the measurement in section 5.
3. **The −7 °C idle loss against A9L's own cold air** (2c): about 40 % above what the module's
   command carries in the plant's own torque per gram. Not traced to a friction term (R and the
   start factor sit inside the measured SI figures at 1000 rpm and above). Settled by a logged
   cold start of a stock 5.0 (rpm, MAF, Desmaf against time), which would also show whether the
   real engine dips after its flare.
4. **Oil grade and its exponent:** the factory fill is UNKNOWN (Ford lists two grades), and n
   for 5W-30 is not measured.

---

## Sources read

- S-F93-START: Ford 1993 Mustang Workshop Manual, section 03-06 Starting System, specifications
  (fetched page, read in source order): https://www.fordservicecontent.dealerconnection.com/pubs/content/~WSPB/~MUS~LEN/19/SPB36013.HTM
- S-F93-LUB: Ford 1993 Mustang Workshop Manual, section 00-03 Maintenance and Lubrication,
  specifications, lubricant table (fetched page):
  https://www.fordservicecontent.dealerconnection.com/pubs/content/~WSPB/~MUS~LEN/19/SPB03012.HTM
  (section 00-03's general page SPB03001.HTM was fetched too: no oil grade on it).
- S-BUR: J. A. Burrows, PhD thesis, Nottingham 1998 (full text, downloaded): pp. 25-29 (ch. 3),
  pp. 53-54, pp. 75-84 (ch. 7), pp. 91-94 (ch. 8).
- S-BOSCH-AS: Bosch, *Alternators and Starter Motors* (2003), pp. 54-61, text copy at
  https://pdfcoffee.com/alternators-and-starter-motors-2003pdf-5-pdf-free.html (full text of the
  extract; the figures' curves are not readable).
- Turner et al., *Ultra Boost for Economy*, SAE Int. J. Engines 7(1), 2014, friction section:
  https://eprints.whiterose.ac.uk/id/eprint/79226/1/Burluka%202014-01-1185.pdf (full text; no
  usable 5.0 V8 figure: the friction is a plot, warm only).
- `friction-sources.md`, `starter-sources.md`, `film-sources.md`, `cold-combustion-sources.md`
  (this folder) for S-DAR, S-MOR, S-AZZ, S-CHA14, the VW 1.3 L data and the Walther constants.
- `module-film-models.md` §6 and `exit-cold-stall.md` §4.4 on the held branch.
- Research notes: `research/05-hardware-io/a9l-tables-and-idle.md` §5-6 (A9L's idle air and
  desired speed), `engine-sim-a9l.md`:115 (Vpiptm), GUFB `ledger.toml` (MAF transfer 0x8DE2;
  the phase predicates).
- Forum (REPORTED only): stangnet threads on MAF voltage at idle (search summaries; "approximately
  .6 volt" at idle).

## Not read

- SAE 890725 (Willermet et al., Ford: valve-train friction, sliding and roller tappets):
  paywalled; abstract only.
- SAE 2003-01-0725 and D. Sandoval's MIT S.B. thesis (2002): DSpace answered HTTP 429 on every try.
- SAE J1253, SAE 2007-01-1967, the CRC L-495 cranking data and ASTM D5293: paywalled or not
  reachable.
- TRID record 147084, *Effect of engine oil viscosity on low-temperature cranking, starting, and
  fuel economy* (four- and eight-cylinder vehicles, −40 to −12 °C): the host refused the connection.
- The 1989-93 Mustang owner's guides (oil chart): not found online; the stangnet thread quoting it
  answered HTTP 403.
- Heywood, *Internal Combustion Engine Fundamentals*: no copy reachable.
- Any Ford 302 or GM small-block motored-friction measurement: none found.
