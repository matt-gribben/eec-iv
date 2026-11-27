# FTE1 (CDAN4-1ade4466): three checks that moved with the cold-start plant, traced (V4-R)

Research with runs, 2026-11-27, branch `eecv-v4` at 3752246 ("after"), against bb48a9f ("before", the
plant with `cold_fuel_loss` and the fixed 200 rpm crank). Labels: FACT = code bytes or a run;
INFERENCE = reasoned (with what would confirm it); UNKNOWN = not found. Addresses are `bank:addr`; image
`research/09-calibrations/CDAN4-1ade4466/roms/FTE1.BIN`. Tools: `eec-dis` as built from 3752246
(`emulator/target/debug/eec-dis <image> 1:7682 95`); the probe `tools/fte1_plant_probe.rs` (four
tests driven through `eec_emu::session`, copied into `emulator/tests/` to run and removed again;
its header gives the environment switches) and `tools/fte1_limit_cycle.py` (figures from a `swing`
trace). The "before" numbers come from a separate worktree at bb48a9f with the same probe. The plant
switches used: `VARIANT=nofilm` (`cfg.fuel_film = None`), `VARIANT=seconds` (`fuel_film.ref_rpm =
None`, the film's tau in seconds: the plant as it was before ae9b449; the only code change of ae9b449
is the rpm argument of `FuelFilm::at`, so this was not rebuilt as a commit), and for the spark test
the plant's coolant and air temperature held. No file under `emulator/` was changed. Reading aids are
those of `fte1-idle-air-v4r.md`. **Rule for the recommendations (owner, 2026-11-27):** a recommended
test or fix does not change the module's calibration or memory and does not hold plant inputs at
values a real engine would not have; such runs appear here as diagnostics only, and are marked.
Section 3.3 was reworked under it; sections 1 and 2 were checked against it (1.6, 2.4). Base registers as `rom-evidence-v4r.md` section 7 (Rd4 = 0x0280,
Re2 = 0x1080, Re8 = 0x1380, Ree = 0x1680; short displacements are signed; word R8D is 0x018C).

## Summary

1. **Exhaust swing: the test never measured the limit cycle.** Its 10 s window ends as the loop
   closes. FTE1 closes its loop when the one-second counter R7C reaches 27 (8:57C0 -> 8:30B1, bytes
   1:25A8...), and R7C counts whole seconds of module time since reset, not time since the start
   (1:C4A4, run). Before, the module left crank 0.68 s after reset, the loop closed at 27.06 s and the
   window (17.50-27.50 s) caught the first 0.44 s of the limit cycle: 0.019-0.021. Now the module
   leaves crank at 1.01 s, just after the 1 s tick, the loop closes at 28.02 s and the window
   (17.93-27.93 s) holds open loop only: 0.004. Measured after the loop closes, the exhaust swing is
   0.046 before and 0.038 now, and the catalyst comparison holds (post 0.0032 against 0.0325).
   Verdict (a), for the test window, not for the old plant.
2. **The film does damp the limit cycle, by the amount first-order arithmetic gives, and FTE1's own
   compensation does not act on it.** The module's transient fuel (1:7682-1:779D) takes the air
   charge, coolant and rpm only; LAMBSE is not an input, so in steady closed loop it adds 0.44 % to
   about 1 pulse in 40 (run). The plant's film (v 0.47, tau 0.285 s at 2000 rpm) passes 0.66 of a
   1.09 s cycle: LAMBSE swings 0.057, the exhaust 0.038.
3. **FTE1 holds its own film time constant in seconds, the same at every speed** (new; FACT, code
   and run): word 0x0272 is the time constant in 1/256 s, 0.355 s filling and 0.328 s emptying at
   90 C from 700 to 4000 rpm. The plant's `fuel_film_ref_rpm` (tau x 1000 / rpm) agrees with it near
   2000 rpm and not elsewhere.
