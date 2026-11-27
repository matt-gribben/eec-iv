# T4J1 (CZAW0-e708e5b1): the cold idle margin after the cold-start plant

Research with runs, 2026-11-27, branch `eecv-v4` at 3752246 (worktree branch
`worktree-agent-a480b2bf66849223d`). Labels: FACT = code bytes or a run; INFERENCE = reasoned (with
what would confirm it); UNKNOWN = not found. Addresses are T4J1's single bank; image
`research/09-calibrations/CZAW0-e708e5b1/roms/T4J1.BIN`. Tools: `cargo test` in `emulator/` at
3752246; a second worktree at bb48a9f, 4effc30, b7a459f and 69cffbe for the bisect; `eec-dis`
through an inline-argument aware wrapper (`probes/cold-start-plant/sd.py`: the lookup stubs
0x74AF-0x74BA and 0x7525-0x7530 take 4 inline bytes); a sampling probe
(`probes/cold-start-plant/probe_t4j1_cold.rs`, copied into `emulator/tests/` to run and removed
again) and its results as run (`probes/cold-start-plant/runs.txt`). No file under `emulator/` was
changed. RAM addresses follow `trace-3.md` section 17: R72 = 0x0180, R74 = 0x0280, R76 = 0x0380,
R78 = 0x0480, R7A = 0x0580, short offsets signed (so `[R74+9e]` is 0x021E).

The subject is the check "Boost B2" in `t4j1_desired_idle_is_the_roms`
(`emulator/tests/engine_t4j1.rs`): 5 s after a -7 °C start the engine ran 129 rpm above the ROM's
target of 1360 rpm and the check asked for at least 100; it now runs 89 above and the check asks
for 30.

## Summary

