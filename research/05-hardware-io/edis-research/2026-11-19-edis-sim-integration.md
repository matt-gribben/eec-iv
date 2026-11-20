EDIS-4/6/8 in the emulator: where it plugs in, and what the plan has to change
==============================================================================

Labels: FACT = read from code, ROM bytes, test output or a quoted source. INFERENCE = reasoned, with the reason given. UNKNOWN = not established.
Paths are relative to /Users/matthew/Development/Personal/EEC-IV-Stuff/. Nothing in the repo was edited.
Scratch files:
- Probe program: /private/tmp/claude-501/-Users-matthew-Development-Personal/2885fd0b-b2a1-44ca-bb0d-be4f7d167239/scratchpad/edis/probe/src/main.rs
- Probe output: /private/tmp/claude-501/-Users-matthew-Development-Personal/2885fd0b-b2a1-44ca-bb0d-be4f7d167239/scratchpad/edis/probe-edis.txt and probe-tfi.txt
- Extracted EDIS reference text: /private/tmp/claude-501/-Users-matthew-Development-Personal/2885fd0b-b2a1-44ca-bb0d-be4f7d167239/scratchpad/edis/edis.txt

0. Main findings
----------------
1. **GUFB (A9L's strategy) already has an EDIS path, switched off by one calibration byte.**
   - FACT (A9L listing, emulator/testdata/A9L_lst.txt:12997): `9449: 00 Hphidres # High Data Rate Electronic Spark H/W present`. The byte is tested at 213b, 2848, 289f, 28cf, 29a8, 2ab3, 2aea and 3de0.
   - FACT (scratch probe, test output): A9L with `cpu.bus.mem[0x9449] = 1`, on the existing engine sim with the dyno holding RPM, sends a SAW on HSO channel 5. Its width is 1540 − 25.6·Saftot µs:

     | Saftot | Sapw (RAM 0x29C) | HSO ch5 high time |
     |---|---|---|
     | 21.50° | 990 | 991.2 µs |
     | 15.00° | 1156 | 1156.8 µs |

     This holds at 800, 1500, 2500, 4000 and 6000 RPM. Decoding with the community formula (1536 − W)/25.6 gives 21.28° and 14.81°.
   - This gives a test bed we can run today, before any EDIS image is identified.
2. **Today's simulator misreads a SAW as spark.**
   - FACT (probe): the TFI decoder at emulator/src/engine.rs:675 reads the SAW strategy as −20° advance at every RPM. The SAW rises T/3 after the PIP rise, and the formula assumes SPOUT phase.
   - INFERENCE: on a free-running engine, f_spark (engine.rs:812-815) would then clamp to 0.1, and an EDIS strategy would barely make torque.
3. **Real EDIS strategies exist in the public set, with multi-spark.**
   - FACT (eec-dis output): ANY1/ANY1.bin 0x58da-0x5930, C1A1/C1A1.bin 0x5844-0x5875 and CZAW0/T4J1.BIN 0x67a5-0x67d6 all contain the same SAW routine:
     - `sml2w R54,f999; asrdw R54,8; ad2w R54,604` (−25.6·deg + 1540);
     - a fixed `ldw R54,504` (1284 µs = 10°) under a flag;
     - a lower clamp of 0x104 (260 µs) when a flag (Re3.6) is set, else 0x44, and an upper clamp of 0x704;
     - in ANY1, an RPM compare against two calibration words with hysteresis, then `orb Re3,40; ad2w R54,800` (+2048 µs, multi-spark);
     - in ANY1, the HSO table at 0x4762 holds command bytes 0x55 and 0xC5, i.e. channel 5 set and clear.
   - INFERENCE: these are EDIS strategies with multi-spark below a calibrated RPM. That matches the DAI page: "the SAW is lengthened by 2048us on 4/6/8 cylinder units … The ECU enables the MSD below 1800RPM" on the 1.9L Escort.
   - UNKNOWN: which vehicles and cylinder counts these images are for. The paths are under research/09-calibrations/roms/public/eec-iv/eecanalyzer/.
4. **The EMA-100 target is EDIS-6.**
   - FACT (research): research/09-calibrations/1GAA/technical-notes.md:125 says "EDIS-6 (FACT for BOA conversions…)". research/09-calibrations/comparison.md:117 lists "Cosworth EDIS-6 HSI/HSO plant matching" as blocked.
   - So EDIS-6 support is needed for the main target, not an extra.

1. How TFI is modelled today
----------------------------
All references are to emulator/src/engine.rs unless stated.

**Pins** (FACT, `mod pins`, lines 33-65):
- HSI: PIP = 0, BP = 2, VSS = 6, IDM = 7. `OWNED` is the mask of those four (line 39).
- HSO: SPOUT = 5 (42). Injectors `INJ = [6,7,0,1,4,2,3,8]` for cylinders 1-8 (44).
- A/D channels 0x0-0xC (47-60); LSO EVR = 2 and ISC = 3 (63-64).

**Config** (FACT):
- `pips_per_rev` = 4.0 and `pips_per_cycle` = 8 (168-171, defaults 267-268).
- `normal_duty` 0.5 and `signature_duty` 0.35 (173-174).
- `ctl.signature_pip` (345).

**PIP generation** (FACT, `schedule_crank`, 626-655):
- States per PIP: `spp = SPS*60/(rpm*pips_per_rev)` (632).
- Each edge is scheduled exactly once with `Periph::schedule_hsi_edge`. The pending edge is rescaled when RPM changes (633-639), so crank position stays continuous.
- The signature PIP is `pip_k == 0` (644-645). PIP rises are kept in `pip_rises[3]` (647).
- Physics runs every `STEP_STATES` = 5000 states (1 ms, line 27). `step()` runs measure, run_mode, schedule_crank, physics, drive_inputs in that order (582-591).
- The edge API is emulator/src/periph.rs:482-488 (`schedule_hsi_edge`, sorted insert) and 490-493 (`clear_hsi_schedule`). Captures are tagged with the timer at the exact edge (periph.rs:519-527, `run_hsi_schedule`).

**SPOUT capture** (FACT, `measure`, 657-681):
- Polls `p.hso_records[5]` once per 1 ms step. It counts `sets` and takes `last_set` as the spark time.
- `HsoPinRecord` (periph.rs:85-94) holds last_set, last_clear, sets, clears and high_states. It is updated in `set_hso_pin` (periph.rs:618-631) at the exact match state (periph.rs:578-581).

**Advance decode** (FACT, line 675):
- `spark_adv = 100 − 90·(t − reference)/period`, where the reference is the PIP rise before SPOUT, or the one before that if SPOUT is within half a period (669-675).
- 100 = 90° per PIP + 10° base, so V8 and the 10° BTDC PIP are built in.
- Research basis: research/05-hardware-io/engine-sim-a9l.md §5.5 (lines 258-286).

**IDM** (FACT, 677-680): one rising edge per SPOUT set, 50 states later, 2500 states (0.5 ms) wide.

**LOS: not modelled.**
- FACT: with no SPOUT, `spark_recent` (807) goes false and `f_spark` = 0 (812-815). Combustion is then 0, so the engine stalls. A real TFI fires at the PIP rise at about 10° BTDC (technical-notes.md §4.1 item 8; tables.md §6.1 "SPOUT open → fire on PIP rising @ base").
- The ECU-side underspeed path is the strategy's own: SPOUT follows PIP (engine-sim-a9l.md:281-285).

**Spark drives other things** (FACT):
- Auto-start needs `sparks_since_crank > 0`, counted from SPOUT sets (597, 665).
- Torque uses the single latest `out.spark_adv` for all cylinders (811-815).

2. Hard-coded cylinder count, PIP rate, firing order and A9L I/O
----------------------------------------------------------------
FACT unless stated.

**emulator/src/engine.rs**
- 14-18: sensor curves are "the stock A9L tables, used as plant constants".
- 21: imports `A9lBench` and `A9L_BP_HALF_PERIOD`.
- 33-65: the A9L pin, HSO, A/D and LSO maps.
- 69-149: THERMISTOR (A9L 0x8DB0), MAF_CURVE (0x8DE2) and INJ_OFFSET (0x9B30), all A9L ROM tables.
- 168-171 and 267-268: 4 PIPs per rev, 8 per cycle.
- 273, 301-302: 4.94 L displacement, T5 gears, 2.73 final drive.
- 386-393 `lambda: [f64;2]`, `lambda_exh`, `ego_v`: the comments say "cylinders 1-4 and 5-8".
- 411-416: the `spark_adv` doc says SPOUT; `inj_pw_ms: [f64; 8]`.
- 432 and 500: an `A9lBench` (OCC/FPM) is embedded.
- 459 `fuel_step: [f64;2]`.
- 558-563: attach takes over PIP/IDM/VSS and starts the A9L BP square wave.
- 571: `seen_spout` reads pins::SPOUT.
- 644: signature on PIP 0.
- 675: the V8 constants 100 and 90.
- 678-680: IDM on pins::IDM.
- 689-704: injector loop over pins::INJ; `fuel_step[cyl / 4]` at 703 assumes 4 cylinders per bank.
- 774: `air_bank_gps = …/2.0`, two banks.
- 808: λ is the mean of two banks.
- 900-916: A/D values on A9L channels (TAR 700, VCAL 512, NDS 704/980 and so on).
- 950-956: `owned_ad` and `owned_hsi` use the A9L masks.
- 959-1021: `A9lReadings` uses A9L RAM addresses (Saftot 0x29A, Rpmx4 0xAE, R2E sync bits and others).

**emulator/src/harness.rs**
- 38-88: `A9lBench`, with OCC on A/D 3 and FPM on external port 0x0930 bit 2, following LSO b7 and 0x092F.
- 91: KAM 0x0700-0x07FF.
- 96: BP half period.
- 100: KOEO A/D windows.
- 115-122: `a9l_pins` (STI = HSI3).

**emulator/src/session.rs**
- 312-313: `PIPS_PER_REV = 4.0`, "a V8: 4 cylinders fire per rev"; used in `pip_half_period` at 322-330.
- 437-439: `Image::a9l()` is a definition-name test.
- 758-761: `set_plant` refuses bench and engine on any image that is not A9L.
- 767: stops VSS through `engine::pins::VSS`.
- 778: `EngineSim::a9l()` is the only engine.
- 1052-1053: `a9l_guard`.
- 1277-1303: `engine_status` has no ignition fields.

**emulator/src/routine.rs**
- 30-33 and 90-111: the signal list (`spark` = measured advance; `synced` read from A9L RAM). It has no ignition-kind signals.

**emulator/ui/src**
- machine.rs:93: `PIPS_PER_REV = 4.0` again; 192: `pip_half_period`; 119-134 and 494-506: the Plant enum and switch, using `EngineSim::a9l()`; 498: VSS pin.
- hsi_inputs.rs:77 ("{PIPS_PER_REV} edges per rev assumed") and 110 ("a simulated 5.0 drives PIP, IDM …").
- labels.rs:31: the A9L HSI names, including "CID" on HSI5 and "IDM" on HSI7.
- instruments.rs:240: the spark gauge reads A9L RAM Saftot. instruments.rs:249-257 has no LOS lamp.
- panels/engine.rs:28-37 ("load an A9L image"); 102 (Signature PIP switch); 262 ("(SPOUT)"); 263 (injector PW for cylinder 1 only).

**The A9L strategy itself is not V8-only.** FACT (listing):
- The SPOUT delay constant comes from the table at 2a2e indexed by PIPsC: 0x2D0, 0x1E0, 0x168 (720, 480, 360) at 2a32, 2a34, 2a36. These are 180°, 120° and 90° per PIP in ¼° units.
- The SAW start fraction comes from 2a34+PIPsC: 0x2AAB, 0x4000, 0x5555 at 2a38, 2a3a, 2a3c (T/6, T/4, T/3).
- Min_pip_dly has 4- and 6-cylinder entries (engine-sim-a9l.md:78).
- So the general TFI decode is A = (720/N + 10) − (720/N)·Δt/T, where N = cylinders. At N = 8 this is today's line 675 (INFERENCE, arithmetic from the table values).
- Calibration bytes for the GUFB images only (FACT, xxd): Hphidres = 0, Tfi_dwell = 0, PIPsC = 8 at 0x9449, 0x944a and 0x9e61 in A3M, A3M1, A3M2, A9M, D3D, S0Z, X3Z and the three A9L copies. I do not cite the GUF1, GUFA or GURE bytes at those addresses: their layouts differ (GUFA reads PIPsC = 2).

3. Design: an ignition model (TFI or EDIS-4/6/8)
------------------------------------------------
**Shape.** INFERENCE: use a concrete enum, not `dyn Trait`. Snapshots need `Clone` (EngineSim is `#[derive(Clone)]`, engine.rs:426), and session.rs keeps `Plant` concrete "so commands can reach the engine controls" (333-338).

```rust
// new: emulator/src/ignition.rs
pub enum IgnitionKind { Tfi, Edis(EdisVariant) }
pub enum EdisVariant { Edis4, Edis6, Edis8 }
pub enum Ignition { Tfi(TfiModel), Edis(EdisModel) }   // owned by EngineSim
pub struct SparkEvent { state: u64, cyl: u8, partner: Option<u8>, coil: u8,
                        adv_deg: f64, sparks: u8, los: bool }
impl Ignition {
  fn pips_per_rev(&self) -> f64;                       // TFI: N/2; EDIS: N/2
  fn schedule(&mut self, crank: &Crank, p: &mut Periph, now: u64, end: u64); // PIP/IDM/CID edges + coil events
  fn measure(&mut self, p: &Periph, io: &IoMap, now: u64); // SPOUT phase or SAW width
  fn drain_sparks(&mut self) -> Vec<SparkEvent>;          // feeds torque + UI
  fn status(&self) -> IgnitionStatus;                     // sync, LOS, SAW µs, decoded°, MSD
}
```

**Crank.**
- Replace the PIP-only scheduler (626-655) with one continuous crank angle θ over 0-720°, plus a generic "angle event" scheduler.
- RPM is constant within a 1 ms step, so the time of any angle is now + (angle − θ)/deg_per_state. This keeps today's "each edge scheduled once, rescaled when RPM changes" property for every event: PIP edges, coil fires, IDM, CID.
- TDC of the k-th event in firing order is at k·720/N.

**TFI model.**
- PIP: N/2 per rev, rising at 10° BTDC, 50 % duty, with a signature pulse on cylinder 1. Today's behaviour, generalised to N.
- Decode: the general formula from §2.
- LOS: no SPOUT edge within about 1.5 PIP periods means the coil fires at the PIP rise (10°). FACT for the TFI behaviour; the 1.5-period threshold is INFERENCE.
- Spark: one per cylinder event, no partner.
- IDM: as today.

**EDIS model.**

*36-1 wheel and sync.*
- The gap is at the sensor at 90°, 60° or 50° BTDC of cylinder 1 for EDIS-4, 6 or 8. FACT: the DAI table and megamanual ("exactly nine teeth (90°)", six, five).
- Tooth index = floor((θ − θ_gap)/10°).
- The EDIS emits nothing until it has seen the gap. FACT (DAI): "The first thing the EDIS module does is sync up to the missing tooth". The model therefore withholds PIP for up to one revolution after crank start (INFERENCE).
- A "VR fault or lost sync" fault switch is optional.

*PIP synthesis.*
- 2, 3 or 4 per rev. FACT (megamanual): "four complete cycles of the PIP waveform for every 360 degrees" for EDIS-8, three for EDIS-6, two for EDIS-4.
- research/05-hardware-io/technical-notes.md:244 and research/01-eec-iv-system/technical-notes.md:553 say "2 pulses per revolution" for EDIS in general. That is true only of EDIS-4 and should be corrected later.
- No signature pulse. INFERENCE: nothing in the EDIS makes one, and GUFB skips the Sigkal adaptation (Sub36, 6b09) when Hphidres is set (289b-28a1).
- PIP phase and duty are profile parameters, default rise at 10° BTDC and 50 %. UNKNOWN: DAI says "The PIP signal is emitted at the TDC of the cylinder"; megamanual says the PIP falls when a coil fires and its "duration … is based on the desired coil dwell"; GUFB's TFI arithmetic assumes the rise is at 10° BTDC. A scope capture settles it.
- Sequential fuel sync on an EDIS car then needs CID. On A9L that is HSI5 with Hpcid at 0x9e66, a 50 % square wave once per cam revolution (engine-sim-a9l.md:141-144). So the model optionally drives CID.

*SAW decode with a sample window.*
- On each new `clears` of the SAW channel: W = (last_clear − last_set)·0.2 µs, quantised to the EDIS 4 µs clock (FACT, DAI: "internal 250Khz clock … 4us").
- Advance A = (1536 − W)/25.6, valid for 64-1792 µs (57.5° BTDC to 10° ATDC; FACT, DAI and tables.md §6.2).
- Multi-spark: if W − 2048 is in that window, set MSD and use W − 2048 (FACT for the +2048 µs offset on 4/6/8-cylinder units). Widths between the two windows are rejected and counted. The exact acceptance edges are INFERENCE.
- The window rejects a SAW whose edges overlap a coil-fire event. FACT (DAI, from Ford patent 4,922,874): "The SAW can be communicated at any time other than during a spark event". The patent places it "approximately 10us after 10° ATDC".
- The latched value applies to the next cylinder event at least one tooth after the falling edge (INFERENCE: the EDIS counts whole teeth from its reference).
- The EDIS keeps the last SAW (FACT: "will be stored … does not need to be updated every cylinder event").
- Do not tie acceptance to the PIP phase.
  - FACT (probe): GUFB starts the SAW 30° crank after the PIP rise (Next_spout_beta = T × table at 2a38/2a3a/2a3c; the existing decoder reads it as T/3 after the rise at all RPM).
  - Megamanual says "SAW should be initiated a short period after the falling edge of the PIP".
  - Which is right is UNKNOWN.
- Sub-step capture:
  - FACT: `HsoPinRecord` holds only the latest pulse.
  - INFERENCE: at most one SAW per PIP. The shortest PIP period is EDIS-8 at 6500 RPM, 2.31 ms (A9L's Min_pip_dly is 2.306 ms), so one pulse per 1 ms step is never lost.
  - Overlap detection and the UI strip need edge history, so the plan should add a small per-channel HSO edge ring to Periph. emulator/docs/plans/pinout-view.md:74 already lists it: "HSO pins need a small per-channel change log".

*LOS.*
- Five cylinder events without a valid SAW puts the EDIS in LOS, firing at 10° BTDC. FACT (DAI): "MUST receive a SAW signal from the ECU within 5 cylinder events or the EDIS will default to LOS mode and 10° BTDC".
- The EDIS starts in LOS.
- FACT (listing 28cf-28d6): GUFB sends no SAW while Undsp = 1. Knock_chk, which runs the spark and SAW schedule at 2a4c-2b4b, is skipped. So A9L-based EDIS cars crank on LOS timing (the native EDIS strategies send a SAW while cranking: `../edis-native/README.md` §1.5, 2026-11-21).
- Hence auto-start (engine.rs:597) must count EDIS coil fires, not HSO5 sets.

*Coil events and wasted spark.*
- N/2 coils. Each fires at TDC_k − A for cylinder k and its partner 360° later in the firing order. FACT (DAI): "complementary coils are connected to the cylinders that are 180 degrees apart in the firing order", with the 5.0 example 1&6, 3&5, 7&4, 2&8.
- Pairs:

  | Variant | Firing order | Pairs | Label |
  |---|---|---|---|
  | EDIS-4 | 1-3-4-2 | (1,4), (3,2) | INFERENCE: standard Ford I4 order |
  | EDIS-6 | 1-4-2-5-3-6 | (1,5), (4,3), (2,6) | INFERENCE: Cologne V6 order; check for the BOA 2.9 24V |
  | EDIS-8 | 1-3-7-2-6-5-4-8 | (1,6), (3,5), (7,4), (2,8) | FACT (DAI) |

- Which coil number drives which pair is UNKNOWN, so it goes in the profile.
- Coil pins (FACT, DAI): EDIS-4 pins 10 and 12; EDIS-6 pins 10, 11 and 12; EDIS-8 pins 8, 9, 11 and 12.
- Multi-spark: up to 3 sparks per event (FACT, DAI). The model records `sparks: 3` when MSD is active (INFERENCE: no torque effect).
- Each coil gets a fault switch (open primary: no spark, no IDM).

*IDM back into an HSI line.*
- A 512 µs pulse per coil fire. FACT (DAI): "processes this into a 512us pulse on the IDM line".
- Key on, engine stopped: a 64 µs pulse every 262.144 ms. FACT (DAI).
- Delivered with `schedule_hsi_edge` on `io.idm_hsi`, which is HSI7 for A9L (engine-sim-a9l.md §3).
- No IDM for a faulted coil.
- A9L only needs a rising edge every 130 ms above 500 RPM (FACT, engine-sim-a9l.md:157), so the KOEO pulses are harmless there.

*CTO.*
- EDIS-4 only: pin 11 (FACT, DAI pinouts; on EDIS-6, pin 11 is coil 2, and the EDIS-8 table has no CTO).
- One pulse per cylinder event, display only. It is not wired to the EEC (INFERENCE).

**Engine-sim changes for 4- and 6-cylinder engines.**
- `EngineConfig` gains:
  - `geometry`: cylinders, firing order, `bank_of[cyl]`, displacement;
  - `ignition: IgnitionKind`;
  - `io: IoMap` (see §4).
  - `pips_per_rev` and `pips_per_cycle` (168-171) become derived values.
- Per-cylinder events. The `measure` loop (689-704) iterates `io.inj` by cylinder number. `fuel_step`, `lambda`, `lambda_exh` and `ego_v` are sized by bank count: 1 bank for an inline-4; 2 for a V6 (INFERENCE: 1-3 and 4-6 on the Cologne V6); 2 for the V8 as now. `inj_pw_ms` becomes per-cylinder, length N.
- Torque.
  - FACT: today's torque is mean-value. `air_g_cycle`, one `f_spark` and the mean λ (808-819) are applied to the whole engine, and there are no per-cylinder combustion events yet.
  - Proposed: combustion = Σ over SparkEvents in the step of `torque_per_gram × air_per_cyl × f_spark(adv_event) × f_lambda(bank_of[cyl])`, averaged to the step.
  - In steady state this equals today's figure (INFERENCE). It also lets LOS timing, a dead coil or bad SAW decodes show up as lost torque.
  - A9L stays numerically the same if every cylinder fires at the same advance.
- Plant constants per profile: sensor curves (engine.rs:69-149) and `A9lReadings` (959-1021) come from the strategy's ledger, and the A9L bench parts (OCC/FPM) go into the A9L profile.
- UNKNOWN: physical constants for a Scorpio 2.9 24V. Do not invent them; source them first.

4. Per-strategy HSI/HSO channel assignment (I/O map in the definition ledger)
-----------------------------------------------------------------------------
- **Today.** FACT: channels are Rust consts (engine.rs:33-65). Plants are gated by an A9L name test (session.rs:437-439 and 758-761; ui machine.rs:425-426 via `labels.a9l_bench`).
- **Proposal.**
  - A `[plant]` section in the per-strategy ledger. emulator/docs/plans/definition-workbench.md §4 (lines 108-119) already plans "RAM variables (with units …) and, later, the I/O map from the pinout plan", in TOML on disk (open decision 1).
  - Every entry carries evidence and a label:

    ```toml
    [plant.ignition]  kind="edis6"; pip_rise_btdc=10 (UNKNOWN); pip_duty=0.5 (UNKNOWN); coil_pairs=[[1,5],[4,3],[2,6]]
    [plant.engine]    cylinders=6; firing_order=[1,4,2,5,3,6]; banks=[[1,2,3],[4,5,6]]
    [plant.io]        pip_hsi=0; idm_hsi=7; cid_hsi=5?; saw_hso=5; inj_hso={1=…}; ad={maf=…, ect=…}; lso={isc=…}
    [plant.ram]       spark_cmd={addr=0x29A, scale=0.25, unit="deg"}; saw_cmd={addr=0x29C, unit="us"}; rpm=…; synced=…
    ```

  - A9L's entries are already FACT: engine-sim-a9l.md §5.2 for the channels; Saftot 0x29A; Sapw at [R74+1e] = 0x29C, confirmed by the probe (990 and 1156 against Saftot).
  - `set_plant` (session.rs:758) checks for "has a plant profile" instead of `a9l()`.
  - `PIPS_PER_REV` (session.rs:313; ui machine.rs:93) and the PIP-RPM control read it from the profile.
- **Evidence for filling it on a new strategy**, fitting the workbench primitives:
  1. Static.
     - Find the SAW routine by its code shape: `sml2w … f999`/`ffc0`, `ad2w …,604`, clamps 0x44/0x704, the `ml2w …,6aab` µs→tick conversion. Then follow the HSO table pointer to the command byte: 0x55/0xC5 means channel 5. FACT for A9L (2296/229e) and ANY1 (0x4762/0x476a).
     - GUFB calibration flags give the ignition kind directly: Hphidres 0x9449, PIPsC 0x9e61, Hpcid 0x9e66, Tfi_dwell 0x944a.
  2. Dynamic: run with plant None and `set_pip_rpm`. Note which HSO channel carries one pulse per PIP 64-1792 µs wide, and whether that width moves by 25.6 µs/° when a spark cell is edited. This is the workbench phase 3 sensitivity probe (definition-workbench.md:96-107).
  3. Cross-check: research/09-calibrations/roms/public/catalog.tsv strategy groups. ANY1 (8 images), C1A1 (2) and CZAW0 (T4J1) show the SAW and +0x800 multi-spark code. CZAJL/DZA1 and CZAW0/W4D2 show only the 0x604 add and need a look.

5. What the UI would show
-------------------------
- **Engine tab ignition panel** (panels/engine.rs, next to controls at 67-218 and readouts at 222-285):
  - Ignition kind, set by the profile and read-only for a strategy that has one: TFI or EDIS-4/6/8.
  - The Signature PIP switch (102) only for TFI.
  - Fault switches: SAW/SPOUT disconnected (forces LOS), coil n open, VR lost.
  - Readouts:
    - SAW width in µs (raw and quantised);
    - decoded advance against commanded (strategy RAM via the ledger, e.g. Saftot) and their difference;
    - LOS state with the count of cylinder events since the last SAW (0-5);
    - MSD on/off;
    - SAW rejects and collisions;
    - EDIS sync (searching for the gap / synced, tooth index);
    - EEC sync (A9L R2E.6/.7, as today in the "Module flags" row at 269);
    - per-coil fire counts;
    - IDM rate;
    - CTO rate (EDIS-4).
  - Row 262 changes from "(SPOUT)" to "(SAW 1156.8 µs)" or "(LOS 10°)". Row 263 shows per-cylinder pulse widths.
- **Coil firing strip**: a 720° (or two-revolution) timeline from a ring of recent events. It needs the HSO edge ring from §3 and a SparkEvent history in EngineSim. Traces, top to bottom:
  - 36-1 teeth, with the gap marked;
  - PIP;
  - SAW, with width labels and the 30° start offset visible;
  - one row per coil, with twin markers for the wasted-spark partner (compression and exhaust);
  - IDM pulses;
  - CTO;
  - multi-spark ticks;
  - TDC markers per cylinder in firing order;
  - the injector windows, already measurable.
- **Dashboard** (instruments.rs:223-299):
  - The spark gauge (240) shows "commanded (module)" and "fired (ignition)".
  - Add an "IGN LOS" lamp beside the lamps at 249-257.
  - Generalise the "simulated 5.0" wording at hsi_inputs.rs:110 and panels/engine.rs:34-36, and the "{PIPS_PER_REV} edges per rev" text at hsi_inputs.rs:77.
- **Routines and session**:
  - New routine signals in routine.rs NAMES (90-111): `saw` (µs), `spark-fired`, `spark-cmd`, `ign-los` (flag), `msd` (flag), `edis-synced` (flag).
  - Session `engine_status` (session.rs:1277-1303) adds an `ignition` object.
  - `EngineSettings` (190-212) adds `ignition` and the fault switches.

6. Tests that would prove it
----------------------------
**Unit tests (no ROM):**
1. SAW decode:
   - 64 µs → 57.5°; 793.6 → 29.0°; 1536 → 0°; 1792 → −10° (FACT points, DAI and tables.md §6.2);
   - 4 µs quantisation;
   - 2048 + 793.6 → 29° with MSD;
   - 1900 µs rejected;
   - A9L's 1796 µs maximum clamps to −10°.
2. EDIS PIP: 2, 3 and 4 rises per rev for EDIS-4, 6 and 8, with periods of 30, 20 and 15 ms at 1000 RPM. No PIP until the gap has passed. No signature pulse.
   - Side note, INFERENCE: Cloud's "45-55 Hz at 1000 RPM" (technical-notes.md §12) matches 6 cylinders (50 Hz).
3. LOS: no SAW for 5 cylinder events → 10° and `los = true`; one valid SAW restores the commanded advance; the EDIS starts in LOS.
4. Wasted spark: on EDIS-6, each coil fires once per rev (twice per 720°) on pairs (1,5), (4,3), (2,6), each event at TDC_k − A.
5. IDM: one 512 µs pulse per fire on the configured HSI; 64 µs every 262.144 ms when stopped with the key on; none for an open coil.
6. SAW sample window: a SAW overlapping a coil-fire event is rejected and counted.
7. Generalised TFI decode equals today's line 675 for N = 8 and is correct for N = 4 and 6. TFI LOS: no SPOUT → fires at 10°.

**ROM tests** (skip cleanly if the ROM is missing, as tests/common/mod.rs does):

8. **A9L with Hphidres = 1** (`cpu.bus.mem[0x9449]=1`), EDIS-8, dyno 800-6000 RPM:
   - The decoded SAW advance matches Saftot within about 0.4°. The tolerance is 0.156° bias (1540 against 1536), plus 0.094° HSO tick, plus 0.156° EDIS clock.
   - Probe output: 21.50 → 21.28 and 15.00 → 14.81.
   - The fired advance matches the decoded advance.
   - The engine starts by itself on LOS timing (no SAW while Undsp, FACT 28cf-28d6).
   - `module_readings_agree_with_the_simulated_engine` (tests/engine_a9l.rs:48-72) still passes with the stock byte (TFI).
   - Add Hpcid = 1 with the CID line driven to check the EDIS PIP without a signature still reaches fuel sync. UNKNOWN until run.
9. **Same, with SAW disconnected:** LOS at 10°, the engine keeps running at lower torque, IDM keeps pulsing, and no code 18.
10. **A9L with PIPsC poked to 6 or 4 and EDIS-6/4:** an experimental test bed only. INFERENCE: other calibration (Inj_order 0x91b9, Cyl_wrap 0x9ab0, Sigkal initialised for 8 cylinders at 20c1) is still V8, so failures here prove little.
11. **A real EDIS image** (ANY1, C1A1 or CZAW0) once its ledger has an I/O map:
    - `expect spark-fired` matches the strategy's commanded spark from its own table;
    - below its calibrated RPM, SAW > 2048 µs decodes as MSD at the same advance.
12. **Routine `edis-los.routine`:** start, `expect not ign-los`, disconnect SAW, `wait 1`, `expect ign-los`, `expect spark-fired 9.5..10.5`, reconnect, `expect not ign-los`.

**Open points to record in research (not edited here):**
- technical-notes.md:244 ("2 pulses per revolution") is EDIS-4 only.
- Add the GUFB EDIS path (Hphidres, Sapw 0x29C, the 1540/68/1796 constants, the 30° SAW start, SAW on HSO5) to engine-sim-a9l.md §5.5.
- EDIS PIP phase, duty and the SAW start edge are UNKNOWN.
- Spout_low_time at 0x348 read 0 in the probe in both modes (UNKNOWN; not looked into, and it contradicts engine-sim-a9l.md:270).
  - Resolved later the same day (FACT, emulator run): the variable is at 0x248, not 0x348. `[R74+ca]` with R74 = 0x27E uses a signed short offset (0xCA = −0x36). 0x248 holds PIPH_PW in TFI mode and the SAW width in ticks in EDIS mode. engine-sim-a9l.md §5.5 and §10 are corrected.

Sources
-------
- [Ford EDIS technical information (DAI)](https://mickaircraft.com/ACRE/ACRE200707/messages/Attachments-4/edis.pdf) — Probst and Ford patent 4,922,874: SAW formula and range, 250 kHz clock, LOS after 5 events, MSD +2048 µs below 1800 RPM, IDM 512 µs and 64 µs every 262.144 ms, missing tooth at 90°/60°/50°, pinouts, coil pairs, PIP "at the TDC".
- [Megamanual MS2 EDIS](http://www.megamanual.com/ms2/EDIS.htm) — PIP 2/3/4 per rev, SAW "after the falling edge of the PIP", PIP duration dwell-based, missing tooth 9/6/5 teeth.
- [Wikipedia: Ford EDIS](https://en.wikipedia.org/wiki/Ford_EDIS) — EDIS-4/6/8 applications.
- In-repo: emulator/testdata/A9L_lst.txt (addresses cited above); the eec-dis output for ANY1, C1A1 and CZAW0; the scratch probe output.