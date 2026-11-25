# Plan: ignition models for TFI and EDIS-4/6/8, with any cylinder count

**Status:** E1-E3 done, 2026-11-19 (branch `edis-e1-e3`, merged `f8a02eb`); E4 built for ANY1 (below), VET1 (its ledger `research/09-calibrations/50a1cbf8/ledger.toml`, trace `research/05-hardware-io/vet1-definition/profile-trace.md`) and T4J1 (its ledger `research/09-calibrations/CZAW0-e708e5b1/ledger.toml`, trace `research/05-hardware-io/t4j1-definition/profile-trace.md`; no selector, the IDM line resting high) and ANTI (its ledger `research/09-calibrations/GHAJ0/ledger.toml`, trace `research/05-hardware-io/anti-definition/profile-trace.md`; EDIS-4 at 2 PIPs per revolution, MAP held at its key-on frequency, no boost model); the rest of E4 (the per-image HSO tick, DZA1, W4D2), E5 and E6 planned. For E4, the native-strategy research and ledger proposal (`edis-native`, `f69cc15`) and the ANY1 groundwork with its draft ledger (`any1-e4`, `ce48d12`) are merged; the E4 build, ANY1 first (branch `edis-e4`, plan `evidence/edis-e4/build-plan.md`), is done (steps S1-S10): ANY1's ledger declares definition, cal, labels, key cycle, self-test, bench, dashboard, engine and phase; it runs on its own engine (the 4.0 OHV) in the session and the desktop UI, its fired advance on the dyno is its spark word and follows its own spark table (`tests/edis_any1.rs`), and free running it starts, idles, closes the loop with λ near 1 and passes KOER given the goose (`tests/engine_any1.rs`); T4J1, VET1 and ANTI have definitions. Its start phase follows its own flags and closed-loop chain in the session and the UI's phase strip (`tests/key_any1.rs`; no after-start phase, since no row of its startup table is all zero). What was proved:
- **E1:** the dyno PIP, IDM and SPOUT edge trace of stock A9L is identical to main's (`tests/tfi_golden.rs` pins the counts and hashes recorded at 4b52fdb); every existing test passes unchanged; the TFI decode is exact for N = 4, 6 and 8 on a synthetic SPOUT; with SPOUT pulled the TFI fires at 10° and A9L idles on (`tests/engine_a9l.rs`).
- **E2:** the EDIS-4/6/8 model passes every unit test listed in the phase table, without a ROM (`src/ignition.rs`).
- **E3:** A9L with Hphidres = 1 on EDIS-8: its sparks land at Saftot within 0.19° from 800 to 6000 RPM (0.4° allowed), measured on the crank at each spark's machine state, not taken from the module's decision; it cranks on LOS and starts by itself; with the SAW pulled it goes to LOS at the fifth missing read and idles on at 10° with IDM pulsing; PIPsC 6 and 4 give 3 and 2 PIPs per rev with the sparks landing at Saftot within 0.16°; A9L's SAW is the same with and without a signature PIP; stock A9L stays TFI; `edis-los.routine` passes on both; snapshots and a replayed command log reproduce an EDIS run (`tests/edis_a9l.rs`, `tests/routines_a9l.rs`, `bench/tests/bench_a9l.rs`).
- Departures from the design below:
  - The coils fire at an analytic crank angle (marker plus fraction of 10° at the current speed), not from simulated teeth, so the acceleration error of the real decode is not modelled. A firing decided after its angle has passed (the read point and the angle fall in one 1 ms step: above about 44° at 6000 RPM on EDIS-8) is placed at its angle in the past, and so is its IDM edge.
  - Torque uses the latest N/4 firings at their own advances times the share of cylinders that fired in 1.5 cycles (a whole-cycle average lagged too much and changed when a lugging engine stalls).
  - The I/O map is a Rust `IoMap` for A9L, not yet a profile. It carries the fuel side's own bank map, so a synthetic EDIS-4 or EDIS-6 keeps A9L's two banks of four.
  - Deferred: the "VR lost" fault moves to E5, with the ignition panel's fault switches; the dwell readout moves to E5 and a current-limit model to E6 (scope item 10). Neither is in E1-E3.
  - Beyond the design: the UNKNOWN LOS exit count, a low-RPM LOS taper ([MM], off by default), IDM per spark in multi-spark, and IDM polarity are parameters, each reported as a default. Parameters a source states but no scope has checked (read point, valid range, multi-spark code, IDM widths) are labelled `FACT, unscoped`.
**Research behind it:** [`research/05-hardware-io/edis.md`](../../../research/05-hardware-io/edis.md) (module
behaviour, sources, the scope list), [`research/09-calibrations/ignition-by-strategy.md`](../../../research/09-calibrations/ignition-by-strategy.md)
(which public strategies drive EDIS), and the integration survey
[`edis-research/2026-11-19-edis-sim-integration.md`](../../../research/05-hardware-io/edis-research/2026-11-19-edis-sim-integration.md)
(file:line references as of main 07d4a0e).

## Why

Most European EEC-IV engines use EDIS ignition, and so does the EMA-100 target (EDIS-6). The
simulator models only the A9L V8 with TFI. Running the chain end to end should be possible for
TFI, EDIS-4 and EDIS-6 (and EDIS-8): the module computes a spark angle, sends a SAW, the EDIS
decodes it and fires a wasted-spark coil pair at the crank angle it asked for, and the IDM
pulses back.

## Two kinds of EDIS strategy

- **Native EDIS strategy.** A strategy Ford wrote for an engine built with EDIS: ANY1 (EDIS-6), GHAJ0/ANTI (EDIS-4), VET1 and CZAW0 (EDIS-6), CZAJL/DZA1 (EDIS-8). It computes the spark advance and sends it to the EDIS module as a SAW, from the first crank: a 10° SAW (1284 µs) in four of them, and DZA1's 2048 µs multi-spark code (Proposal for E4, (f)). These are phase E4. "Native" is this project's word, not Ford's.
- **A9L in EDIS mode.** A9L is a TFI strategy, but it has a dormant EDIS path: with Hphidres (0x9449) set to 1 it sends a SAW instead of SPOUT, and PIPsC (0x9E61) sets 4, 6 or 8 cylinders. It sends no SAW while cranking, so the EDIS module cranks on its 10° LOS. Phase E3 runs it on EDIS engine models because A9L is the best-understood strategy. Whether production or converted cars ran A9L this way is not sourced here.

## What we already know (2026-11-19)

- **Real EDIS strategies are in the public set** (FACT, run in the emulator):

  | Image | Ignition | SAW output |
  |---|---|---|
  | GHAJ0/ANTI | EDIS-4 | HSO 8 |
  | ANY1 group | EDIS-6 | HSO 5 |
  | VET1, CZAW0 T4J1/W4D2 | EDIS-6 | HSO 8 |
  | CZAJL/DZA1 | EDIS-8, with multi-spark | HSO 8 |

- **A9L has a dormant EDIS path.** Setting Hphidres (0x9449) to 1 makes it send SAW = 1540 − 25.6 × Saftot on HSO 5. The width is exact to 1 µs from 800 to 6000 RPM. Setting PIPsC (0x9E61) to 4 or 6 makes the same SAW come out at 2 or 3 PIPs per rev. So the best-understood strategy can drive EDIS-4, EDIS-6 and EDIS-8 models today. Only spark changes; its fuel calibration stays V8.
- **Today's simulator misreads a SAW as spark.** The TFI decode (`engine.rs` around line 675) assumes SPOUT phase, so A9L in EDIS mode reads as −20° at every RPM, and a free-running engine would make almost no torque.
- **Hard-coded V8 assumptions:**
  - `pips_per_rev` 4;
  - the `100 − 90·…` decode;
  - two banks of four (`fuel_step[cyl / 4]`, `lambda: [f64; 2]`);
  - `inj_pw_ms: [f64; 8]`;
  - the A9L pin map as Rust consts;
  - `PIPS_PER_REV` in `session.rs` and the UI's `machine.rs`.

  The survey lists every site.
- **Some EDIS behaviour is UNKNOWN until scoped on a real car:**
  - which crank angle the PIP edge marks;
  - the SAW read window;
  - the LOS entry count;
  - multi-spark limits;
  - IDM fault widths.

  Each becomes a parameter of the model with a default from the best-ranked source, labelled as such.

## Design

### Crank angle and events

- Replace the PIP-only scheduler (`EngineSim::schedule_crank`) with a continuous crank angle over 0-720° and a general scheduler for "event at crank angle θ". Every edge stays scheduled exactly once and is rescaled when RPM changes, as PIP edges are now; this keeps HSI timestamps exact.
- **Engine geometry** goes in the config:
  - cylinders;
  - firing order;
  - bank membership;
  - displacement.

  TDC of the k-th cylinder in firing order is at k × 720/N. `pips_per_rev` and `pips_per_cycle` become derived values.
