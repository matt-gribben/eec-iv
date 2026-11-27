# FTE1 (CDAN4-1ade4466): the key start and the fuel pump output (V4-R)

Read-only research with runs, 2026-11-27, branch `eecv-v4` at f49b5c6. Labels: FACT = code bytes or a
run; INFERENCE = reasoned (with what would confirm it); UNKNOWN = not found. Addresses are `bank:addr`;
image `research/09-calibrations/CDAN4-1ade4466/roms/FTE1.BIN`. Tools: the prebuilt
`emulator/target/release/eec-dis` and `eec-bench` (rebuilt 02:00 from the clean tree), and for section 1
the older `emulator/target/release/deps/eec_bench-f74fbdf19a758e9d` (built 00:53, before commit 06cbaf9).
No source, ledger, definition or test file was edited and cargo was not run; scratch ledgers and
definition copies lived in the session scratchpad. Reading aids (base registers, signed offsets,
inline-argument calls) are those of `fte1-idle-air-v4r.md` and `fte1-fuel-v4r.md`.

## Summary

1. **The free key start no longer stalls (FACT, runs).** On the current tree FTE1 starts with the key
   and idles from -20 to 105 C, and the three transmission tests' sequences run from a free start with
   the same results as from the dyno hold. The stall the tests work around was **the old converter
   model in P and N**, not fuel or spark: before commit 06cbaf9 the gearbox let the turbine follow the
   engine with a 0.3 s lag and passed the converter's torque to the engine meanwhile. Proof by A/B on the
   old binary: the same ledger stalls with the vehicle (gearbox) and runs without it (section 1). The
   lambda 0.54 and the spark near -3 degrees are real and still there; they are the module's own
   crank-to-run handover (sections 3 and 4), which the engine now survives.
2. **Fix to make: remove the workaround.** Take `hold 800` / `hold off` out of the three
   `eec_v_trans.rs` routines and the comment that says a free start stalls. No plant constant and no
   ledger value needs changing for the start. Three plant gaps found on the way are listed with numbers
   in section 5; none is needed for the start to work at 0 C and above.
3. **The fuel pump output is the second PWM channel of the 0x0C40 block of the 0x0C00 device**: period
   word 0x0C48, width word 0x0C4C, driven full on or off. On = within 1.024 s of power-up (prime) or of
   the last PIP. In ledger terms `reg:0x0C4C` (non-zero = on; FACT by run). The monitor bit 0x0F30 bit 0
   is expected high with the pump on (P0231) and low with it off (P0232). Ledger lines in section 7; they
   need two small generic changes (the `fpm_follows` pin filter, and the engine plant mirroring a port
   monitor as the bench harness already does).

## 1. Why it stalled, and why it does not now

| Run | Binary | Ledger | rpm at 0.25 / 0.5 / 0.75 / 1.0 / 1.25 s after the catch | Result |
|---|---|---|---|---|
| G1 | old (00:53) | 7c440c9~1 with `isc = dev:0x0C82.2`, `device_select` removed (run G of the idle-air note) | 625 / 499 / 518 / 244 / 0; turbine 366 / 484 / 489 / 418; fired -5.5, -3.1, -1.7; lambda 0.61, 0.75, 0.98, 1.09 | **stalls at 1.25 s** |
| G2 | old | the same, `vehicle_def` line removed (no gearbox) | 700 / 557 / 593 / 748 / 779, then 670 steady; fired 6.6 to 12.0 | **runs** |
| C1 | current | committed | 701 / 749 / 820 / 845 / 852, then 857 | runs |
| C2 | current | committed, `y_scale` back to 0.1 | 701 / 670 / 588 / 709 / 762 (lambda 0.47 to 0.59) | runs |
| C3 | current | committed, no `injectors.dead_time` | 690 / 716 / 786 / 817 / 825 | runs |
| C4 | current | committed, no `power_on_ram` | 701 / 738 / 714 / 464 / 0 (lambda 1.09, 1.43, 1.64) | stalls lean: the -50 % trim of fte1-fuel-v4r.md |
| C5 | current | the old fuel state (0.1, no dead time, no `power_on_ram`, 2.39 g/s injectors) | 696 / 698 / 807 / 866 / 872 | runs |