1. **Reproduced** (section 1). The test's line reads 1487 rpm at bb48a9f, 1421 at 4effc30, 1423 at
   b7a459f and 69cffbe, 1449 at ae9b449 and 3752246. 4effc30 (fuel by opening, the port film)
   moved it by -66 rpm; ae9b449 (the film's time constant in engine cycles) by +26. The ROM's
   target (0x015C = 85, Rc7 = 5) is the same in every run.
2. **What the film changed is the mixture that burns** (section 3). At the sample the ROM asks
   Lambse 0.695 in both plants. The old plant burned it at lambda 0.962 (the flat loss); the new
   one at 0.624, richer than asked, because the film is still returning the first seconds' fuel
   (Lambse 0.14 cranking, 0.37 to 0.57 in seconds 1 to 3). The plant's mixture term gives
   0.909 of best torque at 0.624 against 0.995 at 0.962: -8.7 % torque at the same air and spark.
3. **The ROM answers with spark and, slowly, air** (section 2). T4J1 holds its idle with a
   torque-ratio spark loop: 0x057C = (target - RPM) / target (0x28E8-0x293F, gain [0xEA80] =
   16384), spark = 0x0568 + fn 0xEF20(1 + 0x057C - 0x057E) (0x27E3-0x2840, used at 0x23DA). The
   idle air in these 5 s is open loop: fn 0xEA08(target) x table 0xE9CC(time since the start,
   ECT), plus a slow integrator (0x021C:0x021E) that has moved -49 of its ±1638 by 5 s on the new
   plant and -382 on the old. With 38 rpm less error the ROM gives 3.1° more advance and 3.6 %
   more valve; with the 2.6 % lower speed that makes up the 8.7 %.
4. **The margin itself is a plant float, not a ROM fact** (section 4). The engine sits above the
   target because the plant makes more torque than the ROM's cold air schedule expects: its
   friction has no temperature term, and its best-torque spark (36°) is 10° below the ROM's own
   cold reference (0x0568 = 46°), so the ROM's first 20° of retard cost the plant nothing. The
   surplus settles as a droop of about 0.23 % torque per rpm: 89 rpm is about 0.4 bar of friction.
   With the friction constant 0.2 bar higher the same run is 36 rpm below the target.
5. **The 5 s sample catches two opposite transients.** The old plant was coming down from the
   start flare (1548 rpm at 2 s, 1467 at 6 s); the new one touches the target at 2.5 s in its rich
   trough and climbs (1449 at 5 s, 1466 at 6 s, 1474 at 7.5 s). At 6 s the two read 1467 and
   1466.
6. **The new number rests on PLACEHOLDER film values and on the routine's `warmup 10`.** v and tau
   are PLACEHOLDER below 30 °C; held at other values the same run reads 1416 to 1491 rpm (margin
   56 to 131). At the natural warm-up rate the new plant reads 1487 rpm (margin 127).
7. **Verdict: (a) for the check, with a (b) rider on the value.** "At least N rpm above the
   target" encoded the old plant's lean after-start mixture and its surplus torque. The new value
   is the same droop on a different mixture, and the mixture's time course is not sourced. The
   check should assert what the ROM does (the open-loop air word, the integrator and valve off
   their limits, the spark loop's identity) and bound the engine inside the spark loop's band,
   not on one side of the target (section 5).
8. **The two other T4J1 changes** (section 6): no hidden problem found. One stale comment:
   `t4j1_full_load_mixture_is_its_wot_table` says the flat table reads lambda 1.037 with the film
   on; since ae9b449 it reads 1.011, inside the test's own 1.5 %.

## 1. The numbers, and which commit moved them (FACT, runs)

```
cd emulator && cargo test --test engine_t4j1 t4j1_desired_idle_is_the_roms -- --nocapture
```

| Commit | "cold start:" line | Check as written there |
|---|---|---|
| bb48a9f (main, before the cold-start plant) | Rc7 5, Dsd 85 (1360 rpm), engine 1487 rpm, idle air 0.71 | +100: passes |
| 4effc30 (fuel by opening, port film, starter) | 1421 rpm, idle air 0.72 | +100: fails |
| b7a459f (per-charge air, cam phase) | 1423 rpm, idle air 0.72 | +100: fails |
| 69cffbe (torque per cylinder; the check lowered to +30) | 1423 rpm, idle air 0.72 | +30: passes |
| ae9b449 to 3752246 (film tau in engine cycles) | 1449 rpm, idle air 0.73 | +30: passes |

The test's comment quotes 1489 rpm and 0.69 for the old plant; this machine reads 1487 and 0.71
at bb48a9f (the plant's floats differ by platform, as `engine_natural`'s hashes do). On 3752246
the film in seconds (`PROBE_FILM=secs`, the engine file's `fuel_film_ref_rpm` dropped) reads
1423 rpm, the number of 4effc30 to 69cffbe.

The probe samples the same start (`ambient -7`, `engine-temp -7`, `warmup 10`, `start`, then 5 s):

```
cp research/05-hardware-io/t4j1-definition/probes/cold-start-plant/probe_t4j1_cold.rs emulator/tests/
cd emulator && PROBE_WARMUP=10 cargo test --test probe_t4j1_cold probe_cold -- --nocapture
```

At t = 5.00 s (the test's moment; `runs.txt` holds every column and the time series):

| | bb48a9f | 3752246 | 3752246, tau in seconds |
|---|---|---|---|
| Engine rpm (Raa 0x00AA / 4) | 1487 (5944) | 1449 (5784) | 1423 |
| Rc7, 0x015C | 5, 85 | 5, 85 | 5, 85 |
| Error 0x014C = target - RPM, x 4 | -512 | -344 | -248 |
| ECT °C, Rad | 0.6, 17 | 0.9, 17 | 0.8, 17 |
| Lambse 0x02D8, pulse word 0x02D4 | 0.695, 448 | 0.695, 475 | 0.695, 487 |
| Lambda that burns (plant) | 0.962 | 0.624 | 0.591 |
| Idle-air word 0x014E, duty word Rbe, valve duty | 7174, 23209, 0.708 | 7506, 24063, 0.734 | 7350, 23668, 0.722 |
| Idle integrator 0x021E | -382 | -49 | -205 |
| Spark 0x0554 / 4 | 23.9° | 27.0° | 28.6° |
| 0x057C, 0x057E, 0x0562, 0x0568 | -3084, 2480, 3090, 5968 | -2072, 2212, 3442, 5904 | -1493, 2138, 3654, 5904 |
| Cylinder air kg/h, MAP ratio | 33.3, 0.243 | 34.5, 0.254 | 34.0, 0.255 |

## 2. What T4J1 commands in the first 5 s (FACT, code and run, unless marked)

### 2.1 The target

As the test's header gives it (0xA019-0xA06D, 0xA082-0xA090, 0xA0C9-0xA0E0, 0xA2B1-0xA2C8): the
neutral base [0xE74E] = 88, fn 0xDA5E(Rad) = 33 below Rad 70, and fn 0xE8F0(Rac) = 50 while Rc7 <
[0xE766] = 25; 171 / 2 = 85, 1360 rpm. 0x015C = 85 from the first sample to 12 s in every run.

### 2.2 Idle air: a table of time since the start and coolant, and a slow integrator

Listing 0xA14F-0xA7C9 (`sd.py ... a14f a7cc`).

- **Mode byte 0x015D** (0xA48D-0xA543): 0 off closed throttle; at closed throttle 1 (RPM control)
  when Raa is at or below the target + [0xE73C] = 2000 (500 rpm) and the earlier tests pass (the
  dashpot word R1c at or below [0xE772] = 0, road speed 0x0473 at or below [0xE740] = 10, byte
  0x0226 at or below [0xE784] = 12); else 0xFF or 2. Run: 0xFF from 0.4 to 0.8 s (the flare, to
  2047 rpm), 1 from 0.9 s on.
- **The demand R20** (0xA1E4-0xA239): fn 0xEA08(target byte; 132 at 78, 255 at 255: about 137 at
  85) x the cell of table 0xE9CC >> 2. Rows are byte 0x0139, seconds since underspeed cleared
  (Re1.2; timer table entry 0xD3A7), through fn 0xE872 (0, 2.5, 5, 10, 20 and 30 s); columns are
  Rad through fn 0xE886 (Rad -10, 0, 20, ..., 100). The first two columns read 173, 160, 160, 147,
  134, 122 and 147, 134, 124, 115, 109, 109 down the rows: the extra air fades over 30 s.
  This is the after-start air schedule. R3E.1 picks 0xE9CC and 0xEA08 always here ([0xE6F1] = 3,
  0xA158).
- **The kick 0x05B2** (0xA277-0xA2A9): fn 0xE8D0(word 0x0332) + [0xDE4C] = 72. Run: 475 at 0.3 s,
  falling to 72 by 4.4 s.
- **The feedback** (0xA544-0xA6C6). The proportional and derivative terms are fn 0xE5A6(0x014C)
  and fn 0xE58E(0x02C6 - 0x014C), stored to 0x02C8 and 0x02CA: both functions are flat 0 (bytes),
  both words 0 in every sample. The integrator is the 32-bit word 0x021C:0x021E (0xA55A-0xA610):
  each pass adds (filtered error 0x0148 / (4 x target)) x ([0x04E2] / gain) x R20, gain [0xE78C] =
  1536 with the engine above the target and [0xE78E] = 1280 below; limits [0xE730] = +1638 and
  [0xE732] = -1638; it holds when Rbe is at or above 0x7D70 with the engine low (0xA5A1) and
  when 0x0322 is at its floor [0xE736] with the engine high (0xA58E). 0x021E >> 1 is added to R20
  (0xA657, 0xA679). Run: about -35 counts a second at 90 rpm of error (new plant, 4 to 6 s), -49 at
  5 s; -382 at 5 s on the old plant, which had been further above the target for longer. The
  difference in 0x014E between the plants at 5 s (7506 - 7174 = 332) is that integrator
  (-49 - -382 = 333).
- **To the valve** (0xA6C3-0xA734, 0xA7C3): 0x014E = 2 x R20. 0x0322 = (0x014E - [0xE734] = 1638) x
  239 / BP byte 0x07E3; the cap at 0xA6E4 is [0xE736] = 0, which never applies (`jc` after a
  compare with 0). Rbe = fn 0xE894(0x0322) x the load multiplier, capped at 0x8000, to DUCE 0. Run
  at 5 s: 0x014E 7506, 0x0322 5843, Rbe 24063 = the curve between its points (5407, 22938) and
  (6676, 26214) (calc); the plant's valve duty 0.734 = 24063 / 32768.
- **Check of the sum at 5 s** (calc from the bytes): fn 0xEA08(85) about 137; row 2.0 (0x0139 =
  5), column 1.81 (Rad 17): 124 - 0.81 x 18 = 109.4; 137 x 109.4 / 4 = 3747, + 72 - 24 = 3795, x 2
  = 7590 against 0x014E = 7506 (1.1 %; the lookups round down).

So: **not clipped** (Rbe 24063 of 32768; the integrator at 3 % of its limit), **not in a held
after-start mode**, but open loop in effect: the air is the after-start table's, and the only
feedback acting on air in 5 s is an integrator worth under 1 % of the demand on the new plant and
5 % on the old.

### 2.3 Spark: a torque-ratio loop on the RPM error

Listing 0x23BD-0x2415 and 0x27CC-0x2A02 (`sd.py ... 23bd 2a03`).

- 0x23CC calls the spark routine 0x2593 (min of 0x055E, 0x056E and 0x055C to 0x055A, to 0x0560;
  `trace-1.md` section 1) and then 0x27E3. At 0x23DA, when the state byte 0x058C is not 0, the
  spark is **0x0562** in place of 0x0560. Run: 0x058C = 2 from 1.0 s on; 0x0554 x 32 follows 0x0562
  (27.0° against 3442 / 128 = 26.9°), while 0x0560 stays at the base spark 0x055C = 5919 (46.2°).
- **0x057C, the proportional term** (0x28E8-0x293F): (0x015C x 64 - Raa) x [0xEA80] x 2 / (0x015C x
  64), stored as it is in state 2. [0xEA80] = 16384, so 0x057C = 32768 x (target - RPM) / target.
  Run: -344 x 2 x 16384 / 5440 = -2072 (new plant, exact); -512 gives -3084 (old plant, exact).
- **0x057E** (0x2940-0x29FA): a second term subtracted, 2212 (0.068) at 5 s on the new plant, 2480
  on the old. Its rule is not traced further (UNKNOWN; section 7).
- **0x0562** (0x27EC-0x283C): R30 = 0x057A + 0x057C - 0x057E (0x057A = 0x8000 as run), clamped to 0
  .. 0x8000; 0x0562 = 0x0568 + fn 0xEF20(R30), floored at [0xEA82] = 0. fn 0xEF20 (signed Y, 1/128
  °): 1.0 gives 0, 0.99 -5°, 0.96 -10°, 0.92 -15°, 0.80 -25°, 0.72 -30°, 0.58 and below -40°. Run,
  new plant: 32768 - 2072 - 2212 = 28484 (0.869), -2461, 5904 - 2461 = 3443 against 3442. Old
  plant: 27204, -2878, 5968 - 2878 = 3090, exact.
- 0x0568 is the word `trace-1.md` section 4 reads as MBT (INFERENCE there: its difference from the
  spark in use indexes the torque-ratio curve 0xEF0E, whose inverse is 0xEF20). Run: 5904 (46.1°)
  at Rad 17; the cold adder 0xEEA6 is part of it (`trace-1.md`: +12.5° with ECT cold).

So the ROM holds the idle by trading torque for RPM error at a gain of 1: 1 % above the target
asks for 1 % less torque, as its own curve 0xEF20 counts torque. At the target it asks 1 - 0x057E,
about 0.93, which is 14° of retard from 0x0568.

### 2.4 Fuel: the open-loop table less the after-start table, by time

Listing 0x8960-0x8ABD (`sd.py ... 8950 8ac0`); `trace-2.md` names the tables.

- Open loop (Re2.4 set, 0x895D; Re2 = 0x10 in every sample). Lambse = (table 0xE174 cell x fn
  0xE00E(ACT) - table 0xE124 cell) x word 0x015A x [0xDDFC] = 256 (0x89B9-0x8A4D), to 0x02D8 and
  0x02DA (0x8AB9). Columns of both: fn 0xDB0E of ECT (the blend at 0x8C6D has weight [0xDDF1] = 0
  on ACT): Rad -15 is column 0, 120 column 9. Rows of 0xE174: load 0x0320 through fn 0xDB52. Rows
  of 0xE124: **Rc7, seconds since the start**, through fn 0xDAE0: 0 s row 0, 2 s row 1, 5 s row 2,
  30 s row 7.
- 0xE124 columns 1 and 2 (Rad 0 and 15), rows 0 to 7: 73, 50, 36, 22, 17, 9, 5, 0 and 73, 45, 27,
  10, 3, 0, 0, 0 (1/128 lambda). At -7 °C the after-start term is 0.57 lambda at the start, about
  0.37 at 2 s and 0.21 to 0.25 at 5 s.
- Run (Lambse): 0.141 while cranking (its law not traced here), 0.37 to 0.42 in second 1, 0.52 in
  second 2, 0.56 to 0.57 in second 3, 0.60 to 0.63 in second 4, 0.695 at Rc7 = 5 with Rad 17 (about
  (115 - 26) / 128; calc, the load row not pinned). With the natural warm-up rate Rad is 12 at 5 s
  and Lambse 0.656.
- The pulse follows: word 0x02D4 = 448 (old plant) and 475 (new) at 5 s for the same Lambse, the
  air per cycle being 6 % higher on the new plant.

The ROM's after-start enrichment falls with time, on a scale of seconds (half gone at 2 to 5 s in
these columns). INFERENCE: it is calibrated against the real ports' filling; it is the nearest
thing in the image to a statement of the film's time course at this temperature (section 7).

## 3. What the film changed in what burns, and by how much torque

### 3.1 The mixture (FACT, code and runs)

- Old plant (`engine.rs` at bb48a9f, 2215-2221): lambda = air / (fuel x burned x 14.64), burned = 1
  - 0.3 x cold, cold = (80 - ECT) / 87. At ECT 0.6 °C burned is 0.726: Lambse 0.695 burns at 0.957
  (run 0.962). The loss is algebraic in ECT: no memory of the fuel injected before.
- New plant (`engine.rs` 1204-1222, 2187-2235; `defs.rs` 1306-1312): each opening's grams go v to
  the next charge and 1 - v to the port film; the film flows out at film / tau (tau(T) x 1000 /
  rpm) and 1 - u of the outflow burns. Each cylinder's torque share is `mixture_efficiency` of its
  own charge (1 - 1.2 (lambda - 0.9)², and a straight line from 0.5 down to nothing at 0.3).
- At the sample (ECT 0.9 °C): v = 0.156 and tau = 1.96 s x 1000 / 1449 = 1.35 s, both between the
  PLACEHOLDER points at -7 and 0 °C and the first sourced point (v 0.25 at 16 °C; tau 0.87 s at
  30 °C); u = 0.22, sourced as an upper bound (S-DAR97). In steady state the film would burn 1 - (1
  - v) u = 0.81 of the fuel: lambda 0.86 for Lambse 0.695. It burns 0.624 because the film still
  holds the first seconds' fuel and is emptying faster than the ROM's Lambse rises.
- Time course on the new plant (run; t, burning lambda, Lambse, rpm): 0.8 s 0.359, 0.422, 1755;
  1.5 s 0.486, 0.516, 1202; 2.5 s 0.478, 0.570, 1358; 4.0 s 0.542, 0.625, 1426; 5.0 s 0.624, 0.695,
  1449; 6.0 s 0.712, 0.727, 1466; 7.5 s 0.819, 0.789, 1474; 12 s 0.967, 0.875, 1430. Old plant: 2 s
  0.769, 0.531, 1548; 5 s 0.962, 0.695, 1487; 6 s 0.998, 0.727, 1467; 12 s 1.159, 0.875, 1368.

So relative to before the charge at 5 s is **richer**: 0.624 against 0.962, for the same Lambse.

### 3.2 The torque (FACT, calc from the runs with the plant's own terms)

Combustion = 88 x air per cycle x f_spark x f_lambda (`engine.rs` 2435-2459); f_spark = 1 - ((adv -
mbt) / 40)², mbt = 25 + 15 (1 - MAP ratio) on this engine at idle.

| At 5 s | bb48a9f | 3752246 | Ratio |
|---|---|---|---|
| f_lambda | 0.995 (lambda 0.962) | 0.909 (lambda 0.624) | 0.913 |
| Air per cycle, g | 0.7465 (33.3 kg/h at 1487) | 0.7937 (34.5 kg/h at 1449) | 1.063 |
| f_spark | 0.903 (23.9°, mbt 36.4°) | 0.947 (27.0°, mbt 36.2°) | 1.049 |
| Combustion, N·m | 59.0 | 60.1 (the plant reads 60.2) | 1.018 |

The film takes 8.7 % of the torque. The ROM's spark loop gives back 4.9 % (3.1° more advance for
168 counts less error, section 2.3). The air per cycle gives 6.3 %: 3.6 % from the valve (the
integrator has taken less out, section 2.2) and 2.6 % from the lower speed at a choked valve. The
engine settles 38 rpm lower.

### 3.3 How much of that rests on the film's values (FACT, runs)

Each curve held at one value over the whole run, the test's moment (`PROBE_V`, `PROBE_TAU`,
`PROBE_U`; `runs.txt`):

| Run on 3752246 | rpm at 5 s | Margin | Burning lambda | Lambse |
|---|---|---|---|---|
| As the engine file | 1449 | +89 | 0.624 | 0.695 |
| tau in seconds (`PROBE_FILM=secs`) | 1423 | +63 | 0.591 | 0.695 |
| tau = 0.87 s (the 30 °C figure) | 1491 | +131 | 0.801 | 0.703 |
| tau = 6 s | 1457 | +97 | 0.683 | 0.695 |
| v = 0.25 (the 16 to 30 °C figure) | 1453 | +93 | 0.610 | 0.695 |
| v = 0.06 | 1416 | +56 | 0.512 | 0.633 (Rc7 = 4: a later catch) |
| u = 0 | 1184 | -176 | 0.464 | 0.680 |
| Natural warm-up (`PROBE_WARMUP=1`) | 1487 | +127 | 0.682 | 0.656 |
| Old plant, natural warm-up | 1515 | +155 | 0.935 | 0.656 |
| Old plant, `cold_fuel_loss` 0.15 | 1491 | +131 | 0.817 | 0.695 |
| Film removed as `start` returns (`PROBE_FILM=off`) | stalls | | | |

- The margin moves 56 to 131 rpm across film values none of which is sourced at this temperature.
  The old check's +100 lies inside that range.
- The routine's `warmup 10` matters to the new plant and did not to the old in the same way: the
  coolant gains 8 °C in the 5 s, so Rad goes 10 to 17, the ROM's tables move a column leaner
  (Lambse 0.695 against 0.656) and the film's own values shorten, while the film's content is
  still that of the cold first seconds. At the natural rate the new plant reads +127.
- With no film from the first running moment the engine stalls: Lambse 0.37 to 0.42 burned whole
  is below the plant's rich limit (0.3 to 0.5). The ROM's after-start fuel only works on a plant
  that keeps most of it out of the first charges, which is what section 2.4's table implies of
  the real engine (INFERENCE).

## 4. Why the engine is above the ROM's target at all

- **What Boost B2 established** (`emulator/docs/plans/boost-model.md`, B2's test list; the
  assertion's present form dates from e0382b8): nothing about the ROM. Its text calls the engine-rpm asserts "plant
  floats", names the cold-start margin "the thinnest, about 275 rpm over the target against the
  200 asserted", and says "the blower's drag at idle may close it; a move there is named with its
  old and new value and the reason, not a stop". `profile-trace.md` 14.6 reads the same miss as
  "the plant's cold idle, as ANY1". The check was a pin on the plant's surplus, moved once
  already (200 to 100) when the charged path replaced the divider.
- **The plant's friction has no temperature term** (FACT, `engine.rs` 2460: 0.97 + 0.15 x rpm /
  1000 + (1 - MAP ratio), bar). The ROM's air schedule adds air for a cold engine (section 2.2);
  the plant needs none of it.
- **The plant's best-torque spark does not move with coolant** (FACT, `engine.rs` 2435), and the
  ROM's reference does: 0x0568 = 46.1° here against the plant's 36.2°. The ROM's loop at the
  target sits at 46.1 - 14 = 32°, which is 0.989 of the plant's best; from 46° down to 26° the
  plant's torque first rises and then returns to where it began (0.94 of its best at both ends). Only past
  about 20° of retard, an RPM error of 6.8 % (1452 rpm), does the ROM's retard cost the plant
  torque. On the ROM's own curve the same 20° is 14 % (INFERENCE that the real engine's curve is
  nearer the ROM's: it is the calibration's statement, not a measurement).
