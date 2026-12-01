# N1: physical breathing for naturally aspirated engines

**Status: built (2026-11-27).** Every shipped naturally aspirated engine breathes through the
same mean-value intake model as the charged engines, on numbers from its own engine file. The
legacy divider stays only as a labelled PLACEHOLDER for an engine file that gives no intake.

## 1. The problem

`breathe_natural` (`src/engine.rs`) set the manifold pressure ratio to
`area / (area + 1.6e-4 x rpm)` with `area = 0.01 + 0.10 x idle valve + 2.0 x throttle^1.5`. The
constants have no dimension and no source, and the law knows no throttle bore, displacement or
volumetric efficiency. At wide-open throttle it left 82 kPa at 3000 rpm, 75 kPa at 4500 and
69 kPa at 6000, where a real naturally aspirated engine is within a few kPa of ambient.

Found on RUTH (research `05-hardware-io/ataff-definition/r3-fuel-scaling.md` section 7, run B):
its load reached only 0.56 at wide open, its load threshold for open loop (0.75, 1:3316) was
never reached, and its barometric learn settled at 18.7 inHg at sea level.

## 2. Design

- **Model.** `induction::Passthrough`, unchanged: an air filter (incompressible restriction), the
  filter-box volume where the air meter sits, the throttle and the idle valve as one compressible
  orifice (`pi/4 x bore^2 x Cd x throttle^1.5` + closed-plate leak + valve area x valve share),
  the manifold volume, the cylinders' pumping (`VE x (rc - (p_exh/p_man)^(1/gamma)) / (rc - 1)`)
  and a quadratic exhaust back-pressure; two pressures, one linearised-implicit 1 ms step
  (`boost-model.md` D3, D4). It is the charged engines' intake with the compressor taken out.
- **Where the numbers live.** The engine file's `[induction]` table (section 3). `PlantDef` reads
  them into `IntakeDef`; `EngineConfig::with_engine` turns them into a `Passthrough` on the
  file's `[plant] displacement`; `EngineSim::new` fits it (`ChargedParts::Pass`). A `[boost]`
  engine names the same parts in `[boost]` and may not also give them in `[induction]`.
- **The idle valve's flow against duty** is the strategy's: `[plant] isc_flow` in its ledger, the
  module's own transfer read backwards (section 5). Without the key the valve passes in
  proportion to its duty, which is a stand-in.
- **The legacy divider** remains in `breathe_natural` for an engine file with neither `[boost]`
  nor the `[induction]` intake keys (a user's file written before N1; test fixtures that build an
  engine from a bare `[plant]`). It is labelled PLACEHOLDER in the code. No shipped engine file
  uses it: `tests/breathing_natural.rs` `every_naturally_aspirated_engine_file_gives_its_intake`.
- **Not changed.** The throttle's opening law (`throttle^1.5`, INFERENCE, shared with the charged
  engines), the torque line (88 N m per gram of air per cycle), the friction line and the MBT
  line. They are generic stand-ins of the mean-value plant (engine-physics EP3 to EP5).

## 3. The `[induction]` intake keys

All nine or none, beside `manifold_volume` (which every engine file already has):

| Key | Unit | What |
|---|---|---|
| `throttle_bore` | length | Throttle bore; the open plate's area is `pi/4 x bore^2` |
| `throttle_cd` | (none), at most 1 | Discharge coefficient of the open plate |
| `idle_valve_area` | area | Effective area of the idle valve fully open |
| `closed_leak_area` | area | Effective area past the closed throttle plate |
| `filter_coefficient` | (none) | Air filter and ducts: `dp = c x T x m^2 / p` |
| `filter_box_volume` | volume | Volume between the filter and the throttle (the air meter is here) |
| `volumetric_efficiency` | (none) | Volumetric efficiency with the exhaust at manifold pressure |
| `exhaust_backpressure` | pressure | Exhaust pressure above ambient at `exhaust_reference_flow` |
| `exhaust_reference_flow` | mass flow | The flow `exhaust_backpressure` is given at |
| `manifold_volume` | volume | Intake manifold volume (already required) |