4. **Slower 90 C start: "before" is the film in seconds (ae9b449 moved it), and the plant term that
   holds it back is `fuel_film_ref_rpm` applied at cranking speed.** At 205 rpm the warm tau becomes
   2.8 s, the film laid by the single hot crank batch (27 mg a port, lambda 0.90 supplied) hardly
   drains, and the first charges burn the vapour share alone: lambda 1.79 and 1.67 (no fire, past the
   plant's 1.6 limit), then 1.57-1.26 (weak). With tau 0.57 s they are 1.68, 1.45, 1.30, 1.18...
   Verdict (b): the scaling is unsourced below 1000 rpm (the engine file says so).
5. **Base spark: the table is followed exactly; the bracket was 0.275 off before as well.** What
   drifts is two adders on the plant's temperatures: table 1:3BEE x function 1:3B5F of the air
   temperature byte R7A, and table 1:3BD0 x function 1:3B51 of the coolant byte R79. They move in
   quarter-degree steps and not in a straight line, because the test brackets 7 s after a hot-soak
   restart with the intake air at coolant temperature. The later catch only shifts one step by one
   0.2 s sample (0.05 degree in the mean). Verdict (a): run the bracket as a dyno operator would, on
   the rollers with road-speed cooling and after the temperatures settle (180 s): the bracket is
   then 2.000 with every sample constant, and 0.3 holds with one quarter-degree step to spare.

## 1. `downstream_sensors_follow_the_catalyst` (emulator/tests/eec_v_plant.rs:324)

### 1.1 What the test measures (FACT, test code and run)

Routine `ambient 20 / warmup 1 / engine-temp 88 / hold 2000 / start / wait 3 / throttle 15 / wait 4`,
then 10 s, then 200 samples 0.05 s apart of `lambda_exh[0]` and `lambda_post[0]`; it asserts
`post_swing < 0.5 * exh_swing`. The post-catalyst lambda is the exhaust lambda through a first-order
lag of `ego_post_tau_s` = 2.0 s (ledger line 265; engine.rs 2405-2411), which passes 0.09 of a 1.09 s
cycle and all of a slow drift. So the check holds only if the window contains the limit cycle.

| Tree | Exhaust swing in the test window | Post swing | Loop closes at (window time) | Result |
|---|---|---|---|---|
| bb48a9f | 0.0209 (0.9900-1.0109) | 0.0057 | 9.560 s | pass |
| 3752246, `VARIANT=seconds` | 0.0194 | 0.0067 | 9.235 s | pass |
| 3752246, `VARIANT=nofilm` | 0.0342 | 0.0065 | 9.345 s | pass |
| 3752246 | 0.0042 (0.9921-0.9962) | 0.0047 | 10.090 s | **fail** |

```
cd emulator && cargo test --test eec_v_plant downstream_sensors      # post 0.00469 against 0.00418
SECS=10 DT=0.05 cargo test --test fte1_plant_probe swing -- --nocapture   # the same window, logged
SECS=30 PEEKS="7c 78 a8" cargo test --test fte1_plant_probe swing -- --nocapture > swing30.txt
python3 -I ../research/05-hardware-io/boards/eec-v/tools/fte1_limit_cycle.py swing30.txt
```

The source byte 0x13E6 (fte1-cold-start-v4r.md section 1.3) reads 4 (open loop, LAMBSE 0x8000) through
the window until the times above, then 0. The 0.019 "before" is the first 0.44 s of closed loop; the
0.004 "after" is the open-loop drift of the mixture as the plant warms (0.992 to 0.996 over 10 s).

### 1.2 Why the loop closes when it does (FACT, code and run)

- Closed loop needs Ra8 bit 2 (8:500D `jnb B2,Ra8,5050`). 8:57A6-8:57CF sets it by one of two routes:
  word 0x14E2 above 0x3E80 with 0x1682 past function 1:56C6, or 8:30B1 on the bytes at Rf4 + 4
  (1:25A8): R7C at or above 27 with R78 at or above 0x5A. Run: 0x14E2 reads 0x174D-0x1850 (below
  0x3E80), R78 reads 0x5F, and Ra8 bit 2 sets on the pass R7C becomes 0x1B (27). The second route
  decides it; 0x1682 reads 210-216 (26.25-27.0 s) at that moment, so 1:56C6 is not what closes it.
- R7C is a copy of byte 0x1725 (1:C4A4 `ldb R7c,[R0+1725]`, at the end of the timer service
  1:C421-1:C4A9), cleared while R9b bit 7 (crank) is set (1:C4B0-1:C4C3, with 0x1682 at 1:C4BC).
  Run (`writers`, `WATCH="7c 7d"`; and `keystart` with `PEEKS="7c 1725"`): it steps once a second at
  module times 2.035, 3.015, 4.025, ..., 18.015, 19.043 s: whole seconds since reset in every
  variant, whenever the module left crank. The service's time-base code was not read (UNKNOWN which
  prescaler); the run is the evidence.
- So the loop closes on the 27th whole-second tick after the module leaves crank: 26 to 27 s after
  it, by where the exit falls between two ticks.

| Tree | Module leaves crank (0x1682 starts), s since reset | 27th tick | Test window, s since reset | Closing in the window |
|---|---|---|---|---|
| bb48a9f | 0.684 | 27.05 | 17.50-27.50 | 9.56 s |
| 3752246 `nofilm` | 0.786 | 27.03 | 17.69-27.69 | 9.345 s |
| 3752246 `seconds` | 0.884 | 27.01 | 17.79-27.79 | 9.235 s |
| 3752246 | 1.010 | 28.02 | 17.93-27.93 | 10.09 s |

```
SECS=1.2 DT=0.001 PEEKS="7c 9b" cargo test --test fte1_plant_probe swing -- --nocapture   # ticks, 0x1682
SKIP=8.5 SECS=2 DT=0.02 PEEKS="82 95 a8 93 7c 78 w14e2" cargo test --test fte1_plant_probe swing -- --nocapture
SKIP=2 STEPS=600000 WATCH="7c 7d 78" cargo test --test fte1_plant_probe writers -- --nocapture
```

The exit moved 0.33 s (section 2: the same slower catch), crossed the 1 s tick, and that moved the
closing by a whole second while the window moved 0.43 s. With the film in seconds the exit is at
0.88 s and the test passes; that is why ae9b449 is the commit that broke it.

