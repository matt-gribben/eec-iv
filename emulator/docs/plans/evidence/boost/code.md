# Boost model: code research (plant, ledger, UI, tests)

Scope: what the engine plant does today, where a boost model (turbo for ANTI, Roots supercharger for
T4J1) hooks in, and the smallest set of additions. Read-only survey; no cargo run.

**Reference commit.** edis-e4 `93c759f` (clean worktree, `git status` empty). Lines are
`93c759f:file:line`; the **symbol is the primary reference** because the build lands after main's
explicit-state merge (origin/main `a26e069`), which moves `engine.rs` lines (main's `physics` is at
1094, edis-e4's at 1384). Main's `engine.rs` at a26e069 was read in place (not copied here).

Labels: **FACT** (code line, ROM bytes read here, or a cited trace/run), **INFERENCE** (reasoned),
**UNKNOWN**. Design statements are proposals and carry no label.

ROM images read (python, `tools/peek.py`; `eec-dis` release binary, read-only):
- ANTI: `research/09-calibrations/GHAJ0/roms/ANTI.bin`, sha256 `196bcc17…7e28` (matches the GHAJ0 ledger member).
- T4J1: `research/09-calibrations/CZAW0-e708e5b1/roms/T4J1.BIN`, sha256 `d7c0e87f…2374` (matches the ledger).

---

## 1. The plant today (FACT, 93c759f)

### 1.1 Step order

`EngineSim::step` (`engine.rs:1142`): `select_ignition` → `measure` (outputs since the last step)
→ `run_mode` → `schedule_crank` → `physics` → `drive_inputs`. One step = `STEP_STATES` 5000 states =
1 ms (`engine.rs:48`, `periph.rs:42` 5 M states/s). A boost model therefore reads its actuator duty
in `measure`, integrates in `physics`, and drives its sensor in `drive_inputs`.

### 1.2 Air path (`EngineSim::physics`, `engine.rs:1384`)

- Idle valve opening: `valve = profile().isc_flow_share(out.isc_duty)` (1387).
- Inlet "area": `area = 0.01 + 0.10*valve + 2.0*throttle^1.5` (1402).
- Density: `rho = cfg.baro_kpa*1000/(287.05*(act_c+273.15))` (1403) — baro and ACT only.
- Manifold: running, `target = area/(area + 1.6e-4*rpm)` (1406), a divider between inlet openings
  and engine pumping; `map_ratio` relaxes to it with `tau = manifold_l / pumped_l_s` clamped
  0.01-0.5 s (1407-1409). Not running: `map_ratio = 1.0` (1411).
- `cyl_air_kgh = rho*disp*rpm/120*ve*map_ratio*3600` (1413); `filling_kgh` from d(map_ratio)/dt ×
  `manifold_l` (1414); MAF meter = cyl + filling, no reverse flow, 15 ms lag → `airflow_kgh` (1416-1417).
- VE is one constant, `EngineConfig::ve` = 0.8 (`engine.rs:319`, set 513), INFERENCE (generic).
  `manifold_l` 4.0 (514) for every engine.
- Consumers of `map_ratio` that assume ≤ 1 or a vacuum reading:
  - `mbt = 25 + 15*(1 - map_ratio)` (1476): under boost MBT falls below 25° (sensible direction).
  - `loss_bar = fmep.0 + fmep.1*kRPM + (1 - map_ratio)` (1496): pumping term turns negative under
    boost (net positive pumping work; a turbo's exhaust back-pressure is not represented).
  - `cyl_air_kgh` (1413) and `filling_kgh` (1414): scale linearly, fine above 1.
  - UI: `panels/engine.rs:585` shows `"{map_ratio*100:.0} % baro"`.
- Torque: `combustion = torque_per_gram * air_g_cycle * f_spark * f_lambda` (1495), so more air is
  more torque with no further change. Heat into coolant ∝ `cyl_air_kgh` (1549); ACT soak (1557).
- Constants per engine come from the compiled table `ENGINES` (`engine.rs:437`, struct
  `EngineConstants` 408: firing order, banks, displacement, injector slopes). **`physics` never reads
  a definition file.** `EngineConstants::for_ledger` (430) picks the row by the ledger's
  `[application.*] engine` link, else row 0 (5.0 HO). The test
  `engine_constants_match_their_definition_files` (`tests/engine_any1.rs:41`) keeps rows and
  `definitions/engines/<id>.toml` equal for geometry and displacement only.
- `EngineConfig::for_ledger` (`engine.rs:502`) fills the rest with Mustang 5.0 numbers
  (`baro_kpa` 101.3 at 520, `max_rpm` 6400, `torque_per_gram` 88, `fmep_bar` (0.97, 0.15), vehicle).

### 1.3 Sensors and inputs (`EngineSim::drive_inputs`, `engine.rs:1576`)

- MAF: `ad[ch.maf] = prof.maf_counts(airflow_kgh / maf_kgh_per_unit)` (1591), the ROM MAF curve
  inverted (`EngineProfile::maf_counts`, `ledger.rs:980`); above the curve's top it returns 977
  counts (a saturated meter), below its floor `maf_zero_flow_counts`.
- TP: `tp_closed + throttle*(tp_wot - tp_closed)` = 176..900 counts (`engine.rs:1592-1593`).
- ACT/ECT via the ROM thermistor curve; EGO, NDS, EVP.
- VSS: a square wave on `prof.vss_hsi`, **retuned every step** when its half period changes
  (`retune_hsi_square_wave`, 1607-1612). This is the pattern a MAP-frequency sensor needs.
- **BP is set once, in `attach`** (`engine.rs:1018`, lines 1026-1027): a fixed square wave of
  `bench.bp_half_period_states` on `prof.bp_hsi`. No plant state moves it. `baro_kpa` does not drive
  it (engine-physics EP1 plans "BP from baro"; not built).
- Periph API (`periph.rs`): `set_hsi_square_wave` (608), `set_hsi_pulse_wave` (618),
  `retune_hsi_square_wave` (634, keeps phase continuity), `hsi_square_wave` (647),
  `schedule_hsi_edge` (654).

### 1.4 Reading the module's duty outputs (`EngineSim::measure`, `engine.rs:1255`)

- ISC (1349-1363): `match prof.isc { Pin::Lso(b) => high time in the step; Pin::Hso(ch) =>
  hso_edges[ch].rate(now, ISC_HSO_WINDOW)` duty, else the pin level when no whole cycle is in the
  window; `Pin::Dco(n) => Pin::duce_duty(&cpu.bus, n)` }, then smoothed with τ 0.1 s into
  `out.isc_duty`. EVR the same for `Lso`/`Dco`.
- `ISC_HSO_WINDOW` = 50 ms (`engine.rs:41`). `HsoEdgeRing::rate` (`periph.rs:143`) needs two rising
  edges inside the window, else `None`; the ring holds `HSO_EDGE_RING` = 32 edges (`periph.rs:97`).
- `Pin::output_on` (`ledger.rs:254`) and `Pin::duce_duty` (`ledger.rs:269`) are the generic helpers.
- The LSO duty closure zeroes the bit's accumulated high time as it reads it (`duty` closure in
  `measure`), then `lso_high` is cleared for the step; two readers of one LSO bit in the same step
  would see 0 for the second. A boost binding on an LSO bit must read it once, beside ISC/EVR.
