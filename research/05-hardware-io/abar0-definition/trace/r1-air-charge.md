# r1: EXIT's air charge, the unmetered air and the injector slopes (research item R1)

Research item R1 of `emulator/docs/plans/bob-plant-models.md` (piece 1, sections 1a and 1c). Image
`research/09-calibrations/ABAR0/roms/EXIT.bin`. Labels FACT / INFERENCE / UNKNOWN. Addresses `bank:addr`; RAM below
0x2000 unbanked; a word access to an odd register n is RAM 0x100 + (n - 1) (R15 = 0x0114, R1b = 0x011A, R21 = 0x0120).
Base registers at run time (run a1): R82 = 0x0280, R92 = 0x1180, R96 = 0x1380, Rf4 = 0x24A0, Rf6 = 0x30C6; short-indexed
offsets 0x80-0xFF are negative (`[R96+ca]` = 0x134A).

Runs (`r1-probes/`, run from that folder with `../../../../../emulator/target/release/eec-bench --script aN.jsonl`;
deterministic, outputs not kept). Every run starts warm (20 °C ambient, coolant 88 °C), on the engine plant as the
ledger links it:
- **a1-idle-chain**: 60 s idle in P, then log points on the MAF sample (1:6F59), after the unmetered add (1:7029) and at
  the store of 0x0120 (1:7173) for 0.2 s.