`geometry.compression` supplies the compression ratio of the pumping term.

## 4. The values, and where each comes from

Derived numbers are computed by one rule for every file (the script that wrote them is not kept;
the rules are these):

- **Areas from flows.** A flow the strategy states in lb/min is turned into an orifice area
  choked from 29.875 inHg (the modules' reference, 239 / 8) and 20 degC:
  `area = flow x sqrt(R T) / (p x 0.6847)`, 3.165e-5 m2 per lb/min.
- **Filter.** 3 kPa at the air of the peak-power speed (`VE x displacement x rpm / 120 x 1.204`):
  the middle of 2 to 4 kPa (`evidence/boost/model.md` 5.2, INFERENCE), inside the 5 % of ambient
  Eriksson 2002 gives as the most. Sized, not measured.
- **Exhaust.** 10 kPa at the same flow (the middle of 5 to 15 kPa, engine-physics 4.2,
  INFERENCE); the 5.0 takes the 8 kPa its hardware file already carries.
- **Filter-box volume.** 3.0 L, PLACEHOLDER (the charged engines' value). It shapes only what
  the meter reads on a throttle step.

| Engine | Bore | VE | Idle valve, full | Closed plate | Label and source |
|---|---|---|---|---|---|
| 5.0 HO | 60 mm | 0.82 | 2.35 lb/min, 7.44e-5 m2 | 0.50 lb/min, 1.58e-5 m2 | Bore INFERENCE: vendor table 60 mm, CONFLICT 58 / 56 / 55 mm elsewhere (search summaries). VE INFERENCE: mean of A9L's own wide-open load `Peak_load` fn9C90 (ROM FACT). Valve and leak INFERENCE from A9L's fn9256 and Ithbma / T9102 (ROM FACT) |
| 4.0 OHV | 57 mm | 0.80 | 2.40 lb/min, 7.60e-5 m2 | 0.50 lb/min, 1.59e-5 m2 | Bore INFERENCE: owners' estimates 56 to 58 mm, unmeasured. VE PLACEHOLDER (bottom of Heywood's 0.80 to 0.90). Valve and leak INFERENCE from VET1's idle-air demand and [0xCA7E] (ROM FACT); ANY1 says 2.22 lb/min (CONFLICT, 8 %) |
| Duratec 2.5 | 58 mm | 0.90 | 2.40 lb/min, 7.60e-5 m2 | 0.17 lb/min, 5.38e-6 m2 | Bore PLACEHOLDER (no figure found; sized by the rule below). VE INFERENCE (top of Heywood's band; checked on RUTH, section 6). Valve INFERENCE: RUTH's valve-air axis tops at 9830 (ROM FACT; unit INFERENCE). Leak INFERENCE: RUTH's 1:37AC = 696 (ROM FACT), its load term not evaluated |
| 4.6 SOHC 2V | 65 mm | 0.80 | 2.37 lb/min, 7.50e-5 m2 | 0.45 lb/min, 1.42e-5 m2 | Bore INFERENCE: Mustang 4.6 2V 65 mm (vendor guide), a Crown Victoria owner's 65 mm; the Thunderbird's own not found. VE PLACEHOLDER. Valve and leak INFERENCE from FTE1's 1:361C / 1:3494 and 0x0733 (ROM FACT; unit INFERENCE) |
| BOB 2.9 24V | 60 mm | EXIT's row 9 per runner state (below) | 1.34 lb/min, 4.24e-5 m2 | 0.42 lb/min, 1.32e-5 m2 | Valve INFERENCE from EXIT's (ABAR0) own 1:341E / 1:3550 (column 8, 91 % duty), 2026-12-01. Leak INFERENCE from EXIT's 1:2374 row 0 less its unmetered air (B3b, below; 1:3166 = 1966 says 0.48). Bore as the file says. The plate's part-throttle area is `[induction.throttle_area]` (below) |
| BOA 2.9 24V | 60 mm | 0.90 | 2.38 lb/min, 7.53e-5 m2 | 0.29 lb/min, 9.09e-6 m2 | All PLACEHOLDER or INFERENCE: no strategy on this engine is in the corpus. Valve: the mean of the four above (the valve does not grow with the engine). Leak: their mean per litre (0.098 lb/min per litre) |

- **The BOB's throttle against its travel** (build B3a, `bob-plant-models.md` 1b and 1d, 2026-12-01).
  The `throttle^1.5` law passed about 3 times the area EXIT's throttle air table 1:2374 implies from 50 to
  400 counts above closed, so EXIT's barometric learn ran to its 31 inHg limit at part throttle. The BOB
  files now give `[induction.throttle_area]` (engine-physics §6), the table inverted through the file's own
  pumping at its choked cells (29.92 inHg, 100 degF, a full cylinder taken as one of standard air):

  | Counts above closed | Travel (of 783) | EXIT's total area, m2 | Curve (less the leak) |
  |---|---|---|---|
  | 0 | 0 | 1.76e-5 (10 cells) | 0 (leak 1.52e-5 from 1:3166) |
  | 50 | 0.0639 | 2.63e-5 (10) | 1.108e-5 |
  | 100 | 0.1277 | 3.96e-5 (10) | 2.436e-5 |
  | 200 | 0.2554 | 1.04e-4 (7) | 8.855e-5 |
  | 300 | 0.3831 | 2.09e-4 (4) | 1.942e-4 |
  | 400 | 0.5109 | 2.99e-4 (1) | 2.835e-4 |
  | wide open | 1 | (the table saturates from about 600 counts) | 2.262e-3, the file's 60 mm x 0.8, unchanged |

  `tp_wot` is 959 counts, INFERENCE inside 938-980 (EXIT's default closed 275 + 662 for wide open; P0123
  above 980), so the travel's span is 783 counts. Wide-open air and torque do not move. Open (B3b): on a
  part-throttle drive EXIT still reads about 10 % more air than its model between rows (its unmetered-air
  term, which the plant lacks, and the efficiency curve above its own wide-open row).
- **The BOB's unmetered air, runners and breathing** (build B3b, `bob-plant-models.md` owner's answers
  1, 6-9, 2026-12-01).
  - `[induction] unmetered_air_area` (generic, optional): an orifice from ambient into the manifold that
    the meter does not see. The BOB's 4.43e-6 m2 is EXIT's 1:24BA, 0.140 lb/min, by the area rule above
    (INFERENCE; its path UNKNOWN). EXIT's table 1:2374 is the charge its load reads (the meter plus that
    term), so the throttle-area curve and the closed-plate leak are its totals less the unmetered area:
    the leak 1.32e-5 m2 (0.42 lb/min) is row 0's 1.76e-5 less it.
  - `[induction.volumetric_efficiency_curve_moved]` (generic, optional, beside the curve and switched
    runners): the efficiency with the runners moved, blended with the curve by the runners' position.
    The BOB's two curves are EXIT's row 9 less its unmetered term, carried from the table's 100 degF to
    standard air by the plant's own density law (x 310.93 / 288.15), split by EXIT's VIS schedule and the
    one published open / closed chart's torque ratio (INFERENCE). The plan's 5-9 % shortfall against
    Ford's torque curve was the table's 100 degF reference; converted, EXIT's row is within -4.4 to +2.3 %
    of the fit it replaces.
  - `[induction] runner_actuator = "vacuum"` and its keys: the module's output, a solenoid, the manifold's
    vacuum through a reservoir and check valve, the actuator against its spring (`defs::VacuumRunner`).
    The BOB's thresholds, travel, reservoir and actuator volumes are PLACEHOLDERs.
  - `[friction] a` 0.70 bar: EXIT idles the plant at 858 rpm on 0.407 lb/min metered, inside the
    published log's 0.38-0.42 at 857-872 rpm (INFERENCE).
