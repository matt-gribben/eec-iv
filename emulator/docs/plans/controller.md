# Design: Xbox controller input for eec-ui (macOS first)

**Status:** C2 built, 2026-11-21 (branch `claude/tender-fermi-792c2y`); C0, C1 and C3-C5 not started. EDIS E1-E3, which this design waited on, merged 2026-11-19 (`f8a02eb`). Q1 is decided: the UI keeps `Machine`, with the shared `apply_engine_settings` and a UI log (§3.2). Evidence (run scripts, probe output) is in [`evidence/`](./evidence/).

What C2 built (FACT, tests named):
- `session::apply_engine_settings(e, cpu, s)` holds the checks and writes that `Session::engine_cmd` had. `engine_cmd` now calls it. It takes `cpu` as well as the engine, because `coil_open` is checked against the calibration's ignition. Every value is checked before any is written, so a refused command changes nothing (`tests/session_a9l.rs` `apply_engine_settings_refuses_what_the_engine_command_refuses`).
- `EngineSettings` gained `signature_pip`, `coolant` and `intake_air`, so every Vehicle-tab control can be sent as an engine command. Hot is coolant 90 °C and intake air 15 °C above ambient, applied after `temperature`. The bench parses, documents and round-trips all three (`bench/src/lib.rs` `every_engine_field_round_trips`, `bench/README.md`).
- `Machine::engine_command(s, Origin)` and `Machine::log` (`ui/src/machine.rs`). A refused command is shown as an error toast. Settings that name no control are not logged. The clock is emulated seconds since the ROM was loaded: resets and key cycles do not restart it, and a load starts a new log. Pad commands for the same fields within 100 ms of the first coalesce into the last one. The cap is the session's `MAX_LOG` (`engine_commands_apply_and_log`, `pad_commands_coalesce_and_the_log_is_capped`).
- Every UI engine write now goes through `engine_command(.., Origin::Ui)`: Start, Stop, the switches, gear, ignition, warm-up, Cold, Hot, the five sliders, the slider copy after `set_inputs`, and the hand-back when a routine lets go. The last two send only the controls whose value differs, so a copy that changes nothing logs nothing (`switches_and_hot_send_engine_commands`, `a_stopped_routine_gives_back_the_gear_and_the_dyno`).
- Not in C2: `Origin::Routine`. Routines still drive the engine through `RoutineHost::engine`, unlogged. Engine commands are logged, and so are key commands since the ignition-switch build (`Machine::key_command`, never coalesced); plant changes, resets, key cycles and STI are not, so the log cannot replay a whole session yet.

Scope: drive the engine simulator, the ignition key and starter, and UI navigation from an Xbox One or Series controller, through the same command path as the UI's own controls. Claims are labelled FACT (with file:line or source), INFERENCE or UNKNOWN. Paths are relative to `emulator/`.

---

## 0. Corrections to the task's premises (read these first)

1. **The UI has no command layer today.** FACT: nothing in `ui/src` uses `eec_emu::session` (grep for `session|Session` finds only doc comments, `ui/src/main.rs:14`, `ui/src/machine.rs:1`). The Engine tab writes `e.ctl.*` directly through `machine.engine_mut()`: Start at `ui/src/panels/engine.rs:120-122`, Stop at `:138-140`, gear at `:156-161`, the sliders at `ui/src/app.rs:184-194`. Nothing the UI does is logged or replayable. The `Command` and `EngineSettings` types and the command log live only in `src/session.rs` (`EngineSettings` at `:197-217`, `Session::execute` logging at `:775-792`, `engine_cmd` at `:1215-1267`). "Route controller input through the same commands as the UI" therefore first needs one apply point in the UI (§3.2). The fault and ignition-switch designs need the same apply point.
2. **The UI tick is 16 ms, not 50 Hz.** FACT: `TICK = 16 ms` (`ui/src/run_loop.rs:13`). The 50 Hz figure is the routine poll grid of emulated time (`ROUTINE_POLL_STATES = STATES_PER_SECOND / 50`, `ui/src/machine.rs`; it was `ROUTINE_SLICE` in `app.rs`). `tick()` returns early when the emulator is paused or has no ROM (`ui/src/app.rs:659-661`), after the slider copy at `:646-658`.
3. **There is no clutch control.** FACT: "The clutch is worked by the simulated driver" (`src/engine.rs:394-395`). The model is at `src/engine.rs:884-891`: it slips below about 900 RPM and engages otherwise. The UI shows `clutch NN %` as a readout only (`ui/src/panels/engine.rs:164`).
4. **There was no key-off or ignition-position state when this was written.** `EngineMode::{Off, Crank, Run}` (`src/engine.rs`), where `Off` means "key on, engine stopped: no PIP". The ignition-switch build (`ignition-switch.md`, branch `ignition-switch`) added the key: `KeyPosition::{Off, Acc, On, Start}` and one logged apply point, `Machine::key_command(KeyCommand, Origin)`. This design's intents (`KeyUp`, `KeyDown`, `KeyOff`, `Starter(bool)`) bind to it as C4 says (§4.4).