- FACT (runs G1, G2): on the old binary the gearbox alone decides the stall.
- FACT (code, `git show 7c440c9:emulator/src/gearbox.rs` `couple`): in a range that does not drive, the
  turbine moved toward 0.98 x engine speed with a 0.3 s time constant and the impeller torque
  (Ne / K(speed ratio))^2 was charged to the engine. Run G1 shows the turbine at 366 rpm with the engine
  at 625: speed ratio 0.59, K about 147 in `definitions/transmissions/4r70w.toml`, so about 18 lbf ft
  (INFERENCE: computed from the file, not read out of the run) against a net idle torque of a few N m.
  It also left a standing drag at speed ratio 0.98 (K 700).
- FACT (code, current `emulator/src/gearbox.rs` 317-326, since 06cbaf9): in P and N the turbine turns
  with the impeller and the converter passes nothing. Converter load while cranking in P: **none**.
- The dyno start hid it because the turbine had caught up during the hold.
- FACT (runs C2, C3, C5): the start on the current binary does not depend on any one of the fuel-trace
  values; only the all-zero adaptive tables (C4) still stop it, and `power_on_ram` covers that.

Free start on the committed tree (routine `ambient T` (20 at most), `warmup 1`, `engine-temp T`, `start`):

| Coolant C | Catch s | rpm at 1 / 2 / 5 / 10 / 20 / 40 s | Lambda at 1 / 5 / 40 s | Idle target |
|---|---|---|---|---|
| -20 | 0.70 | 1145 / 1421 / 1410 / 1269 / 1213 / 1191 | 0.52 / 0.69 / 0.90 | 992 |
| -7 | 0.56 | 1351 / 1287 / 1261 / 1202 / 1190 / 1113 | 0.71 / 0.85 / 0.99 | 976 |
| 0 | 0.52 | 1278 / 1228 / 1224 / 1215 / 1196 / 1049 | 0.73 / 0.86 / 1.00 | 976 |
| 20 | 0.50 | 865 / 1189 / 1194 / 1155 / 1083 / 981 | 0.83 / 0.94 / 0.99 | 944 |
| 40 | 0.50 | 876 / 1082 / 1105 / 1086 / 1035 / 934 | 0.78 / 0.90 / 1.00 | 912 |
| 60 | 0.50 | 950 / 967 / 1027 / 985 / 949 / 864 | 0.68 / 0.84 / 1.01 | 848 |
| 88 | 0.50 | 845 / 857 / 838 / 875 / 906 / 824 | 0.75 / 0.86 / 0.99 | 800 |
| 105 | 0.50 | 793 / 796 / 777 / 849 / 911 / 826 | 0.77 / 0.88 / 1.00 | 800 |
| -30 | none in 10 s | 200 (cranking) | 0.03 | 1104 |

The test sequences from a free start (bench runs, not `cargo test`):
- `start`, `wait 35`, then 60 s: idle 813 to 834 rpm, duty word 0.379, stored codes P1000 only.
- `start`, `wait 40`, `brake 100`, `lever OD`, `wait 15`: 601 rpm, 0 mph, range 1; `brake 0`, `wait 8`:
  4.7 mph.
- `start`, `wait 40`, `lever OD`, `wait 2`, `throttle 45` for 45 s, `throttle 18` for 90 s: ranges 1, 2,
  3, 4 in order, 70 mph at 1993 rpm, lock-up 100 %, slip 0, stored codes P1000 only.

## 2. Cranking fuel (FACT, code; values from runs)

Selector: `8:5E9C jnb B7,R9b` : with the crank flag R9b bit 7 set the fuel task runs 8:5F1F-8:5FEF
instead of the air path. It reads no air flow, no trim and no LAMBSE.