### 1.3 The limit cycle itself (FACT, runs from 4 s after the loop closes to 30 s; code sites)

| | bb48a9f | 3752246 | `seconds` | `nofilm` |
|---|---|---|---|---|
| LAMBSE swing (0x1322 / 32768) | 0.0437 | 0.0570 | 0.0547 | 0.0478 |
| Exhaust lambda swing | 0.0460 | 0.0376 | 0.0300 | 0.0511 |
| Exhaust / LAMBSE | 1.05 | 0.66 | 0.55 | 1.07 |
| Post-catalyst swing | 0.0034 | 0.0038 | 0.0027 | 0.0041 |
| Period (rich-flag switches, R(0xCD) bit 7) | 0.83 s | 1.09 s | 1.02 s | 0.88 s |
| Jump back at rich -> lean | 836 counts (0.0255) | 972 (0.0297) | 967 | 872 |
| Pulse width swing (injector 1) | 6.1 % | 7.0 % | 6.5 % | 6.3 % |
| Mean exhaust lambda | 0.993 | 0.995 | 0.996 | 0.993 |

Shape (run, 3752246): one step of 144-159 counts every 60-65 ms (about 0.072 lambda/s) in the
direction byte 0x0452's sense (0x01 lean-going while the sensor reads rich, 0xFF rich-going); at
rich -> lean one jump of -972 counts; at lean -> rich +13 only. The per-bank counter 0x034E counts
PIPs since the switch (8 a step, 133 a second) and is capped by byte 0x1338 (0x5C lean-going, 0x27
rich-going); the jump routine is 8:5982-8:5A62, the ramp 8:5A63-8:5B7A, limits 0x599A..0xA666 at
8:5BA1, the result word 0x08B8 + 2 x bank. The one-sided jump goes with the rear trim 0x049A =
0xFFBB (negative: 8:58A6 sets R2d bit 0, and 8:59F2-8:5A0E adds the trim term R2e on one direction
only). The jump and ramp calibration behind the inline-argument lookups at 8:5A04, 8:5A10, 8:5A48
and 8:5AC5 was not decoded (UNKNOWN which scalars; the figures above are runs).

### 1.4 FTE1's transient fuel in closed loop (FACT, code 1:7682-1:779D, 8:6620-8:6721, and run)

Called once per PIP from the HSI0 handler (1:6E68 `call 7682`; run: word 0x025A written 7.6 ms apart
at 2000 rpm), while R99 bit 2 is set (1:7683; run: R99 = 0x34).

| Step | Bytes | What |
|---|---|---|
| Corrected equilibrium | 1:7688-1:76C7 | 0x0264:0x0266 = equilibrium 0x0260:0x0262 + (air charge [Re2+2C] = **0x10AC** - its value when the equilibrium was made, 0x0268) x gain 0x0270 |
| Difference | 1:76CB-1:76F8 | corrected equilibrium - film (0x025C:0x025E; low word first). No borrow (film below it): filling, constants 0x0274 and 0x026C. Borrow: emptying, R4e bit 0, constants 0x0276 and 0x026E. The pair in use is copied to 0x0272 and 0x026A |
| Step | 1:76FC-1:7718 | R4c = (difference >> 8) / [0x0272], at most 0x7FFF; signed copy to 0x025A |
| Fuel term | 1:771E-1:775C | 0x0256:0x0258 = +-(R4c x [0x026A]) << 4; the dead band it is compared with is the immediate 0 (1:7733-1:7739). 1:77A5 adds it to the fuel mass |
| Film update | 1:7760-1:7799 | film +-= R4c x ((0xB2F5 x PIP period word R8D) >> 17) |
| Background | 8:6636-8:66BB | first pass (Ra9 bit 7 clear) film = equilibrium; 8:66BD-8:6721 makes the equilibrium (8:676C), stores the air charge in 0x0268, and looks up the constants: 0x0276 / 0x026E from tables Rf4 + 0x7D6 and + 0x736 (1:2D7A, 1:2CDA), 0x0274 / 0x026C from Rf4 + 0x786 and + 0x6E6 (1:2D2A, 1:2C8A), each through 8:6722 with the coolant and rpm |

- **Its inputs are the air charge, the coolant and the rpm. LAMBSE and the pulse width are not
  among them** (FACT, code). It compensates changes of load, not the closed-loop modulation.
