# EGR flow and feedback sensors (EXIT, BOA), and the BOB throttle, idle air and heated windscreen

**Date:** 2026-12-01. **Labels:** FACT / INFERENCE / UNKNOWN (AGENTS.md research rule).
**For:** research items R2 and R4 of the plan `emulator/docs/plans/bob-plant-models.md` (branch
`ledgers-complete`, commit 3defb2f9). Research only: no plant, engine file or test was changed.

**Cars.** The BOA module (strategies GTAS4 and 7af4e252, EEC-IV) was fitted to the 1991-94 Granada
Scorpio 24V (the Mk3 Granada). The BOB module (strategy ABAR0, catch code EXIT, EEC-V) was fitted
to the 1995-98 Scorpio 2.9 24V, a different car. A source about one car is cross-car evidence for
the other and is labelled INFERENCE where it is used that way.

**Unit symbols.** 1 inHg = 3386.389 Pa; 1 inH2O = 249.0889 Pa; 1 psi = 6894.76 Pa = 27.68 inH2O;
1 lb/min = 7.5599 g/s = 27.216 kg/h. A/D counts are 10-bit, 1023 counts for the 5.0 V reference
(INFERENCE; Ford's own table in source D1 lists 10 counts = 0.0489 V and 1015 counts = 4.96 V,
which is exactly that scale).

**Runs** (deterministic `eec-bench` scripts, kept beside their packages):
- `research/05-hardware-io/abar0-definition/trace/p06-probes/u1-air-rate.jsonl` (EXIT): warm start
  (20 °C ambient, coolant 88 °C), 40 s idle, then dyno holds of 15 s each at 2500 rpm 25 %,
  3500 rpm 45 %, 4500 rpm 70 % and 5500 rpm 100 % throttle; reads the RPM word 0x010C, the charge
  0x011E, the air charge rate 0x0102, the MAF word 0x114A, the back pressure 0x131E and 0x1322 /
  0x1323 at the end of each hold.
- `research/05-hardware-io/boa-definition/runs/egr-units/b1-am-unit.jsonl` (GTAS4, image 1GAA):
  the same conditions; reads AM 0x009E and the EGR words.

No run pokes the calibration or holds an input beyond the dyno's speed hold.

---

## 1. EXIT (ABAR0): the unit chain, closed

p06.md's blocker was that 0x1176 (feedback pressure) and 1:3D4C (flow against pressure) were fixed
only relative to A/D words and to the air charge rate 0x0102, whose own unit was untraced.

### 1.1 The air charge rate 0x0102 is 1/1024 lb/min (INFERENCE, strong)

- FACT (code 8:43AE-8:43C9): 0x0102 = (cylinders x 0x011E) >> 1 x RPM word >> 14, saturated at
  0xFFFF. The RPM word 0x010C is rpm x 4 (ledger `ram.rpmx4`, FACT). Run u1: the computed value
  equals the read value at every point (620, 7326, 11803, 17168, 20031).
- Arithmetic: with the charge at 2^-22 lb an intake (p05.md section 1, INFERENCE strong: 1:24BC =
  5541 counts is a 489 cm3 cylinder of air), the mass flow is cyl x charge x 2^-22 x rpm / 2 lb/min,
  and the code's value is cyl x charge x rpm / 8192 = that x 1024. So 0x0102 is exactly 1/1024
  lb/min (7.383 mg/s, 0.02658 kg/h) a count.
- Independent check inside the module (run u1): EXIT's MAF word 0x114A is in the J1979 unit (the
  module converts it to PID 10 as x 45360 / 11453, 0.14257 kg/h a count, ledger `ram.maf`). Read
  as 1/1024 lb/min, 0x0102 gives 194.7 / 313.7 / 456.3 / 532.4 kg/h against the MAF word's
  191.0 / 310.2 / 452.7 / 528.8 kg/h at the four holds: 0.7-1.9 % apart. At warm idle it is 16.5
  against 12.7 kg/h, the factor 1.3 that p05.md section 1 and plan item R1 leave open (the charge
  0x0120, not this conversion).

### 1.2 The feedback pressure 0x1176 is 1/1744 inHg (INFERENCE, strong)

- FACT (code 8:6106-8:612E): back pressure 0x131E = 1:3D24(0x0102) x 239 / 1:3D1A(barometric byte).
- FACT (code 8:67EF-8:6801): `divb R3c,0xDA`: 0x131E / 218 is added to the manifold vacuum 0x1322,
  whose unit is 1/8 inHg (ledger `ram.r_1322`), into 0x1323. A sum of pressures has one unit, so
  0x131E is 1/(8 x 218) = 1/1744 inHg = 1.9417 Pa. 1744 counts an inHg is 128.3 an inH2O: the
  BOA's and A9L's back-pressure unit, 1/128 inH2O, within 0.2 % (Ford coded 13.6 x 128 / 8 = 217.6
  as 218).
