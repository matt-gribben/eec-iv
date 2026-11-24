# Design: ignition switch (OFF / I / II / START) and engine start-phase indicator

**Status:** built, 2026-11-22, on branch `ignition-switch` (steps S1-S8 of the build plan, [`evidence/ignition-switch/build-plan.md`](./evidence/ignition-switch/build-plan.md)); not yet merged into main. The design below is dated 2026-11-19 and kept as written. Where the build differs, the build plan's decisions D1-D28 hold, and §6 at the end says what was built. Evidence (run scripts, probe output) is in [`evidence/`](./evidence/).

Scope: the ignition key, module power, the starter, and a phase readout taken from the strategy's own RAM. Faults and the Xbox controller are covered only as interfaces this design exposes for them (§3.9).

Repo: `/Users/matthew/Development/Personal/EEC-IV-Stuff`. Nothing in it was edited. All line numbers refer to the tree as read on 2026-11-19.

Probe evidence comes from a scratch copy of `emulator/src` built in `evidence/ignition-switch/`:
- `examples/phase_probe.rs`, run on A9L.bin;
- output files `cold20.txt`, `hot85.txt`, `cold20w.txt`, `coldm7w.txt`, `apt.txt`, `restart.txt`, `flood.txt`.

In those runs, "t" is emulated seconds since the machine was built.

Labels:
- **FACT**: code address, ROM byte, `file:line`, or probe output.
- **INFERENCE**: reasoned, with the reason given.
- **UNKNOWN**: not established.

---

## 0. Summary

1. **The strategy has its own phases, readable from RAM.** A9L has explicit flags for power-up time, pump prime, crank, underspeed and closed loop. After-start and warm-up have no flags, but both follow exactly from timers and calibration values. All of these are FACT:
   - Pump prime is exactly **1.0 s** from power-up (Tslpip < 0x400). The pump also stops 1 s after the last PIP. (Code and probe.)
   - With the engine simulator's 0.5 s "fired" gate working, strategy crank mode clears about **0.9 s** after the starter engages on a hot A9L. (Probe `restart.txt`. Runs with the gate skipped show 0.4-0.5 s; see item 3.)
   - After-start enrichment ends at **Atmr1 = 45 s**. (ROM bytes: Fn018 at 0x8C90 and table 0x9C40. Not separately probed.)
   - Closed loop comes at **Atmr1 = 60 s** for a hot start, **100 s** for a mid-temperature start, and **Atmr2 ≥ 3 s** after ECT passes 136 °F for a cold start. Each also needs one EGO switch and Chkair. (Code and probe.)
2. **Three flags with tempting names are not phase flags** (FACT, probe):
   - `Power_up` (0xEF.0) stays 1 from reset until an OBD warm-up cycle is counted, which a hot start never does.
   - `Warm_up` (0x25.1) means "an OBD warm-up cycle has been counted", not "warming up".
   - `Idlflg` (0xEF.3) stays 0 at a steady closed-throttle idle.

   Region (closed / part / WOT) comes from **APT (0xD0, signed −1/0/1)**.
3. **Two corrections to the existing research or code:**
   - `Ectcnt` is at **0x265**, not 0x365 as `engine-sim-a9l.md` §1.5 says (FACT, probe).
   - `EngineSim::run_mode` never resets `mode_s` when something outside sets `ctl.mode = Crank`, so the 0.5 s "fired" gate is skipped. The probe shows Crank → Run in 0.2 s after a 2.5 s key-on (FACT).
4. **Design.** One core power layer, `src/power.rs` (`KeyPosition`, `ModulePower`), used by all three hosts: Session, the UI Machine, and the routine BenchHost.
   - It owns module power, including truly unpowered time in which the CPU does not execute but the plant keeps running.
   - It owns spring return from START and brown-out.
   - A phase module, `src/phase.rs`, reads a `PhaseProfile` (A9L addresses as FACT) and falls back to a plant-only view. A `PhaseTracker` stores timestamped transitions, so the 110 ms Power-up phase and the 1 s Prime are never missed by a 10 Hz UI or a 20 ms routine poll.
   - There is a session `key` command and `phase` command, and routine lines `key off|acc|run`, `key start [for S]`, `expect phase X` and `expect phases A B C`.
   - The Instruments dashboard gets a rotary key widget with hold-to-crank and a phase strip.
5. **Compatibility.** The default key position after load or reset is **RUN**, so every existing test, routine and bench script behaves as today. The routine steps `start`, `stop` and `key cycle`, the `engine.mode`, `key_cycle` and `reset` commands, and direct `e.ctl.mode = Crank` in tests all keep their current meaning.

---

## 1. Real car and the A9L strategy, from power-on to key-off

### 1.1 The switch and what it powers

| Position | European label | Powers | Label |
|---|---|---|---|
| LOCK / OFF | 0 | Nothing switched. **KAPWR** (A9L harness pin 1) stays live from the battery, keeping KAM | KAPWR always live: FACT (`research/06-diagnostics/technical-notes.md:37,138`; `research/04-memory-map/kam-and-adaptive.md:66`). Pin 1: FACT (`research/05-hardware-io/tables.md:143`, Cloud Table 16) |
| ACC | I | Radio and accessories. **Not** the EEC | INFERENCE (usual Ford column switch: ACC, LOCK, OFF, RUN, START; not in the corpus) |
| RUN | II | Ignition (TFI), and the EEC power relay coil, which gives **VPWR** on pins 37 and 57 to the module, injectors and fuel-pump relay supply | VPWR pins 37/57: FACT (`tables.md:159,167`; `technical-notes.md:140`). Relay arrangement: INFERENCE (usual Ford EEC-IV wiring; not in the corpus) |
| START | III, spring return to II | RUN loads plus the starter solenoid. Accessories usually drop during START | Spring return: universal. ACC dropping: INFERENCE |

- **The module cannot hold its own power.** A9L's LSO map is `SCVAC DOL EVR ISC SCVNT MIL ACC/WD FP` and its BIDI map is `? CANP SHIFT AM1 AM2 FAN FANHI ?`. Neither has a power-relay output (FACT: `emulator/testdata/A9L_lst.txt:25-26`). INFERENCE: VPWR falls when the key leaves RUN/START, and there is no power-hold or after-run.
- **No KAM save at key-off.** The listing's readers of `Vbat` (0x211) are:
  - the filter (3c44);
  - the injector offset (4bd9);
  - dwell (5872);
  - the speed-control low-battery check (5ecd, disabled because Vstype ≠ 2);
  - KOEO code 19 (793b).

  None is a shutdown handler (FACT: grep of the listing for `Vbat`/`Key_Pwr`; indirect access is not excluded). KAM is ordinary RAM on KAPWR, written while running (e.g. code bits at 0x7C5 from 763d). INFERENCE: nothing needs saving at key-off.
- **Brown-out.** `research/05-hardware-io/signal-characteristics.md:50` gives "VPWR 10–14 V run; brownout ~8 V" with no source, so INFERENCE. It is a parameter.
- **MIL at key-on.** It lights as a bulb check and goes out when PIP arrives (FACT, Ford service, `06-diagnostics/technical-notes.md:448-449`). Checked on A9L in the emulator, and it agrees (FACT, run): `tests/key_a9l.rs` `mil_bulb_check_at_key_on` (T15) finds LSO b5 lit 0.1 s after key-on and still lit 2 s later with the engine stopped. It is out 0.5 s after the crank starts and stays out while the engine runs.

### 1.2 What A9L does from power-on (all FACT unless marked)

