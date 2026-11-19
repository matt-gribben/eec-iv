# Plan: ignition models for TFI and EDIS-4/6/8, with any cylinder count

**Status:** E1-E3 done, 2026-11-19 (branch `edis-e1-e3`); E4-E6 planned. What was proved:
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
| Invalid or missing SAW | Reuse the last valid SAW, then go to 10° BTDC LOS after N bad or missing reads (default 5, from [DAI]). The model starts in LOS, since EDIS cars crank on LOS |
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

Profiles live in the strategy's definition ledger as a `[plant]` section, with evidence labels like every other entry ([definition workbench](./definition-workbench.md), component 4). Until phase 4 of that plan, a Rust-side profile for A9L, and later ANY1, stands in. `set_plant` then checks "has a plant profile" instead of "is A9L".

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
| E4. Native EDIS strategies | Plant profiles (provisional, then ledger `[plant]`), per-image HSO tick, 4- and 6-cylinder engines, ANY1 (EDIS-6) and ANTI (EDIS-4) profiles | ANY1 at 3 PIPs per rev: the fired advance equals the spark its own table gives (via the workbench lookup records); DZA1's +2048 µs below its RPM threshold decodes as multi-spark at the same advance; W4D2's SAW reads 1540 real µs at 0° |
| E5. UI | Ignition panel, firing strip, LOS lamp, routine signals and built-in EDIS routines | Screenshots on A9L-EDIS and ANY1; routine checks pass |
| E6. Real-car validation | Scope captures from [edis.md §10](../../../research/05-hardware-io/edis.md), preferably a BOA EDIS-6; parameters updated from them | Each UNKNOWN parameter becomes FACT or is narrowed; the EMA-100 profile once the J3 dump exists |

E1-E3 can start now; they need nothing from the workbench. E4 needs a sensor model for each
strategy: ANTI holds 19° and fuels nothing on a bare bench. That comes from the workbench's discovery
and probes (phases 2-3), so E4 follows those or uses hand-made provisional profiles.

## Risks

- **Fidelity.** The model is built from patents and community bench tests, not a captured EDIS-6. Every parameter that is not FACT is shown as such in the UI and the session output, so nobody mistakes a default for a measurement.
- **Fuel on a synthetic EDIS-4/6 A9L.** Only spark follows PIPsC; the injector order, cylinder wrap and signature handling stay V8. Synthetic A9L runs check spark only. Fuel checks wait for the native strategies (E4).
- **Engine constants for 4- and 6-cylinder engines.** Do not invent them. Source them (Cosworth 2.9 24V, Zetec, CVH) the way the A9L constants were sourced in [engine-sim-a9l.md](../../../research/05-hardware-io/engine-sim-a9l.md).