- FACT (code 8:6145-8:617E): 0x1176 = 0x131E - (sensor term) / 2, or 0 - term / 2 while R62 bit 6 is
  set (the delta-pressure form, set here). The sensor term is subtracted from 0x131E, so it is the
  same quantity: 0x1176 is 1/1744 inHg, and 1:3D4C's input X = 2 x 0x1176 is 1/3488 inHg
  (0.9709 Pa; 1/256 inH2O within 0.2 %, the BOA's DELPR unit).
- Sensor slope (FACT arithmetic, run w1-egr 7360 = 0.286 x (32768 - 7040)): 0x1176 = 0.286 x
  (reading - zero) in A/D words (64 a count), so 18.30 counts of 1/1744 inHg an A/D count:
  **35.5 Pa (0.143 inH2O) a count, 7.27 kPa (29.2 inH2O) a volt.**
- Confirmation from a Ford document (D1, FACT of the document): Ford's DPFE transfer is
  V = Vref x (0.683 x dP[inH2O] + 20) / 100, or + 10 for the 0.5 V-offset aluminium housing:
  0.03415 V an inH2O at 5 V, so 29.28 inH2O (7.29 kPa) a volt. EXIT's slope is 0.3 % from it.
  Ford's circuit limits in D1 are below 10 counts (0.0489 V) and above 1015 counts (4.96 V): EXIT's
  1:55EC = 10 and 1:55EA = 1015 (P1400 / P1401, p06.md section 1) are those exact figures. This
  settles A/D 12 as a Ford DPFE (INFERENCE, strong) and the unit chain above.

### 1.3 EXIT's EGR calibration in SI

| Item | Address | X | Y | SI | Label |
|---|---|---|---|---|---|
| Back pressure vs air | 1:3D24 | 0x0102, 1/1024 lb/min | 1/1744 inHg (x 239 / 1:3D1A) | 0 kPa up to 7.56 g/s; 1.34 kPa at 15.1 g/s; 3.06 at 30.2; 4.28 at 45.4; 6.56 at 60.5; 13.17 at 90.7; 19.71 at 121.0; 30.72 kPa at 151.2 g/s and above | INFERENCE (units of 1.1, 1.2). Y is 0x131E at the barometric pressure where 1:3D1A gives 239 (29.06 inHg); at 29.875 inHg 0x131E is Y x 0.981 |
| Run u1 (module's own back pressure) | 0x131E | | | 5.50 kPa at 54.1 g/s (2500 rpm 25 %); 12.18 at 87.1 (3500, 45 %); 21.46 at 126.8 (4500, 70 %); 29.03 kPa at 147.9 g/s (5500, 100 %) | FACT run, units INFERENCE |
| Flow vs drop | 1:3D4C | 2 x 0x1176, 1/3488 inHg | 1/32768 lb/min at 29.875 inHg | 0.945 g/s at 0.124 kPa; 1.59 at 1.24; 2.27 at 1.99; 2.65 at 3.23; 5.67 at 14.66; 6.43 at 19.88; 6.80 g/s at 26.1 kPa and above | INFERENCE. Ford's name FN219 (D2) |
| Its inverse | 1:3D7C | desired EGR mass 0x1164, 1/32768 lb/min | 1/3488 inHg | 1:3D4C's pairs swapped (FACT) | INFERENCE. FN221 (D2) |
| Density term | 1:57E2 | BP word x 256 / 956: 16384 = 29.875 inHg (6.175 Pa a count, absolute) | 1/32768 | Y = sqrt(BP / 101.17 kPa) at every pair (FACT arithmetic): 0.894 at 80.9 kPa, 1.000 at 101.2, 1.265 at 161.9 kPa | FACT (code 8:6197-8:61A1; BP word 1/2048 inHg) |
| Sensor slope | 1:3B8C | | | 35.5 Pa a count, 7.27 kPa a volt (29.2 inH2O/V) | INFERENCE strong; Ford D1 29.28 inH2O/V |
| Sensor zero default | 1:3B6A | | | 110 counts = 0.538 V = 0 Pa (written when KAM is lost or the circuit fails) | FACT value; Ford's aluminium DPFE rest is 0.5 V (D1), 0.45 V (D3, D4) |
| Circuit limits | 1:55EC, 1:55EA | | | below 10 counts (0.049 V) P1400; above 1015 counts (4.96 V) P1401: -3.55 kPa and +32.2 kPa about the 110-count zero | FACT; identical to Ford's D1 limits |
| Excess flow at idle | 1:2534 | | | reading above crank zero + 120 counts (+4.26 kPa) fails P0402 | FACT value, SI INFERENCE |
| Hose test limits | 1:55E4, 1:55E6 | | | +/-512 counts of 0x1176 = 0.99 kPa (4.0 inH2O) | INFERENCE |
| KOER step least pressure | 1:55E2 | | | 576 = 1.12 kPa (4.5 inH2O) | INFERENCE |
| Hose test air limit | 1:3B92 | | | 6144 = 6 lb/min (45.4 g/s) | INFERENCE |
| Flow measurement on / off | 1:3B7E / 1:3B7C | | | desired EGR 0.45 / 0.38 g/s (61 / 51 air-rate counts) | INFERENCE |
| Duty feed-forward vs valve drop | 1:2E4F | 0x1323 (back pressure + manifold vacuum), 1/8 inHg = 423.3 Pa | byte x 256 into the duty word, 0.78125 % | 52.3 % at 0 kPa; 35.2 % at 40.6 kPa; 29.7 % at 61.0 kPa and above | FACT code (8:62DF-8:63F2), duty scale INFERENCE (0x8000 = 100 %, the self-test's outputs-on value) |

Orifice law of 1:3D4C: flow / sqrt(drop) is 4.5-4.7e-5 kg/s per Pa^0.5 from 1.2 to 20 kPa
(4.2e-5 at 0.12 kPa, 5.1e-5 at 14.7 kPa): a square-root orifice above about 1 kPa with a floor
below it (INFERENCE from the pairs). The ledger's `src` texts now carry these units.

## 2. BOA (GTAS4 1GAA, and 7af4e252 BABY: the same pairs and values) in SI

The BOA's EGR code is Ford's EEC-IV PFE design. The DAC course text (D2) names its functions:
FN074 "upstream pressure as a function of (AM * KAMREF)", FN219 "EGR mass flow as a function of
DELPR", FN221 "desired pressure drop as a function of desired EM"; DELPR "pressure drop across the
control orifice"; EM "EGR mass indicted, lb/min"; XFREPT "transfer function of EPT sensor"; PFEHP 1
= PFE. The ledgers' entries map to them by role (INFERENCE; the BOA ledgers already carried A9L's
alignment).

AM's unit, 1/1024 lb/min (INFERENCE, ledger `ram.am`): run b1 reads AM as 195.3 / 301.8 / 398.7 /
488.3 kg/h against the plant's metered 193.9 / 300.9 / 397.2 / 487.0 kg/h at the four holds
(0.3-0.7 %). This checks AM against the ledger's MAF curve unit (itself INFERENCE), so it is a
consistency check, weaker than EXIT's in-module J1979 tie.

| Item | Address (GTAS4) | X | Y | SI | Label |
|---|---|---|---|---|---|
| Upstream (exhaust) pressure vs air | fn 0xD5AE (FN074) | AM, 1/1024 lb/min | 1/128 inH2O (R40 = 2Y at standard BP, in DELPR's 1/256) | 0 kPa up to 6.81 g/s; 1.94 kPa at 17.4 g/s; 4.11 at 26.5; 12.21 at 52.9; 13.33 kPa at 58.2 g/s and above | INFERENCE (units) |
| Flow vs drop | fn 0xD5D6 (FN219) | DELPR, 1/256 inH2O (0.9730 Pa) | 1/32768 lb/min (0.2307 mg/s) | 0.151 g/s at 0.025 kPa; 0.408 at 0.249; 0.696 at 0.747; 1.391 at 2.99; 1.776 at 4.98; 3.084 at 14.95; 4.339 at 29.9; 6.411 g/s at 63.5 kPa and above | INFERENCE (units). Flow / sqrt(drop) = 2.51-2.59e-5 kg/s per Pa^0.5 from 0.25 to 30 kPa: a clean orifice |
| Inverse | fn 0xD606 (FN221) | desired flow, 1/32768 lb/min | 1/256 inH2O | 0xD5D6's pairs swapped (FACT) | INFERENCE |
| Density term | fn 0xD96E | Bp x 65536 / 956 (16384 = 29.875 inHg) | 1/32768 | sqrt(BP / 101.17 kPa), as EXIT's 1:57E2 (same pairs) | FACT |
| Sensor slope | XFREPT 0xD492 = 21889 | | | 0.1670 inH2O = 41.6 Pa a count; 34.2 inH2O = 8.51 kPa a volt | INFERENCE strong: published PFE charts give 33.6 (D5) and 33.2 (D3) inH2O a volt, within 3 % |
| KOEO zero window | 0xD876 / 0xD878 | | | 590-720 counts = 2.88-3.52 V; start value 0xD468 650 counts = 3.18 V | FACT values; the published PFE rest is 3.25 +/- 0.25 V (D5), 3.25 V (D3, D4): 665 counts, inside the window |
| Sensor range at the 650 zero | | | | 0 V = -27.0 kPa (-108.6 inH2O); 5 V = +15.5 kPa (+62 inH2O) | arithmetic |
| Downstream target clamps | 0xD474 / 0xD472 | | | -100 / +50 inH2O = -24.9 / +12.5 kPa | INFERENCE |
| Loop on / off | 0xD480 / 0xD470 | | | desired flow 0.384 / 0.192 g/s (52 / 26 AM counts) | INFERENCE |
| EVR drive period | 0xD46A | | | 5.0 ms, 200 Hz | FACT (GTAS4.md section 5) |

The BOA's orifice passes about 0.55 times EXIT's flow at the same drop (2.5e-5 against 4.6e-5 kg/s
per Pa^0.5): either a smaller orifice on the 1991-94 Granada Scorpio or a different density basis
(INFERENCE; no hardware size is published for either).

## 3. Ford's published transfer functions (fetched)

| Quantity | Figure | Source | Label |
|---|---|---|---|
| DPFE, 1.0 V offset (plastic, and some aluminium) | V = Vref x (0.683 dP + 20) / 100, dP in inH2O: 0.0489 V at -27.9; 1.0 V at 0; 2.02 V at 30; 3.05 at 60; 4.07 at 90; 4.96 V at 116 inH2O | D1 p. 38 (Ford, 2004 MY OBD System Operation Summary) | DOCUMENT |
| DPFE, 0.5 V offset (aluminium, "ESM") | V = Vref x (0.683 dP + 10) / 100: 0.5 V at 0; 2.55 at 60; 3.57 at 90; 4.96 V at 130.7 inH2O. "The slopes for either offset are identical" | D1 p. 43 | DOCUMENT |
| DPFE circuit limits | "> 4.96 volts, < 0.0489 volts" (P1401 / P1400) | D1 | DOCUMENT |
| DPFE KOEO | 0.45 V; chart 0.45 V at 0 psi, 1.40 at 1.0, 2.40 at 2.0, 3.30 at 3.0, 4.25 at 4.0, 4.60 V at 4.5 psi | D3 (SMP, 1998); D4 | DOCUMENT |
| PFE (EEC-IV, gauge) | 3.25 V at 0; 3.63 V at 0.46 psi; 4.0 at 0.91; 4.38 at 1.36; 4.75 V at 1.82 psi; 1.22 V at -2.47 psi; 0.25 V at -3.63 psi; KOEO "3.25 +/- 0.25 volts" | D5 Fig. 6 (Tomco Tech Tips 34, 1997) | DOCUMENT |
| PFE | 3.25 V at 0; 3.66 at 0.50 psi; 4.08 at 1.00; 4.50 at 1.50; 4.75 V at 1.80 psi | D3 | DOCUMENT |
| EVR duty vs output vacuum (min / nominal / max) | 0 %: 0 / 0.38 / 0.75 inHg; 33 %: 0.55 / 1.3 / 2.05 inHg; 90 %: 5.69 / 6.32 / 6.95 inHg (19.2 / 21.3 / 23.5 kPa). No source vacuum is stated | D6 (Ford 1999 PCED OBD II, EGR systems) | DOCUMENT |
| EVR resistance | 26-40 ohm | D6 | DOCUMENT |
| EVR frequency | a scope trace of a 1991 Ranger: one cycle 6 ms (167 Hz). The BOA's own period is 5.0 ms (200 Hz, ROM FACT) | D5 | DOCUMENT (one vehicle) |
| EGR valve | closes "at 5.4 kPa (1.6 in-Hg) or less"; "fully open at about 15 kPa (4.5 in-Hg)" | D6 | DOCUMENT |
| EGR valve | "about 1.6 inches of vacuum to overcome the spring"; "approximately 5 inches of vacuum to completely open" | D5 | DOCUMENT |

**The plan's recalled figure** ("about 0.139 inH2O a count, 0.45 V rest to 4.6 V at 120 inH2O") is
now sourced: D1's 0.5 V-offset law gives 4.60 V at 120 inH2O, and its slope is 0.1432 inH2O a
count (35.7 Pa), not 0.139. D3's chart (0.45 V to 4.60 V over 4.5 psi = 124.6 inH2O) gives 0.1467.

**Consequences for the plant (INFERENCE, for the builder; nothing here is plant truth yet):**
- `[egr.sensor]` for a DPFE: rest 0.50 V (D1; EXIT's own default 0.538 V), 0.03415 V a inH2O
  (137.1 mV a kPa), clipped 0.0489-4.96 V. For a PFE: rest 3.25 V, 0.0298 V a inH2O (D5's linear
  fit, 119.6 mV a kPa), over -3.63 to +1.82 psi.
- Valve: with D6's nominal EVR line (0.38 inHg at 0 %, 1.3 at 33 %, 6.32 at 90 %), the valve's
  1.6 inHg crack point is at about 36 % duty and the 4.5 inHg full lift at about 69 %. EXIT's
  feed-forward 1:2E4F (30-52 %) brackets the crack point. The EVR output also depends on the
  manifold vacuum it draws from, which D6 does not state.
- Orifice: use the module's own law, flow = K x sqrt(drop) x sqrt(BP / 101.17 kPa), K = 4.6e-5
  (EXIT) or 2.53e-5 (BOA) kg/s per Pa^0.5. As an area, K = Cd A sqrt(2 rho): at an assumed
  exhaust density of 0.45 kg/m3 (about 500 °C at 1 bar; an assumption, not sourced) Cd A is
  4.8e-5 m2 (EXIT) and 2.7e-5 m2 (BOA).
- Back pressure: the module's curves above (gauge, upstream of the orifice).
- The valve's flow area against lift has no source (UNKNOWN); the plan's bound stands: the
  module's largest desired flow must be reachable under its duty cap.

## 4. BOB throttle position sensor (R4, item 4)

- FACT (ROM, plan section 1d): EXIT's limits put the wide-open reading in 938-980 counts
  (4.58-4.79 V) and the closed reading in 110-265 counts (0.54-1.30 V).
- DOCUMENT (S-FS-IDLE, S-FS-FAULT; fordscorpio.co.uk, an owners' site, 1995-98 Scorpio, read on an
  OBD reader): "Static the TPS should show 16% approx", and "Should be 16% - if lower then this may
  set the DTC P0122".
- FACT (abar0 r-transmission.md section 8, run t9-tp): EXIT's J1979 throttle byte 0x043C is the
  A/D 7 reading / 4 (44 at 176 counts, 0x80 at 512). So 16 % (byte 40.8) is about 163 counts,
  0.80 V (INFERENCE; the reader rounds, so 158-168 counts). It lies inside EXIT's closed window.
- Wide-open volts: **not found**. Generic Ford forum figures (about 4.5 V wide open; 0.6-1.0 V
  closed) are not about this car or sensor and are not used.
- Part numbers seen only in search snippets, not read: 1669755 / V93H-F9B989-BA ("2.9 i 24V
  1991-1998"), 86TF9B989AB (Granada 2.9 24V). Unconfirmed.
- **UNKNOWN:** the wide-open voltage. What would settle it: Ford's 1995 workshop manual section
  303-14 or the PCED for the 1995-98 Scorpio (TP pinpoint test), the sensor's own data sheet for
  the part above, or an OBD log of PID 11 at full throttle on the car. Until then `tp_wot` stays
  inside the ROM's 938-980 (plan Decision 4); `tp_closed` about 163 counts has a source of the
  kind above (INFERENCE).

## 5. BOB throttle body and idle air (R4, item 5)

- DOCUMENT (S-FS24V, already in the engine file): the 1995 BOB carried over "only the throttle body
  from the previous design", so the BOB and BOA bores are the same (INFERENCE).
- The bore in mm: **not found** in any source read (the 1995 workshop manual's 24V specification
  and TPS PDFs on fordscorpio.co.uk give none). UNKNOWN; a measured body or a parts catalogue
  drawing would settle it.
- DOCUMENT (S-FS-MAF; fordscorpio.co.uk "cleanmaf", an owner's OBD graph; vehicle field "All except
  12V", no model year or engine stated; OBD implies the 1995-98 Scorpio; INFERENCE that it is a
  24V, since the page's removal steps are for the 24V): warm idle 0.413 lb/min at 872 rpm,
  0.407 at 857 rpm (before cleaning the meter), 0.418 at 860 and 0.377 lb/min at 867-868 rpm
  (after); A/C on 0.575 at 850 and 0.554 at 861 rpm; cold 0.524 lb/min at 850 rpm; 1.858 lb/min
  at a steady 3000 rpm with no load.
- In SI: warm idle 2.85-3.16 g/s (10.3-11.4 kg/h) at 857-872 rpm; A/C on 4.19-4.35 g/s. For
  comparison: the plant idles EXIT at 836 rpm on 12.8 kg/h (meter), and EXIT's base idle demand
  is 17.4 kg/h at 736 rpm (plan 1c). The owner's log is the meter's reading (PID 10), so it bears
  on plan item R1 (EXIT's charge 0x0120 runs 1.3 times its meter at idle) and on plan Decision 2:
  a real BOB idling near 860 rpm metered about 11 kg/h (INFERENCE, one car, one log).
- BOB idle speed: 730 rpm in N, 650 in D (S-WSM-BOB, already in the engine file; the owner's 860 rpm
  is with whatever load his car had).

## 6. BOA heated windscreen and the A/C request line (R4, item 6)

- FACT (p2-inputs.notes.md, p5a-idle.notes.md): the BOA code counts changes of the A/C request line
  (hsi:4) inside [0xC006]; past [0xC008] it sets Re6.1 / Re6.0 (idle air and a 1400 rpm neutral
  target); the role "heated windscreen" is by alignment with A9L's Hwflag (INFERENCE).
- Searched: Ford EVTM and Haynes wiring for the 1991-94 Granada Scorpio, fordscorpio.co.uk,
  granada-and-scorpio.com (did not load), PassionFord (Sierra Cosworth threads), the Haynes Sierra
  manual, Wikipedia "Quickclear".
- Found nothing that links the Quickclear switch, relay or timer to the EEC-IV A/C request input.
  The Quickclear works only with the engine running and switches off after about 10 minutes
  (Wikipedia, DOCUMENT); the Haynes Sierra manual says only that a sensor registers the compressor
  clutch (DOCUMENT, Sierra, not the Granada). INFERENCE, about the 1995-98 Scorpio, not the
  Granada: its loom page lists the A/C pressure switch to PCM pin 41 and power steering to pin 31,
  and the 1995 relay list has the heated windscreen on R18 with nothing to the PCM.
- **UNKNOWN**, blocker unchanged (plan Decision 6). What would settle it: the 1991-94 Granada
  Scorpio wiring diagram (Ford EVTM, or Haynes 1245) for the heated windscreen relay and the
  EEC-IV pin 10 (ACC) circuit; or a scope on the ACC pin of a 1991-94 Granada Scorpio 24V with
  the screen switched on.

## 7. What stays open

- EXIT idle: the 1.3 factor between 0x0120 and the MAF word (plan R1); 0x0102's unit holds at load
  regardless.
- The BOA's EGR units rest on the PFE sensor match (3 %) and Ford's naming; the AM unit is checked
  only against the ledger's own MAF curve unit.
- EGR valve flow area against lift; the EVR's dependence on source vacuum; the exhaust density
  behind the modules' orifice curves.
- BOB TP wide-open volts and the TP part; the throttle bore; the heated-windscreen circuit (above).

## 8. Plant build B2 (2026-12-01): the EGR valve's full-open area, and the loops on the plant

What the plant's EGR model (`emulator/src/induction.rs` `EgrPath`, the engine files' `[egr]`) was
given, and how the one value with no hardware source was bounded. Runs are deterministic
`eec-bench` scripts on the engine plant, warm (20 degC ambient, coolant 88 degC), dyno holds of 10 s
each; they are experiments on the plant (they read RAM, write nothing), and their results are
INFERENCE about the hardware.

- **Method (the plan's bound).** With a valve larger than needed (70 mm2 on the BOB, 50 mm2 on
  the BOA) the module's loop closes at every hold of its EGR region (its measured share within a
  count of its desired one, the regulator under its cap), and the valve's area at that duty is what
  the hold needs: it does not depend on the oversized valve. The full-open area is the largest of
  those, so the module's largest desired flow is reached at full lift, under its cap (INFERENCE: a
  valve sized to the calibration's largest demand; no source excludes a larger one).
- **EXIT (ABAR0)**, on the BOB file's throttle-area curve (build B3a, merged before this bound):
  the sweep holds of `abar0-definition/trace/p06-probes/b2-response/` (2000-4000 rpm at 16-50 %
  throttle, then 3000-3500 rpm at 40-50 %, the valve oversized at 90 mm2): the largest area is
  **61.9 mm2 at 3250 rpm, 45 % throttle**; every other hold settles below it. On the plant's earlier
  throttle^1.5 opening law, which passed about three times the air at part throttle, the same method
  gave 69.2 mm2 at 3150 rpm and 22 % (runs `b2-valve-grid.jsonl`, `b2-valve-grid-fine.jsonl`, kept
  as the record). DCO1's duty as the plant reads it equals the duty word 0x0164 / 0x8000 at every
  closed hold (FACT of the runs).
- **GTAS4 (1GAA)**, runs `boa-definition/runs/egr-units/b2-valve-grid.jsonl` (1500-4000 rpm, 10-35 %)
  and `b2-valve-grid-fine.jsonl` (2250-4250 rpm, 15-20 %): **36.7 mm2 at 3500 rpm, 18 %**, where
  GTAS4 asks for 3.95 g/s (the largest in these runs is 4.0 g/s, 3000-4000 rpm); 54 of 54 fine
  holds closed. The plant then passes about 6 % more than GTAS4 measures: the PFE chart's slope
  (D5 Fig. 6, 8.36 kPa a volt) is 1.8 % under GTAS4's XFREPT (8.51 kPa a volt), and its rest
  3.25 V (665 counts) is above GTAS4's start zero of 650 counts (INFERENCE from the runs).
- **Valve lift against duty** (both): the EVR's nominal line of section 3 (D6) with the valve
  cracking at 1.6 inHg and fully open at 4.5 inHg gives the crack at 36.4 % duty and full lift from
  69.3 %, the area linear in the vacuum between (INFERENCE: a linear spring and a poppet area
  following its lift; the area against lift is UNKNOWN).
- **Orifices:** least-squares K over the module's pairs (section 1.3 from 1.24 to 19.9 kPa; section
  2 from 0.25 to 30 kPa): 4.64e-5 (EXIT) and 2.516e-5 (BOA) kg/s per Pa^0.5, as C_d A at 500 degC
  and 101.17 kPa: 4.876e-5 and 2.644e-5 m2. The plant's flow is then the module's K at the
  exhaust's pressure whatever gas temperature is assumed.
- **Back-pressure:** each module's own curve (sections 1.3 and 2) is the exhaust's pressure ahead
  of the orifice, on the cylinders' fresh air; EXIT's times 0.981 (its value at 29.875 inHg). The
  engine's pumping still takes `[induction] exhaust_backpressure` (10 kPa at the peak-power air,
  unsourced), which the BOB curve puts at about 30 kPa: open item for the breathing builds.
- **The valve's lag, `[egr] response`: 0.20 s, closed in section 9.6 under the owner's criterion
  (it was a blocker here, 0.14 s kept as a PLACEHOLDER).** No source gives it (section 7). Method, as the area's: the fastest response at
  which both modules' own EGR loops settle at their calibrated points. Labelled experiments, the
  engine files' `response` alone changed per run (variant files written and removed by
  `abar0-definition/trace/p06-probes/b2-response/sweep.py`, scored by `settle.py`); a hold settles
  when the regulator's duty stays off its cap and within 3 % of its mean over 5 s of reads every
  0.5 s, the loop on at every read. Points: EXIT's warm dyno holds (2000-4500 rpm, 16-60 %
  throttle) and run d2-egr-drive's 15 % and 12 % cruises; GTAS4's and BABY's (1500-4000 rpm,
  10-30 %).
  - On the plant before the unmetered-air breathing (B3b): EXIT unsettled at 46, 24, 16, 13 and 6
    holds at 0.05, 0.10, 0.11, 0.12 and 0.13 s, none from 0.14 to 0.30 s; the bound was 0.14 s.
  - On the current plant (B3b's unmetered air, the valve at 61.0 mm2): GTAS4, BABY and EXIT's
    cruises settle from 0.10 s; EXIT has 18, 13 and 6 holds unsettled at 0.10, 0.12 and 0.13 s and
    then always one: 3250 rpm 32 % at 0.14 s (duty 15575-20692), 3250 rpm 50 % at 0.15, 0.20 and
    0.30 s (up to 19321-23501), 2000 rpm 22 % at 0.50 s (15033-16750). 3250 rpm 48-50 % wanders at
    every response from 0.10 to 1.2 s and with the valve oversized at 90 mm2, so it is not the
    area. No single response settles every hold: open until that hold is traced. **Traced in
    section 9:** the holds unsettled from 0.14 s up are EXIT's own regulator answering its desired
    rate dithering by a count, and the loop's first engagement inside the scored window; below
    0.14 s the loop's two-pass mode is unstable. A criterion change is proposed to the owner there.
- **EXIT's valve area on the current plant:** the same method with the valve at 90 mm2 and
  responses of 0.2, 0.3 and 0.5 s gives 61.0 mm2 at 3250 rpm and 45 % (61.9 before B3b).
- **Still open:** the EVR's dependence on the manifold vacuum it draws from; the charge heated by
  the recirculated gas and the exhaust flow it takes from the pipe (not modelled).
- **Not exercised: the BOA's KOER EGR step.** In the built-in KOER the BOA never drives its EVR
  (duty 0x00D2 and LSO 2 off throughout, before and after this build), so the step at 0x3F63-0x3F70
  is not reached; its duty is untraced (GTAS4.md section 15). On a dyno hold the module's own drop
  0x0224 rises past the step's 100 PFE counts as its valve opens (tests/boa_egr.rs).
- **Naming conflict found (not changed here):** the ABAR0 ledger names 0x1167 "Canister purge
  request" and table 1:3C62 "Canister purge flow share" (from p05.md section 7), while p06.md section
  2 reads 0x1167 as the desired EGR rate the EGR regulator, its monitor and the spark tables use, and
  0x1164 (its mass) as the input of the inverse orifice curve 1:3D7C. The runs above show 0x1167
  is the share EXIT's EGR loop meets. A trace should settle the ledger's names.

## 9. Why EXIT's regulator wanders at the high-flow holds (2026-12-01)

The blocker of section 8: from 0.14 s up one EXIT hold stays unsettled at every response, a
different one at different lags. Traced with runs in
`research/05-hardware-io/abar0-definition/trace/p06-probes/b2-wander/` (scripts `gen.py`, `flips.py`,
`loop.py`; their `out/` is not kept). Every run reads RAM and the plant; nothing is written to the
module. Each response change is a labelled experiment (variant engine files with `[egr] response`
alone changed, written and removed by `flips.py`, as section 8's `sweep.py`).

**Runs.**
- **g3250-48:** settle.py's grid (rpm 2000, 2500, 3000, 3250, 3500, 4000, 4500 by throttle 16, 22, 28, 32, 36, 40, 45, 48, 50, 55, 60 %, 15 s a hold; `gen.py ... 3250 48 0 30 <out> <vehicle> grid:<rpms>:<throttles>:40`) up to 3250 rpm 45 %, then
  3250 rpm 48 % for 30 s at the file's 0.14 s. It is section 8's failing hold, reached the way the
  sweep reaches it. Logged: the plant every 10 ms (duty word 0x0164, A/D 12 word 0x01BE, the `egr`
  block, MAP, MAF); every regulator pass by a log point at 8:63D5 (new output u in R34, Y in R3c,
  0x1168/0x116A, errors 0x116C-0x1170, reading 0x117A, wanted 0x1174, 0x1176, 0x1172, 0x1167,
  0x1166, 0x1164, 0x0102, 0x1322/0x1323, 0x131E, zero 0x083E, loop time 0x025C); every pass of
  the desired-rate task by a log point at 8:5FD6 (the byte in R36, load 0x01A4, row 0x0168, charge
  0x0120, RPM word 0x010C, MAF word 0x114A).
- **w3250-50:** 3250 rpm 50 % straight from warm idle, the same logs.
- **flips-τ:** the same grid at responses of 0.10, 0.11, 0.12, 0.13, 0.14, 0.15, 0.20, 0.30, 0.50 and
  1.2 s. It is scored by settle.py's unchanged criterion, and adds per hold the changes of 0x1167
  in the scored 5 s, the wanted reading's step for one count of it, and the spread of the duty's
  two-pass mean.

### 9.1 The regulator (FACT, code 8:62DF-8:63F2; calibration 1:3B60-1:3B6C)

- u(k) = a·u(k-1) + (1-a)·u(k-2) + K·(e(k) − c·e(k-1) + b·e(k-2)), with a = 1:3B60 / 1024 = 190 / 1024,
  c = 1:3B62 / 1024 = 1485 / 1024, b = 1:3B64 / 1024 = 540 / 1024 and K = 1:3B68 / 128 = −1049 / 128 = −8.20 duty
  counts per error count. The output is clamped to [−Y·256, 1:3B66 − Y·256], with 1:3B66 = 29491
  (90 %). Y is the feed-forward 1:2E4F(0x1323), and the duty is u + Y·256. The error is
  e = (reading 0x117A − wanted 0x1174) / 8 (8:622C-8:623E). The reading's filter is 1:3B84 = 11
  (1/1024 s) and the wanted value's is 1:3B82 = 11, against a pass of 0x025C = 54-61 (about 56 ms,
  FACT run). There is no deadband, no gain schedule and no adaptive term. The only operating-point
  term is Y, an open-loop offset against the valve's drop 0x1323; it is not a gain.
- Arithmetic: the output recursion has poles at z = 1 (the integrator) and **z = −(1 − a) = −0.8145**,
  a mode that alternates sign every pass. The error polynomial's zeros are 0.725 ± 0.04j. At z = −1
  the regulator's gain is K·(1 + c + b)/(2·a) = 8.0·|K| = 66 duty counts per error count. A step in
  the error alone (no plant) gives u = +1229, −1555, +1361, −1014, +920 … for e = −150 (`loop.py`):
  an alternation of about ±4 % duty that decays by 0.81 a pass (time constant 0.27 s). **FACT
  (arithmetic on ROM values): any step in the error rings the duty at the 2-pass period, about
  9 Hz, whatever the plant.**

### 9.2 What the failing hold does (FACT, run g3250-48)

- **The desired rate dithers.** 0x1167 steps from 34 to 35 for one pass and back about every 0.4 s
  (124 changes in 30 s). At each step the load 0x01A4 dips from 20100 to 20077-20088, crossing the
  row position 0x0168 from 1553 to 1552 (1/256 of a row of 1:3C62). The dip comes with the
  charge 0x0120 moving 3399 → 3395 and the RPM word reading 13009 in place of 12998: the module's
  own speed measurement at 3250 rpm, 0.085 %. The MAF word 0x114A stays at 1482 and the air rate
  0x0102 at 8089 ± 10 throughout. So the dither is the module's own speed and charge quantisation
  at a rounding boundary of the table's interpolated output. The recirculated gas does not feed it:
  the burned-gas share's path to the load (share → MAP → throttle air → MAF) does not move the MAF
  word.
- **Each count is a large step at this hold.** The desired mass 0x1164 = air × D / (400 − D) moves
  24045 → 24821 (+3.2 %). The wanted reading, the inverse orifice curve's drop, moves about twice
  that: 0x1174 32600 → 33900, about 20 A/D counts (0.7 kPa), so e moves about −150 to −205 for one
  pass. The kick is in proportion to the wanted drop, so it is largest at the largest EGR flow of
  the grid: 3250 rpm at 40-50 % (about 190-220 error counts a count of D, against 6 at 4000 rpm 32 %
  and 35 at 2000 rpm 22 %; `flips.py`).
- **The duty rings.** After each step u alternates (9509, 5877, 9964, 6437, 9431, 6777, 9134 …).
  The alternation's amplitude falls by a median 0.888 a pass (260 passes), against the regulator's
  own 0.8145. It is re-excited before it dies, so the duty word runs 58-76 % while its two-pass mean
  runs 64-73 %. Between steps it settles: at 642.9-643.5 s, with no step for 1.2 s, u is
  7748-8319.
- **The plant follows smoothly.** The valve's lagged duty runs 66.7-68.5 % (the 9 Hz command is
  cut to about 1/7 by the 0.14 s lag), its area 56-59 mm2 and the DPFE drop 14.2-15.0 kPa. The A/D
  word follows the sensor law to the count. The module converts A/D 12 about 0.6 of a pass after
  writing the duty (A/D word updates at 643.550, 643.600, 643.660 … against passes at 643.567,
  643.622 …), so it sees part of each half-swing.