| Step | What happens | Evidence |
|---|---|---|
| Reset | `Initialise` (2149) calls `Reset_All` (2032). That clears RAM 0x16-0x489 (loop 2039-2046), keeps VIP mode only if it survived, sets `Power_up` (Ref.0, 204e), and runs the init lists at 0x862A. It checks KAM tables 1 and 2 (`Check_Kam_1` 85a3 for 0x702-0x7AF, `Check_Kam_2` 85f5), then sets the HSI mask | listing 2032-2148 |
| Power-up timer | `Putmr` (0x134, word, 1/1024 s) counts up from reset | header 552; probe `putmr` = 1022 at t = 1.00 |
| PIPs ignored | while Putmr < TKYON1 [0x9480] = 0x33 (≈ 50 ms) | GUFB book 48846; code 8540 |
| Start ECT | after Putmr > TKYON2 [0x9482] = 0x71 (≈ 110 ms), 8 ECT samples are averaged into `Tcstrl` (0xAC, word), so `Tcstrt` = 0xAD (°F/2, signed). Counter `Ectcnt` = **0x265** | 3910-392b. Probe: `tcstrt` = 35 (70 °F) by t = 0.2 s, `ectcnt` at 0x265 = 6 then 8 |
| Fuel pump prime | `Update_fpump` (50ee): Pump (0x46.7, so LSO b7) = 1 while `Tslpip` (0x13E, 1/1024 s, cleared by Reset_All) < **0x400** (imm. word at 0x50F6), else 0. No PIP after power-up gives a **1.0 s prime** | 50ee-5102. Probe `cold20.txt`: pump = 1 at t = 1.00 (Tslpip 1022), 0 at t = 1.05 (Tslpip 1072). GUFB 20837 "TSLPIP < 1 SECOND → ENABLE PUMP" |
| Crank mode at key-on | `Cranking` (Ra1.7) is set when RPM < 50, which includes standstill at power-up. `Undsp` (Ra1.2) is set with it. While cranking, `Set_Timers` (65db-65fa) zeroes Atmr1, Atmr2, Atmr2_On, Nactmr, Awotmr and purge | 37af-37bf; probe `crank=1 undsp=1` from t = 0.05 |
| Crank fuelling | `Calc_Fuel` (4ad7): with Cranking = 1 and **Wot = 0**, fuel = `Crnk_pw_ect` FN348 (0x987A, by ECT) × Bp/0xEF × `Crnk_pw_time` FN306 (0x9862, by `Crktmr` 0x14F, 1/8 s). All 8 injectors fire together on the PIP falling edge (engine-sim §5.4). Spark is 10° BTDC on PIP (GUFB 4-2). ISC comes from FN884 `Crankisc` by Tcstrt (58ed) | 4ad9-4b0d. Probe `fpw1` (0x206, 4.8 µs units) while cranking = 1192 (5.7 ms) at 20 °C and 2947 (14.1 ms) at −7 °C |
| Clear flood | Cranking with **Wot = 1** skips the fuel calculation, so fuel = 0 | 4adc. Probe `flood.txt`: at throttle 100 %, `fpw1` = 0 and 0 injector pulses for 1.5 s. On closing the throttle, fpw1 = 1192 and the pulses start |
| Leave crank | Rpmx4 > [0x97c2] (225 RPM), Ectcnt ≥ 8, and Pipcnt ≥ 8 → Cranking = 0 | 378c-37a1. Probe `restart.txt` (with `mode_s` zeroed, so the 0.5 s gate applies): starter engaged at t = 74.0, Cranking clears at t = 74.9 (**≈ 0.9 s**). In runs where the gate was skipped it took 0.4-0.5 s |
| Idle speed during warm-up | Crank ISC: FN884 `Crankisc` (ROM 0x935A) by Tcstrt (58ed). Base idle target Nubase [0x904A] = 672 RPM (engine-sim §9.3). The temperature-dependent idle additions were **not traced** (UNKNOWN address). The closed-loop RPM mode is shown by Iscflg = 1 | Probe `cold20.txt` (20 °C, warm-up rate 1): idle about 1550 RPM at +1 s, 1250 at +8 s, 1010 at +28 s, 850 at +33-53 s, 770 at +83 s and after. So the fast idle decays with time and temperature (FACT that it decays; mechanism UNKNOWN) |
| Underspeed | `Undsp` is set while Cranking or RPM < 200, and cleared above 300 RPM. Fuel uses FN387, spark 10° on PIP | 37c6-37ee; GUFB 4-2 |
| Run timers | `Atmr1` (0xC8): seconds since Cranking cleared. `Atmr3` (0x14D): seconds in run. `Atmr2` (0xC9) runs once ECT > TEMPFB [0x9E60] = 0x44 (136 °F) (Atmr2_On R24.6, 6628-6634) | header 361-372, 571; 65d4-6634 |
| After-start enrichment (no flag) | Open loop only (`Calc_Fuel` 4b30 → `Sub13` 452c). The A/F subtracted from base comes from table **0x9C40** (8 rows × 10 ECT columns). The row comes from `Fn018` (0x8C90) of Atmr1: (0→0, 6→32, 10→48, 15→64, **45→112**) / 16. **Row 7 is all zero**, so enrichment ends at **Atmr1 ≥ 45 s** | 4582-45a2; ROM 0x8C90-0x8C9D, 0x9C40-0x9C8F |
| Warm EGO latch | `Update_clolp` (41a1): `Check_Timers(0x9A8C)` and `Egosss` (0x2A4) ≥ EGOCL1 [0x9A98] = 1 → `Wrmego` (Ref.2) = `Wmegol` (Ref.1) = 1. **Latched**: nothing clears it short of a power-up reset | 41e5-41fc. Probe `restart.txt`: wrmego stays 1 across a stall and restart with the key on |
| Check_Timers bands | Tcstrt ≥ CThigh [0x9E5E] = 0x55 (**170 °F**): Atmr1 ≥ [0x9A8C] = **60**. Else Tcstrt > CtLow [0x9E5F] = 0x1C (**56 °F**): Atmr1 ≥ [0x9A8D] = **100** and Atmr2 ≥ [0x9A8E] = 0. Else (cold): Atmr1 ≥ [0x9A8F] = 0 and Atmr2 ≥ [0x9A90] = **3** | 374f-3785; ROM 0x9A8C-0x9A90 |
| Closed-loop entry | Clflg (0x210) = 1, Olflg (Ree.2) = 0 when **all** of these hold: Qclol (Ree.3), Qtpclol (R29.2), Wrmego, Ppctr = Pipnum, **Chkair (R25.6)**, Hspflg = 0 (Re7.2), Ldflg = 0 (Re9.1), the Ctntmr check at APT, Mfa off, Hltmr ≤ Ol_time. Otherwise Olflg = 1, Clflg = 0 | 4267-42b6 |
| Probe check of the bands | Hot 85 °C (Tcstrt 186 °F): Clflg = 1 between Atmr1 59 and 64 (`hot85.txt`, `restart.txt`). Mid 20 °C (70 °F): Clflg = 1 at **Atmr1 = 100** exactly (`cold20w.txt`). Cold −7 °C (20 °F): Clflg = 1 at Atmr2 = 3 (Atmr1 = 68), with a2on set when ECT ≈ 58 °C (`coldm7w.txt`). At warm-up rate 1 the 20 °C run stays open loop past Atmr1 = 128, because `Egosss` = 0 (no EGO switch while still rich) | probe |
| Stall | Tslpip ≥ 0x333 (0.8 s) → Rpmx4 = 0, sync cleared (3dac-3dc6). Then Cranking = 1 again, so the module is back in crank mode with the key on: Atmr1 = 0, Clflg = 0, Tcstrt re-sampled. The pump stops 1 s after the last PIP | probe `restart.txt` t = 72.25-72.5 |
| Restart in the same power cycle | Wrmego is still latched, but Chkair restarts with Atmr1, so the engine runs open loop until Chkair returns (≈ 56 s hot) | probe `restart.txt` t ≥ 74.9: wrmego = 1, chkair = 0, clflg = 0 |
| ISC mode `Iscflg` (0x157, signed) | Probe: 0 at key-on and part throttle; 1 at a steady idle; 2 in the post-start flare and at closed throttle held above idle; −1 after closing from WOT at held RPM. Listing comment at 51fc: "1 = RPM CONTROL mode" | Values: FACT (probe). Meaning of 1: INFERENCE (SAD comment plus probe). Meanings of 0, 2 and negative: INFERENCE / UNKNOWN |
| Region | `APT` (0xD0, signed): −1 closed throttle, 0 part, 1 WOT | GUFB 5894-5912. Probe `apt.txt`: −1 at 0 %, 0 at 5/30/60 %, 1 at 100 % |
| OBD warm-up cycle | `Warm_up` (R25.1) is set when running (not Cranking, not Undsp), Tcstrt < Vect5 [0x8EC6] = 0x3C (120 °F) and ECT > Vect3 [0x8F58] = 0x4B (150 °F). On the first such pass with `Power_up` = 1 and STI open, it increments the KAM counters from 0x7C9 and clears Power_up | 76a1-76dc. Probe `cold20w.txt`: warmup = 1, pwrup = 0 at t ≈ 53 s |
| Self-test | VIP_flags 0x2A: b6 `No_start` = KOEO, b5 `Self_test` = KOER (task list B/C, `Set_Tasklist` 2174-2185) | header 149-155 |
| Failure modes | `Fmem_flags` (0xC5): b1 Bfm, b2 Pefm, b3 Mfm (MAF), b4 Tfm (TP), b5 Afm (ACT), b6 Efm (ECT), b7 Cfm | Names: FACT (header 351-359). Effects: INFERENCE |
| Key-off | VPWR drops and the module stops. There is no after-run (see §1.1). KAM survives on KAPWR. The next power-on runs Reset_All and the KAM checks, so `Kam_error` (R28.7) shows if KAM was bad | INFERENCE (§1.1), FACT for the reset path |

---

## 2. The emulator today