- `isc_flow` (`ledger.rs:921`, `EngineProfile::isc_flow_share` 936) is the precedent for an
  optional per-strategy actuator curve; VET1 uses it.

### 1.5 Modes, dyno, rollers

- `EngineMode { Off, Crank, Run }` (`engine.rs:551`); dyno = `ctl.hold_rpm`, RPM slews 3000 RPM/s
  in `run_mode` (1154), and `physics` still computes torque on the dyno (FACT, dyno.md §0).
  Rollers = `ctl.mph` with hold. A boost model needs nothing special for either: spool follows the
  air the plant computes whether RPM is held or free.
- `key_off` (1006) zeroes rpm; the rebuilt-CPU branch in `update` (1620-1626) zeroes rpm. Any spool
  state must be zeroed at those two sites too.

### 1.6 Ledger profile parsing (`ledger.rs`)

- `EngineProfile` (`ledger.rs:894`): pins, `isc: Pin`, `evr: Pin`, optional `am1/am2`,
  optional `inj_cylinders`, optional `isc_flow`, optional `cid_hsi`, `inputs`, `ignition`, and three
  `PlantCurve`s: `maf`, `thermistor`, `dead_time` (all required).
- `[plant]` allowed keys (`ledger.rs:4287`): `injector_banks, injector_cylinders, isc_flow,
  driven_hsi, driven_ad, pips_per_rev, inputs, ignition`. Optional-key pattern: `isc_flow` parsed at
  4311-4334, refused with a named reason.
- Engine-capability assembly (`ledger.rs:4720-4880`): `pin_in(w, "isc", &["lso","hso","dco"], …)`
  (4746) and `evr` (4747) are the precedent for an actuator signal in several pin spaces; `am1/am2`
  (4749-4760) the precedent for an optional signal pair; `curve(w, role)` (4815-4835) resolves a
  function by `role` and requires its pairs with **X falling strictly** (the plant inverts by
  scanning). `[plant.inputs]` keys at 4342.
- Plant curve roles (`defs.rs:214` `CURVE_ROLES`): `throttle.cd`, `maf.curve`,
  `injectors.dead_time`, `thermistor.curve`, `idle_air.curve`, **`bp.curve` ("Pa" → "Hz")** — a
  pressure-to-frequency role already exists in the defs layer, unused by the plant.
- `CONSUMERS` (`ledger.rs:100-130`): gate sites per capability; `Capability::Engine` lists
  `"EngineSim::for_ledger"`, `"ui Vehicle: Engine"`, `"ui Start"`, … Each site has a
  `// Gate: CONSUMERS[engine] "…"` comment checked by `consumers_match_the_gate_sites`.
- `DashboardProfile` (`ledger.rs:604`): `[readings]` roles; all required except `fuel_in_sync`
  (an `Option`); `A9lReadings::read_with` (`engine.rs:1744`).

### 1.7 Definition files (`defs.rs`)