- **Shape:** a decaying limit-cycle-like ring at the 2-pass period, about 0.11 s, kicked by
  one-pass steps of the setpoint every 0.4-0.8 s. It is not a drift and not plant noise.
- In run w3250-50, reached from warm idle, 3250 rpm 50 % settles to u = 7250-7720 (±0.7 %). Its
  desired rate holds at 32 because its load is not at a rounding boundary.

### 9.3 Across the grid and the responses (FACT, runs flips-τ)

| response, s | holds in loop | unsettled | of them with 0x1167 steady in the window | what those are |
|---|---|---|---|---|
| 0.10 | 48 | 21 | 13 | duty spread over 100 % (from clamp to clamp), two-pass mean within 2-4 %: the two-pass mode unstable |
| 0.11 | 53 | 14 | 14 | the same, 2500-3500 rpm at 28-50 % |
| 0.12 | 53 | 11 | 9 | the same |
| 0.13 | 54 | 6 | 5 | the same (3250/32, 3250/36, 3500/36, 3500/40, 3500/45) |
| 0.14 | 53 | 1 | 0 | only 3250/48, 18 steps of D in 5 s |
| 0.15 | 53 | 0 | 0 | (3250/48's load landed off the boundary at this lag) |
| 0.20 | 53 | 1 | 0 | 3250/48, 22 steps |
| 0.30 | 54 | 1 | 0 | 3250/48, 12 steps |
| 0.50 | 52 | 2 | 1 | 3250/48 (19 steps); 2000/22, see below |
| 1.2 | 51 | 2 | 1 | 3250/48 (20 steps); 2000/22 |

- 2000 rpm 22 % is the first hold of the grid that has EGR. The regulator's first pass is at 65.04 s
  in every run, which places the loop's first engagement inside that hold's scored window (65-70 s). EGR is
  enabled once the time since start passes 1:3DAC(start temperature) × 8 s (p05.md section 7; about
  64 s here, INFERENCE from the runs). From the engagement at 36 % duty the integrator walks to
  about 62 % and back over 3 s, then the loop settles. With a slow valve (0.5 s, 1.2 s) that walk
  outlasts the window. The next hold, 2000 rpm 25 %, settles at every response. So this is the
  check reading a loop that has just started.
- Holds with as large a kick but a steady D settle from 0.14 s (3250 rpm 45 % and 50 %, 3000 rpm 45 %).
  Holds where D steps often but the kick is small also settle: 4000 rpm 32 % steps 23-27 times in
  5 s with a kick of 6 and stays within 1 %.
- Consistency check (`loop.py`, arithmetic, INFERENCE): the regulator above is closed on a
  first-order valve, the plant's measured gain at 3250 rpm 48 % and the A/D taken 0.6 of a pass
  after the write. That gain is d(DPFE)/d(area) about 260 Pa/mm2 at 57 mm2 (run g3250-48), with
  61 mm2 over 32.9 % duty: about 0.3 error counts per duty count. The two-pass pole is then 1.07
  at 0.10 s, 1.00 at 0.12 s, 0.98 at 0.13 s and 0.96 at 0.14 s. It crosses the unit circle where the
  runs stop holding with a steady setpoint.

### 9.4 The plant in that region (the checks asked for)

- **Series orifice and valve, low drop.** At this hold's pressures (exhaust +6.4 kPa, manifold
  −17.4 kPa), the solved flow and orifice drop rise smoothly and monotonically with the valve's
  area from 0 to 75 mm2: 5.41 g/s and 12.8 kPa at 60 mm2, d(drop)/d(area) 204 Pa/mm2 there and
  falling slowly. They rise the same way at (+3, −5) kPa and at (+6.4, −50) kPa (FACT, the plant's
  `EgrPath::solve`, a scratch test not kept). Nothing saturates and nothing turns back.