- Run, steady closed loop at 2000 rpm: film 0x0014:0x06CD against equilibrium 0x0014:0x5039...0x63DD
  (the corrected word moves with the air charge's noise); R4c is 1 on 2.2-2.9 % of 5 ms samples and
  0 otherwise; the fuel term is then 15712-16192 against a fuel mass of 2279 x 1620 = 3.69e6: 0.44 %.
  One step moves the film by 491 (0xD119 -> 0xD304 at 1:7795; 1406 x 0xB2F5 / 2^17 = 491.5).
- **The time constant** (FACT, arithmetic on the bytes above, with R8D = 0x018C = 1406 ticks at
  2000 rpm, run): per event the film moves by difference x period x 0.3496 / (256 x [0x0272]); events
  come 187500 / period a second; so the rate is difference x 256.0 / [0x0272] per second and
  **[0x0272] is the film's time constant in 1/256 s**. The fuel-term constants 0x026A-0x026E scale
  with the PIP period (0x0C82 at 700 rpm to 0x0228 at 4000), as a rate in time needs.
- That 1:2D7A / 1:2CDA are the emptying pair and 1:2D2A / 1:2C8A the filling pair is the reverse of
  fte1-cold-start-v4r.md section 2.2 item 3. FACT here by 1:76D6-1:76F0 and by run: the positive
  fuel term (fuel added, film filling) goes with [0x0272] = [0x0274].

Run, word 0x0274 (filling) and 0x0276 (emptying), 7 s after the start, hold with `RPM`, `THR`, `ECT_C`:

| Coolant C (15 %, 1500 rpm) | -23 | -14 | -1 | 5 | 25 | 44 | 64 | 84 | 97 |
|---|---|---|---|---|---|---|---|---|---|
| Filling, s | 0.047 | 0.070 | 0.109 | 0.129 | 0.215 | 0.289 | 0.328 | 0.352 | 0.355 |
| Emptying, s | 0.430 | 0.430 | 0.422 | 0.422 | 0.379 | 0.328 | 0.328 | 0.328 | 0.328 |

| rpm (90-95 C; 15 % and 40 % throttle, loads 0.15-0.56) | 700 | 1000 | 1500 | 2000 | 3000 | 4000 |
|---|---|---|---|---|---|---|
| Filling, 1/256 s | 0x5A | 0x5A / 0x5B | 0x5B | 0x5B | 0x5B | 0x5B |
| Emptying, 1/256 s | 0x54 | 0x54 | 0x54 | 0x54 | 0x54 | 0x54 |

```
for r in 700 1000 1500 2000 3000 4000; do RPM=$r THR=15 SECS=0.02 DT=0.01 \
  PEEKS="w272 w274 w276 w26a w26c w26e w270" cargo test --test fte1_plant_probe swing -- --nocapture; done
ECT_C=-30 RPM=1500 SECS=0.02 DT=0.01 PEEKS="w272 w274 w276" cargo test --test fte1_plant_probe swing -- --nocapture
```

### 1.5 What the plant's warm film does to the pulse train (FACT, engine.rs 1204-1230 and run)

Each pulse puts v = 0.47 of its fuel in the next charge and 0.53 on the wall; the wall drains with
tau = 0.57 s x 1000 / 2000 = 0.285 s (0.57 s with `seconds`). For a modulation of period P the charge
follows the pulse by H = v + (1 - v) / (1 + j 2 pi tau / P): |H| = 0.66 at P = 1.09 s and tau 0.285 s
(run: 0.0376 / 0.0570 = 0.66); 0.53 at P = 1.02 s and tau 0.57 s (run: 0.55). The film's lag also
lengthens the cycle (0.83 -> 1.09 s) and so the LAMBSE travel (0.044 -> 0.057). The mean stays 0.995.

### 1.6 Verdict: (a), with the owner's guess half right

- The 0.019 was an artefact of the window, on the old plant too: the first 0.44 s of closed loop.
  The 0.004 is open loop. Neither is the limit cycle. The four alternatives of the brief: the film
  and compensation are not "meant to give 0.019"; the compensation runs and by design does nothing
  here (1.4); the warm film at 2000 rpm (0.285 s) is close to the module's own 0.33-0.36 s, not too
  large or slow at this point; the 0.019 was an artefact of the test.
- The film does shrink the true exhaust swing, 0.046 to 0.038, as the arithmetic of 1.5 gives.
- Against the owner's rule: the recommendation only reads RAM (the source bytes, as a datalogger
  would) and waits longer; no calibration or memory is changed and no plant input is held. The
  `nofilm` and `seconds` runs are plant diagnostics, not proposals.