- `Doc::parse` (`defs.rs:412`) accepts any section name in an engine/1 file (no whitelist;
  `Doc::section` 472 only special-cases `sources` and `overrides`); every field needs a label;
  units from `unit_si` (`defs.rs:69`), which knows `kPa`, `bar`, `inHg`, `Pa`, `L`, `cm3`, `%`, `Hz`,
  `kg/h`, `kg/s`, `K`, `degC`, `rpm`, `1` (no `psi`).
- `EngineDef` (`defs.rs:904`) and its `REQUIRED`/`OPTIONAL` lists do not mention induction beyond
  `manifold_volume`; `EngineDef::from_doc` is used by `cycle.rs` and tests, **not by the plant**.
- `ENGINE_SECTIONS` (`defs.rs:1373`) and `HARDWARE_SECTIONS` (1374) only route build overrides.
- engine-physics.md §3 puts bolt-on parts (throttle body, sensors, idle valve) in the hardware layer;
  a turbo, wastegate, blower, pulley and intercooler fit that rule. The plant has no hardware layer
  yet (EP1 not built).
- `definitions/engines/ford-essex-3.8-sc-1994.toml`: `[induction] aspiration = "supercharged"`
  (INFERENCE) and the note "The engine plant has no boost model". No ANTI engine file exists.

### 1.8 Session, routines, CLI

- `routine.rs` `Signal` (95-128) and `Signal::NAMES` (139…): `airflow` → `s.airflow_kgh`
  (`routine.rs:1151`), `isc` → `out.isc_duty*100` (1154). No pressure signal.
- `session.rs:3625` `engine_status` JSON: `airflow_kgh`, `isc_duty`, … (documented in
  `bench/README.md:556-561`). No MAP.
- `EngineSettings` (`session.rs:219`) has no boost knob; none is needed for phase 1.

### 1.9 UI

- Engine panel readouts (`ui/src/panels/engine.rs`, `readouts` ~556-610): group 1 has the row
  `("MAP", engine "{:.0} % baro", ECU none)` (585) and `Baro` (engine kPa, ECU `bp_inhg`); group 2
  has `ISC duty`, `EGR duty` (engine only).
- Dashboard (`ui/src/instruments.rs`): `DashValues` (492), `dash_gauges` (562) returns
  `(Gauge, Gauge, [Gauge; 6])`; `dial_sizes` (548) divides the width by 6. Tests that pin six dials:
  `instruments.rs:1512`, `1531`, `glossary.rs:1327`, `machine.rs:3447-3453`. Centre column chips via
  `readout(...)` / `readout_off(...)` (Injector PW, MAF, Target AFR, ACT; ~650-660). `EngineSnap`
  (108) is the per-frame copy of plant values.
- Gates: `ui/src/gates.rs` `Control` → `Capability`; tooltip "No profile for this strategy" style
  notes (`NO_FLAG`, `NO_LAMP`, …).
