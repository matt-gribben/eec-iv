# Plan: engine physics from real engine data, fitted hardware, fuel and air, and strategies on foreign engines

**Status:** planned, 2026-11-19. EP0 is built (branch `engine-physics-ep0`, merged `56f3ac5`): `src/defs.rs`, `src/cycle.rs` and the §6 files under `emulator/definitions/`. Nothing after EP0 is implemented. What EP0 proved, FACT (tests in `tests/defs_files.rs`, `tests/cycle_calibrated.rs` and the two modules' unit tests): every file under `definitions/` parses; a build whose engine lacks `induction.manifold_volume` is refused with that field named, and `t4j1-on-boa` is refused for exactly the list in §6; `cycle.rs` reproduces every figure in `run_calibrated.txt` sections [1] to [5] to the digits printed, at the prototype's 1° step (5.0 WOT 3000 RPM MBT 24.5°, idle IMEPg 1.785 / 1.850 / 1.892 bar, TAU search stopping at 1.85, the eight rating rows, the octane and lambda sweeps), and the cost section's step-size rows (point count, IMEPg and its error against 0.25°, pmax, knock onset), which that run made with TAU 1.4 (the prototype default, `proto.rs fast`), not 1.85; the same section's checksum column (IMEPg summed over its 400 000-event workload) at 1°, 4280274.9 (at 2° to 4° the prototype's `cycle_fast` took a full last step past EVO where `cycle.rs`, like the reference `cycle()`, clips it, so `cycle.rs` gives 4221642.0 at 2° against the printed 4221640.5; the timing column is machine-specific); the same input twice is bit-identical; borderline rises with octane at 1° and 2°; one event at 2° (123 steps) costs 10.3 µs in release, best of 20 repeats of 50 000 events on the Xeon W-3223 that measured the prototype's 17.7 µs. Changes from the first §6 text, made while loading: `throttle.cd` gained origin `model`, §6.1 now states the `model` and bare `cal:<catch>` origins, curve axes, SI conversion and override rules, and a vehicle file (`mustang-50-t5-1989`) and an `a9l-stock` build were added. The §6 TOML blocks load as printed (test `the_plans_section_6_examples_parse`).
**Research behind it:** three reports from 2026-11-19, merged here: physics (today's model, a per-event combustion prototype, knock), engines (sourced data for the 5.0 HO, BOA, Cologne 12V, Duratec 25, Zetec and CVH, plus a TOML format), and mismatch (what A9L assumes about its engine and how a foreign engine shows up). Repo sources: [`engine-sim-a9l.md`](../../../research/05-hardware-io/engine-sim-a9l.md), [`a9l-tables-and-idle.md`](../../../research/05-hardware-io/a9l-tables-and-idle.md), [`ignition-by-strategy.md`](../../../research/09-calibrations/ignition-by-strategy.md), `research/10-sources/GUFB.xdf`, `research/10-sources/pdfs/GUFB-strategy-book.txt`.
**Evidence:** `proto.rs` (standalone Rust prototype of the combustion model), `run_calibrated.txt` (every number quoted from it), `xdf_index.txt` (all 810 GUFB.xdf entries) and the example TOML files. They are in [`evidence/engine-physics/`](./evidence/engine-physics/). The numbers the plan depends on are repeated inline.
**Related plans:** [ignition-edis](./ignition-edis.md) (N cylinders, crank-angle scheduler, EDIS, per-strategy plant profile), [definition-workbench](./definition-workbench.md) (ledger, probes, remap), [faults](./faults.md), [ignition-switch](./ignition-switch.md), [ui-polish](./ui-polish.md) (UI copy rules).

**Labels.** Claims carry **FACT** (code file and function, ROM address, a source fetched with a quote, or arithmetic shown), **INFERENCE** (reasoning, recall, a search summary, a prototype fit) or **UNKNOWN**. Design statements (what to build) are proposals and carry no label. `engine.rs` line numbers are for main at 4845bc2. The EDIS work is rewriting that file, so the function names are the stable reference.

---

## 1. Goal

The user's request, verbatim: "I want it to be based on actual engine design / values, intake air density, fuel octane, etc. One goal I have is to run an ECU strategy on an engine it wasn't designed for and see a realistic result (I think this ties in to writing new tunes and modifications to existing ones as well), for example running a Mondeo 2.5 V6 strategy on a 2.9 24v Cossie engine."

That breaks down into four things the emulator must do:

1. **Compute air, λ/AFR, combustion, torque and power from the engine's design.** Inputs are bore, stroke, rod, compression ratio, valve events, manifold and runners, friction, the ambient air (pressure, temperature, humidity) and the fuel (stoichiometric ratio, heating value, RON/MON, ethanol).
2. **Keep three things separate:**
   - what the engine *is*;
   - what parts are *fitted* to it;
   - what the strategy *believes*.

   Running strategy X on engine Y then produces the errors a real swap produces, and no others.
3. **Report the mismatch before, during and after a run,** in the strategy's own terms: Load scaling, KAM cells at the clamp, Lambse pinned, codes, knock margin, and torque against a published figure.
4. **Close the loop for tuning.** Compute the rescale from the definitions, apply it through the workbench remap, and verify that the run then looks matched.

### 1.1 Conflicts between the source reports, and how they are resolved

| Conflict | Decision | Where |
|---|---|---|
| Where geometry and firing order live: the strategy profile (ignition-edis.md) or the engine | Engine. The profile keeps what the strategy expects | §3.1 |
| Throttle body, flywheel, wiring, ROM-derived curves: engine or hardware, copied or referenced | Throttle: hardware. Flywheel: engine. Wiring: strategy `[plant]` channels plus build mapping. ROM curves: referenced as `cal:`, never copied | §3.1 |
| Fidelity: efficiency-factor model (mismatch report) or per-event cycle (physics report) | Per-event cycle, measured at under 5 % cost | §4.1 |
| Friction schema: today's `0.97 + 0.15·kRPM` (engines TOML) or Chen-Flynn (physics) | Chen-Flynn; the old pair stays in the legacy model only | §4.5, §6 |
| 5.0 calibration target: 225 hp / 300 lb-ft or 205 hp / 275 lb-ft | Re-rating, consistent with A9L's Peak_load; both kept in the file | §4.7 |
| Duratec torque: 220 or 224 N·m | 224 N·m at 4250 (Wikipedia, fetched) | §4.7 |
| BOA valve events: prototype 50/50 or BOB manual 62/56 | BOB values as INFERENCE; prototype rerun | §4.7, §6.4 |
| E10: 3.5 % lean (physics) or 4 % rich (mismatch) | About 4 % lean, by arithmetic | §5.4 |
| Scorpio 24v module: EEC-IV or EEC-V | BOA is EEC-IV (EMA-100); EEC-V is the later BOB | §7.5 |
| Stand-in strategy for the Mondeo: ANY1, VET1 or CZAW0/T4J1 | T4J1 for the full V6 example; ANY1 first because E4 profiles it; VET1 once its vehicle is known; A9L on a 5.8 before any of them | §7.5 |
| Non-FACT parameters shown in the UI (ignition-edis.md) or never (ui-polish.md) | Never in the UI; labels in session output and files | §8 |
| Mondeo V6 EEC-IV end date: 1995ish (msns) or 08/96 (fordbook) | Left open (CONFLICT) | §7.5, §12 |

## 2. How it is calculated today, and what is missing

All FACT from `emulator/src/engine.rs`, `EngineSim::physics()` (line 793), unless marked.

| Quantity | Today | What is missing |
|---|---|---|
| Air density | `rho = baro_kpa·1000 / (287.05·(ACT + 273.15))` (809) | No humidity. The ECU's BP input is a fixed `A9L_BP_HALF_PERIOD` (619-620, `harness.rs:96`), 159 Hz ≈ 29.9 inHg, whatever `baro_kpa` is. Altitude changes the air but not what the ECU reads |
| Throttle and idle air | An invented area `0.01 + 0.10·isc_duty + 2.0·throttle^1.5` (808). MAP ratio relaxes towards `area/(area + 1.6e-4·rpm)` with τ = manifold volume ÷ pumped volume | No throttle bore, no orifice equation, no idle-valve flow curve |
| Cylinder air | `rho · displacement · rpm/120 · ve · MAP ratio` (819), with `ve = 0.8` at every RPM (274) | VE does not depend on RPM, cams, runners, residual gas or back-pressure |
| MAF signal | Throttle plus manifold filling, never negative, lagged 15 ms, then turned into a voltage by **inverting the ROM's own MAF curve** (`MAF_CURVE` 74, used at 961) | The meter is always exactly the strategy's meter |
| ECT/ACT signals | Inverse of the ROM thermistor curve (`THERMISTOR` 69, used at 964) | The sensor is always exactly the strategy's sensor |
| Fuel | Each injector's HSO width, less the **ROM's** dead time (`INJ_OFFSET` 136, used at 742), through the **ROM's** two-slope model (287-289, used at 759) | Editable flow (`injector_*`) but not dead time. No regulator or fuel-pressure model |
| λ / AFR | Per bank: air ÷ (fuel × burned × 14.64). "burned" is a steady cold loss of up to 30 % at −7 °C, none at 80 °C (`cold_fuel_loss`, 833). Since the cold-start plant (2026-11-27): the port film of §4.4, the engine file's curves | Stoichiometric ratio fixed at 14.64. No ethanol |
| Exhaust and EGO | λ delayed 40 ms plus one cycle. Thermactor air leans it by a fixed `air_injection` = 0.35 (850). EGO "hot" after a fixed 15 s | No gas temperature, no misfire oxygen |
| Torque | `88 N·m per g of air per cycle × f_spark × f_λ` (865-876). 88.4 = 43 MJ/kg ÷ 14.7 × 0.38 ÷ 4π (FACT, arithmetic). `f_spark = 1 − ((adv − MBT)/40)²` with an invented MBT = 25 + 15·(1 − MAP ratio). `f_λ = 1 − 1.2(λ − 0.9)²` inside λ 0.5-1.6; below λ 0.5 a straight line from f_λ(0.5) to 0 at λ 0.3 (`mixture_efficiency`, INFERENCE; EDIS E4 branch review; from the first firing since the cold-start plant, where λ is the vapour mixture). Since the cold-start plant f_λ is the mean over every cylinder of its latest charge's f_λ (a cylinder with no fuelled charge, or its fuel cut, gives 0), not f_λ of the banks' mean λ | Efficiency does not depend on compression ratio, burn rate, chamber or charge. **No knock, no octane** |
| Losses | FMEP = 0.97 + 0.15·kRPM bar, plus pumping (1 − MAP ratio) bar (877-878) | Not per engine. Source of 0.97/0.15 UNKNOWN |
| RPM | `ω += (combustion + starter − loss − clutch) / inertia · dt` every 1 ms. Since the cold-start plant, in Crank too, with the engine file's starter curve (§6.1) | Inertia from the engine file's `friction.inertia` since 2026-11-27 (`cold-start-fixes.md`); where the file leaves it UNKNOWN (the 4.0, the 3.8 SC, the YB) the plant runs on its stand-in `INERTIA_STAND_IN_KGM2`, 0.25 kg·m². No file's figure is sourced yet (the 5.0 and 4.6 give 0.25, the 2.5 Duratec 0.16, all placeholders) |
| Coolant heat | 244 W per kg/h of air (928), which is 29.6 % of fuel heat at λ 1 (FACT, arithmetic: 1 kg/h air carries 68.3 g/h fuel = 824 W) | Not tied to combustion |
| Power | Not computed. Routines see only `torque` (`routine.rs:828`) | hp = torque × ω, nowhere reported |

**In short:**
- AFR is real, because it comes from the ECU's actual injector pulses against the simulated air (FACT).
- Torque, MBT and the λ effect are invented curves scaled so that A9L idles and drives plausibly (FACT).
- Nothing in the torque path knows bore, stroke, compression ratio, cam timing or octane (FACT).

**How far off it is at WOT** (FACT, calculation, with f_spark = f_λ = 1, ISC 0, ACT 25 °C so ρ = 1.184 kg/m³):

| RPM | MAP ratio | Air per cycle | Combustion | Loss | Net torque | Power |
|---|---|---|---|---|---|---|
| 3200 | 0.797 | 3.73 g | 328 N·m | 65 N·m | **263 N·m** | 118 hp |
| 4200 | 0.749 | 3.51 g | 308 N·m | 73 N·m | **236 N·m** | 139 hp |

- Against the 1987-92 rating (406.7 N·m, 225 hp) that is 65 % and 62 %.
- Against the re-rating (372.9 N·m, 205 hp) it is 71 % and 68 %.
- The cause is the airflow, not the 88 N·m/g constant (INFERENCE). The invented throttle keeps WOT MAP well below baro, and VE is constant.
- Rated BMEP plus about 1.5 bar FMEP implies about 92 N·m/g, so 88 is reasonable (INFERENCE).

**The structural problem for the user's goal (FACT, from the rows above):** the MAF curve, thermistor curve, dead time, injector slopes and BP frequency in the plant all come from the A9L ROM. A mismatch between strategy and hardware therefore cannot appear today, whatever engine is configured.

## 3. Layers: engine, fitted hardware, strategy assumptions, vehicle, environment

| Layer | Owns | File |
|---|---|---|
| **Engine** (physics) | Cylinders, bank angle, bore, stroke, rod, compression ratio, firing order, bank membership, valves and valve events, intake manifold volume and runners, VE model, combustion parameters (burn reference, heat-transfer multiplier), friction (Chen-Flynn), rotating inertia including flywheel, thermal mass, published ratings; forced induction (a `[boost]` section: Roots blower or turbocharger, intercooler, wastegate or bypass; boost plan D1) | `definitions/engines/<id>.toml` |
| **Hardware** (fitted parts) | Throttle body (bore, shaft, Cd curve, closed leak), idle valve curve, MAF meter (transfer, τ, pulsation), injectors (flow at rated pressure, dead time against volts), fuel regulator, exhaust back-pressure, thermistors, TPS swing, BP/MAP sensor, EGO count and heater, ignition module (TFI, EDIS-4/6/8, ECM-driven coils) and trigger wheel, knock sensor, air pump, EGR/EVP | `definitions/hardware/<id>.toml`, with `fits = <engine-id>` |
| **Strategy assumptions** | What the calibration believes: SARCHG/Engdisp, NUMCYL, DEGPIP, PIPsC, injector slopes, breakpoint, offset, cranking PW, MAF transfer, thermistor curve, TPS thresholds, ITHBMA, fn9256, Air37, Peak_load fn9C90, MNPIP, rev limits, Lammin/Lammax, MINADP/MAXADP, Kihp, Hphidres. Plus the I/O map (pins, HSO tick, RAM addresses) | The strategy's definition ledger, `[plant]` and `[engine]` sections |
| **Vehicle** | Clutch, gears, final drive, tyres, mass, CdA, driveline efficiency, accessories' drive ratios | `definitions/vehicles/<id>.toml` (today's `EngineConfig` tail, e.g. `final_drive` 2.73, FACT `engine.rs:302`) |
| **Environment** | Baro, ambient and intake temperature, relative humidity, fuel (grade, RON, MON, ethanol share) | Session settings, not files |
| **Build** | Strategy + engine + hardware + vehicle, plus overrides and wiring | `definitions/builds/<id>.toml` |

**Design rule:** the plant produces sensor signals from the hardware layer and fuel from the injector definition. Strategy assumptions never feed the plant. Today the code does the opposite (FACT: `engine.rs` 742, 759, 961, 964).

**Matched default.** When no hardware file is given, the build uses "hardware as the strategy describes it": every curve is `origin = "cal:<strategy>@<addr>"`, resolved from the ledger, and the air pump keeps today's 0.35 fraction. This reproduces today's numbers exactly, so the A9L tests keep passing; **the A9L tests always run on this matched default.** The open-loop λ ÷ Lambse ≤ 2 % test (`tests/engine_a9l.rs`) becomes the definition of "matched".

The 5.0 hardware file in §6.3 is a separate build. Its thermistor curve is a part curve covering only 20-120 °C, so a build that uses it is refused below 20 °C until the cold rows are sourced (the source's cold rows disagree with the ROM and were dropped).

### 3.1 Ownership decisions (conflicts between the reports, resolved)

| Item | Reports said | Decision and why |
|---|---|---|
| Geometry and firing order | ignition-edis.md "Per-strategy plant profile" puts them in the strategy's profile (FACT). Physics and mismatch reports move them to the engine | **Engine owns them.** In the profile they would tie the engine to the ROM, and "strategy X on engine Y" could not be expressed. The profile keeps what the strategy *expects*: PIPsC, DEGPIP, NUMCYL, ignition output kind (SPOUT, SAW or coil drivers), HSO tick. **Amendment to ignition-edis.md:** "A profile also gives the ignition kind, geometry and firing order" becomes "A profile gives the ignition output the strategy drives and the cylinder count it expects; geometry and firing order come from the engine definition." |
| Throttle body | Engines report: `[induction]` in the engine file. Physics: installation | **Hardware.** It is a bolt-on that tuners change; the XDF says to alter ITHBMA "when the throttle body has been changed" (FACT, GUFB.xdf) |
| Flywheel inertia | Today one 0.25 kg·m² "including flywheel and clutch" (INFERENCE, `engine.rs`) | **Engine** (rotating assembly including flywheel). Vehicle owns the clutch onwards. A lightened flywheel is an override |
| Wiring (which HSO channel drives which injector or coil) | Mismatch: hardware. EDIS plan: strategy `[plant]` | **Strategy `[plant]`** names the channels; the **build** maps channel to physical cylinder (default: by cylinder number). A swap harness is then a build-file `[wiring]` entry |
| ROM-derived curves (MAF, dead time, idle valve) | Engines report copied arrays into the hardware file and flagged it as wrong | **Referenced, not copied.** The hardware file says `origin = "cal:A9L@0x8DE2"`; the loader takes the values from the ledger. A `cal:` curve is INFERENCE as a description of the real part |
| Module input networks (pull-ups, EGO amplifier) | Engines report | Strategy/module `[plant]` (they are inside the ECU) |

## 4. Physics design

### 4.1 Fidelity choice

| Option | For | Against |
|---|---|---|
| A. Mean-value with efficiency factors. Mismatch report §3.2: η_i = k·(1 − r_c^(1−γ)), a burn-duration MBT, spark and λ factors | Cheapest | MBT, knock-limited spark and octane sensitivity have to be painted in per engine. That defeats the cross-engine goal |
| B. Crank-angle everything, gas exchange included | Most complete | Sub-degree steps through every 1 ms step. The parameters (port flow coefficients, wave dynamics) do not exist for these engines |
| **C. Hybrid (chosen)** | MBT, λ and dilution effects, knock-limited spark, octane sensitivity, peak pressure, EGT and wall heat all come out of geometry and compression ratio. Measured cost under 5 % (§4.6) | More code; needs a per-engine burn reference and a heat-transfer multiplier |

The hybrid works like this:
- **Breathing** stays mean-value at 1 ms: throttle, idle valve, manifold, EGR, VE.
- **At each spark event,** that cylinder's trapped charge is integrated once from IVC to EVO with a single-zone first-law model, using Wiebe heat release, Woschni wall heat and a Livengood-Wu knock integral on the end gas.

Option A loses because its outputs are the things the user wants predicted (INFERENCE).

### 4.2 Breathing (every 1 ms)

**Built for charged engines (boost plan B1-B5).** The components below exist in
`src/induction.rs` as control volumes (filter box, compressor or blower outlet, intercooler,
manifold, exhaust manifold and turbine outlet) with compressible orifices, solved by a
linearised-implicit 1 ms step (`docs/plans/boost-model.md` D4). **A naturally aspirated engine
breathes through the same components since N1 (`docs/plans/na-breathing.md`, 2026-11-27)**: the
filter, the throttle and idle valve as orifices, the manifold, pumping with the pressure-ratio
term and exhaust back-pressure, on its engine file's `[induction]` keys. The legacy divider is a
labelled PLACEHOLDER for an engine file that gives none. Still EP3's: efficiency against engine
speed, the plate-angle area law, residual gas, moist air, EGR as gas, meter pulsation.

**Moist air.**
- Water vapour pressure: `p_v = RH · p_sat(T)`, with Magnus `p_sat = 610.94·exp(17.625·T_c / (T_c + 243.04))` Pa (INFERENCE, recalled constants).
- Dry air density `ρ_d = (p − p_v)/(287.05·T)`; vapour `ρ_v = p_v/(461.5·T)`.
- Combustion and λ use **dry** air. The MAF meter reads **moist** mass.
- At 20 °C and 50 % RH that is about 0.7 % lean (INFERENCE, calculation: specific humidity ≈ 0.622·1.17/100.1 ≈ 0.0073).

**BP input follows baro.** The BP frequency becomes the inverse of the BP sensor transfer (hardware), fed from `baro_kpa`. At the default 101.3 kPa it must equal today's `A9L_BP_HALF_PERIOD`.

**Throttle as a compressible orifice.** INFERENCE: the standard isentropic-orifice form (Heywood App. C; Hendricks; Guzzella & Onder).
- `ṁ = Cd(α)·A(α)·p0/√(R·T0)·Ψ(pr)`, with pr = p_man/p0.
- Subcritical: `Ψ = √(2γ/(γ−1)·(pr^(2/γ) − pr^((γ+1)/γ)))`.
- Choked at pr ≤ 0.528 (γ 1.4): `Ψ = √γ·(2/(γ+1))^((γ+1)/(2(γ−1)))`.
- Plate area: `A = (πD²/4)·(1 − cos(α + α0)/cos α0)`, less the shaft blockage (INFERENCE, recall).
- Cd is a hardware curve, about 0.6-0.85 against angle (INFERENCE).
- **Closed-throttle leak anchor (FACT, ROM):** A9L assumes 0.55 lb/min past the closed plate (ITHBMA [0x902E] = 2253). The failed-MAF table T9102 gives 0.40-0.45 lb/min at 500-700 RPM. Size the default leak area for about 0.5 lb/min at warm idle.

**Idle valve.**
- The default flow curve is the strategy's own fn9256, read backwards (FACT values): 10 % duty gives 0; 39 % gives 0.25 lb/min; 57.5 % gives 0.75; 100 % gives 2.35 lb/min.
- Run it as an orifice with that effective area × Ψ(pr), so it varies with baro the way the strategy's Bp/239 correction expects.
- The real valve's curve is UNKNOWN; it is a hardware curve.

**Manifold.**
- Isothermal filling (Hendricks & Sorenson three-state MVEM, SAE 900616; INFERENCE, recall): `dp_m/dt = (R·T_m/V_m)·(ṁ_thr + ṁ_isc + ṁ_egr − ṁ_cyl)`. `T_m` relaxes towards ACT plus heat soak.
- Stability (FACT, calculation): the shortest τ = V_m ÷ pumped volume.
  - 5.0 with a 4 L manifold at 6000 RPM: τ ≈ 19 ms.
  - A 2 L plenum on a 2.9 at 6500 RPM: τ ≈ 14 ms.
  - Explicit Euler at 1 ms is stable. Use a semi-implicit update anyway.
- The MAF sees throttle + idle (+ PCV) flow, not cylinder flow. That gives the tip-in overshoot A9L's Archfg filter expects (already true today, FACT).
- Pulsation over-read at low RPM and high load is a hardware curve. The ROM's backflow table T9BA0 corrects up to ×1.047 (FACT).

**Volumetric efficiency** (Guzzella & Onder form; INFERENCE, recall):
- `η_v = η_v0(n)·[(r_c − (p_e/p_m)^(1/γ)) / (r_c − 1)]·(T_m / T_charge)`.
- The pressure-ratio term makes VE fall at idle as residual gas backflows.
- `η_v0(n)` is either a per-engine VE map, or a parametric shape with a valve Mach-index roll-off and one runner-tuning peak at `n ≈ c·a/L_runner`.
- The level is fitted to published peak torque and power. **The plan does not promise a VE curve from bore, stroke and valves alone** (INFERENCE: the literature uses those for shape, not level).

**VE anchors:**
- 5.0 at the re-rating (372.9 N·m at 3000 RPM) needs VE 0.874 at 100 kPa / 303 K, which is Load 0.82 (FACT, prototype run).
- A9L's Peak_load fn9C90 interpolates to 0.81 at 3000 RPM (FACT values: 1000 RPM 0.675, 2000 0.725, 3500 0.855, 5000 0.79).
- The agreement is a consistency check only. It depends on the friction choice and on Peak_load meaning real WOT load (INFERENCE).
- Idle: the ROM's 0.75 lb/min at 672 RPM needs about 22 kPa MAP at VE 0.8, or 30-36 kPa at VE 0.6-0.5 (FACT, prototype calculation). The commonly reported 18-21 inHg idle vacuum implies idle VE about 0.5-0.6 (INFERENCE).

**Residual gas, EGR, back-pressure:**
- Residual fraction uses the Fox, Cheng & Heywood shape (SAE 931025; INFERENCE, recall) when valve events are known. Otherwise two fitted values (idle, WOT) in the engine file's `[model]`.
- Typical values: 3-6 % at WOT, 15-25 % at idle (INFERENCE).
- EGR: an orifice from the exhaust, with area from the existing EVP position model. It adds to dilution.
- Exhaust pressure: `p_e = baro + k·ṁ²`, with 5-15 kPa at WOT for stock systems (INFERENCE).
- Charge heating: 10-30 K, less at high flow. Fuel evaporation cools by a fraction of h_vap/cp (INFERENCE).

### 4.3 Combustion (one closed-cycle pass per spark event)

As in `proto.rs` `cycle_fast()`.

**Trapped charge:**
- Air from η_v at IVC; fuel from that cylinder's port film (§4.4); residual/EGR fraction x_r.
- `T_ivc = (1 − x_r)·T_fresh + x_r·T_res`, `p_ivc = m·R·T_ivc/V_ivc`.
- Slider-crank volume from bore, stroke, rod and r_c.

**Energy equation, IVC to EVO** (single zone, ideal gas):
- `dp = [(γ−1)(dQ_comb − dQ_wall) − γ·p·dV]/V`.
- γ(T) = 1.392 − 8.13e-5·T (INFERENCE, recalled linear fit).

**Wiebe heat release:**
- `x_b = 1 − exp(−a·((θ − θ_spark)/Δθ)^(m+1))`, with a = 5, m = 2 (INFERENCE, textbook defaults).

**Burn angle** (Hires-style; INFERENCE, the 2/3 exponent is recall):
- `Δθ = Δθ_ref·(N/3000)^(1/3)·[(ν/S_L)/(ν/S_L)_ref]^(2/3)`.
- Evaluated at the motored-TDC state, so spark only phases the burn.
  - FACT, prototype runs: evaluating at the spark instant made the burn so spark-sensitive that MBT came out wrong.
- Laminar flame speed: Metghalchi & Keck for gasoline, S_L0 = 0.2758 − 0.7834·(φ − 1.13)² m/s, with the T, p and dilution (1 − 2.06·x_d^0.77) factors (INFERENCE, recalled constants).
- Engine design enters through Δθ_ref (INFERENCE calibration values):
  - 62° for the 2-valve wedge (5.0);
  - 50° for 4-valve pent-roof (BOA, Duratec).

**Heat release:**
- `Q = m_air/AFR_s·LHV·0.97·f_rich(λ)`.
- Lean: 1/λ of the stoichiometric energy.
- Rich: `1 + 0.5r − 2r²` with r = 1 − λ. INFERENCE fit; it puts best power at λ 0.85-0.9.

**Woschni wall heat:**
- `h = C·3.26·B^−0.2·p[kPa]^0.8·T^−0.55·w^0.8`.
- `w = 2.28·S_p + 3.24e-3·(V_d·T_ivc/(p_ivc·V_ivc))·(p − p_mot)`.
- C1 = 2.28 and 3.26 match libICEpost's defaults (FACT). libICEpost writes T^−0.53; −0.55 is the recalled Heywood statement (INFERENCE). Pick one and cite it in code.
- The engine multiplier C = 0.6 (INFERENCE, fitted). Unscaled Woschni gave 27-44 % of fuel heat to the walls at idle and an idle MBT of 10-15° (FACT, prototype runs). That would invert A9L's idle-spark loop (§9).

**Misfire and partial burn** (INFERENCE rules):
- No heat release outside λ 0.5-1.6, or if the 0-100 % burn exceeds 150°.
- Misfire probability ramps from 0 at a 110° burn to 1 at 150°, drawn from an xorshift seed kept in the `Clone` state, so runs stay deterministic.
- Partial burn emerges when combustion is unfinished at EVO.
- Unburned O₂ goes to the EGO, so a misfire reads lean.
- The flame-speed fit is not valid beyond φ ≈ 1.5, so the rich limit is a parameter.

**What comes out** (FACT, `run_calibrated.txt`):

| Case | Result |
|---|---|
| 5.0 WOT 3000 RPM | MBT 24.5°, 50 % burned at about 7° ATDC (INFERENCE: matches the usual 8-10° ATDC rule) |
| 5.0 WOT 2600 / 3500 / 5000 RPM | MBT 23.5 / 25.5 / 31°. A9L's stock WOT spark (fn9504) is 22.5 / 22 / 26° (FACT), i.e. 1-5° retarded from MBT |
| 5.0 idle, 672 RPM, 126 mg/cyl, x_r 0.15 | MBT 35.5°; IMEPg 1.785 / 1.850 / 1.892 bar at 20 / 25 / 30°. Torque rises from 20° to 31°, which A9L's idle loop relies on (Spkmul up to 124/128 of the 31° base, FACT) |
| 2000 RPM part load, x_r 0.05 to 0.30 | MBT 30.5° to 54.5°, IMEP falls: the mechanism behind EGR spark tables |
| λ sweep, 5.0 3000 RPM | Best IMEP at λ 0.85-0.90 (11.18 bar); 10.87 at λ 1; 7.13 at λ 1.5; misfire at 1.7 |

### 4.4 Fuel delivery

**Fuel film:**
- Aquino x-τ per port, with the port and cylinder-wall extension (SAE 961186; INFERENCE, recall).
- FACT: Aquino's paper (SAE 810494) was on the Ford 5 L central fuel injection engine. Its model was "linear, first-order … a boiling time constant, and a percent impaction parameter".
- Typical values: X 0.2-0.6; τ 0.1 s warm to 1-3 s cold (INFERENCE).
- The film must settle inside the open-loop test's 3 s, so cold τ ≤ about 1 s.

**Built (cold-start plant, 2026-11-27; research `fte1-cold-start-v4r.md` §5.2-5.4).** Fuel is counted by opening: each injector opening delivers its two-slope fuel, less one dead time, into the port of every cylinder its signal feeds, as it flows; each cylinder takes what its port holds as its charge at its intake point (BDC 180° before its firing TDC, injector N feeding cylinder N: both INFERENCE, the ledger names neither). Each port has an x-τ film with a cold unburned share, three curves against coolant in the engine file's `[plant]` (§6.1):

```
out      = F / tau(T)                 film leaving the wall (only while the crank turns)
vapour   = v(T) * i + (1 - u(T)) * out   joins the next charge and burns
dF/dt    = (1 - v(T)) * i - out
unburned = u(T) * out                 reaches the cylinder, does not burn
lambda   = air of the cylinders that have drawn fuel / (vapour * stoich)   per bank, for the sensors
f_lambda = mean over all cylinders of mixture_efficiency(charge air / (charge vapour * stoich))
```

- Steady state burns 1 − (1 − v)u of the fuel, so one mechanism gives the crank behaviour and the steady cold loss; `cold_fuel_loss`, `cold_fuel_ref_c` and `warm_fuel_c` are gone.
- v(T): 1 − X from Colechin 1996 (Aquino X, 30-80 °C, single-spray injector; 0.47 at 80 °C, held above). Warm, the film's outflow burns (u → 0), so the steady mixture is the fuel delivered and only transients see the film. 16 °C: Shayler, Isaacs and Ma 1992 via Darnton 1997. −25 to −15 °C: the plant's film law fitted per cycle to Qi Ma 2005's measured cold starts of a production PFI four (INFERENCE; the running-pulse share, about twice the first cycle's); −30 °C carried 5 °C past the coldest test; −10 to 0 °C interpolated (`evidence/cold-start/film-sources.md` §6). The plant has no fall of v with injected mass, so a cold crank shot's vapour is overstated by about two.
- τ(T): Colechin 1996, 30-80 °C, measured at 1000 rpm only. −25 to −15 °C: fitted to Qi Ma 2005 as v (6.0 s pooled, holding only with u 0.36: the data fix τ / (1 − u)); −30 °C held at 6.0 s; −10 to 0 °C log-linear to the 30 °C point (INFERENCE, `evidence/cold-start/film-sources.md` §6). The engine file's `fuel_film_ref_rpm` (1000) holds it in engine cycles: τ = τ(T) × 1000 / rpm (INFERENCE from Locatelli 2004, ETH thesis, p. 98 and Fig. 4.21: Simons' measured per-cycle film retention changes little from 1000 to 3000 rpm at high load, so τ in seconds falls about as 1/rpm; applied above 3000 rpm unsourced; below 1000 rpm, at cranking and idle speed, τ(T) is held in seconds: nothing sourced stretches it there, and FTE1's own film model holds its time constant in seconds from 700 to 4000 rpm, so τ = τ(T) × 1000 / max(rpm, 1000); with the stretch below 1000 rpm FTE1's 90 °C catch was 0.13 s slower and VET1 stalled at −30 °C, `cold-start-fixes.md` F1). With τ in seconds at every speed the film at 5500 rpm full load held about 1.3 g per port and, after a tip-out, emptied into the closing-throttle charges at λ 0.09-0.37 and stalled T4J1. Without the key, τ(T) seconds at every speed.
- Torque is per cylinder: each cylinder burns its own latest charge, so a fuel cut on one bank (VET1's half fuel, every other injection) gives half the torque, and a flooded cylinder does not borrow from a lean one.
- u(T): Darnton 1997's fuel unaccounted for from a −15 °C start on the production EEC-IV strategy taken as (1 − v)u, an upper bound.
- Sources and readings: `docs/plans/evidence/cold-start/film-sources.md`. An engine file without the three curves has no film: v = 1, every gram burns in the charge it was injected for.
- Fuel delivered with the crank stopped (a key-on prime) stays in the port and its film until the first intake; the film does not flow out with no air through the port (INFERENCE). The ports empty when the key goes off or the CPU is rebuilt.
- Open-loop tests that compare λ with LAMBSE turn the film off (`EngineConfig::fuel_film = None`), as they set `cold_fuel_loss` to 0 before.

**Injectors:**
- Flow at the fitted regulator pressure: `flow × √(Δp/Δp_rated)·√(ρ_fuel/ρ_rated)` (INFERENCE, square-root law).
- Dead time is a hardware curve against volts.
- The ECU's slopes stay in the strategy ledger, so mismatched injectors produce the λ error a tuner has to correct.

### 4.5 Torque, friction, power

**Indicated work:**
- Each event's gross closed-cycle work (IVC to EVO, IMEPg × V_d per cylinder).
- It is spread over that cylinder's expansion stroke, about 180° from TDC, **not applied as a lump.**
- At idle one event is about 111 J against about 620 J of stored energy (FACT, calculation: ½ × 0.25 × 70.4²). Lumped into one 1 ms step that is a jump of about 58 RPM.
- The tests need an idle band under 80 RPM, and ECU RPM within 15 of the engine.

**Friction (Chen-Flynn):** `FMEP = A + B·p_max + C·S_f + D·S_f²`, with `S_f = ω·S/2`.
- The form and example values (A 0.3, B 0.006, C 0.05, D 8.5e-4) are FACT from x-engineer. The prototype uses B 0.006, C 0.05, D 0.001.
- **A (friction plus accessories) comes from the warm idle balance:** the ROM's 0.75 lb/min at 672 RPM and about 20° must give zero net torque in neutral.
- That gives A = 0.81 bar at idle VE 0.8, 0.88 at VE 0.6, and 0.94 at VE 0.5 (FACT, prototype run). So the idle pumping term carries the idle-VE assumption.
- **0.81 is provisional.** The breathing model (EP3) is expected to give idle VE 0.5-0.6 and 30-36 kPa MAP, and A is then refit from the same balance (expected 0.88-0.94). The engine file carries whichever value the current breathing model was fitted with.
- This **replaces** today's `0.97 + 0.15·kRPM`. The engines report's TOML carried the old pair. The schema carries the Chen-Flynn coefficients instead (§6), and the old pair survives only in the legacy model.

**Accessories** are separate torques:
- alternator (from the electrical load; ties to Vbat);
- power steering;
- A/C compressor (A9L's idle feed-forward adds Acppm = 102 for A/C, FACT);
- mechanical fan.

**Outputs:**
- Brake torque = spread gross indicated torque − pumping − friction − accessories, where pumping is `(p_e − p_m)·V_d/(4π)` from the modelled exhaust and manifold pressures. It is counted here and nowhere else.
- Power = torque × ω, reported in kW, hp and PS.
- BMEP = 4π·T/V_d.
- Wheel torque and power come from the vehicle layer's gear, final drive and driveline efficiency.

### 4.6 Per-step algorithm and cost

It slots into today's `step()`: measure, run_mode, schedule, physics, drive_inputs.

1. `measure`: as today, plus per-cylinder spark events from ignition-edis's `SparkEvent { cyl, adv_deg, .. }` and injector pulses per channel mapped to cylinders through the build wiring.
2. Moist-air properties from the environment.
3. Flows: throttle orifice, idle valve, EGR, cylinder mean flow from η_v. Manifold ODE. MAF meter on throttle + idle flow, through the **hardware** transfer.
4. Crank angle advances. Each IVC in the step traps a `Charge` for that cylinder.
5. Each spark in the step runs `cycle_fast(pre, charge, adv) → CycleOut`. Then apply misfire, knock intensity, the knock sensor front end and damage, and push the work to the spreader.
6. Torque: integrate ω (vehicle model unchanged).
7. Exhaust: per-bank burned-gas λ (misfire O₂ included), blowdown temperature `T_EVO·(p_e/p_EVO)^0.25` → pipe → EGO heater and catalyst, through the existing transport ring.
8. Thermal: coolant += wall + port share + friction share − radiator.
   - The closed-cycle wall loss is only 6-7 % of fuel heat at WOT and 14 % at idle (FACT, run).
   - Fit `k_port` and `k_fric` so warm idle and light load still give about 30 %, or the 5-20 min warm-up test moves (INFERENCE).
9. `drive_inputs`: sensors from hardware curves; BP from baro; knock input.

**Cost** (FACT, `./proto fast`, Xeon W-3223 3.5 GHz, log-domain powers and per-engine volume/area tables):

| Step | Steps per event | ns per event | IMEPg error vs 0.25° |
|---|---|---|---|
| 1° | 246 | 25,600 | −0.84 % |
| **2° (chosen)** | 124 | 12,700-17,700 | −1.96 % |
| 4° | 63 | 6,500-7,400 | −4.16 % |

At about 7× real time the budget is 143 µs of wall time per emulated ms.
- V8 at 6000 RPM: 0.4 events/ms, 5-7 µs, a 3.5-5 % slowdown.
- V6 at 6500 RPM: 0.33 events/ms, 3-4 %.
- Idle: under 1 %.
- The breathing step costs a few hundred ns (INFERENCE).

The 2° error is systematic and smooth, so it is absorbed by calibration as long as the step is fixed per build (INFERENCE). A Heun corrector would make 4° about as good as 2° (INFERENCE).

**Determinism and snapshots:**
- Same input gives bit-identical output (FACT, prototype test).
- `ln`/`exp`/`powf` may differ in the last bit between x86 and aarch64 libm (INFERENCE). That is not new: today's code already uses `powf` and `tanh`. Same-machine snapshot restore stays exact.
- Per-engine precompute lives in an `Arc<EnginePre>`, which is std, `Clone` and immutable.
- Optional cache: quantise inputs (RPM to 10, charge to 0.25 %, spark to 0.25°, λ to 0.002, dilution to 0.002) and **always** evaluate on the quantised values. A hit then returns exactly what a miss computes, so results do not depend on cache contents.

```rust
pub struct EngineDef { cylinders: u8, firing_order: Vec<u8>, banks: Vec<u8>, bore_m: f64, stroke_m: f64,
    rod_m: f64, cr: f64, valves_per_cyl: u8, cam: CamEvents, ve: VeModel, manifold_l: f64, runner_m: Option<f64>,
    burn_ref_deg: f64, wiebe: (f64, f64), heat_mult: f64, knock_tau_mult: f64, residual: Residual,
    friction: ChenFlynn, inertia: f64, thermal: Thermal, misfire: MisfireLimits, ratings: Ratings }
pub struct Hardware { throttle: Throttle, isc: Curve, maf: MafMeter, injectors: Injector, fuel_reg: FuelReg,
    exhaust: Exhaust, thermistor: Curve, tps: Tps, bp: Curve, ego: Ego, ignition: IgnitionHw,
    knock_sensor: Option<KnockSensor>, air_pump: Option<AirPump>, egr: Option<Egr> }
pub struct Fuel { stoich: f64, lhv: f64, ron: f64, mon: f64, k_oi: f64, h_vap: f64, density: f64 }
pub struct Environment { baro_kpa: f64, temp_c: f64, rh: f64, fuel: Fuel }
pub struct Plant { pre: Arc<EnginePre>, hw: Arc<Hardware>, man: Manifold, cyl: Vec<Cyl>, exh: Vec<Bank>,
    knock: KnockFrontEnd, spread: TorqueSpreader, rng: u64, thermal: ThermalState }   // all Clone
pub struct CycleOut { imep_g: f64, pmax: f64, knock_ki: f64, t_evo: f64, p_evo: f64, q_wall: f64, xb_evo: f64, misfire: bool }
```

The old model stays behind a `legacy` switch until every test in §9 passes on the new one.

### 4.7 Calibration against published figures

The prototype solver finds the VE needed at min(MBT, borderline) spark, λ 0.85, 100 kPa / 303 K, exhaust 108 kPa (FACT, run):

| Engine and rating | VE needed | MBT / borderline | FMEP | p_max | Blowdown EGT |
|---|---|---|---|---|---|
| 5.0, re-rating 275 lb-ft @ 3000 | **0.874** | 24.5 / 26.0 | 1.88 bar | 55 bar | 876 °C |
| 5.0, re-rating 205 hp @ 4200 | 0.853 | 28.5 / 40.5 | 2.24 | 52 | 896 °C |
| 5.0, 1987-92 300 lb-ft @ 3200 | 0.942 | 23.5 / 24.5 | 1.97 | 59 | 858 °C |
| 5.0, 1987-92 225 hp @ 4200 | 0.917 | 27.5 / 35.0 | 2.27 | 57 | 874 °C |
| BOA 275 N·m @ 4500 (ON 91) | **1.035** | 18.5 / 22.5 | 2.40 | 76 | 817 °C |
| BOA 195 PS @ 5750 | 0.949 | 22.0 / none | 2.77 | 68 | 848 °C |
| Duratec 220 N·m @ 4250 | 0.973 | 18.5 / 24.0 | 2.43 | 70 | 832 °C |
| Duratec 170 PS @ 6250 | 0.924 | 23.0 / none | 3.18 | 66 | 857 °C |

**5.0 calibration target: the re-rating (205 hp / 275 lb-ft).**
- Its VE agrees with A9L's own Peak_load (consistency only).
- The 1987-92 figures (225 hp @ 4200, 300 lb-ft @ 3200: FACT, Steeda) need VE 0.94.
- Both are kept in the engine file. The model choice is `calibrate_to = "rerated"`.
- Still open:
  - the re-rating year, 1992 or 1993 (CONFLICT between sources);
  - whether Ford changed only the measuring method (forums disagree);
  - the RPM of the re-rated peaks, 3000 and 4200 (INFERENCE: given in the physics report from Steeda/LMR; the engines report found no RPM).
- The physics report's "273 lb-ft" is a typo for 275.

**Duratec torque:** 224 N·m at 4250 RPM (FACT, Wikipedia "Ford Duratec V6 engine", fetched this session: "170 hp (127 kW) at 6,250 rpm and 165 lb⋅ft (224 N⋅m) of torque at 4250 rpm"). The prototype row used 220 and will be re-run at 224.

**BOA and Duratec rows are illustrative:**
- Their rod lengths, burn reference, friction and throttle sizes are INFERENCE or UNKNOWN.
- The prototype ran the BOA with placeholder valve events, IVC 50° ABDC and EVO 50° BBDC (FACT, `proto.rs:342`). The BOB-derived 62° / 56° (§6) are the better guess and the run must be repeated with them.
- BOA VE 1.035 at 4500 means one of three things: an optimistic rating, real intake tuning, or wrong friction or burn values for that engine. UNKNOWN which.

### 4.8 Narrowband EGO sensors (added 2026-11-19)

The ECU only ever sees narrowband (switching) zirconia EGO voltages, as on the real cars; today's model already feeds it that way (`engine.rs` physics: 0.45 + 0.4·tanh((1 − λ)·40) V once "hot" after a fixed 15 s, 60 ms first-order response, inverted input stage to A/D 0xB and 0x5). EP4 replaces it with a sensor driven by the exhaust model:

- **Switch steepness:** the transition within about ±0.5-1 % of λ 1 (today ±2.5 %). Rich and lean plateau voltages depend on element temperature.
- **Asymmetric response:** separate lean-to-rich and rich-to-lean time constants, which bias the closed-loop limit cycle and the mean mixture.
- **Element temperature:** from exhaust gas temperature plus the heater (heated HEGO) or exhaust gas only (unheated EGO on older and some European EEC-IV); the sensor switches only above its light-off temperature, replacing the fixed 15 s.
- **Rich shift:** hydrogen in rich exhaust makes the sensor read slightly rich; ageing slows the response and narrows the swing (both parameters, for fault and wear studies).
- **Hardware definition:** sensor count, position (per bank), heated or not, and a downstream catalyst-monitor sensor for EEC-V profiles (eec-v plan).
- **Tuner's wideband:** the true λ the plant computes stays available as a separate "wideband" signal for the dashboard (what a tuner fits while mapping), shown next to the EGO voltages, never fed to the ECU.

Proof (EP4): closed loop still holds λ 1 ±2 % with the mean Lambse oscillation period within the A9L-observed range; with an unheated sensor the closed-loop entry moves later as exhaust heats; an aged sensor (slower, narrower) lengthens the limit cycle and shifts the mean as predicted.

## 5. Knock and octane

### 5.1 Model

**Induction time** (FACT: equation (3) of Amiel & Tartakovsky, SAE 2016-32-0006, quoting Douaud & Eyzat, SAE 780080, rendered and read):
- `τ = 17.68·(ON/100)^3.402·p^−1.7·exp(3800/T)`.
- τ in **ms**, end-gas pressure p in **atm**, end-gas temperature T in **K**.

**Livengood-Wu integral** (FACT, same paper, equation (1)):
- `I = ∫ dt/τ`.
- Knock when I reaches 1 before 95 % of the charge is burned (the borderline definition).

**End gas:** isentropic compression of the unburned charge along the cylinder pressure, `T_u = T_ivc·(p/p_ivc)^((γu−1)/γu)`, γu = 1.33 (INFERENCE).

**Octane input:**
- Effective ON = RON − K·(RON − MON), with K ≈ 0.5 for engines of this era, so ON ≈ AKI (INFERENCE, Kalghatgi octane index, recall).
- Ethanol share raises RON and MON per the fuel table (§5.4).

**Calibration:** one global induction-time multiplier `tau_mult` = **1.85** (INFERENCE choice).
- It is the smallest that leaves at least 2° between A9L's stock WOT spark and borderline on ON 87, at the ROM-derived VE.
- That US regular (87 AKI) is the 5.0's fuel is itself INFERENCE (1994 Mustang manual summary).
- With 1.4, stock A9L was already past borderline (FACT, prototype runs).
- It is calibrated once on the 5.0 and applied unchanged to other engines, so they get predictions rather than refits.

**Borderline spark at WOT, VE 0.85** (FACT, run; "none" means no borderline below 60°):

| Engine @ RPM | ON 85 | ON 87 | ON 89 | ON 91 | ON 93 | MBT |
|---|---|---|---|---|---|---|
| 5.0 @ 3000 | 26.0 | 28.0 | 30.5 | 32.5 | 35.5 | 25.0 |
| BOA @ 4500 | 27.0 | 30.0 | none | none | none | 20.5 |
| Duratec @ 4250 | 25.0 | 28.0 | 33.0 | none | none | 20.0 |

- About 1-1.5° per octane number, which is plausible but not validated (INFERENCE).
- Higher compression raises end-gas temperature, but the 4-valve engines' faster burn finishes the end gas sooner. Their margin therefore rests on an INFERENCE burn reference.
- **Treat cross-engine knock numbers as illustrative until one real knock-limited spark point (dyno or log) exists for a second engine.**

### 5.2 Consequences and sensing

**Intensity per event:** `KI = (1 − x_b,onset)·p_onset[bar]` (INFERENCE proxy for end-gas energy), and 0 unless onset comes before 95 % burned. That is the borderline definition of §5.1, so an event at borderline spark has no knock consequence. KI therefore steps from 0 to a few bar at borderline: on the 5.0 at 3000 RPM, VE 0.85, λ 0.85, ON 85 and a 2° step, spark 26° has onset at 96.3 % burned and KI 0, and spark 27° has onset at 93.7 % and KI 3.08 bar (FACT, `src/cycle.rs` test `knock_intensity_counts_only_knock_before_95_percent`). The onset itself is still recorded for the later events.

**Effects:**
- A small IMEP loss proportional to KI.
- Extra wall heat for that event.
- A per-cylinder damage counter `Σ max(0, KI − KI_light)²`, which routines can `expect` on.

**Knock sensor front end, per the GUFB strategy book** (FACT, "Knock hardware description"):
- The piezo sensor resonates at about 5.45 / 5.7 / 6.0 / 8.05 kHz, with < ±150 Hz bandwidth.
- A hardware circuit compares KNOCK against a NOISE threshold held on an RC network. The software charges that network with a KTS pulse once per PIP, inside a window.
- "When KNOCK > NOISE, the hardware circuit sends a KNOCK INPUT signal". The software stores it until the next PIP rising edge.
- Noise rises with RPM.

**Simulation of that front end:**
- amplitude = gain × KI + n0 + n1·(RPM/1000)²;
- the NOISE capacitor is charged by the strategy's KTS output;
- an edge on HSI1 when amplitude > NOISE.
- Which HSO channel carries KTS is UNKNOWN.

### 5.3 Which strategies can see it

**GUFB/A9L contains knock code but its calibration disables it** (FACT):
- The book lists "Individual cylinder knock"; the XDF names ADVLIM, KNKCYL, RETLIM.
- Kihp [0x947A] = 0 in all 10 GUFB-family 56K images checked. The offset was validated by BP default [0x947C] = 0xEF in each.
- **A9L cannot react to octane.** Octane there is a plant quantity only: knock margin, lost torque, damage.

**Likely knock-enabled strategies** (INFERENCE):
- LA3 (1988 Thunderbird 2.3 Turbo; Cloud lists sensor E3ZSF);
- X1L (Ranger 3.0).

**UNKNOWN:** BOA 1GAA, and all other strategies.

**Probe recipe:**
1. Run the image at 2000 RPM.
2. Read `hsi_mask` bit 1 with `edis-research/tools/hsimask.rs`.
3. Look for a once-per-PIP short HSO pulse (KTS).
4. Inject KI edges and check that Saftot drops.

### 5.4 Fuels

Values are INFERENCE unless marked.

| Fuel | Stoich AFR | LHV MJ/kg | Octane | h_vap MJ/kg |
|---|---|---|---|---|
| Gasoline | 14.64 (the ROM's constant 0x117C, FACT) | ~43.4 | per grade | ~0.35 |
| E10 | ~14.1 | ~41.3 | +2-3 RON | |
| E85 | ~9.8 | ~29 | ~105 RON | |
| Ethanol | 9.0 | 26.8 | ~108 RON | ~0.92 |

**E10 conflict, resolved.** The physics report says E10 runs about 3.5 % lean in open loop; the mismatch report says about 4 % rich. The ECU fuels for 14.64, so the fuel it delivers is air ÷ (14.64·λ_cmd). The actual λ = 14.64·λ_cmd ÷ 14.1 = 1.038·λ_cmd (FACT, arithmetic on INFERENCE stoich values). **E10 runs about 4 % lean**; the physics report is right. Closed loop trims it out (INFERENCE); open-loop WOT carries it.

## 6. Definition format (TOML)

### 6.1 Layout and rules

```
definitions/
  engines/<engine-id>.toml        schema engine/1
  hardware/<hardware-id>.toml     schema hardware/1, fits = <engine-id>
  vehicles/<vehicle-id>.toml      schema vehicle/1
  builds/<build-id>.toml          schema build/1: strategy + engine + hardware + vehicle + overrides + wiring
strategy ledger [engine], [plant] what the strategy believes; I/O map; HSO tick; module input networks
```

**Field form:**
- Every field is an inline table `{ v, unit, label, src }`. `label` is exactly FACT, INFERENCE or UNKNOWN.
- **An UNKNOWN field carries no `v`.**
- The loader refuses to build a plant that needs a missing field unless a build `[overrides]` entry supplies it, and it lists what was overridden.
- An override may target the engine, hardware or vehicle file. Its path must be a field or curve that file has, or one the plant reads; any other path (a misspelling, say) is refused.
- Model parameters fitted rather than sourced live under `[model]` and are always INFERENCE, in the engine file and in an override.

**Curves:**
- Sub-tables with `origin`, `label`, `src`, `x_unit`, `y_unit`, `x`, `y`. `origin` is one of:
  - `"part"`: published or measured for the physical part;
  - `"model"`: a placeholder shape with no part data behind it, always INFERENCE;
  - `"cal:<catch>@0x<addr>"`, or `"cal:<catch>"` for the strategy's own curve for that role: read from the strategy's calibration through its ledger.
- A `cal:` curve has no arrays or units; the loader takes them from the ledger. An UNKNOWN curve has no origin and no arrays.
- A curve override in a build is a `cal:` reference. A placeholder `part` or `model` curve goes in the hardware file.
- Each hardware curve has fixed axes, X to Y: `throttle.cd` angle to Cd, `maf.curve` volts to kg/s, `injectors.dead_time` volts to seconds, `thermistor.curve` temperature to ohms, `idle_air.curve` duty to kg/s, `bp.curve` pressure to Hz. The loader converts the points to SI and refuses a curve in any other quantities.
- A ledger curve that the strategy reads backwards (A9L's idle-valve fn9256 is flow to duty, its BP transfer is Hz to inHg) is swapped onto the role's axes, with the clamp entries at either end dropped. A ledger curve whose X is the module's A/D reading through an input network the ledger does not hold (A9L's thermistor function, counts to °F) cannot stand in for the part curve and is refused.

**`src`:**
- a `[sources]` key;
- a repo `path:line`;
- `"calc: …"` with the arithmetic;
- `"prototype value"`.

**TOML subset for a dependency-free loader:**
- `[a.b]` headers, bare keys (quoted dotted keys only in a build's `[overrides]`), single-line inline tables, arrays (nested numeric arrays included), basic strings, integers, floats, booleans, comments.
- No dates, no multi-line strings, no dotted keys inside inline tables, no arrays of tables.

**Units:** SI, except where a source unit is kept and named (lb/h, PS, hp). The loader converts, and refuses a field or curve whose unit is the wrong kind of quantity (a bore in kg).

**In the UI:** labels and sources are never shown (§8). Session output carries them.

**The engine file's `[induction]` intake keys** (N1, `docs/plans/na-breathing.md` section 3; all nine or none, and not beside a `[boost]`, which names the same parts itself):

| Key | Unit | What |
|---|---|---|
| `throttle_bore` | length | Throttle bore; the open plate's area is pi/4 x bore^2 |
| `throttle_cd` | (none), at most 1 | Discharge coefficient of the open plate |
| `idle_valve_area` | area | Effective area of the idle valve fully open (its flow against duty is the ledger's `[plant] isc_flow`) |
| `closed_leak_area` | area | Effective area past the closed throttle plate |
| `filter_coefficient` | (none) | Air filter and ducts: dp = c x T x m^2 / p |
| `filter_box_volume` | volume | Volume between the filter and the throttle, where the air meter sits |
| `volumetric_efficiency` | (none) | Volumetric efficiency with the exhaust at manifold pressure |
| `exhaust_backpressure`, `exhaust_reference_flow` | pressure, mass flow | Exhaust pressure above ambient at that flow; quadratic in flow |

With them (and `manifold_volume`, `geometry.compression`) the plant breathes through `induction::Passthrough`; without them, through the PLACEHOLDER divider. All five naturally aspirated engine files carry them.

**Optional `[induction]` curve beside them** (BOB plan B3a, `docs/plans/bob-plant-models.md` 1b):

| Curve | x, y | What |
|---|---|---|
| `[induction.throttle_area]` | `x_unit = "1"`: the throttle's travel, 0 at `tp_closed` to 1 at `tp_wot`; `y_unit` an area (`m2`) | The plate's effective area without the closed-plate leak. It replaces `pi/4 x bore^2 x Cd x throttle^1.5`; the leak and the idle valve add to it as without, and its last point is the wide-open area. 2 to 16 points, x ascending from exactly 0 to exactly 1, y at least 0 at x = 0 and above 0 after. Refused beside a `[boost]` and without the intake keys (`induction::ThrottleAreaError` names the rule). Absent, the law is the legacy one bit for bit. The BOB files carry one, from EXIT's throttle air table |
| `[induction.volumetric_efficiency_curve_moved]` | as `[induction.volumetric_efficiency_curve]` (rpm, 1), on its reference | The efficiency with the switched runners moved; the first curve is then the rest position's, and the plant blends the two linearly by the runners' position (`Passthrough::ve(rpm, runner)`). Needs the first curve and `runner_kind`; refused beside a `[boost]`. Absent, the breathing is the first curve's bit for bit (B3b) |

**Optional `[induction]` key** (B3b): `unmetered_air_area` (m2), an orifice from ambient into the
manifold that bypasses the air meter (`Passthrough::a_unmetered`; the same compressible law as the
throttle). Refused beside a `[boost]` and without the intake keys; absent, nothing changes.

**The engine file's `[plant]`** (boost plan B1: the numbers the engine plant runs the engine on, read with no unit conversion where a golden depends on the bits):

| Key | Unit | Required | What |
|---|---|---|---|
| `displacement` | L | yes | Swept volume the plant breathes |
| `injector_low_flow`, `injector_flow`, `injector_breakpoint` | g/s, g/s, g | yes | The two-slope injector |
| `thermostat_open`, `thermostat_full` | degC | yes | The thermostat |
| `tp_closed`, `tp_wot` | (counts) | yes | TP sensor at closed and wide-open throttle |
| `stoich` | (none) | yes | Stoichiometric air/fuel mass ratio of the fuel |
| `max_rpm` | rpm | yes | The crank signal's ceiling |
| `cid_rise` | deg | no | Where the camshaft signal (driven when the profile's `driven_hsi` names `cid`) rises, after cylinder 1's compression TDC; it falls 360° later. Without it, 20° (the plant's convention, where the EEC-IV strategies sync on the rise). The 4.6 gives 380: FTE1 re-phases on the fall |
| `starter_stall_torque` | N*m | with `starter_free_rpm` | The starter's torque at the crank at rest |
| `starter_free_rpm` | rpm | with `starter_stall_torque` | Engine speed past which the starter gives nothing (its drive overruns) |
| `fuel_film_ref_rpm` | rpm | with the film curves | The speed `fuel_film_tau` was measured at; the film time constant is held in engine cycles at and above it, in seconds below |
| `[plant.fuel_vapour_share]` | curve, degC to 1 | all three film curves or none | v(T) of §4.4 |
| `[plant.fuel_film_tau]` | curve, degC to s | all three or none | τ(T) of §4.4 |
| `[plant.fuel_film_unburned]` | curve, degC to 1 | all three or none | u(T) of §4.4 |
| `crank_gap_btdc` | deg | no | Where the engine's 36-1 crank wheel has its missing tooth, before cylinder 1's TDC. Without it, where the module's ignition stage expects it (the factory pairing); a wheel off the stage's gap moves PIP, the SAW reads and the firings by the difference (RUTH on BOB B1) |

**Rated speed** (RUTH R13): `ratings.peak_power`'s `rpm` is the engine's rated power speed, which the
routines read (`rated-pct`, `rpm rated`, `hold rated`).

**The engine file's intake runners** (RUTH R9, `[induction]`; all four or none; the ledger's
`[plant.inputs] runner` names the module's output and feedback input):

| Key | Unit | What |
|---|---|---|
| `runner_kind` | (text) | What switches the runners (IMRC, VIS, ...) |
| `runner_travel` | s | The actuator's travel from rest to moved |
| `runner_feedback_rest`, `runner_feedback_moved` | V | The position switch's levels at rest and moved; absent where the actuator has no switch, and the feedback input then rests where an open line rests |
| `runner_actuator` | (text) | `vacuum`: the vacuum chain below. Absent: the runners follow the module's output directly over `runner_travel` |
| `runner_solenoid` | (text) | `normally-closed` (passes vacuum energised, the output on) or `normally-open`; shut, it vents the actuator |
| `runner_vacuum_position` | (text) | Where vacuum pulls the actuator, `moved` or `rest`; its spring returns it to the other |
| `runner_vacuum_start`, `runner_vacuum_full` | pressure | Vacuum below ambient where the stroke starts and ends (linear between) |
| `runner_reservoir_volume`, `runner_check_valve`, `runner_actuator_volume` | volume, true/false, volume | All three or none: a reservoir on the supply, whether a check valve holds its vacuum when the manifold's falls, and the actuator's chamber that shares its air each stroke. None: the actuator draws on the manifold |

The ledger's `runner` row may be output-only (`[output]`) for a module that reads no position.
The plant's conditions `runner_solenoid_held_open` and `runner_vacuum_hose_off` (`ignition::Faults`)
act on the vacuum chain. The runners' breathing is `[induction.volumetric_efficiency_curve_moved]`
where the file gives it.

**The engine file's `[egr]`** (plan `bob-plant-models.md` piece 2; all four keys and three curves or
none; it needs the file's `[induction]` and is refused beside a `[boost]`; the ledger's
`[plant.inputs] egr` names the module's feedback input and regulator output):

| Key | Unit | What |
|---|---|---|
| `feedback` | `"dpfe"` or `"pfe"` | What the sensor reads: the drop across the metering orifice (exhaust less tube), or the tube's pressure above ambient |
| `orifice_area` | area | The metering orifice's effective area, C_d·A, at `gas_temp` |
| `response` | s | The time constant of the valve's vacuum behind the regulator's duty |
| `gas_temp` | temperature | The recirculated gas's temperature at the orifice and the valve |
| `[egr.valve_area]` | curve, duty (1) to area | The valve's effective area against the regulator's duty, area not falling |
| `[egr.sensor]` | curve, pressure to V | The feedback sensor's output against the pressure it reads (0-5 V) |
| `[egr.back_pressure]` | curve, mass flow to pressure | The exhaust's pressure above ambient where the tube leaves it, against the cylinders' fresh air (2 to 16 points) |

The plant (`induction::EgrPath`): the exhaust at the back-pressure, the orifice (C_d·A·√(2ρΔp), ρ the
exhaust at `gas_temp`) and the valve (a compressible orifice, choked at high vacuum) in series, solved
for the tube's pressure each step. The flow enters the manifold volume; the manifold keeps a burned-gas
share by first-order mixing; the cylinders' air is what they draw less that share, and the air meter
sees air alone. The torque map is read at the cold burn's multiplier times the dilution's
(`cycle::dilution_burn`: the flame speed's `1 − 2.06·x^0.77` term), so an engine with `[egr]` builds the
map's burn axis. Not modelled: the charge heated by the recirculated gas, and the exhaust flow it takes
from the pipe. The back-pressure curve sets the exhaust's pressure ahead of the orifice only; the
engine's pumping keeps `[induction] exhaust_backpressure`.

**The engine file's `[thermal]`** (RUTH R11, `research/05-hardware-io/ataff-definition/r11-plant-physics.md`
section 3): what the coolant warms, one lump: `coolant_volume` (L, the engine's side of a shut
thermostat), `oil_volume` (L), `metal_mass` (kg), `metal_specific_heat` (J/kg/K). Without it the
plant runs a 70 kJ/K stand-in. The heat in is the first law over the engine (fuel heat less exhaust
enthalpy less flywheel work); the loss to the air follows a measured map against road speed.

**The vehicle file's `[ac]` and `[steering]`** (RUTH R9; the ledger's `[plant.inputs]` names the
module's clutch, fan and switch pins):

| Key | Unit | What |
|---|---|---|
| `ac.compressor_torque` | N*m | The compressor's load on the crank while its clutch is engaged |
| `ac.condensing_rise_still`, `ac.condensing_rise_air` | K | The refrigerant's condensing temperature above ambient with the compressor running, still air and with a fan or road air |
| `ac.air_speed` | km/h | The road speed from which the car's motion cools the condenser |
| `ac.response` | s | The high side's time constant |
| `ac.switch_close`, `ac.switch_open` | kPa (absolute) | The high-pressure switch's close and open points |
| `steering.pump_torque` | N*m | The power-steering pump's load while the driver steers |

- **The starter** is a straight line from `starter_stall_torque` at rest to nothing at `starter_free_rpm`, engaged while the plant cranks (whatever started the crank) and while the key holds Start. The crank speed is where it meets the losses: there is no fixed cranking speed. The engine catches (Crank to Run) when combustion takes it past `starter_free_rpm`. **Without the two keys the engine has no starter:** the key's Start is refused ("a model that cannot crank", `can_crank`), a host's crank does nothing, and the engine runs only on the dyno.
- **The film curves** are curve tables (`origin = "model"`, INFERENCE, with PLACEHOLDER ranges named in `src`). Without them there is no film (v = 1, no loss).
- All seven engine files carry the same starter figures and film curves (sources in `docs/plans/evidence/cold-start/film-sources.md`): none is known per engine. `starter_free_rpm` differs per file only so the line meets each engine's cranking loss at about 200 rpm (PLACEHOLDER). `ford-cosworth-boa-2.9-24v` has only these keys in its `[plant]`, so the plant does not run it.

### 6.2 Engine: Ford 5.0 HO (A9L's own engine)

```toml
schema = "engine/1"
id     = "ford-302-ho-1989"
name   = "Ford 5.0 HO (302 Windsor), SEFI mass air, 1989-93 Mustang"

[geometry]
cylinders        = { v = 8, label = "FACT", src = "research/05-hardware-io/engine-sim-a9l.md:60 (PIPsC = 8)" }
bank_angle       = { v = 90, unit = "deg", label = "FACT", src = "S-MSPECS" }
bore             = { v = 101.6, unit = "mm", label = "FACT", src = "S-F150HUB '4.00 in (101.6 mm)'" }
stroke           = { v = 76.2, unit = "mm", label = "FACT", src = "S-F150HUB '3.00 in (76.2 mm)'" }
displacement     = { v = 4942, unit = "cm3", label = "FACT", src = "calc: pi/4 * 10.16^2 * 7.62 * 8 = 4942.2; ROM Engdisp agrees to 0.2 %" }
rod_length       = { v = 129.3, unit = "mm", label = "INFERENCE", src = "prototype value; 5.090 in commonly quoted, not fetched" }
compression      = { v = 9.0, label = "INFERENCE", src = "search snippet '1989 302/5.0L HO 9.0:1 SEFI MAF'; other sources 9.2 (CONFLICT); S-F150HUB 8.5-9.5 by year" }
firing_order     = { v = [1, 3, 7, 2, 6, 5, 4, 8], label = "FACT", src = "engine-sim-a9l.md:240 (Inj_order 0x91B9); S-F150HUB" }
bank_of_cylinder = { v = [1, 1, 1, 1, 2, 2, 2, 2], label = "INFERENCE", src = "Ford V8 numbering, 1-4 right bank" }
valves_per_cyl   = { v = 2, label = "FACT", src = "S-STEEDA-90" }
intake_valve_d   = { unit = "mm", label = "UNKNOWN", src = "1.78 in commonly quoted, not fetched" }
exhaust_valve_d  = { unit = "mm", label = "UNKNOWN", src = "1.45 in commonly quoted, not fetched" }

[cam]
adv_duration_in = { v = 266, unit = "deg", label = "FACT", src = "S-FRPP 'advertised specs are 266/266 duration'" }
adv_duration_ex = { v = 266, unit = "deg", label = "FACT", src = "S-FRPP" }
lift_in         = { v = 11.28, unit = "mm", label = "FACT", src = "S-FRPP 0.444 in; calc 0.444 * 25.4" }
lift_ex         = { v = 11.28, unit = "mm", label = "FACT", src = "S-FRPP" }
ivo             = { unit = "deg", label = "UNKNOWN" }
ivc_abdc        = { v = 60, unit = "deg", label = "INFERENCE", src = "prototype value, not sourced" }
evo_bbdc        = { v = 55, unit = "deg", label = "INFERENCE", src = "prototype value, not sourced" }
evc             = { unit = "deg", label = "UNKNOWN" }

[induction]
aspiration      = { v = "NA", label = "FACT", src = "no boost hardware" }
manifold_volume = { v = 4.0, unit = "L", label = "INFERENCE", src = "eectch98 'Intake Manifold Volume 4' (unit not stated); emulator/src/engine.rs:275" }
runner_length   = { unit = "mm", label = "UNKNOWN" }
variable_intake = { v = false, label = "INFERENCE" }

[ratings]
standard         = { v = "SAE net, flywheel", label = "INFERENCE" }
peak_power       = { v = 225, unit = "hp", rpm = 4200, label = "FACT", src = "S-STEEDA 1987-91; rpm from search snippet; one table says 220 hp for 1989 (CONFLICT)" }
peak_torque      = { v = 406.7, unit = "N*m", rpm = 3200, label = "FACT", src = "S-STEEDA 300 lb ft; calc 300 * 1.35582" }
rerated_power    = { v = 205, unit = "hp", rpm = 4200, label = "INFERENCE", src = "S-STEEDA 205 hp (FACT); rpm per physics report, not quoted; year 1992 or 1993 (CONFLICT)" }
rerated_torque   = { v = 372.9, unit = "N*m", rpm = 3000, label = "INFERENCE", src = "S-STEEDA 275 lb ft (FACT); rpm per physics report, not quoted" }
bmep_at_peak_tq  = { v = 10.34, unit = "bar", label = "FACT", src = "calc: 4*pi*406.7 / 4.942e-3 / 1e5" }
redline          = { unit = "rpm", label = "UNKNOWN" }
calibrate_to     = { v = "rerated", label = "INFERENCE", src = "VE 0.874 agrees with A9L Peak_load fn9C90 at 3000 rpm" }

[ratings.curve]
label = "UNKNOWN"

[fuel]
octane_required = { v = 87, unit = "AKI", label = "INFERENCE", src = "S-FORD94-WSM (1994 non-Cobra); 1989-93 owner guide not found" }

[friction]
model   = { v = "chen-flynn", label = "INFERENCE" }
a       = { v = 0.81, unit = "bar", label = "INFERENCE", src = "prototype: warm idle balance, ROM 0.75 lb/min at 672 rpm, idle VE 0.8; provisional, refit in EP3 (expected 0.88-0.94)" }
b       = { v = 0.006, label = "INFERENCE", src = "S-XENG example value" }
c       = { v = 0.05, unit = "bar*s/m", label = "INFERENCE", src = "S-XENG example value" }
d       = { v = 0.001, unit = "bar*s2/m2", label = "INFERENCE", src = "prototype value; S-XENG gives 8.5e-4" }
inertia = { v = 0.25, unit = "kg*m2", label = "INFERENCE", src = "emulator/src/engine.rs default, includes flywheel" }

[model]
burn_ref        = { v = 62, unit = "deg", label = "INFERENCE", src = "prototype value, 2-valve wedge" }
wiebe_a         = { v = 5.0, label = "INFERENCE", src = "textbook default" }
wiebe_m         = { v = 2.0, label = "INFERENCE", src = "textbook default" }
heat_mult       = { v = 0.6, label = "INFERENCE", src = "prototype value, keeps idle MBT above 31 deg" }
knock_tau_mult  = { v = 1.0, label = "INFERENCE", src = "global 1.85 applies; per-engine 1.0 until a knock point is measured" }
residual_idle   = { v = 0.15, label = "INFERENCE", src = "prototype value" }
residual_wot    = { v = 0.05, label = "INFERENCE", src = "prototype value" }
ve_peak_rpm     = { v = 3500, unit = "rpm", label = "INFERENCE", src = "A9L Peak_load fn9C90 peaks at 3500 (0.855)" }

[sources]
S-F150HUB    = "https://www.f150hub.com/specs/302.html"
S-MSPECS     = "https://www.mustangspecs.com/?p=5250"
S-STEEDA     = "https://steeda.com/fox-body-horsepower-torque"
S-STEEDA-90  = "https://www.steeda.com/1990-mustang-specs-details"
S-FRPP       = "https://performanceparts.ford.com/part/M-6250-E303"
S-XENG       = "https://x-engineer.org/mechanical-efficiency-friction-mean-effective-pressure-fmep/"
S-FORD94-WSM = "https://www.fordservicecontent.dealerconnection.com/pubs/content/~WSRB/~MUS~LEN/19/SRB03003.HTM (search summary, not fetched)"
```

### 6.3 Hardware: 1989-93 Mustang 5.0 as fitted

```toml
schema = "hardware/1"
id     = "mustang-50-sefi-maf-1989"
fits   = "ford-302-ho-1989"

[throttle]
bore      = { v = 60, unit = "mm", label = "INFERENCE", src = "widely quoted, not fetched" }
leak_flow = { v = 0.5, unit = "lb/min", label = "INFERENCE", src = "between ITHBMA 0.55 and T9102 0.40-0.45 at idle (a9l-tables-and-idle.md s6.4)" }

[maf]
kind     = { v = "hot-wire", label = "INFERENCE", src = "1989 change to mass air (S-STEEDA)" }
diameter = { v = 55, unit = "mm", label = "INFERENCE", src = "widely quoted, not fetched" }
output   = { v = "voltage", label = "FACT", src = "engine-sim-a9l.md:303 (A/D ch6)" }
tau      = { v = 0.015, unit = "s", label = "INFERENCE", src = "emulator/src/engine.rs physics()" }

[maf.curve]
origin = "cal:A9L@0x8DE2"
label  = "INFERENCE"
src    = "Cloud table 54 = ROM 0x8DE2 x 0.3168 kg/h (engine-sim-a9l.md:341,347)"

[injectors]
count          = { v = 8, label = "FACT", src = "engine-sim-a9l.md:209" }
mode           = { v = "sequential", label = "FACT", src = "engine-sim-a9l.md:241 (Outinj = 1)" }
rated_flow     = { v = 19.0, unit = "lb/h", label = "INFERENCE", src = "S-STANGNET; ROM high slope 19.64 lb/h agrees (a9l-tables-and-idle.md:450)" }
rated_pressure = { v = 2.69, unit = "bar", label = "INFERENCE", src = "39 psi (S-STANGNET); calc 39 * 0.06895" }

[injectors.dead_time]
origin = "cal:A9L@0x9B30"
label  = "INFERENCE"
src    = "Pwofs vs Vbat (emulator/src/engine.rs:136-137)"

[fuel_regulator]
manifold_referenced = { v = true, label = "INFERENCE", src = "S-STANGNET" }
base_pressure       = { v = 2.69, unit = "bar", label = "INFERENCE", src = "S-STANGNET '39 psig ... vacuum disconnected'" }

[thermistor.curve]
origin = "part"
label  = "INFERENCE"
src    = "S-FFI-ECT rows 20-120 C (one secondary article, +-15 %); matches tables.md:178-193 there"
x_unit = "degC"
y_unit = "kohm"
x = [20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120]
y = [37.30, 24.27, 16.15, 10.97, 7.60, 5.37, 3.84, 2.80, 2.07, 1.55, 1.18]

[ego]
count  = { v = 2, label = "FACT", src = "eectch98 'Number HEGO Sensors 2'" }
heated = { v = true, label = "FACT", src = "eectch98 pin 29" }

[ignition]
kind          = { v = "TFI", label = "FACT", src = "engine-sim-a9l.md:260" }
pip_per_rev   = { v = 4, label = "FACT", src = "engine-sim-a9l.md:60" }
pip_edge_btdc = { v = 10, unit = "deg", label = "INFERENCE", src = "engine-sim-a9l.md summary" }
cid           = { v = false, label = "FACT", src = "engine-sim-a9l.md:121 (Hpcid = 0)" }

[knock]
fitted = { label = "UNKNOWN" }

[idle_air]
kind = { v = "bypass solenoid, PWM", label = "FACT", src = "a9l-tables-and-idle.md:555" }

[idle_air.curve]
origin = "cal:A9L@0x9256"
label  = "INFERENCE"
src    = "a9l-tables-and-idle.md s6.4"

[tps]
kind          = { v = "potentiometer", label = "INFERENCE" }
closed_counts = { v = 176, label = "INFERENCE", src = "emulator/src/engine.rs default, inside the KOEO window" }
wot_counts    = { v = 731, label = "INFERENCE", src = "closed + 555, the strategy's WOT threshold (engine-sim-a9l.md s6.3); real swing UNKNOWN" }

[bp.curve]
origin = "cal:A9L@0x8C78"
label  = "INFERENCE"
src    = "BP frequency vs pressure as the strategy reads it (engine-sim-a9l.md s6.5)"

[throttle.cd]
origin = "model"
label  = "INFERENCE"
src    = "generic placeholder in the 0.6-0.85 range; no part data"
x_unit = "deg"
y_unit = "1"
x = [0, 10, 30, 60, 90]
y = [0.60, 0.65, 0.72, 0.80, 0.85]

[exhaust]
backpressure_wot = { v = 8, unit = "kPa", label = "INFERENCE", src = "prototype value (108 kPa absolute at WOT); stock range 5-15 kPa" }

[air_pump]
fitted   = { v = true, label = "INFERENCE", src = "A9L thermactor logic AM1/AM2 and KOER 44/45/46" }
fraction = { v = 0.35, label = "INFERENCE", src = "emulator/src/engine.rs:292, invented; in use until a flow is sourced" }
flow     = { unit = "kg/h", label = "UNKNOWN", src = "optional; replaces fraction when sourced" }

[sources]
S-STEEDA   = "https://steeda.com/fox-body-horsepower-torque"
S-STANGNET = "https://stangnet.com/mustang-forums/threads/injectors-and-fuel-press.783933/ (search summary)"
S-FFI-ECT  = "https://www.fordmods.com/download/file.php?id=34318"
```

### 6.4 Engine: Ford/Cosworth BOA 2.9 24V

```toml
schema = "engine/1"
id     = "ford-cosworth-boa-2.9-24v"
name   = "Ford/Cosworth BOA 2.9 24V V6, Scorpio/Granada Cosworth, about 1991-93"
note   = "Head, cam and rpm data are from the later BOB workshop manual and are INFERENCE for BOA. BOB differs: variable-resonance intake, two simplex cam chains, EGR, heads shortened at the rear, EEC-V (S-FS24V)."

[geometry]
cylinders        = { v = 6, label = "FACT", src = "S-AUTODATA-BOA" }
bank_angle       = { v = 60, unit = "deg", label = "INFERENCE", src = "Cologne block, not re-fetched" }
bore             = { v = 93.0, unit = "mm", label = "FACT", src = "S-AUTODATA-BOA '93 mm'; BOB manual 93.0" }
stroke           = { v = 72.0, unit = "mm", label = "FACT", src = "S-AUTODATA-BOA '72 mm'" }
displacement     = { v = 2935, unit = "cm3", label = "FACT", src = "calc: pi/4 * 9.3^2 * 7.2 * 6 = 2934.6; auto-data 2933, BOB manual 2935" }
rod_length       = { v = 139.2, unit = "mm", label = "INFERENCE", src = "prototype placeholder, no source" }
compression      = { v = 9.7, label = "FACT", src = "S-FS24V 'raised the combustion ratio to 9.7 to1'" }
firing_order     = { v = [1, 4, 2, 5, 3, 6], label = "INFERENCE", src = "S-WSM-BOB for BOB; same block and crank assumed" }
bank_of_cylinder = { v = [1, 1, 1, 2, 2, 2], label = "INFERENCE", src = "Cologne numbering, 1-3 right bank" }
valves_per_cyl   = { v = 4, label = "FACT", src = "S-AUTODATA-BOA; S-FS24V quad cams, pent roof, central plug" }
intake_valve_d   = { v = 34, unit = "mm", label = "INFERENCE", src = "S-WSM-BOB" }
exhaust_valve_d  = { v = 30, unit = "mm", label = "INFERENCE", src = "S-WSM-BOB" }

[cam]
ivo_btdc = { v = 8, unit = "deg", label = "INFERENCE", src = "S-WSM-BOB 'opens 8 BTDC'" }
ivc_abdc = { v = 62, unit = "deg", label = "INFERENCE", src = "S-WSM-BOB 'closes 62 ABDC'; prototype ran 50 (placeholder)" }
evo_bbdc = { v = 56, unit = "deg", label = "INFERENCE", src = "S-WSM-BOB 'opens 56 BBDC'; prototype ran 50 (placeholder)" }
evc_atdc = { v = 14, unit = "deg", label = "INFERENCE", src = "S-WSM-BOB 'closes 14 ATDC', overlap 22" }
lift_in  = { v = 9.5, unit = "mm", label = "INFERENCE", src = "S-WSM-BOB" }
lift_ex  = { v = 9.5, unit = "mm", label = "INFERENCE", src = "S-WSM-BOB" }
drive    = { v = "single duplex chain", label = "FACT", src = "S-FS24V" }

[induction]
aspiration      = { v = "NA", label = "FACT", src = "S-AUTODATA-BOA" }
variable_intake = { v = false, label = "FACT", src = "S-FS24V" }
manifold_volume = { unit = "L", label = "UNKNOWN" }
runner_length   = { unit = "mm", label = "UNKNOWN" }

[ratings]
standard        = { v = "DIN, flywheel (PS)", label = "INFERENCE" }
peak_power      = { v = 195, unit = "PS", rpm = 5750, label = "FACT", src = "S-AUTODATA-BOA; S-WIKI-COLOGNE '195 PS (143 kW; 192 hp)'; S-FS24V says 4500 rpm (CONFLICT, likely copied from torque)" }
peak_torque     = { v = 275, unit = "N*m", rpm = 4500, label = "FACT", src = "S-WIKI-COLOGNE '203 lb ft (275 N m) at 4500 rpm'" }
bmep_at_peak_tq = { v = 11.77, unit = "bar", label = "FACT", src = "calc: 4*pi*275 / 2.935e-3 / 1e5" }
max_rpm         = { unit = "rpm", label = "UNKNOWN", src = "BOB 6150 / 6250 (S-WSM-BOB)" }
idle_rpm        = { v = 730, unit = "rpm", label = "INFERENCE", src = "BOB 730 N, 650 D (S-WSM-BOB)" }

[ratings.curve]
label = "UNKNOWN"

[fuel]
octane_required = { v = 95, unit = "RON", label = "INFERENCE", src = "S-WSM-BOB 'Super 95 RON unleaded' (BOB)" }

[friction]
model   = { v = "chen-flynn", label = "INFERENCE" }
a       = { v = 0.50, unit = "bar", label = "INFERENCE", src = "prototype value, not fitted to an idle balance" }
b       = { v = 0.006, label = "INFERENCE", src = "S-XENG example value" }
c       = { v = 0.05, unit = "bar*s/m", label = "INFERENCE", src = "S-XENG example value" }
d       = { v = 0.001, unit = "bar*s2/m2", label = "INFERENCE", src = "prototype value" }
inertia = { unit = "kg*m2", label = "UNKNOWN" }

[model]
burn_ref       = { v = 50, unit = "deg", label = "INFERENCE", src = "prototype value, 4-valve pent roof" }
wiebe_a        = { v = 5.0, label = "INFERENCE", src = "textbook default" }
wiebe_m        = { v = 2.0, label = "INFERENCE", src = "textbook default" }
heat_mult      = { v = 0.6, label = "INFERENCE", src = "prototype value from the 5.0" }
knock_tau_mult = { v = 1.0, label = "INFERENCE", src = "global 1.85 applies" }

[sources]
S-AUTODATA-BOA = "https://auto-data.net/en/ford-scorpio-i-gae-gge-2.9i-24v-195hp-8168"
S-WIKI-COLOGNE = "https://en.wikipedia.org/wiki/Cologne_V6"
S-FS24V        = "https://fordscorpio.co.uk/24valve.htm"
S-WSM-BOB      = "https://workshop-manuals.com/ford/scorpio_1995_10.1994-06.1998/mechanical_repairs/3_powertrain/321_engine/321-05_29_v6_24v_cosworth_engine/specificationsgeneral_specifications/"
S-XENG         = "https://x-engineer.org/mechanical-efficiency-friction-mean-effective-pressure-fmep/"
```

### 6.5 Hardware: Scorpio Cosworth BOA, EMA-100

```toml
schema = "hardware/1"
id     = "scorpio-cosworth-boa-ema100-1991"
fits   = "ford-cosworth-boa-2.9-24v"
module = { v = "EEC-IV EMA-100; catch 1GAA/1GAB/BABY; strategy GTAS4 for 1GAA", label = "FACT", src = "research/09-calibrations/1GAA/technical-notes.md s1" }

[throttle]
bore = { unit = "mm", label = "UNKNOWN", src = "BOB reused the BOA throttle body (S-FS24V); size not found" }

[maf]
kind = { v = "hot-wire mass air meter", label = "INFERENCE", src = "parts catalogues; fordscorpio.co.uk/maffunction.htm; a 'BOA MAF housing' listing. No Ford document" }
part = { label = "UNKNOWN", src = "Bosch 0 280 202 063 listed once; that range is vane meters (INFERENCE), so catalogue noise" }

[maf.curve]
label = "UNKNOWN"

[injectors]
count        = { v = 6, label = "INFERENCE" }
mode         = { v = "sequential", label = "INFERENCE", src = "BOB is sequential (S-FS24V); BOA UNKNOWN" }
rated_flow   = { unit = "lb/h", label = "UNKNOWN" }
sizing_check = { v = 20.4, unit = "lb/h", label = "INFERENCE", src = "calc: 143.4 kW * 0.31 kg/kWh / 6 = 7.41 kg/h = 16.3 lb/h at 100 % duty, 20.4 at 80 %" }

[injectors.dead_time]
label = "UNKNOWN"

[fuel_regulator]
manifold_referenced = { v = true, label = "INFERENCE" }
base_pressure       = { unit = "bar", label = "UNKNOWN", src = "Mondeo Mk1 for comparison: 2.1 bar hose on, 2.7 hose off (fordbook)" }

[thermistor.curve]
label = "UNKNOWN"

[ego]
count  = { label = "UNKNOWN", src = "catalyst standard on BOA (S-FS24V)" }
heated = { v = true, label = "INFERENCE" }

[ignition]
kind        = { v = "EDIS-6", label = "FACT", src = "S-WIKI-COLOGNE 'Ignition was controlled by an EDIS-6 system'; msns-findedis-euro.txt" }
module_part = { v = "90GB-12K072-AB", label = "FACT", src = "research/10-sources/edis/msns-findedis-euro.txt" }
trigger     = { v = "36-1 wheel, VR sensor", label = "FACT", src = "research/05-hardware-io/edis.md (EDIS generic)" }
gap_btdc    = { v = 60, unit = "deg", label = "FACT", src = "emulator/docs/plans/ignition-edis.md (EDIS-6 generic)" }
pip_per_rev = { v = 3, label = "FACT", src = "EDIS-6 generic" }
coil_pairs  = { v = [[1, 5], [4, 3], [2, 6]], label = "INFERENCE", src = "edis.md s8 pairing rule on the INFERENCE firing order" }

[knock]
fitted = { label = "UNKNOWN" }

[idle_air]
kind = { label = "UNKNOWN" }

[egr]
fitted = { v = false, label = "INFERENCE", src = "S-FS24V: EGR came with BOB. CONFLICT: a Retro Rides BOA swap found an 'EPT sensor (EGR)' input" }

[sources]
S-FS24V        = "https://fordscorpio.co.uk/24valve.htm"
S-WIKI-COLOGNE = "https://en.wikipedia.org/wiki/Cologne_V6"
```

### 6.6 Build, with overrides and wiring

```toml
schema   = "build/1"
id       = "t4j1-on-boa"
strategy = "CZAW0/T4J1"
engine   = "ford-cosworth-boa-2.9-24v"
hardware = "scorpio-cosworth-boa-ema100-1991"
vehicle  = "scorpio-mk1-auto"   # file still to be written

[overrides]
"induction.manifold_volume" = { v = 3.0, unit = "L", label = "INFERENCE", src = "placeholder until measured" }
"throttle.bore"             = { v = 65, unit = "mm", label = "INFERENCE", src = "placeholder until measured" }
"injectors.rated_flow"      = { v = 19.0, unit = "lb/h", label = "INFERENCE", src = "placeholder near the sizing check" }
"injectors.dead_time"       = { v = "cal:T4J1", label = "INFERENCE", src = "use the strategy's own until measured" }
"maf.curve"                 = { v = "cal:T4J1", label = "INFERENCE", src = "treat the meter as the strategy's until the 1GAA dump exists" }
"thermistor.curve"          = { v = "cal:T4J1", label = "INFERENCE", src = "use the strategy's own until measured" }
"friction.inertia"          = { v = 0.18, unit = "kg*m2", label = "INFERENCE", src = "placeholder" }

[wiring]
injector_channel_to_cylinder = { v = [1, 2, 3, 4, 5, 6], label = "INFERENCE", src = "by cylinder number" }
```

**Status of this build:** it shows the override and wiring mechanism; it is not complete. The loader would still refuse it for: regulator base pressure, EGO count, idle-valve kind and curve, throttle Cd and leak, TPS swing, BP curve, exhaust back-pressure, the vehicle file, and a T4J1 ledger with a definition (only a stub exists, `research/09-calibrations/CZAW0-e708e5b1/ledger.toml`, with no capability). Each needs a `cal:T4J1` reference or a labelled placeholder. The `thermistor.curve = cal:T4J1` override will be refused even once a T4J1 ledger exists if, like A9L's, the strategy's curve maps A/D counts to temperature: that needs the module's input network to stand in for the part's temperature-to-resistance curve (UNKNOWN for the EMA-100). Override keys are field paths in quoted keys, which the loader subset allows in `[overrides]` only.

The vehicle file holds today's `EngineConfig` tail: gears, `final_drive` (2.73 for the A9L car, FACT `engine.rs:302`), mass, CdA and tyres. The environment (baro, ambient temperature, RH, fuel) is a session setting.

## 7. A strategy on a foreign engine

### 7.1 What the strategy assumes (A9L inventory)

All values FACT from the A9L ROM (`research/09-calibrations/GUFB/roms/A9L.bin`, file offset = CPU − 0x2000), the listing, the XDF and the strategy book. The effects are INFERENCE unless marked.

**Geometry and Load:**

| Item | A9L value | Meaning | If the engine differs |
|---|---|---|---|
| SARCHG/Engdisp [0x901A] | 6986 | Standard air charge. Load = Archg·8192/Engdisp (32768 = 1.0). Three checks agree: code (Load 1.0 = 0.7555 g), XDF (6986 × 0.0430981 = 301.1 ci), book ("4.4256·10E-5 × (CID / cylinders)" lb, where 4.4256e-5 lb/ci = 1.225 g/L) | Load reads r × true, with r = (V_eng/N_eng) ÷ 617 cm³. Steady fuel is unaffected on a MAF strategy, since fuel = AM·0x117C/Lambse·Kamrf (Sub21 4C68, FACT). Spark rows, open-loop λ rows (Perload), injector timing, MAF backflow and the adaptive cell all move |
| Air37 fn9204 | 43621 = 1.56 Load | Maximum air charge | Clips measured air when r·VE > 1.56, giving under-fuel at WOT |
| Peak_load fn9C90 | 0.675 / 0.725 / 0.855 / 0.79 at 1000 / 2000 / 3500 / 5000 | Sea-level WOT Load (book: "Maximum LOAD at sea level (29.4 dry barometer, 100 deg. f)") | Perload wrong in shape and level |
| FKARCH/FKARC1 [0x93AA/AC] | 0.2 / 0.25 | XDF: "(load at WOT / 100) * (engine displacement / manifold volume) / number of cylinders" | Wrong tip-in transient: a λ spike on throttle steps |
| NUMCYL [0x9AA8], DEGPIP [0x9AAA], PIPsC [0x9E61], NUMOUT [0x9AB0], Inj_order [0x91B9] | 8, 90°, 8, 8, 1 3 7 2 6 5 4 8 | Cylinder count and ignition | **Structural.** A9L on a V6 reads RPM × 0.75 (FACT, calculation: Rpmx4 = 25e6 × 2.4e-6 / T with T = 60/(3N), giving 3N), and injector pulses rotate across channels |

Worked example on spark table 0x95C4 at 2000 RPM (values from a9l-tables-and-idle §2.2):
- A 5.0 strategy on a 5.8 (r = 1.17) reads a true Load of 0.40 as 0.47, and spark goes from 33° to 28.1°.
- On a smaller engine (r = 0.79), 0.40 reads as 0.316, and spark goes to about 35.5°: a knock risk at high load.
- WOT spark fn9504 is RPM-only and does not move.

**Fuel hardware:**

| Item | A9L | If it differs |
|---|---|---|
| AHISL [0x901E] | 11442 = 19.64 lb/h | X× the fuel |
| ALOSL [0x901C] | 15204 = 26.10 lb/h | Same, for short pulses |
| Breakpoint fn922C | 3.447 mg | Same, near the breakpoint |
| Offset fn9B30 | 0.906 ms at 14 V to 7.5 ms at ≤ 5.5 V | A fixed-time error, largest at idle and cranking |
| Cranking PW fn987A | 2.00 ms at ≥ 180 °F to 38.8 ms at ≤ −20 °F, × Bp/239 | An absolute time. Crank mixture off by X/r, not trimmed (no MAF term at 4ADF-4B0D, FACT) |
| Stoich 0x117C | 14.64 | Fuel change: §5.4 |

The XDF's AHISL entry lists what must change with it, verbatim: "'Injector Low Slope' (aka ALOSL) 'Injector Breakpoint' (aka FN389) 'Injector Offset vs Voltage' (aka FN367) 'Cranking Fuel PW vs ECT' (aka FN348)".

**Trim authority** (FACT constants, calculation):
- KAM cells clip at MINADP 97 and MAXADP 159, so Kamrf runs 0.879-1.121.
- Lambse clips at 0.75-1.30.
- Delivered/assumed fuel ratio X held at λ 1:
  - **0.892-1.138** with KAM alone;
  - **0.669-1.479** with both pinned.
  - Beyond that the EGO stops switching.
- Kamrf applies in open loop too (FACT: Sub16 at 493B runs after either branch; its only bypasses are Cranking and the Legofg flags).
- WOT is still effectively uncorrected, because high-load cells learn only in closed loop (INFERENCE). A 20 % larger injector commanded to λ 0.85 at WOT gives 0.71.

**Air metering, sensors, idle:**

| Item | A9L | If it differs |
|---|---|---|
| MAF fn8DE2 | 27 points, 0.3168 kg/h per count | Load-shaped fuel error; the KAM table becomes a picture of the curve error; WOT uncorrected |
| VMAMIN / VMAMAX | 75 counts (code 66) / 980 below 4500 RPM (code 56) | Codes from a meter with another range |
| MINAM [0x9E74] | 0.5 lb/min floor (13.6 kg/h) | An engine that idles below it idles rich. A 2.9 may be near it (UNKNOWN) |
| TPS | WOT and forced open loop at TPS_Min + 555 counts | A sensor swinging less never enters WOT mode |
| BP fn8C78 | 159 Hz ≈ 29.9 inHg | Scales cranking PW, ISC (239/Bp), Peak_load, WOT spark weights |
| ITHBMA, fn9256, fn939C | 0.55 lb/min leak; valve curve; 0.75 lb/min at 672 RPM | Feed-forward wrong. Ipsibr has ±0.40 lb/min authority; beyond it, idle error and KOER 12/13 |

**Limits, codes, knock:**
- Rev limits (FACT): Nlmt_flg at 8000 RPM / clear 7500; the PIP filter MNPIP8 ignores periods under 961 ticks (6503 RPM); the simulator clamps at `max_rpm` 6400, which bites first.
- Continuous-code table at 0x7143 (FACT): `51 54 61 64 53 63 87 14 18 22 91 41 31 32 33 34 35 29 95 96 56 66 67`. There is **no adaptive-limit code and no continuous 42/92**.
- Continuous 41/91 means "EGO not switching" and fires for a mismatch beyond authority in either direction (INFERENCE).
- Later 3-digit strategies have 171, 172/173 and 181. There is a CONFLICT on the direction of 179 between Chilton (via mustangsandmore) and The Ranger Station.
- KOER ignores KAM (FACT: Kamrf = 0x100 at 7C57), so its fixed steps measure X directly (calculation):
  - code 42/92 if X ≥ 1.30;
  - code 41/91 if X ≤ 0.75;
  - the thermactor steps need 0.75·(1 + 0.35)/X > 1, i.e. **X < 1.0125**. So with today's invented 0.35 air fraction, an injector 1.3 % too large sets 44/94. **That is a plant artefact.** EP1 adds an optional pump flow and marks 44/94 as not diagnostic in the fit report until that flow is sourced.
- Knock: Kihp = 0 (FACT), so A9L is blind to octane.

### 7.2 How mismatches surface

| Check | Formula | Band | Run-time observable |
|---|---|---|---|
| Cylinders, ignition, sync | N against NUMCYL/PIPsC/DEGPIP; TFI/EDIS/ECM-coil against the strategy's output; CID or signature | Incompatible | Refuse the run until the NUMCYL items change. The XDF's NUMCYL entry is the checklist: DEGPIP, FN1329, FN1327, FKARC1, FKARCH, NUMOUT, PIPOUT, ENGCYL, MHPFD, SIGKLU, SIGKLL |
| Displacement per cylinder | r = (V/N) ÷ (4·Engdisp·2⁻²⁴ lb ÷ 1.225 g/L) | Matched if ‖r − 1‖ < 3 %, otherwise Shifted. Air37 clip if r·VE > 1.56 | Load against plant VE; spark cell cursor; WOT λ; crank time |
| Injector flow | X = fitted flow (pressure-corrected) ÷ AHISL | Matched < 2 %; Trimmed 0.892-1.138; Pinned up to 0.669-1.479; Out of range beyond | KAM against 97/159; mean Lambse against its clips; EGO crossings; KOER 41/42; continuous 41/91 |
| Dead time | Δt = fitted − fn9B30 at 14 V | | Idle KAM cells against cruise cells |
| MAF meter | m(V) = fitted ÷ fn8DE2 at each V | Worst-case ratio against the X bands | KAM table shape; WOT λ |
| Thermistor, TPS swing, BP | Curve difference; swing against 555 counts | | ECT read against engine; WOT flag; Bp |
| Idle air | Δ = needed − (fn939C + ITHBMA) | Inside ±0.40 lb/min, or not | Ipsibr, KAM_isc, idle error, KOER 12/13 |
| Rev ceiling | min(MNPIP, limiter, redline, `max_rpm`) | Which limit bites | RPM at WOT |
| Knock | Kihp and KI wiring against octane and r_c | Blind / sensed | Knock margin per spark |
| Fuel | Stoich, ethanol, octane | | WOT λ, knock margin |

### 7.3 The mismatch report

The same report is produced at three points:
- **Before the run:** computed from the build. Each row gives the ECU value, the engine value, the ratio, the band, and the predicted consequence.
- **During the run:** live values:
  - KAM heat map against the clamps;
  - Lambse against its clips;
  - Load against plant VE;
  - plant λ against Lambse;
  - knock margin per cylinder.
- **At the end:** a routine verdict, e.g. "WOT open-loop λ error −17 %", "24 of 80 cells at MINADP", "KOER 42".

Session output (JSON, with labels):

```json
{ "build": "a9l-on-58", "rows": [
  { "item": "displacement_per_cyl", "ecu": 617, "engine": 720.7, "unit": "cm3", "ratio": 1.168, "band": "shifted",
    "predicts": ["load_reads_high", "part_load_spark_retarded", "ol_lambda_richer", "crank_lean"], "label": "INFERENCE" },
  { "item": "injector_flow", "ecu": 19.64, "engine": 19.0, "unit": "lb/h", "ratio": 0.967, "band": "trimmed", "label": "INFERENCE" } ] }
```

### 7.4 Tuning loop: rescale, remap, verify

1. **Compute the rescale from the definitions,** using the FACT formulas from the XDF and the book:
   - SARCHG = 4.4256e-5 × CID/N lb;
   - AHISL = the fitted flow, then ALOSL, FN389, FN367 and FN348 per the AHISL list;
   - MAF transfer = the fitted meter;
   - FKARCH/FKARC1 from load·(displacement/manifold volume)/N;
   - fn9C90 from the engine's VE curve;
   - ITHBMA by the XDF procedure;
   - fn9256 from the valve curve;
   - MNPIP and the limiter;
   - for a cylinder-count change, every NUMCYL item.
2. **Remap the Load-indexed tables** so each physical operating point keeps its cell, by resampling at Load/r. This needs the ledger's axes (workbench phases 2-4).
3. **Spark against the engine's own MBT and knock limit.** The engine model can sweep each cell's operating point and propose min(MBT, borderline − margin) for the chosen fuel. That is a proposal for the user, not an automatic edit.
4. **Apply through workbench remap** (phase 5): diff and checksum.
5. **Verify** from a snapshot with fresh KAM. Pass means:
   - open-loop λ within 2 % of Lambse;
   - KAM within ±4 counts of 0x80 after a learning drive;
   - Lambse centred;
   - no codes and KOER 11;
   - WOT λ on target;
   - spark at or below borderline − 2°;
   - torque against the engine's published figure.

Things a calibration cannot do, such as adding knock control to a strategy with no knock input, go to a Track-B patch ([strategy-engineering](./strategy-engineering.md)).

### 7.5 The user's example, corrected

**What the research shows:**
1. **"2.9 24v Cossie" is two engines** (FACT, fordscorpio 24valve and the 1GAA notes):
   - **BOA**, from 1991 (FACT) to 1992 or 1993 (INFERENCE: auto-data says 1991-92, reman listings 91-93): EEC-IV EMA-100, strategy GTAS4, EDIS-6.
   - **BOB**, 1994-98: EEC-V, variable-resonance intake, EGR.
   - For an 8061 emulator the target is the BOA. That settles the physics report's open EEC-IV/EEC-V question: the EEC-V claim (fordscorpio eecv) belongs to the BOB.
2. **The Mondeo 2.5 V6 is the Duratec 25:** 2544 cc, 82.4 × 79.5 mm, 170 hp at 6250, 224 N·m at 4250 (FACT, Wikipedia).
   - It is EEC-IV only on early cars: "pre-08/96" per the Mondeo manual (FACT, fordbook), but "up to 1995ish" per msns (CONFLICT).
   - The processor and catch codes are UNKNOWN.
   - The automatic used EDIS-6 (FACT, msns).
   - The manual car probably drives its coils directly from the 36-1 sensor, as the manual Zetec Mondeo does (FACT for the 1.8 RKA via Autodata pins 58/59; INFERENCE for the V6). That is a third ignition kind, `ecm-coil`, which ignition-edis's `IgnitionKind` lacks.
3. **No Mondeo, Contour or Duratec image is in the public set** (FACT, catalog.tsv and MANIFEST grep). The 1GAA image is not public either (FACT, `roms/README.md`).
4. **So the example as stated cannot be run.** If an early automatic Mondeo V6 image turned up, it would pair well with the BOA: same N, EDIS-6 on both, and hot-wire MAF on both (MAF INFERENCE for the BOA). The predictions for it (INFERENCE, calculation):
   - r = 2935/2544 = 1.153 (FACT, calculation);
   - Load reads 15 % high;
   - slightly more part-throttle retard and richer open-loop rows;
   - idle air about +0.11 lb/min, inside ±0.40;
   - cranking about 13 % lean.
   - If that strategy were speed-density, it would be 13 % lean before any VE difference (X = 0.867), outside the KAM-only band, with Lambse averaging 0.97.

**The closest feasible examples with public images.** The reports disagreed: ANY1, VET1 and CZAW0/T4J1 were each named. Resolved here:

| Example | Why | When |
|---|---|---|
| **A9L on a 5.8 Windsor** (4.00 × 3.50 in, 5766 cm³: INFERENCE dimensions, FACT arithmetic) | Same cylinder count and TFI, so no structural blocker. r = 720.7/617 = **1.168**, closest to the user's 1.153. A common real swap (INFERENCE). With 24 lb/h injectors, X = 24/19.64 = 1.222: beyond the KAM-only band, so KAM pins at MINADP and Lambse averages 1.222 × 0.879 = 1.07 (calculation) | After EP2, on today's engine model |
| **CZAW0/T4J1 on the BOA** | The only public image that meets all four selection criteria: EDIS-6, six injector channels, a 2.4 µs tick, and a known vehicle (so a home run is possible). "CZAW0 – '94/95 3.8L Thunderbird" (FACT, Moates page fetched this session); EDIS-6, SAW on HSO 8, six injector channels (FACT, `ignition-by-strategy.md`). Sequential fuel and MAF metering are INFERENCE. r ≈ 489/633 = 0.77 (INFERENCE: 3.8 Essex 96.8 × 86 mm, recalled; the real r comes from T4J1's own SARCHG once read). The direction is the reverse of the user's: a bigger engine's strategy on a smaller engine, so Load reads low, part-load spark advances and knock margin matters | After ignition-edis E1-E4 and a T4J1 plant profile |
| VET1 on the BOA | Also EDIS-6, six sequential channels (FACT, `ignition-by-strategy.md`), but the vehicle is UNKNOWN (Moates lists only "VET1.DEF (edit only)", FACT; since then its ledger names the 1994 Explorer 4.0 automatic and it runs on the 4.0 OHV, `definitions/vehicles/ford-explorer-40-auto-1994.toml`). Without a vehicle there is no home engine to prove "matched" first | Once its vehicle is identified |
| ANY1 on the BOA | The engine-family relative ("4.0L '93/94 Explorers and Rangers", FACT Moates; the 4.0 OHV is Cologne-family, INFERENCE). It is ignition-edis E4's first EDIS-6 profile, so it runs first. But it fires injectors in two banks (FACT), so it is a weaker fuel test | First V6 run, as soon as E4 lands |
| 1GAA on the BOA, then 1GAA on a Duratec 25 | The real baseline, and the user's example reversed: r = 424/489 = 0.867 | When the J3 dump exists (ignition-edis E6). The image is private |

**Every cross run needs a home run first.** Strategy X on its own engine definition must pass the matched test (open-loop λ ÷ Lambse ≤ 2 %) before X on engine Y means anything. T4J1 therefore needs a 3.8 Essex engine definition, sourced like the 5.0's.

## 8. UI, session and API

UI copy follows [ui-polish](./ui-polish.md) §1.1, §3.1 and §8:
- no plan, gap, source, hedge or FACT/INFERENCE/UNKNOWN text on screen;
- missing values are `--`;
- missing capabilities are disabled controls with a tooltip naming the missing profile part;
- no dashes.

**Conflict:** ignition-edis.md (Risks) says every non-FACT parameter is "shown as such in the UI and the session output". That contradicts ui-polish §8.3. **Resolved for ui-polish:** labels and sources appear in session output, definition files and exported reports only.

**Gates** (capabilities, never strategy names):

| Control | Capability | Tooltip when missing |
|---|---|---|
| Vehicle: Engine; engine and hardware pickers | Plant I/O map | `No engine profile for this strategy` |
| Fit view (mismatch), Rescale | Plant I/O map + the strategy's engine scalars in the ledger (SARCHG, NUMCYL, slopes, offset, MAF and thermistor curves, TPS thresholds, idle air) | `No engine profile for this strategy` |
| Apply rescale | Remap (workbench phase 5) and the ROM's checksum routine in the profile | `No checksum profile for this strategy` |
| Knock input line readout | Profile names a KI input and KTS output | `--` |
| Run with an incompatible build | — | Run disabled: `Can't run: ECU expects 8 cylinders` |

**Engine panel:**
- Pickers: Engine, Hardware, Vehicle (from `definitions/`).
- Environment: Baro (kPa), Temp (°C), RH (%), Fuel (grade list plus RON, MON, ethanol %).
- Readouts, mono and fixed width:
  - Torque (N·m);
  - Power (kW, hp);
  - BMEP;
  - AFR and λ per bank;
  - MAP;
  - VE;
  - Spark fired;
  - MBT;
  - Knock margin (°);
  - Knock per cylinder;
  - EGT;
  - Damage.
- Unknown values show `--`.

**Fit view:**
- Table columns: Item | ECU | Engine | Ratio | State.
- States are chips: Matched (green), Trimmed / Shifted (amber), Pinned / Out of range / Incompatible (red).
- Live strip: KAM map against the clamps, Lambse against its clips, Load against VE.

**Dyno routine** (Instruments):
- Superseded by [dyno](./dyno.md), which owns the dyno (run types, rigs, correction, run records, compare) and replaces the `dyno { rpm, hold_s }` step below.
- A steady-state hold per RPM with an absorber torque.
- Plots torque and power against the published peaks.
- The peaks are drawn as points with no source text.

**Session and API:**
- The session `engine` status gains `torque_nm`, `power_kw`, `power_hp`, `bmep_bar`, `imep_bar`, `ve`, `mbt_deg`, `spark_deg`, `knock_margin_deg`, `knock_ki[]`, `damage[]`, `egt_c[]`, `afr[]`, `lambda[]` and `misfire[]`.
- New commands:
  - `build_load` (a build file);
  - `set_engine_def`, `set_hardware`, `set_vehicle`;
  - `set_environment { baro_kpa, temp_c, rh, fuel }`;
  - `set_override { key, v, unit }`;
  - `fit_report` (§7.3 JSON, with labels);
  - `rescale_preview` (cells and scalars that would change);
  - `rescale_apply` (via workbench remap).
- New routine signals: `torque`, `power`, `bmep`, `afr`, `ve`, `mbt`, `knock`, `knock-margin`, `damage`, `egt`, `misfire`, `kam-pinned`, `lambse-pinned`, `load-ratio`.
- New routine step: `dyno { rpm, hold_s }`.
- MCP tools mirror the commands (workbench component 6).

## 9. Validation

**Published figures** (only peaks are sourced; no factory torque curve was found for any engine, UNKNOWN):
- 5.0 re-rating: 372.9 N·m at 3000 and 205 hp at 4200, both within ±5 %.
- 1987-92 figures reported alongside as a second check.
- BOA (275 N·m at 4500, 195 PS at 5750) and Duratec (224 N·m at 4250, 170 hp at 6250): within ±10 %, flagged illustrative until friction and burn data exist.

**A9L tests stay meaningful** (`tests/engine_a9l.rs` and the routines):

| Invariant | What protects it |
|---|---|
| Open-loop λ ÷ Lambse ±2 % at 1000-5000 RPM, −7/20/88 °C, no port film (was `cold_fuel_loss` 0) | Matched hardware default; MAF reads throttle + idle flow; λ from fuel delivered into the cylinder; film settles in 3 s; RH 0 default; EGR off |
| Closed loop holds λ 1 ±2 %, Lambse oscillates | EGO model per §4.8 |
| Idle 600-900 RPM, band < 80; ISC 0.1-0.8; ECU RPM within 15 | Friction A from the idle balance; leak about 0.5 lb/min plus fn9256 gives about 35 % duty; torque spread over 180°; idle MBT > 31° |
| KOER idle-up 1350-1850 RPM at 30°, λ 0.9 | Idle valve reaches 2.35 lb/min; torque surplus checked |
| Blip > 2500 RPM and back; gears; lugging in 5th stalls | Same idle calibration; low-RPM WOT torque from the VE shape |
| Warm-up to 80 °C in 5-20 min, then 88-102 °C | Coolant heat ≈ 30 % of fuel heat at idle and light load |
| WOT pull: airflow > 400 (since RUTH R7 `ve > 0.4`, the same check per swept volume on any engine), spark 10-40°, λ 0.75-0.98 | VE about 0.85 |
| Cold start −7 °C: 700-1600 RPM, later closed loop at λ 0.95-1.05 | The port film's steady loss (1 − v)u; misfire limits wider than the cold enrichment |
| No codes 14/18; KOEO/KOER 11; no dropped PIP | Crank scheduling unchanged; BP at the default baro equals today's constant |

**Known A9L behaviours that must emerge:**
- Advancing idle spark raises idle RPM.
- Stock WOT spark is 1-5° short of MBT.
- No knock on ON 87 at stock spark. On ON 85 at 3000 RPM, borderline sits about 4° above stock spark (26.0° against about 22°, FACT run and fn9504).
- Open-loop WOT λ is about 0.85.

**New tests:**
- MBT puts 50 % burned at 8° ATDC ±3°.
- Borderline spark rises with octane.
- Humidity 50 % gives about 0.7 % lean in open loop.
- Baro 80 kPa changes the ECU's Bp and reduces torque in proportion to density.
- E10 gives about 4 % lean in open loop and λ 1 in closed loop.
- The cross-engine predictions of §7.5 (A9L on the 5.8; 24 lb/h injectors) match within ±2 % in λ and ±3 counts in KAM.

## 10. Phases

| Phase | Delivers | Proof |
|---|---|---|
| **EP0. Standalone core** (no `engine.rs` edits, can start now) | `src/defs.rs`: TOML-subset loader, schema, units, label rules, refusal on missing fields, `cal:` resolution against a Rust-side A9L ledger. `src/cycle.rs`: the per-event cycle ported from `proto.rs`, with `Arc<EnginePre>`. The prototype and runs are in `evidence/engine-physics/` | The files in §6 parse; a build missing `manifold_volume` is refused with the field named. `cycle.rs` reproduces `run_calibrated.txt` (5.0 WOT 3000 MBT 24.5° ±0.5, idle IMEPg within 1 %). The same input twice is bit-identical. Benchmark ≤ 20 µs per event at 2°. **Done:** all four met (10.3 µs per event at 2°); details in the status line |
| **EP1. Layer split** (after ignition-edis E1) | `EngineConfig` split into Engine / Hardware / Vehicle / Environment. The plant's sensors and fuel come from hardware. Matched default = the strategy's `cal:` curves. BP from baro. Moist air (RH 0 default). Air pump keeps the 0.35 fraction by default, with an optional kg/h flow; until a flow is sourced, KOER 44/94 is marked not diagnostic in the fit report | Every A9L test passes unchanged. The BP period at 101.3 kPa equals `A9L_BP_HALF_PERIOD`. With RH 0 and matched hardware, the outputs equal today's bit for bit on a 60 s routine |
| **EP2. Fit report and parameter-only foreign runs** (today's combustion) | `fit_report` before, during and after a run; session signals; A9L-on-5.8 and 24 lb/h builds | 24 lb/h: part-load KAM cells reach 97 and mean Lambse is 1.07 ±0.02 while engine λ holds 1 ±2 %. 5.8: Load ÷ plant charge = 1.168 ±1 % and the spark cell cursor moves as predicted. An 8-cylinder strategy on a 6-cylinder engine is refused as incompatible |
| **EP3. Breathing** (N1 built the orifices, the pressure-ratio term and exhaust pressure for naturally aspirated engines, `na-breathing.md`: WOT MAP within 1.4 to 2.5 kPa of baro at 3000 RPM, warm idle 26.7 to 30.4 kPa) | Throttle and idle orifices, VE with the pressure-ratio term, exhaust pressure, residual/EGR, MAF pulsation; idle recalibrated; friction A refit from the idle balance at the new idle VE | Idle tests pass; warm idle MAP 30-36 kPa; WOT MAP within 5 kPa of baro at 3000 RPM; 5.0 VE 0.85-0.88 at 3000 RPM WOT; a charged engine unchanged (its breathing is `src/induction.rs` already: boost plan B1-B5) |
| **EP4. Combustion** | Per-event cycle in the plant, torque spreader, Chen-Flynn friction, accessories, thermal split, EGT to the EGO and catalyst, power outputs; `legacy` switch | Re-rated 5.0 peaks within ±5 % on a dyno routine; §9 behaviours; warm-up 5-20 min; slowdown ≤ 5 % at V8 6000 RPM |
| **EP5. Knock, octane and fuels** | Livengood-Wu integral, KI front end on HSI1 (for profiles with KI), damage, fuel table, octane index | Borderline rises with ON; stock A9L clean on ON 87; E10 test; probe recipe run across the public set and the knock-enabled strategies listed |
| **EP6. Tuning loop** (after workbench phases 4-5) | `rescale_preview` and `rescale_apply`; spark proposal from MBT/borderline | A9L-on-5.8 after rescale: open-loop λ ÷ Lambse ≤ 2 %, KAM within ±4 counts of 0x80, KOER 11, spark ≤ borderline − 2° on the chosen fuel. The exported image passes its own checksum |
| **EP7. V6 cross runs** (after ignition-edis E1-E4) | 3.8 Essex and BOA definitions (BOA re-run with IVC 62 / EVO 56); `ecm-coil` ignition kind; ANY1 and T4J1 home runs, then on the BOA | Home run matched (λ ÷ Lambse ≤ 2 %); on the BOA, Load ratio equals the r from T4J1's SARCHG ±1 %, and the bands predicted before the run match those observed |
| **EP8. UI** | Engine panel additions, Fit view, Dyno routine plot, environment controls; capability gates | Screenshots on A9L (matched, 5.8, 24 lb/h); copy lint passes; gates checked on a strategy with no profile |

## 11. Dependencies

- **ignition-edis E1** (crank-angle scheduler, N cylinders, firing order, per-cylinder arrays, `SparkEvent`). EP1 and EP4 build on it. The EDIS rewrite of `engine.rs` is in progress, so EP1 starts after E1 merges; EP0 does not touch `engine.rs`.
- **ignition-edis E4** (native EDIS strategy profiles, per-image HSO tick) for EP7. **Amendments requested:**
  - geometry and firing order move from the profile to the engine definition (§3.1);
  - add `IgnitionKind::EcmCoil { ckp_teeth, ckp_gap_btdc, coil_pairs }`;
  - torque summed per spark event is replaced by the per-event cycle (EP4).
- **definition-workbench:**
  - phase 1 (`Clone` and snapshots) for verify-from-snapshot;
  - phases 2-4 (ledger with axes, `[plant]` and `[engine]` sections) for strategy assumptions beyond A9L;
  - phase 5 (remap and checksum) for EP6.
- **faults** (`faults.md` §1.5, §5): engine hardware faults are built first on today's mean-value model (faults phase FE, after faults F3 and ignition-edis E4 S7), with per-cylinder fuel, λ and torque weights. Each later phase gives some of them a richer model behind the same fault kind:
  - **EP1:** the real injector dead-time curve against volts from the hardware layer (FE adds the parameter, defaulting to the ROM table), so a weak battery or a wrong ROM dead-time table gives a real λ error; the crystal-error fault (`ClockScale`) needs the timebase in the same plant code.
  - **EP3:** vacuum leak as an orifice with Ψ(pr) upstream of the cylinders and downstream of the MAF; EGR stuck open as gas (orifice, dilution); restricted exhaust as exhaust pressure in VE and residual; carboned ISC as an orifice scaled on fn9256; cam out a tooth in the valve events.
  - **EP4:** low compression as charge loss and lower effective compression ratio; misfire and rough idle as per-event crank-speed ripple in the PIP/CKP edge times (also the EEC-V misfire monitor stimulus); poor atomisation as a port film per cylinder; cranking-speed variation.
  - **EP5:** low octane, carbon (compression ratio up) and hot spots; KI sensor faults for knock-enabled strategies.
- **ignition-switch** (built, branch `ignition-switch`): cranking with a starter torque against the new friction (Chen-Flynn at low S_f) must still reach the start RPM; T14-style stall tests rerun after EP4. EP1's rewrite of `engine.rs` must keep the hooks the key added (build plan D19, D3):
  - `firing` needs `ctl.supply.key.ignition()` as well as Run, and `update` forces the mode to Off while the ignition is off;
  - the starter gate, `ctl.supply.key.starter()`: `set_supply`'s Start edge cranks, `run_mode` cranks a stopped engine while START is held, the starter torque in `physics` applies below 500 RPM while START is held, and `starter_overrun` is set when START is held more than 1 s after Run;
  - the battery charges only with the ignition on;
  - the crank gate's `mode_s` is zeroed on entry to Crank from any source (`prev_mode`);
  - the `InputModel` supply methods (`set_supply`, `vpwr`, `running`, `can_crank`, `power_on`).

## 12. Risks and UNKNOWNs

**Risks:**
- **Calibration is circular for the 5.0** (INFERENCE). VE level, friction A and tau_mult are all fitted on A9L data. The cross-engine numbers are predictions from one fit. Mitigation: one independent measured point (dyno sheet, logged knock-limited spark) for a second engine.
- **Prototype values in definitions.** Rod lengths (129.3, 139.2 mm), the 5.0 valve events, burn references and the BOA friction are INFERENCE placeholders. They are labelled as such and must not be quoted as data.
- **Idle-VE assumption.** It moves friction A from 0.81 to 0.94 bar. It is settled only when an idle MAP figure for the 5.0 is sourced.
- **Thermactor artefact.** KOER 44/94 is not diagnostic until the air pump flow is sourced.
- **Cross-platform last-bit differences** in `ln`/`exp`/`powf` (INFERENCE). Snapshots stay exact on one machine.
- **Performance** if a future engine needs 1° steps: 25 µs per event, still under 10 % for a V8 at 6000 RPM.

**UNKNOWN:**
- BOA:
  - air-meter type and curve;
  - injectors, regulator, thermistors, EGO count;
  - knock sensor, idle valve;
  - throttle bore, manifold volume;
  - rod length, inertia;
  - EGR (CONFLICT).
- Mondeo V6:
  - EEC-IV/EEC-V cut-over date (CONFLICT: 1995ish against 08/96);
  - processor and catch codes;
  - firing order;
  - manual-car ignition;
  - engine code (SEA is recalled, not verified).
- 5.0:
  - compression (9.0 against 9.2);
  - valve events and sizes;
  - throttle and MAF sizes;
  - re-rating year and RPM;
  - octane wording for 1989-93.
- Torque curves for every engine (only peaks are sourced).
- Which HSO carries KTS; which public strategies enable knock.
- 3.8 Essex dimensions and T4J1's SARCHG (to read from the image).

**Repo housekeeping found by the research (no edits made):**
- `edis.md:184`: "check the BOA order" becomes INFERENCE 1-4-2-5-3-6 from the BOB manual.
- `engine-sim-a9l.md` §10 still lists the MAF unit as UNKNOWN; this is superseded by line 347 (0.3168 kg/h per count).
- `edis-sources-report.md:216` (Cologne 12V on EDIS-6) is refuted for the Mk1 Scorpio/Granada. Haynes p.138-139 says it has a distributor with the module on it and no crank sensor (FACT).
- `ignition-by-strategy.md` and `2026-11-19-corpus-ignition-scan.md:193`: the vehicles for ANY1 and CZAW0 are now FACT from Moates.

## 13. Sources

**Web** (fetched or rendered in the research sessions unless noted; LMR, SAE 900616 and SAE 810494 were read as search results or abstracts):
- Amiel & Tartakovsky, SAE 2016-32-0006: https://ticel.net.technion.ac.il/files/2017/02/2_Amiel-and-Tartakovsky_2016-32-0006.pdf
- Douaud & Eyzat, SAE 780080: https://saemobilus.sae.org/papers/four-octane-number-method-predicting-anti-knock-behavior-fuels-engines-780080
- Chen-Flynn: https://x-engineer.org/mechanical-efficiency-friction-mean-effective-pressure-fmep/
- Woschni (libICEpost): https://libice-post.readthedocs.io/en/stable/autoapi/libICEpost/src/engineModel/HeatTransferModel/Woschni/index.html
- Aquino, SAE 810494: https://saemobilus.sae.org/papers/transient-a-f-control-characteristics-5-liter-central-fuel-injection-engine-810494
- Hendricks & Sorenson, SAE 900616: https://saemobilus.sae.org/content/900616
- 5.0:
  - https://steeda.com/fox-body-horsepower-torque
  - https://www.steeda.com/1990-mustang-specs-details
  - https://lmr.com/products/1989-Mustang-Specifications
  - https://www.f150hub.com/specs/302.html
  - https://performanceparts.ford.com/part/M-6250-E303
  - https://www.fordmods.com/download/file.php?id=34318
- BOA:
  - https://en.wikipedia.org/wiki/Cologne_V6
  - https://auto-data.net/en/ford-scorpio-i-gae-gge-2.9i-24v-195hp-8168
  - https://fordscorpio.co.uk/24valve.htm
  - https://fordscorpio.co.uk/maffunction.htm
  - https://workshop-manuals.com/ford/scorpio_1995_10.1994-06.1998/mechanical_repairs/3_powertrain/321_engine/321-05_29_v6_24v_cosworth_engine/specificationsgeneral_specifications/
  - https://forum.retro-rides.org/thread/123146/boa-cosworth-ecu-wiring
- Cologne 12V:
  - https://www.manualslib.com/manual/1207195/Ford-Scorpio.html?page=138
  - https://www.fordbook.ru/en/other/scorpio-1/power/v6/tehnicheskie-harakteristiki-dvigateley-v6
- Duratec and Mondeo:
  - https://en.wikipedia.org/wiki/Ford_Duratec_V6_engine
  - https://www.fordbook.ru/en/mondeo/1/engine/fuel/diagnosis-of-fuel-injection-system
  - https://www.fordbook.ru/en/mondeo/1/engine/fuel/fuel-injection-system
  - https://www.fordbook.ru/en/mondeo/1/engine/fuel/specifications
  - https://mondeoclub.ru/download/pub/eeciv.pdf
- Strategies: https://shop.moates.net/pages/ford-strategies-supported
- Codes:
  - https://mustangsandmore.com/ubb/EECIVcodes.html
  - https://therangerstation.com/tech_library/3digitcodes.shtml

**Cited from recall (INFERENCE):** Heywood, *Internal Combustion Engine Fundamentals* (1988); Guzzella & Onder; Metghalchi & Keck (1982); Hires et al. (1978); Fox, Cheng & Heywood, SAE 931025; Kalghatgi, SAE 2001-01-3584; Curtis/Aquino, SAE 961186.

**Repo:**
- `emulator/src/engine.rs` (main 4845bc2), `routine.rs`, `harness.rs`, `tests/engine_a9l.rs`, `testdata/A9L_lst.txt`
- `research/05-hardware-io/`: `engine-sim-a9l.md`, `a9l-tables-and-idle.md`, `tables.md`, `edis.md`, `hsi-koeo-research/a9l-selftest.md`, `edis-research/`
- `research/04-memory-map/kam-and-adaptive.md`
- `research/09-calibrations/`: `ignition-by-strategy.md`, `roms/public/catalog.tsv`, `1GAA/technical-notes.md`
- `research/10-sources/`: `GUFB.xdf`, `pdfs/GUFB-strategy-book.txt`, `pdfs/ford_eectch98.pdf`, `edis/msns-findedis-euro.txt`, `edis/wikipedia-ford-edis.txt`
- `emulator/docs/plans/`: `ignition-edis.md`, `definition-workbench.md`, `faults.md`, `ignition-switch.md`, `strategy-engineering.md`, `ui-polish.md`

---

Evidence files are in [`evidence/engine-physics/`](./evidence/engine-physics/): `proto.rs`, `run_calibrated.txt`, the four example TOML definitions, `strategy-on-foreign-engine.md` (the full mismatch report), `xdf_index.txt`, and web captures (`dl-mondeo/`, `dl-ect/`).