| Concern | Where | What it does | Gap for a real switch |
|---|---|---|---|
| Key-on / power-on | `machine_with_rom` + `Cpu::reset` (`src/cpu.rs:109`). Session `load` (`session.rs` ~891) and `reset` (`session.rs:929`) rebuild the CPU | The module is always powered and the CPU always executes | No OFF or ACC; no unpowered time |
| Key cycle | `harness::key_cycle` (`harness.rs:105`) clears 0x0002..rom_start except KAM, then `cpu.reset()`. Callers: session `key_cycle` (`session.rs:952`, KAM range from `kam()` at 944, A9L only); UI `Machine::key_cycle` (`ui/src/machine.rs:390`, KAM from `labels.kam`); routine `BenchHost::key_cycle` (`routine.rs:881`); `RoutineHost::key_cycle` impls (`session.rs:1683`, `machine.rs:744`) | Off and on in zero time. The engine stops at once through `EngineSim::key_off` (`engine.rs:602`): RPM = 0 and HSI schedule cleared | No time passes while off, so no cool-down or soak. The engine does not coast down. Three copies of the same logic |
| States clock | `Cpu::step` adds cost to `cpu.states` and `periph.tick(cost)` (`cpu.rs:602-603`). `Periph::reset` (`periph.rs:243`) keeps `states` | Time is monotonic across key cycles (FACT) | Unpowered time needs a non-executing advance |
| Starter / crank | `EngineMode::{Off,Crank,Run}` (`engine.rs:312`). `run_mode` (`engine.rs:650`): Crank pins RPM to `crank_rpm` (200). `auto_start` (`engine.rs:404`) → Run when `fuel_since_crank > 0 && sparks_since_crank > 0 && mode_s ≥ 0.5`. A starter assist of 80 N·m for 0.8 s below 500 RPM (`engine.rs:896`) | Crank continues until it fires | (a) No START-held semantics: crank never ends by itself unless it fires. (b) **Bug**: `mode_s` (`engine.rs:652`) accumulates in Off and is only zeroed at Crank → Run or `key_off`, so after any key-on wait the 0.5 s gate is already met. FACT: `cold20.txt` crank at t = 2.55 → Run at t = 2.75 |
| Battery | `physics` battery block (`engine.rs:940-946`): mode-based target 12.4 / 10.5 / 14.2 V with a 0.3 s lag. A/D VPWR = vbat/0.02737 (`engine.rs:959`) | Crank sag exists, as a target voltage | No load dependence (pump, starter), no weak battery, no brown-out |
| Fuel pump | A9L bench FPM mirrors LSO b7 (`harness.rs:69-76`) | The module's pump output is observed, but there is no rail pressure | Prime has no effect on the plant |
| Routines | `start` (`routine.rs:640`): `ctl.mode = Crank`, wait until running (10 s, abort). `stop`: `ctl.mode = Off` with the module powered. `key cycle` (`routine.rs:382, 723`) | | No key positions; no phase signals |
| Session | `Command::KeyCycle` (`session.rs:240, 804`), `Engine.mode` (`session.rs:199`; `mode_name` 512), `engine_status` (`session.rs:1798`). Bench spec `bench/src/lib.rs:101, 131-134, 469-506` | | No `key` or `phase` command |
| UI | Toolbar Key cycle (`ui/src/panels/toolbar.rs:90`). `EecApp::key_cycle`/`after_key_cycle` (`app.rs:423, 431`). `poll_routine` uses `machine.generation` to spot routine key cycles (`app.rs:514-524`). Engine panel Start/Stop (`panels/engine.rs:112, 131`; Start also starts the run loop, 121-125). Dashboard CRANKING lamp from the plant mode (`instruments.rs:252`) | | No switch; no phase |
| Readouts | `A9lReadings` (`engine.rs:1019-1075`) has cranking, underspeed, closed_loop | | No pump, timers, APT, Iscflg, Tcstrt or history |

---

## 3. Design

### 3.1 Core power layer: new `emulator/src/power.rs` (dependency-free, `Clone`)

The file name is chosen to avoid `src/ignition.rs`, which the EDIS branch claims.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPosition { Off, Acc, Run, Start }
impl KeyPosition {
    pub fn vpwr(self) -> bool { matches!(self, Self::Run | Self::Start) }   // EEC relay / module power
    pub fn ignition(self) -> bool { self.vpwr() }                            // TFI/EDIS and injector supply
    pub fn starter(self) -> bool { self == Self::Start }
    pub fn accessory(self) -> bool { matches!(self, Self::Acc | Self::Run) } // INFERENCE: drops in START
    pub fn name(self) -> &'static str;  pub fn parse(s: &str) -> Option<Self>; // "off" "acc"/"i" "run"/"ii" "start"/"iii"
}

/// How long START is held before it springs back to RUN. Front ends give seconds
/// (`key start for S`, `hold_s`); `set_key` converts `For(s)` to `Until(now + s·SPS)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold { Held, For(f64 /*seconds*/), Until(u64 /*machine state*/) }