- Glossary (`ui/src/glossary.rs`): already has `axis.Boost`, `axis.Boost time`, `axis.MAP frequency`
  (770-772, from ANTI's definition), `sig.SBS` "Supercharger boost solenoid" (901), `sig.MAP` (821),
  `readout.MAP` "As a share of barometric pressure" (443). Every readout label needs a
  `readout.<label>` entry (glossary tests).
- Shot harness `ui/src/shots.rs`: env-gated ROM shots; T4J1 owns 94-95 (`t4j1_profile`, 2163);
  ANTI has none yet ("ANTI has…" comment at 2055). Main also has `ui/shoot-linux.sh`.

---

## 2. What the ROMs decide (traced; bytes read here)

### 2.1 ANTI (GHAJ0): closed-loop boost on HSO 6, MAP on HSI2, MAF for fuel

Bytes read from ANTI.bin (all match the GHAJ0 ledger entries and `research/05-hardware-io/anti-definition/trace-2.md`, `trace-4.md`):

| Item | Address | Bytes / value | Meaning (label) |
|---|---|---|---|
| MAP-sensor mode | 0xC4D8 | `01` | HSI2 is a frequency MAP sensor; BP = key-on MAP sample (FACT, trace-4 §1, runs) |
| MAP transfer | 0xD2D2 | 12 word pairs (X = Hz × 256, Y = inHg × 512): (65535,43008) (65280,43008) (60800,34017) (55224,30239) (50583,26460) (46464,22676) (42711,18898) (39918,15877) (37696,13307) (34012,8771) (29412,2570) (0,2570) | 115 Hz → 5.0 inHg, 255 Hz → 84 inHg; inverse at 29.92 inHg ≈ 154.0 Hz (calc). Y scale/unit INFERENCE (ledger) |
| Boost-unit transfer | 0xC5C4 | (65535,65208) (37888,65208) (2560,3277) (0,0) | 0x02F0 = 897.55 × inHg − 1211 (FACT arithmetic, scale INFERENCE) |
| Error | code 0x7C2E-0x7C49 | `ldw R32,[R6c+70]; shrw R32,1; shrw R3c,1; cmpw; jc …; negw` | error 0x02E6 = target/2 − meas/2: **positive below target** (FACT, listing) |
| Duty store | 0x7B37 | `stw R30,[R6c+60]` (R6c = 0x0280 → 0x02E0), clamp 0..0x8000 (0x7B1E-0x7B34) | duty = base cell × ACT term + PI; P = error × [0xC4FC]: **more duty when boost is under target** (FACT, sign from listing; trace-4 §2 A/B) |
| P gain | 0xC4FC | `33 03` = 819 | FACT |
| I gain | 0xC4F2 | `9C 00` = 156 | FACT |
| I limits | 0xC4F6/0xC4F4 | 1229 / −819 (×8) when TP > 0xC782(RPM); 0xC4FA/0xC4F8 = 0/0 otherwise | FACT |
| Open-loop fixed duty | 0xC4DE, 0xC4DC, 0xC4E2 | 5734, 410, 16712 (51 %) | error > 5734 → fixed 51 %, Reb.7 (FACT) |
| WOT flag | 0xD880, 0xD87C | 40000, 320 | TP word > 40000 (+320 hyst) sets R24.0 (FACT) |
| Boost-time accumulator | 0xC500 | 39322 | 0x02DC rises at WOT while 0x02F0 > it (FACT) |
| PWM period | [Rf2+0x33E] = 0xC502 | `33 33` = 13107; × 0xCB73 (0x7B3B-0x7B47) high word = 10416 ticks → 0x02EC | 10416 × 2.4 µs = 25.0 ms: **40 Hz** (FACT arithmetic; trace-6 §1 "HSO 6 period 10416 ticks at 40 Hz") |
| Output pin select | 0xD878 | `0D` = 13 | 13: duty on HSO 6; 14 would move it to HSO 7 (Re6.4) (FACT, trace-4 §4) |
| Overboost fuel cut | 0xC4F0, 0xC4EE, 0xDD41 | −4260, 819, 250 | error below −4260 with fault-0x43 count > 250 → Reb.6 → no injector scheduling (FACT, trace-4 §1, run g1v-cut) |
| Boost target table | 0xC5E0 (10 × 11) | top rows 102 106 113 128 196 188 189 189 197 192 161 | WOT target 52220 counts ≈ 59.5 inHg abs ≈ 1 bar boost (scale INFERENCE, ledger) |
| Base duty tables | 0xC64E (10×11), 0xC71F (9×11, first ~8 s of WOT) | 0xC64E WOT rows 54-70 (× 100/128 %) | FACT (trace-4 §2) |
| BP default | 0xD048 | `EF` = 239 (29.9 inHg) | used when the key-on sample fails (FACT) |

Consequences for the plant:
- The wastegate actuator binding is **hso:6** on the reference image (FACT: 0xD878 = 13). That HSO 6
  drives a wastegate solenoid is INFERENCE (trace-2 B5, GHAJ0-ANTI.md §5).
- **Polarity is ROM-decided: more duty must mean more boost** (FACT from the error sign and the
  positive P gain; the hardware reading, a bleed-type solenoid, is INFERENCE).
- The measurement window must hold several 25 ms periods. `ISC_HSO_WINDOW` (50 ms) holds exactly two
  at 40 Hz; with any jitter `rate` returns `None` and the reader falls back to the pin level (0 or
  1). The binding needs its own window, e.g. 200 ms (8 cycles; the 32-edge ring holds 400 ms).
- ANTI meters fuel by **MAF on ad:6** (FACT, GHAJ0-ANTI.md §4); the MAP frequency moves only the boost
  loop, the key-on BP and the overboost cut (trace-4 §1).
- Key-on BP: the sample needs the key on ≥ 5 s with the engine stopped and 140-157 Hz (runs: 130 Hz
  rejected, 158 Hz rejected) (FACT, GHAJ0-ANTI.md §4). With the engine stopped the plant's MAP must
  sit at the baro frequency (≈ 154 Hz at 101.3 kPa, calc from 0xD2D2).
- **ANTI has no engine profile at 93c759f** (FACT): GHAJ0's ledger declares
  `capabilities = ["definition"]` (line 4218), no `[signals]`, no `[plant]`, and there is no 2.0 YB
  turbo engine file or `ENGINES` row. The engine-profiles run (wf_db0b739e-612, memory 5a) is
  writing it. The boost build depends on it.

### 2.2 T4J1 (CZAW0-e708e5b1): no boost loop; a discrete bypass-solenoid-shaped output on LSO 4

- No MAP input and no closed-loop boost actuator (FACT, profile-trace.md §10). T4J1 reads MAF
  (ad:6) only, so a supercharger reaches the strategy only as MAF airflow and torque.
- **LSO 4 logic, 0xD065-0xD086** (FACT, `eec-dis` here):
  ```
  d065 cmpb R0,[Rf6+32]      ; byte 0xE718 (Rf6 = 0xE6E6) = 0x01 -> enabled
  d069 je   d086             ; 0 -> leave LSO 4 alone
  d06b jb   B7,Re1,d078      ; cranking (Re1.7 = ram.cranking 0x00E1.7) -> skip the air test
  d06e ldw  R30,[R76+fc]     ; air word 0x037C
  d072 cmpw R30,[Rf6+34]     ; [0xE71A] = 9227
  d076 jc   d07e             ; air >= 9227 -> on
  d078 cmpw R9a,[Rf6+36]     ; TP above closed x 64 vs [0xE71C] = 34560
  d07c jnc  d083             ; below -> off
  d07e orb  R46,10           ; LSO 4 on
  d083 an2b R46,ef           ; LSO 4 off
  ```
  Bytes: 0xE718 = `01` (a **byte**, read with `cmpb`; the word 0xFF01 framing is wrong), 0xE71A =
  `0B 24` (9227), 0xE71C = `00 87` (34560). **The TP term has no crank guard.**
- Reading: on when not cranking and air ≥ 9227 (load ≈ 1.29 by the divisor 7169, profile-trace §10),
  or TP ≥ 34560 / 64 = 540 counts above closed: with the plant's TP 176-900 that is throttle
  ≥ 540/724 ≈ **74.6 %** (calc; assumes R9A's closed reference is the plant's 176 counts, INFERENCE).
- Role: **supercharger bypass solenoid, INFERENCE (strong)**. The GUFB strategy book
  (`research/10-sources/pdfs/GUFB-strategy-book.txt`) describes the same output for "the 3.8L Mass Air
  Sequential Fuel Injection program": "SUPERCHARGER BYPASS SOLENOID (THRMHP = 2)" (line 38756), enabled
  in run mode when "TP > RATCH + THBPSC" (38762-38795), and "The initial Supercharger hardware is a
  three-way vacuum solenoid which is normally OPEN. When the Supercharger Bypass Output is OFF, vacuum
  is applied to the Actuator. When the output is ON, the actuator is vented to the atmosphere" (38800-
  38804); also "SUPERCHARGER BOOST SOLENOID (SBS)" (4705-4714). T4J1's variant adds an air-load term.
  Whether the 1994-95 Super Coupe's harness wires LSO 4 to that solenoid is a hardware fact for the
  hardware research (UNKNOWN in the code survey).