- **The droop** (FACT, run): with the friction constant raised from 0.97 to 1.07 bar (loss +5 %)
  the same run reads 1427 rpm (-22): about 0.23 % torque per rpm. 89 rpm is then about 20 % of
  the loss, 0.4 bar. At 1.17 bar the run reads 1324 rpm at 5 s (36 below the target, Rc7 = 4, the
  spark at 38°); at 1.37 bar 1238.
- **The blower's drive** is 1.1 N·m of the 60 N·m loss at this idle (FACT, run). The "about 70
  rpm" the old comment gives it was the whole change from the divider to the charged path
  (breathing included); it is not re-derived here.

So the sign of the margin is the plant's (no cold friction, a warm-engine spark curve), and its
size is that surplus divided by the droop slope. Neither is traced to the engine. INFERENCE: on
the car the calibration's air and spark hold the target with the spark near 14° of retard; what
would confirm it is a logged cold start of this strategy.

## 5. Verdict and recommendation

**Verdict (a), with a (b) rider.**

- (a) The old expectation, "at least 100 rpm above the target 5 s after the start", encoded two
  artefacts of the old plant: a mixture that burned lean of the ROM's ask from the first second
  (lambda 0.6 to 0.96 while the ROM asked 0.42 to 0.70), so the engine made nearly best torque and
  was still falling from a 2000 rpm flare at 5 s; and a torque surplus at the ROM's cold air that
  comes from plant constants. The new plant burns what the film gives it, runs through a rich
  trough at 1 to 3 s where it meets the target, and is climbing at 5 s. Both plants read the same
  1466 rpm a second later.