| Term | Source | Bytes |
|---|---|---|
| Flood clear | word Rdb (throttle above its closed reference) at or above `[Rf6+5C]` = 1:3346 = 0xAB40: mass and pulse 0 | 8:5F21-8:5F36 |
| Coolant | word function **1:28A0** of the ECT byte R79 (2 F a count): 127 -> 123, 95 -> 98, 50 -> 197, 40 -> 328, 20 -> 655, 10 -> 1229, 0 -> 1966, -10 and below -> 4915 | 8:5F3B |
| Speed | word function **1:28D8** of the rpm word 0x0182: up to 2000 (500 rpm) -> 128, 3200 -> 64, 4000 and up -> 38 | 8:5F45 |
| Pressure | byte function **1:28CC** of byte 0x0855: 239 and up -> 64, 120 -> 32 | 8:5F4F |
| Count and air temperature | table `Rf4+0xD15` = **1:32B9** (8 columns), x = function 1:3226 of the PIP count since cranking began (word 0x1344), y = function 1:324E of the ACT byte R7A. All cells 64 (1.0): no effect | 8:5F59-8:5F7C |
| Mass | 0x132E = byte 0x034D (run: 16) x cell x the three terms, normalised. Run, 88 C, 200 rpm, 0x0855 = 216 (57): 698 = 98 x 128/128 x 57/64 x 8 | 8:5F7F-8:5F9E |
| Pulse | mass x 0x5B8D, x ([1:40D0] >> 2) / byte 0x034D -> 0x1326 and 0x1328 (both banks the same); the fuel-used words 0x1364 / 0x1366 through the injector slope 0x10B0 and 0x10B6 | 8:5FA2-8:5FEB |

Delivery (FACT, run, HSO commands): while cranking **all eight injectors open together, once every eight
PIP events** (one pulse per cylinder per engine cycle): commands A0..A7 then 00..07, the first batch on
the second PIP after power-up, the next eight PIPs later.

| Coolant | Function value | Pulse word 0x1326 | Pin pulse | Fuel per cylinder per cycle | Plant cylinder air (run MAP 75-85 kPa, 200 rpm) | Plant lambda while cranking |
|---|---|---|---|---|---|---|
| 88 C | 98 | 996 at 200 rpm (880, 800, 684, 716 as the speed term falls from 572 to 726 rpm) | 2165 ticks = 11.55 ms, of which 173 ticks (0.92 ms) is the battery offset at 10.9 V | 0x1364 = 1979 = **26.7 mg** (the same from 10.62 ms through the two slopes) | 0.33-0.38 g | **0.85-0.87** |
| 20 C | 426 | 4348 | about 47 ms | about 115 mg | 0.42-0.47 g | **0.31, 0.24, 0.18** |
| -20 C | about 2560 | not read | | | | 0.06 |
| -30 C | 4915 | 50092 (534 ms of a 600 ms cycle) | | | | 0.03 |

So cranking does use a different fuel path: a mass from coolant, speed and pressure tables, in the
same injector units as the run fuel. The plant meters it correctly warm: one pulse per injector per
cycle, the dead time taken off by `injectors.dead_time` (0.92 ms at 10.9 V against the module's 173
ticks), lambda 0.85. Cold it does not: see section 5.1.

The air side while cranking (FACT, code and run):
- 1:C91F-1:C951: once per crank the air charge words 0x1098 and 0x10AC are preset to function 1:27B0 of
  ECT (flat 26214 = 0.8) x the pressure word 0x08D4 / 0x7780 x 0x1972: run 4709 = load 0.723 (0x08D4 =
  27.0 inHg, the unlearned default; the plant is at 101.3 kPa = 29.9). It stays 4709 until the crank
  flag clears.
- The MAF's low end does not matter here. The crank path does not read the flow word; the plant's meter
  reads 10.3 to 13.4 kg/h while cranking (flow word 71 to 93), above the curve's flat bottom (50 units =
  7.13 kg/h at word 5248 and below) and above the range floor 0x12C0, so no MAF fault is raised. The
  flow word 0x1358 is only refreshed on PIP events (it reads 0 with the engine stopped).

## 3. Crank to run (FACT, code 1:9EE2-1:9F7C and run)