- Plant implication: output ON → actuator vented → bypass closed → blower boost; output OFF → vacuum
  to the actuator → bypass open while there is manifold vacuum (INFERENCE from the GUFB text).
- The binding must accept a discrete pin space (lso here), as `isc` accepts lso/hso/dco
  (`ledger.rs:4746`).
- Today `routines_t4j1_wot_pull` (`tests/engine_t4j1.rs:446`) encodes the missing boost: 2 checks
  pass, lines 16 (`wait until rpm >= 5500` times out at 5445), 17 (`airflow > 400` reads 373 kg/h)
  and 19 (`lambda 0.75..0.98` reads 0.70) fail.

---

## 3. Constraints from main's explicit-state merge (X2)

From `git show origin/main:emulator/docs/plans/explicit-state.md` §3 and main's `engine.rs`:
- The mode lives in `EngineState` as a **private** `mode` field (main `engine.rs:553-566`); read with
  `EngineSim::mode()`, changed only by `enter(to, Cause)` (Causes `Host, Key, Caught, Stall,
  PowerLost`, main 425-440, 804-818). Hosts and tests use `set_mode`, `crank()`, `stop()`.
- `key_off` and the rebuilt-CPU branch keep their own work at the call (`rpm = 0`) (main 756-762,
  1322-1327). **Spool/boost state resets belong there, beside `rpm = 0`, and where
  `map_ratio = 1.0` is set when not running — not in `enter`**, so
  `engine::tests::mode_changes_follow_the_transition_table` stays untouched.
- R4: snapshots clone the plant; new state must be `Clone` and in `EngineState` (public fields),
  which the session's refusal tests print whole (before == after, so extra fields are fine).
- New tests must use `set_mode()` / `mode()`; `e.ctl.mode = …` no longer compiles.

---

## 4. Smallest additions (proposal)

### 4.1 Hardware data: where it lives

The plant reads compiled `EngineConstants`, never the files, so numbers written only in a TOML file
never reach the plant. Two options:

- **(a, default) Engine row + engine file section.** Add `boost: Option<Boost>` to
  `EngineConstants` (`engine.rs:408`; the struct is `Copy` with `&'static` slices, so a `Copy` enum of
  f64s fits), and a `[boost]` section to the engine/1 file of each boosted engine
  (`ford-essex-3.8-sc-1994.toml`; the ANTI YB file when it exists). Extend
  `engine_constants_match_their_definition_files` to compare the `[boost]` fields. Engine files
  accept the new section today (no section whitelist; fields need labels and `unit_si` units, e.g.
  `bar`, `kPa`, `L`, `1`, `s`, `K`).
- **(b) Hardware layer** (engine-physics §3 ownership: bolt-on parts). Correct by that rule, but the
  plant has no hardware layer until EP1, so it is not the smallest. Record the move as an EP1 item.

`Boost` (all values from the hardware research, labelled there):
```rust
pub enum Boost {
    /// Exhaust-driven compressor, throttle downstream, wastegate actuator with a bleed solenoid.
    Turbo { spring_bar: f64, bleed_max: f64, pr_max: f64, flow_full_kgh: f64,
            spool_tau_s: f64, eta_c: f64, ic_eff: f64, charge_l: f64 },
    /// Positive-displacement blower after the throttle, with a bypass valve.
    Roots { blower_l_per_rev: f64, drive_ratio: f64, eta_vol: f64, eta_ad: f64,
            bypass_open_vacuum_kpa: f64, ic_eff: f64 },
}
```
`charge_l` (compressor-to-throttle volume) adds to the filling volume for the turbo.