---

## 1. Backend options

| | **gilrs 0.11.2** | **sdl2 0.39.0 / sdl3 0.22.1** | **objc2-game-controller 0.3.2** | **hidapi 2.6.7** |
|---|---|---|---|---|
| Version / date | FACT: 0.11.2, gilrs-core 0.6.8, both 2026-05-30 (crates.io API) | FACT: sdl2 0.39.0 (2026-11-18), sdl3 0.22.1 (2026-11-09) | FACT: 0.3.2 (2025-10-04) | FACT: 2.6.7 (2026-08-27) |
| macOS backend | FACT: IOKit HID Manager on its own thread named "gilrs", which runs a `CFRunLoop` and sends events over `mpsc`. It matches GenericDesktop GamePad, Joystick and MultiAxisController, and maps Simulation-page axes to the triggers (gilrs-core `src/platform/macos/gamepad.rs`, docs.rs source). macOS: input and hot-plug yes, force feedback no (gilrs docs support table) | SDL's joystick layer (IOKit, HIDAPI and MFi/GameController drivers) | Apple GameController (`GCController`, `GCExtendedGamepad`) | Raw HID reports |
| Xbox pads on macOS | UNKNOWN. Nothing found confirms Xbox One/Series over Bluetooth or USB through gilrs on macOS; the gilrs issue tracker could not be read. INFERENCE: Bluetooth Xbox pads are HID gamepads, so they should match. Mappings come from SDL_GameControllerDB (gilrs docs) | INFERENCE: the best-tested path; SDL is what most games use | INFERENCE: Apple's first-party path. Supports Xbox Wireless over Bluetooth, and official wired Series pads through Apple's `XboxGamepad.dext`, which by one community report matches only four Microsoft product IDs (single source, gip-pad README) | You would have to parse the Bluetooth and USB report formats yourself |
| Background input | INFERENCE: IOHIDManager delivers input whether or not the app is frontmost, so we gate it on focus ourselves | Hint-controlled | FACT: `GCController.shouldMonitorBackgroundEvents` defaults to false from macOS 11.3, so input is held back while the app is not frontmost (Apple docs). It regressed in 15.4 and was fixed in 15.5 (Apple dev forums) | n/a |
| Threading | FACT: `Gilrs` is `Send`, not `Sync`. `next_event()` "will not block current thread and should be safe to call in async context"; `next_event_blocking(timeout)` also exists (docs.rs) | INFERENCE: SDL wants its event pump on the thread that initialised it. On macOS its MFi driver relies on the main run loop, which gpui owns. This is the main integration risk | GC notifications arrive on the main queue. gpui owns the main run loop, so INFERENCE: it works but needs objc blocks and `unsafe` | Blocking reads on your own thread |
| Dependencies | FACT: on macOS, `objc2-core-foundation 0.3`, `objc2-io-kit 0.3`, `uuid`, `vec_map`, `fnv`, `log` (crates.io deps). `objc2-core-foundation 0.3.2`, `uuid`, `fnv` and `log` are already in `Cargo.lock`; `objc2-io-kit` and `vec_map` would be new. No C library | A C library (`bundled` builds SDL with cmake, or brew SDL2) | objc2 family, pure Rust bindings, macOS/iOS only | The hidapi C library (vendored) |
| Licence | MIT/Apache-2.0 (docs.rs) | Crate MIT; SDL zlib | MIT/Apache-2.0 (INFERENCE: same as objc2) | MIT crate; library under BSD/GPL/HIDAPI choice |
| Windows / Linux | FACT: Windows uses WGI by default (`wgi` feature) or `xinput`; Linux/BSD uses evdev with `libudev-sys` and `inotify` (crates.io deps) | Yes | No (Apple only) | Yes, but raw reports |
| MSRV | FACT: 1.84 (CHANGELOG). Local rustc 1.98.1; the UI is edition 2024 (`ui/Cargo.toml`) | | | |

### Recommendation: gilrs 0.11.2, behind a cargo feature, with a backend-agnostic mapping layer