- **Compressible law.** The valve's pressure ratio at the failing hold is about 0.84 (tube 93 kPa,
  manifold 78 kPa). That is far from choke (0.54 at γ 1.33) and below the linear region (0.99).
  `psi0` is flat at its maximum at the choke ratio, so the flow is smooth through choke at the
  high-vacuum holds.
- **The valve-area curve.** The lagged duty sits 1-2 % under the full-lift corner at 69.3 %, and
  the commanded duty swings across it. The corner is not the cause: 3250 rpm 45 %, whose need sets
  the 61.0 mm2 full-lift area, settles at the same corner. INFERENCE: a real poppet's area flattens
  gradually towards full lift. The plant's slope up to the corner (61 mm2 over 32.9 % duty) is the
  plant gain that sets where the two-pass mode goes unstable (9.3). It rests on the EVR's nominal
  line and a linear area against vacuum, both unsourced in shape (section 8). The EVR's dependence
  on its source vacuum is not modelled. At 17 kPa of manifold vacuum a real EVR is likely to give
  less vacuum a duty count (INFERENCE: its output cannot pass its source; EXIT's feed-forward 1:2E4F
  asks 52 % at no drop and 30 % at 61 kPa, the shape that compensation needs). So the 0.14 s bound
  is conditional on those curves.
