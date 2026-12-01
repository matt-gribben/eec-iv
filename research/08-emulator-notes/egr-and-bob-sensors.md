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
- **The valve's lag, `[egr] response`: a blocker on the current plant (0.14 s kept, labelled
  PLACEHOLDER).** No source gives it (section 7). Method, as the area's: the fastest response at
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
    area. No single response settles every hold: open until that hold is traced.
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