- (b) The value the new plant reads at 5 s is not better founded than the old: it depends on v and
  tau below 30 °C (PLACEHOLDER) and on u (an upper bound), and moves 56 to 131 rpm with them. The
  lowered +30 is as untraced as the +100 was.
- Not (c): the ROM does nothing unexpected. Its target, air word, integrator and spark loop obey
  the listing to the count in both plants.

**Recommendation (not applied).** Do not restore +100 and do not keep +30 as a one-sided margin.
Rewrite the cold half of the check to assert the ROM's side exactly and the engine only inside the
band the ROM's loop defines:

1. Keep `(Rc7, 0x015C) == (5, 85)`.
2. The idle air is the ROM's after-start schedule and is off its limits: 0x015D == 1; |0x021E| <
   1638 and Rbe < 0x7D70; 0x02C8 == 0 and 0x02CA == 0; 0x014E / 2 within 2 % of fn 0xEA08(0x015C) x
   0xE9CC[fn 0xE872(0x0139), fn 0xE886(Rad)] / 4 + 0x05B2 + 0x021E / 2 computed from the image's
   bytes; the plant's valve duty within 0.01 of Rbe / 32768.
3. The spark is the torque-ratio loop's: 0x058C != 0; 0x057C == (0x015C x 64 - Raa) x 2 x [0xEA80] /
   (0x015C x 64) within a count; 0x0562 == 0x0568 + fn 0xEF20(0x8000 + 0x057C - 0x057E) within a
   count; 0x0554 x 32 within one pass of 0x0562.