- **DPFE low end.** At 14 kPa (2.5 V) the sensor is mid-range. Side finding: EXIT's idle zero 0x083E
  stays at its KAM default 7040 (110 counts, 0.538 V) in every run, against the sensor's 0.50 V
  rest (102 counts). The module under-reads the drop by about 7.7 counts (275 Pa), so it passes
  slightly more than it wants. The zero is learned only after the idle conditions' time since start
  (p06.md section 1), which the routine's 40 s idle does not reach (INFERENCE). It is not the wander.
- **Second loop (share → MAP → air → D).** The MAF word, the air rate and the share stay steady to
  0.1 % while D dithers, and the D steps track the RPM word. No second loop oscillates (FACT,
  g3250-48).

### 9.5 Conclusion

**The module's real behaviour, not a plant modelling error (INFERENCE, strong).** Three things act
here, two of them the module's own:
1. EXIT's regulator has a lightly damped alternating mode, its own pole at −0.81 (FACT, 9.1).
2. EXIT's desired rate is a byte. Where the load sits on a rounding boundary of 1:3C62, any input
   jitter makes it step a count and back (FACT, 9.2). Each count steps the wanted DPFE reading in
   proportion to the flow, so the steps are largest at the highest flow.
3. The plant's gain sets how near the alternating mode is to instability, and the valve's response
   sets how much of it the plant feeds back. Below 0.14 s the mode is unstable with a steady
   setpoint (9.3). That is the bound the method looks for.