### 4.2 Ledger additions (strategy wiring only; the hardware stays out of the ledger)

- `[plant] boost_solenoid = "signal.<id>"` (optional). New allowed key at `ledger.rs:4287`; resolved
  like `isc` with `pin_in(…, &["lso","hso","dco","bidi","port_out"], …)`; refused if it names no signal
  or a wrong pin space. New `EngineProfile` field `boost_solenoid: Option<Pin>`. No new
  `Capability`, so `CONSUMERS` and the gate tests do not change.
- New signals: ANTI `wgs = { pin = "hso:6", … }` (src: 0x02E0 → HSO 6 while [0xD878] != 14, 40 Hz,
  trace-2 B5, trace-4 §2/§4; role INFERENCE). T4J1 `sbs = { pin = "lso:4", … }` (src: 0xD065-0xD086,
  GUFB book SBS; role INFERENCE). Glossary: `sig.WGS` new; `sig.SBS` exists.
- ANTI: `role = "map.curve"` on `function.map_freq` (0xD2D2). New role `("map.curve", "Pa", "Hz")` in
  `CURVE_ROLES` (`defs.rs:214`), resolved by the existing `curve(w, role)` closure into an optional
  `EngineProfile.map: Option<PlantCurve>`. 0xD2D2's X falls strictly (FACT, pairs above), as the
  closure requires. With `map` present the plant drives `bp_hsi` as a MAP sensor; without it BP stays
  the bench's fixed wave (A9L, ANY1, VET1, T4J1 unchanged).
- Optional `[readings] map = "ram.map"` (ANTI 0x02F8, 1/512 inHg) as an `Option<RamEntry>` beside
  `fuel_in_sync`, for the ECU column of the UI MAP row.
- ledger-format.md: §4.16 `[plant]` table gains `boost_solenoid`; the role table (~line 542) gains
  `map.curve`; §4.11 signal names `wgs`, `sbs`.

### 4.3 Plant hook (`engine.rs`)

- `EngineState`: `charge_ratio: f64` (pressure before the throttle / baro; turbo), `spool: f64`
  (0..1, turbo), `boost_kpa: f64` (MAP − baro, for display/signals), `bypass: f64` (Roots, 0 closed
  .. 1 open). Initialised 1.0/0/0/1 in `EngineSim::new`; reset beside `rpm = 0` in `key_off` and the
  rebuilt-CPU branch, and when not running (where `map_ratio = 1.0`).
- `EngineOutputs`: `boost_duty: f64` (0..1, smoothed like `isc_duty`).
- `measure` (`engine.rs:1255`, beside 1349-1363): read `prof.boost_solenoid` once per step:
  `Pin::Hso(ch)` → `hso_edges[ch].rate(now, BOOST_HSO_WINDOW)` with `BOOST_HSO_WINDOW` = 0.2 s,
  fallback pin level; `Pin::Lso(b)` → the same `duty` closure (before `lso_high` is cleared);
  `Pin::Dco(n)` → `duce_duty`; `Bidi`/`PortOut` → `output_on` as 0/1. Refactor the ISC match into a
  `pin_duty(pin, window)` helper only if it keeps ISC's arithmetic bit-identical.
- `physics` (`engine.rs:1384`): **branch, do not multiply.** With `cfg.boost == None` the existing
  expressions run unchanged (no `× 1.0` factor), because `tfi_golden` hashes SPOUT, which follows
  MAF. With a model:
  - Turbo: `target = charge_ratio * area/(area + 1.6e-4*rpm)`; `charge_ratio` relaxes to
    `min(pr_free(cyl_air), pr_wastegate(duty))` with `spool_tau_s`; `pr_wastegate = 1 +
    spring/(baro*(1 - bleed_max*duty))` so more duty is more boost (ROM polarity, §2.1).
  - Roots: `target = divider * (1 + (pr_blower - 1)*(1 - bypass))`, `pr_blower` from blower vs engine
    swept flow (`blower_l_per_rev*drive_ratio*eta_vol` against `disp/2*ve`), `bypass` = 1 (open)
    unless the solenoid is ON (vented) or manifold vacuum < `bypass_open_vacuum_kpa`. Bypass open must
    give exactly the NA expression so T4J1's part-load tests do not move.
  - Charge density: compressor outlet `T2 = T1*(1 + (pr^0.2857 - 1)/eta)`, after the intercooler
    `T1 + (1 - ic_eff)*(T2 - T1)`; use it in `rho` only inside the branch.
  - Losses inside the branch: Roots drive power (adiabatic work / `eta_ad`) as a torque loss; turbo
    exhaust back-pressure as an extra pumping term. Both INFERENCE, sized by the hardware research.
  - `boost_kpa = (map_ratio - 1)*baro_kpa`.