- **a2-static**: calibration bytes. **a3-xrefs**: program-database cross-references.
- **a4-terms**: 60 s idle in P with log points at 8:2E2A (the unmetered word) and 1:71D3 (the fuel step), the HSO
  commands; **experiment** (labelled, a calibration poke for diagnosis only): `probe` with 1:24BA = 574 (twice the
  image's 287) for 3 s; then a dyno hold at 2500 rpm, 25 % throttle for 15 s (a real test-cell condition) and the
  same log points.
- **a5-lambda**: 90 s idle in P, the lambda and idle words; **experiment** (labelled): `probe` with 1:24BA = 0 for
  30 s, to see what the closed loop does when the module stops adding the unmetered air.

## 1. The air charge chain, 1:6F59 to 1:7173

### 1.1 The MAF sample (1:6F59-1:6FEF)

- FACT (code): A/D 6 into 0x019A; the time since the last sample, [R92+d2] = 0x1152, from the timer word kept in
  0x114E (1:6F66-1:6F6F); range tests set 0x00E5 bit 3 (MAF out of range, 1:6F73-1:6F8F); 0x019A x 0x2800 / VCAL
  (0x01B6) into 0x1148 (1:6F93-1:6FA2); the pair list 1:208C, walked from the pointer 0x1150, into the flow word
  0x114A (1:6FA6-1:6FEF).
- FACT (code): 0x114A x 0x1152 >> 9, saturated at 0xFFFF, is the air of this sample (1:6FF3-1:6FFF); it goes into
  0x011A and the sample before it into 0x011C (1:7002-1:7008).
- FACT (run a1): the sample runs on both PIP edges: every 12.0 ms at 832 rpm (a PIP is 24.0 ms at 3 a revolution),
  0x1152 = 2253-2254; at 2500 rpm (a4) every 4.0 ms, 0x1152 = 750. So the timer tick is 5.333 us (2253 ticks in
  12.0 ms) and 0x011A + 0x011C is the metered air of one PIP period, one intake of the six cylinders.

### 1.2 The unmetered air is added (1:7002-1:7049)

- FACT (code): 0x011A + 0x011C + the signed word 0x0114, clamped at 0 and 0xFFFF (1:700B-1:7026), into 0x018E and
  then 0x0294 ([R82+14]), with the previous 0x0294 into 0x0116 (1:7029-1:7040). With 0x00DF bit 2 set (the throttle
  model's charge in use, p03.md section 5) 0x0294 takes 0x011E instead (1:702C-1:7036).
- FACT (xrefs, a3): 0x0114 is written only at 8:2E2D and read only at 1:7010 (this add) and 8:2E0E (its own
  correction). Nothing else uses it.
- FACT (run a1, warm idle, 832 rpm): 0x011A = 0x011C = 391 (0x114A = 89 for 2253 ticks), 0x0114 = 235, sum 1017.

### 1.3 The manifold filter and the fuel charge (1:704A-1:7173)

- FACT (code): 1:704A computes a model gain 0x0112 x 0x018C / (0x0112 x [0x1336] >> 8 + 0x0182) into 0x018A
  (1:704A-1:7068, p14.md section 9). The filter 1:70F6 moves 0x0112 toward 0x0294 by the gain 0x0184 / 65536
  (or the model's gain with 0x0056 bit 1; both scaled by 1:24C8 when the new charge is at or below 1:30F6 of the
  filtered one), capped at 0x0118 at wide open (1:70E6-1:70F1). Two more steps of 1:70F6 at the gain 0x018A toward the
  extrapolation 2 x 0x0294 - 0x0116 (unless 1:24AC is 0; it is 01) give the fuel charge, limited by 0x0190 and
  0x0118, stored in 0x0120 (1:711B-1:7173).
- FACT (runs a1 and a4): at a steady state the filter adds nothing: 0x0294 = 1017, 0x0112 = 1018, 0x0120 = 1018 at
  warm idle (0x0184 = 32768, the fixed closed-throttle gain 1:30F4; 0x018A = 2938); 4002, 4001, 4001 at 2500 rpm.
  **The manifold filter 0x0184 is not the factor of 1.3.** It shapes transients only.
- So, at a steady state, **0x0120 = 0x011A + 0x011C + 0x0114: the metered air of an intake plus the unmetered word.**
  At warm idle 1018 = 782 + 235 + 1: the factor 1.30 of `p05.md` section 1 is 0x0114 (FACT, run a1). At 2500 rpm
  25 % throttle it is 4001 = 3924 + 78, a factor of 1.02 (FACT, run a4).

### 1.4 Units of the chain

- INFERENCE (strong): the flow word 0x114A counts 0.039606 g/s (0.14257 kg/h): the J1979 MAF word is 0x114A x 45360
  / 11453 (8:91E9-8:91FD), J1979's 0.01 g/s (README section 5; that 0x052E is what PID $10 sends was not confirmed:
  `scan_live` returned no values in a trial, not kept). The plant's own agreement (12.75 kg/h for 89 counts) is not
  independent: the plant drives the sensor through the ledger's copy of the ROM's transfer.
- FACT (arithmetic on that unit and the 5.333 us tick): a count of 0x011A is 0.039606 g/s x 5.333 us x 512 =
  1.0815e-4 g = **2^-22 lb**, so 0x011A, 0x0114, 0x0294, 0x0112 and 0x0120 are in 2^-22 lb an intake.
- Independent check (FACT arithmetic): 1:24BC = 5541, the charge EXIT calls a load of 1.0 (8:43CC-8:43DA), is
  5541 x 2^-22 lb = 0.5992 g, the air of 489.2 cm3 at 1.2250 g/L (ISA sea level, 15 °C), and the BOB's 2935 cm3 / 6
  is 489.2 cm3. Two independent lines give the same unit; it stays INFERENCE only because the J1979 link is.
- At warm idle: metered 782 = 84.6 mg an intake, unmetered 235 = 25.4 mg, charge 1018 = 110.1 mg.
- FACT (code, ledger `ram.r_0102`): 0x0102 = cylinders x 0x011E x the rpm word >> 15, so with the unit above it counts
  **1/1024 lb/min** (FACT arithmetic): 620 at warm idle = 0.605 lb/min (16.5 kg/h), the metered 12.75 kg/h plus the
  unmetered 3.8 kg/h.

## 2. The unmetered air word 0x0114 (8:2DBE-8:2E2D) and 1:24BA

- FACT (code): R34 = the rpm word 0x010C x cylinders (1:30EF = 6), normalised (8:2DBE-8:2DC5, helper 8:5C1A);
  the purge duty 0x134A less 1:313C (9175, 28.0 %), floor 0, x 1:315A (82), high word, + 1:24BA (287) (8:2DD1-8:2DE2);
  divided by the first product (8:2DE7-8:2DEE, 8:5C1A / 8:5C52, floating normalisation); plus a correction: curve
  1:2746 on the air byte 0x006B + curve 1:2752 on the coolant byte 0x006A (signed bytes, 8:2DF1-8:2E04) times
  (0x0294 / 2 - 0x0114 / 2), >> 8 (8:2E07-8:2E27); stored in 0x0114 (8:2E2D).
- FACT (ROM bytes, a2): 1:2746 and 1:2752 are 0 everywhere (pairs (127, 0), (-128, 0)): **no correction in this
  calibration**. Their Y would be a share of the metered air, 1/512 a count ((0x0294 - 0x0114) / 2 is half the
  metered air of the intake).
- FACT (runs a1, a4): base term 235 at the rpm word 3327 (832 rpm), 78 at 10000 (2500 rpm); purge duty 0; correction 0.
  287 x 16384 / (3327 x 6) = 235.5 and 287 x 16384 / (10000 x 6) = 78.4. So **0x0114 = 1:24BA x 2^14 / (rpm word x
  cylinders) = 1:24BA x 4096 / (rpm x cylinders)** in this image's state, a constant flow spread over the intakes.
- Experiment (labelled, a4: a calibration poke for diagnosis, not a fix): 1:24BA = 574 made 0x0114 465 (from 235) and
  0x0120 1238 (from 1018) with the MAF word unchanged (89): linear in 1:24BA, all of it into the charge.
- **Unit (FACT arithmetic on the charge unit of section 1.4):** air an intake x intakes a minute = 1:24BA x 4096 /
  (rpm x cyl) x 2^-22 lb x rpm x cyl / 2 = **1:24BA x 2^-11 lb/min**. So 1:24BA counts **1/2048 lb/min** (the plan's
  guess, now traced) and 287 = **0.1401 lb/min = 3.81 kg/h = 1.059 g/s**, at every rpm and every manifold pressure:
  the code has no pressure term. 1:315A is in the same unit per duty: (duty word - 1:313C) x 1:315A / 65536 / 2048
  lb/min, 0.0144 lb/min (0.39 kg/h) at 100 % duty (FACT arithmetic; not run-confirmed, purge was 0 in every run here).
- **Answer: yes, EXIT adds air its meter does not see**: a constant 0.140 lb/min, plus a purge flow above 28 % purge
  duty, plus a temperature share of the metered air that this calibration sets to 0. It is 23 % of the charge at warm
  idle (25.4 of 110.1 mg), 2 % at 2500 rpm 25 % throttle, under 1 % at wide open.
- UNKNOWN: the physical path of the 0.140 lb/min on the BOB. INFERENCE (weak, reasons): purge is separate in the code,
  so the constant is air present with the purge valve shut; crankcase ventilation is the usual such path, and 1.06 g/s
  (about 0.9 L/s, 1.9 cfm at standard density) is the order of a PCV valve's idle flow (recalled, not fetched).
  Whether the BOB's breather draws from ahead of the meter (unmetered) or behind it, or whether the figure covers a
  meter error at idle instead, is not in the ROM. What would settle it: the Scorpio 24V workshop manual's crankcase
  ventilation and air intake layout (plan R4).
- The idle valve and the closed plate are not part of 0x0114: EXIT's own closed-plate and valve air are the throttle
  model's tables (1:2374, 1:243C, p01.md section 7) and 1:3166, all on the metered side.

## 3. The injector slopes (8:5512, 1:71D3-1:7207)

- FACT (code, p05.md section 1 confirmed): 0x0172 = 1:2514 x 65536 / 23437 (with 0x112E = 0), 0x0170 = 0x0172 x 1:2512
  / 1:2514, breakpoint 1:24B8; pulse word = mass x 16384 / 0x0172 below the breakpoint, mass x 16384 / 0x0170 - 0x0176
  above it.
- FACT (run a4, warm idle): fuel mass R4e = 498 = 0x016C (2004) x 0x0120 (1018) / 4096, pulse 0x110E = 205 (498 x
  16384 / 33063 - 41 = 205.8). The HSO commands: injector 1 opened (0x20) at timer 30073 and closed (0x00) at 30629,
  556 ticks = 2 x 205 + 0x0298 (146), 2.965 ms by the emulated clock (60.628272 to 60.631237 s). So the pulse word
  counts 2 ticks, **10.667 us**, and 0x0298 (curve 1:2E26 on the supply, README section 11) is the dead time,
  0.779 ms at 14.2 V. At 2500 rpm: mass 2236 / 2185 per bank, 0x110E = 1067.
- FACT (arithmetic): with the fuel mass in M counts and 1:2514 in S counts, pulse seconds = M x 16384 x 23437 /
  (65536 x S) x 10.667 us = M / (16 S). The mass word is 0x016C (fuel/air x 32768, p05.md section 1) x 0x0120
  (2^-22 lb) << 4 >> 16, so M counts **2^-25 lb**, and then S counts **2^-21 lb/s**.
- **Confirmed**: 1:2514 = 17390 = **3.761 g/s** (low slope, below the breakpoint), 1:2512 = 11824 = **2.557 g/s**
  (high slope, above it), 1:24B8 = 257 x 2^-25 lb = **3.47 mg**, the low slope's time 0.923 ms. Label INFERENCE (strong)
  only through the charge unit of section 1.4; the code's arithmetic and the pulse timing are FACT.
- Check against the run (FACT arithmetic): 6.73 mg (498 counts) at 3.761 g/s for 0.923 ms then 2.557 g/s takes 2.198 ms;
  the module's 2 x 205 ticks = 2.187 ms. The high slope sits inside the BOB injector's sourced class (2.29-2.62 g/s,
  the engine file's S-INJ-BOB note); 2^-23 lb/s (README section 13, the engine file's 2.629) would make the high
  slope 0.64 g/s.
- What the plant does now: one slope of 2.629 g/s gives 5.75 mg for the 2.187 ms the module meant as 6.73 mg (0.854 of
  it), on 84.6 mg of air where the module counts 110.1 mg (0.768 of it). The closed loop absorbs the product: run a5
  reads the lambda command 0x1112 = 35285 (1.077) and the adaptive word 0x082E = 246 (0.961), 1.12 together, and
  0.768 / 0.854 x 1.12 = 1.01 at the sensor.
- Experiment (labelled, a5: a calibration poke for diagnosis, not a fix): 1:24BA = 0 for 30 s: 0x0114 0, 0x0120 797,
  and the closed loop pulled the lambda command to 26965 (0.823) to keep the plant at lambda 1. That is the cancelling
  term: with the true slopes and no unmetered air on the plant, EXIT would have to command about 1.30 to hold lambda 1
  (the plan's 1.28); with the true slopes and the plant passing 0.140 lb/min past its meter, about 1.0 (INFERENCE,
  arithmetic on the factors above).

## 4. The base idle air demand (p09.md sections 4-5)

- FACT (code, 8:9FB4-8:A02B): 0x0268 = 2 x (min(0x026A, 0x3FEB) + 0x0264 / 2 + 0x11AE / 2 + learned / 2 + 0x1180 +
  0x1182), clamped at 0 and 0x7FFF before the doubling. So 0x026A and the curves feeding it, and the proportional and
  rate terms, count **twice** 0x0268's unit; 0x0264, the integrator and the learned word count the same.
- INFERENCE (strong, now from EXIT's own unit): 0x0268 and the desired valve air 0x114C count 1/4096 lb/min. Reasons:
  - The throttle model's valve table 1:243C (p01.md section 7) is turned into a charge by cell x 2^15 / (cylinders x
    rpm word / 8 x 1:24BC / 65536) (8:2AF6-8:2B0C); with the charge in 2^-22 lb a count that makes a cell **1/64
    lb/min** (FACT arithmetic, independent of what 1:24BC is).
  - Its row 0 at 91 % duty (column 9.68 by 1:2358) is 84.9 = 1.327 lb/min; table 1:3550 asks 91 % duty for
    0x114C = 5489 (column 8 by 1:341E): 5489 / 1.327 = 4137 counts a lb/min, 1 % from 4096. At lower duties the two
    tables differ by 0.1-0.2 lb/min (the valve's own flow at its 20 % floor), within the same scale; 1/8192 would be
    off by 2.
  - The closed-plate allowance 1:3166 = 1966 is then 0.48 lb/min, as row 0 of 1:2374 (0.41-0.62 lb/min, the plan
    section 1c) says.
  - With 0x026A at 1/4096 its warm-idle base (1248-1311) would be 0.30-0.32 lb/min, below the plate's own 0.48: the
    valve could never open at a warm idle. So **0x026A counts 1/2048 lb/min** (FACT arithmetic from the doubling).
    The ledger had it, its two base tables and its adders at 1/4096 (corrected, section 6).
- FACT (runs a4, a5, warm idle in P at 60 and 90 s): desired idle 0x0280 = 45, **720 rpm** (16 rpm a count: 0x0280 x
  64 against the rpm word, rpm x 4, 8:9A9A; p09's q1-idle read 736 at 45 s, the ledger's run e7-des 736 in N);
  0x026A = 1248, so the base demand 2 x 0x026A = 2496 = **0.609 lb/min (16.6 kg/h)**; 0x11AE = -776, 0x0268 = 1720
  (0.42 lb/min), 0x114C = 0. (p08's p08-warm-idle and p09's q1-idle: 0x026A = 1311, 0.640 lb/min at 736 rpm.)
- What the demand covers (INFERENCE): the code turns 0x0268 into valve air by taking off only the plate allowance
  1:3166 and the altitude term 1:34E0 (8:A04D-8:A07A), so 0x0268 is the air through the throttle body, which the meter
  sees. The unmetered 0.140 lb/min is then on top: **EXIT expects a warm BOB in P at 720-736 rpm to take 0.61-0.64
  lb/min through its throttle body and 0.75-0.78 lb/min in all (20.4-21.2 kg/h)**. If the calibrator's base already
  counted the unmetered air, the total is 0.61-0.64 lb/min. Either way the plant idles at 832 rpm on 0.468 lb/min
  (12.75 kg/h), all metered: it needs 23-40 % less air than EXIT's calibration says at a speed 100 rpm higher. That
  the base is the air a healthy engine needs (integrator and learned word near 0) is INFERENCE: the calibrator's
  feed-forward; the run cannot show it, since on the plant the integrator sits at its overspeed hold.
- Weighed against a real car (research/08-emulator-notes/egr-and-bob-sensors.md section 5, S-FS-MAF: one owner's
  PID $10 log, a 1995-98 Scorpio, a 24V by INFERENCE, so a later module than EXIT): warm idle metered **0.38-0.42
  lb/min (10.3-11.4 kg/h) at 857-872 rpm**, 0.55-0.58 with the A/C on. That is below the plant's 0.468 lb/min at
  832 rpm and about two thirds of EXIT's base demand. So EXIT's base table is not the steady throttle air of a real
  BOB at its idle (INFERENCE: on a car the integrator and the learned word would sit negative, as they do on the
  plant); **the friction fit of the plan's Decision 2 should target the logged meter reading, not EXIT's base
  table.** On that measure the plant's metered idle air is already within about 10-20 % (high, at a lower rpm), and
  the friction is not shown to be low.
- The same log bears on section 2 (INFERENCE, moderate): a car metering 0.40 lb/min with a module that adds 0.140
  lb/min is fuelled for 0.54 lb/min. If that air were not real, the module would start every warm idle about 35 %
  rich, more than the adaptive word's 0.75 clip (1:2652, p01.md section 2) can take back and enough to set the
  lack-of-switch codes. A calibration that idles cleanly therefore suggests the 0.140 lb/min reaches the cylinders.
- Independent agreement (egr-and-bob-sensors.md section 1, run p06-probes/u1-air-rate): 0x0102 is 1/1024 lb/min and
  agrees with the MAF word within 0.7-1.9 % on dyno holds at 2500-5500 rpm, 1.3 times it only at idle: exactly the
  0x0114 share (287 x 4096 / (rpm x 6) against the charge), which this note's runs show at 832 and 2500 rpm.

## 5. What the plant would need (generic; nothing built or changed here)

1. **An unmetered air path.** An optional `[induction] unmetered_air_area` (m2, effective): an orifice from ambient
   into the manifold whose flow the MAF does not see, through the same compressible-flow law as `closed_leak_area`.
   Source: the module's 1:24BA, 0.1401 lb/min at a choked idle, inverted as the file inverts 1:3166 (3.165e-5 m2 per
   lb/min choked from 29.875 inHg and 20 °C): **4.43e-6 m2** (INFERENCE, the `isc_flow` precedent: the module's
   figure taken as the hardware's). A real orifice passes nothing at wide open where EXIT still adds 0.140 lb/min;
   that is under 1 % of the charge there. If R4 finds the path is a PCV valve, a flow-against-vacuum curve sourced from
   the valve would replace the orifice. Absent, bit-identical.
   - Not needed now: a purge flow (the plant has no canister; EXIT adds at most 0.0144 lb/min) and the temperature
     share (0 in this calibration).
2. **The injector keys**, which already fit (`EngineConfig::injector_grams`): `injector_low_flow` 3.761 g/s,
   `injector_flow` 2.557 g/s, `injector_breakpoint` 3.47e-3 g, from 1:2514, 1:2512, 1:24B8 (INFERENCE through the
   charge unit). The dead time the module adds is 0x0298 from 1:2E26 (0.779 ms at 14.2 V); the file's dead-time curve
   is the place to check it against.
3. **Then the friction** (`[friction] a`), only if an idle balance shows it is needed, against the logged meter reading
   (0.38-0.42 lb/min metered near 860 rpm, plus the unmetered path), not EXIT's base table (section 4). Decision 2 of
   the plan; label INFERENCE (one car, one log, a later module).
   1 and 2 must land together (with only 2, EXIT commands about 1.30; with both, about 1.0). Adding 1 raises the
   plant's idle air by 0.140 lb/min, so the idle speed rises unless the idle loop closes the valve further; that run
   comes before any friction change.

## 6. Ledger corrections made

- `scalar.s_24ba` (1/2048 lb/min, 0.140 lb/min), `scalar.s_315a` (its unit), `ram.r_0114` (2^-22 lb, mg), `ram.r_0102`
  (1/1024 lb/min), `function.f_2746` / `f_2752` (where the sum goes: a share of the metered air, 1/512 a count, 0 here).
- The 0x026A family at 1/2048 lb/min: `ram.r_026a`, `table.t_34fc`, `table.t_3526` (25/2048 a cell at a speed factor of
  1.0), `function.f_2174`, `f_34b8`, `f_2e8e`, `f_3dc8`, `f_2ece`, `f_2eae`, `scalar.s_31a8`, `s_263e`, `s_3176`,
  `s_319e`; `ram.r_0268` src gives the new reasons for its 1/4096.

## Blockers and open points

1. UNKNOWN: the physical path of the 0.140 lb/min (section 2). Settled by the BOB's crankcase ventilation and intake
   layout (workshop manual, plan R4).
2. INFERENCE: the charge unit 2^-22 lb rests on J1979's 0.01 g/s for 0x052E (8:91E9) and on 1:24BC matching the
   displacement. A scan-tool read of PID $10 against 0x114A would make the first FACT (`scan_live` gave no values in a
   trial; not followed).
3. INFERENCE: what EXIT's base idle air means (section 4). It exceeds the one published idle log by half, so it is not
   taken as a target. A datalog of a car with EXIT itself (PID $10 and 0x11AE / 0x0848 at a settled warm idle) would
   settle it.
4. Not run-confirmed: the purge term of 0x0114 (purge 0 in every run here).