4. The engine is inside that loop's band: 0x0562 strictly between 0x0568 - 5120 (the curve's
   floor, 40°) and 0x0568, i.e. the loop is neither saturated nor idle. Print the rpm and the
   burning lambda as plant floats; if a float pin is wanted, pin it two-sided as run (target -5 % ..
   +10 %) and name it a pin.
5. Optionally Lambse == (0xE174 cell - 0xE124 cell at Rc7 and ECT) / 128 from the bytes, so the
   after-start fuel is the ROM's.

The settling items are plant work, not test work, and are listed in section 7.

**Confidence.** High that the film's mixture is the cause of the move (the bisect, the tau switch
reproducing 1423, the old plant's own loss switch, and the torque arithmetic closing to 0.1 N·m).
High on the ROM's idle air and spark loop as described (bytes, and three identities exact to the
count on both plants). Medium that the margin's sign is the plant's missing cold friction and
spark reference: the friction switch shows the sensitivity, but no cold friction figure was
sourced. What would refute the conclusion: a run in which the film values are held at sourced
cold figures and the margin still depends on the sample moment by less than the old 100.

## 6. The two other T4J1 changes (checked, not traced)

```
cd emulator && PROBE_KEEP=1 cargo test --test probe_t4j1_cold probe_other -- --nocapture
```

