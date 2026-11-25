# Emissions-test data: speed traces, procedures, limits and in-service tests

The regulation data the emissions-test routines run on (plan: `emulator/docs/plans/emissions-cycles.md`).
Petrol light-duty vehicles; the United States (federal and California), the EU and UNECE (which the
UK applied for type approval), the UK MOT, and Australia. Every value is labelled FACT (the cited
source states it), INFERENCE (reasoned, with the reason) or UNKNOWN, and cites a source by URL.

Check everything with (python 3.11 or later, standard library only):

```
python3 -I emulator/definitions/cycles/check.py
```

It must end `failures 0; known differences 9`.

## Files

| File | What |
|---|---|
| `us_udds.csv` | EPA Urban Dynamometer Driving Schedule (LA-4), mph, t 0-1372 |
| `us_ftp75_drive.csv` | FTP-75 driving: UDDS 0-1369 then UDDS 0-505 (the 600 s soak is the procedure's, not rows) |
| `us_hwfet.csv` | Highway Fuel Economy Test, mph, 0-765 |
| `us_us06.csv`, `us_sc03.csv` | US06 and SC03 Supplemental FTP schedules, mph, 0-600 |
| `us_im240.csv` | IM240 inspection cycle, mph, 0-239 |
| `nedc_ece15.csv`, `nedc_eudc.csv`, `nedc_full.csv` | NEDC parts and the whole test from engine start (Euro 3 on), manual gearbox, km/h |
| `nedc_full_pre2000_40s.csv` | NEDC after the 40 s start-up idle (Euro 1, Euro 2): sampling from t = 40 |
| `nedc_*_auto.csv` | The automatic-gearbox form (straight-line accelerations) |
| `nedc_eudc_lowpower_epa.csv` | The 90 km/h EUDC for low-powered vehicles (EPA's rendition) |
| `wltc_class3b.csv`, `wltc_class3a.csv`, `wltc_class2.csv` | WLTC by class, km/h, 0-1800 |
| `standards.toml` | Type approval: `[sources]`, `[trace.*]` (each CSV's metadata, published figures, phases, how it is built), `[tolerance.*]`, `[gears.*]`, `[procedure.*]` (the test as run: soaks, starts, idles, drives, bags, weighting), `[limit.*]` (169 rows, three of them Euro 6 on the WLTC) and `[tier2_bin.*]` (24) |
| `inservice.toml` | In-service tests: `[test.*]` (steps and pass rules), `[tier.*]` (limits by date and class), `[flow.*]` (which test a vehicle gets), `[table.*]` (the CSVs below) |
| `mot_ford_limits.csv` | UK MOT vehicle-specific catalyst limits, the 204 Ford rows of the in-service booklet's Annex |
| `asm_hc_ppm.csv`, `asm_co_pct.csv`, `asm_no_ppm.csv` | EPA ASM5015/ASM2525 cutpoints by equivalent test weight |
| `ca_asm_vlt_ford_examples.csv` | California BAR row-specific ASM cutpoints for five Mustang model years |
| `check.py` | The checks below |

## Conventions

- **CSV.** `#` header lines (the trace's name, unit, sample count, source URL, any cross-check,
  every published figure with its source, notes, licence), then `time_s,speed_mph` or
  `time_s,speed_kmh`, then one row per second from t = 0. Units are as published: US cycles in mph,
  UN/EU cycles in km/h (1 mile = 1.609344 km).
- **TOML.** Written in the emulator's TOML subset (`emulator/src/toml.rs`), so the emulator can
  read it with its own parser: `[a.b]` tables, single-line inline tables, arrays (which may span
  lines), no arrays of tables, no bare dates (dates are strings `YYYY` or `YYYY-MM-DD`), no
  dotted keys. `check.py` lints for this; the emulator's own parse of every file is a Rust test
  that arrives with the first code that reads the folder (plan step E2a).
- **Labels and sources.** Each row has `label` and `src`; a value whose trust differs from its row's
  carries its own label (`date_label`, `class_label`, `durability_label`, or an inline table with
  `label` and `src`, such as a step's `hold`); `src` is one or more `[sources]` keys
  joined by `"; "`, and each source has a title and an https URL. `locator` (limits) gives the
  section or table. An absent pollutant key means no limit, never zero.
- **Clocks.** Phase and bag boundaries are on the trace's own clock. Soaks are engine-off time
  in a procedure's `legs`, never zero-speed rows.
- **Limits.** In the source's own unit (`units`): US g/mi, EU/UK/AU g/km, pre-Euro EU g/test, in
  service % vol CO, ppm HC (as hexane) and NO, IM240 g/mi. `limit_kind` `fleet_avg` is a fleet
  average, not a pass mark for one vehicle.

## What check.py checks

1. Both TOML files parse and keep to the subset.
2. Every row has a valid label and resolvable sources.
3. Every trace: header, column line, 1 Hz from 0, no negative speed, the data rows equal to the
   trace's `rows_sha256` (any edit fails until the hash is updated); duration, distance, average
   and top speed against each published figure (half a unit of the figure's last digit unless the
   source is exact).
4. Phases inside their trace; the WLTC Table A1/13 checksums per phase and in total; and the
   identities: FTP drive = UDDS 0-1369 + UDDS 0-505, NEDC = 4 x ECE-15 + EUDC (both forms),
   pre-2000 NEDC = 40 s idle + NEDC.
5. Every reference resolves (procedures, tolerances, gear rules, limits, tiers, flows, tables), and
   every CSV is named by a trace or a table.

## Known differences (9)

A figure marked `known` passes only while the file gives exactly the pinned value, so a changed
trace still fails.

| Trace | Published | File | Why |
|---|---|---|---|
| us_hwfet | about 10.2 mi, 48.6 mph average, 60.0 mph max (40 CFR 1066.801(c)(5)) | 10.2567 mi, 48.27 mph, 59.9 mph | The prose disagrees with its own Appendix I table; fueleconomy.gov's 10.3 mi, 48.3 mph and 60 mph agree with the table. The file equals EPA's hwycol.txt sample for sample |
| nedc_ece15 | 1,013 km | 1.0183 km | Table 1's operations integrate to 1.0183 km (hand-checked: 3,666 km s / 3,600); the published "theoretical distance" uses another convention. Not adjusted |
| nedc_ece15_auto | 1,013 km | 1.0057 km | 1,013 km is the manual-gearbox figure |
| nedc_full, nedc_full_pre2000_40s | 4,052 + 6,955 km | 11.0282 km | Four times the ECE-15 residual |
| nedc_eudc_lowpower_epa | 6,594 km, 59,3 km/h | 6.609 km, 59.48 km/h | The regulation's table is an image; EPA's rendition is used. Which is exact is UNKNOWN |

## Errata in the sources (corrected in the files)

- 40 CFR 86 Appendix I(a): the UDDS row printed as second 1318 belongs at 1218 (1218 is missing,
  1318 duplicated). The file equals EPA's uddscol.txt.
- 40 CFR 600 Appendix I: HWFET time cells printed 446, 6.36 and 6.39 are seconds 466, 636 and
  639; times are taken from table position. The file equals EPA's hwycol.txt.
- R83 Table 1: operation 3's printed duration (9 s) disagrees with its cumulative times (8 s);
  the cumulative column is used.

## Provenance

Retrieved 2026-11-25. The traces were parsed from the primary texts (eCFR tables, EUR-Lex R83 and
91/441/EEC operation tables, the UK-retained Regulation 2017/1151 Sub-Annex 1) and compared with
EPA's own .txt renditions and, for the WLTC, with UN R154 as published in ADR 111/00 (identical
sample for sample). The research notes are in `emulator/docs/plans/evidence/emissions/`.

Re-verified against the downloaded primary texts while writing this folder: the FTP timing (12-36 h
soak, hot start 10 minutes after the cold, the first 505 s; 86.135-12), the FTP bag weighting
(0.43/0.57; 86.144-94), the US speed tolerance (2.0 mi/hr within 1.0 s; 1066.425), the R83
tolerance (2 km/h), the WLTP tolerance (2.0 km/h within 1.0 s, at most 1 s per occasion, at most
ten per cycle; UK Sub-Annex 6 and R154 Annex B6), the EU WLTP dates (2017/1151 recital: new
types from 1 September 2017, new vehicles from 1 September 2018 for M1, M2 and N1 class I), the US06 bags (0-130 and 495-596 city, 130-495
highway), the SC03 soak, the HWFET 15 s idle, the WLTC class rule, the 83/351/EEC test (four cycles,
13 minutes, 40 s idle), the IM240 phase 2 (seconds 94-239) and shift schedule, and a sample of
limits per region (Tier 0 LDV 0.41/3.4 g/mi; CA Tier 1 0.25/3.4/0.4 with its footnote marker;
Euro 1 2.72/0.97 g/km; ADR 37/00 and 37/01; MOT Table 1 4.5 % / 1200 ppm and 3.5 %). Everything
else is carried over from the research as labelled there. The NEDC gear tables are the research's
transcription of R83 Tables 1 and 2 and were not re-read.

## Licences

US federal texts and EPA files: US government works (17 U.S.C. 105). EUR-Lex: reuse with
acknowledgement (Commission Decision 2011/833/EU); UNECE texts (c) United Nations.
legislation.gov.uk and GOV.UK: Open Government Licence v3.0. legislation.gov.au: CC BY 4.0.
California BAR and CARB: facts only. Each CSV keeps its own source and licence lines.

## Open (UNKNOWN)

- ADR 37/00 and 37/01 texts (not on the Federal Register of Legislation): any difference from the
  40 CFR 86 FTP (soak, weighting, tolerance).
- ADR 79/00 clause 5.3's excluded "Annex 4A" of R83/04; that ADR 79/00 used the 40 s idle form is
  INFERENCE.
- The low-power EUDC's exact 1 Hz shape (Table III.1.4 is an image).
- The 83/351/EEC speed tolerance; the Subpart C cold-CO procedure; the 1972 FTP.
- UN GTR 15 itself; which WLTP gear-shift text to follow (`[gears.wltp] text`); the IWR and RMSSE
  formulas (Sub-Annex 7 para 7, not read).
- IM240 distance from a primary source (EPA420-R-00-007 gives none; DieselNet's 1.96 mi is used).
- US federal limits for MY1985-1989 light trucks; ADR 36/00; Euro 7 N1 class II/III rows; CA LEV
  III/IV; whether the UK adopted Euro 7.
- California's default ASM tables (16 CCR Tables I and II, images) and BAR-97 timing; UK basic
  test hold times and the analysers' lambda equation; NSW and Queensland gas limits; whether any
  Australian state ran a periodic gas-analyser inspection.