| Item | Rule | Bytes |
|---|---|---|
| Run threshold | word function `Rfa+0x340` = **1:440C** of ECT: flat 900 = **225 rpm** -> 0x11F2 | 1:9EE9 |
| Leave crank | rpm word above the threshold, the start counter 0x049F at least 8, and byte 0x037B at least 8. 0x037B is counted in the PIP handler (1:6D5D) and zeroed whenever the rpm is at or below the threshold: **eight PIP events (one engine cycle) above 225 rpm** | 1:9EF6-1:9F11 |
| Enter crank | rpm word below 0xC8 (50 rpm): sets R9b bit 7 and R9d bit 7, clears R92 bit 3 and the counters 0x16D4, 0x049F, 0x155C, 0x107C, 0x1228 | 1:9F2B-1:9F52 |
| Underspeed | R9b bit 2: set while cranking and on the pass that leaves it; when running, set below function **1:4424** (flat 1200 = 300 rpm) and cleared at 350 rpm and above | 1:9F57-1:9F78 |
| With bit 2 set | fuel base multiplier from function 1:2E32 of ECT (flat 64 = 1.0) instead of the constant 0x40, LAMBSE used without the bias (8:5EAA, 8:5F0A); SAW fixed at 0x0504 = 1284 us = 10 degrees (1:7277) | |

Run, 88 C, times from the key going to Start (the module had been on for 1 s):

| t s | Plant rpm | Module rpm | Plant MAP kPa | R9b | 0x037B | Air charge 0x10AC | Pulse 0x1326 | LAMBSE | Spark word | Plant lambda |
|---|---|---|---|---|---|---|---|---|---|---|
| 0.34 | 200 | 0 | 80 | 8C | 0 | 4709 | 996 | 1.000 | 10.0 | (first PIP at 0.338 s) |
| 0.50 | 203 (catch) | 200 | 74.6 | 8C | 0 | 4709 | 996 | 1.000 | 10.0 | 0.85 |
| 0.60 | 568 | 372 | 65.3 | 8C | 1 | 4709 | 996 | 1.000 | 10.0 | 0.74 |
| 0.76 | 724 | 669 | 45.7 | 8C | 8 | 4709 | 716 | 1.000 | 10.0 | 0.63 |
| 0.78 | 742 | 726 | 43.8 | 0C | 9 | 4709 | 716 | 1.000 | 10.0 | 0.61 |
| 0.80 | 755 | 726 | 42.0 | 4E | 10 | 4177 | **1153** | 0.745 | 10.0 | 0.58 |
| 0.82 | 764 | 726 | 40.4 | 4A | 0 | 3427 | **1271** | 0.745 | 10.0 | 0.56 |
| 0.84 | 769 | 756 | 39.1 | 4B | | 3070 | 1137 | 0.849 | **-7.2** | 0.63 |
| 0.86-0.88 | 774-778 | 756-769 | 38-37 | 4B | | 2780-2534 | 900-819 | 0.849 | **-1.8** | 0.61-0.59 |
| 0.90 | 779 | 769 | 36.3 | 4B | | 2332 | 752 | 0.849 | 12.8 | 0.59 |
| 1.00 | 755 | 756 | 34.1 | 4B | | 1678 | 542 | 0.841 | 15.0 | **0.54** |
| 1.50 | 836 | 831 | 30.3 | 4B | | 1340 | 429 | 0.841 | 15.0 | 0.75 |
| 3.0 | 857 | 857 | 29.0 | 4B | | 1221 | 386 | 0.849 | 15.0 | 0.83 |

What happens, in order:
1. The plant cranks at 200 rpm, below the module's 225, so the module stays in crank until the plant
   fires. The plant's rule turns it to Run 0.5 s into the crank once any fuel and any spark have been
   seen (section 5.2); the speed then rises at about 2000 rpm/s.
2. The module counts eight PIPs above 225 rpm and leaves crank at 0.77 s, at 740 rpm.
3. Its run fuel starts from the crank air charge (0.723 of a standard cylinder) and its filter takes
   about 0.3 s to come down to the metered air. The plant's manifold is already at 42 kPa: its cylinder
   air is 0.19 g against the module's 0.45 g at 0.80 s. The first run pulses (1153 and 1271 units, 12.3
   and 13.6 ms) are larger than the last crank pulse (716). Each cylinder also had the crank batch of
   0.70 s less than a cycle before.