- **Recommendation:** rewrite the test to sample after the loop closes: run until the source bytes
  0x13E6 and 0x13E7 read 0 (test data, as the file's other FTE1 addresses), let 4 s pass, then take
  the same 200 samples, and assert the bytes stay 0 through the window so it cannot straddle again.
  Run 5 s later than now, as the test samples it: exhaust 0.0325, post 0.0032 on 3752246 (bb48a9f:
  0.0437, 0.0036); `post < 0.5 x exhaust` holds with a factor of five to spare.
  `SKIP=5 SECS=10 DT=0.05 cargo test --test fte1_plant_probe swing -- --nocapture`.
- Confidence: high (every step is a run or bytes). It would be refuted by a run in which the source
  byte is 0 inside the present window on 3752246.

## 2. The 90 C free key start (`fte1_key_start`, emulator/tests/eec_v_plant.rs:439)

### 2.1 Numbers, and what "before" is (FACT, runs)

| Plant | First combustion | Crank -> Run (the "catch") | rpm at 1.0 s | Module leaves crank (R9b bit 7) | rpm at 3 s |
|---|---|---|---|---|---|
| bb48a9f (catch rule: 0.5 s, any injector, any spark) | n/a | 0.500 s | 607 | 0.765 s | 843 |
| 3752246 `nofilm` | 0.470 s | 0.690 s | 728 | 0.975 s | 843 |
| 3752246 `seconds` (= before ae9b449) | 0.545 s | **0.780 s** | **576** | 1.045 s | 840 |
| 3752246 | 0.620 s | **0.905 s** | **312** | 1.225 s | 835 |

```
VARIANT=seconds TEMP=90 SECS=3 DT=0.005 PEEKS="w132e w1364 w1326 w182" \
  cargo test --test fte1_plant_probe keystart -- --nocapture     # also VARIANT= and VARIANT=nofilm
```

The roadmap's "0.78 s, 576 rpm" is the cold-start plant with the film in seconds (4effc30..a4d2afd);
ae9b449 moved it to 0.905 s and 312 rpm. bb48a9f is not comparable: its plant declared Run 0.5 s into
the crank without asking the mixture.

### 2.2 What the ROM injects hot (FACT, run; the law is fte1-cold-start-v4r.md section 2.1)

One batch of all eight injectors, 11.65 ms each, closing 0.44 s after the key at 205 rpm: 26.8 mg a
port against 0.33-0.38 g of air, lambda 0.90 supplied. The next batch closes at 0.93-0.98 s (one
batch per 8 PIPs, an engine cycle; INFERENCE from the two times). Nothing is injected between. The
run law that follows asks for lambda 0.86 at 90 C (cold-start note section 2.2 item 1): crank and
run fuel meet when hot, so the calibration expects nearly all of a hot crank pulse in the charge
(INFERENCE; the module's own equilibrium film is at its smallest hot, table 1:2C3A).

### 2.3 What the film does with it (FACT, run with the ports logged)

After the batch each port holds 12.7 mg as vapour for its next charge and 14.1 mg as film (v = 0.47,
held from 80 C up). The cylinders draw in firing order about 80 ms apart; each charge is the vapour
plus what the film gave up since the batch.

| Charge (port) | 1 | 3 | 7 | 2 | 6 | 5 | 4 | 8 |
|---|---|---|---|---|---|---|---|---|
| Drawn at, s (3752246) | 0.47 | 0.55 | 0.63 | 0.69 | 0.77 | 0.83 | 0.89 | 0.95 |
| Lambda, 3752246 (tau 2.78 s at 205 rpm) | 1.79 | 1.67 | 1.57 | 1.51 | 1.44 | 1.37 | 1.31 | 1.26 |
| Lambda, `seconds` (tau 0.57 s) | 1.68 | 1.45 | 1.30 | 1.18 | 1.09 | 1.02 | 0.95 | 0.89 |

(Lambda from the charge's vapour and the air per draw at that moment, +-0.02.) The plant's
`mixture_efficiency` (engine.rs 1265) gives nothing past lambda 1.6 and 1 - 1.2 (lambda - 0.9)^2
inside it. So on 3752246 the first two charges do not fire, the third gives 5.6 N*m, and the engine
passes the starter's free speed (255 rpm) at 0.905 s, on 58 N*m; with the film in seconds only the
first misses, the second fires, and it reaches the same 56-58 N*m and 255 rpm at 0.78 s. Film left at 0.95 s:
11.6 mg of 14.1 (3752246) against 6.1 mg (`seconds`).

The term: `FuelFilm::at` (defs.rs 1307) multiplies tau(T) by `fuel_film_ref_rpm` / rpm at every
speed. At 205 rpm that is 0.57 x 4.9 = 2.78 s; the 0.6 s cycle of cranking then drains 19 % of the
film, where 0.57 s drains 65 %. The engine file's own source line calls this "applied at every
speed, below 1000 rpm and above 3000 rpm too (unsourced)".

### 2.4 Verdict: (b), a plant term on an unsourced extrapolation

- 0.91 s is not implausible in itself for a hot start (first fire in the first cycle, off the starter
  inside two), and nothing measured was found to say 0.78 or 0.91. But the 0.13 s is entirely the
  1 / rpm stretch of tau at cranking speed, outside the 1000-3000 rpm the source covers; and this
  ROM's own film model keeps its time constant in seconds at every speed (section 1.4: 0.33-0.36 s
  from 700 to 4000 rpm), which is evidence against the stretch on this engine.
- Second, smaller question the trace raised: v = 0.47 for a hot crank shot makes the first charge
  lambda 1.7-1.8 in both variants, where the ROM supplies 0.90 and follows with 0.86 run fuel.
  v above 80 C is held from Colechin's steady 1000 rpm, 0.79 bar reading (engine file src); a first
  shot at cranking speed onto a 90 C port is outside it (INFERENCE that the ROM's law argues for a
  larger hot v; a measured first-cycle fuel fraction, hot, would settle it).
- **Recommendation (not applied):** do not lengthen tau below the reference speed (tau(T) x
  ref / max(rpm, ref)), which gives the `seconds` row above exactly while the engine is below
  1000 rpm (0.78 s, 576 rpm) and leaves the 1000 rpm and above behaviour of ae9b449 (the T4J1
  tip-out, the 5500 rpm film) as it is; or re-derive the speed law from the ROMs' own film models
  (FTE1: constant seconds), which would also change the high-speed side and needs the T4J1 and ANY1
  cases re-run. Until one is done the 90 C figures are the placeholder's, and should be labelled so
  where they are pinned.
- Against the owner's rule: this is a change to the plant's physics (the speed law of an engine-file
  curve), not to the module or to a held input.
- What would settle it: a cranking-speed film or first-cycle measurement (Shayler / Curtis SAE
  961186, already listed open in the cold-start note); the same read of [0x0272]-like constants in
  A9L's and VET1's transient fuel.
- Confidence: mechanism high (ports logged, toggles reproduce both published numbers); verdict
  medium (no measurement of a real hot start; the ROM evidence is this module's model of its engine).

## 3. `fte1_spark_follows_its_base_table` (emulator/tests/eec_v_plant.rs:74)

### 3.1 Numbers (FACT, runs: the test's bracket, means of its five samples)

| Plant | 32 counts | 36 | 32 | Bracket (2 expected) |
|---|---|---|---|---|
| bb48a9f | 10.70 | 12.95 | 11.75 | 1.725 |
| 3752246 `seconds`, `nofilm` | 10.80 | 13.00 | 11.75 | 1.725 |
| 3752246 | 10.90 | 13.00 | 11.75 | 1.675 |
| *Diagnostic:* 3752246, plant coolant held | 10.90 | 13.50 | 12.25 | 1.925 |
| *Diagnostic:* 3752246, plant air temperature held | 10.25 | 11.75 | 9.75 | 1.750 |
| *Diagnostic:* 3752246, both held | 10.25 | 12.25 | 10.25 | **2.000** |
| *Diagnostic:* 3752246, tables 1:3BD0 and 1:3BEE zeroed (60 bytes) | 16.00 | 18.00 | 16.00 | **2.000** (all 150 samples exact) |

The four diagnostic rows prove which terms drift and nothing more: holding the plant's
temperatures frozen from one step to the next, and writing zeros over two calibration tables, are
not things that happen to a module in use, and neither is proposed as the test (section 3.3).

```
PEEKS="w17c w139a 79 7a w135a w1682" cargo test --test fte1_plant_probe spark -- --nocapture
HOLD_ECT=1 HOLD_ACT=1 DT=0.02 cargo test --test fte1_plant_probe spark -- --nocapture
ZERO=1 cargo test --test fte1_plant_probe spark -- --nocapture
```

The bracket was 0.275 from 2 on bb48a9f, 0.025 inside the 0.3 tolerance; ae9b449 moved it 0.05.

### 3.2 The terms that drift (FACT, code 1:CC8D-1:CD90 and bytes; rom-evidence-v4r.md section 7 names the chain)

Word 0x139A (1/128 degree) = table 1:3B6D x 64 plus, in order (inline arguments: function offset
with Rf8 in the top bits, then the input address):

| Site | Table (6 columns, via 1:D051 / 1:D06B, inputs 0x13C8, 0x13C6 / 0x13C7) | Multiplier | Input | In this run |
|---|---|---|---|---|
| 1:CCCE-1:CCEA | 1:3C2A | function 1:3B43 (`1f 82 d2 16`) | byte 0x16D2 | function all 0: nothing |
| 1:CCED-1:CD04 | 1:3C0C | function 1:3B2F (`0b 82 5b 13`) x byte 0x147C | 0x135B | not separated; constant with both temperatures held |
| 1:CD07-1:CD23 | **1:3BD0** | function **1:3B51** (`2d 82 79 00`) | **R79**, coolant byte, 2 F a count | pairs (127, -10) (100, 0) (90, 5) (75, 8): zero at 200 F, changing sign there |
| 1:CD26-1:CD42 | **1:3BEE** | function **1:3B5F** (`3b 82 7a 00`) | **R7A**, air temperature byte | pairs (127, -77) (80, -15) (65, 0) (40, 0): a retard above 130 F, steeper above 160 F |
| 1:CD45-1:CD53 | none | function 1:3B3B (`17 82 55 08`) | byte 0x0855 | function all 0: nothing |

Run (3752246): 0x139A reads 0x0524 with the table at 32 counts (0x0800): the adders are -5.7
degrees at the start of the test and -3.6 at 15 s. During the test the plant's coolant goes 91.1 to
97.6 C (R79 0x62 -> 0x67, through 200 F at about 4 s) and its intake air 80.6 to 68.9 C (R7A 0x58 ->
0x4E, through 160 F at about 10.5 s): the engine warming at 3000 rpm and 60 % throttle, and the heat-
soaked intake (`soaked_air_c`, engine.rs 786, a 60 s state) cooling with the air flow. The air term
alone lifts the spark 1.35 degrees in the first 6 s and 1.05 in the next 6; the coolant term alone
takes off 0.5 between 3 and 6 s (as R79 passes 100), holds to 9 s, and has taken off 1.25 by 15 s. Each has a kink inside the
bracket and both move in quarter-degree steps of the commanded word, so the straight line through
the two 32-count holds misses by 0.25-0.3.

Why 0.05 more now: one R7A step (0x57 -> 0x56, plant air 78.6 C) lifts 0x139A from 0x0544 to 0x0584
(10.5 -> 11.0 degrees) during the first hold's sampling. It falls at 2.8 s into the hold on bb48a9f,
2.5 s with the film in seconds and 2.3 s on 3752246, because the routine's `start` step takes longer
as the catch gets later (section 2; the plant's air is 80.95, 80.70 and 80.59 C when the hold begins,
0.85 C/s). The test samples at 2.2, 2.4, ..., 3.0 s: two, three, then four of the five samples read
11.0, means 10.7, 10.8, 10.9. Nothing in the spark path changed.

### 3.3 Verdict: (a); run the bracket at steady state, as on a chassis dyno

**Why the temperatures move in the test as written (FACT, engine.rs and run).** `engine-temp 88` sets
the coolant and the intake air both to 88 C (`set_temperature`, engine.rs 1639: "a cold start at a
given temperature, or a hot restart"), and the bracket begins 7 s after the start. So the test runs
a wide-throttle pull straight after a full hot soak. The plant then takes the intake air toward
ambient + (coolant - ambient) x (0.08 + 0.25 / (1 + air / 15)) with a 60 s time constant (engine.rs
786, 2624-2625; both INFERENCE in the code, no source): 27 C at this air flow (run), from 88.
The direction is right for a real car (the air sensor recovers from heat soak once air flows); the
start value is the extreme case (a soak rarely brings the intake air all the way to coolant
temperature) and the 60 s is unsourced. The coolant rises because the test holds 3000 rpm and 60 %
throttle with no road speed: the plant's radiator term is (150 + 0.15 rpm + 15 km/h) W/K, so with
the rollers at 0 it cannot shed the heat and the coolant goes on to 104 C at 67 s, 111 C at 127 s
and **121.8 C at 307 s** (run). A car held there on a dyno with no fan would do the same; an
operator would not run it so.

**The options, run on 3752246** (bracket = mean at 36 counts less the mean of the two holds at 32;
first and second bracket of a 32 / 36 / 32 / 36 / 32 sequence; R79 and R7A are the module's bytes):

| Run | Coolant C (R79) | Intake air C (R7A) through the bracket | Brackets | Samples |
|---|---|---|---|---|
| As the test: no settle, rollers 0 | 91.1 -> 97.6 (0x62 -> 0x67) | 80.6 -> 68.9 (0x58 -> 0x4E) | 1.675, 1.900 | drifting |
| Settle 60 s, rollers 0 | 104.2 rising | 47.1 falling | 2.000, 1.775 | drifting |
| Settle 300 s, rollers 0 | 121.8 (0x7D) | 29.6 | 2.000, 2.000 | constant, but overheated |
| Rollers 40 mph, settle 60 s | 94.5 (0x65, constant) | 46.7 -> 42.4 (0x3A -> 0x36) | 2.000, 2.000 | 17.75 / 19.75, constant |
| Rollers 62 mph, settle 60 s | 93.1 (0x63) | 46.7 -> 42.3 | 2.000, 2.000 | 18.00 / 20.00, constant |
| Rollers 62 mph, settle 120 s | 93.3 (0x64) | 34.2 -> 32.6 (0x2E -> 0x2D) | 1.950, 2.050 | one step of dither |
| Rollers 62 mph, settle 180 s | 93.3 (0x64) | 29.5 -> 29.0 (0x2A) | 2.000, 2.000 | constant |
| Rollers 62 mph, settle 300 s | 93.4 (0x64) | 27.2 (0x28) | 2.000, 2.000 | constant |
| Rollers 100 mph, settle 60 s | 91.8 (0x62) | 46.6 -> 42.2 | 2.000, 2.000 | constant |
| Rollers 100 mph, settle 120 s | 91.9 (0x62) | 34.1 -> 32.4 | 2.025, 2.000 | one step of dither |
| **Rollers 100 mph, settle 180 s** | 92.0 (0x62, constant) | 29.4 -> 28.8 (0x2A, constant) | **2.000, 2.000** | 18.25 / 20.25 in all 150 |

```
BEFORE_START="rollers 100;" SETTLE=180 PEEKS="w139a 79 7a" cargo test --test fte1_plant_probe spark -- --nocapture
SETTLE=300 PEEKS="w139a 79 7a" cargo test --test fte1_plant_probe spark -- --nocapture     # rollers 0: 121.8 C
```

- With road speed on the rollers the thermostat regulates (91.8-94.7 C) and R79 does not move
  during the bracket. The air term is nothing once R7A is below 65 (130 F, 54 C: function 1:3B5F is
  0 from 65 down to 40), which the plant reaches about 50 s after the start; that is why 60 s
  already gives 2.000.
- The dither at 120 s is a third term, not a temperature one (FACT, run): 0x139A flips between
  0x08E0 and 0x0900 (17.75 / 18.00) while the load word 0x135A wanders 16716-16947 across 0x4200,
  in step with the open-loop LAMBSE flipping 26880 / 26624. Its high byte 0x135B is the input of
  function 1:3B2F (the 1:3C0C term of section 3.2; INFERENCE that this is the term, from the
  matching input). By 180 s the cooler, denser air has taken the load past the edge (17000-17100)
  and every sample is the same.
- Term code 0x13CD stays 2 in every sample of every run above, so the base table still decides.

**Option (a), observing as a datalogger: not recommended.** Reading the adders from the module's own
word (0x139A less the table's 64 x counts) and taking them off the commanded spark is circular: the
result is the table value by construction and would pass whatever the table did. Computing the
adders independently from the image's tables at the bytes the module read (R79, R7A, 0x135B and the
1:D051 / 1:D06B indexes) is honest observation, but it puts a second copy of four of the ROM's
lookups, their interpolation and their scaling into the test; any difference would be the copy's as
likely as the module's. Not run.

**Option (b), steady state: recommended.** It is what a dyno operator does before reading a spark
table point: car in drive on the rollers, road-speed cooling, wait for coolant and intake air to
stop moving, then read. Nothing is held and nothing in the module is changed beyond what the test
already does.

- **Recommendation:** in `fte1_spark_follows_its_base_table`, put `rollers 100` in the routine (40, 62
  and 100 mph all regulate the coolant; the road speed that 3000 rpm gives in overdrive on the
  vehicle file's gearing was not worked out) and run 180 s after the routine before the three holds; if wanted,
  also assert the module's R79 and R7A read the same at the first and last sample, so a drifting
  run fails loudly instead of leaning on the tolerance. **Tolerance: 0.3 restored.** The runs give
  0.000 at 180 s and at 300 s; the worst case seen while one term still dithers is 0.05 (120 s); the
  commanded word moves in 0.25 degree steps, so 0.3 leaves exactly one step for a term on a cell
  edge and no room for the two-step drift the 0.35 was absorbing. 0.05 would pass today but would
  fail on the first such edge.
- Cost: 180 s of emulated time more (the 300 s run took 39 s of wall time here, so about 20 s).
- **To be decided by the owner:** the test's own method, which this does not change, is a
  calibration edit: it writes 1:3B6D flat at 32, 36 and 32 counts with `PokeCal` and watches the
  spark follow (proof P2 of build plan V4b: "a table poke through the lookup records"). That is what
  a tuner does to a chip, so it is real use of the module in one sense; but it is a change to the
  ECU's calibration, and if the rule excludes it too, the test needs a different proof (the base
  table's own cells read at several settled speed and load points against the commanded word, which
  needs the adders known and so comes back to option (a)).
- Found on the way, for the plant (not this test's fix): on a dyno hold with the rollers at 0 the
  coolant has no limit short of 122 C at this load. The 15 s tests that hold a loaded point at 0 mph
  never see it; anything longer should put road speed on the rollers.
- Confidence: high for the mechanism and for the settled numbers (runs at three road speeds and
  four settle times); the 60 s intake-air time constant and the hot-soak start value are the
  plant's INFERENCE, so "180 s" is a property of this plant, not of a Thunderbird.

## Still open

- The one-second service 1:C421-1:C4A9: which prescaler gives the whole-second ticks, and whether
  a real module's ticks are equally free of the start (run-FACT only here). The first closed-loop
  route (0x14E2 above 0x3E80 with 1:56C6) never ran: what 0x14E2 is.
- The limit cycle's calibration: the scalars behind the inline lookups at 8:5A04, 8:5A10, 8:5A48,
  8:5AC5, and why the lean -> rich switch has no jump (the rear trim 0x049A term at 8:59F2-8:5A0E).
- FTE1's film words' unit, still (the fuel term per step is 33 times the film step at 2000 rpm:
  16192 against 491; either the film unit is larger than the fuel unit or the model has a gain), so
  its equilibrium film cannot yet be compared with the plant's (1 - v) x fuel rate x tau.
- The same time-constant read for the other strategies' transient fuel (A9L, VET1, ANY1): does any
  ROM scale its film time with speed? That decides `fuel_film_ref_rpm` better than one thesis figure.
- Hot v: a first-cycle fuel fraction at 80-100 C (section 2.4).
- Table 1:3C0C's term (function 1:3B2F of 0x135B, x byte 0x147C) and the 1:D051 / 1:D06B column and
  row inputs 0x13C6-0x13C8 were not followed; they did not move with both temperatures held. It is
  the likely source of the one-step dither at a load of 0x4200 (section 3.3).
- The plant's intake-air model: the 60 s time constant, the soak shares and `engine-temp` setting
  the air to the coolant's temperature are INFERENCE with no source; and a dyno hold at 0 mph has
  no cooling (121.8 C after 5 min at 3000 rpm, 60 %).
- Whether the base-spark test may keep its `PokeCal` of 1:3B6D under the owner's rule (section 3.3).
- Intermediate commits (4effc30, b7a459f, 69cffbe) were not built: the three results are reproduced
  at bb48a9f, at 3752246 and with 3752246's two plant switches, which give the numbers recorded for
  the film in seconds (0.0194, 576 rpm at 1 s and 0.78 s, 10.8 -> 13 -> 11.75).
- LJC1 not checked.