- `drive_inputs` (`engine.rs:1576`): with `prof.map` present, compute the MAP frequency from
  `map_ratio*baro` through the inverted curve and `retune_hsi_square_wave(prof.bp_hsi, half)` when the
  half period changes (the VSS pattern, 1607-1612). `attach` (1026-1027) then starts the wave at the
  baro frequency instead of `bench.bp_half_period_states`. New `EngineProfile::map_half_period(kpa)`
  beside `maf_counts` (`ledger.rs:980`), handling flat ends (0xD2D2 has flat Y at both ends).
- `routine.rs`: signals `boost` (kPa gauge), `map` (kPa abs), `boost-duty` (%); `session.rs:3625`
  `engine_status`: `map_kpa`, `boost_duty`; `bench/README.md` table.

### 4.4 UI (ui/src)

Cheapest first; the owner picks:
1. Engine panel (`panels/engine.rs` `readouts`): the MAP row shows pressure in View > Units with an
   ECU column from `[readings] map` where mapped; group 2 gains `Boost duty` (engine only). NA engines
   show `--`. Glossary `readout.Boost duty`; `readout.MAP` loses "As a share of barometric pressure"
   if the unit changes. Moves A9L engine-panel shots (the MAP text).
2. Dashboard centre chip `Boost` via `readout` / `readout_off` (reason when the engine has no boost
   model). No layout change.
3. A seventh small dial: changes `[Gauge; 6]`, `dial_sizes`' `/ 6.0`, the tests at
   `instruments.rs:1512/1531`, `glossary.rs:1327`, `machine.rs:3447`, and every strategy's dashboard
   shots.

Indicators only (memory rule: driven values are never toggles). A UI site reading
`boost_solenoid`/`map` can sit under the existing `ui Vehicle: Engine` gate; no new `CONSUMERS` row.
Shots: ANTI on the dyno at WOT (boost settled near target) and T4J1's WOT pull, numbered after the
ANTI profile's shots, in both themes.

### 4.5 Tests

New:
- `engine::tests`: no-boost physics equals today's (cheap guard beside `tfi_golden`); turbo
  wastegate limit rises with duty; spool lag monotone; Roots with bypass open equals NA exactly, closed
  gives `pr_blower`; reset at `key_off`.
- `engine::tests::map_inverse_reads_back_through_the_rom_table` on ANTI's 0xD2D2 bytes (as
  `maf_inverse_reads_back_through_the_rom_table`, `engine.rs:2195`); 101.3 kPa → 154 Hz ± 1.
- `ledger_format.rs`: `boost_solenoid` accepted/refused; `map.curve` role; `[readings] map` optional.
- `defs_files.rs` / `engine_any1.rs:41`: `[boost]` fields parse, labels, row = file.
- `engine_t4j1.rs`: `t4j1_bypass_follows_lso4` (LSO 4 on at throttle ≥ ~75 %, airflow above the NA
  value at the same held RPM); `routines_t4j1_wot_pull`'s failed-line list is the planned change.
- `engine_anti.rs` (after the ANTI profile): key-on 5 s then BP latch ≈ 234-252 (0x0757); dyno WOT
  4500 rpm: Reb.7 clear (loop closed), 0x02F0 within a band of 0x02E4, HSO 6 duty below 100 %;
  part-throttle boost ≈ 0; overboost (wastegate held shut, later with faults) → Reb.6 fuel cut.

### 4.6 Test and golden impact

| Test | Boost data | Effect |
|---|---|---|
| `tfi_golden` (A9L, bit-hashed PIP/IDM/SPOUT) | none | identical only if the NA path is untouched (branch, no `× 1.0`) |
| `engine_a9l`, `engine_any1`, `engine_vet1` | none | identical, same condition |
| `engine_t4j1` routines below ~75 % throttle (city 30, highway 35, dyno-sweep 25, koer 60, stall 20, cold/hot starts) | Roots, LSO 4 off | identical only if bypass open = NA exactly and the air term (0x037C ≥ 9227) never trips (load 1.29; the NA plant does not reach it) |
| `t4j1_fuel_asked_is_fuel_delivered` (throttle ≤ 0.4) | LSO 4 off | identical |
| `routines_t4j1_flood_clear` (throttle 100 while cranking) | LSO 4 **on** (TP term has no crank guard) | floats move at 200 rpm; outcome expected to hold (fuel cut by TP) |
| `t4j1_rev_limit_in_neutral` (throttle 1.0) | LSO 4 on | more torque; the plant still caps at `max_rpm` 6400, so the asserts are expected to hold |
| `routines_t4j1_wot_pull` | LSO 4 on | **moves by design**: lines 16/17/19 should pass or change |

So "engine_t4j1 must not move" holds for every T4J1 test except `routines_t4j1_wot_pull` (deliberate)
and, in floats only, `flood_clear` and `rev_limit_in_neutral`. If the model adds a pneumatic bypass
(closing with low vacuum even with LSO 4 off), `koer` (throttle 60) may move too; keep phase 1
solenoid-driven to avoid that.

---

## 5. Order and dependencies

1. Main merge into edis-e4 (eecv-prep) with X2; boost after it, before emissions (memory: boost build
   slot).