4. Lambda bottoms at 0.54 one second after the key, 0.2 s after the handover, and is back to the
   commanded 0.84 x 0.98 by 2 s. That is 0.04 above the plant's limit for a charge that burns at the
   catch (0.5: `mixture_efficiency`, engine.rs 1163).

After-start enrichment (FACT, run; tables not traced): LAMBSE is open loop from the first run pass:
88 C: 0.745 on the first pass, 0.841-0.849 to 3 s, 0.864 at 4 s, 0.879 at 5 s, 0.901 at 7 s, 0.931 at
11 s, 0.938 from 15 to 27 s, 1.0 (closed loop) at 31 s. 20 C: 0.663, 0.700 at 1.5 s, 0.745 at 3 s, 0.767
at 8 s, 0.819 at 11 s. Delivered lambda follows it within 2 % once the handover is over (0.83 at 0.849,
0.92 at 0.938). The source byte 0x13E6 is written at 8:563B and the per-bank word at 8:58E5; the
after-start table behind them is **UNKNOWN** (the open item of fte1-fuel-v4r.md section 9).

## 4. Spark at the start (FACT, code 1:7244-1:72DE and run)

| State | SAW word | Bytes |
|---|---|---|
| Crank flag set | 0 + 0x0800 = **2048 us**, and R9b bit 3 (multi-spark) set | 1:72B6-1:72D5; run: 2048-2050 us |
| Underspeed (R9b bit 2), not cranking | 0x0504 + 0x0800 = 3332 us (10 degrees with the multi-spark offset) | 1:7277, 1:72CC; run: 3334 at 0.80 s |
| Running | 0x0604 - spark word x 6.4 (1540 us - 25.6 us per degree), limits 0x0104 (multi-spark on) or 0x0044, and 0x0704 (-10 degrees); + 0x0800 while R9b bit 3 | 1:7280-1:72AD |
| Multi-spark | turned on below rpm word 0x1838 (1550 rpm), off at 0x1900 (1600); the event that turns it on sends 0x0800 alone | 1:72B9-1:72DB |

The plant's EDIS fires 10 degrees while the module sends 2048 us and until the first run SAW (run:
`fired_adv` 10.0, `los` true, one bad read).

Why the spark goes negative: the first run events take the base term of the min-select (code 2, table
1:3B6D) at the module's stale high load and low speed. Run: commanded word 0x138A = -7.2 degrees at
0.84 s (SAW 3770 us), -1.8 at 0.86-0.88 s (3633 us), 12.8 at 0.90 s, then the 15 degree cap (codes 7 and
6) from 0.95 s. The plant fired -1.9 once (0.92 s, torque -24 N m). The table's low-speed columns are negative at the higher loads (column 0, rows 4 to 8: -2, -2, -10, -10,
-10 half-degrees; column 1, rows 5 to 8: 0, -2, -6, -8), which is where a load of 0.5 to 0.72 at 500 to 750 rpm lands. INFERENCE: the term is also
rate-limited on the way up (the word 0x139A steps -263, -224, -50, 414, 886, 1178 in 1/128 degree over
0.2 s); the limiter was not traced. In the old stall (run G1) the engine was held near 500 rpm by the
converter, so the load stayed at 0.41-0.45 and the spark stayed at -1 to -5.5 degrees: the -3 of the
idle-air note. It was a symptom of the drag, not a cause.

## 5. Where the plant and the module still differ at the start

None of these stops the start at 0 C and above. They are listed so that nobody tunes around them.

### 5.1 Cold cranking fuel against the plant's fuel loss

- FACT (bytes): the crank fuel function 1:28A0 asks for 4.3 times the warm mass at 20 C, 9 times at
  0 C and 20 times at -18 C.
- FACT (engine.rs, `physics` about line 2215 and the `EngineConfig` defaults about line 484): the plant burns all the fuel injected less a loss that is linear
  in coolant from 0 at 80 C to 30 % at -7 C (`cold_fuel_loss` 0.3, generic stand-ins).