- **Bore rule for the two engines with no figure** (Duratec, BOA): the open plate's area per
  kg/s of peak-power air is the mean of the two engines with a published bore (5.0: 1.66e-2,
  4.6: 2.00e-2, mean 1.83e-2 m2 per kg/s). PLACEHOLDER until a bore is measured or found.
- **Discharge coefficient** 0.8 for every engine: a fully open butterfly (boost plan D8),
  INFERENCE.
- **Manifold volume** of the 4.0 (4.0 L) and the BOA (3.0 L) was UNKNOWN; it now carries "about
  one displacement" as the Duratec and 4.6 files did, labelled PLACEHOLDER in its `src`.
- **Web sources** could be reached only as search summaries in the build session (the hosts were
  outside its network): every such figure says "search summary, not fetched" in the file's
  `[sources]`. Hosts to allow for a re-check: lmr.com, www.explorerforum.com,
  www.fordservicecontent.dealerconnection.com.

## 5. The idle valve against duty (`[plant] isc_flow`)

With the valve sized from the ROM's own full-open flow, a valve in proportion to its duty passes
several times the air the module expects at a given duty. Run (20 degC shop, engine at 88 degC,
neutral): A9L trimmed its bypass air to its floor (17 % duty) and idled at 760 rpm against its
672 target; RUTH sat at its valve-air floor (1:37AE = 123, 17.6 % duty) at 803 rpm. So the four
strategies without the key gained it, each from its own ROM, as VET1 had it:

| Ledger | From | Idle after (duty, rpm) |
|---|---|---|
| GUFB (A9L) | function 0x9256, air / 9626 at each duty | 37.5 %, 666 rpm (the ROM's own table gives 39 % for its 0.25 lb/min) |
| 58665f2f (ANY1) | function 0xCCFC, air / 9830 (the engine file's valve; 100 % duty passes ANY1's own 2.22 lb/min) | 40 %, 750 rpm |
| CDAN4-1ade4466 (FTE1) | table 1:361C row 0 over function 1:3494 / 9708 (`fte1-idle-air-v4r.md` section 5, which had left it out until the valve had the ROM's size) | 43.5 %, 803 rpm |
| ATAFF (RUTH) | table 1:397E row 0 (duty byte / 256) over its column air / 9830 | 32 to 34 %, 725 rpm |
| 50a1cbf8 (VET1) | unchanged | 44 %, 798 rpm (62 % on the legacy divider) |

All are INFERENCE: the valve is taken to pass what the module takes it to pass.

## 6. Results

**Wide open, manifold kPa (model, 30 degC intake air, 101.3 kPa):**

| Engine | 1000 | 2000 | 3000 | 4000 | 5000 | 6000 | at peak power (interpolated) |
|---|---|---|---|---|---|---|---|
| 5.0 HO | 100.5 | 99.8 | 98.8 | 97.0 | 94.8 | 92.5 | 96.6 at 4200 |
| 4.0 OHV | 100.6 | 99.9 | 99.0 | 97.4 | 95.5 | 93.4 | 97.1 at 4200 |
| Duratec 2.5 | 100.8 | 100.3 | 99.9 | 99.3 | 98.5 | 97.3 | 97.0 at 6250 |
| 4.6 SOHC 2V | 100.6 | 100.0 | 99.2 | 98.0 | 96.3 | 94.5 | 97.2 at 4500 |
| BOA 2.9 24V | 100.8 | 100.2 | 99.7 | 99.0 | 98.0 | 96.6 | 96.9 at 5750 |

The legacy divider read 87.8, 82.4, 77.5, 73.2 and 69.4 kPa at 2000 to 6000 rpm on every engine.
Test bounds (`tests/breathing_natural.rs`): within 10 kPa of ambient up to the peak-power speed
(a logged stock car lost 4 kPa over its speed range; an aero engine reads 2 to 3 inHg below
ambient at full throttle on the ground; search summaries) and within 5 kPa at 3000 rpm and below
(engine-physics EP3's criterion); the filter alone at most 5 % of ambient (Eriksson 2002).

**Warm idle on the plant, each strategy's own idle control (settled, 120 s after a hot start):**

| Strategy | rpm | Manifold | Vacuum | Air |
|---|---|---|---|---|
| A9L | 665 | 26.7 kPa | 22.0 inHg | 19.2 kg/h (0.71 lb/min; the ROM expects 0.75 at 672) |
| VET1 | 799 | 27.5 kPa | 21.8 inHg | 19.0 kg/h |
| ANY1 | 749 | 28.6 kPa | 21.5 inHg | 18.6 kg/h |
| FTE1 | 803 | 30.4 kPa | 20.9 inHg | 24.8 kg/h |
| RUTH | 722 | 26.9 kPa | 22.0 inHg | 12.1 kg/h |

The legacy divider idled the same engines at 22.3 to 27.3 kPa. Bound: Ford's service check takes
15 to 22 inHg as normal (1994 Mustang workshop manual section 03-00; MOTOR and the ASE guide give
17 to 21 inHg at sea level; search summaries). The plant sits at the deep end of it, and RUTH read
22.7 inHg while its idle was still settling: open item 1. The test asserts 15 to 23 inHg, the
extra inch a labelled PLACEHOLDER allowance (`IDLE_DEEP_GAP_INHG`), and a physical floor: the
manifold cannot be lower than the idle air needs at the file's full efficiency.

**RUTH (group D's run B: idle 122 s, then 1500 rpm / 10 %, 2500 / 25 %, 3500 / 50 %, 4500 / 100 %,
6000 / 100 % on the dyno; the scratch ledger with D's traced fuel values, an experiment as in
D's note):**

| | Legacy divider | N1 |
|---|---|---|
| Manifold at 4500 / 6000 rpm wide open | 75.1 / 69.1 kPa | 99.0 / 97.3 kPa |
| Load 0x1316 at 4500 / 6000 rpm wide open | 0.563 / 0.518 | 0.828 / 0.812 |
| Load at 2000 / 3000 / 4000 / 5000 / 6400 rpm wide open (a second run, wide open only) | 0.649 / 0.611 / 0.577 / 0.547 / 0.509 | 0.835 / 0.832 / 0.828 / 0.824 / 0.810 |
| Barometric learn 0x089A | 0x95F2 = 18.7 inHg | 0xEF27 = 29.89 inHg |
| R60 bit 7 (load at or above fn 1:3316, 0.75) | never set (R60 = 0x10) | set (R60 = 0x90); R68 bit 6 follows (0x41) |

The barometric learn is the module's own check of the plant's air against its TP air table
(`r2-fuel-air.md` section 3): it learned at 2500 rpm / 25 % and 3500 rpm / 50 % throttle and
settled within 0.03 inHg of the standard atmosphere (29.92). The engine file's values were written
before this run and none was changed after it. INFERENCE: it confirms the product of the Duratec's
volumetric efficiency (0.90), bore (58 mm, PLACEHOLDER) and the throttle's opening law at those two
points, not each of them alone.

## 7. What moved in the tests

The first full run on the new intake failed 26 tests; each was read against the ROM or the
physics before it was touched. No module memory is written and no input is held in any of them.

**The dyno or the driver now sets a different throttle for the same condition** (a 20 % plate is
a brisk pull through a real throttle, not a 34 kPa cruise):

| Test | Change | Why |
|---|---|---|
| `routines/stall.routine` (A9L `stall`, `routines_run_back_to_back`, `routines_vet1_stall`, ANY1's) | `wait 4` at 20 % throttle became `wait until mph >= 8` | 4 s at 20 % now reaches 25 mph, where fifth is 600 rpm and the engine keeps running; the routine means walking pace |
| `engine_a9l::lugging_in_top_gear_stalls` | the same: to 8 mph, then fifth | the same |
| `edis_any1::any1_fired_advance_follows_its_own_spark_table` | throttle 0.222 became 0.1233 | the test point is the module's Load 8835 at 2500 rpm; 0.1233 of the 57 mm throttle gives it exactly |
| `eec_v_trans::fte1_drives_through_its_gears_and_locks_its_converter` | 45 % to 58 mph, then 7 % (was 45 % for 45 s, then 18 %) | the old openings now take the car to 104 mph and cruise at 66 kPa and 101 mph, outside the purge monitor's 30 to 70 mph and load window, so it never ran |
| `routines_anti_stall`, `routines_t4j1_stall` (charged engines, through the routine) | ANTI: every check passes (was [13, 14]); T4J1: [22] (was [13, 14]) | at 4 s of 20 % these cars were at 18 and 21 mph and lugged on in fifth; at walking pace they stall as the routine means. T4J1's L22 then reads 1088 rpm on its ROM's desired idle of 1008, as before its supercharger |
| `eec-bench` `a_replayed_log_gives_the_same_machine`, and the probe example in `bench/README.md` | the calibration edit moved from 0x95DE (row 2, Load 0.20) to 0x95FC (row 5, Load 0.50) of the load-management spark table 0x95C4, column 6 (2000 rpm); the README's two cells from rows 2 and 3 to rows 4 and 5 (0x95F2, 0x95FC), with its readings | the edit must be in a cell the engine reads. At 2000 rpm on the dyno 15 % throttle now gives Load 0.418 (row 4.16) and 20 % gives 0.508 (row 5.08); it was row 2.52. The old rows cannot be reached by closing the throttle: at 12 % and less A9L is in its closed-throttle spark (15 deg, Load 0.24 and under) and does not read this table. The throttle openings are unchanged |

**The module's own behaviour shows where the legacy plant hid it:**

| Test | Change | Why |
|---|---|---|
| `routines/wot-pull.routine` L19 | `expect lambda 0.75..0.98` became `0.65..0.98` | at real wide-open load A9L asks 0.70 to 0.74 warm (its Lambse, delivered within 0.1 %: `open_loop_lambda_matches_lambse`) |
| `engine_a9l::open_loop_lambda_matches_lambse` | the -7 degC, 5000 rpm, wide-open point is checked as injector-limited | Lambse 0.57 on 770 kg/h asks 25.7 g/s; eight 19 lb/h injectors pass 19.8 g/s held open. Every other point still within 2 % |
| `routines_vet1_stall` | L22 fails (2 passed, [22]) | 5 s after the restart the engine is at 1025 rpm on the ROM's own desired idle of 992 (0x015C = 62); the legacy valve held it at 760, 230 under the target. As ANY1's L22 already did |
| `routines_vet1_cold_start` | L11 fails too (4 passed, [11, 12]) | 1636 rpm 5 s after the -7 degC start, coming down to the ROM's 1536 from a flare of 2343 |
| `routines_vet1_wot_pull` | L17 passes (3 passed, [16, 19]) | 505 kg/h at the limiter (371.6 before); the engine climbs through half fuel to the all-fuel cut, 5404 rpm |
| `vet1_rev_limit_in_neutral` | peak bound 5300 became 5400 | peaks to 5345: a third more air at wide open, so it gains more between the cut lifting and setting |
| `vet1_hot_key_start_idles` | an open-loop reading is confirmed on a second read 0.2 ms later; none allowed (one was) | two samples fell in Check_Timers' Wrmego window (Reb.2 clear, R69.5 clear); the idle is steady and closed |
| `routines_any1_wot_pull` | L17 passes, L18 fails; the asked mixture band 0.69..0.72 became 0.75..0.95; the fired spark is checked against the commanded | 495 kg/h; the module commands 8.0 to 8.9 deg from 5000 rpm at its Load ceiling and it is fired as commanded; it asks 0.76 to 0.78 through the pull and raises Lambse towards 1 while it holds the limiter (OPEN: not traced) |
| `any1_desired_idle_is_the_roms` | Dsdrpm after `stall.routine` 69 became 71 | the word is falling through its filter at the read; the restart's instant moved |

**Format and fixtures:**

| Test | Change | Why |
|---|---|---|
| `defs_files`: `the_boa_engine_alone_lacks_its_inertia` (renamed), `the_4_0_ohv_engine_lacks_only_its_unsourced_fields` | `induction.manifold_volume` left the missing lists | both files now carry a PLACEHOLDER manifold volume for the intake |
| `ledger_format::isc_flow_is_a_rising_curve` | GUFB has the key; the helper takes it out before adding its own | section 5 |
| `engine::tests::bank_fire_fuel_is_smooth_through_rpm_changes` | charge-to-charge step 3 % became 4 % | throttle and valve shut on the dyno: choked leak air goes as 1 / rpm and the pressure-ratio term is steep that deep (3.3 % as the ramp passes 1000 rpm) |

**Goldens re-recorded:**

| Golden | Was | Now | Why |
|---|---|---|---|
| `tests/data/a9l-config.txt` | no `intake` | `intake: Some(Passthrough { .. })` added, nothing else | the configuration carries the engine file's intake |
| `tests/data/a9l-readings.txt` (1500 rpm, 20 % throttle on the dyno) | MAF 295, Load 0.343, spark 35.0, pulse 8.45 ms, Lambse 0.906, ECT 190 F | MAF 481, Load 0.562, spark 16.0, pulse 15.79 ms, Lambse 0.767, ECT 196 F | 20 % of the 60 mm throttle passes 1.6 times the air; the module reads its tables at that load |
| `engine_natural` (renamed `natural_breathing_is_pinned`) | A9L 0x495a7b69693eda4a, ANY1 0xe2fa9af2212371c2, VET1 0x8e2c343aced9ecbd | 0x84cfcbdc72b07eb4, 0xc078fac657e1fd89, 0x0b0e101fde87f3f1 (Linux) | every state of the run moves with the breathing |
| `tfi_golden` `GOLDEN`, `GOLDEN_T0` | (1348, 1346, 1347) and (1354, 1352, 1353) edges | (1346, 1344, 1345) and (1355, 1354, 1355) | the crank's air and catch instant move |

Unchanged and passing: A9L KOEO and KOER, the key starts and cold starts, the drives, T4J1, ANTI,
the FTE1 plant tests, RUTH's start, idle and closed loop (`tests/ruth.rs`), the EEC-IV regression.

## 8. Open

1. **Volumetric efficiency against engine speed.** One value per engine holds from idle to the
   red line. A real engine fills worst at idle speed (A9L's own `Peak_load` is 0.675 at 1000 rpm
   against 0.855 at 3500), so the plant's idle vacuum is 1 to 4 inHg deeper than the usual 18 to
   21 and its wide-open air is flat with speed. Fix: a curve `VE(rpm)` in `[induction]` (the 5.0's
   from fn9C90, RUTH's from its TP air table), and the valve-overlap backflow of engine-physics
   EP3. `tests/breathing_natural.rs` carries a labelled 1 inHg allowance until then.
2. **Throttle opening law.** `throttle^1.5` is INFERENCE; the plate-angle area law and a
   discharge coefficient against angle are engine-physics 4.2. RUTH's barometric learn is the
   check at part throttle. An engine file may now give the plate's area against travel
   (`[induction.throttle_area]`); the BOB files do, from EXIT's table (section 4).
3. **Bores** of the Duratec 2.5 and the BOA (PLACEHOLDER), the 4.0's (owners' estimates) and the
   Thunderbird 4.6's own body; the CONFLICT on the 5.0's (60 against 58 mm).
4. **Volumetric efficiency level** of the 4.0 and the 4.6 (PLACEHOLDER 0.80): trace VET1's, ANY1's
   and CDAN4's wide-open load functions, as A9L's fn9C90 gave the 5.0's.
5. **RUTH's closed-plate air**: the load term (function 1:4B5E, word 0x1004) beside 1:37AC.
6. **Idle-air units** of FTE1 and RUTH (1/4096 lb/min is INFERENCE from GUFB and VET1).
7. **The hardware layer.** `definitions/hardware/*.toml` (engine-physics section 6.3) names a
   throttle bore, a closed-plate flow and an idle-air curve per fitted hardware; the running plant
   reads the engine file. When builds feed the plant, the throttle and idle-valve keys belong
   there.
8. **Filter, exhaust and box volume** are sized or placeholder figures, not measured.
9. **The charged engines' closed-throttle areas.** The 3.8 SC and the YB turbo files still carry
   an idle valve and closed-plate leak fitted to the legacy divider's idle (boost plan D8's idle
   rule), and T4J1 and ANTI have no `[plant] isc_flow`. They were not touched here; the same
   tracing (T4J1's own `function.isc_flow`, and ANTI's transfer) would replace the fit.