- Per-cylinder state is sized by N and bank count rather than fixed arrays: injector pulse widths, λ, fuel film, EGO.

### Ignition module (new `src/ignition.rs`, in the core, dependency-free, `Clone` for snapshots)

```rust
pub enum IgnitionKind { Tfi, Edis(EdisVariant) }
pub enum EdisVariant { Edis4, Edis6, Edis8 }
pub enum Ignition { Tfi(TfiModel), Edis(EdisModel) }   // owned by EngineSim
pub struct SparkEvent { state: u64, cyl: u8, partner: Option<u8>, coil: u8, adv_deg: f64, sparks: u8, los: bool }
```

**TFI.**
- PIP at N/2 per rev, rising at 10° BTDC, 50% duty, with a signature pulse on cylinder 1. This is today's behaviour, generalised.
- Decode: advance = (720/N + 10) − (720/N) × Δt/T. At N = 8 this is today's formula.
- **LOS** (new): with no SPOUT, the coil fires at the PIP rise (10°). Today the engine stalls instead.

**EDIS** (defaults from [edis.md](../../../research/05-hardware-io/edis.md); each UNKNOWN is a parameter):

| Part | Model |
|---|---|
| 36-1 wheel | Gap at 90°, 60° or 50° BTDC of cylinder 1 for EDIS-4, -6 or -8. Nothing comes out until the gap has been seen (sync). Optional "VR lost" fault |
| PIP | N/2 per rev, rise at 10° BTDC, 50% duty, no signature pulse. Phase, duty and polarity are parameters |
| SAW decode | Width from the HSO edges, quantised to 4 µs. count = width/4 µs; whole = count >> 6; fraction = (count & 63)/64; fire at marker 6 − whole plus fraction × the last tooth period. Valid 64-1792 µs. The module's 1536 µs zero against the strategies' 1540 µs is kept as found |
| Read point | Accumulator latched and cleared at about 10° ATDC. A SAW spanning it is split, so a strategy timing bug shows up as wrong advance. The window is a parameter |
| Invalid or missing SAW | Reuse the last valid SAW, then go to 10° BTDC LOS after N bad or missing reads (default 5, from [DAI]). The model starts in LOS, because A9L in EDIS mode sends no SAW while cranking, so the module cranks on LOS; the native EDIS strategies send a SAW while cranking (Proposal for E4, (f)) |
| Multi-spark | The 2048 ±64 µs enable code, then a +2048 µs offset, below a parameter RPM (default 1200), up to 3-4 sparks ending by TDC. Whether the counter wraps or saturates is a parameter |
| Coils | N/2 coils. Each fires a cylinder pair 360° apart (wasted spark). Pairs from the firing order; coil drive order A,B / A,C,B / A,B,C,D. Per-coil open fault: no spark, no IDM |
| IDM | A 512 µs pulse per coil firing into the configured HSI line. Key on with the engine stopped: 64 µs every 262.144 ms |
| CTO | EDIS-4 only; display only |
| Dwell | Module-controlled current limit, display only for now |

**Torque.** Combustion is summed per spark event, each at its own advance, into the existing mean-value torque. At steady state, with every cylinder at the same advance, this equals today's figure, so the A9L tests keep their numbers. LOS timing, a dead coil or a bad decode then show up as lost torque.

**HSO edge history.** `Periph` keeps only the last pulse per HSO channel. Add a small per-channel edge ring, as the [pinout-view plan](./pinout-view.md) already proposes. Both the SAW overlap check and the UI's firing strip need it.

### Per-strategy plant profile (I/O map)

The pin assignments become data, not Rust consts:
- PIP, IDM and CID on HSI lines;
- SPOUT or SAW, and the injectors, on HSO channels;
- sensor A/D channels and transfer functions;
- the RAM addresses of commanded spark, SAW width, RPM and sync.

A profile also gives the ignition kind, geometry and firing order, and the strategy's HSO tick: 2.4 µs, or 2.0 µs in builds such as W4D2 and DZA1. The emulator currently assumes 2.4 µs, so those builds see 1.2× RPM and report SAW widths 1.2× too long.

Profiles live in the strategy's definition ledger as a `[plant]` section, with evidence labels like every other entry ([definition workbench](./definition-workbench.md), component 4). Until phase 4 of that plan, a Rust-side profile for A9L, and later ANY1, stands in (phase 4a is built: A9L's profile is the GUFB ledger's `[plant]`, `ledger-format.md` §4.16). `set_plant` then checks "has a plant profile" instead of "is A9L".

How the workbench fills a profile for a new strategy:
- **Static:** find the SAW routine by its code shape: `ad2w …,0x604`, the clamps 0x44/0x704, `ml2w …,0x6AAB`. Follow the HSO command table to the channel.
- **Dynamic:** run with a PIP on HSI0 and see which HSO channel carries one 64-1796 µs pulse per PIP. Then change a spark cell and check the width moves by 25.6 µs per degree.

Both are already demonstrated by the scan tools in `research/05-hardware-io/edis-research/tools/`.

### UI and agents

- **Engine panel:**
  - ignition kind (from the profile);
  - fault switches: SAW or SPOUT disconnected, coil n open, VR lost;
  - readouts:
    - SAW width;
    - decoded advance against commanded (strategy RAM via the profile);
    - LOS state with events since the last valid SAW;
    - multi-spark;
    - EDIS sync and tooth;
    - per-coil fire counts;
    - IDM rate.
- **Firing strip** (Instruments window): a 720° timeline with these traces:
  - 36-1 teeth and the gap;
  - PIP;
  - SAW with its width;
  - one row per coil, with compression and waste spark marked;
  - IDM;
  - TDC markers in firing order;
  - injector windows.
- **Dashboard:** an "IGN LOS" lamp. The spark gauge shows commanded and fired.
- **Routines and session:**
  - new signals `saw`, `spark-fired`, `spark-cmd`, `ign-los`, `msd` and `edis-synced`;
  - the session `engine` status gains an `ignition` object;
  - fault switches as engine settings.

## Phases