From 0.14 s up no response can settle a hold whose setpoint dithers: a slower valve leaves the
regulator's own 0.81 a pass, and the dither re-excites it every 0.4-0.8 s. That is why section 8
saw "one hold at every lag", a different hold at different lags. A hold's load lands on a
boundary or misses it with the small shifts a different response makes (3250/48 misses it at
0.15 s).

Would a real BOB hunt there? The ringing of the duty command is the code's own response to a step
of its own setpoint. A real engine's speed and air reading vary far more than the dyno plant's
0.085 % (cycle-to-cycle speed and MAF pulsation), so on a real car D would dither at more operating
points, not fewer (INFERENCE). The valve itself would barely move: the EVR, hose and diaphragm
filter a 9 Hz command (on the plant the valve moves ±0.9 % for ±9 % of duty). A datalog of the duty
on a real car would show the alternation. Confirming evidence would be a scope on the EVR line of
a running 1995-98 Scorpio 24V at a steady high-flow cruise. None was found.

**Proposed for the owner (the criterion is not changed here):**
- (a) Score a hold only over 5 s in which the desired rate 0x1167 does not change, read at every
  pass (a log point at 8:5FD6). The criterion tests whether the loop settles on a setpoint; with a
  moving setpoint it does not test that. A hold whose setpoint never holds for 5 s within, say,
  30 s is listed as "setpoint dithering" and not counted as unsettled.