- FACT (run, 20 C): cranking lambda 0.31, 0.24, 0.18, below the plant's 0.5 limit, so combustion torque
  is 0 (torque -46 to -58 N m) from the catch at 0.5 s until the module's run fuel arrives; the speed
  goes 201, 492, 500 rpm on the starter alone (section 5.2), the module leaves crank on that speed, and
  the engine first makes torque at 1.25 s (lambda 0.64, +38 N m).
- INFERENCE: on an engine the cold crank mass is that large because only part of it evaporates; the
  plant has no such term, so cold it reads the module's crank fuel as a flood. A generic fix is a
  plant-wide vaporised share of the injected fuel against coolant temperature (an engine-file or plant
  value with a source), not an FTE1 value. It would need a sourced curve; none was fetched. The ROM's
  own ratio (function 1:28A0 over its warm value) is the calibrators' figure for this engine and could
  serve as a check, not as the plant's law.

### 5.2 The catch rule and the starter

- FACT (engine.rs `run_mode`, about line 1835): Crank becomes Run 0.5 s into the crank when any injector opened and any
  spark fired, whatever the mixture.
- FACT (engine.rs `physics`, about lines 2338 and 2413): the starter then adds 80 N m below 500 rpm for 0.8 s of Run
  (and while the key holds Start), so the plant's "cranking" reaches 500 rpm with no combustion, where
  the module's run threshold is 225 rpm.
- Effect: the module is taken out of crank by starter speed. Warm this changes nothing (the mixture
  burns from the first cycle: lambda 0.85). Cold it is what starts the engine (section 5.1).
- Generic change, if wanted: keep the starter at the cranking speed until combustion torque is
  positive. Do it together with 5.1, or cold starts will stop working. Not needed for FTE1's start.
- At -30 C the plant never leaves Crank in 10 s (pulse word 50092 = 534 ms of the 600 ms cycle, lambda
  0.03). Cause **UNKNOWN**, not followed.

### 5.3 The MAF's zero-flow word

- FACT (ledger.rs 1427-1452): below the curve's bottom value (50 units = 7.13 kg/h) the plant writes
  `[plant.inputs] maf_zero_flow_counts` = 7488, which FTE1's curve reads as 76 units = 10.9 kg/h: lower
  flow reads higher. FTE1's own curve is flat at 50 units from word 5248 down, and its range floor is
  0x12C0 = 4800 (1:743E).
- It did not act in any start run (the meter reads 10.3 kg/h and more from the first PIP), so it is not
  part of the start. A value inside 4801..5248 would make the module read its own lowest flow
  (INFERENCE: the sensor's true zero-flow voltage is hardware, not in the ROM; 7488 is RUTH's).

### 5.4 Handover richness

- FACT (section 3): lambda 0.54 to 0.63 for 0.3 s, from the module's crank air charge (0.8 x pressure)
  against a plant manifold already pumped down to 42 kPa by the time the module leaves crank.