- `t4j1_full_load_mixture_is_its_wot_table` turns the film off at `gear 1`. With the film left on
  at 3752246 the flat-table half reads lambda 1.011 for Lambse 1.000 at 5508 rpm (inside the test's
  1.5 %), the stock half 0.775 for 0.648 (inside its 25 %), and the 4000 rpm dyno point (which the
  test already runs with the film on) 0.655 for 0.648. The comment's "the flat table reads lambda
  1.037" is the film in seconds (before ae9b449) and is stale; the switch-off is no longer needed
  for the test to pass. No hidden problem: the film dumped at the switch-off (`None` empties it
  into the next charges) is many seconds before the reading.
- `t4j1_fuel_asked_is_fuel_delivered` turns the film off after the 20 °C start and waits 3 s per
  point. With the film on the same points read 5 to 8 % lean of Lambse once settled (1000 rpm:
  1.075; 2500 rpm: 1.079; 3500 rpm: 1.054 and still settling at 3 s), which is the model's steady
  unburned share (1 - v) u = 0.75 x 0.11 at 20 °C, the successor of the `cold_fuel_loss` the old
  test also zeroed. The test still checks the injector model and nothing else, as before. No
  hidden problem found. Not checked: whether an open-loop engine 8 % lean of its ask at 20 °C is
  what the ROM's closed-loop and adaptive tables then expect (section 7).