Reasons:
- It is pure Rust with no C toolchain, MIT/Apache-2.0 (the same as the codebase's dependency attitude), and adds two new crates to the lock.
- It is cross-platform with one API, and has a non-blocking `next_event()` built on an internal channel. That fits polling in the existing 16 ms tick without a thread of our own (§3.1).
- It uses SDL's mapping database, so Xbox button names (South/East/...) are normalised. `SDL_GAMECONTROLLERCONFIG` can patch a pad that maps wrong without a rebuild (FACT, `add_env_mappings`, default true).
- SDL's macOS main-run-loop requirements could conflict with gpui owning the main loop. hidapi would mean writing report parsers.

**C0 result (2026-11-19, FACT): gilrs 0.11.2 works with the user's Xbox controller on macOS** (one pad; transport and model not recorded). From a 30 s probe (`scratchpad padprobe`, gilrs `next_event` loop):
- The pad was not listed by `gamepads()` at start-up; it arrived as a `Connected` event a moment later. The backend must handle connection as an event (hot-plug), not only a start-up scan.
- Triggers arrive as `ButtonChanged(RightTrigger2 / LeftTrigger2, 0.0..1.0)` with intermediate values (0.20, 0.50, 0.70 seen), plus `ButtonPressed/Released` at the ends.
- Face buttons map correctly: A = `South`, B = `East`, X = `West`, Y = `North` (HID usages 1, 2, 4, 5). Bumpers are `LeftTrigger` / `RightTrigger` (usages 7, 8). Menu = `Start` (12), View = `Select` (11). Sticks are `LeftStickX/Y`, `RightStickX/Y` in -1..1.
- **The D-pad sends repeated `ButtonPressed` without a `Released` in between** (e.g. DPadRight pressed twice, DPadUp pressed while DPadRight was held). Edge detection must come from the pad's state (`Gamepad::is_pressed`) per tick, not from counting press events.
- The Guide button produced no event (INFERENCE: macOS keeps it).

Hedge: whether Xbox pads work through gilrs on macOS is UNKNOWN, so **step C0 of the plan is a hardware probe** (§7). If a transport fails, add a second backend in `ui/src/pad/gc.rs` on `objc2-game-controller`, behind the same `PadSource` trait. The mapping layer, config and tests do not change.

Two cargo features in `ui/Cargo.toml`:
```toml
[features]
default = ["gamepad"]
gamepad = ["dep:gilrs"]
[dependencies]
gilrs = { version = "=0.11.2", optional = true, default-features = false, features = ["wgi"] }
```
INFERENCE: whether `default-features = false` keeps anything needed on macOS is UNKNOWN; check it in C0. Pin with `=` as `gpui-kit` is pinned.

---

## 2. What the engine simulator can be driven with (what the controller can map to)

FACT, from `EngineControls` (`src/engine.rs:382-405`) and the Engine tab (`ui/src/panels/engine.rs`):

| Control | Type / range | UI today | Session command field |
|---|---|---|---|
| mode | `Off` / `Crank` / `Run` (`:311-321`) | Start → `Crank` (`engine.rs:121`), Stop → `Off` (`:139`) | `EngineSettings.mode` |
| throttle | 0-1 in the sim; 0-100 % in the command (`Control::Throttle`, `src/engine.rs:361`) | slider, step 1 (`app.rs:198`) | `throttle` (percent) |
| brake | 0-1 / 0-100 % | slider, step 1 (`app.rs:200`); disabled with hold (`panels/engine.rs:168`) | `brake` |
| gear | 0 = N, 1-5 | ButtonGroup, disabled with hold (`panels/engine.rs:150-161`) | `gear` (`session.rs:1233-1235` checks ≤5) |
| hold_rpm, rpm, mph | dyno | switch and sliders (`panels/engine.rs:105-106, 170-171`) | `hold`, `rpm`, `mph` |
| ambient, warmup_rate, temperature | | slider, rate buttons, Cold/Hot | `ambient`, `warmup_rate`, `temperature` |
| signature_pip, auto_start | bool | switch / none | not in `EngineSettings` |
| **clutch** | **none**: state only (`EngineState.clutch`, `src/engine.rs:460`); the driver model works it | readout | none |

So the controller can map throttle, brake, gear, start/stop (later key/starter), and optionally hold and RPM. A driver-operated clutch would need a new `EngineControls.clutch_pedal: Option<f64>` that overrides the automatic driver at `src/engine.rs:884-891`. Proposed as future work, not in this plan (open question Q6).

---

## 3. Integration with eec-ui (gpui-kit 0.8.1)

### 3.1 Polling: drain gilrs in `tick()`, no thread of our own

- FACT: gilrs on macOS already runs IOKit on its own `CFRunLoop` thread and hands events over `mpsc` (gilrs-core `macos/gamepad.rs`); `next_event()` is a `try_recv`. Adding our own thread or `background_executor` task would put a second channel on top of a channel.
- Put the drain **at the top of `EecApp::tick`** (`ui/src/app.rs:638`), **before** the `if !self.running || !self.has_rom() { return; }` at `:659`. Then the key, the starter and the pedals work while the emulator is paused. The starter calls `start_run()` as the Start button does (`panels/engine.rs:124-126`).
- Latency is at most one tick (16 ms) plus gilrs's own: fine for pedals.
- The Instruments window refreshes every 100 ms (`instruments.rs:22`) and reads `EecApp` (`instruments.rs:84-90`), so it sees controller changes with no extra wiring.
- `Gilrs::new()` is done once in `EecApp::new` (`app.rs:148`). On `Err` (for example no HID access), set `PadStatus::Unavailable(msg)` and carry on; the controller is optional.
- Use `GilrsBuilder::new().with_default_filters(true)`. Its `deadzone` filter applies to sticks. The triggers arrive as `ButtonChanged(Button::LeftTrigger2|RightTrigger2, f32 0..1, _)` (FACT, `ev::EventType` docs), and our own dead zone and curve apply to them (§4.3).
- The backend converts events into a plain `PadState` snapshot. The mapper only ever sees `PadState`, never gilrs types.

```rust
// ui/src/pad/mod.rs  (cfg(feature = "gamepad") for the gilrs part)
pub trait PadSource {
    /// Drains pending events; returns the active pad's state and connection changes.
    fn poll(&mut self) -> PadPoll;
}
pub struct PadPoll { pub state: PadState, pub status: PadStatus }
pub enum PadStatus { Unavailable(String), NoPad, Connected { name: String, vid_pid: Option<(u16, u16)> } }
pub struct GilrsSource { g: gilrs::Gilrs, active: Option<gilrs::GamepadId>, state: PadState }
```
Active pad rule: the first connected; switch to whichever pad last pressed a button. On `Disconnected` of the active pad, the state goes to `PadState::default()` with `connected: false`, and the mapper emits releases (§4.4).

### 3.2 One apply point for engine commands (shared with the fault and ignition designs)

Today the UI mutates `EngineSim` directly in about a dozen places: the Start, Stop, gear, hold, signature-PIP, warm-up, Cold and Hot listeners in `panels/engine.rs`, the five engine slider subscriptions (`app.rs:184-194`), and the slider copy in `tick()` (`app.rs:646-658`). Proposal:

1. **Core**: lift the body of `Session::engine_cmd` (`src/session.rs:1219-1265`, range checks plus field writes) into a free function, so the UI and the session share the validation and semantics:
   ```rust
   // src/session.rs (or src/engine.rs)
   pub fn apply_engine_settings(e: &mut EngineSim, s: &EngineSettings) -> Result<(), String>
   ```
   `Session::engine_cmd` becomes `apply_engine_settings(e, &s)?; Ok(engine_status(e))`. That is a pure refactor and the existing session tests cover it.
2. **UI**: `Machine` gains
   ```rust
   // ui/src/machine.rs
   pub enum Origin { Ui, Pad, Routine }
   pub struct LoggedCommand { pub t_s: f64, pub origin: Origin, pub cmd: eec_emu::session::Value }
   pub fn engine_command(&mut self, s: EngineSettings, origin: Origin) -> Result<(), String>
   pub log: Vec<LoggedCommand>   // capped like session MAX_LOG (100 000, src/session.rs:545)
   ```
   It applies the settings through `apply_engine_settings` and records `Command::Engine(s).to_value()` (`session.rs:313`, `:355-375`) with the emulated time. The time lets a later exporter write `run {seconds}` between commands, so a bench replay reproduces the timing. The session log has no timestamps (FACT, `session.rs:775-792`).
3. Move the Engine tab's listeners and slider subscriptions onto `engine_command(.., Origin::Ui)`. The controller uses `Origin::Pad`. Key and starter commands go through `Machine::key_command(.., Origin::Pad)` (built by ignition-switch). Fault commands go through the same `Machine` method family, names UNKNOWN until the fault layer is built.
4. **Log flood control** (FACT: analogue values at 60 Hz would fill 100 000 entries in about 28 minutes): the mapper emits only changes after quantising to the slider step (1 %). The `Machine` log also coalesces consecutive `Origin::Pad` engine commands for the same field within 100 ms into the last one. Both are unit tested.

### 3.3 Keeping the sliders honest

- FACT: `sync_engine_sliders` runs only while a routine runs (`app.rs:679`). FACT: `engine_from_sliders_pending` copies slider positions back into the engine on the next tick after any `set_inputs` (`app.rs:113-116, 562-566, 646-659`). If the controller sets throttle without moving the slider, a plant change would silently revert it to the slider's value.
- Fix: call `sync_engine_sliders` after any tick that applied pad intents. A `pad_dirty` flag avoids doing it every tick.
- FACT: `SliderState::set_value` only stores, repositions the thumb and notifies. It does **not** emit `SliderEvent` (`gpui-base-0.8.1/src/slider.rs:273-282`), so syncing creates no feedback loop.
- Last writer wins. The mapper emits an axis only when its quantised value changes, so dragging the UI slider with the pad at rest is not overridden until the trigger moves.

### 3.4 Routines

FACT: while a routine runs, the Engine sliders are disabled and follow the routine (`panels/engine.rs:67-71`, `app.rs:664-680`). `cancel_routine` leaves "the vehicle as it is" (`app.rs:503-512`, `src/routine.rs:541-561`).

Rule (default `routine = ignore`):
- While `routine_running()`, drop `Throttle`, `Brake`, gear, key and starter intents. Navigation (tabs, run/pause) and `StopRoutine` still work.
- When the routine ends, clear the mapper's `last_sent`. The next trigger movement then takes over, and a resting trigger does not snap the routine's last throttle to 0.
- Optional `routine = takeover`: pressing past 10 % on either trigger, or pressing gear, key or starter, calls `cancel_routine("taken over by the controller")` and then applies. This is in the config, and is off by default.

### 3.5 Focus

INFERENCE: IOHIDManager input arrives even when eec-ui is in the background, so a pad left on a desk with a resting thumb could drive the sim while the user is in another app. Default `focus = app`: apply pad intents only when the main window or the Instruments window is active. FACT: `Window::is_window_active()` exists in gpui-pre 0.3.10 (`src/window.rs:2990`), which gpui-kit 0.8.1 uses (FACT, `Cargo.lock`). Check it with `self.instruments` (`app.rs:136`) via `AnyWindowHandle::update`. Config `focus = always` turns the gate off. While the gate is closed, starter and throttle releases still go through (§4.4), so leaving the app never leaves the starter engaged.

### 3.6 Status indicator

- A status-line item in `render_status` (`ui/src/panels/toolbar.rs:181-218`): "Pad: Xbox Wireless Controller", "Pad: none" or "Pad: unavailable (reason)", with a tooltip of the active bindings, plus live throttle and brake bars at 2 px height.
- On the Instruments dashboard (`instruments.rs:245-255`), a `PAD` lamp beside DYNO, using the existing `lamp()` helper, lit when connected and focus-gated in.
- Toast via the existing `Notification` path (used in `toast_new_resets`, `app.rs:716`) on connect and disconnect.

---

## 4. Mapping

### 4.1 Default Xbox layout (gilrs button names in brackets)

| Input | Drive mode | Notes |
|---|---|---|
| RT [RightTrigger2], analogue | Throttle 0-100 % | dead zone 4 %, top saturation 2 %, curve γ = 1.6 (fine control near idle) |
| LT [LeftTrigger2], analogue | Brake 0-100 % | dead zone 4 %, γ = 1.0. Ignored with hold on, as the UI disables the brake slider |
| A [South], hold | Starter (`Starter(true)` on press, `Starter(false)` on release) | key position III, spring-return. Only effective at II; at OFF/I it shows "turn the key to II" unless `starter_turns_key = true` |
| B [East] | Key step up: OFF → I → II | |
| X [West] | Key step down: II → I → OFF | |
| Y [North] | Key OFF from any position (and starter released) | |
| LB / RB [LeftTrigger / RightTrigger] | Gear down / up, clamped N…5 | ignored with hold on, as the UI ButtonGroup is disabled then (`panels/engine.rs:156`) |
| D-pad Left / Right | Instruments tab previous / next (Dashboard, Tables, Curves; `instruments.rs:176-178`) | opens the Instruments window if closed |
| D-pad Up | Run the selected routine | same as the Routines tab's Run |
| D-pad Down | Stop the routine | `cancel_routine("stopped from the controller")` |
| Menu [Start] | Run / pause the emulator | same as Space (`main.rs:46`) |
| View [Select] | Toggle the fault quick menu | §4.2 |
| L3 [LeftThumb] | Toggle Hold RPM (dyno) | |
| Right stick Y | With hold on: dyno RPM, rate-controlled (±1500 RPM/s at full deflection) | unbound when hold is off |
| Guide [Mode] | **unbound** | INFERENCE: recent macOS takes the Xbox button for its own use (Launchpad/Game Center); do not depend on it |
| Clutch | not mappable: the sim has none (§2) | future: left stick Y down = clutch pedal |

### 4.2 Fault quick menu mode

View toggles `PadMode::FaultMenu`. An overlay on the dashboard lists the fault layer's presets (sibling design; list UNKNOWN). D-pad Up/Down move, A toggles the selected fault on or off, B or View closes. In this mode A, B, X and Y are captured by the menu. RT, LT and Y-as-key-off are **not** captured, so you can still lift off and switch off. Applying a fault goes through the fault layer's command, logged with `Origin::Pad`.

### 4.3 Axis shaping

```
shape(x) = 0                                      if x <= dz
         = 1                                      if x >= 1 - sat
         = ((x - dz) / (1 - dz - sat)) ^ gamma    otherwise
percent  = round(shape(x) * 100)                  (1 % = slider step, app.rs:198-200)
```
Emit when `percent != last_sent`, with ±0.5 % hysteresis around the last sent value, so a value at a rounding boundary doesn't toggle each tick. Config can add `invert` per axis.

### 4.4 Types: `ui/src/controller.rs`, free of GPUI and gilrs, like `routines.rs`

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PadButton { South, East, West, North, LeftBumper, RightBumper, View, Menu, Guide,
                     LeftThumb, RightThumb, DpadUp, DpadDown, DpadLeft, DpadRight }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadAxis { LeftTrigger, RightTrigger, LeftX, LeftY, RightX, RightY }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadState { pub connected: bool, pub buttons: u16 /* bit per PadButton */, pub axes: [f32; 6] }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisShape { pub dead: f32, pub sat: f32, pub gamma: f32, pub invert: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Analog { Throttle, Brake, DynoRpmRate }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { Starter, KeyUp, KeyDown, KeyOff, GearUp, GearDown, ToggleHold,
                  RunPause, RunRoutine, StopRoutine, TabPrev, TabNext, FaultMenu }

#[derive(Clone, Debug, PartialEq)]
pub struct Mapping { pub axes: Vec<(PadAxis, Analog, AxisShape)>, pub buttons: Vec<(PadButton, Action)>,
                     pub routine: RoutinePolicy, pub focus: FocusPolicy, pub starter_turns_key: bool }
pub enum RoutinePolicy { Ignore, Takeover }
pub enum FocusPolicy { App, Always }

/// What the app tells the mapper each tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct MapCtx { pub routine_running: bool, pub engine: bool, pub hold: bool, pub gear: u8, pub focused: bool, pub dt_s: f64 }

#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    Engine(eec_emu::session::EngineSettings),   // throttle/brake/gear/hold/rpm, merged per tick
    Starter(bool), KeyUp, KeyDown, KeyOff,      // bound to Machine::key_command (C4)
    RunPause, RunRoutine, StopRoutine, CancelRoutine(&'static str),
    InstrumentsTab(i8), FaultMenu(MenuInput),
}
pub enum MenuInput { Toggle, Up, Down, Select, Close }

pub struct Mapper { map: Mapping, prev: PadState, last_sent: [Option<i32>; 3], mode: PadMode, rpm_acc: f64 }
pub enum PadMode { Drive, FaultMenu }

impl Mapper {
    /// Pure: (previous state, new state, context) -> intents. No I/O, no clock.
    pub fn update(&mut self, s: &PadState, ctx: &MapCtx) -> Vec<Intent>;
    /// The routine ended or the user moved a slider: forget what was last sent.
    pub fn resync(&mut self);
}
pub fn shape(x: f32, s: &AxisShape) -> f32;
pub fn pressed(prev: &PadState, now: &PadState) -> u16;   // now & !prev
pub fn released(prev: &PadState, now: &PadState) -> u16;  // prev & !now
```

Safety rules inside `update`:
- When `connected` goes false, emit `Starter(false)` and `Engine{throttle: 0}`. Brake: config, default 0.
- When `focused` goes false, emit the same releases once, then nothing until focus returns.
- The starter is level-based: if A is held when focus returns, `Starter(true)` goes out again.
- Gear intents are dropped when `ctx.hold`. With `RoutinePolicy::Ignore`, everything except navigation and StopRoutine is dropped while `ctx.routine_running`.

The app turns intents into calls: `Intent::Engine(s)` → `machine.engine_command(s, Origin::Pad)`; `RunPause` → `toggle_run()` (`app.rs:389`); `RunRoutine` → `run_routine(cx)` (`app.rs:474`); `StopRoutine` → `cancel_routine(..)` (`app.rs:503`); `InstrumentsTab` → `open_instruments` (`app.rs:439`) plus a new `Instruments::step_tab(i8)`. The key intents (C4) go to `machine.key_command(KeyCommand { position, release }, Origin::Pad)`:
- `Starter(true)` → `{ Start, Release::Held }`, and `Starter(false)` → `{ On, Release::None }` only while the pad's own press still holds the key at Start. This is the level starter the UI's `key_switch::Starter` gives the pointer and the C key. Its `Press` (`Pointer`, `Key`) gains a pad variant, so a pad release never lets go a press it did not make. Losing focus and a disconnect let it go too;
- `KeyUp`/`KeyDown` → the next position from `key_switch::step(position, ±1)` along Off, Acc, On (never into Start), with `Release::None`;
- `KeyOff` → `{ Off, Release::None }`, after letting the starter go.

Off and Acc are refused without the key-cycle profile (`Control::KeySwitch`), and Start without the engine plant (`Control::Start`), as for the UI's controls.

### 4.5 Configurable mapping

- File: `controller.conf` in the app data folder, beside `routines/`. On macOS that is `~/Library/Application Support/eec-emu/controller.conf`, and `$XDG_DATA_HOME/eec-emu/` elsewhere. Refactor `routines::user_dir()` (`ui/src/routines.rs:41-52`) into `data_dir()` plus `routines_dir()`. FACT: `EEC_ROUTINES_DIR` overrides only the routines folder (`:42-44`). Add `EEC_CONTROLLER_CONF` for tests.
- Format: line-oriented like the routine DSL, so no serde dependency. `#` starts a comment, and unknown keys are errors with line numbers (as `routine::ParseError`, `src/routine.rs:224`):
  ```
  # eec-emu controller mapping
  axis right_trigger throttle dead 0.04 sat 0.02 curve 1.6
  axis left_trigger  brake    dead 0.04 curve 1.0
  axis right_y       dyno_rpm dead 0.15 invert
  button a      starter
  button b      key_up
  button x      key_down
  button y      key_off
  button lb     gear_down
  button rb     gear_up
  button dpad_left  tab_prev
  button dpad_right tab_next
  button dpad_up    run_routine
  button dpad_down  stop_routine
  button menu   run_pause
  button view   fault_menu
  button l3     toggle_hold
  routine ignore        # or: takeover
  focus app             # or: always
  starter_turns_key no
  ```
- Missing file: built-in default (the text above, embedded as a `const`). A parse error shows a banner and uses the default. Add a "Write default mapping" button on the Engine tab, plus "Reload", so no watcher is needed.

---

## 5. Windows and Linux notes

- **Windows**: gilrs uses WGI by default (`wgi`), or XInput (`xinput` feature). Xbox pads are first-class there. UNKNOWN: whether WGI holds back input when the window is unfocused; our focus gate makes it moot. Triggers on XInput are separate axes, so gilrs maps them to `LeftTrigger2/RightTrigger2` with a value (INFERENCE from its unified mapping).
- **Linux**: evdev and udev. FACT: it needs `libudev-sys` (build needs libudev headers). The user must be able to read `/dev/input/event*`, through the `input` group or the uaccess udev rule. USB Xbox pads use the kernel `xpad` driver. Bluetooth Series pads use `hid-microsoft` or `xpadneo` (INFERENCE). Without the `gamepad` feature the UI builds unchanged.
- The workspace root stays GPUI- and gilrs-free (FACT: `default-members = [".", "bench"]`, `Cargo.toml` workspace section). gilrs lives only in `ui/`.

---

## 6. Tests (no hardware)

All of these go in `ui/src/controller.rs` `#[cfg(test)]` (pure), apart from the last three.

Shaping and quantising
1. `shape` returns 0 for x ≤ dead zone, 1 for x ≥ 1 − sat, is monotonic, and gives `shape(dz + ε) ≈ 0` (no jump at the dead-zone edge).
2. γ = 1.6 gives less than linear at 25 % travel; γ = 1.0 is linear after rescaling; `invert` mirrors.
3. Quantising to 1 % with hysteresis: a value oscillating ±0.3 % around 37.5 % emits once, not every tick.

Edge detection and buttons
4. `pressed`/`released` bit maths for single, multiple and simultaneous edges.
5. A held for 10 ticks emits `Starter(true)` once and `Starter(false)` once, on release.
6. B pressed twice emits `KeyUp` twice; holding B emits once (no auto-repeat).
7. RB at gear 5 emits nothing (clamped); LB at N emits nothing; gear intents are dropped when `ctx.hold`.

Analogue emission
8. A trigger at rest emits nothing (so it does not override a UI slider); moving it emits `Engine{throttle: Some(p)}`.
9. Throttle and brake changing in the same tick merge into one `EngineSettings`.
10. After `resync()`, a trigger at rest still emits nothing, and the first movement emits.

Safety
11. Disconnect while A and RT are held emits `Starter(false)` and `throttle 0`.
12. `focused` true → false emits the releases once; while unfocused, nothing; on refocus with A still held, `Starter(true)` again.
13. Routine running with `Ignore`: throttle, gear, key and starter are dropped; StopRoutine and tabs go through. With `Takeover`: RT past 10 % emits `CancelRoutine` before `Engine{throttle}`.

Modes
14. View toggles FaultMenu. In the menu, A emits `FaultMenu(Select)` not `Starter`, and RT still emits throttle. View again returns to Drive.

Config
15. The default config text round-trips to `Mapping::default()`.
16. Errors carry line numbers: an unknown button name, an unknown action, a dead zone outside [0, 0.5], two bindings for the same axis target.
17. `data_dir()` and `routines_dir()` keep `EEC_ROUTINES_DIR` behaviour (an extension of the existing `routines.rs` tests).

Integration (core and UI, no hardware)
18. `src/session.rs`: `apply_engine_settings` refuses the same out-of-range values `engine_cmd` did. The existing session tests pass unchanged after the refactor.
19. `ui/src/machine.rs`: `engine_command(.., Origin::Pad)` applies the settings and logs one entry. 50 pad throttle commands within 100 ms coalesce to one log entry. The log is capped.
20. A `FakeSource: PadSource` test that scripts `PadState` frames through `Mapper` + `Machine` (no GPUI): RT 0→100 % over 1 s of emulated time moves `e.ctl.throttle` to 1.0, and a disconnect returns it to 0.

Manual (step C0): the gilrs `ev` example with an Xbox Series pad over Bluetooth and over USB-C, and an Xbox One S over Bluetooth. Record the names, VID/PID, whether `LeftTrigger2/RightTrigger2` arrive as `ButtonChanged` with a 0-1 value, the D-pad, and View/Menu/Guide behaviour.

---

## 7. Plan

| Step | Content | Done when |
|---|---|---|
| C0 | Hardware probe: the gilrs example on macOS with the real pads over both transports | trigger values and buttons recorded; go/no-go for gilrs, else the objc2-game-controller backend |
| C1 | `ui/src/controller.rs`: types, `shape`, `Mapper::update`, config parser and default text | tests 1-17 pass; no gilrs, no GPUI |
| C2 | Core `apply_engine_settings` refactor; `Machine::engine_command` and the UI command log; Engine tab listeners moved onto it | tests 18-19 pass; the UI behaves as before |
| C3 | `pad/` backend (feature `gamepad`), drain in `tick()` before the early return, slider sync, focus gate, status item, PAD lamp, toasts | test 20 passes; manual drive with RT/LT/LB/RB/Menu |
| C4 | Ignition intents bound to `Machine::key_command(.., Origin::Pad)` (§4.4): the starter as a level (`Release::Held`, then On), the key steps along Off, Acc, On | key-command entries with `Origin::Pad` in the log; a press and release are two entries; a blur or disconnect lets the starter go |
| C5 | Fault quick menu bound to the fault layer's presets | waits on that design |

---

## 8. Open questions

- Q1. **Does the UI move onto `Session` wholesale** (one command layer for UI, bench and pad), or keep `Machine` with a shared `apply_engine_settings` plus a UI log, as proposed here? The fault and ignition designs need the same answer.
- Q2. **Ignition commands**: answered by the ignition-switch build. The positions are `Off`, `Acc`, `On` and `Start` (`KeyPosition`), and the starter is a level: START held (`Release::Held`) until let go, back to On. The UI lets it go on key-up, pointer-up, blur and routine start.
- Q3. **Xbox on macOS through gilrs** (UNKNOWN until C0): Bluetooth vs USB, Xbox One S vs Series, and the macOS version. Is a GameController-framework backend wanted anyway, to cover pads Apple's driver claims?
- Q4. Should the pad work **while eec-ui is in the background** (focus `always`) by default? This design says no.
- Q5. Routine policy default: `ignore` (proposed) or `takeover`?
- Q6. **Clutch**: add a pedal override to `EngineControls` (left stick Y), or keep the simulated driver? It changes NDS behaviour (`src/engine.rs:966-967`).
- Q7. Rumble (stall, rev limiter, fault applied) is out of scope: gilrs has no force feedback on macOS (FACT, gilrs support table).
- Q8. Should the pad log export as bench JSON lines (`Command::to_value` plus `run` gaps), so an LLM can replay a human drive through eec-bench?

## Sources
- gilrs docs (platform table, filters, `Gilrs` Send, `EventType`, `ButtonData`): https://docs.rs/gilrs/latest/gilrs/
- gilrs-core macOS backend source: https://docs.rs/crate/gilrs-core/latest/source/src/platform/macos/gamepad.rs
- gilrs CHANGELOG (MSRV 1.84): https://docs.rs/crate/gilrs/latest/source/CHANGELOG.md
- crates.io API for versions and dependencies (gilrs, gilrs-core, sdl2, sdl3, objc2-game-controller, hidapi)
- Apple `GCController.shouldMonitorBackgroundEvents`: https://developer.apple.com/tutorials/data/documentation/gamecontroller/gccontroller/shouldmonitorbackgroundevents.md ; 15.4 regression thread: https://developer.apple.com/forums/thread/780929
- Wired GIP pads on macOS and Apple's `XboxGamepad.dext` (community, single source): https://github.com/patodois/gip-pad ; SDL issue on Apple's driver exposing HID: https://github.com/libsdl-org/SDL/issues/16720
