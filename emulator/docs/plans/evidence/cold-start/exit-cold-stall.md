# EXIT's −7 °C stall: measurement (R3a) and sources (R3b)

Written 2026-12-01 for `emulator/docs/plans/bob-plant-models.md` piece 4 (on branch
`ledgers-complete`, commit 3defb2f9). Nothing in the plant, the engine files or the tests was
changed. One read-only accessor was added (`EngineSim::port_views`, `EngineSim::charge_burn`) so a
log can see the ports; the runs below show it changes nothing (section 2.1).

Labels: **FACT** (read from a run, the ROM or a document), **INFERENCE** (reasoned, with the
evidence and what would confirm it), **UNKNOWN**. **EXPERIMENT** marks a run on a temporarily
changed plant or engine file. Experiments isolate a cause. None of them is a fix or a proposal to
tune a value.

## 1. Result in brief

- **FACT (run exit-m7-base):** EXIT does not stall for want of speed. It fires at 0.47 s, reaches
  368 rpm and leaves crank (Rdd bit 7 clear) at 1.114 s. It stalls because from its second fuelled
  charge every charge is at λ 0.43 to 0.28. The plant's mixture efficiency falls from 0.54 to 0,
  and the film reaches 800 mg a port.
- **FACT (same run):** the crank charges carry 530 mg of fuel (the 202 ms pulse, one a cylinder a
  cycle) into 470 mg of air. FTE1 carries 351 mg into 577 mg, so EXIT's fuel-to-air ratio per
  charge is 1.84 times FTE1's. With the plant's single vapour share (v 0.13 at −7 °C) the same
  law that gives FTE1 λ 0.7 gives EXIT λ 0.4.
- **Ranking:** (1) pulse-mass saturation, with v and tau refitted with it in: the only candidate
  that changes the mixture and is measured; (2) the run-up (cold friction) is a margin, not the
  cause; (3) tau at cranking speed is unsourced and leaves the engine flooded; (4) the starter and
  battery make it worse, and a sourced starter does not rescue it.
- **The term alone breaks FTE1 (EXPERIMENT).** Eq. 2.18 on top of today's v stalls FTE1 at
  −7 °C and −20 °C, because today's v was fitted without it. Refitting the plant's film law to
  Ma's own traces with the term in roughly doubles v (section 4.3). With v doubled, both EXIT and
  FTE1 start at −7 °C and −20 °C, and FTE1 at −30 °C.

## 2. Method

### 2.1 Instrument

- `emulator/examples/cold_start_log.rs` (EXPERIMENT tool, reads only). It loads the image on its
  ledger's engine (or a named engine file) and soaks the car: ambient, coolant, oil and intake at
  the temperature, warm-up rate 1. It holds the key in Start until the engine runs (backstop
  10 s), then logs every intake event in 2 ms steps.
- Columns: time, port, rpm, plant mode, the module's crank flag, starter torque, injected mg,
  vapour mg (what burns, film outflow included), film mg after the draw, air mg, charge λ,
  mixture efficiency, the cylinder's latest spark, its spark efficiency on the torque map, best
  torque per gram, the burn multiplier, combustion torque, loss torque.
- The module's crank flag: EXIT Rdd bit 7 (`trace/p06.md` section 10); FTE1 R9b bit 7
  (`fte1-start-and-pump-v4r.md` section 3).
- **FACT:** with the accessor added, the logs for EXIT and FTE1 at −7 °C are byte-identical to a
  build with the experiment hooks compiled in and switched off.
- Runs: `cargo run --release --example cold_start_log -- ABAR0/roms/EXIT.bin 0xDD -7 6` and
  `-- CDAN4-1ade4466/roms/FTE1.BIN 0x9B -7 6`. The logs are in `exit-cold-stall/` beside this
  note (`exit-m7-base.tsv`, `fte1-m7-base.tsv`).

### 2.2 Experiments (labelled; nothing here is a fix)

| Id | What was changed, for the run only | How |
|---|---|---|
| V1 | BOB file without `[oil]` (warm friction at −7 °C) | a copy of the file, deleted after |
| V2 | BOB `starter_free_rpm` 300 (unsourced) | as V1 |
| V3 | BOB starter at −7 °C with the battery: 316 N·m / 240 rpm (`starter-sources.md` 2d, G = 13 row, between −10 and 0 °C) | as V1 |
| V4 | BOB file without the cold-burn keys | as V1 |
| T1 | Ma Eq. 2.18 on the mass a port receives between charges, γ fixed per run; the excess goes to a sink | `exit-cold-stall/experiment-toggles.diff`, env `EXP_GAMMA_MG` |
| T1+v×k | T1 with v multiplied by k | env `EXP_VSCALE` |
| T2 | film tau held in engine cycles below `fuel_film_ref_rpm` too (tau × 1000 / rpm) | env `EXP_TAU_CYCLES` |

The toggles were compiled in for the runs and removed before the commit. γ is fixed per run
because the coolant moves less than 1 °C in 6 s.

## 3. Logs

### 3.1 EXIT at −7 °C, as it stands (FACT, run exit-m7-base)