#[derive(Clone, Debug)]
pub enum PowerEvent {
    Key { state: u64, from: KeyPosition, to: KeyPosition },
    On { state: u64 },
    Off { state: u64, cause: OffCause },
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OffCause { Key, Brownout { volts: f64 } }

/// The module's supply as the plant sees it (pushed to the plant when it changes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Supply { pub key: KeyPosition, pub module_on: bool }

#[derive(Clone, Debug)]
pub struct ModulePower {
    key: KeyPosition,
    start_hold: Option<Hold>,
    /// From the plant profile (A9L 0x0700-0x07FF). None: the whole RAM is lost at power-off.
    pub kam: Option<std::ops::RangeInclusive<u16>>,
    /// Module resets below this VPWR. Default 8.0 V (INFERENCE: signal-characteristics.md:50, unsourced).
    pub brownout_v: f64,
    on: bool,
    /// Bounded (e.g. 256) history for the UI and session; oldest dropped.
    pub events: std::collections::VecDeque<PowerEvent>,
    /// Bumped at every power-on edge (hosts compare it the way the UI compares Machine::generation).
    pub power_cycles: u64,
}

pub enum Gate { Execute, Unpowered }

impl ModulePower {
    /// Powered, key RUN: what load/reset give today.
    pub fn new(kam: Option<RangeInclusive<u16>>) -> Self;
    pub fn key(&self) -> KeyPosition;
    pub fn module_on(&self) -> bool;
    pub fn supply(&self) -> Supply;
    /// Move the key. Start needs a Hold; leaving Start clears it.
    pub fn set_key(&mut self, to: KeyPosition, hold: Option<Hold>, now: u64) -> Result<(), String>;
    /// Call once per instruction slot, after the plant's update.
    ///  1. Spring return: Start with Hold::Until(t) and now >= t → Run.
    ///  2. Target power = key.vpwr() && vpwr_v.map_or(true, |v| v >= brownout_v).
    ///  3. on → off: cpu.bus.periph.reset() (LSO, BIDI and HSO pins drop, so pump, injectors and SPOUT go off);
    ///     clear non-KAM RAM now (0x0002..rom_start outside `kam`, the loop in harness::key_cycle
    ///     without the cpu.reset), which also clears external output latches the plant reads
    ///     (A9L 0x092F). Otherwise RAM readers (A9lReadings, routine `closed-loop`, the dashboard
    ///     lamps at instruments.rs:250-251) would show pre-off values while unpowered.
    ///     events.push(Off).
    ///  4. off → on: cpu.reset() (RAM is already clear; a fresh clear with kam = None as well);
    ///     power_cycles += 1; events.push(On).
    ///  5. Return Execute if on, else Unpowered.
    #[inline] pub fn gate(&mut self, cpu: &mut Cpu, vpwr_v: Option<f64>) -> Gate;
    /// The edge (if any) produced by the last `gate`, so the host can run its housekeeping.
    pub fn take_edge(&mut self) -> Option<PowerEdge>;   // PowerEdge::{On, Off}
}
pub const UNPOWERED_QUANTUM: u32 = 120; // 24 µs of time per idle slot (10 IO ticks)
```

**CPU and peripherals while unpowered.** Two new methods:
- `Cpu::idle(n)` in `cpu.rs`, next to `step` at line 380: `self.states += n; self.bus.periph.tick_unpowered(n)`.
- `Periph::tick_unpowered(n)` in `periph.rs`, beside `tick` at line 538:
  - `states += n`;
  - apply generator and scheduled HSI edges (`run_hsi_generators`/`run_hsi_schedule` at 503-533) to `hsi_pins` **without** FIFO capture or interrupts (a `capture: bool` on `set_hsi_pins_at`);
  - no timer, HSO CAM, A/D or watchdog.

The I/O timer, FIFO and CAM are reset by the next `cpu.reset()` anyway (FACT, `periph.rs:243-266`). Both clocks (`cpu.states`, `periph.states`) stay in step, as `cpu.rs:602-603` requires.

**Plant hook.** Extend `harness::InputModel` (`harness.rs:15`) with defaulted methods, so `Static` and `A9lBench` are unchanged:

```rust
fn set_supply(&mut self, _s: power::Supply) {}
/// Volts at the module's VPWR pins, if the plant models the battery (EngineSim: state.vbat when key.vpwr(), else 0).
fn vpwr(&self) -> Option<f64> { None }
```

**One run loop shape for every host** (`harness::run_seconds` `harness.rs:145`, `Session::advance` `session.rs:998`, UI `Machine::run` `machine.rs:625`):

```rust
if supply != last_supply { model.set_supply(supply); }
model.update(cpu);
match power.gate(cpu, model.vpwr()) {
    Gate::Execute => { cursor.observe(cpu); cpu.step(); /* breakpoints, trace … as today */ }
    Gate::Unpowered => cpu.idle(UNPOWERED_QUANTUM),
}
phase_tracker.sample(...)   // stride-limited, §3.3
```

Keep `harness::run_seconds` as is, with no power argument, for existing tests. Add `harness::run_seconds_powered(cpu, model, power, secs)`.

**Instruction-bounded runs.** Several loops end only on an instruction count:
- UI `Machine::step` calls `run(u64::MAX, 1, …)` (`ui/src/machine.rs:613-616`);
- session `advance(None, Some(n))` (`session.rs:998`) for `run {instructions:n}`.

With the key OFF these would never return. Rules:
- an unpowered slot counts as one instruction against `max_instructions`, and not in `stats.instructions`;
- `Machine::step` while unpowered returns at once with `RunOutcome { instructions: 0, states: 0 }` and a "module unpowered" status for the UI;
- session `run {instructions:n}` with the key OFF is an error ("the module is unpowered; run by seconds").

**Power-edge housekeeping, the same in every host.** On `take_edge()`:
- **On:** the session calls `after_power` (`session.rs:1713`). The UI does the `after_swap` work (`machine.rs:398`) without `key_off`: clear the trace, STO edges and cursor, bump `generation`, re-apply inputs, mark the baseline. The plant gets `EngineSim::module_reset` (below). BenchHost calls `clear_lso_log`.
- **Off:** nothing beyond step 3 of `gate`.

**Legacy `key_cycle` keeps today's exact behaviour.** In all three hosts it is still `EngineSim::key_off` (engine stopped at once, RPM 0) followed by the zero-time Off/On power sequence and the On housekeeping. The test at `ui/src/machine.rs:1073-1075` asserts `(EngineMode::Off, 0.0)` straight after `key_cycle` and must keep passing. Only the new `key off` path leaves the engine to coast down.

**Ownership.** `ModulePower` goes in:
- Session `State` (`session.rs:702`), so snapshots and restores carry it;
- UI `Machine` (`ui/src/machine.rs:293`);
- `routine::BenchHost` (`routine.rs:838`).

`kam` comes from the profile: today `harness::A9L_KAM` (`harness.rs:91`) through `session.kam()` (944) and `labels.kam` (`labels.rs:23`). Later it comes from the plant profile in `ignition-edis.md` E4. The three `key_cycle` implementations share one helper, `power::key_cycle(cpu, power, plant)`: `key_off` on the plant, then `set_key(Off)`, `gate`, `set_key(Run)`, `gate`, then the On housekeeping. That is a zero-time cycle with the same result as today's.

`readings()` in all three `RoutineHost` impls (`session.rs:1673`, `machine.rs:737`, `routine.rs` BenchHost) returns `None` while unpowered, so module-only signals read "not available" rather than zeros.

**Engine-side changes** in `engine.rs`. Lines are as today; `run_mode`, `schedule_crank` and `physics` are collision zones with EDIS E1, so land after E1 or rebase onto it.
- `EngineControls` (`engine.rs:382`) gains `supply: Supply`, set through `set_supply`. Default `{ key: Run, module_on: true }`.
- **Starter engaged** = `ctl.mode == Crank` (the legacy control, unchanged for existing tests) **or** `supply.key.starter()`.
  - On the Start edge: `ctl.mode = Crank`, `state.mode_s = 0`.
  - On leaving Start before it fires: `ctl.mode = Off`. The engine then spins down through `physics` (the `free` path at 880-905), not instantly.
  - When it fires (existing `auto_start` rule) → Run. If the key is still in Start, the starter overruns and its torque is limited to below 500 RPM, as now. A warning flag `starter_overrun` is raised if Start is held more than 1 s after Run.
- **Fix:** in `run_mode` (`engine.rs:650`) remember the previous mode and zero `mode_s` on any change, including changes made from outside. Gate "fired" on `mode_s ≥ 0.5` of actual cranking.
- **Ignition power:** `firing` (`engine.rs:875`) also requires `supply.key.ignition()`. Key OFF with the engine running gives no combustion, so it coasts down in about 1 s. `EngineSim::key_off` (602) stays only for machine rebuilds (load/reset), which keeps `update`'s "states went backwards" path at 985-995.
- **Power-on with the plant attached** (CPU reset, states monotonic): add `EngineSim::module_reset(&mut self, cpu)`. It re-syncs `seen_spout`/`seen_clears`/`lso_last` (the `attach` bookkeeping, 612-637) without stopping the engine. `ModulePower::gate` returns an edge flag the host passes on.
- **Battery** (replaces the block at 940-946):

  `v_target = if rpm > 500 && key.ignition() { vbat_charging } else { ocv − r_int·(i_key + i_pump·pump + i_starter(rpm)·starter) }`, with the same 0.3 s lag.

  Defaults: ocv 12.44 V, r_int 0.0122 Ω, i_key 3 A, i_pump 6 A, i_starter 150 A at 200 RPM. These give 12.40 V at key-on with the pump off, 12.33 V while priming, and 10.50 V cranking with the pump on, matching today's `vbat_rest` and `vbat_crank` (`engine.rs:282-283`). These are INFERENCE values, labelled in `EngineConfig`. A weak battery is a fault on `ocv`/`r_int` (§3.9).
- **Fuel rail** (new, optional, phase 2):
  - `state.rail_kpa` rises toward `cfg.rail_kpa` (290 kPa ≈ 42 psi; FACT, GUFB book 6685) with τ 0.3 s while pump (LSO b7) && key.vpwr();
  - otherwise it decays with τ `cfg.rail_bleed_s` (UNKNOWN; default 600 s);
  - injector fuel is scaled by `sqrt(rail/nominal)` in the fuel block (`engine.rs` ~742-764);
  - it starts at nominal, so today's tests are unchanged.

  This makes the 1 s prime matter, and gives "pump relay open" (§3.9) a physical effect.

### 3.2 Strategy phase: new `emulator/src/phase.rs`

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartPhase {
    Unpowered, PowerUp, Prime, KeyOn, Crank, ClearFlood, Underspeed, Stalling,
    AfterStart, WarmUp, OpenLoop, ClosedLoop, SelfTestKoeo, SelfTestKoer,
    /// Plant fallback only (no strategy profile): the engine is turning on its own.
    Running,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region { ClosedThrottle, Part, Wot }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenLoopReason { Air /*Chkair*/, LowLoad, Throttle, HighLoad, Lugging, Limiter, Pips, Other }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseSource { Strategy(&'static str /*profile name*/), Plant, PowerOnly }

#[derive(Clone, Debug, PartialEq)]
pub struct ClosedLoopGate {               // the §1.2 rows, live
    pub band: TempBand,                   // Hot | Mid | Cold, from Tcstrt against CThigh/CtLow
    pub atmr1: u8, pub atmr1_need: u8, pub atmr2: u8, pub atmr2_need: u8,
    pub timers_met: bool, pub ego_switches: u8, pub ego_need: u8,
    pub wrmego: bool, pub chkair: bool, pub load_ok: bool, pub tp_ok: bool,
    pub not_limited: bool,                // !Hspflg && !Ldflg && Hltmr ok
}
#[derive(Clone, Debug, PartialEq)]
pub struct PhaseReadout {
    pub phase: StartPhase,
    pub region: Option<Region>,
    pub open_loop_reason: Option<OpenLoopReason>,
    pub source: PhaseSource,
    pub pump_on: bool,
    pub prime_left_s: Option<f64>,        // (pump_timeout − Tslpip)/1024 while Prime
    pub after_start_left_s: Option<f64>,  // after_start_end − Atmr1 while AfterStart
    pub closed_loop: Option<ClosedLoopGate>,
    pub isc_mode: Option<i8>,             // Iscflg raw
    pub start_ect_f: Option<f64>,         // Tcstrt × 2
    pub fmem: u8,
    pub warm_up_cycle_counted: bool,      // R25.1
    pub kam_error: bool,                  // R28.7
    pub key: KeyPosition,
}
```

`PhaseProfile` holds addresses, not numbers. Every threshold is read from the ROM at sample time, so a `poke_cal` edit moves the indicator with the strategy.

```rust
pub struct Bit { pub addr: u16, pub bit: u8 }
pub struct PhaseProfile {
    pub name: &'static str,
    pub cranking: Bit, pub underspeed: Bit, pub rpmx4: u16,
    pub putmr: u16, pub tkyon2: u16,                    // word ROM address
    pub tslpip: u16, pub pump_timeout_imm: u16, pub pump: Bit, pub vpiptm: u16,
    pub apt: u16, pub wot: Bit, pub atmr1: u16, pub atmr2: u16, pub tcstrt: u16,
    pub clflg: u16, pub olflg: Bit, pub wrmego: Bit, pub egosss: u16, pub egocl1: u16,
    pub chkair: Bit, pub qclol: Bit, pub qtpclol: Bit, pub hspflg: Bit, pub ldflg: Bit,
    pub hltmr: u16, pub hltmr_off: Bit, pub ol_time: u16,  // HighLoad: Hltmr_Off or Hltmr <= Ol_time
    pub ppctr: u16, pub pipnum: u16,                    // Pips: Ppctr = Pipnum
    pub cthigh: u16, pub ctlow: u16, pub cl_timers: u16,    // 0x9A8C, 5 bytes
    pub fn018: u16, pub startup_table: u16,             // after-start end, derived
    pub iscflg: u16, pub vip: u16, pub fmem: u16, pub warm_up: Bit, pub kam_error: Bit,
}
```

| Field | A9L value | Evidence |
|---|---|---|
| cranking / underspeed | 0xA1 b7 / b2 | 37b5, 37eb; probe |
| rpmx4 | 0xAE (word, /4) | engine-sim §0 |
| putmr / tkyon2 | 0x134 / ROM 0x9482 (0x71) | 3910-3918 |
| wot | 0x24 b0 | Update_WOT 3837/383e; read by Calc_Fuel at 4adc (clear flood); probe `flood.txt` wot = 1 while cranking at 100 % |
| tslpip / pump_timeout_imm / pump | 0x13E / ROM 0x50F6 (0x0400) / 0x46 b7 (LSO b7) | 50f1-50ff |
| vpiptm | ROM 0x8ED6 (0x5A = 90 ms) | engine-sim §1.6 |
| apt | 0xD0 (i8) | GUFB 5894; probe |
| atmr1 / atmr2 / tcstrt | 0xC8 / 0xC9 / 0xAD | header 361-362; 374f |
| clflg / olflg / wrmego | 0x210 / 0xEE b2 / 0xEF b2 | 42a8-42b6, 41f9 |
| egosss / egocl1 | 0x2A4 / ROM 0x9A98 | 41ef-41f3 |
| chkair, qclol, qtpclol, hspflg, ldflg | 0x25 b6, 0xEE b3, 0x29 b2, 0xE7 b2, 0xE9 b1 | 4267-427c |
| hltmr / hltmr_off / ol_time | 0x14C (byte, 1/8 s) / 0x29 b0 / ROM 0x9AA0 (0x10 = 2 s) | header 138, 569; 422e, 4295-4298; listing 13734 |
| ppctr / pipnum | 0xB3 (byte) / ROM 0x9AD1 (4) | header 324; 286d-2875, 4270-4274; listing 13786 |
| cthigh / ctlow / cl_timers | ROM 0x9E5E / 0x9E5F / 0x9A8C | 374f-3785 |
| fn018 / startup_table | ROM 0x8C90 / 0x9C40 | 4582-458e |
| iscflg / vip / fmem | 0x157 / 0x2A / 0xC5 | header |
| warm_up / kam_error | 0x25 b1 / 0x28 b7 | 76bc; header 136 |

Since definition-workbench phase 4a these addresses are the GUFB ledger's `[phase]` section (`ledger-format.md` §4.17, capability `phase`), so the phase code reads them from the ledger, not from a Rust const; the text below is the 2026-11-19 design. `PhaseProfile::a9l()` is a const for now. It sits beside the `[plant]` profile planned in `ignition-edis.md` E4 (KAM range, I/O map), so `phase` becomes a field of that profile rather than a parallel structure. A9L's selection is the existing guard: `Image::a9l()` (`session.rs:731`) and `labels.a9l_bench`.

**After-start end (derived from calibration).** Find the smallest Atmr1 at which `Fn018` (pairs of bytes, x descending) gives a row index (y/16) whose 10 cells in `startup_table` are all zero. A9L gives 45 s. If none is all zero, report `None` and skip the AfterStart phase (strategies without such a table).

**Decision function** `phase::read(profile: Option<&PhaseProfile>, cpu: &Cpu, power: &ModulePower, plant: Option<&EngineSim>) -> PhaseReadout`, in this order:
1. `!power.module_on()` → **Unpowered** (any source).
2. No profile → fallback:
   - with an engine plant: KeyOn (RPM 0, starter off), Crank (starter engaged), **Running** (drawn in the last chip's slot as "Run"), Stalling (`state.stalled`);
   - region from throttle (<2 % closed, >90 % WOT);
   - `source = Plant`;
   - with no engine: KeyOn only, `source = PowerOnly`.
3. VIP b6 → **SelfTestKoeo**; b5 → **SelfTestKoer** (override).
4. Putmr < [tkyon2] → **PowerUp**.
5. Cranking = 1:
   - Rpmx4 = 0 → **Prime** if the pump bit is set **and Putmr < pump_timeout** (the power-up prime only). Otherwise **KeyOn**, with the pump badge lit if the pump bit is set. That covers the 1 s run-on after a stall (`restart.txt` t = 72.25: crank = 1, pump = 1, RPM 0) and the first PIPs of a crank before Rpmx4 is computed;
   - Rpmx4 > 0 → **ClearFlood** if **Wot (0x24 b0)** = 1, the bit Calc_Fuel tests at 4adc; else **Crank**.
6. Undsp = 1 → **Underspeed**.
7. Tslpip > [vpiptm] → **Stalling**. The strategy declares the stall at 0.8 s and returns to step 5.
8. Clflg ≠ 0 → **ClosedLoop**.
9. Atmr1 < after_start_end → **AfterStart**.
10. Wrmego = 0 (the Check_Timers band or the EGO switch count is unmet) → **WarmUp**, with the `ClosedLoopGate` listing what is unmet. Wrmego latches until power-off (FACT, `restart.txt`), so a warm engine never returns to WarmUp within a power cycle.
11. Otherwise → **OpenLoop**, with the reason taken from the first false item of Chkair (Air: the thermactor timer after a restart, or after a long closed-throttle decel per engine-sim §7.2 row 5), Qclol (LowLoad), Qtpclol (Throttle), Hltmr (HighLoad), Ldflg (Lugging), Hspflg (Limiter), Ppctr (Pips).

Region for steps 8-11: from APT.

Badges (not phases):
- FMEM bits;
- KAM ERROR;
- WARM-UP CYCLE COUNTED;
- **IGN LOS** from the EDIS/TFI plant model (`ignition.rs` `los`), which is distinct from the module's FMEM and from the hardware LOS in `06-diagnostics/technical-notes.md` §7.3;
- STARTER OVERRUN.

Warm-up is shown as a **checklist, not a countdown**. Show the band ("start 70 °F → needs Atmr1 ≥ 100 s"), each timer against its target, and the EGO switch count against its target. Only the timer row gets a "≈ N s" estimate. EGO switches and Chkair can hold it up indefinitely (FACT: the 20 °C run at warm-up rate 1).

### 3.3 `PhaseTracker` (core, `phase.rs`)

```rust
#[derive(Clone, Debug, Default)]
pub struct PhaseTracker {
    pub current: Option<StartPhase>,
    pub since: u64,                                          // state of the last change
    pub history: std::collections::VecDeque<(u64, StartPhase)>, // bounded 256
    next: u64,
}
impl PhaseTracker {
    pub const STRIDE: u64 = 5_000;     // 1 ms of emulated time
    #[inline] pub fn due(&self, now: u64) -> bool { now >= self.next }
    pub fn sample(&mut self, now: u64, r: &PhaseReadout);    // push on change
    pub fn since_state(&self, s: u64) -> impl Iterator<Item = &(u64, StartPhase)>;
}
```

- Sampling at 1 ms catches the 110 ms PowerUp and the 1 s Prime with 1 ms resolution.
- The cost is about 25 byte peeks per millisecond of emulated time, which is negligible against roughly 2,500 instructions per millisecond.
- It sits in the host loops next to `power.gate`, so session, UI and BenchHost share it.
- It is `Clone`, and lives in session `State` for snapshots.

### 3.4 Session (`emulator/src/session.rs`) and bench JSON (`emulator/bench/src/lib.rs`)

New commands (enum at `session.rs:230`; `name()` ~470; `to_value` ~300; `execute` at 775):

```rust
Command::Key { position: KeyPosition, hold_s: Option<f64>, hold: bool, until_running: bool, max_s: Option<f64> }
Command::Phase { history: bool }
```

| Request | Effect | Response |
|---|---|---|
| `{"cmd":"key","position":"off"}` | Key OFF. Time does not pass until `run` | `{position, module_on, starter, phase}` |
| `{"cmd":"key","position":"acc"}` / `"run"` | As named. RUN from OFF powers up on the next `run` | same |
| `{"cmd":"key","position":"start","hold_s":1.5}` | START that springs back to RUN 1.5 s of emulated time later (`Hold::Until`) | same |
| `{"cmd":"key","position":"start","hold":true}` | START held until the next `key` command (controllers, UI) | same |
| `{"cmd":"key","position":"start","until":"running","max_s":10}` | Runs the machine: START until `EngineMode::Run` or `max_s`, then RUN. Needs the engine plant | `{started, crank_s, time_s, phase, transitions:[{t,phase}]}`. Err on timeout, with the phase at that point |
| `{"cmd":"phase"}` / `{"cmd":"phase","history":true}` | Read-only | `PhaseReadout` as a map, including `source`, the `closed_loop` checklist, `prime_left_s` and `after_start_left_s`; with history, `transitions` since power-on |

Rules:
- `start` without `hold_s`, `hold` or `until` is an **error**: "START springs back; give hold_s, hold:true or until:running". This stops an LLM leaving the starter engaged by accident.
- START on plant `none` or `bench` is an error ("no starter: the plant is not the engine").
- `off`/`acc`/`run` work on any plant and any image. For an image without a KAM range the response carries `"kam":"unknown: all RAM is lost at power-off"`.
- `key_cycle` (`session.rs:952`) is kept with the same response and the same A9L-only KAM error. It is implemented with the shared `power::key_cycle` helper (§3.1): `key_off`, then Off → gate → Run → gate, then `after_power`.
- `reset` (`session.rs:929`) and `load` leave the key at RUN, powered.
- `engine.mode:"crank"` (`session.rs:1236`) keeps today's meaning (starter engaged until it fires).
- `engine_status` (`session.rs:1798`) gains `key`, `starter`, `module_on`, `rail_kpa` and `phase` (the phase name).
- `a9l_readings` (`session.rs:1548`) gains `pump`, `putmr_s`, `tslpip_s`, `atmr1`, `atmr2`, `tcstrt_f`, `apt`, `iscflg`, `egosss`, `wrmego`, `chkair` and `fmem`. `A9lReadings` (`engine.rs:1019`) gets the same fields.
- Command log and replay: `key` is state-changing and logged with all its fields. Spring return is a machine-state deadline, so a replay is identical.
- `Command::to_value` round-trips; extend the test at `bench/src/lib.rs:755`.
- Bench spec (`bench/src/lib.rs:101` area): add `CommandSpec`s for `key` and `phase` and parse them at line 469. Document both in `emulator/bench/README.md`.

### 3.5 Routines (`emulator/src/routine.rs`)

Parser, near `"key" if … "cycle"` at 382:

| Line | Action | Waits | needs_engine |
|---|---|---|---|
| `key off` / `key acc` / `key run` (also `key i`, `key ii`) | `Action::Key(pos, None)` | no | no |
| `key start for S` | `Action::Key(Start, Some(Hold::For(S)))`, then `Pending::Until(now+S)` | S | yes |
| `key start` | Crank until running, as `start` does (timeout `START_TIMEOUT_S`, abort on failure), then RUN | yes | yes |
| `key cycle` | unchanged | no | no |
| `expect phase NAME` / `wait until phase NAME [timeout S]` | new signal `phase` with `Cmp::Phase(StartPhase)` | — | no (strategy phase) |
| `expect phases A B C …` | the tracker's history since the routine started contains A, B, C in order (a subsequence) | no | no |

- New flags: `powered`, `fuel-pump`, `starter`.
- New numbers: `atmr1`, `rail` (kPa). Add them to `Signal::NAMES` at line 98 and to `value()` at 804.
- `module_only()` (130) includes `phase`, `fuel-pump` and `atmr1`.
- `RoutineHost` (`routine.rs:440`) gains:
  ```rust
  fn set_key(&mut self, pos: KeyPosition, hold: Option<Hold>) -> Result<(), String>;
  fn phase(&mut self) -> Option<PhaseReadout>;
  fn phase_history(&self) -> Vec<(f64, StartPhase)>;
  ```
- `RoutineRun::end` (`routine.rs:553`) releases a START the routine holds (`starter_held`, like `sti_held`).
- Existing `start` and `stop` keep their meaning. `stop` is engine-off with the key at RUN, which hot-restart and stall rely on. The docs say `key off` is the realistic stop.

New routines in `emulator/routines/`, added to `BUILTIN` at `routine.rs:50`:
- `key-start.routine`:
  ```
  key off
  wait 5
  key run
  wait 2
  expect phases power-up prime key-on
  key start
  expect running
  expect phases crank after-start
  ```
- `cold-start-key.routine`: the cold start (−7 °C, warm-up rate 10) driven by the key, ending in `wait until phase closed-loop timeout 180`.
- `flood-clear.routine`: crank at 100 % throttle, then `expect phase clear-flood` and `expect not running`.

### 3.6 UI (`emulator/ui/src`, gpui-kit 0.8.1, which links gpui-pre 0.3.10 per `emulator/Cargo.lock:2106-2150`)

**`machine.rs`**
- `Machine` (293) gains `power: ModulePower` and `phase: PhaseTracker`.
- `Machine::run` (625) uses the gated loop from §3.1. Breakpoints and trace apply only on `Gate::Execute`. An unpowered slot advances states and counts against `max_instructions` (not `stats.instructions`), so instruction-bounded calls return (§3.1).
- `Machine::key_cycle` (390) becomes Off/Run through `power`.
- New `pub fn set_key(&mut self, pos, hold) -> Result<(), String>`.
- `generation` (323) is bumped when `power.power_cycles` changes, so `EecApp::poll_routine` (`app.rs:514-524`) and `after_key_cycle` (431) rebase clocks as they do today.
- `after_swap` (398) stays for load and reset (`key_off` still applies, the key stays RUN).
- `impl RoutineHost for Machine` (730) gets `set_key`, `phase` and `phase_history`.

**`app.rs`**
- `pub(crate) fn set_key(&mut self, pos: KeyPosition, cx)`:
  - refused while `routine_running()` (468), with a banner;
  - starts the run loop (`start_run`, 372) when moving into RUN or START from paused, as `panels/engine.rs:121-125` does.
- `pub(crate) fn starter(&mut self, pressed: bool, cx)`: Start with `Hold::Held`, then Run on release.
- `pub(crate) fn key_step(&mut self, dir: i8, cx)`: OFF ↔ ACC ↔ RUN, never into START.

  These three are the only entry points for the widget, the keyboard and the gamepad (§3.9).
- Actions at line 23: add `KeyOff`, `KeyAcc`, `KeyRun`, `KeyNext`, `KeyPrev`. Hold-to-crank on the keyboard uses `on_key_down`/`on_key_up` on the root (gpui-pre 0.3.10 `elements/div.rs:520, 552`, FACT) for one key, e.g. `S`, and ignores key-repeat.

**New `ui/src/key_switch.rs`** (canvas, drawn the same way as `gauge.rs:40-157`)

```rust
pub struct KeySwitchView { pub position: KeyPosition, pub module_on: bool, pub starter: bool, pub locked: bool, pub size: f32 }
impl KeySwitchView { pub fn render<V: 'static>(self, cx: &mut Context<V>,
    on_select: impl Fn(&mut V, KeyPosition, &mut Window, &mut Context<V>) + 'static + Clone,
    on_start: impl Fn(&mut V, bool, &mut Window, &mut Context<V>) + 'static + Clone) -> Stateful<Div> }
```

- Drawing: a bezel of about 120 px with four labels: OFF at −60°, I at −20°, II at +20°, START at +60°, the last in amber with a spring arrow. The key barrel is rotated to the current position. A small "VPWR" lamp shows `module_on`.
- Clicking OFF, I or II calls `on_select`.
- The START sector:
  - `on_mouse_down(MouseButton::Left, …)` → `on_start(true)`;
  - `on_mouse_up` and **`on_mouse_up_out`** → `on_start(false)`;

  (FACT: gpui-pre 0.3.10 `elements/div.rs:126, 210, 283`, the `Interactivity` methods behind the fluent `InteractiveElement` calls; existing fluent use at `panels/disasm.rs:126`.)
- When `locked`, the widget is drawn dimmed with tooltip "a routine is driving the key".

**New `ui/src/phase_strip.rs`**
- Chips in a row: `Power-up → Prime → Crank → After-start → Warm-up (OL) → Closed loop`.
  - The current chip is lit.
  - Chips passed this power cycle show their duration from `PhaseTracker.history`, e.g. "Prime 1.00 s", "Crank 0.9 s". This is how the 110 ms Power-up stays visible at a 10 Hz refresh.
  - Phases not in the main line (KeyOn, Underspeed, Stalling, ClearFlood, OpenLoop, SelfTest) replace the nearest chip's text, in a distinct colour.
- After the chips: a region chip (CLOSED THROTTLE / IDLE when MPH < 1, PART, WOT) and the badges from §3.2.
- A detail line under the strip, for example:
  - "Pump priming 0.42 s left";
  - "After-start enrichment 12 s left (Atmr1 33 of 45)";
  - "Warm-up: start 70 °F → Atmr1 ≥ 100 (now 64) · EGO switches 0/1 · Chkair no";
  - "Clear flood: injectors off while cranking at WOT";
  - ISC mode, shown raw with its INFERENCE label.
- The source label is "A9L strategy RAM" or "plant estimate (no strategy profile)".

**`instruments.rs`**
- `Snap` (42) gains `key`, `module_on`, `starter`, `locked`, `phase: Option<PhaseReadout>` and `history: Vec<(f64, StartPhase)>`, copied in `snap()` (85). `EngineSnap` (58) is unchanged.
- In `render_dash` (223), insert an ignition row as the first child of the dashboard `v_flex`, before the tach/centre/speedo row at 295. It holds the key switch on the left and the phase strip filling the rest.
- Callbacks call `self.app.update(cx, |app, cx| app.set_key(...) / app.starter(...))`; `WeakEntity::update` is at gpui-pre `app/entity_map.rs:803`.
- The CRANKING lamp (252) becomes `phase ∈ {Crank, ClearFlood}`. Add a FUEL PUMP lamp driven by `pump_on`.
- `Instruments::new` (73): add `cx.observe_window_activation(window, |this, window, cx| if !window.is_window_active() { release START })` (FACT: gpui-pre 0.3.10 `app/context.rs:420`, `window.rs:2990`). A blur can no longer leave the starter engaged. The main window gets the same handler in `EecApp`.
- The refresh stays at 10 Hz (`REFRESH`, 22). The history provides precision.

**`panels/engine.rs`**
- Start (112) becomes "Start (key)": START with `Hold::Held`, released automatically when the engine runs, the same behaviour as `key start` with no `for`.
- Stop (131) stays as "Stall (fuel cut, key on)".
- A small OFF/I/II segmented control mirrors the key.

### 3.7 Edge rules

| Case | Rule |
|---|---|
| OFF → START directly (UI drag, API) | Allowed. The module powers up and the starter engages together. The strategy ignores PIPs for its first ≈ 50 ms (TKYON1), so that is correct behaviour |
| START released before it fires | Starter off, `ctl.mode = Off`, the engine spins down. The phase goes Crank → KeyOn after 0.8 s (strategy stall rule) |
| START held after it fires | Starter overruns: limited assist, `starter_overrun` badge after 1 s. Spring return in the UI happens on release only |
| Key OFF while running | Ignition dead, so no combustion and a coast-down. VPWR off, so the module is unpowered: LSO/HSO drop, the pump stops, and RAM outside KAM is cleared at the off edge (so no stale readings while off) |
| ACC | Module unpowered, as OFF. Only a future accessory load (radio, blower: battery drain) differs |
| Brown-out (VPWR < brownout_v) | Treated as a power-off. On recovery the module goes through power-up. The phase strip shows Unpowered with cause "brown-out 7.4 V" |
| Routine running | UI key locked; the session `key` command is allowed (the agent is the driver) |
| STI grounded + key II | KOEO runs. Phase SelfTestKoeo |

### 3.8 Determinism and snapshots

- `ModulePower`, `PhaseTracker`, `EngineSim` and `Cpu` are all `Clone` and live in session `State`.
- Spring return and brown-out are evaluated on machine states only.
- No wall-clock time enters.

### 3.9 Interfaces for the fault layer and the controller

**Fault layer.** Every power and start fault is an instance of the general fault layer, applied where the value is produced:
- VPWR open or intermittent (on `InputModel::vpwr()`, before `gate`);
- weak battery (`ocv`/`r_int`);
- ignition switch RUN contact intermittent (`KeyPosition::vpwr()` view);
- fuel-pump relay open or welded (the plant ignores or forces LSO b7);
- starter dead or slow (starter torque/speed);
- KAPWR lost (KAM cleared at power-on, so A9L sets `Kam_error` and code 15 class, `06-diagnostics/technical-notes.md:330`).

EDIS faults (SAW/SPOUT disconnected, coil open, VR lost) stay in `ignition.rs` and reach the strip only as the IGN LOS badge.

**Controller.** It calls only `EecApp::set_key`, `EecApp::starter(pressed)` and `EecApp::key_step(±1)`, the same three functions as the widget, under the same routine lock and start-the-run-loop rule. Remote agents use the session `key` command.

---

## 4. Tests

These are core unless marked; A9L tests skip cleanly without the ROM (`tests/common/mod.rs`). Expected numbers come from the probe runs (FACT) and leave room for timing jitter.

| ID | Test (file) | Proves |
|---|---|---|
| T1 | `power::tests::key_positions` (unit) | `vpwr`/`starter`/`accessory` truth table; parse/name round-trip including `i`/`ii`/`iii` |
| T2 | `power::tests::unpowered_time_advances_without_executing` (synthetic ROM) | With key OFF, `run 1 s` advances `cpu.states` by 5,000,000 and `periph.states` equally, `stats.instructions` is unchanged, a scheduled HSI edge changes the pin level but queues nothing in the HSI FIFO, and the watchdog does not expire. **Instruction-bounded runs return:** UI `Machine::step` and `Machine::run(u64::MAX, 1, …)` return at once while unpowered; session `run {instructions: 1000}` with key OFF returns an error rather than hanging |
| T3 | `power::tests::power_off_drops_outputs` | LSO = 0, BIDI = 0 and HSO pins low at the off edge |
| T4 | `tests/key_a9l.rs::key_run_primes_pump_for_the_strategys_time` | Key OFF → RUN at 20 °C: LSO b7 = 1 at +0.95 s and 0 by +1.10 s. The prime length equals `rom_word(0x50F6)`/1024 s. With `poke_cal 0x50F6 = 0x0800` the prime becomes 2.0 s |
| T5 | `key_acc_does_not_power_the_module` | From a warm closed-loop run, key ACC for 2 s: no instructions, pump never on, phase Unpowered, `readings()` = None, routine `expect closed-loop` reports "not available" (not a stale "set"), and Clflg (0x210) reads 0 immediately after the off edge |
| T6 | `start_cranks_only_while_held` | `key start for 0.15`, too short to fire: RUN afterwards, `EngineMode` ≠ Run, RPM falls to 0 within 2 s, vbat < 11 V during the hold |
| T7 | `start_until_running_hands_back_to_run` | Hot 85 °C, with the `mode_s` fix: starts in under 3 s; the key is RUN afterwards; strategy Cranking clears 0.6-1.2 s after the starter engages (probe `restart.txt`: 0.9 s) |
| T8 | `crank_needs_half_a_second_of_firing` (regression for the `mode_s` fix) | After a 2.5 s key-on wait, Crank → Run takes ≥ 0.5 s (today 0.2 s) |
| T9 | `key_off_coasts_and_keeps_kam` | Warm run, KAM 0x0700-0x07FF snapshot, key OFF: RPM > 0 at +0.1 s and 0 by +3 s; non-KAM RAM (e.g. 0x0210, 0xA1) is 0 straight after the off edge. After 10 s off and key RUN: KAM unchanged and Putmr restarts from 0. Legacy `key_cycle` in the same state still gives `(EngineMode::Off, rpm 0.0)` at once (`ui/src/machine.rs:1073-1075`) |
| T10 | `phase_follows_a9l_flags_through_a_hot_start` | 85 °C, key RUN, wait 2, key start until running, then 75 s. The history is the ordered subsequence PowerUp, Prime, KeyOn, Crank, AfterStart, WarmUp, ClosedLoop. PowerUp lasts 0.09-0.13 s and Prime 0.9-1.1 s. AfterStart ends at Atmr1 = 45. ClosedLoop comes at Atmr1 60-66 |
| T11 | `phase_follows_a9l_flags_through_a_cold_start` | −7 °C, warm-up rate 10: Crank → AfterStart → WarmUp (`ClosedLoopGate.band` = Cold, `atmr2_need` = 3) → ClosedLoop when Atmr2 ≥ 3 (probe: Atmr1 ≈ 68) |
| T12 | `mid_band_waits_for_atmr1_100` | 20 °C, warm-up rate 10: ClosedLoop not before Atmr1 = 100 (probe: exactly 100) |
| T13 | `clear_flood_at_wot_cranking` | Throttle 100 %, START held 1.5 s, `auto_start` irrelevant: phase ClearFlood, `Fuelpw1` (0x206) = 0, 0 injector pulses. Throttle closed: Crank, `Fuelpw1` > 0 |
| T14 | `stall_with_key_on_returns_to_key_on_and_stops_pump` | Phase Stalling within 0.1-0.8 s, then KeyOn. Pump off ≤ 1.1 s after the last PIP, and the phase never shows Prime during that run-on (Putmr is past the pump timeout). Restart: AfterStart again with `wrmego` still set and `chkair` clear. After Atmr1 = 45 the phase is **OpenLoop(Air)**, not WarmUp and not ClosedLoop, until Chkair returns (≈ 56 s hot) |
| T15 | `mil_bulb_check_at_key_on` (A9L) | **Verifies §1.1**: LSO b5 on at key-on and off after the first PIPs. If it fails, record the result in research rather than tuning the test |
| T16 | `region_from_apt` | Held 1500 RPM: throttle 0/5/30/100 % → ClosedThrottle/Part/Part/Wot (`apt.txt`) |
| T17 | `koeo_at_key_ii_shows_self_test` | STI grounded, key RUN: phase SelfTestKoeo, codes 11 as today (`tests/a9l_koeo.rs` pattern) |
| T18 | `no_profile_falls_back_to_plant` | Synthetic or non-A9L image with plant `none`: `source = PowerOnly` and phases Unpowered/KeyOn only. A9L image with the profile disabled and the engine plant: Crank/Running from the plant |
| T19 | `brownout_resets_the_module` | `brownout_v` = 11.0 (test-only) and a cold crank: Off{Brownout} event, then power-on, then PowerUp again |
| T20 | session (`tests/session_a9l.rs`) | `key` and `phase` parse/to_value round-trip; `start` without a hold is an error; `until:running` returns transitions; command-log replay of a key sequence gives identical `phase` output; a snapshot taken while OFF restores OFF; `key_cycle` response unchanged |
| T21 | routines (`tests/routines_a9l.rs`, `routine.rs` unit) | Parse `key off/acc/run/start for 2/start`, `expect phase closed-loop`, `expect phases a b c`; reject `key start for -1` and unknown phases. `key-start.routine` and `cold-start-key.routine` pass. All existing built-in routines pass unchanged |
| T22 | UI (`ui/src/machine.rs` tests) | `set_key(Start, Held)` then `set_key(Run)`: `generation` bumps once per power-on; unpowered slices still advance a routine's clock; `key_cycle` still works for A9L and errors for unknown KAM, as `machine.rs:1187` expects |
| T23 | regression | The whole existing suite (`engine_a9l.rs` uses `ctl.mode = Crank` directly) passes with key RUN by default. Only T8 changes start timing, so re-check the `started()` helper timings in `engine_a9l.rs:32-45` |

---

## 5. Open questions

1. **Default for an API `start` with no hold.** This design makes it an error. The alternatives are a 2 s default, or "until running". It is a usability choice for agents.
2. **Routine `stop`.** Should it become `key off`, which is realistic, or stay as "engine off with key on", which hot-restart and stall rely on today? This design keeps it, and adds `key off`.
3. **Brown-out threshold and behaviour** of the A9L module, and whether the 8061 resets cleanly or the watchdog trips. UNKNOWN. The 8 V default is unsourced.
4. **Fuel rail bleed-down time** after key-off. UNKNOWN; default 600 s. Is the rail model wanted in phase 1, or only once the fault layer needs "pump relay open"?
5. **Whether ACC drops during START** on the Fox Mustang column switch, and whether a clutch-pedal starter interlock should block START in gear. INFERENCE only.
6. **Iscflg meanings.** 0, 2 and negative values are INFERENCE or UNKNOWN. Trace the ISC mode selector around 5bde-5c6e before the UI names them.
7. **Hardware LOS** (watchdog multivibrator, `06-diagnostics/technical-notes.md` §7.3: fixed injector pulse width from PIP, pump on). Is it in scope as a "module dead" fault? It would be the only phase not readable from strategy RAM.
8. **Research doc fixes** to make outside this task, since the repo is read-only here:
   - `engine-sim-a9l.md` §1.5 `Ectcnt` 0x365 → 0x265;
   - §7.2 row 1 should add "Atmr2 ≥ [0x9A8E] (= 0)" for the mid band.
9. **Non-A9L KAM.** For images without a known KAM range, should `key off/on` clear all RAM (this design) or refuse, as `key_cycle` does today?
10. **Merge order with EDIS E1-E3**, which touches `run_mode`, `schedule_crank`, `physics` and `EngineConfig`. Land the power layer and phase module first, since they do not touch the engine. Land the `EngineSim` starter, battery and coast-down changes after E1.

---

## 6. What was built

Each item names the build plan decision it follows. Paths are relative to `emulator/`.

- **Core power layer, `src/power.rs`.**
  - `KeyPosition::{Off, Acc, On, Start}` (names `off`, `acc`/`i`, `on`/`run`/`ii`, `start`/`iii`; D24), `KeyCommand { position, release }`, `ModulePower` and `Supply`.
  - One slot helper, `power::slot`, runs every run loop: the session's `advance` and DCL stepper, `harness::run_seconds_powered`, `BenchHost::run` and the UI `Machine::run` (D10).
  - Unpowered time advances the machine states in quanta of 120 states (`UNPOWERED_QUANTUM`, D27) through `Cpu::idle` and `Periph::tick_unpowered`, with no instruction run and nothing done by the CART.
  - Off edge: RAM outside KAM is cleared, the outputs drop and the interrupt mask and pending registers clear. On edge: a power-up reset (D18).
  - START springs back through `Hold` (D16).
  - Brown-out below `BROWNOUT_V` = 8.0 V, evaluated only with a KAM range (D6, D9).
  - Timed runs end on anchored nominal ends, so one run and the same time in slices end on the same state (D28).
  - One apply point, `power::apply_key`, refuses START without a release and START with no engine to crank (D4, D1).
- **The plant follows the key, `src/engine.rs`** (D19, D3).
  - `EngineSim` takes the `Supply`. With the ignition off the mode is Off and the engine coasts down. A Start edge, or START held over a stopped engine, cranks it, and `firing` needs the ignition.
  - The starter helps below 500 RPM while START is held, and `starter_overrun` is set when START is held more than 1 s after Run.
  - The battery charges only with the ignition on. Otherwise the mode-based battery model is unchanged (D6).
  - The crank gate counts from the crank: `mode_s` is zeroed on entry to Crank from any source (D3). `tests/tfi_golden.rs`'s first `GOLDEN` was re-recorded for it, and the trace with the crank at t = 0 (T33) is pinned unchanged.
- **Phase readout, `src/phase.rs`.**
  - `PhaseProfile::from_ledger` builds the profile from the ledger's `[phase]` section: 31 roles (28 required and 3 optional since EDIS E4 S10, `ledger-format.md` §4.17) and the closed-loop `chain`, the ROM's tests in the ROM's own order (D2, `ledger-format.md` §4.17).
  - **The chain replaces §3.2 step 11.** The readout is ClosedLoop when the strategy's closed test holds. Otherwise it is WarmUp while the chain's warm-up item fails, and otherwise OpenLoop with the first failing item's reason, in ledger order. That reason is the one the ROM takes, and `open_reason` and the failing item's operands carry it.
  - `phase::read` follows design steps 1-10. No crank phase shows before the first PIP.
  - `PhaseTracker` samples every 5,000 states (1 ms) on an absolute grid, so every host sees the same history (D26).
  - Without a phase profile the phase is estimated from the engine plant or the module's power alone (`source` `plant` or `power`).
  - `A9lReadings` is unchanged (D15).
- **Session and bench** (`src/session.rs`, `bench/`).
  - The `key` command takes `hold_s`, `hold:true`, `release:"running"` or the blocking `until:"running"` (D1, D4). `until` on an engine that does not start answers `ok` with `started:false` and a `reason`.
  - The `phase` command takes `history`.
  - While unpowered, `run {instructions}` and the DCL commands that run the machine are refused, and `engine` refuses crank and run (D19, D20). A run bounded by instructions stops at a power-off edge with `"stopped":"unpowered"`.
  - `reset` keeps the key position, and `key_cycle` is refused while the key is Off or Acc (D21).
  - Snapshots and command-log replays carry power and phase. The protocol is in `bench/README.md` (`key`, `phase`).
- **Routines, `src/routine.rs`.**
  - New lines: `key off|acc|on`, `key start for S`, `key start` (until the engine runs), `expect phase NAME`, `wait until phase NAME [timeout S]` and `expect phases A B C`.
  - New signals: `phase`, `powered`, `fuel-pump`, `starter` and `atmr1`.
  - `start` aborts at once with the ignition off. `stop` keeps its meaning (D5).
  - New built-ins: `key-start`, `cold-start-key` and `flood-clear`.
  - `key off` and `key acc` need the key-cycle profile, as `key cycle` does.
  - Routine key changes are not logged (D22).
- **UI** (`ui/src`, following `ui-polish.md` §6, D24).
  - The key is a toolbar segmented control `Off | Acc | On | Start`. It also has Run menu items (Key off, Key acc, Key on, Crank (hold)) and a rotary key with a VPWR lamp at the left of the Vehicle header and of the dashboard's top row.
  - C is hold-to-crank, and `[` and `]` step the key (D25). A key-up, a pointer-up, a lost focus or a routine start lets the starter go.
  - The engine's Stop button is now Stall. `Machine::key_command` is the one logged apply point, never coalesced (D4).
  - Power edges do not bump `generation`, so a brown-out does not cancel a routine (D23). Gated on `Control::KeySwitch` (KeyCycle) and `Control::Start`.
  - The start-phase strip (`phase_strip.rs`) shows below the Vehicle header, in the dashboard's top row and as a status-bar segment. The ECU lamps are unchanged (D7).
  - Shots 47-51.
- **Open questions (§5), as decided.**
  - Q1, D1.
  - Q2, D5.
  - Q3 and Q4, D6: the fuel rail and the load-dependent battery are deferred to the faults build.
  - Q5, D8.
  - Q6, D11: closed by research, `a9l-tables-and-idle.md` §6.5.
  - Q7, D12: out of scope.
  - Q8, D13: `engine-sim-a9l.md` §7.2 is fixed and in the ROM's test order. §1.5's Ectcnt was fixed on 2026-11-21.
  - Q9, D9.
  - Q10, D14.
- **Built differently from the plan's text.**
  - The UI's run loop takes state budgets from the pacer, not seconds, so D28 has nothing to anchor there. T34 is exact because the UI log stamps each command with the state it was applied at.
  - In the UI, every run bounded by instructions stops with `StopReason::Unpowered` while the module is off, not only `step`.
  - The Prime phase reads about 0.89 s from key-on, not 1.00 s. The pump's 1 s counts from the on edge, and its first 0.11 s shows as Power-up.
  - The self-test phases are labelled `KOEO` and `KOER`. The rotary in the Vehicle header is 24 px and unlabelled; the dashboard's is labelled.
  - The UI methods are `starter_press`, `starter_let`, `crank`, `set_key` and `key_step`.
  - The routine signals `powered` and `starter` need the Engine vehicle. `expect phases` counts from the routine's start, back past any power cycle on the way.
  - The DCL commands `dcl_detach` and `dcl_frames` run nothing, so they are not refused while unpowered.