- (b) Start the scored window only after the loop has been closed (0x0059 bit 5 set) for at least
  5 s, so the first engagement is not scored. This is the simulation rule's "wait for the state
  they mean to test".
- (c) An alternative to (a): score the duty's two-pass mean, logged at every pass, which removes the
  regulator's own alternation. It hides the unstable two-pass mode only when the duty does not
  reach its clamps, and those holds (9.3) do reach them.

With (a) and (b) on runs flips-τ: unsettled holds with a steady setpoint and an engaged loop number
13, 14, 9 and 5 at 0.10-0.13 s, and **0 at 0.14, 0.15, 0.20, 0.30, 0.50 and 1.2 s**. The bound would be
0.14 s, the value the files carry now. It is conditional on the valve-area slope and on the EVR's
missing source-vacuum dependence (9.4). Until the owner adopts a criterion the files keep 0.14 s
labelled PLACEHOLDER.

### 9.6 The owner's criterion applied (2026-12-01)

The owner adopted (a) and (b). A hold is scored only over 5 s in which the desired rate is steady,
read at every pass, and only once the loop has been closed for at least 5 s. A hold whose rate never
steadies is listed as "setpoint dithering". Script `b2-wander/criterion.py` (labelled experiment,
variant files with `response` alone changed, removed after).
- Each hold is 30 s, and reads begin 10 s in. A log point reads the rate, the duty word and the
  loop-closed bit at every pass of the module's desired-rate code: EXIT 8:5FD6 (0x1167, 0x0164,
  0x0059 bit 5); GTAS4 0x836F and BABY 0x84B3 (0x0229 read back after its write at 0x8368 /
  0x84AC, xrefs; duty 0x00D2; ram.egr_on 0x0098 bit 1).
- The first qualifying window is scored as settle.py scores: the duty at 0.5 s steps off its cap
  and within 3 % of its mean.
- The grids are EXIT 2000-4500 rpm by 16-60 % (77 holds, section 9 runs), EXIT's d2 cruises, and
  GTAS4 and BABY 1500-4000 rpm by 10-30 % (36 holds each).
- The pass logs are complete: the largest gap between passes is 0.07 s on EXIT and 0.033 s on the
  BOA.

| response, s | GTAS4 | BABY | EXIT grid: settled / unsettled / dithering (of 45-53 in loop) | EXIT d2 cruises |
|---|---|---|---|---|
| 0.10 | 34 settled | 34 | 27 / 18 / 0 | both dithering |
| 0.12 | 34 | 34 | 39 / 12 / 1 | both dithering |
| 0.13 | 34 | 34 | 47 / 3 / 2 | both dithering |
| 0.14 | 34 | 34 | 50 / **1** / 1 | both dithering |
| 0.15 | 34 | 34 | 50 / **1** / 1 | both dithering |
| 0.20 | 34 | 34 | 51 / 0 / 1 | both dithering |
| 0.30 | 34 | 34 | 52 / 0 / 0 | both dithering |
| 0.50 | 34 | 34 | 51 / 0 / 1 | both dithering |
| 1.2 | 34 | 34 | 51 / 0 / 1 | both dithering |