## 7. Still open

1. **Film v and tau below 30 °C are PLACEHOLDER** and set the first seconds' mixture (section
   3.3). The ROM's own after-start table 0xE124 (by Rc7 and ECT) and the after-start air table
   0xE9CC (by 0x0139 and ECT) state the calibration's time course; whether they bound tau
   (for example: the burning lambda should stay inside a band while 0xE124 decays) is not worked
   out. Evidence that would settle it: Shayler, Davies and Scarisbrick SAE 971656 (film-sources.md
   3c), or a logged cold start with a wide-band sensor.
2. **The plant's friction has no coolant term and its best-torque spark no coolant term**
   (section 4). Either would move every cold idle on every strategy. Evidence: a cold FMEP source;
   the ROM's 0x0568 path (0xEE82 + 0xEEA6, `trace-1.md` section 4) as the calibration's MBT by ECT.
3. **0x057E and the state byte 0x058C** (0x2841-0x28E7, 0x2940-0x29FA) are read here only as run
   (0.068 and 2). Their rules, and 0x057A (0x8000 as run, from 0x2940-0x296E), are not traced.
4. **T4J1's own transient-fuel block** (0x9603-0x9736 with 0x6AE6-0x6BED: fn 0xE2FE of ECT, fn
   0xE2DE of load, tables 0xE38E to 0xE47E by Rc7 through fn 0xDAE0; outputs 0x059C to 0x05AE) is
   not traced. 0x9686 clears it at idle (mode 0x015D above 0 and Raa less than [0xDE10] = 200 above
   the target). If it is the module's wall-film compensation it is a second statement of the film
   the ROM expects (UNKNOWN).
5. **The cranking Lambse (0.141) and the first second's fuel** are read as run, not traced.
6. **The routine's `warmup 10`** warms the coolant ten times faster than the film's contents age.
   Whether the cold-start routine should sample its fast idle at the natural rate is a routine
   question, not decided here.
7. **The 20 °C open-loop mixture 8 % lean of the ask** with the film on (section 6): its effect on
   T4J1's loop closing and adaptive cells is not looked at.
8. The old comment's "the blower's drag takes about 70 rpm" is not re-derived (section 4).