| Phase | Delivers | Proof |
|---|---|---|
| E1. Crank and TFI generalised | Crank-angle scheduler, engine geometry (N cylinders, firing order, banks), general TFI decode, TFI LOS, HSO edge ring | Every existing A9L test passes unchanged; the TFI decode is exact for N = 4, 6, 8 on synthetic SPOUT; pulling SPOUT gives 10° and the engine keeps running |
| E2. EDIS model | `src/ignition.rs` EDIS-4/6/8 as above, unit-tested without a ROM | SAW 64 / 793.6 / 1536 / 1792 µs decode to 57.5° / 29° / 0° / −10°; 4 µs quantisation; +2048 decodes with multi-spark; 1900 µs rejected; 2/3/4 PIPs per rev; no PIP before the gap; LOS after N bad reads; wasted-spark pairs; IDM per firing and none for an open coil; a SAW across the read point is split |
| E3. A9L through EDIS, end to end | A9L with Hphidres = 1 on an EDIS-8 profile; synthetic EDIS-4 and EDIS-6 by PIPsC | Fired advance matches Saftot within 0.4° from 800 to 6000 RPM; the engine starts on LOS timing; unplugging SAW gives LOS at 10° with the engine still running and IDM still pulsing; routine `edis-los.routine` |
| E4. Native EDIS strategies | Plant profiles (provisional, then ledger `[plant]`), per-image HSO tick, 4- and 6-cylinder engines, ANY1 (EDIS-6) and ANTI (EDIS-4) profiles | ANY1 at 3 PIPs per rev: the fired advance equals the spark its own table gives (via the workbench lookup records); DZA1's +2048 µs below its RPM threshold decodes as multi-spark at the same advance; W4D2's SAW reads 1540 real µs at 0°. **Built for ANY1, steps S1-S10** (build plan D2's oracle; ANY1 on its own 4.0 OHV engine, `tests/engine_any1.rs`); ANTI's plant profile, the per-image HSO tick (D6), DZA1 and W4D2 are not in this build |
| E5. UI | Ignition panel, firing strip, LOS lamp, routine signals and built-in EDIS routines | Screenshots on A9L in EDIS mode and ANY1; routine checks pass |
| E6. Real-car validation | Scope captures from [edis.md §10](../../../research/05-hardware-io/edis.md), preferably a BOA EDIS-6; parameters updated from them | Each UNKNOWN parameter becomes FACT or is narrowed; the EMA-100 profile once the J3 dump exists |

E1-E3 can start now; they need nothing from the workbench. E4 needs a sensor model for each
strategy: ANTI holds 19° and fuels nothing on a bare bench. That comes from the workbench's discovery
and probes (phases 2-3), so E4 follows those or uses hand-made provisional profiles.

## Risks

- **Fidelity.** The model is built from patents and community bench tests, not a captured EDIS-6. Every parameter that is not FACT is shown as such in the UI and the session output, so nobody mistakes a default for a measurement.
- **Fuel on a synthetic EDIS-4/6 A9L.** Only spark follows PIPsC; the injector order, cylinder wrap and signature handling stay V8. Synthetic A9L runs check spark only. Fuel checks wait for the native strategies (E4).
- **Engine constants for 4- and 6-cylinder engines.** Do not invent them. Source them (Cosworth 2.9 24V, Zetec, CVH) the way the A9L constants were sourced in [engine-sim-a9l.md](../../../research/05-hardware-io/engine-sim-a9l.md).

## Proposal for E4: ignition in the ledger for native EDIS strategies

**Status:** proposal, 2026-11-21 (branch `edis-native`, from main `5287289`, merged `f69cc15`). Nothing is
implemented. The research behind it, one note per strategy group with addresses, runs and labels,
is in [`research/05-hardware-io/edis-native/`](../../../research/05-hardware-io/edis-native/README.md).

### What the native strategies have

FACT unless marked (listings, ROM bytes, headless runs):

| Group (image) | Cyl | PIPsC | Ignition selection | SAW | Tick |
|---|---|---|---|---|---|
| GUFB (A9L), for comparison | 8 | 0x9E61 | Hphidres 0x9449: SAW when **≠ 0** (0x2AE6 `cmpb R0,[Rf8+19]; je`) | hso:5 | 2.4 µs |
| ANY1 (ANY1.bin) | 6 | 0xD71F | type byte 0xD712 = 4: SAW when **≥ 4** | hso:5 | 2.4 µs |
| GHAJ0 (ANTI.bin) | 4 | 0xCF4A | type byte 0xCF36 = 4: SAW when **≥ 4** | hso:8 | 2.4 µs |
| VET1 (VET1.BIN) | 6 | 0xCA12 | type byte 0xC9FE = 4: SAW when **≥ 4** | hso:8 | 2.4 µs |
| CZAW0 (T4J1.BIN, W4D2.bin) | 6 | 0xE6F6 | **none**: SAW in code | hso:8 | 2.4 µs (T4J1), **2.0 µs** (W4D2) |
| CZAJL (DZA1.bin) | 8 | 0xE560 | **none**: SAW in code | hso:8 | **2.0 µs** |

- **The "≥ 4" predicate is proved by runs.** Poking the type byte to 0x00-0x03 gives no SAW;
  0x04, 0x05 and 0xFF all give it, on all three groups. With 0 the same pin carries a 50 % duty
  output; with 1-3 a second TFI-like output.
- **The emulator's rule today is wrong for them.** It reads the selector with `peek8` and takes
  any non-zero value as EDIS (`engine.rs` `read_calibration`), so types 1-3 would read as EDIS.
- **CZAW0 and CZAJL are SAW-only.** The ch8 SAW table is loaded before every call of the spark
  routine with no test in between. The routine tests no type byte, and no TFI branch follows it.
- **The rest agrees with today's format.** PIPsC is a byte in every group, so `pips_per_cycle`
  stays as it is. The SAW arithmetic is the same in all six families (1540 − 25.6 µs/°), so
  `saw_formula` is not needed. `expected_cylinders` is not needed either, because PIPsC is the
  cylinder count.

### The change

**`[plant.ignition]`** (ledger-format.md §4.16):

| Key | Form | Required | Meaning |
|---|---|---|---|
| `output` | field: `"spout"` or `"saw"` (`"coil"` is no longer accepted, see below) | yes (unchanged) | **New meaning:** what the reference member's calibration drives. With no `selector`, it is also the only ignition kind: `"saw"` is EDIS-N with N from `pips_per_cycle`, and `"spout"` is TFI |
| `selector` | `scalar.<id>`, a byte scalar with an address **and a `reference`** | **optional** (was required) | the calibration byte that switches the output between TFI and EDIS |
| `edis_from` | field, integer 1-255 | **new**: required with `selector`, refused without it | EDIS when the selector byte, unsigned, is ≥ this value |
| `pips_per_cycle` | `scalar.<id>` | yes (unchanged) | |

**Loader checks.**
- With `selector`, the selector scalar must carry `reference`. §4.7 makes `reference` optional on
  scalars in general, so this is a new requirement for the scalar `selector` names only; a
  selector scalar without one is refused ("plant.ignition.selector names a scalar with no
  reference"). GUFB's `scalar.hphidres` has `reference = 0` (FACT, `ledger.toml`), so it passes.
- With `selector`, the selector's `reference` value must agree with `output`: ≥ `edis_from`
  exactly when `output` is `"saw"`. A mismatch is refused, naming both. This catches a wrong
  predicate or a wrong byte.
- **`"coil"` is refused by the loader, with or without `selector`.** Neither rule above gives it
  a meaning: no surveyed strategy fires coils from the EEC (FACT for the six families in the
  table above, GUFB included), so there is no kind for the simulator to select and no reference
  output to agree with. Nothing reads `output` today (ledger-format.md §4.16) and no ledger uses
  `"coil"` (FACT, `git grep`), so the refusal changes no ledger. It comes back with a meaning when
  a strategy that drives coils is traced. Sites (FACT, `git grep '"coil"'` on 5287289):
  - `src/ledger.rs:2397-2399`: the accepted values and the message `v is "spout", "saw" or
    "coil"` drop `"coil"`;
  - ledger-format.md §4.16, the `output` row of `[plant.ignition]`: `"spout"` or `"saw"`;
  - tests: none use `"coil"` as an output today; a refusal test is added with the change.
  (`src/routine.rs:417` is the routine command `coil`, unrelated.)
- `edis_from` without `selector` is refused (as in the table).

**§6.1 `engine` row.**
- **Spark signal.** The row requires the signal named by `output` (by name or alias) on an `hso`
  pin, instead of the literal `spout`.
- **Selector.** It requires `selector` and `edis_from` only when either is present.

**Simulator.**
- **Selection rule.** `read_calibration` takes EDIS when `byte ≥ edis_from`, not when the byte is
  non-zero.
- **No selector.** With no selector, the kind comes from `output`.
- **Session field.** The session and bench JSON gain `selector`: the selector byte as read, absent
  when the ledger has no selector. `hphidres` stays as GUFB's compatibility alias, as
  ledger-format.md §10.4 pinned it: emitted, with the same value, only when the selector is
  `scalar.hphidres`. The Rust field `IgnitionSource.hphidres` becomes `selector`, which amends
  that §10.4 row for the field only. The scalar id `hphidres` and `a9l_cal::HPHIDRES` do not
  change. Every site that reads the field today (FACT, `git grep hphidres` on 5287289):

  | Site | Reads | Change |
  |---|---|---|
  | `src/engine.rs:274` (`IgnitionSource.hphidres`), `:814` (set from the selector byte) | Rust field | renamed `selector` |
  | `src/session.rs:2033` | writes JSON `hphidres` | writes `selector`, and `hphidres` too when the selector is `scalar.hphidres` |
  | `ui/src/panels/engine.rs:290` (`src.hphidres`) | Rust field | `src.selector` (the text already takes the scalar's name from the ledger) |
  | `tests/edis_a9l.rs:287` (`src.hphidres == Some(0)`) | Rust field | `src.selector` |
  | `tests/session_a9l.rs:740` (`num(ign, "hphidres")`) | session JSON | unchanged (alias), plus the same check on `selector` |
  | `bench/tests/bench_a9l.rs:404` (`ign["hphidres"]`) | bench JSON | unchanged (alias), plus the same check on `selector` |
  | `bench/README.md:468` and `:488` | documented bench JSON | document `selector`, and `hphidres` as GUFB's alias |

  `tests/edis_a9l.rs:16-20` and `ledger_format.rs:661`/`:704` use the scalar id or
  `a9l_cal::HPHIDRES`, not the field, and do not change. Consumers of the bench JSON outside this
  repo are UNKNOWN; the alias keeps any that read `hphidres` from GUFB working.
- **Below `edis_from`.** The simulator fits its TFI model, as it does for A9L. On ANY1, ANTI and
  VET1 the outputs of types 0-3 are not identified, so whether the TFI decode reads them
  correctly is UNKNOWN. Only the EDIS side of these three is proposed for E4 proofs.

**GUFB.**
- Its ledger gains one line, so its behaviour is unchanged:
  `edis_from = { v = 1, label = "FACT", src = "A9L listing 0x2AE6: cmpb R0,[Rf8+19]; je 2b4e: any non-zero Hphidres takes the SAW path" }`.

**`hso_tick_us`: not a plant key (E4 build, D6).**
- **What it is.** The HSO tick is 12 machine states, so the 2.4 µs and 2.0 µs ticks are the 15 MHz
  and 18 MHz crystals (io-timing). The crystal is machine-wide (RPM, injector widths, STO timing,
  CART as well as the SAW), not a plant value, and EEC-V V4 has reserved its name,
  `[machine] states_per_second` (ledger-format.md §4.18).
- **Refusal.** `[plant.ignition] hso_tick_us` is refused with "'hso_tick_us' is reserved: the
  crystal is [machine] states_per_second (EEC-V V4)". The drafts give W4D2's and DZA1's 18 MHz
  crystal as a comment naming that key.
- **Not in E4.** W4D2 and DZA1 still run 1.2 × fast on today's machine (FACT); they need the
  per-image states per second of eec-v.md P4, a separate build.
- **Reserved names.** `saw_formula` and `expected_cylinders` stay reserved ("(EDIS E4)") but are
  not needed.

### Why this form

- **"Selector optional" alone is not enough.**
  - If ANY1, ANTI and VET1 drop their selector, the simulator never sees a calibration that turns
    them TFI.
  - If they keep it, "non-zero" misreads types 1-3.
  - The TFI families that share this code (C1A1 and M0M2 type 2, X1L type 1, GSALI type 3; table
    B of `ignition-by-strategy.md`) would read as EDIS under the current rule once they have
    ledgers. That they use the same "≥ 4" decode is UNKNOWN; it was traced only on ANY1, ANTI and
    VET1.
- **A constant "always-saw" selector** puts a literal where a mapping line goes. The loader would
  have to special-case it, and it says nothing that `output` without `selector` does not.
- **A per-strategy `kind` key** (`tfi`, `edis`, `selectable`) only restates selector-present and
  `output`, as one more key to keep consistent.
- **One integer covers both predicates seen.** A9L's "non-zero" is "≥ 1" on an unsigned byte, and
  the type bytes are "≥ 4". It costs one byte read and one compare.
- **Untested predicates.** A strategy that tests "= k" would need another form. None was found in
  the six families; strategies outside them are UNKNOWN.

### What else `engine` needs from these strategies (beyond ignition)

These are E4 plant work, not part of the ignition change. Each is FACT for the strategies named, as the survey found them. For ANY1 the E4 build settled them (its ledger traces `isc`, `evr`, `fp`, `am1` and `am2`, `[plant] injector_cylinders` is (d), and it declares `engine`); the rows stand for ANTI, VET1 and the others.

| Need | Strategies | Suggested change |
|---|---|---|
| (a) A/D 0 (TAR) and 5 (EGO2) are not converted, but §6.1 requires all twelve A/D names and `tar_counts` | ANY1, ANTI, VET1 | Require `maf`, `vcal`, `vpwr`, `ect`, `act`, `tp` and at least one EGO. Make the others optional, and require each `[plant.inputs]` key only with its signal (`tar_counts` with `tar`, `sccs_counts` with `sccs`, `nds_*` with `nds`) |
| (b) No BP input | VET1 | `bp` optional for `engine` and `bench` |
| (c) `isc`, `evr`, `am1`, `am2` not traced on any of them (UNKNOWN) | all | Trace ISC per strategy before E4's idle proofs. `evr`, `am1` and `am2` optional, absent meaning closed or off |
| (d) Two injector channels for six cylinders, each pulsing once per revolution (FACT); three cylinders each (INFERENCE: bank fire) | ANY1 | `[plant] injector_cylinders` (cylinders per injector signal, default 1), and fuel from every pulse in the cycle, not the latest pulse once |
| (e) The input ANTI needs | ANTI | Edges on HSI2 (INFERENCE: BP). Without them it sends no fuel. The plant drives `bp` already; only the ledger has to name it |
| (f) Cranking SAW | all | Each sends a 1284 µs (10°) SAW while cranking, and DZA1 sends the bare 2048 µs multi-spark code. A9L sends none. The E2 model handles both. E4's DZA1 proof needs (g) first |
| (g) 2.0 µs tick | W4D2, DZA1 | The 18 MHz crystal: `[machine] states_per_second` (EEC-V V4), then a machine that runs it; not a plant key (`hso_tick_us` above) |
| (h) `bench` and `dashboard` | all | Readings RAM not traced beyond RPM × 4 (Ra4, Ra6 or Raa) and the spark word (ANY1 **0x0258**, ANTI **0x0238**, VET1 **0x023C**, CZAW0 **0x0554**, DZA1 **0x0468**; all five were first written with the short-indexed offset added unsigned (0x0358, 0x0338, 0x033C, 0x0654, 0x0568) and are corrected by runs: `research/05-hardware-io/edis-native/ANY1.md` §8.8). ANY1 and ANTI store it before the min/max clamp, the others after it, so a "fired equals commanded" check must apply the clamp on ANY1 and ANTI |

### Draft blocks per strategy

Complete drafts, including the `[scalar.*]` and `[function.*]` entries these blocks name, are in
[`research/05-hardware-io/edis-native/drafts/`](../../../research/05-hardware-io/edis-native/drafts/).
They are generated by `tools/gen_drafts.py`, and each parses with the emulator's `toml.rs` (FACT, `tools/tomlcheck.rs`).
Every `reference` there was compared with the reference image's bytes, each function's whole list
up to the ROM's X = 0 pair, and each selector's `reference` agrees with `output` and `edis_from`
as the loader check above would require (FACT, `tools/check_drafts.py`, 0 mismatches).
Keys marked `# proposed` need the change above. The `[signals]` blocks leave out `isc`, `evr`,
`fp`, `am1` and `am2` (UNKNOWN as surveyed), so none of these strategies could declare `engine`
until (a)-(c) were settled; ANY1 now does, from its ledger rather than these drafts.

#### ANY1 (`v3-58665f2f`, ANY1.bin), EDIS-6

Superseded for ANY1 by its ledger, `research/09-calibrations/58665f2f/ledger.toml` (a full
profile since EDIS E4; its draft, `ledger-draft.toml`, is deleted), which traces `isc`, `evr`,
`fp`, `am1` and `am2`, takes `bp` out (BP is inferred on all eight images) and puts EGO2 on ad4. The
block below is kept as the survey wrote it.

Full draft: [`drafts/ANY1.toml`](../../../research/05-hardware-io/edis-native/drafts/ANY1.toml).

```toml
[signals]
pip    = { pin = "hsi:0", display = "PIP", label = "FACT", src = "research/05-hardware-io/edis-native/ANY1.md: pin map: dispatch bit 0 -> 0x531C" }
bp     = { pin = "hsi:2", display = "BP", label = "INFERENCE", src = "research/05-hardware-io/edis-native/ANY1.md: pin map: period handler 0x4951-0x4967, A9L's BP shape; base mask 0x85" }
vss    = { pin = "hsi:5", display = "VSS", label = "INFERENCE", src = "research/05-hardware-io/edis-native/ANY1.md: pin map: rising-edge count and timestamp pairs 0x492B-0x4951, run on HSI bit 5; enabled by 0xC2EE = 1", note = "Reverse of GUFB (A9L), which has vss on hsi:6 and cid on hsi:5. Here the handler given the VSS role is called on HSI bit 5 and the one given the CID role on bit 6 (FACT, listing; the same dispatch sends bit 0 to PIP and bit 7 to IDM). The roles are INFERENCE from each handler's shape; src says how close it is." }
cid    = { pin = "hsi:6", display = "CID", label = "INFERENCE", src = "research/05-hardware-io/edis-native/ANY1.md: pin map: handler 0x576B, called on HSI bit 6 (0x490A), tests PIPsC = 4 and the sync bits; disabled (0xD715 = 0)", note = "Reverse of GUFB (A9L), which has cid on hsi:5 and vss on hsi:6. Here the handler given the CID role is called on HSI bit 6 and the one given the VSS role on bit 5 (FACT, listing; the same dispatch sends bit 0 to PIP and bit 7 to IDM). The roles are INFERENCE from each handler's shape; src says how close it is." }
idm    = { pin = "hsi:7", display = "IDM", label = "INFERENCE", src = "research/05-hardware-io/edis-native/ANY1.md: pin map: handler 0x44CA measures edges when R4F.4 (EDIS) is set" }
saw    = { pin = "hso:5", aliases = ["spout"], label = "FACT", src = "research/05-hardware-io/edis-native/ANY1.md: section 3: SAW command table and runs", note = "Alias spout: with the type byte at 0-3 the same pin carries a TFI-like output instead of the SAW (FACT, poke runs); what that output drives, and whether a TFI decode reads it as SPOUT, is UNKNOWN." }
inj1   = { pin = "hso:6", label = "FACT", src = "research/05-hardware-io/edis-native/ANY1.md: pin map: two channels, each one pulse per revolution, set together (bank fire, INFERENCE)" }
inj2   = { pin = "hso:7", label = "FACT", src = "research/05-hardware-io/edis-native/ANY1.md: pin map: two channels, each one pulse per revolution, set together (bank fire, INFERENCE)" }
vcal   = { pin = "ad:1", display = "VCAL", label = "INFERENCE", src = "research/05-hardware-io/edis-native/ANY1.md: pin map: A9L layout; moves the MAF and Vbat results" }
vpwr   = { pin = "ad:2", display = "VPWR", label = "FACT", src = "research/05-hardware-io/edis-native/ANY1.md: pin map: Vbat x 16 byte 0x0366: 0x6F at 0x100 counts, 0xDF at 0x200" }
maf    = { pin = "ad:6", display = "MAF", label = "FACT", src = "research/05-hardware-io/edis-native/ANY1.md: pin map: Vmaf = ad6 x 0x2800 / VCAL at 0x5D23" }
tp     = { pin = "ad:7", display = "TP", label = "INFERENCE", src = "research/05-hardware-io/edis-native/ANY1.md: pin map: A9L layout; moves the load-axis lookups" }
ect    = { pin = "ad:8", display = "ECT", label = "INFERENCE", src = "research/05-hardware-io/edis-native/ANY1.md: pin map: ad8 and ad9 both feed the thermistor curve (FACT); ad8 as ECT and ad9 as ACT is A9L's layout" }
act    = { pin = "ad:9", display = "ACT", label = "INFERENCE", src = "research/05-hardware-io/edis-native/ANY1.md: pin map: ad8 and ad9 both feed the thermistor curve (FACT); ad8 as ECT and ad9 as ACT is A9L's layout" }
ego1   = { pin = "ad:11", display = "EGO1", label = "INFERENCE", src = "research/05-hardware-io/edis-native/ANY1.md: pin map: A9L layout" }
# Not given: isc, evr, fp, am1, am2 (UNKNOWN, not traced). ad0 (TAR) and ad5 (EGO2) are not converted (FACT); ad3, ad4, ad10, ad12 and ad15 are converted, roles UNKNOWN.

[plant]
injector_banks = { v = [0, 0], label = "INFERENCE", src = "research/05-hardware-io/edis-native/ANY1.md: fuel-side banks: one EGO channel converted (ad11; ad5 is not)" }
injector_cylinders = { v = [3, 3], label = "INFERENCE", src = "research/05-hardware-io/edis-native/ANY1.md: two channels for six cylinders, each one pulse per revolution (FACT); three cylinders each" }  # proposed
driven_hsi     = { v = ["pip", "bp", "vss", "idm"], label = "INFERENCE", src = "research/05-hardware-io/edis-native/ANY1.md: HSI mask (FACT); line roles from handler shapes" }
driven_ad      = { v = ["vcal", "vpwr", "maf", "tp", "ect", "act", "ego1"], label = "INFERENCE", src = "research/05-hardware-io/edis-native/ANY1.md: A/D channels converted (FACT); roles beyond maf and vpwr from A9L's layout, including which of ad8 and ad9 is ECT" }
pips_per_rev   = { v = 3, label = "FACT", src = "research/05-hardware-io/edis-native/ANY1.md: section 2: PIPsC 6" }

[plant.inputs]
maf_vcal_ratio = { v = 10240, label = "FACT", src = "research/05-hardware-io/edis-native/ANY1.md: Vmaf = MAF x 0x2800 / VCAL, as A9L" }
# The other keys (tar_counts, vcal_counts, vpwr_volts_per_count, sccs_counts, nds_*, ego_inverted)
# are A9L's network values and were not traced here; see the proposal's point (a).

[plant.ignition]
output         = { v = "saw", label = "FACT", src = "research/05-hardware-io/edis-native/ANY1.md: section 1: the reference image's ignition-type byte is 4, so it drives the SAW on hso:5" }
selector       = "scalar.ign_type"
edis_from      = { v = 4, label = "FACT", src = "research/05-hardware-io/edis-native/ANY1.md: section 1: decode 0x25E3-0x2613; SAW branch 0x58CC; poke runs: 00-03 no SAW, 04, 05, FF SAW" }
pips_per_cycle = "scalar.pipsc"
```

#### GHAJ0/ANTI (`v3-39262206`), EDIS-4

Full draft: [`drafts/GHAJ0.toml`](../../../research/05-hardware-io/edis-native/drafts/GHAJ0.toml).

```toml
[signals]
pip    = { pin = "hsi:0", display = "PIP", label = "FACT", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: dispatch bit 0 -> 0x5FF8" }
bp     = { pin = "hsi:2", display = "BP", label = "INFERENCE", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: period handler 0x65BA, A9L's BP shape; enabled by 0xC1E4 = 1; FACT: without edges here ANTI does not fuel" }
vss    = { pin = "hsi:5", display = "VSS", label = "INFERENCE", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: filtered period 0x654F, called on HSI bit 5 (0x5671); enabled by 0xC1C6 = 1", note = "Reverse of GUFB (A9L), which has vss on hsi:6 and cid on hsi:5. Here the handler given the VSS role is called on HSI bit 5 and the one given the CID role on bit 6 (FACT, listing; the same dispatch sends bit 0 to PIP and bit 7 to IDM). The roles are INFERENCE from each handler's shape; src says how close it is." }
cid    = { pin = "hsi:6", display = "CID", label = "INFERENCE", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: 0x64EB, called on HSI bit 6 (0x566B), counts against PIPsC x 32; enabled by 0xCF3A = 1", note = "Reverse of GUFB (A9L), which has cid on hsi:5 and vss on hsi:6. Here the handler given the CID role is called on HSI bit 6 and the one given the VSS role on bit 5 (FACT, listing; the same dispatch sends bit 0 to PIP and bit 7 to IDM). The roles are INFERENCE from each handler's shape; src says how close it is." }
idm    = { pin = "hsi:7", display = "IDM", label = "INFERENCE", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: 0x5170 measures the edge when the type byte is 4" }
saw    = { pin = "hso:8", aliases = ["spout"], label = "FACT", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: section 3: SAW command table and runs", note = "Alias spout: with the type byte at 0-3 the same pin carries a TFI-like output instead of the SAW (FACT, poke runs); what that output drives, and whether a TFI decode reads it as SPOUT, is UNKNOWN." }
inj1   = { pin = "hso:0", label = "FACT", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: sequential, set in the order 0, 2, 3, 1 (INFERENCE: channel n is cylinder n + 1, firing order 1-3-4-2)" }
inj2   = { pin = "hso:1", label = "FACT", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: sequential, set in the order 0, 2, 3, 1 (INFERENCE: channel n is cylinder n + 1, firing order 1-3-4-2)" }
inj3   = { pin = "hso:2", label = "FACT", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: sequential, set in the order 0, 2, 3, 1 (INFERENCE: channel n is cylinder n + 1, firing order 1-3-4-2)" }
inj4   = { pin = "hso:3", label = "FACT", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: sequential, set in the order 0, 2, 3, 1 (INFERENCE: channel n is cylinder n + 1, firing order 1-3-4-2)" }
vcal   = { pin = "ad:1", display = "VCAL", label = "INFERENCE", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: A9L layout" }
vpwr   = { pin = "ad:2", display = "VPWR", label = "FACT", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: Vbat x 16 byte 0x0337" }
maf    = { pin = "ad:6", display = "MAF", label = "FACT", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: Vmaf code 0x6D73" }
tp     = { pin = "ad:7", display = "TP", label = "INFERENCE", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: A9L layout" }
ect    = { pin = "ad:8", display = "ECT", label = "INFERENCE", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: ad8 and ad9 both feed the thermistor curve (FACT); ad8 as ECT and ad9 as ACT is A9L's layout" }
act    = { pin = "ad:9", display = "ACT", label = "INFERENCE", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: ad8 and ad9 both feed the thermistor curve (FACT); ad8 as ECT and ad9 as ACT is A9L's layout" }
ego1   = { pin = "ad:11", display = "EGO1", label = "INFERENCE", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: pin map: A9L layout" }
# Not given: isc, evr, fp, am1, am2 (UNKNOWN, not traced). ad0 and ad5 are not converted (FACT); ad3, ad4, ad10, ad12 and ad15 are converted, roles UNKNOWN.

[plant]
injector_banks = { v = [0, 0, 0, 0], label = "INFERENCE", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: fuel-side banks: one EGO channel converted (ad11; ad5 is not)" }
driven_hsi     = { v = ["pip", "bp", "vss", "idm"], label = "INFERENCE", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: HSI mask (FACT); line roles from handler shapes" }
driven_ad      = { v = ["vcal", "vpwr", "maf", "tp", "ect", "act", "ego1"], label = "INFERENCE", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: A/D channels converted (FACT); roles beyond maf and vpwr from A9L's layout, including which of ad8 and ad9 is ECT" }
pips_per_rev   = { v = 2, label = "FACT", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: section 2: PIPsC 4" }

[plant.inputs]
maf_vcal_ratio = { v = 10240, label = "FACT", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: Vmaf = MAF x 0x2800 / VCAL, as A9L" }
# The other keys (tar_counts, vcal_counts, vpwr_volts_per_count, sccs_counts, nds_*, ego_inverted)
# are A9L's network values and were not traced here; see the proposal's point (a).

[plant.ignition]
output         = { v = "saw", label = "FACT", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: section 1: the reference image's ignition-type byte is 4, so it drives the SAW on hso:8" }
selector       = "scalar.ign_type"
edis_from      = { v = 4, label = "FACT", src = "research/05-hardware-io/edis-native/GHAJ0-ANTI.md: section 1: 0x5FFB-0x6007 cmpb R53,4 sets R93.2; SAW branch 0x667E; poke runs: 00-03 no SAW, 04, 05, FF SAW" }
pips_per_cycle = "scalar.pipsc"
```

#### VET1 (`v3-50a1cbf8`), EDIS-6

Built since: VET1's ledger carries the profile (ISC and EVR on DUCE channels, STI on ad11, no
AM pair, no CID driven), from `research/05-hardware-io/vet1-definition/profile-trace.md`; the
draft below is the proposal it started from. Full draft: [`drafts/VET1.toml`](../../../research/05-hardware-io/edis-native/drafts/VET1.toml).

```toml
[signals]
pip    = { pin = "hsi:0", display = "PIP", label = "FACT", src = "research/05-hardware-io/edis-native/VET1.md: pin map: dispatch bit 0 -> 0x6003" }
vss    = { pin = "hsi:5", display = "VSS", label = "INFERENCE", src = "research/05-hardware-io/edis-native/VET1.md: pin map: 0x6543, called on HSI bit 5 (0x56DF): edge count, timer reset and timestamps, the shape of A9L's HSI6 (VSS) handler 0x2A15; enabled by 0xC0F6 = 1", note = "Reverse of GUFB (A9L), which has vss on hsi:6 and cid on hsi:5. Here the handler given the VSS role is called on HSI bit 5 and the one given the CID role on bit 6 (FACT, listing; the same dispatch sends bit 0 to PIP and bit 7 to IDM). The roles are INFERENCE from each handler's shape; src says how close it is." }
cid    = { pin = "hsi:6", display = "CID", label = "INFERENCE", src = "research/05-hardware-io/edis-native/VET1.md: pin map: 0x64DF, called on HSI bit 6 (0x56D9), counts against PIPsC x 32 as ANTI's; enabled by 0xCA02 = 1", note = "Reverse of GUFB (A9L), which has cid on hsi:5 and vss on hsi:6. Here the handler given the CID role is called on HSI bit 6 and the one given the VSS role on bit 5 (FACT, listing; the same dispatch sends bit 0 to PIP and bit 7 to IDM). The roles are INFERENCE from each handler's shape; src says how close it is." }
idm    = { pin = "hsi:7", display = "IDM", label = "INFERENCE", src = "research/05-hardware-io/edis-native/VET1.md: pin map: 0x51F0, ANTI's IDM shape" }
saw    = { pin = "hso:8", aliases = ["spout"], label = "FACT", src = "research/05-hardware-io/edis-native/VET1.md: section 3: SAW command table and runs", note = "Alias spout: with the type byte at 0-3 the same pin carries a TFI-like output instead of the SAW (FACT, poke runs); what that output drives, and whether a TFI decode reads it as SPOUT, is UNKNOWN." }
inj1   = { pin = "hso:0", label = "FACT", src = "research/05-hardware-io/edis-native/VET1.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj2   = { pin = "hso:1", label = "FACT", src = "research/05-hardware-io/edis-native/VET1.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj3   = { pin = "hso:2", label = "FACT", src = "research/05-hardware-io/edis-native/VET1.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj4   = { pin = "hso:3", label = "FACT", src = "research/05-hardware-io/edis-native/VET1.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj5   = { pin = "hso:4", label = "FACT", src = "research/05-hardware-io/edis-native/VET1.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj6   = { pin = "hso:5", label = "FACT", src = "research/05-hardware-io/edis-native/VET1.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
vcal   = { pin = "ad:1", display = "VCAL", label = "INFERENCE", src = "research/05-hardware-io/edis-native/VET1.md: pin map: A9L layout" }
vpwr   = { pin = "ad:2", display = "VPWR", label = "FACT", src = "research/05-hardware-io/edis-native/VET1.md: pin map: Vbat x 16 byte 0x0329" }
maf    = { pin = "ad:6", display = "MAF", label = "FACT", src = "research/05-hardware-io/edis-native/VET1.md: pin map: Vmaf code 0x6BBB" }
tp     = { pin = "ad:7", display = "TP", label = "INFERENCE", src = "research/05-hardware-io/edis-native/VET1.md: pin map: A9L layout" }
ect    = { pin = "ad:8", display = "ECT", label = "INFERENCE", src = "research/05-hardware-io/edis-native/VET1.md: pin map: ad8 and ad9 both feed the thermistor curve (FACT); ad8 as ECT and ad9 as ACT is A9L's layout" }
act    = { pin = "ad:9", display = "ACT", label = "INFERENCE", src = "research/05-hardware-io/edis-native/VET1.md: pin map: ad8 and ad9 both feed the thermistor curve (FACT); ad8 as ECT and ad9 as ACT is A9L's layout" }
ego1   = { pin = "ad:11", display = "EGO1", label = "INFERENCE", src = "research/05-hardware-io/edis-native/VET1.md: pin map: A9L layout" }
# Not given: isc, evr, fp, am1, am2 (UNKNOWN, not traced). ad0 and ad5 are not converted (FACT); no BP input: the HSI2 handler 0x6562 is disabled (0xC100 = 0).

[plant]
injector_banks = { v = [0, 0, 0, 0, 0, 0], label = "INFERENCE", src = "research/05-hardware-io/edis-native/VET1.md: fuel-side banks: one EGO channel converted (ad11; ad5 is not)" }
driven_hsi     = { v = ["pip", "vss", "idm"], label = "INFERENCE", src = "research/05-hardware-io/edis-native/VET1.md: HSI mask (FACT); line roles from handler shapes" }
driven_ad      = { v = ["vcal", "vpwr", "maf", "tp", "ect", "act", "ego1"], label = "INFERENCE", src = "research/05-hardware-io/edis-native/VET1.md: A/D channels converted (FACT); roles beyond maf and vpwr from A9L's layout, including which of ad8 and ad9 is ECT" }
pips_per_rev   = { v = 3, label = "FACT", src = "research/05-hardware-io/edis-native/VET1.md: section 2: PIPsC 6" }

[plant.inputs]
maf_vcal_ratio = { v = 10240, label = "FACT", src = "research/05-hardware-io/edis-native/VET1.md: Vmaf = MAF x 0x2800 / VCAL, as A9L" }
# The other keys (tar_counts, vcal_counts, vpwr_volts_per_count, sccs_counts, nds_*, ego_inverted)
# are A9L's network values and were not traced here; see the proposal's point (a).

[plant.ignition]
output         = { v = "saw", label = "FACT", src = "research/05-hardware-io/edis-native/VET1.md: section 1: the reference image's ignition-type byte is 4, so it drives the SAW on hso:8" }
selector       = "scalar.ign_type"
edis_from      = { v = 4, label = "FACT", src = "research/05-hardware-io/edis-native/VET1.md: section 1: 0x6006-0x6012 cmpb R53,4 sets R93.2; SAW branch 0x65EF; poke runs: 00-03 no SAW, 04, 05, FF SAW" }
pips_per_cycle = "scalar.pipsc"
```

#### CZAW0/T4J1 (`v3-e708e5b1`), EDIS-6

Built since: T4J1's ledger carries the profile (no selector, `output = "saw"` alone; ISC, EVR,
CANP and a fan on DUCE channels, fans on HSO 6 and 7, STI on ad11, the pump monitor on ad4, BP
and CID driven, `idm_inverted`), from `research/05-hardware-io/t4j1-definition/profile-trace.md`;
the draft below is the proposal it started from. Full draft: [`drafts/CZAW0-T4J1.toml`](../../../research/05-hardware-io/edis-native/drafts/CZAW0-T4J1.toml).

```toml
[signals]
pip    = { pin = "hsi:0", display = "PIP", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: dispatch bit 0 -> 0x6312" }
ki     = { pin = "hsi:1", display = "KI", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: flag only; enabled by 0xEA6F = 1" }
bp     = { pin = "hsi:2", display = "BP", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: period handler 0x66CA, A9L's BP shape; base mask 0x8D" }
sti    = { pin = "hsi:3", display = "STI", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: 0x570A, run only when R9C.2; base mask" }
vss    = { pin = "hsi:5", display = "VSS", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: 0x66A8, called on HSI bit 5 (0x56AC), the shape of A9L's HSI6 (VSS) handler 0x2A15; enabled by 0xDBBC", note = "Reverse of GUFB (A9L), which has vss on hsi:6 and cid on hsi:5. Here the handler given the VSS role is called on HSI bit 5 and the one given the CID role on bit 6 (FACT, listing; the same dispatch sends bit 0 to PIP and bit 7 to IDM). The roles are INFERENCE from each handler's shape; src says how close it is." }
cid    = { pin = "hsi:6", display = "CID", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: 0x665F, called on HSI bit 6 (0x56B2), counts against PIPsC x 16, the shape of A9L's HSI5 (CID) handler 0x29CE; always enabled", note = "Reverse of GUFB (A9L), which has cid on hsi:5 and vss on hsi:6. Here the handler given the CID role is called on HSI bit 6 and the one given the VSS role on bit 5 (FACT, listing; the same dispatch sends bit 0 to PIP and bit 7 to IDM). The roles are INFERENCE from each handler's shape; src says how close it is." }
idm    = { pin = "hsi:7", display = "IDM", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: 0x51F6, the EDIS IDM shape" }
saw    = { pin = "hso:8", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: section 3: SAW command table and runs" }
inj1   = { pin = "hso:0", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj2   = { pin = "hso:1", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj3   = { pin = "hso:2", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj4   = { pin = "hso:3", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj5   = { pin = "hso:4", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj6   = { pin = "hso:5", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
tar    = { pin = "ad:0", display = "TAR", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout; converted" }
vcal   = { pin = "ad:1", display = "VCAL", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout" }
vpwr   = { pin = "ad:2", display = "VPWR", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: Vbat x 16 byte 0x032E" }
sccs   = { pin = "ad:4", display = "SCCS", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout" }
ego2   = { pin = "ad:5", display = "EGO2", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout" }
maf    = { pin = "ad:6", display = "MAF", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: Vmaf code 0x68FF" }
tp     = { pin = "ad:7", display = "TP", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout" }
ect    = { pin = "ad:8", display = "ECT", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: ad8 and ad9 both feed the thermistor curve (FACT); ad8 as ECT and ad9 as ACT is A9L's layout" }
act    = { pin = "ad:9", display = "ACT", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: ad8 and ad9 both feed the thermistor curve (FACT); ad8 as ECT and ad9 as ACT is A9L's layout" }
nds    = { pin = "ad:10", display = "NDS", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout" }
ego1   = { pin = "ad:11", display = "EGO1", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout" }
evp    = { pin = "ad:12", display = "EVP", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout" }
# Not given: isc, evr, fp, am1, am2 (UNKNOWN, not traced). every channel 0-12 is converted (FACT); ad3 role UNKNOWN.

[plant]
injector_banks = { v = [0, 0, 0, 0, 0, 0], label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: fuel-side banks: ego1 and ego2 are converted, but which injectors feed which sensor is UNKNOWN, so one bank" }
driven_hsi     = { v = ["pip", "bp", "vss", "idm"], label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: HSI mask (FACT); line roles from handler shapes" }
driven_ad      = { v = ["tar", "vcal", "vpwr", "sccs", "ego2", "maf", "tp", "ect", "act", "nds", "ego1", "evp"], label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: A/D channels converted (FACT); roles beyond maf and vpwr from A9L's layout, including which of ad8 and ad9 is ECT" }
pips_per_rev   = { v = 3, label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: section 2: PIPsC 6" }

[plant.inputs]
maf_vcal_ratio = { v = 10240, label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: Vmaf = MAF x 0x2800 / VCAL, as A9L" }
# The other keys (tar_counts, vcal_counts, vpwr_volts_per_count, sccs_counts, nds_*, ego_inverted)
# are A9L's network values and were not traced here; see the proposal's point (a).

[plant.ignition]
output         = { v = "saw", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: section 1: no selector; the SAW table is loaded unconditionally before every call of the spark routine" }
pips_per_cycle = "scalar.pipsc"
```

#### CZAW0/W4D2 (`v3-8c36ca25`), EDIS-6, 2.0 µs tick

Full draft: [`drafts/CZAW0-W4D2.toml`](../../../research/05-hardware-io/edis-native/drafts/CZAW0-W4D2.toml).

```toml
[signals]
pip    = { pin = "hsi:0", display = "PIP", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: dispatch bit 0 -> 0x6312" }
ki     = { pin = "hsi:1", display = "KI", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: flag only; enabled by 0xEA6F = 1" }
bp     = { pin = "hsi:2", display = "BP", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: period handler 0x66CA, A9L's BP shape; base mask 0x8D" }
sti    = { pin = "hsi:3", display = "STI", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: 0x570A, run only when R9C.2; base mask" }
vss    = { pin = "hsi:5", display = "VSS", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: 0x66A8, called on HSI bit 5 (0x56AC), the shape of A9L's HSI6 (VSS) handler 0x2A15; enabled by 0xDBBC", note = "Reverse of GUFB (A9L), which has vss on hsi:6 and cid on hsi:5. Here the handler given the VSS role is called on HSI bit 5 and the one given the CID role on bit 6 (FACT, listing; the same dispatch sends bit 0 to PIP and bit 7 to IDM). The roles are INFERENCE from each handler's shape; src says how close it is." }
cid    = { pin = "hsi:6", display = "CID", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: 0x665F, called on HSI bit 6 (0x56B2), counts against PIPsC x 16, the shape of A9L's HSI5 (CID) handler 0x29CE; always enabled", note = "Reverse of GUFB (A9L), which has cid on hsi:5 and vss on hsi:6. Here the handler given the CID role is called on HSI bit 6 and the one given the VSS role on bit 5 (FACT, listing; the same dispatch sends bit 0 to PIP and bit 7 to IDM). The roles are INFERENCE from each handler's shape; src says how close it is." }
idm    = { pin = "hsi:7", display = "IDM", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: 0x51F6, the EDIS IDM shape" }
saw    = { pin = "hso:8", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: section 3: SAW command table and runs" }
inj1   = { pin = "hso:0", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj2   = { pin = "hso:1", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj3   = { pin = "hso:2", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj4   = { pin = "hso:3", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj5   = { pin = "hso:4", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
inj6   = { pin = "hso:5", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: sequential, set in the order 0, 3, 1, 4, 2, 5 (INFERENCE: channel n is cylinder n + 1, firing order 1-4-2-5-3-6)" }
tar    = { pin = "ad:0", display = "TAR", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout; converted" }
vcal   = { pin = "ad:1", display = "VCAL", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout" }
vpwr   = { pin = "ad:2", display = "VPWR", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: Vbat x 16 byte 0x032E" }
sccs   = { pin = "ad:4", display = "SCCS", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout" }
ego2   = { pin = "ad:5", display = "EGO2", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout" }
maf    = { pin = "ad:6", display = "MAF", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: Vmaf code 0x68FF" }
tp     = { pin = "ad:7", display = "TP", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout" }
ect    = { pin = "ad:8", display = "ECT", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: ad8 and ad9 both feed the thermistor curve (FACT); ad8 as ECT and ad9 as ACT is A9L's layout" }
act    = { pin = "ad:9", display = "ACT", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: ad8 and ad9 both feed the thermistor curve (FACT); ad8 as ECT and ad9 as ACT is A9L's layout" }
nds    = { pin = "ad:10", display = "NDS", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout" }
ego1   = { pin = "ad:11", display = "EGO1", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout" }
evp    = { pin = "ad:12", display = "EVP", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: pin map: A9L layout" }
# Not given: isc, evr, fp, am1, am2 (UNKNOWN, not traced). every channel 0-12 is converted (FACT); ad3 role UNKNOWN.

[plant]
injector_banks = { v = [0, 0, 0, 0, 0, 0], label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: fuel-side banks: ego1 and ego2 are converted, but which injectors feed which sensor is UNKNOWN, so one bank" }
driven_hsi     = { v = ["pip", "bp", "vss", "idm"], label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: HSI mask (FACT); line roles from handler shapes" }
driven_ad      = { v = ["tar", "vcal", "vpwr", "sccs", "ego2", "maf", "tp", "ect", "act", "nds", "ego1", "evp"], label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAW0.md: A/D channels converted (FACT); roles beyond maf and vpwr from A9L's layout, including which of ad8 and ad9 is ECT" }
pips_per_rev   = { v = 3, label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: section 2: PIPsC 6" }
# Crystal: 18 MHz, a 2.0 us HSO tick (FACT, research/05-hardware-io/edis-native/CZAW0.md: x0x8000 at 0x680F and x0x0FA0 at 0x7C17 where T4J1 has x0x6AAB and x0x0D06; every other difference from T4J1 is a timing constant x 1.2). Not a key here:
# the crystal is [machine] states_per_second (EEC-V V4); [plant.ignition] hso_tick_us is refused.

[plant.inputs]
maf_vcal_ratio = { v = 10240, label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: Vmaf = MAF x 0x2800 / VCAL, as A9L" }
# The other keys (tar_counts, vcal_counts, vpwr_volts_per_count, sccs_counts, nds_*, ego_inverted)
# are A9L's network values and were not traced here; see the proposal's point (a).

[plant.ignition]
output         = { v = "saw", label = "FACT", src = "research/05-hardware-io/edis-native/CZAW0.md: section 1: no selector; the SAW table is loaded unconditionally before every call of the spark routine" }
pips_per_cycle = "scalar.pipsc"
```

#### CZAJL/DZA1 (`v3-ca477338`), EDIS-8 with multi-spark, 2.0 µs tick

Full draft: [`drafts/CZAJL.toml`](../../../research/05-hardware-io/edis-native/drafts/CZAJL.toml).

```toml
[signals]
pip    = { pin = "hsi:0", display = "PIP", label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: dispatch bit 0 -> 0x5AE5" }
ki     = { pin = "hsi:1", display = "KI", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: flag only; enabled by 0xE8B7 = 1" }
bp     = { pin = "hsi:2", display = "BP", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: period handler 0x5E80; base mask 0x8D" }
sti    = { pin = "hsi:3", display = "STI", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: 0x4E00; base mask" }
vss    = { pin = "hsi:5", display = "VSS", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: 0x5E5E, called on HSI bit 5 (0x4DB6), the shape of A9L's HSI6 (VSS) handler 0x2A15; enabled by 0xDA12 = 1", note = "Reverse of GUFB (A9L), which has vss on hsi:6 and cid on hsi:5. Here the handler given the VSS role is called on HSI bit 5 and the one given the CID role on bit 6 (FACT, listing; the same dispatch sends bit 0 to PIP and bit 7 to IDM). The roles are INFERENCE from each handler's shape; src says how close it is." }
cid    = { pin = "hsi:6", display = "CID", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: 0x5E15, called on HSI bit 6 (0x4DBC), the shape of A9L's HSI5 (CID) handler 0x29CE; always enabled", note = "Reverse of GUFB (A9L), which has cid on hsi:5 and vss on hsi:6. Here the handler given the CID role is called on HSI bit 6 and the one given the VSS role on bit 5 (FACT, listing; the same dispatch sends bit 0 to PIP and bit 7 to IDM). The roles are INFERENCE from each handler's shape; src says how close it is." }
idm    = { pin = "hsi:7", display = "IDM", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: 0x48FC, the EDIS IDM shape" }
saw    = { pin = "hso:8", label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: section 3: SAW command table and runs" }
inj1   = { pin = "hso:0", label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: sequential, set in the order 0, 2, 6, 1, 5, 4, 3, 7 (INFERENCE: channel n is cylinder n + 1, firing order 1-3-7-2-6-5-4-8)" }
inj2   = { pin = "hso:1", label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: sequential, set in the order 0, 2, 6, 1, 5, 4, 3, 7 (INFERENCE: channel n is cylinder n + 1, firing order 1-3-7-2-6-5-4-8)" }
inj3   = { pin = "hso:2", label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: sequential, set in the order 0, 2, 6, 1, 5, 4, 3, 7 (INFERENCE: channel n is cylinder n + 1, firing order 1-3-7-2-6-5-4-8)" }
inj4   = { pin = "hso:3", label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: sequential, set in the order 0, 2, 6, 1, 5, 4, 3, 7 (INFERENCE: channel n is cylinder n + 1, firing order 1-3-7-2-6-5-4-8)" }
inj5   = { pin = "hso:4", label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: sequential, set in the order 0, 2, 6, 1, 5, 4, 3, 7 (INFERENCE: channel n is cylinder n + 1, firing order 1-3-7-2-6-5-4-8)" }
inj6   = { pin = "hso:5", label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: sequential, set in the order 0, 2, 6, 1, 5, 4, 3, 7 (INFERENCE: channel n is cylinder n + 1, firing order 1-3-7-2-6-5-4-8)" }
inj7   = { pin = "hso:6", label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: sequential, set in the order 0, 2, 6, 1, 5, 4, 3, 7 (INFERENCE: channel n is cylinder n + 1, firing order 1-3-7-2-6-5-4-8)" }
inj8   = { pin = "hso:7", label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: sequential, set in the order 0, 2, 6, 1, 5, 4, 3, 7 (INFERENCE: channel n is cylinder n + 1, firing order 1-3-7-2-6-5-4-8)" }
tar    = { pin = "ad:0", display = "TAR", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: A9L layout; converted" }
vcal   = { pin = "ad:1", display = "VCAL", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: A9L layout" }
vpwr   = { pin = "ad:2", display = "VPWR", label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: ad2 moves byte 0x032A, the dead-time input" }
sccs   = { pin = "ad:4", display = "SCCS", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: A9L layout" }
ego2   = { pin = "ad:5", display = "EGO2", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: A9L layout" }
maf    = { pin = "ad:6", display = "MAF", label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: Vmaf code 0x60B4" }
tp     = { pin = "ad:7", display = "TP", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: A9L layout" }
ect    = { pin = "ad:8", display = "ECT", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: ad8 and ad9 both feed the thermistor curve (FACT); ad8 as ECT and ad9 as ACT is A9L's layout" }
act    = { pin = "ad:9", display = "ACT", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: ad8 and ad9 both feed the thermistor curve (FACT); ad8 as ECT and ad9 as ACT is A9L's layout" }
nds    = { pin = "ad:10", display = "NDS", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: A9L layout" }
ego1   = { pin = "ad:11", display = "EGO1", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: A9L layout" }
evp    = { pin = "ad:12", display = "EVP", label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: pin map: A9L layout" }
# Not given: isc, evr, fp, am1, am2 (UNKNOWN, not traced). every channel 0-12 is converted (FACT); ad3 role UNKNOWN.

[plant]
injector_banks = { v = [0, 0, 0, 0, 0, 0, 0, 0], label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: fuel-side banks: ego1 and ego2 are converted, but which injectors feed which sensor is UNKNOWN, so one bank" }
driven_hsi     = { v = ["pip", "bp", "vss", "idm"], label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: HSI mask (FACT); line roles from handler shapes" }
driven_ad      = { v = ["tar", "vcal", "vpwr", "sccs", "ego2", "maf", "tp", "ect", "act", "nds", "ego1", "evp"], label = "INFERENCE", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: A/D channels converted (FACT); roles beyond maf and vpwr from A9L's layout, including which of ad8 and ad9 is ECT" }
pips_per_rev   = { v = 4, label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: section 2: PIPsC 8" }
# Crystal: 18 MHz, a 2.0 us HSO tick (FACT, research/05-hardware-io/edis-native/CZAJL-DZA1.md: x0x8000 at 0x5FC4 and x0x0FA0 at 0x7170). Not a key here:
# the crystal is [machine] states_per_second (EEC-V V4); [plant.ignition] hso_tick_us is refused.

[plant.inputs]
maf_vcal_ratio = { v = 10240, label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: Vmaf = MAF x 0x2800 / VCAL, as A9L" }
# The other keys (tar_counts, vcal_counts, vpwr_volts_per_count, sccs_counts, nds_*, ego_inverted)
# are A9L's network values and were not traced here; see the proposal's point (a).

[plant.ignition]
output         = { v = "saw", label = "FACT", src = "research/05-hardware-io/edis-native/CZAJL-DZA1.md: section 1: no selector; the SAW table is loaded unconditionally before every call of the spark routine" }
pips_per_cycle = "scalar.pipsc"
```