2. ANTI engine profile (`[signals]`, `[plant]`, `[bench]` with an HSI2 frequency near 154 Hz,
   `[readings]`, engine link, YB 2.0 turbo engine file and `ENGINES` row): wf_db0b739e-612. Boost's
   ANTI steps wait for it; T4J1 steps do not.
3. Boost build: B1 data (`Boost`, engine-file section, match test) → B2 ledger keys and roles → B3
   plant (measure/physics/drive_inputs) with T4J1 → B4 ANTI MAP sensor and closed loop → B5 session,
   routines, UI, shots.

## 6. Open points

- **T4J1 test conflict.** "engine_t4j1 must not move" cannot hold for `routines_t4j1_wot_pull`,
  which encodes the missing boost (lines 16/17/19 fail today); `flood_clear` and
  `rev_limit_in_neutral` run with LSO 4 on and move in floats. Owner to accept the planned change.
- **ANTI profile dependency.** No `[plant]`, signals, bench or engine file for ANTI at 93c759f; the
  YB 2.0 turbo engine row (injectors, geometry) comes from the engine-profiles run.
- **Where the turbo/blower data lives** (engine file `[boost]` now, or the hardware layer at EP1).
- **Which UI slot** (MAP row units and ECU column, a centre chip, or a seventh dial).
- **LSO 4 wiring on the 1994-95 SC** and the bypass actuator's vacuum behaviour: hardware facts.
- **Numbering clashes**: shot numbers (ANTI profile shots come first; emissions branch may add
  shots too) and ledger-format section/table rows edited by the emissions and ANTI-profile work.

## 7. Corrections and checks after review (these override §4.3 and §4.6 where they differ)

### 7.1 T4J1 bypass in phase 1: solenoid only, NA early-out

§4.3 also closed the bypass at low manifold vacuum. That would move every T4J1 test: the plant
sets `map_ratio = 1.0` whenever the engine is stopped (`engine.rs:1411`), so every crank starts at
zero vacuum and a vacuum term would close the bypass at each start. Phase 1 is therefore:
- `bypass` comes from the solenoid binding only: closed while `boost_solenoid` is on (LSO 4 for
  T4J1), open otherwise.
- **Bypass open takes the existing NA code path as an early-out** (the same statements, not
  arithmetic meant to equal them). Blower drive loss and charge heating are zero while it is open.
- `bypass_open_vacuum_kpa` (the pneumatic actuator) moves to a later phase, once the hardware
  research says how the 1994-95 SC's actuator behaves; it would then be checked against `koer`
  (throttle 60) and the starts.
- The air term of LSO 4 (0x037C ≥ 9227) "never trips on the NA plant" is INFERENCE: the MAF
  overshoots on tip-in (`filling_kgh`). Build pre-check, before boost is switched on: log LSO 4
  through `koer`, `highway`, `city-drive`, `dyno-sweep`, `stall` and `t4j1_fuel_asked_is_fuel_delivered`
  and confirm it stays off.

### 7.2 Who writes the BP pin (FACT)

- `A9lBench::update` (`harness.rs:144`) drives OCC, the pump monitor, rest-low lines and the IDM
  wave; **it never touches BP**. The bench's BP wave is started by `harness::koeo_inputs`
  (`harness.rs:218`) and by the hosts, not by the bench model.
- The session (`apply_inputs`, `session.rs:3394`, BP at 3402) and the UI (`Machine`, 
  `ui/src/machine.rs:1300-1330`, BP at 1313; `generator_pins` 1249-1258) retune every HSI pin **not in
  the plant's `owned_hsi`**; only under the bench plant do they want BP at `bp_half_period_states`;
  under the engine plant they want 0 for any pin the plant does not own.
- `EngineSim::owned_hsi` (`engine.rs:1646`) = `profile().driven_hsi | PIP | IDM | bench rest-low`.
  So a per-step MAP retune in `drive_inputs` is safe **only if the profile's `[plant] driven_hsi`
  names `bp`** (A9L, ANY1, VET1 and T4J1 all do). ANTI's profile must name it; otherwise the hosts
  would stop the wave. No stand-down flag (like `b.idm = false`) is needed.

### 7.3 Polarity evidence (run, not only the listing)

The listing (0x7C2E-0x7C49) shows the error is target/2 − meas/2 if R3c holds the target, which the
bytes quoted do not show by themselves. The run evidence is trace-4 §2's A/B table: doubling the P
gain [0xC4FC] moved 0x02E8 195 → 391 at WOT (below target) and the duty 77.3 → 78.0 %, and moved
0x02E8 −341 → −682 at part load (above target) and the duty 33.5 → 32.5 %; raising the target table
0xC5E0 by 40 raised the part-load duty 33.5 → 35.0 %. So **more duty when boost is under target**
(FACT, runs); the plant must make more duty give more boost.

### 7.4 Session keys

No test pins the `engine_status` JSON key set: `isc_duty` and `airflow_kgh` appear as strings only
in `session.rs:3641/3647` and `bench/README.md`; `tests/*.rs` and `bench/tests/*.rs` use the struct
fields, not the keys (grep). Adding `map_kpa` and `boost_duty` changes the README table only.