(GTAS4 and BABY have 2 holds each with the loop not engaged; EXIT has 25, 32 at 0.10 s, at closed or wide
throttle and low rpm.)

- **The BOA does not change the answer.** GTAS4 and BABY settle at every hold from 0.10 s up
  (FACT, these runs).
- **EXIT, 0.10-0.13 s:** the unsettled holds have a steady rate and their duty runs to the 90 %
  cap: the two-pass mode is unstable (9.3).
- **EXIT, 0.14 s and 0.15 s:** one hold each, and in both the window opens on the pass after a
  one-count step of the rate.
  - At 0.14 s, 3500 rpm 45 %: the rate steps 28 → 26 at 9.99 s, the window opens at 10.0 s, and the
    duty falls from 63 % to 56.5 % over 1.5 s, then holds within ±0.5 %.
  - At 0.15 s, 3250 rpm 50 %: a one-pass step 30 → 31 → 30 at 12.2 s; the duty dips 63.5 → 59.9 %
    and is back by 13.3 s.
  - With the rate required steady for 1 s before the window opens (`LEAD=1`, rescored from the same
    runs), both settle and 0.12 / 0.13 are unchanged (12 and 3 unsettled, duty to the cap).
- **Dithering:**
  - 4000 rpm 32 %: D 4-5, over 100 changes, kick 6.
  - 3250 rpm 48 % at 0.13 s: D 32-37.
  - The d2 cruises: D 11-39, 43-68 changes. The car in D is still gathering speed on the road,
    so its load and rate move; they are not steady holds.

**Result.**
- Under the criterion as written, the fastest response at which every scored hold settles is
  **0.20 s**. The holds at 0.14 s and 0.15 s that fail are the loop answering a rate step at the
  window's first pass.
- If the window also waits 1 s after the rate's last change, the bound is **0.14 s**.
- **The owner kept the criterion as written (2026-12-01): the bound is 0.20 s.** `[egr] response`
  is 0.20 s in the three engine files, labelled INFERENCE (a bound from the modules' own loops
  under this criterion), no longer a PLACEHOLDER. A 1 s lead after a rate step, which is not the
  criterion, would give 0.14 s; that is recorded in the files' `src`.
- Either bound rests on the valve-area slope (61 mm2 over 32.9 % duty, the EVR's nominal line and
  a linear area against vacuum) and on the EVR's dependence on its source vacuum, which is not
  modelled (9.4).

### 9.7 Open items

- **EXIT's DPFE idle zero is never learned on the plant.** 0x083E stays at its KAM default 7040
  (110 counts, 0.538 V) in every run above, against the plant sensor's 0.50 V rest (102.3 counts).
  The module therefore reads the drop 7.7 counts (about 275 Pa) low and passes slightly more than
  it wants (FACT, the runs). The warm-idle learn needs the idle conditions of p06.md section 1,
  including the time since start, which the routines' 40 s idle does not reach (INFERENCE, not
  traced to the learn's write).
  - To close it: run an idle long enough for the learn, `watch` 0x083E for its writer, and confirm
    the learned zero matches the sensor's rest.
  - Until then, every EGR run starts from the KAM default, as a module after a KAM loss would.

## Sources read

| Id | Source | Notes |
|---|---|---|
| D1 | Ford Motor Company, *2004 MY OBD System Operation Summary for Gasoline Engines*, pp. 38 and 43, https://cvpi.club/library/2004%20OBD%20System%20Operation%20Summary%20v1.pdf (fetched 2026-12-01, text checked with pdftotext) | Ford document; DPFE transfer and limits |
| D2 | Ford, *EEC-IV Calibration Console (DAC) course text*, 1988, glossary pp. C-2 to C-13, `research/10-sources/EEC-IV_CalibrationConsole_DAC_CourseText_1988.pdf` | Ford document (local); FN074, FN219, FN221, DELPR, EM, XFREPT, PFEHP |
| D3 | Standard Motor Products, *Self Test* newsletter AF8380-4Q98 (1998), p. 4, "Ford Pressure Feedback EGR Systems", `research/10-sources/pdfs/self_test_standard_motor_1998.pdf` | Vendor newsletter (local); PFE and DPFE charts |
| D4 | CARS Magazine (2002), https://www.autoserviceworld.com/?p=267934 (read by a helper agent) | Trade article; DPFE KOEO 0.45 V |
| D5 | Tomco Inc., *Tomco Tech Tips* #34 (1997), http://tomco-inc.com/Tech_Tips/ttt34.pdf (fetched with curl, text checked), and #32 http://tomco-inc.com/Tech_Tips/ttt32.pdf (helper agent) | Vendor tech sheet; PFE chart, valve opening, EVR trace |
| D6 | Ford, *1999 PCED On Board Diagnostics II*, EGR systems, https://www.fordservicecontent.dealerconnection.com/pubs/content/~WVX2/~MUS~LEN/15/VX21024.HTM (and VX21018.HTM) | Ford document; EVR table, resistance, valve opening |
| S-FS-IDLE, S-FS-FAULT | fordscorpio.co.uk pooridle.htm, faultfinds.htm (1995-98 Scorpio) | Owners' site; TPS 16 % |
| S-FS-MAF | fordscorpio.co.uk cleanmaf.htm (page updated 2006-08-25) | Owners' site; idle MAF log (fetched and quoted 2026-12-01) |
| S-FS24V | fordscorpio.co.uk 24valve.htm | Throttle body carried over |
| Others (helper agent) | fordscorpio.co.uk engdata24v, maftest, 24vlooms, eecv, emmanuals, CosV6manual, and PDFs 16vTPS, 24vSpecs, 24vDescript, 24vTPS, ENgManSpecs, EGRTrans, EGRVAcReg, BasicIntDesc; Actron KAL 3840 manual p. 41 (manualsonline); workshop-manuals.com Bronco PFE page and Scorpio 1995 323-04 page; passionford.com thread 105594; Haynes Sierra PDF (jimcontent); jgosses.github.io KizerScorpio/33.pdf; Wikipedia "Quickclear"; Scribd 246758692 (landing page only) | No figure used from these beyond what is cited above |
| ROM | EXIT.bin (ABAR0), 1GAA.bin (GTAS4); runs u1 and b1 above; `eec-dis` listings of 8:43A8, 8:6100-8:624C, 8:67EF, 1:6FE7; `xrefs` on 0x131E, 0x1176 | |

## Not read (failed to load)

- tomco-inc.com ttt34.pdf through WebFetch (expired certificate; read with curl instead).
- web.archive.org (blocked for the fetch tool).
- ranger5g.com DPFE attachment (HTTP 403).
- autodoc.co.uk/era/9913543, the TPS part page (HTTP 403).
- talkford.com thread 152327 (HTTP 402).
- granada-and-scorpio.com/phpbb/viewtopic.php?t=421 (DNS failure).
- fordscorpio.co.uk/manual/engineman/ (HTTP 403).
- Ford diagnostic tip 97-22-1 on Scribd (body truncated; only a search snippet: DPFE KOEO and hot
  idle 0.2-1.3 V, not used).
- `research/10-sources/sae-j1979-apr2002.pdf` has no text layer; PID 11's scaling was taken from
  EXIT's code instead.