- INFERENCE: this is the module's design meeting a quick run-up, not a plant error: the plant's manifold
  time constant (4 L, 0.19 s at 700 rpm) and inertia (0.25 kg m2, the engine file's placeholder) are
  generic stand-ins and set how far the two are apart. No change proposed.

## 6. The fuel pump output (FACT, code and run)

| Item | Finding | Label | Evidence |
|---|---|---|---|
| Command word | **0x1554** (`[Rec+D4]`): 0x8000 = on, 0 = off. No other value is written | FACT | 8:EB9B-8:EBD3 |
| Run logic | on while word 0x1610 (milliseconds since the last PIP; it starts at 0 at power-up) is below 0x0400: **a 1.024 s prime at key-on, on with PIPs, off 1.024 s after the last PIP** | FACT (code, run) | 8:EBB3-8:EBC1; run below |
| Off overrides | Rbb bit 6 (output test, all off); Ra4 bit 0 (PATS immobilised: the ledger's `pats` note) | FACT | 8:EBAD, 8:EBB0 |
| Output test | Rbb bit 7: on while byte 0x16BB is below 0x40, then off | FACT | 8:EB9F-8:EBAB |
| Tester override | 8:4669 with inline `28 00 52 10 FF FF 13` | FACT (bytes); meaning not traced | 8:EBC5 |
| Scaling | period = 0xDBB3 x 2 / 0x78 - 1 = **0x03A8** -> RAM word 0x0380; width = command x 937 >> 16 << 3 = **0x0EA4** on, 0 off -> RAM word 0x0382; bytes 0x038E and 0x038F = 0. Width is four times the period when on, so the output is held on, not pulsed | FACT (code, run); "held on" INFERENCE (the device's width unit is not known) | 8:EC38-8:EC83 |
| Hardware write | every tick, after the device loop: for i = 0..7, byte [0x038C + i] to 0x0C41 + 4i, then word [0x037C + 2i] to **0x0C40 + 4i**. The pump's two records are i = 2 and 3: **period word 0x0C48, width word 0x0C4C**. The block is four period / width pairs (0x0C40/44, 0x0C48/4C, 0x0C50/54, 0x0C58/5C): the pump is the second | FACT (code) | 1:683B-1:684A, 1:694E-1:6999 (the same copy at 1:68C2-1:68E3 after a device reset) |
| Run check | a scratch ledger reading `reg:0x0C4C` as a level: 0xA4 (and 0x0C4D = 0x0E) while 0x1554 = 0x8000, 0 while it is 0; 0x0C48 = 0xA8, 0x0C49 = 0x03 at all times | FACT (run) | the emulator's device-window shadow |
| Other channels of the block | not traced | UNKNOWN | |
| Connector | pin 80 "fuel pump relay" on every 104-pin chart (54 with PATS) | FACT (charts); that this channel is that pin is INFERENCE | connector-104.md section 2 |
| Level at the pin | **UNKNOWN** (hardware). Module side: width at or above the period = relay on | | |
| Compiled out | 8:EBD4 (a second flag, Ra0 bit 4, to device channel 2 bit 4 through 8:EC84) and 8:EDA0 are skipped: `ldb R44,0` then `jnb B0,R44` | FACT | 8:EB7F-8:EB97 |

Run (key on at 0, engine off; then started; then the plant's engine set off):

| Time | 0x1610 | 0x1554 | RAM 0x0382 |
|---|---|---|---|
| 0.2 to 1.0 s | 175 to 996 | 0x8000 | 0x0EA4 |
| 1.1 to 3.0 s | 1107 to 3040 | 0 | 0 |
| cranking, 0.1 and 0.3 s in (no PIP yet: the plant's ignition is finding its place) | 3148, 3358 | 0 | 0 |
| cranking 0.6 s in, and running | 74, 45, 48 | 0x8000 | 0x0EA4 |
| engine stopped 0.3 to 0.9 s | 328 to 927 | 0x8000 | 0x0EA4 |
| stopped 1.4 s and more | 1440 | 0 | 0 |

### The monitor

| Item | Finding | Label | Evidence |
|---|---|---|---|
| Input | byte 0x0F30 read each tick, no inversion (`xrw R48,0`), a bit taken when two readings agree, into R56; bit 0 is the monitor | FACT | 1:6662-1:6681 |
| Gates | not in the output tests; with R80 bit 1 clear, timer 0x160E above 0xCD; byte 0x1486 = 0; R73 bit 1 clear; VPWR byte 0x1088 above 0xA0 (10 V) | FACT (code); the timer's unit and 0x1486 not traced | 8:ECF2-8:ED41 |
| P0231 | command 0x8000 and R56 bit 0 clear, counter 0x16B8 above 0x10: record 0x09F8 confirmed, 0x09FA cleared | FACT (code, table 1:5942 + 0xF8 = 0x0231) | 8:ED45-8:ED69 |
| P0232 | command 0 and R56 bit 0 set, counter 0x16B9 above 0x10: record 0x09FA, 0x09F8 cleared | FACT (table + 0xFA = 0x0232) | 8:ED6B-8:ED8B |
| P0230 | R73 bit 1 (a fault bit read back from the device, as R76 is for idle air) with the same gates, counter 0x16B7 above 0x10: record 0x09F4 | FACT (table + 0xF4 = 0x0230); the bit's source INFERENCE | 8:EC90-8:ECF1 |
| Counter unit | UNKNOWN (0x16B7-0x16B9 are counted elsewhere) | | |

So the monitor must read **high when the output is on and low when it is off**. `held_running` gets the
running case right and two cases wrong by a short time: the 1 s prime at key-on (commanded on, bit low)
and the first 0.3 s of cranking before the first PIP (commanded off, bit high). Neither lasts 0x10
counts in the runs (stored codes P1000 only), which is why no code shows.

## 7. Ledger lines and the generic changes they need

```toml
[signals]
fp = { connector = { pin = 80, label = "INFERENCE", src = "research/05-hardware-io/boards/eec-v/connector-104.md section 2: fuel pump relay on pin 80 in every 104-pin chart (54 with PATS); that this device channel is that pin is INFERENCE" }, pin = "reg:0x0C4C", display = "FP", label = "FACT", src = "research/05-hardware-io/boards/eec-v/fte1-start-and-pump-v4r.md section 6: command word 0x1554 (0x8000 on within 1.024 s of power-up or of the last PIP, 8:EB9B-8:EBD3) scaled to period 0x03A8 and width 0x0EA4 or 0 (8:EC38), copied each tick to the device's PWM block, period word 0x0C48 and width word 0x0C4C (1:694E-1:6999); run: the width's low byte reads 0xA4 on, 0 off. The level at the pin is UNKNOWN" }

[bench]
fpm         = "signal.fpm"
fpm_follows = { v = "fp", label = "FACT", src = "research/05-hardware-io/boards/eec-v/fte1-start-and-pump-v4r.md section 6: P0231 with the pump commanded on and the monitor bit clear, P0232 with it off and the bit set (8:ED45-8:ED8B); the bit is read without inversion (1:6662)" }
```

and delete `[plant.inputs] held_running` (its only entry is `fpm`).

Generic changes these need (neither is FTE1-specific):
1. `emulator/src/ledger.rs` about line 5980: the `fpm_follows` filter takes `lso`, `bidi`, `dco` and
   port pins only. Admit `reg` (and `dev`, `dev` bit): `Pin::output_on` already reads them
   (ledger.rs 334-347; a `reg` pin is on when its byte is not 0).
2. `emulator/src/engine.rs` 1489 and 2530: the engine plant applies the monitor only for an A/D line.
   For a port line it should set the bit from `follows.output_on(...)` each step, as the bench harness
   does (`harness.rs` 166, `cpu.bus.set_input_bit`), from one shared function.

With those, the bench plant gets the same monitor (it has none for FTE1 today).

## 8. Open

- The after-start LAMBSE tables and the source byte's cases (8:55A4-8:563B, 8:5819-8:58EF): only their
  effect is recorded (section 3).
- The spark base term's rate limit at the handover; the word scale of 0x1396-0x13AC (1/128 degree fits
  the cap 0x13A2 = 15 degrees).
- Cold cranking in the plant (5.1, 5.2) and the -30 C crank that never catches: closed. Byte 0x18 reads
  the HSO pins (0f437ea); the cold-start plant step (fte1-cold-start-v4r.md section 9) counts fuel by
  opening, adds the port film, makes the starter a torque curve and catches on combustion: FTE1 now
  starts from the key on combustion at -30 to 90 C, firing before it leaves crank, and the module leaves
  crank on the engine's own speed, not the starter's. The MAF zero-flow word (5.3) stays open.
- The pump: the level at the pin; the device's width unit and PWM clock (0xDBB3 x 2 = 112,486 per second
  if the period is 1/120 s: INFERENCE); the other three channels of the 0x0C40 block; the tester
  override's bytes; the counter unit of 0x16B7-0x16B9; the timer 0x160E and byte 0x1486 in the gates;
  the source of R73 bit 1 (P0230).
- The pressure word 0x08D4 (27.0 inHg unlearned) and how it is learned.
- LJC1 not checked.