Setup read from the plant (FACT): starter 310 N·m / 255 rpm, inertia 0.25 kg·m² (the stand-in;
the file's is UNKNOWN), v 0.130, tau 4.30 s, u 0.290, oil ratio 2.22, start factor 1.77.

| t s | rpm | mode | crank flag | starter N·m | inj mg | vapour mg | film mg | air mg | λ | mix eff | comb N·m | loss N·m |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.274 | 205 | C | 1 | 60 | 0 | 0 | 0 | 474 | – | 0 | 0 | 60.2 |
| 0.372 | 206 | C | 1 | 60 | 14.9 | 1.9 | 16 | 474 | 16.7 | 0 | 0 | 60.1 |
| 0.468 | 206 | C | 1 | 60 | 272 | 37.4 | 234 | 474 | 0.87 | 1.00 | 13.2 | 61.4 |
| 0.562 | 220 | C | 1 | 42 | 517 | 74.3 | 442 | 472 | 0.43 | 0.54 | 30.4 | 63.3 |
| 0.650 | 235 | C | 1 | 24 | 530 | 82.4 | 441 | 470 | 0.39 | 0.36 | 49.8 | 65.5 |
| 0.732 | 250 | C | 1 | 6 | 530 | 88.4 | 433 | 468 | 0.36 | 0.25 | 70.1 | 67.8 |
| 0.808 | 280 | R | 1 | 0 | 530 | 93.8 | 425 | 464 | 0.34 | 0.15 | 89.5 | 70.3 |
| 0.874 | 326 | R | 1 | 0 | 522 | 97.5 | 427 | 459 | 0.32 | 0.09 | 91.7 | 71.5 |
| 0.932 | 368 | R | 1 | 0 | 419 | 86.7 | 553 | 452 | 0.36 | 0.23 | 61.1 | 69.3 |
| 1.048 | 323 | R | 1 | 0 | 463 | 93.8 | 802 | 450 | 0.33 | 0.11 | 48.1 | 67.2 |
| 1.114 | 276 | R | 0 | 0 | 495 | 101 | 812 | 456 | 0.31 | 0.03 | 40.6 | 65.4 |
| 1.196 | 203 | R | 0 | 0 | 495 | 107 | 797 | 468 | 0.30 | 0 | 35.6 | 63.3 |
| 1.356 | 48 | R | 0 | 0 | 488 | 122 | 768 | 493 | 0.28 | 0 | 33.1 | 59.9 |

- Spark (FACT): 10° BTDC once logged (0.73 s on), spark efficiency 1.00 on the torque map at the
  burn multiplier 1.50. Best torque per gram 83.5-83.7 N·m/g.
- Starter against speed (FACT, the line): 66 N·m at 201 rpm, 60 at 205, 42 at 220, 24 at 235,
  6 at 250, 0 from 255. Crank speed before first fire 206 rpm, where starter and loss balance at
  60 N·m.
- **The plan's "run-up too slow to reach 275 rpm" does not hold in this run (FACT).** The engine
  was above 275 rpm from 0.80 to 1.11 s and the module left crank at 1.114 s. By then the film
  held 800 mg a port and every charge was below λ 0.35. INFERENCE: p06's run (warm-up 10×, the
  routine's `start`) never cleared Rdd; this run (warm-up 1, key held) did. The stall is the same.

### 3.2 FTE1 at −7 °C, the control (FACT, run fte1-m7-base)

Same starter, inertia, film and oil figures as EXIT. Its file has no Chen-Flynn friction, so the
plant uses the stand-in line, which has no cold term (`friction-sources.md`, "Applied in the
plant"), and no torque map (88 N·m/g stand-in).

| t s | rpm | mode | flag | starter N·m | inj mg | vapour mg | film mg | air mg | λ | mix eff | comb N·m | loss N·m |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.434 | 223 | C | 1 | 39 | 98 | 13.0 | 88 | 577 | 3.03 | 0 | 0 | 38.5 |
| 0.500 | 225 | C | 1 | 37 | 264 | 36.3 | 229 | 577 | 1.09 | 0.96 | 20.6 | 38.6 |
| 0.564 | 242 | C | 1 | 16 | 351 | 50.5 | 298 | 575 | 0.78 | 0.98 | 51.8 | 38.8 |
| 0.622 | 280 | R | 1 | 0 | 351 | 53.4 | 294 | 569 | 0.73 | 0.96 | 92.0 | 39.2 |
| 0.704 | 499 | R | 1 | 0 | 351 | 57.3 | 289 | 539 | 0.64 | 0.92 | 164.5 | 42.1 |
| 0.808 | 995 | R | 0 | 0 | 110 | 26.3 | 378 | 439 | 1.14 | 0.93 | 196.5 | 50.3 |
| 0.916 | 1489 | R | 0 | 0 | 36.9 | 12.6 | 411 | 301 | 1.63 | 0 | 118.4 | 60.9 |
| 1.004 | 1515 | R | 0 | 0 | 28.0 | 11.8 | 420 | 228 | 1.32 | 0.79 | 69.0 | 65.1 |
| 2.062 | 1491 | R | 0 | 0 | 19.0 | 12.1 | 485 | 160 | 0.90 | 1.00 | 67.6 | 68.9 |
| 4.142 | 1459 | R | 0 | 0 | 18.5 | 13.2 | 530 | 162 | 0.83 | 0.99 | 68.0 | 68.6 |

- Crank speed before first fire 223 rpm (FACT).
- FTE1 passes through a lean window (λ 1.3-1.6, mixture efficiency 0 for two events) at
  0.9-1.0 s, when its run law takes over (FACT). Its idle afterwards lives on the film its crank
  fuel laid (12-13 mg of vapour from 18.5 mg pulses). A change that leans the run phase stalls it
  (section 3.4).

### 3.3 Side by side (FACT, the two runs)

| | EXIT (BOB 2.9) | FTE1 (4.6) |
|---|---|---|
| Crank pulse at the charge | 530 mg (202 ms) | 351 mg |
| Air per charge at cranking | 470 mg | 577 mg |
| Injected fuel / air | 1.12 | 0.61 |
| Charge λ, charges 2 to 6 | 0.87, 0.43, 0.39, 0.36, 0.34 | 1.09, 0.78, 0.73, 0.68, 0.64 |
| Loss at cranking speed | 60 N·m (2.9 L) | 38.5 N·m (4.6 L) |
| Loss at 300-600 rpm | 70-85 N·m | 39-44 N·m |
| Best torque per gram | 83.6 N·m/g (map, burn k 1.50) | 88 (stand-in) |
| Peak combustion torque | 92 N·m | 220 N·m |

INFERENCE: FTE1 is not a like-for-like control on friction. The BOB's loss per litre at cranking
is 2.5 times the 4.6's because the 4.6's stand-in line carries no cold term. Its mixture, the
thing that differs most, is the like-for-like part.

### 3.4 Experiments ranked by what they did (EXPERIMENT runs; outcome at 6 s)

Charge λ is for fuelled charges 2-6; idle λ and film are means over 4.5-5.0 s.

| Run | Crank speed before fire | Charge λ, charges 2-6 | Leaves crank | Outcome | Idle λ / film mg |
|---|---|---|---|---|---|
| EXIT base | 206 | 0.87 0.43 0.39 0.36 0.34 | 1.114 s @ 276 | **stalls** 1.39 s | – |
| EXIT V1 no cold oil | 242 | 1.02 0.51 0.40 0.37 0.35 | 0.718 s @ 678 | runs | 0.51 / 733 |
| EXIT V2 starter 300 rpm | 241 | 1.01 0.51 0.40 0.37 0.35 | 0.838 s @ 459 | runs | 0.48 / 988 |
| EXIT V3 battery at −7 °C | 195 | 0.82 0.42 0.39 0.36 0.33 | never | **stalls** | – |
| EXIT V4 no cold burn | 206 | as base | never | **stalls** | – |
| EXIT T2 tau in cycles | 206 | 0.90 0.47 0.45 0.43 0.42 | 0.998 s @ 681 | runs | 0.51 / 1131 |
| EXIT T1 γ 320 mg, v as is | 206 | 1.55 1.18 1.08 1.01 0.94 | 0.964 s @ 869 | runs | 0.61 / 765 |
| EXIT T1 γ 320, v × 2.0 | 206 | 0.81 0.64 0.61 0.59 0.56 | 0.920 s @ 777 | runs | 0.57 / 638 |
| EXIT T1 γ 320, v × 2.5 | 206 | 0.65 0.52 0.50 0.49 0.47 | 0.968 s @ 744 | runs | 0.54 / 596 |
| EXIT at 0 °C, base | 213 | 0.68 0.55 0.51 0.47 0.44 | 0.934 s | runs | 0.51 / 594 |
| EXIT at −20 °C, base | 188 | 1.34 0.66 0.45 0.41 0.38 | 1.188 s @ 410 | **stalls** | – |
| EXIT at −20 °C, γ 500, v × 2.0 | 188 | 1.05 0.76 0.67 0.64 0.60 | 1.034 s | runs | 0.57 / 1277 |
| FTE1 base | 223 | 1.09 0.78 0.73 0.68 0.64 | 0.808 s | runs | 0.82 / 536 |
| FTE1 T1 γ 320, v as is | 223 | 1.91 1.62 1.52 1.44 1.36 | 0.964 s | **stalls** 1.9 s (λ 1.7-2.2 at 1385 rpm) | – |
| FTE1 T1 γ 320, v × 1.25 | 223 | 1.55 1.33 1.27 1.20 1.14 | 0.854 s | **stalls** | – |
| FTE1 T1 γ 320, v × 2.0 | 223 | 0.99 0.87 0.84 0.80 0.77 | 0.820 s | runs | 0.85 / 404 |
| FTE1 T2 tau in cycles | 223 | 1.14 0.84 0.82 0.79 0.75 | 0.808 s | runs | 0.82 / 539 |
| FTE1 −20 °C base | 224 | 1.87 1.10 0.78 0.63 0.59 | 0.886 s | runs | 0.73 / 963 |
| FTE1 −20 °C, γ 500, v as is | 224 | 2.68 1.97 1.66 1.51 1.42 | 1.028 s | **stalls** | – |
| FTE1 −20 °C, γ 500, v × 2.0 | 224 | 1.39 1.06 0.92 0.83 0.80 | 0.848 s | runs | 0.78 / 750 |
| FTE1 −30 °C, γ 500, v × 2.0 | 224 | 2.07 1.54 1.32 1.19 1.10 | 0.920 s | runs | 0.59 / 1232 |
| FTE1 90 °C hot restart, base / γ 200 | 219 | 1.69 1.54 1.43 1.34 1.26 / 1.84 1.68 1.56 1.46 1.38 | 1.056 / 1.134 s | both run | 0.86 / 0.88 |
| EXIT 90 °C hot restart, base / γ 200 | 240 | 0.52 0.50 0.49 0.47 0.45 / 0.61 0.59 0.57 0.55 0.52 | 0.806 / 0.848 s | both run | 0.80 / 0.82 |

What the table says (INFERENCE from the runs above):
1. **The stall is marginal.** Each of V1, V2, T1 and T2 alone starts EXIT. So "it starts" cannot
   rank them. What does rank them is whether the run fixes the mixture it starts on. V1, V2 and
   T2 start an engine that is still flooded: idle at λ 0.48-0.51 on a film of 730-1130 mg a port.
   T1 is the only one that moves the crank charges toward a burnable mixture.
2. **The run-up is not the cause.** Spark efficiency is 1.00 and the cold burn changes nothing
   (V4 identical to base, FACT). The torque per gram is the same as FTE1's within 5 %. What EXIT
   lacks is mixture efficiency: 0.54 down to 0.09 against FTE1's 0.92-0.98. Cold friction (V1)
   is a sourced term (`friction-sources.md`); removing it buys margin without curing the flood.
3. **The starter and battery are aggravating, not rescuing.** The battery's fall at −7 °C (V3)
   lowers the crank to 195 rpm and EXIT still stalls. Only an unsourced free speed of 300 rpm (V2)
   starts it, still flooded.
4. **Eq. 2.18 alone is not enough (it breaks FTE1).** With today's v the term leans FTE1's run
   phase past λ 1.6 and stalls it at −7 °C and −20 °C. Today's v at −25 to −15 °C was fitted to
   Ma's traces without the term (`film-sources.md` 6.3). Refitted with the term in (4.3), v
   about doubles. With v × 2 at −7 °C and −20 °C (a stand-in for that refit, EXPERIMENT), both
   modules start.
5. **EXIT runs rich after every start that succeeds** (idle λ 0.51-0.64 at 4.5-5 s, 20 °C and
   below; 0.80 hot). Its run pulses are about 40 mg against 200 mg of air at 900 rpm; FTE1's are
   18.5 mg against 160 mg. INFERENCE: this is the air-charge mismatch of plan piece 1 (EXIT
   expects about 1.3 times the air the plant gives, `p05.md` section 1; R1) and is not part of
   the cold-start mechanism. The final proof of piece 4 depends on R1, as the plan says.

## 4. Sources (R3b)

### 4.1 Qi Ma 2005 (S-MA05), chapters 2, 3 and 5: full text read

Qi Ma, *Model based control and efficient calibration for crank-to-run transition in SI engines*,
PhD dissertation, Ohio State University, 2005,
https://etd.ohiolink.edu/acprod/odb_etd/ws/send_file/send?accession=osu1125429289&disposition=attachment
(173 pages; read 2026-12-01 as text and the page image of Fig. 5.6).

| Claim | Where | Label |
|---|---|---|
| CINJ = UFF20(ECT) × (1 − (2/π) arctan(RINJ / γ(ECT))) × RINJ, "where UFF20 and γ are ECT dependent scalar functions" | p. 54, Eq. 2.18 | FACT |
| The arctan factor is a correction of the raw injected mass (RINJ) before a linear, mass-conserving film model (X and τ per cycle). The film model is fitted after the correction, jointly | pp. 54-56, 131-132 (Steps 1-13) | FACT |
| "γ(ECT) is in the same range of the first indexed RINJ (RINJ(1)) in a normal engine start for a given fixed ECT" | p. 55 | FACT |
| The effect "becomes increasingly pronounced for colder temperatures, until ECT drops below approximately −20 °C, at which point γ(ECT) becomes constant" | p. 129 | FACT |
| "when the UFF20(ECT) function approaches '1', the diminishing return effect becomes negligible, and therefore the parameter γ(ECT) does not vary for temperatures beyond that value of ECT" | p. 129 | FACT |
| UFF20 reaches 1 at 30 °C (the regressed polynomial "with saturation limit"); measured UFF20 points at −25, −20, −15, 10 and 25 °C | Figs 5.5, 5.6, p. 130 | FACT (graph reading) |
| γ against ECT, Fig. 5.6: 500 mg at −30, −25 and −20 °C; 400 at −15; 350 at −10; 300 at −5; 250 at 0; 200 at 25, 30 and 40 °C (straight from 0 to 25) | p. 130, Fig. 5.6 | FACT (graph reading) |
| Table 5.3, "Starting values of γ(ECT) for optimization": −25 500, −20 450, −15 400, −10 350, −5 300, 0 250, 10 200, 25 200, 45 200 mg | p. 130 | FACT. The table calls them starting values; Fig. 5.6 differs only at −20 °C (500) |
| Data requirement "example": at least three good starts at each of −25, −20, −15, −10, −5, 0, 10, 25, 45 °C, about 40 starts in all | p. 125, Table 5.1 | FACT. It is a requirement, so that every one of these temperatures was run is INFERENCE; traces are printed for −25, −20, −15 and 25 °C only |
| For I-4 engines a separate cycle-1 share UFF(1) with the arctan applied from cycle 2; for V-8s the single form is preferred "because of larger inertia" | p. 132 | FACT |
| A decoupled fit (γ by matching 20-cycle sums) gave γ "significantly smaller than it should be" and an over-gained controller | p. 73 | FACT |
| Engine: "a production inline-4 cylinder engine", port injection; cranking air 450-570 mg a cylinder | pp. 45-46 | FACT; size and fuel UNKNOWN |

What it supports:
- **Range.** Measured cold traces from −25 °C to −15 °C and one at 25 °C (FACT). γ is the author's
  calibration over −30 to 40 °C (FACT for his engine). The −10 to 10 °C values are his
  interpolated calibration points, not printed traces (INFERENCE).
- **The warm end.** The author states that the effect becomes negligible where UFF20 reaches 1,
  which his fit puts at 30 °C (FACT). The arithmetic of the form says otherwise at γ 200 mg (a
  40 mg pulse loses 12 %, an 18 mg pulse 6 %); in his model that loss is inside a film model he
  fitted with the term in. INFERENCE: the term may enter the plant only where the plant's v and
  tau are fitted with it in. Above about 30 °C the plant's curves come from S-COL96 and RUTH's
  own model, both without it, so the term must not act there. My refit at 25 °C supports a small
  effect there: with the term, v moves from 0.44 to 0.51 and the fit gets no better (4.3).
- **Where the excess goes.** "Stored temporally in engine subsystems, while the rest escaped
  through the exhaust" (p. 49, FACT). Within his 20-cycle mass balance it is lost (pp. 72-73,
  131). INFERENCE: a sink that neither burns nor returns within the start is the form his model
  implies. A slow return later is not excluded by anything he measured.
- **γ at −7 °C:** 320 mg by straight interpolation between −10 (350) and −5 °C (300) in Fig. 5.6
  (INFERENCE). The plan's "about 370 mg" is too high. At 320 mg the share used is 0.35 of EXIT's
  530 mg pulse, 0.47 of FTE1's 351 mg, 0.92 of a 40 mg run pulse and 0.96 of 18.5 mg (arithmetic).
- **One engine.** γ is a mass per cylinder per cycle from one I-4 of unknown size. The BOB's
  cylinder is 0.49 L, the 4.6's 0.58 L, and Ma's cranking air implies about 0.45-0.55 L
  (INFERENCE). Whether γ scales with port or cylinder size is UNKNOWN.

### 4.2 Film time constant at cranking speed (candidate 3)

- **SAE 950067** (Shayler, Teo and Scarisbrick 1995): abstract only, again
  (https://saemobilus.sae.org/content/950067; paywalled). FACT (abstract): τ and X were measured
  "for engine warm-up conditions following cold starts at temperature down to −30 °C" by
  perturbing the injection rate and recording the AFR response; "temperature and speed have
  greatest influence".
- INFERENCE: the method needs a running engine settled enough to perturb, so the full paper is
  unlikely to give τ at cranking speed (200-300 rpm) either. What would confirm it: the paper's
  speed range.
- Ma's film model is per cycle, fitted from cycle 3 on (above 1000 rpm, Fig. 2.9; FACT). It says
  nothing about τ at cranking speed.
- **Status: UNKNOWN.** T2 (τ in cycles at cranking) starts EXIT only by slowing the film's
  return, and leaves it idling at λ 0.51 on 1100 mg a port; `fuel_film_ref_rpm`'s src records
  that the same stretch stalled VET1 at −30 °C. No source supports it.

### 4.3 The plant's film law refitted to Ma's traces with the term in (INFERENCE, my fit)

Method as `film-sources.md` 6.3: per cylinder and cycle, dry start, cycles 3 on, u from the file
(0.36 at −15 °C and below; 0.09 at 25 °C). Script `exit-cold-stall/refit_ma05.py`, data
`film-sources.md` 6.2.

| Coolant °C | γ (Fig. 5.6) | Without the term: v, N cycles, rms | With the term: v, N cycles (tau at 1000 rpm), rms | Cycle 1 burned, measured / without / with |
|---|---|---|---|---|
| −25 | 500 mg | 0.067, 56, 2.9 mg | **0.123, 42 (5.0 s), 2.8 mg** | 13 / 32 / 30 mg |
| −20 (four tests) | 500 | 0.082, 43, 3.0 | **0.163, 29.5 (3.5 s), 2.4** | 32 / 54 / 44 |
| −15 | 400 | 0.068, 63, 3.9 | **0.205, 42 (5.0 s), 3.2** | 30 / 65 / 49 |
| 25 (approximate trace) | 200 | 0.44, 15.5, 0.9 | 0.505, 10.5 (1.3 s), 1.0 | – |

- The no-term column reproduces `film-sources.md` 6.3 (check on the method).
- With the term, v is 1.8 to 3.0 times larger, τ is shorter, and the fit is better at all three
  cold points. The first cycle is still over-predicted (Ma flags his cycles 1-2 as poorly
  measured).
- The plant's v at −7 °C (0.13) is an interpolation of the no-term column; the refit puts the
  cold end near 0.12-0.21. The v × 2 experiment (0.26 at −7 °C) is a stand-in for an
  interpolation from that refit to a 25 °C point of about 0.5. The builder makes the real refit.

### 4.4 Starter and battery (candidate 4, and the coordinator's question)

- **Battery against temperature: sourced already** (`starter-sources.md` 2b, FACT): S-BUR
  Fig. 4.1, Motorcraft 650 A, open-circuit 12.0 V at −29 °C to 12.8 V at +10 °C, resistance 7.5 to
  5.9 mΩ. Through the 1.4 kW line at ring ratio 13 this gives 316 N·m / 240 rpm at −7 °C against
  the file's +10 °C 310 / 255 (2d). It would serve every engine file through a vehicle or bench
  battery key (Option B there).
- **A 12 V curve for each engine's own starter: not found.** This pass found Ford's 4.6 Crown
  Victoria cranking speed 140-220 rpm and a 60-80 A no-load current (search summaries, the same
  figures as S-F93-START). The BOB's ring and pinion teeth stay UNKNOWN.
- **FACT, A9L (runs a9l-20, a9l-m7 with this example):** the 5.0 cranks at 161 rpm at 20 °C
  (loss 90 N·m) and 122 rpm at −7 °C (160 N·m) on 375 N·m / 212 rpm (commit 4d12320b; the 230 N·m
  figure in `friction-sources.md` is the earlier one). The two A9L tests still fail on this branch
  (`clear_flood_at_wot_cranking`, `phase_follows_a9l_flags_through_a_cold_start`, run 2026-12-01).
- **FACT (ledger):** the phase reader's `no_pip` is Tslpip above Vpiptm, 90/1024 s (0x8ED6,
  GUFB ledger). One PIP a firing is four a revolution on the V8, so below
  60 / (4 × 0.088) = 171 rpm the gap between two PIPs passes the timeout and reads as no PIP. That is the Crank/KeyOn (and
  ClearFlood/KeyOn) flicker both tests show.
- INFERENCE: on the straight line the 5.0 needs a stall torque of at least 465 N·m at 212 rpm, or
  a free speed of at least 225 rpm at 375 N·m, or a 20 °C crank loss of at most 72 N·m, to crank
  above 171 rpm. The sourced line at 20 °C (`starter-sources.md` 2d, about 379 / 214) does not
  reach it, so fixing the starter from the sources does not pass A9L's tests. The 20 °C loss
  (0.92 bar `a` × oil 1.58 × start factor 1.37) is the larger lever. Not traced further here.
- For EXIT, a sourced starter changes nothing material. The battery term (V3) lowers its crank by
  11 rpm and it still stalls.

## 5. Recommendation for the builder (B4)

**Mechanism: pulse-mass saturation, with the film law refitted with it in. Neither half lands
alone.**

1. **Key.** Engine file `[plant.fuel_pulse_saturation]`, x degC, y g (γ), optional. The same
   figures in every engine file, as `[oil]` is, since no engine's own is known:
   - x = [-30, -25, -20, -15, -10, -5, 0, 25],
     y = [0.50, 0.50, 0.50, 0.40, 0.35, 0.30, 0.25, 0.20];
   - FACT points from S-MA05 Fig. 5.6 (one I-4, unknown size); their use on these engines is
     INFERENCE.
2. **Form.** In `Port::receive`, on the mass delivered since the port's latest charge m, the used
   mass is U(m) = m (1 − (2/π) atan(m / γ)), taken incrementally (U(m + g) − U(m)) so a pulse
   split over steps gives the same result. U rises monotonically to (2/π) γ. The used mass splits
   into vapour and film as now. The rest goes to a liquid sink that neither burns, joins the film
   nor feeds the afterfire slug (Ma p. 49; INFERENCE as in 4.1).
3. **Warm end.** Full effect at and below 25 °C, fading linearly to none at 30 °C, none above
   (Ma p. 129 and Fig. 5.5: UFF20 reaches 1 at 30 °C). The fade is INFERENCE; the bound is the
   author's. Above 30 °C every port is bit-identical to today, so the three warm pins cannot move.
4. **Refit, in the same change.** v(T) and tau(T) from −30 to 25 °C refitted with the term in,
   by the `film-sources.md` 6.3 method; my refit is section 4.3. The −10 to 16 °C points are
   re-interpolated, and the src texts of `[plant.fuel_vapour_share]` and `[plant.fuel_film_tau]`
   say "fitted with Ma's Eq. 2.18 in".
5. **Not recommended now:** τ in cycles at cranking (UNKNOWN, no source); a starter or battery
   change for EXIT; removing cold friction. A starter or battery key is its own piece of work
   (`starter-sources.md` Option B) and does not decide EXIT's start.

**Proofs** (in addition to the plan's list):

| Test | Asserts |
|---|---|
| Unit, `Port` | U(m) matches Eq. 2.18 at three masses; a pulse split into 1 ms parts gives the same used mass; above 30 °C receive is bit-identical; the sink mass is never burned or returned |
| `exit_cold_start_routine_passes` (plan) | `routines/cold-start.routine`, unedited, passes for EXIT |
| `exit_leaves_crank_within_the_measured_run_up` (plan) | Rdd bit 7 clears and rpm passes 1000 within 8 firing events of the first (Ma Fig. 2.9) |
| `exit_crank_charges_burn` (new) | From a −7 °C soak, every fuelled charge in the crank window has λ in the plant's burning range (above 0.5), read per event with `port_views` |
| `fte1_starts_on_combustion_from_the_key` (existing) | Still passes at −30 to 90 °C with no band widened |
| Every other strategy's cold-start test | Re-run; each move explained against its ROM |

**Risks and open items.**
- EXIT's after-start mixture stays rich (section 3.4 item 5) until R1 settles its air charge.
- γ from one I-4; its scaling with port or cylinder size is UNKNOWN (4.1).
- τ at cranking speed and the split between τ and u stay open (4.2; `film-sources.md` 6.7).
- FTE1's friction carries no cold term, so its start has more margin than the BOB's. The
  4.6's own friction fit is the open item that would make it a like-for-like control.
- The A9L tests need a crank above 171 rpm at 20 °C; neither the sourced starter nor this
  mechanism reaches it (4.4).

## 6. Build B4: the term and the refit in the plant (2026-12-01)

> **Held off main (owner, 2026-12-01).** The plant code and engine-file values this section describes are on branch `worktree-agent-a5f1f3f4a7aea60cc (B4), superseded by worktree-agent-a2181282392c835ee (B5)`, not on main: they start EXIT, RUTH and FTE1 cold but leave the 5.0 (A9L) stalling at -7 and -20 °C (`bob-plant-models.md` answers 10-14). The findings and runs here stand as evidence.


### 6.1 What was built

- `[plant.fuel_pulse_saturation]` (degC to g) with `fuel_pulse_saturation_full` and
  `fuel_pulse_saturation_none` (degC): all three or none, and only with the film's three curves;
  each refusal names its key (`defs.rs` `PulseSaturation::read`). γ from Ma Fig. 5.6: 500 mg at
  −30 to −20 °C, 400 at −15, 350 at −10, 300 at −5, 250 at 0, 200 at 25, 30 and 40 °C (Table 5.3's
  450 at −20 °C noted in `src` as the alternative). The same figures in all nine engine files.
- `Port::receive` (`engine.rs`): of the mass delivered since the port's latest charge the port
  uses U(m + g) − U(m), U(m) = m (1 − (2/π) atan(m / γ)); the rest goes to `Port::lost`, which no
  charge, film or exhaust slug reads (`PortView::saturation_lost_g`, logged as `sat_lost_mg` by
  `examples/cold_start_log.rs`). T is the coolant (Ma's ECT). Full at and below 25 °C, a straight
  fade to none at 30 °C (the fade is INFERENCE); at and above 30 °C the receive path is the one
  before the term, so every warm run is bit-identical.

### 6.2 The refit (INFERENCE; script `exit-cold-stall/refit_ma05_b4.py`)

The 4.3 method, with both coarse Fig. 2.12 traces added (−15 °C second test, 25 °C) and one N
pooled over −25 to −15 °C as the no-term curve was pooled (film-sources.md 6.6):

| | −25 °C | −20 °C | −15 °C | 25 °C |
|---|---|---|---|---|
| v, per temperature fit | 0.123 | 0.163 | 0.208 | 0.504 |
| v, with the pooled N | **0.106** | **0.189** | **0.206** | **0.504** |
| N cycles (tau s at 1000 rpm) | 37 (**4.44**) pooled, rms 3.3 mg | | | 10.5 (**1.26**) |

- In the files: v x = [−25, −20, −15, 25, 30, ...], tau x = [−25, −15, 25, 30, ...]; held below
  −25 °C; straight between −15 and 25 °C, since Ma printed no traces there (the −30, −10, −7, 0
  and 16 °C breakpoints are gone). 25 to 30 °C runs to S-COL96's 0.25 and 0.87 s.
- At −7 °C the plant now reads v 0.266, tau 3.80 s (before: 0.13, 4.3 s).
- u (`[plant.fuel_film_unburned]`) was derived by dividing DAR's unaccounted share by
  (1 − v) of the old v, and that share also holds the saturation's loss. It was re-derived from
  DAR with both in (section 6.9).

### 6.3 Runs (FACT, `cold_start_log`, key held from a soak, 6 s)

| Run | Charge λ, fuelled charges 1-6 | Leaves crank | Outcome | Idle λ / film, 4.4-5.0 s |
|---|---|---|---|---|
| EXIT −7 °C (`exit-m7-b4.tsv`) | 8.42 0.79 0.62 0.59 0.57 0.54 | 0.922 s @ 769 rpm | runs, 841 rpm | 0.55 / 595 mg |
| EXIT −20 °C | 10.9 0.89 0.64 0.56 0.53 0.50 | 1.076 s @ 733 | runs, 681 rpm | 0.48 / 1084 |
| FTE1 −7 °C (`fte1-m7-b4.tsv`) | 1.85 0.97 0.84 0.81 0.78 0.74 | 0.820 s @ 1101 | runs, 1648 rpm | 0.81 / 341 |
| FTE1 −20 °C | 2.55 1.17 0.89 0.77 0.70 0.67 | 0.814 s @ 1124 | runs, 1902 rpm | 0.73 / 580 |
| FTE1 −30 °C | 4.67 2.10 1.55 1.31 1.17 1.07 | 0.920 s @ 1290 | runs, 2078 rpm | 0.56 / 1017 |
| A9L −7 °C | 4.24 2.21 1.54 1.21 1.01 0.89 | (Ra1.7) | **stalls 1.97 s** | – |
| A9L −20 °C | 3.51 1.81 1.25 0.98 0.82 0.73 | (Ra1.7) | **stalls 2.47 s** | – |

- EXIT's crank charges now burn (λ 0.54-0.79 against 0.28-0.43 before); its after-start mixture
  stays rich (λ 0.48-0.55), the air-charge mismatch of R1/B3b, as section 3.4 item 5 said.
- **EXIT's run-up (FACT, `tests/exit_cold_start.rs`):** from the −7 °C soak Rdd bit 7 clears 7
  firing events after the first that burns, and 1000 rpm comes after 11. Ma Fig. 2.9's 3 to 8
  (an I-4: 8 events are two engine cycles; EXIT's 11 are 1.8) is not met. Spark efficiency is
  1.00; the mixture efficiency in the run-up is 0.82-0.98 (λ 0.5-0.8, rich); the loss is 80-92 N·m
  against 140-160 N·m of combustion (cold oil ratio 2.22, start factor 1.77; inertia the 0.25
  stand-in). The friction, injectors and VE are B3b's and the plan puts this proof after B3b.
  Blocker for this proof until then; nothing was tuned.

### 6.4 A9L (the 5.0) now stalls cold: cause (FACT unless marked)

- A9L −7 °C, routine and log: it fires and runs to 890 rpm, but its after-start pulses (40-50 mg
  a charge into 320 mg of air) burn at λ 1.2-1.25 while the refitted film fills (300 mg a port,
  against 830 mg before), the speed falls, and when the module's sequential fuel comes into sync
  (R2E bit 6 then bit 7, the ledger's `synced` and `fuel_in_sync`; at −20 °C at 2.154 and
  2.170 s) the next charges of several ports get no new fuel (0.1 mg) for about one cycle while
  Fuelpw1 stays 48-50 ms: λ 2.0-2.4, misfire, stall. Before B4 the same sync gap happened (10-30 mg
  charges, base run at 2.45-2.62 s at −20 °C) and the 1.2 g film bridged it.
- INFERENCE: what bridged it was the crank pulses' excess, which before the term flooded the
  film and which Ma's term takes away. Ma p. 49 calls most of the missing fuel "stored temporally
  in engine subsystems"; a slow return of the sink would feed exactly this window, but no rate is
  sourced, and the build follows the plan's non-returning sink. Not tuned; reported as a blocker.

### 6.5 The sync gap is the module's own scheduling (FACT)

Labelled EXPERIMENT logs only, read-only: injector pins every 0.25 ms against each port's draws,
A9L at −20 °C, before and after B4. Listing
`emulator/testdata/A9L_lst.txt`, A9L is one bank (8061):
- Without sync (Sync_up_fuel R2E.4 clear) Ibeta is 0 (3036 → 30a5), so each bank's injection
  starts at the PIP edge that ends its count (Inj_pip_cnt1/2, 0x26A/0x26B, 2fcd-2fd6; Piplim 4,
  one injection a PIP over the two banks). Logged: one ON a PIP (28-30 ms at 500 rpm), in firing
  order 1-3-7-2-6-5-4-8.
- At sync, 2f8b-2f96 copies the synced delay into Total_delay1/2 (0x26E/0x26F) and sets
  Fuel_in_sync. The delay is (Injdly + Last_bap) × 2 / [9aaa] − the pulse in 1/32 PIP (2f06-2f23),
  plus one cycle ([9aa8] = 0x100) when that is not positive (2f26-2f28). Logged with B4: 254, the
  49-53 ms pulse (more than two PIP periods at 600 rpm) being longer than the delay.
- Each bank event then finds the start it needs (R52 = Total_delay − (Synctr − slot × 0x20), mod
  0x100, 3051-306a) more than 0x30 (1.5 PIP) away, so 306e-3079 adds two PIP edges to the bank's
  count and sets Ibeta to 0x18. Logged: Ibeta1/2 (0x270/0x271) 24 on every injection after sync,
  and ONs 24 and 47-50 ms apart in turn (one every 1.5 PIP, not every PIP) until the stall. The
  same branch is taken before B4 (Ibeta 24, ONs 7-75 ms apart, 2.389-2.518 s), once Total_delay
  starts at 0; it ends as the pulse shortens (Total_delay 16-37 by 2.6-2.9 s).
- **The plant drops and misassigns nothing.** Every pin pulse is credited to its own port (cyl 8,
  pulse 2.2397-2.2912 s, drawn at 2.2732 s: 79 mg, the 65 % of the pulse before the draw), and the
  cylinder mapping holds: at a warm synced idle each injection ends 187° before its port's intake
  BDC, that is 352° after its firing TDC, which is Injdly's 0x58 × 4° (Injdly 0x180 read 0x5800).
  No plant fix.
- What carries a real 5.0 through the gap is not in the plant now. The pulses the module delays
  still reach their ports a cycle late, so the engine must live for about a cycle on fuel already
  stored. Before B4 that was the flooded film. With B4 the crank excess goes to a sink that never
  returns (6.6).

### 6.6 Where Ma sends the mass Eq. 2.18 removes (re-read 2026-12-01, full text)

- p. 49 (FACT): "the largest portion of the fuel, that 'disappeared' ... is stored temporally in
  engine subsystems, while the rest escaped through the exhaust. The stored portion of the raw
  injected fuel mass will eventually appear in the output measurement, but not in the time window
  of interest."
- His model does not follow that mass. UFF corrects RINJ into CINJ (pp. 54-55), and only CINJ
  enters his mass-conserving τ-X model (pp. 55-56; §5.2.1 p. 126, Eq. 5.4: the stored mass is the
  sum of CINJ less the sum of MBFM). The 20-cycle balance (pp. 72-73) is on CINJ.
- No rate, time constant, split between storage and exhaust, or cited source for either is given.
- So the return is **not built**. Open item: the storage and its return rate. Candidates to read
  are Shayler, Davies and Scarisbrick SAE 971656 (an audit of fuel use in warm-up, storage split
  from exhaust and oil) and Takahashi et al. 2009 (cylinder film 24 % of the first cycle's fuel).

### 6.7 EXIT's run-up criterion

Ma counts the run-up by combustion event. Fig. 2.9 plots speed against "Event", and p. 4 says
"one combustion event can accelerate the crankshaft speed from 200 RPM to 800 RPM almost
instantly". He gives no per-cycle or per-second measure, and only says V-8s have "larger
inertia" (p. 133). The 8 events stand, and the test stays a blocker until B3b. FACT for
comparison: EXIT's first events add about 50-115 rpm each (206, 220, 242, 290, 405, 516 rpm).

### 6.8 Tests that moved

| Test | Before | With B4 | Why |
|---|---|---|---|
| `exit_cold_start_routine_passes` (new) | – | passes | the crank charges burn |
| `exit_leaves_crank_within_the_measured_run_up` (new) | – | **fails**: 7 / 11 events | 6.3 |
| `a9l_starts_on_combustion_from_the_key_at_minus_20` | passes | **fails**: stalls 2.47 s | 6.4 |
| `routines_a9l` `cold_start`, `cold_start_key` | pass | **fail**: stall at −7 °C | 6.4 |
| `key_a9l` `phase_follows_a9l_flags_through_a_cold_start` | fails (crank flicker) | fails: also stalls 4.0 s | 6.4 |
| `fte1_closes_a_crank_pulse_longer_than_a_timer_turn` | passes | passes after the check reads each pin | the long pulse closes on the retry in both (all eight close at 0.884 s before, 0.926 s with B4); the old check needed one 20 ms sample to land in the all-closed gap, 50 ms long before and 2 ms with B4 |
| `ledger_gufb` `engine_config_matches_the_golden` | – | golden rewritten | the film curves and the new field only |

### 6.9 A9L's lean after-start at −7 °C (2026-12-01)

Labelled read-only EXPERIMENT logs: A9L from a −7 °C soak, key held, each intake event of every
port, with the module's Lambse1 (0x20A), Archg (0x252, 2^-24 lb a cylinder), Aisf (0x294),
Atmr1 (0xC8) and Ra1 (0xA1). The same run was made on the parent of 83bf0995, before B4.

**What the module commands (FACT).**
- After crank (Ra1 bit 7 clear at 1.33 s), Lambse1 reads 0.445 to 0.53: the open-loop table
  0x9BF0 less the startup enrichment 0x9C40, at row Atmr1 0 to 1 (4588-4593; the λ assembly
  4690-46df).
- The fuel the module asks for, Archg / (Lambse1 × 14.64), is 39-63 mg a cylinder. The plant
  delivers that within the pulse's lag (inj 40-52 mg at 1.48-1.70 s against 39-46 asked).
- Its own film compensation is off: Aisf (the surface-fuel state, `tf_surface_fuel`, "used after
  the start delay") stays 0 through 2 s.
- So the module asks for a rich mixture, λ about 0.5 on its own air (Archg 300-340 mg against the
  plant's 315-360 mg). It is identical before B4.

**What the plant does to it (FACT; one row is port 2 at 1.536 s with B4).**

| | injected | saturation loss | into film | film out | u loss | film | vapour | λ |
|---|---|---|---|---|---|---|---|---|
| With B4 | 47.2 mg | 4.4 | 31.4 | 10.3 | 2.7 | 299 | 19.0 | 1.21 |
| Before B4 | 48.9 | 0 | 42.5 | 20.5 | 5.9 | 630 | 21.0 | 1.15 |

- Both runs are lean in this phase. Before B4 the speed also fell, from 861 to 617 rpm at
  1.68-1.97 s, at λ 1.14-1.17. It survived the sync gap on a 600 mg film.
- With B4 the film puts back half as much (10 mg against 20 a charge), because it holds half the
  fuel (300 against 630 mg). It was filled from the crank pulses, and the saturation took 47 % of
  each 285 mg crank charge (133 mg a charge).
- **INFERENCE (arithmetic on the logged row):**
  - Without the saturation on this run pulse (+4.4 mg used) the charge burns about 1 mg more:
    λ 1.21 → 1.15.
  - With the old film (630 mg, out 20 mg) and the new v it would burn about 25.6 mg: λ 0.90.
  - So the lean is the crank fuel that never reached the film, not the run pulse's saturation (9 %
    at γ 320 for 45 mg) and not a larger film uptake. The new v sends less of each pulse to the
    film (73 % against 87 %).
- The filling is the refitted law's own transient. At −7 °C, v 0.266 and τ 3.8 s are straight-line
  interpolations between Ma's −15 and 25 °C fits (UNKNOWN between). The film's equilibrium for
  45 mg pulses is about 770 mg; at 300 mg it takes in 28 mg a charge and returns 10.

**The u share (FACT and INFERENCE).**
- u acts in this phase: 2.7-3 mg a charge, 29 % of the film's outflow.
- DAR's unaccounted share (S-DAR97 Fig. 4.3(b)) counts every gram not seen burned. That includes
  what Ma's term removes, so the two overlapped.
- Resolved from the sources by the file's own definition: the plant's steady loss, the saturation's
  share plus the used share's (1 − v) u, equals DAR's reading. This uses DAR's 36 mg pulse at
  1750 rpm (INFERENCE from Fig. 4.3(a), `film-sources.md` 3a), the refitted v and γ.
- Result: u = 0.364 at −15 °C (unchanged in practice), 0.16 at 1 °C (was 0.22), 0 at 16 °C (was
  0.13). At 16 °C the saturation alone removes 10.4 % against DAR's 9.5 %; at 30 mg pulses it would
  be 0.015. From 31 °C up nothing changes.
- Test: `defs_files::every_engine_files_steady_cold_loss_is_darntons`.
- At −7 °C u falls from 0.29 to 0.26, about 0.3 mg more a charge; the re-run logs λ 1.21 at the same row. It is not A9L's fix.

**Conclusion: the module's command plus a missing source. Blocker, not a plant error.**
- The module asks for λ ≈ 0.5 with its own film compensation off (FACT). The plant leans it to
  λ 1.2 while a film fills that the crank no longer flooded (FACT). The same lean phase existed
  before B4 at λ 1.15 (FACT).
- What would settle it:
  1. A measured burned-against-injected trace for a large V8 port in its first 2 s at about −7 °C
     (UEGO or fast FID). Ma's own −10, −5 and 0 °C starts (Table 5.1) exist but are not printed;
     the thesis author's data or SAE 950067's τ and X would close the −15 to 25 °C straight line.
  2. Whether the 5.0's crank fuel is held as port film (which returns) rather than lost: Ma's
     γ is from one I-4 of unknown size, and its scaling with port size is UNKNOWN.
