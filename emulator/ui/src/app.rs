//! The window's view: owns the [`Machine`] on the main thread, drives it from a 16 ms timer task
//! and lays the panels out. Panels live in `panels/`, the HSI controls in `hsi_inputs.rs`.

use crate::controls::{self, HeldControls, UserEngine};
use crate::hsi_inputs;
use crate::key_switch::{self, Let, Press, Starter};
use crate::machine::{Inputs, RunOutcome};
use crate::routines::{self, Library};
use crate::labels::{self, Labels};
use crate::listing::Listing;
use crate::machine::{Command, LampAnchor, Machine, Origin, Rom, StopReason};
use crate::run_loop::{FRAME_BUDGET, Pacer, Speed, SpeedMeter, TICK};
use crate::theme;
use crate::settings::{self, Settings};
use gpui_kit::component::resizable::{ResizableState, resizable_panel, v_resizable};
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};
use eec_emu::routine::{self as routine_core, RoutineRun, RunStatus};
use eec_emu::periph::STATES_PER_SECOND;
use eec_emu::power::{KeyCommand, KeyPosition, Release};
use eec_emu::session::{DEFAULT_START_MAX_S, EngineSettings};

actions!(eec_ui, [RunPause, StepOnce, ResetMachine, KeyCycle, OpenRom, OpenInstruments, OpenHex, OpenAuthoring, OpenProgram, CompareWith, ToggleBreakpoint, Quit]);
// The ignition key: its positions, a step either way, the starter held while C is down, and a
// crank until the engine runs (the Run menu's, which cannot be held).
actions!(eec_ui, [KeyOff, KeyAcc, KeyOn, KeyNext, KeyPrev, StarterPress, CrankHold]);
// The selection keys of the lists (Tables, Curves, Routines).
actions!(eec_ui, [ListPrev, ListNext, ListFirst, ListLast]);
// The menu bar's commands (`menus.rs`).
actions!(eec_ui, [
    CloseWindow, Minimize, Zoom, SpeedX1, SpeedX10, SpeedMax, BreakOnBreakpoints, BreakOnIllegal, BreakOnWatchdog, ToggleTrace,
    ShowMemory, ShowHsoLog, ShowTrace, ShowVehicle, ShowRoutines, ShowState, ShowInputs, ShowCodes, GoToAddress, ThemeModern,
    ThemeRetro, UnitsImperial, UnitsMetric, UnitsUk, Blur, ToggleCoverage,
]);

/// The key context of a focusable list (Tables, Curves, Routines).
pub const LIST_CONTEXT: &str = "EecList";

/// The app's key bindings.
pub fn key_bindings() -> Vec<KeyBinding> {
    vec![
        // Single-key shortcuts must not fire while an Input has focus (they would swallow typing).
        KeyBinding::new("space", RunPause, Some("EecUi && !Input")),
        // Tooltips show an action's last binding and menus its first, so F10 comes both before
        // and after S: both show F10.
        KeyBinding::new("f10", StepOnce, Some("EecUi && !Input")),
        KeyBinding::new("s", StepOnce, Some("EecUi && !Input")),
        KeyBinding::new("f10", StepOnce, Some("EecUi && !Input")),
        KeyBinding::new("cmd-r", ResetMachine, Some("EecUi")),
        KeyBinding::new("cmd-k", KeyCycle, Some("EecUi")),
        KeyBinding::new("cmd-o", OpenRom, Some("EecUi")),
        KeyBinding::new("cmd-i", OpenInstruments, Some("EecUi")),
        KeyBinding::new("cmd-shift-h", OpenHex, Some("EecUi")),
        KeyBinding::new("f9", ToggleBreakpoint, Some("EecUi && !Input")),
        KeyBinding::new("[", KeyPrev, Some("EecUi && !Input")),
        KeyBinding::new("]", KeyNext, Some("EecUi && !Input")),
        // Down only: the starter is let go by the raw key-up in `forward_app_actions`, so C typed
        // in a field never cranks, and a key-up there lets go only a press C made.
        KeyBinding::new("c", StarterPress, Some("EecUi && !Input")),
        KeyBinding::new("cmd-w", CloseWindow, Some("EecUi")),
        KeyBinding::new("cmd-m", Minimize, Some("EecUi")),
        KeyBinding::new("ctrl-1", SpeedX1, Some("EecUi")),
        KeyBinding::new("ctrl-2", SpeedX10, Some("EecUi")),
        KeyBinding::new("ctrl-3", SpeedMax, Some("EecUi")),
        KeyBinding::new("cmd-1", ShowMemory, Some("EecUi")),
        KeyBinding::new("cmd-2", ShowHsoLog, Some("EecUi")),
        KeyBinding::new("cmd-3", ShowTrace, Some("EecUi")),
        KeyBinding::new("cmd-4", ShowVehicle, Some("EecUi")),
        KeyBinding::new("cmd-5", ShowRoutines, Some("EecUi")),
        KeyBinding::new("alt-cmd-1", ShowState, Some("EecUi")),
        KeyBinding::new("alt-cmd-2", ShowInputs, Some("EecUi")),
        KeyBinding::new("alt-cmd-3", ShowCodes, Some("EecUi")),
        KeyBinding::new("cmd-l", GoToAddress, Some("EecUi")),
        // An input's own Escape goes first and hands it on when it has nothing to close.
        KeyBinding::new("escape", Blur, Some("EecUi")),
        KeyBinding::new("up", ListPrev, Some(LIST_CONTEXT)),
        KeyBinding::new("down", ListNext, Some(LIST_CONTEXT)),
        KeyBinding::new("home", ListFirst, Some(LIST_CONTEXT)),
        KeyBinding::new("end", ListLast, Some(LIST_CONTEXT)),
        KeyBinding::new("cmd-q", Quit, None),
    ]
}

/// Binds [`key_bindings`] (the screenshot harness binds the same, so tooltips show them).
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys(key_bindings());
}

/// A list selection key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nav {
    Prev,
    Next,
    First,
    Last,
}

/// The selection after `nav` in a list of `order` (top to bottom): it stops at either end, and
/// with nothing selected Up and End pick the last row, Down and Home the first.
pub fn move_sel<T: Copy + PartialEq>(order: &[T], current: Option<T>, nav: Nav) -> Option<T> {
    let last = order.len().checked_sub(1)?;
    let at = current.and_then(|c| order.iter().position(|x| *x == c));
    let to = match (nav, at) {
        (Nav::First, _) | (Nav::Next, None) => 0,
        (Nav::Last, _) | (Nav::Prev, None) => last,
        (Nav::Prev, Some(i)) => i.saturating_sub(1),
        (Nav::Next, Some(i)) => (i + 1).min(last),
    };
    order.get(to).copied()
}

/// Hooks the app-wide actions (the transport, the key, Open ROM, speed, Break on, trace, theme)
/// and the window's own (close, minimize, zoom) on a window's root, run on the app: the keys and
/// menu items then work in either window. C coming up lets go a starter C pressed (a raw key-up,
/// with no key context, so it also arrives while a field has the keys).
pub fn forward_app_actions(el: Stateful<Div>, app: &WeakEntity<EecApp>) -> Stateful<Div> {
    fn on<A: Action>(app: &WeakEntity<EecApp>, f: fn(&mut EecApp, &mut Context<EecApp>)) -> impl Fn(&A, &mut Window, &mut App) + 'static {
        let app = app.clone();
        move |_, _, cx| {
            let _ = app.update(cx, |a, cx| {
                f(a, cx);
                cx.notify();
            });
        }
    }
    let up = app.clone();
    el.on_key_up(move |ev: &KeyUpEvent, _, cx| {
        if ev.keystroke.key == "c" {
            let _ = up.update(cx, |a, cx| {
                a.starter_let(Let::KeyUp);
                cx.notify();
            });
        }
    })
    .on_action(on::<RunPause>(app, |a, _| a.toggle_run()))
        .on_action(on::<StepOnce>(app, |a, _| a.step_once()))
        .on_action(on::<ResetMachine>(app, |a, _| a.reset()))
        .on_action(on::<KeyCycle>(app, |a, _| a.key_cycle()))
        .on_action(on::<KeyOff>(app, |a, _| a.set_key(KeyPosition::Off)))
        .on_action(on::<KeyAcc>(app, |a, _| a.set_key(KeyPosition::Acc)))
        .on_action(on::<KeyOn>(app, |a, _| a.set_key(KeyPosition::On)))
        .on_action(on::<KeyNext>(app, |a, _| a.key_step(1)))
        .on_action(on::<KeyPrev>(app, |a, _| a.key_step(-1)))
        .on_action(on::<StarterPress>(app, |a, _| a.starter_press(Press::Key)))
        .on_action(on::<CrankHold>(app, |a, _| a.crank()))
        .on_action(on::<OpenRom>(app, |a, cx| a.open_rom_dialog(cx)))
        .on_action(on::<SpeedX1>(app, |a, _| a.set_speed(Speed::X1)))
        .on_action(on::<SpeedX10>(app, |a, _| a.set_speed(Speed::X10)))
        .on_action(on::<SpeedMax>(app, |a, _| a.set_speed(Speed::Max)))
        .on_action(on::<BreakOnBreakpoints>(app, |a, _| a.machine.debugger.break_on.breakpoints ^= true))
        .on_action(on::<BreakOnIllegal>(app, |a, _| a.machine.debugger.break_on.illegal ^= true))
        .on_action(on::<BreakOnWatchdog>(app, |a, _| a.machine.debugger.break_on.watchdog ^= true))
        .on_action(on::<ToggleTrace>(app, |a, _| a.machine.trace_on ^= true))
        .on_action(on::<ThemeModern>(app, |a, cx| a.set_theme(theme::ThemeKind::Modern, cx)))
        .on_action(on::<ToggleCoverage>(app, |a, _| {
            a.coverage_on ^= true;
            // The Program window counts while it is open, whatever the menu says.
            let keep = a.coverage_on || a.program_window_open();
            a.machine.set_coverage(keep);
        }))
        .on_action(on::<ThemeRetro>(app, |a, cx| a.set_theme(theme::ThemeKind::Retro, cx)))
        .on_action(on::<UnitsImperial>(app, |a, cx| a.set_units(crate::units::UnitSystem::Imperial, cx)))
        .on_action(on::<UnitsMetric>(app, |a, cx| a.set_units(crate::units::UnitSystem::Metric, cx)))
        .on_action(on::<UnitsUk>(app, |a, cx| a.set_units(crate::units::UnitSystem::Uk, cx)))
        .on_action(|_: &CloseWindow, window: &mut Window, _: &mut App| window.remove_window())
        .on_action(|_: &Minimize, window: &mut Window, _: &mut App| window.minimize_window())
        .on_action(|_: &Zoom, window: &mut Window, _: &mut App| window.zoom_window())
}

/// Shortest wait between run-loop ticks, so input and rendering always get some of the main
/// thread even when a tick overruns [`TICK`].
const MIN_IDLE: Duration = Duration::from_millis(4);
/// While a routine runs, the emulator runs in slices of at most this many machine states (20 ms
/// emulated), with the routine polled between them, so waits and ramps stay fine-grained at Max.
const ROUTINE_SLICE: u64 = STATES_PER_SECOND / 50;
/// While running with Follow PC, the disassembly re-centres on the PC at most this often.
const FOLLOW_EVERY: Duration = Duration::from_millis(250);
/// Least time between two "watchdog reset" toasts while resets keep coming.
const WD_TOAST_EVERY: Duration = Duration::from_secs(5);

/// Default ROM when none is given on the command line (the openEEC A9L image in the corpus).
pub const DEFAULT_ROM: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/roms/public/eec-iv/openeec-A9L/A9L.bin");

/// Command-line options: `eec-ui [rom.bin] [--run] [--speed 1x|10x|max]`.
#[derive(Clone, Debug)]
pub struct Args {
    pub rom: Option<PathBuf>,
    pub run: bool,
    pub speed: Speed,
}

impl Args {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
        let mut out = Args { rom: None, run: false, speed: Speed::X1 };
        let mut it = args.into_iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--run" => out.run = true,
                "--speed" => {
                    let v = it.next().ok_or("--speed needs 1x, 10x or max")?;
                    out.speed = Speed::parse(&v).ok_or_else(|| format!("unknown speed {v:?} (use 1x, 10x or max)"))?;
                }
                "-h" | "--help" => return Err("usage: eec-ui [rom.bin] [--run] [--speed 1x|10x|max]".into()),
                s if s.starts_with("--") => return Err(format!("unknown option {s}")),
                _ if out.rom.is_none() => out.rom = Some(PathBuf::from(a)),
                _ => return Err(format!("unexpected argument {a:?}")),
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BannerKind {
    Info,
    Warning,
    Error,
}

/// A load failure or a ROM size notice (§3.1 message channels): a chip in the toolbar's free
/// space, so it never moves or covers the panels.
pub struct Banner {
    pub kind: BannerKind,
    pub text: SharedString,
    /// Shown on hover (the full path of a file the banner names).
    pub detail: Option<SharedString>,
}

/// A transient message (§3.1): a routine's result, a saved or failed save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    pub kind: BannerKind,
    pub text: String,
}

/// The status bar's run chip: its text and the role that colours it (`None`: plain text).
pub fn run_chip(has_rom: bool, running: bool, stop: Option<&StopReason>) -> (String, Option<theme::Role>) {
    match (has_rom, running, stop) {
        (false, _, _) => ("No ROM".into(), None),
        (true, true, _) => ("Running".into(), None),
        (true, false, Some(r)) => {
            let role = match r {
                StopReason::Breakpoint { .. } | StopReason::Illegal { .. } | StopReason::ConditionError { .. } => theme::Role::Error,
                StopReason::WatchdogReset { .. } | StopReason::Unpowered => theme::Role::Warn,
                // Stops the UI does not set yet (watchpoints, interrupt stops, step over and out).
                StopReason::Watch { .. } | StopReason::Interrupt { .. } | StopReason::Returned | StopReason::Reached { .. } => theme::Role::Error,
            };
            (format!("Stopped  {r}"), Some(role))
        }
        (true, false, None) => ("Paused".into(), None),
    }
}

/// The toast for a routine that ended, or `None` while it runs or when its log is in view (the
/// Routines tab shows the same result in its header).
pub fn routine_toast(run: &RoutineRun, routines_visible: bool) -> Option<Toast> {
    let name = &run.routine.name;
    let (kind, text) = match &run.status {
        RunStatus::Running => return None,
        RunStatus::Finished if run.failed == 0 => (BannerKind::Info, format!("{name}: {} passed", run.passed)),
        RunStatus::Finished => (BannerKind::Warning, format!("{name}: {} passed, {} failed", run.passed, run.failed)),
        RunStatus::Aborted(why) => (BannerKind::Warning, format!("{name} aborted: {why}")),
    };
    (!routines_visible).then_some(Toast { kind, text })
}

/// The two go-to fields.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goto {
    Disasm,
    Memory,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BottomTab {
    Memory = 0,
    HsoLog = 1,
    Trace = 2,
    Vehicle = 3,
    Routines = 4,
}

/// The right column's segments.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RightPane {
    #[default]
    State = 0,
    Inputs = 1,
    Codes = 2,
}

impl RightPane {
    pub const ALL: [(&'static str, RightPane); 3] = [("State", RightPane::State), ("Inputs", RightPane::Inputs), ("Codes", RightPane::Codes)];
}

/// Sliders of the Vehicle tab.
pub struct EngineSliders {
    pub rpm: Entity<SliderState>,
    pub throttle: Entity<SliderState>,
    pub mph: Entity<SliderState>,
    pub brake: Entity<SliderState>,
    pub ambient: Entity<SliderState>,
}

pub struct EecApp {
    pub(crate) focus: FocusHandle,
    pub(crate) machine: Machine,
    pub(crate) running: bool,
    pub(crate) speed: Speed,
    pacer: Pacer,
    meter: SpeedMeter,
    last_tick: Instant,
    /// The machine state this draw's MIL and LSO lamps count from: they light for a bit high at
    /// any time since (`Machine::lso_lit`). Set by `lamp` at each draw.
    pub(crate) lamp_since: u64,
    lamp: LampAnchor,
    /// The screenshot harness's simulated time: the `now` of the frame it last drove, which
    /// [`EecApp::now`] returns in place of the wall clock.
    #[cfg(all(test, feature = "shots"))]
    sim_now: Option<Instant>,
    pub(crate) banner: Option<Banner>,
    /// Why the emulator last stopped by itself (breakpoint, illegal opcode, watchdog reset), for
    /// the run chip; Run, Step, Reset, Key cycle and Open clear it.
    pub(crate) stop: Option<StopReason>,
    /// Toasts raised where there is no window to show them, shown at the end of the frame.
    toasts: Vec<Toast>,
    /// Toasts shown so far (the screenshot harness checks the count).
    pub(crate) toasts_shown: u64,
    pub(crate) labels: &'static Labels,
    /// The settings remembered across launches; saved whole when one changes.
    pub(crate) settings: Settings,
    /// The split between the columns and the bottom panel.
    split: Entity<ResizableState>,
    pub(crate) rpm_slider: Entity<SliderState>,
    pub(crate) ad_sliders: Vec<Entity<SliderState>>,
    pub(crate) engine_sliders: EngineSliders,
    /// `machine.ad_values` changed without the sliders (bench presets); synced on the next tick.
    ad_sliders_stale: bool,
    /// The plant may have changed: copy the Vehicle tab's slider positions into the engine.
    engine_from_sliders_pending: bool,
    /// The user's engine controls while a routine drives the engine.
    held: HeldControls,
    /// The window's hold on the starter (a pointer on Start, or C).
    starter: Starter,
    pub(crate) listing: Listing,
    pub(crate) disasm_scroll: UniformListScrollHandle,
    pub(crate) follow_pc: bool,
    /// The disassembly's coverage bar is on (the machine counts executions).
    pub(crate) coverage_on: bool,
    /// When the disassembly last re-centred on the PC while running, and the PC then: the row
    /// marked as the PC while running (it moves with the list, at most every FOLLOW_EVERY).
    last_follow: Option<Instant>,
    pub(crate) pc_mark: Option<u16>,
    /// The disassembly row the user selected, by address (F9's target).
    pub(crate) disasm_sel: Option<u16>,
    /// The register bytes changed in the last window of the run.
    pub(crate) reg_changes: crate::panels::cpu::ChangeWindow,
    pub(crate) goto_input: Entity<InputState>,
    pub(crate) mem_input: Entity<InputState>,
    /// The go-to fields hold an address that does not parse (shown on the field until the next
    /// edit).
    pub(crate) goto_invalid: bool,
    pub(crate) mem_invalid: bool,
    pub(crate) mem_scroll: UniformListScrollHandle,
    pub(crate) hso_scroll: UniformListScrollHandle,
    pub(crate) trace_scroll: UniformListScrollHandle,
    pub(crate) tab: BottomTab,
    /// The right column's segment (kept for the session).
    pub(crate) right: RightPane,
    /// The routine running or last run (its log stays until the next one starts).
    pub(crate) routine: Option<RoutineRun>,
    /// Machine generation the routine last saw: a change it did not make (Reset, Open) ends it.
    routine_gen: u64,
    pub(crate) library: Library,
    /// Library entry in the editor; `None` for a new routine not saved yet.
    pub(crate) routine_sel: Option<usize>,
    pub(crate) routine_editor: Entity<TextareaState>,
    pub(crate) routine_log_scroll: UniformListScrollHandle,
    /// The routine list: focusable, so the arrow keys move its selection.
    pub(crate) routine_list_focus: FocusHandle,
    pub(crate) routine_list_scroll: ScrollHandle,
    /// A key moved the routine selection: scroll it into view on the next draw.
    pub(crate) routine_reveal: bool,
    /// The Instruments window, while open.
    instruments: Option<AnyWindowHandle>,
    /// The Hex window, while open.
    hex: Option<AnyWindowHandle>,
    authoring: Option<AnyWindowHandle>,
    program: Option<AnyWindowHandle>,
    /// Watchdog resets already reported, to toast new ones while "break on watchdog" is off.
    seen_wd_resets: u64,
    /// When the last watchdog toast went up (toasts are rate-limited to [`WD_TOAST_EVERY`]).
    last_wd_toast: Option<Instant>,
    /// The window title last set.
    title: String,
    /// What the menu bar was last set with.
    menu_state: Option<crate::menus::MenuState>,
    _subs: Vec<Subscription>,
    _run: Task<()>,
}

/// The main window's title: the ROM's file name, or "EEC-IV" with no ROM.
pub fn window_title(rom: Option<&str>) -> String {
    rom.unwrap_or("EEC-IV").to_string()
}

impl EecApp {
    pub fn new(args: Args, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut subs = Vec::new();

        let machine = Machine::default();
        let mut ad_sliders = Vec::with_capacity(16);
        for ch in 0..16usize {
            let v = machine.ad_values[ch] as f32;
            let s = cx.new(|_| SliderState::new().max(1023.0).min(0.0).step(1.0).default_value(v));
            subs.push(cx.subscribe_in(&s, window, move |this: &mut EecApp, _, ev: &SliderEvent, window, cx| {
                let (SliderEvent::Change(v) | SliderEvent::Release(v)) = ev;
                this.machine.set_ad(ch, v.start().round().clamp(0.0, 1023.0) as u16);
                if let SliderEvent::Release(_) = ev {
                    // The slider thumb stops propagation, so the root never took focus back.
                    this.refocus(window, cx);
                }
                cx.notify();
            }));
            ad_sliders.push(s);
        }
        let rpm_slider = hsi_inputs::rpm_slider(cx);
        subs.push(cx.subscribe_in(&rpm_slider, window, |this: &mut EecApp, _, ev: &SliderEvent, window, cx| {
            let (SliderEvent::Change(v) | SliderEvent::Release(v)) = ev;
            let rpm = v.start();
            this.set_inputs(|i| i.pip_rpm = rpm);
            if let SliderEvent::Release(_) = ev {
                this.refocus(window, cx);
            }
            cx.notify();
        }));

        // Vehicle tab sliders: each writes one engine control. `max` is set before `min`, because
        // SliderState::min clamps against the current max (default 100).
        let mut engine_slider = |min: f32, max: f32, step: f32, v: f32, set: fn(f64) -> EngineSettings| {
            let s = cx.new(|_| SliderState::new().max(max).min(min).step(step).default_value(v));
            subs.push(cx.subscribe_in(&s, window, move |this: &mut EecApp, _, ev: &SliderEvent, window, cx| {
                let (SliderEvent::Change(v) | SliderEvent::Release(v)) = ev;
                if this.machine.engine().is_some() {
                    this.engine_ui(set(v.start() as f64));
                }
                if let SliderEvent::Release(_) = ev {
                    this.refocus(window, cx);
                }
                cx.notify();
            }));
            s
        };
        let engine_sliders = EngineSliders {
            rpm: engine_slider(300.0, 6400.0, 50.0, 700.0, |v| EngineSettings { rpm: Some(v), ..EngineSettings::default() }),
            throttle: engine_slider(0.0, 100.0, 1.0, 0.0, |v| EngineSettings { throttle: Some(v), ..EngineSettings::default() }),
            mph: engine_slider(0.0, 120.0, 1.0, 0.0, |v| EngineSettings { mph: Some(v), ..EngineSettings::default() }),
            brake: engine_slider(0.0, 100.0, 1.0, 0.0, |v| EngineSettings { brake: Some(v), ..EngineSettings::default() }),
            ambient: engine_slider(-20.0, 45.0, 1.0, 20.0, |v| EngineSettings { ambient: Some(v), ..EngineSettings::default() }),
        };

        let library = Library::load(routines::user_dir());
        let first_text = library.entries.first().map_or(String::new(), |e| e.text.clone());
        let routine_editor = cx.new(|cx| {
            let mut t = TextareaState::new(window, cx);
            t.set_value(first_text, window, cx);
            t
        });

        let goto_input = cx.new(|cx| InputState::new(window, cx).placeholder("Go to"));
        let mem_input = cx.new(|cx| InputState::new(window, cx).placeholder("Go to"));
        for (input, which) in [(&goto_input, Goto::Disasm), (&mem_input, Goto::Memory)] {
            subs.push(cx.subscribe_in(input, window, move |this: &mut EecApp, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => this.submit_goto(which, window, cx),
                InputEvent::Change if *this.goto_flag(which) => {
                    *this.goto_flag(which) = false;
                    cx.notify();
                }
                _ => {}
            }));
        }

        // A window that loses focus lets the starter go: no blur leaves it engaged.
        subs.push(cx.observe_window_activation(window, |this: &mut EecApp, window, cx| {
            if !window.is_window_active() {
                this.starter_let(Let::Blur);
                cx.notify();
            }
        }));

        // The run loop. Holding the Task (not detaching it) cancels it when the view is dropped.
        // Ticks start every TICK: the wait is what is left of the period after the tick's own work
        // (at least MIN_IDLE), so Max and 10x get about FRAME_BUDGET of every TICK.
        let run = cx.spawn_in(window, async move |this: WeakEntity<EecApp>, cx: &mut AsyncWindowContext| {
            let mut wait = TICK;
            loop {
                cx.background_executor().timer(wait).await;
                let start = Instant::now();
                if this.update_in(cx, |app, window, cx| app.tick(window, cx)).is_err() {
                    break;
                }
                wait = TICK.saturating_sub(start.elapsed()).max(MIN_IDLE);
            }
        });

        let mut app = EecApp {
            focus,
            machine,
            running: false,
            speed: args.speed,
            pacer: Pacer::default(),
            meter: SpeedMeter::default(),
            last_tick: Instant::now(),
            lamp_since: 0,
            lamp: LampAnchor::default(),
            #[cfg(all(test, feature = "shots"))]
            sim_now: None,
            banner: None,
            stop: None,
            toasts: Vec::new(),
            toasts_shown: 0,
            labels: &labels::GENERIC,
            // The theme is the one installed (the harness applies its own).
            settings: Settings { theme: theme::kind(), units: crate::units::system(), ..settings::load() },
            split: cx.new(|_| ResizableState::default()),
            rpm_slider,
            ad_sliders,
            engine_sliders,
            ad_sliders_stale: false,
            engine_from_sliders_pending: false,
            held: HeldControls::default(),
            starter: Starter::default(),
            listing: Listing::default(),
            disasm_scroll: UniformListScrollHandle::new(),
            follow_pc: true,
            coverage_on: false,
            last_follow: None,
            pc_mark: None,
            disasm_sel: None,
            reg_changes: Default::default(),
            goto_input,
            mem_input,
            goto_invalid: false,
            mem_invalid: false,
            mem_scroll: UniformListScrollHandle::new(),
            hso_scroll: UniformListScrollHandle::new(),
            trace_scroll: UniformListScrollHandle::new(),
            tab: BottomTab::Memory,
            right: RightPane::State,
            routine: None,
            routine_gen: 0,
            library,
            routine_sel: Some(0),
            routine_editor,
            routine_log_scroll: UniformListScrollHandle::new(),
            routine_list_focus: cx.focus_handle(),
            routine_list_scroll: ScrollHandle::new(),
            routine_reveal: false,
            instruments: None,
            hex: None,
            authoring: None,
            program: None,
            seen_wd_resets: 0,
            last_wd_toast: None,
            title: window_title(None),
            menu_state: None,
            _subs: subs,
            _run: run,
        };

        let path = args.rom.clone().or_else(|| Some(PathBuf::from(DEFAULT_ROM)).filter(|p| p.is_file()));
        if let Some(path) = path {
            let rom = Rom::from_path(path.clone());
            app.opened(&path, rom);
        }
        if args.run && app.machine.cpu.is_some() {
            app.start_run();
        }
        // Windows to open at start (`EEC_UI_OPEN=hex,authoring,program,instruments,compare:PATH`):
        // for screenshots and scripted checks, where there is no menu bar to click (issue #2).
        if let Ok(list) = std::env::var("EEC_UI_OPEN") {
            for w in list.split(',').map(str::trim) {
                match w {
                    "hex" => app.open_hex(cx),
                    "authoring" => app.open_authoring(cx),
                    "program" => app.open_program(cx),
                    "instruments" => cx.dispatch_action(&OpenInstruments),
                    _ => {
                        if let Some(path) = w.strip_prefix("compare:") {
                            let side = Rom::from_path(PathBuf::from(path)).and_then(|rom| crate::hexmodel::Side::load(&rom.name, &rom.image, app.machine.registry()));
                            match side {
                                Ok(side) if app.has_rom() => app.open_compare(side, cx),
                                Ok(_) => {}
                                Err(e) => app.set_banner(BannerKind::Error, e),
                            }
                        }
                    }
                }
            }
        }
        app
    }

    pub(crate) fn has_rom(&self) -> bool {
        self.machine.cpu.is_some()
    }

    pub(crate) fn set_banner(&mut self, kind: BannerKind, text: impl Into<SharedString>) {
        self.banner = Some(Banner { kind, text: text.into(), detail: None });
    }

    pub(crate) fn set_banner_detail(&mut self, kind: BannerKind, text: impl Into<SharedString>, detail: impl Into<SharedString>) {
        self.banner = Some(Banner { kind, text: text.into(), detail: Some(detail.into()) });
    }

    /// Sends an engine command from a window control through the machine's apply point
    /// ([`Machine::engine_command`]); a refusal is shown as an error toast.
    pub(crate) fn engine_ui(&mut self, s: EngineSettings) {
        if let Err(e) = self.machine.engine_command(s, Origin::Ui) {
            self.toast(BannerKind::Error, e);
        }
    }

    /// Queues a toast; it shows at the end of this frame (or at once through [`Self::show_toasts`]).
    pub(crate) fn toast(&mut self, kind: BannerKind, text: impl Into<String>) {
        self.toasts.push(Toast { kind, text: text.into() });
    }

    /// Shows the queued toasts.
    pub(crate) fn show_toasts(&mut self, window: &mut Window, cx: &mut App) {
        for t in std::mem::take(&mut self.toasts) {
            let note = match t.kind {
                BannerKind::Info => Notification::info(t.text),
                BannerKind::Warning => Notification::warning(t.text),
                BannerKind::Error => Notification::error(t.text),
            };
            window.push_notification(note, cx);
            self.toasts_shown += 1;
        }
    }

    /// Gives keyboard focus back to the window root, so Space / S / F10 reach the app again.
    /// Needed after clicks on controls that stop the root's own focus-on-mouse-down.
    pub(crate) fn refocus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    // ------------------------------------------------------------------ commands

    /// A ROM read from `path` (the command line, Open ROM): loaded, or the read error as a banner
    /// with the path in its tooltip (the machine, if any, carries on).
    pub(crate) fn opened(&mut self, path: &Path, rom: Result<Rom, String>) {
        match rom {
            Ok(rom) => self.load_rom(rom),
            Err(e) => self.set_banner_detail(BannerKind::Error, e, display_path(path)),
        }
    }

    pub(crate) fn load_rom(&mut self, rom: Rom) {
        let (name, size) = (rom.name.clone(), rom.image.len());
        if size == 0 {
            // Checked before loading, so the current machine (if any) is left alone.
            self.set_banner(BannerKind::Error, format!("Can't load {name}: empty file"));
            return;
        }
        self.cancel_routine("ROM opened");
        match self.machine.load(rom) {
            Ok(()) => {
                self.labels = self.machine.labels;
                self.ad_sliders_stale = true; // the bench may have set sensor values
                self.running = false;
                self.banner = None;
                self.stop = None;
                self.seen_wd_resets = 0;
                self.last_wd_toast = None;
                if let Some((kind, text)) = rom_size_notice(&name, size) {
                    self.set_banner(kind, text);
                }
                self.disasm_sel = None;
                self.listing.clear();
                self.rebuild_listing();
                self.rebase_clock();
                self.show_pc(true);
            }
            Err(e) => self.set_banner(BannerKind::Error, e),
        }
    }

    fn rebuild_listing(&mut self) {
        if let Some(cpu) = self.machine.cpu.as_ref() {
            let base = if self.listing.rows.is_empty() { cpu.bus.rom_start } else { self.listing.base };
            self.listing.build(base, |a| cpu.decode_at(a).len);
        }
    }

    /// The app's clock: the wall clock, or under the screenshot harness the simulated time of the
    /// frame it drives, so no timestamp the app takes reads the wall clock inside a simulated run.
    fn now(&self) -> Instant {
        #[cfg(all(test, feature = "shots"))]
        if let Some(t) = self.sim_now {
            return t;
        }
        Instant::now()
    }

    pub(crate) fn rebase_clock(&mut self) {
        self.pacer.reset();
        self.meter.reset();
        self.last_tick = self.now();
    }

    pub(crate) fn start_run(&mut self) {
        // Space does nothing while Run is disabled.
        if !self.machine.enabled(Command::RunPause) {
            return;
        }
        self.machine.begin_run();
        self.running = true;
        self.reg_changes.restart();
        self.last_follow = None;
        self.pc_mark = None;
        self.stop = None;
        if self.banner.as_ref().is_some_and(|b| b.kind != BannerKind::Error) {
            self.banner = None;
        }
        self.rebase_clock();
    }

    pub(crate) fn pause(&mut self) {
        self.running = false;
        self.lamps_from_now();
        self.show_pc(true);
    }

    /// The lamps count from now: paused they show the latch, and after a step what the step set.
    fn lamps_from_now(&mut self) {
        let now = self.machine.lamp_clock();
        self.lamp = LampAnchor::at(now);
        self.lamp_since = now;
    }

    pub(crate) fn toggle_run(&mut self) {
        if self.running { self.pause() } else { self.start_run() }
    }

    pub(crate) fn set_speed(&mut self, s: Speed) {
        self.speed = s;
        self.rebase_clock(); // re-anchor the pacer: no catch-up burst
    }

    /// Makes `kind` the theme of both windows and remembers it.
    pub(crate) fn set_theme(&mut self, kind: theme::ThemeKind, cx: &mut App) {
        theme::apply(kind, cx);
        self.settings.theme = kind;
        settings::save(&self.settings);
        cx.refresh_windows();
    }

    /// Makes `u` the display units of both windows and remembers it.
    pub(crate) fn set_units(&mut self, u: crate::units::UnitSystem, cx: &mut App) {
        crate::units::set(u);
        self.settings.units = u;
        settings::save(&self.settings);
        cx.refresh_windows();
    }

    /// Cmd-L: puts the keys in the disassembly's go-to field, its text selected.
    pub(crate) fn focus_goto(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_rom() {
            return;
        }
        self.goto_input.update(cx, |st, cx| {
            st.focus(window, cx);
            st.select_all(window, cx);
        });
    }

    /// What the menu bar shows now.
    fn menu_state(&self) -> crate::menus::MenuState {
        crate::menus::MenuState {
            has_rom: self.has_rom(),
            can_key_cycle: self.machine.enabled(Command::KeyCycle),
            can_key_off: self.key_gate(KeyPosition::Off).is_ok(),
            can_key_on: self.key_gate(KeyPosition::On).is_ok(),
            can_crank: self.key_gate(KeyPosition::Start).is_ok(),
            speed: self.speed,
            break_on: self.machine.debugger.break_on,
            trace: self.machine.trace_on,
            coverage: self.coverage_on,
            theme: theme::kind(),
            units: crate::units::system(),
        }
    }

    pub(crate) fn step_once(&mut self) {
        if !self.machine.enabled(Command::Step) {
            return;
        }
        self.running = false;
        self.stop = None; // a new stop from this step replaces it below
        self.lamps_from_now();
        let out = self.machine.step();
        if let Some(r) = out.stop {
            self.stopped(r);
        }
        self.show_pc(true);
    }

    pub(crate) fn reset(&mut self) {
        // Cmd-R does nothing while Reset is disabled.
        if !self.machine.enabled(Command::Reset) {
            return;
        }
        self.cancel_routine("Reset");
        match self.machine.reset() {
            Ok(()) => {
                // No begin_run here, even while running: the fresh CPU never stopped at its
                // reset vector, so a breakpoint there must still fire.
                self.seen_wd_resets = 0;
                self.last_wd_toast = None;
                self.stop = None;
                self.rebase_clock();
                self.show_pc(true);
            }
            Err(e) => self.set_banner(BannerKind::Error, e),
        }
    }

    /// Power off and on keeping Keep-Alive Memory (the self-test needs a valid KAM to pass).
    pub(crate) fn key_cycle(&mut self) {
        // Cmd-K does nothing while Key cycle is disabled (no key-cycle profile, or the key Off or
        // Acc), and so leaves a running routine alone.
        if !self.machine.enabled(Command::KeyCycle) {
            return;
        }
        self.cancel_routine("Key cycle");
        match self.machine.key_cycle() {
            Ok(()) => self.after_key_cycle(),
            Err(e) => self.toast(BannerKind::Error, e),
        }
    }

    fn after_key_cycle(&mut self) {
        self.seen_wd_resets = self.machine.cpu.as_ref().map_or(0, |c| c.stats.watchdog_resets);
        self.stop = None;
        // Inside a frame (a routine's key cycle) `last_tick` is that frame's start, and from Cmd-K
        // under one tick old: only the pacer and meter restart, so no catch-up burst follows.
        self.pacer.reset();
        self.meter.reset();
        self.show_pc(true);
    }

    // ------------------------------------------------------------------ the key

    /// Whether the window's key controls may turn the key to `pos` now; otherwise the tooltip of
    /// the disabled control (empty when its definition says enough). They need a ROM, and no
    /// routine running (it drives the key). Off and Acc power the ECU off, so they need the
    /// key-cycle profile; Start needs the engine profile and the Engine vehicle to crank.
    pub(crate) fn key_gate(&self, pos: KeyPosition) -> Result<(), &'static str> {
        if !self.has_rom() {
            return Err("");
        }
        if self.routine_running() {
            return Err(key_switch::ROUTINE_RUNNING);
        }
        match pos {
            // Gate: CONSUMERS[key_cycle] "ui key switch".
            KeyPosition::Off | KeyPosition::Acc => self.machine.gate(crate::gates::Control::KeySwitch),
            KeyPosition::On => Ok(()),
            // Gate: CONSUMERS[engine] "ui Start".
            KeyPosition::Start => {
                self.machine.gate(crate::gates::Control::Start)?;
                if self.machine.plant() == crate::machine::Plant::Engine { Ok(()) } else { Err("") }
            }
        }
    }

    /// Turns the key to Off, Acc or On (Start is the starter's: [`EecApp::starter_press`] or
    /// [`EecApp::crank`]). Does nothing while the control is disabled ([`EecApp::key_gate`]) or
    /// the key is already there. Into On from paused, the emulator runs.
    pub(crate) fn set_key(&mut self, pos: KeyPosition) {
        if pos == KeyPosition::Start || pos == self.machine.power().key() || self.key_gate(pos).is_err() {
            return;
        }
        match self.machine.key_command(KeyCommand { position: pos, release: Release::None }, Origin::Ui) {
            Ok(()) if pos.vpwr() && !self.running => self.start_run(),
            Ok(()) => {}
            Err(e) => self.toast(BannerKind::Error, e),
        }
    }

    /// `[` and `]`: the key one step towards Off or On ([`key_switch::step`]), never into Start.
    pub(crate) fn key_step(&mut self, dir: i8) {
        if self.has_rom() {
            self.set_key(key_switch::step(self.machine.power().key(), dir));
        }
    }

    /// The starter pressed by `by`: the key to Start, held until let go ([`EecApp::starter_let`]).
    /// From paused, the emulator runs.
    pub(crate) fn starter_press(&mut self, by: Press) {
        if self.key_gate(KeyPosition::Start).is_err() {
            return;
        }
        match self.starter.press(by, &mut self.machine) {
            Ok(true) if !self.running => self.start_run(),
            Ok(_) => {}
            Err(e) => self.toast(BannerKind::Error, e),
        }
    }

    /// Lets the starter go for `why`, when what pressed it is what comes up (or for a blur or a
    /// routine, whatever pressed it): the key springs back to On. Returns whether it moved.
    pub(crate) fn starter_let(&mut self, why: Let) -> bool {
        match self.starter.release(why, &mut self.machine) {
            Ok(moved) => moved,
            Err(e) => {
                self.toast(BannerKind::Error, e);
                false
            }
        }
    }

    /// Cranks until the engine runs: the key to Start, back to On when the engine runs or after
    /// [`DEFAULT_START_MAX_S`]. The Start button's and the Run menu's (a menu item cannot be
    /// held). From paused, the emulator runs.
    pub(crate) fn crank(&mut self) {
        if self.key_gate(KeyPosition::Start).is_err() {
            return;
        }
        let k = KeyCommand { position: KeyPosition::Start, release: Release::Running { max_s: DEFAULT_START_MAX_S } };
        match self.machine.key_command(k, Origin::Ui) {
            Ok(()) if !self.running => self.start_run(),
            Ok(()) => {}
            Err(e) => self.toast(BannerKind::Error, e),
        }
    }

    /// Opens the Instruments window (dashboard, tables, curves), or brings it to the front.
    pub(crate) fn open_instruments(&mut self, cx: &mut Context<Self>) {
        // Cmd-I does nothing while Instruments is disabled.
        if !self.machine.enabled(Command::Instruments) {
            return;
        }
        if let Some(h) = self.instruments
            && h.update(cx, |_, window, _| window.activate_window()).is_ok()
        {
            return;
        }
        let app = cx.entity().downgrade();
        // Opened once this update is over: the new window's first render reads this entity.
        cx.defer(move |cx: &mut App| {
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1240.), px(760.)), cx))),
                window_min_size: Some(size(px(900.), px(560.))),
                titlebar: Some(TitlebarOptions { title: Some("Instruments".into()), ..Default::default() }),
                ..Default::default()
            };
            let weak = app.clone();
            let opened = gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| crate::instruments::Instruments::new(weak, window, cx)));
            let _ = app.update(cx, |this, cx| {
                match opened {
                    Ok((h, _)) => this.instruments = Some(h),
                    Err(e) => this.set_banner(BannerKind::Error, format!("Can't open Instruments: {e}")),
                }
                cx.notify();
            });
        });
    }

    /// Opens the Hex window (the map as hex, by region, with the inspector, ledger tree and
    /// bookmarks), or brings it to the front.
    pub(crate) fn open_hex(&mut self, cx: &mut Context<Self>) {
        if self.machine.cpu.is_none() {
            return;
        }
        if let Some(h) = self.hex
            && h.update(cx, |_, window, _| window.activate_window()).is_ok()
        {
            return;
        }
        let app = cx.entity().downgrade();
        cx.defer(move |cx: &mut App| {
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1180.), px(780.)), cx))),
                window_min_size: Some(size(px(860.), px(480.))),
                titlebar: Some(TitlebarOptions { title: Some("Hex".into()), ..Default::default() }),
                ..Default::default()
            };
            let weak = app.clone();
            let opened = gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| crate::hex_window::HexWindow::new(weak, window, cx)));
            let _ = app.update(cx, |this, cx| {
                match opened {
                    Ok((h, _)) => this.hex = Some(h),
                    Err(e) => this.set_banner(BannerKind::Error, format!("Can't open Hex: {e}")),
                }
                cx.notify();
            });
        });
    }

    /// Whether the Program window is open.
    pub(crate) fn program_window_open(&self) -> bool {
        self.program.is_some()
    }

    /// Opens (or raises) the Program window.
    pub(crate) fn open_program(&mut self, cx: &mut Context<Self>) {
        if self.machine.cpu.is_none() {
            return;
        }
        if let Some(h) = self.program
            && h.update(cx, |_, window, _| window.activate_window()).is_ok()
        {
            return;
        }
        let app = cx.entity().downgrade();
        cx.defer(move |cx: &mut App| {
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1100.), px(760.)), cx))),
                window_min_size: Some(size(px(860.), px(480.))),
                titlebar: Some(TitlebarOptions { title: Some("Program".into()), ..Default::default() }),
                ..Default::default()
            };
            let weak = app.clone();
            let opened = gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| crate::program_window::ProgramWindow::new(weak, window, cx)));
            let _ = app.update(cx, |this, cx| {
                match opened {
                    Ok((h, _)) => this.program = Some(h),
                    Err(e) => this.set_banner(BannerKind::Error, format!("Can't open Program: {e}")),
                }
                cx.notify();
            });
        });
    }

    /// Opens (or raises) the Authoring window.
    pub(crate) fn open_authoring(&mut self, cx: &mut Context<Self>) {
        if self.machine.cpu.is_none() {
            return;
        }
        if let Some(h) = self.authoring
            && h.update(cx, |_, window, _| window.activate_window()).is_ok()
        {
            return;
        }
        let app = cx.entity().downgrade();
        cx.defer(move |cx: &mut App| {
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1240.), px(800.)), cx))),
                window_min_size: Some(size(px(980.), px(520.))),
                titlebar: Some(TitlebarOptions { title: Some("Authoring".into()), ..Default::default() }),
                ..Default::default()
            };
            let weak = app.clone();
            let opened = gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| crate::authoring_window::AuthoringWindow::new(weak, window, cx)));
            let _ = app.update(cx, |this, cx| {
                match opened {
                    Ok((h, _)) => this.authoring = Some(h),
                    Err(e) => this.set_banner(BannerKind::Error, format!("Can't open Authoring: {e}")),
                }
                cx.notify();
            });
        });
    }

    /// Asks for a ROM and opens a Compare window of the loaded image against it.
    pub(crate) fn compare_dialog(&mut self, cx: &mut Context<Self>) {
        if self.machine.cpu.is_none() {
            return;
        }
        let registry = self.machine.registry();
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Compare".into()) });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let detail = display_path(&path);
            let side = cx
                .background_executor()
                .spawn(async move {
                    let rom = Rom::from_path(path)?;
                    crate::hexmodel::Side::load(&rom.name, &rom.image, registry).map_err(|e| format!("Can't compare with {}: {e}", rom.name))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match side {
                    Ok(side) => this.open_compare(side, cx),
                    Err(e) => this.set_banner_detail(BannerKind::Error, e, detail),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn open_compare(&mut self, side: crate::hexmodel::Side, cx: &mut Context<Self>) {
        let app = cx.entity().downgrade();
        cx.defer(move |cx: &mut App| {
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1360.), px(800.)), cx))),
                window_min_size: Some(size(px(1000.), px(480.))),
                titlebar: Some(TitlebarOptions { title: Some(crate::compare_window::title(&side).into()), ..Default::default() }),
                ..Default::default()
            };
            let weak = app.clone();
            let opened = gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| crate::compare_window::CompareWindow::new(weak, side, window, cx)));
            if let Err(e) = opened {
                let _ = app.update(cx, |this, cx| {
                    this.set_banner(BannerKind::Error, format!("Can't open Compare: {e}"));
                    cx.notify();
                });
            }
        });
    }

    // ------------------------------------------------------------------ routines

    pub(crate) fn routine_running(&self) -> bool {
        self.routine.as_ref().is_some_and(RoutineRun::is_running)
    }

    /// Parses the editor's text and runs it; the emulator starts if it was paused. Does nothing
    /// while Run is disabled ([`Machine::routine_run_gate`]): no ROM, a parse error (shown in the
    /// editor), or a routine the strategy or the vehicle can't run.
    pub(crate) fn run_routine(&mut self, cx: &mut Context<Self>) {
        let text = self.routine_editor.read(cx).value().to_string();
        let Ok(r) = routine_core::parse(&text) else { return };
        self.start_routine(r);
    }

    /// Runs `r` (the editor's routine, or a built-in such as KOEO); does nothing while Run is
    /// disabled for it. Returns whether it started.
    pub(crate) fn start_routine(&mut self, r: routine_core::Routine) -> bool {
        if !self.has_rom() || self.machine.routine_run_gate(&r).is_err() {
            return false;
        }
        self.cancel_routine("Replaced");
        // The routine drives the key from here: a starter the window holds is let go first.
        self.starter_let(Let::Routine);
        self.routine = Some(RoutineRun::new(r));
        self.routine_gen = self.machine.generation;
        if !self.running {
            self.start_run();
        }
        true
    }

    /// Stops the running routine, if any. The Vehicle tab's sliders, gear and dyno, and with
    /// them the engine's controls, return to the user's values before the next draw
    /// ([`EecApp::track_held`]).
    pub(crate) fn cancel_routine(&mut self, why: &str) {
        if let Some(run) = self.routine.as_mut().filter(|r| r.is_running()) {
            run.cancel(&mut self.machine);
            if let Some(l) = run.log.last_mut() {
                l.text = why.to_string();
            }
            run.status = RunStatus::Aborted(why.to_string());
        }
    }

    /// Polls the routine; reports a key cycle it made and its end.
    fn poll_routine(&mut self) {
        let Some(mut run) = self.routine.take() else { return };
        if run.is_running() {
            if self.machine.generation != self.routine_gen {
                // Reset or Open outside the routine: its deadlines are on the old clock.
                run.cancel(&mut self.machine);
            } else {
                run.poll(&mut self.machine);
                if self.machine.generation != self.routine_gen {
                    self.routine_gen = self.machine.generation;
                    self.after_key_cycle();
                }
                if !run.is_running() {
                    self.report_routine_end(&run);
                }
            }
        }
        self.routine = Some(run);
    }

    fn report_routine_end(&mut self, run: &RoutineRun) {
        if let Some(t) = routine_toast(run, self.tab == BottomTab::Routines) {
            self.toasts.push(t);
        }
    }

    /// A routine took the engine (keep the user's controls) or let it go (put them back in the
    /// sliders and the engine). Called at the start of every frame, after the routine's poll and
    /// before every draw, so the user's sliders are never drawn at the routine's values.
    fn track_held(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let driven = self.routine_drives_engine();
        let s = &self.engine_sliders;
        let sliders = [&s.rpm, &s.throttle, &s.mph, &s.brake, &s.ambient];
        let engine = self.machine.engine();
        let Some(user) = self.held.track(driven, || UserEngine::read(sliders.map(|e| e.read(cx).value().start() as f64), engine)) else { return };
        for (slider, v) in sliders.into_iter().zip(user.sliders) {
            slider.update(cx, |st, cx| st.set_value(v as f32, window, cx));
        }
        if let Some(s) = self.machine.engine().map(|e| user.settings(e)) {
            self.engine_ui(s);
        }
    }

    /// While a routine drives the engine, the Vehicle tab's sliders follow its controls.
    fn sync_engine_sliders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.machine.engine() else { return };
        let c = &e.ctl;
        let s = &self.engine_sliders;
        for (slider, v) in [(&s.rpm, c.rpm), (&s.throttle, c.throttle * 100.0), (&s.mph, c.mph), (&s.brake, c.brake * 100.0), (&s.ambient, c.ambient_c)] {
            let v = v as f32;
            slider.update(cx, |st, cx| {
                if (st.value().start() - v).abs() > 0.01 {
                    st.set_value(v, window, cx);
                }
            });
        }
    }

    /// Changes the harness inputs (HSI switches, STI, PIP, plant) in the machine. A new engine
    /// simulator picks up the Vehicle tab's slider positions.
    pub(crate) fn set_inputs(&mut self, f: impl FnOnce(&mut Inputs)) {
        self.machine.set_inputs(f);
        self.ad_sliders_stale = true;
        self.engine_from_sliders_pending = true;
    }

    fn sync_ad_sliders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for (slider, &v) in self.ad_sliders.iter().zip(&self.machine.ad_values) {
            slider.update(cx, |s, cx| {
                if s.value().start() != v as f32 {
                    s.set_value(v as f32, window, cx);
                }
            });
        }
        self.ad_sliders_stale = false;
    }

    /// The emulator stopped by itself: the run chip shows why (no banner).
    fn stopped(&mut self, reason: StopReason) {
        self.running = false;
        self.stop = Some(reason);
        self.show_pc(true);
    }

    /// Brings PC into view. `exact` (paused) makes PC a row start, re-syncing the listing.
    fn show_pc(&mut self, exact: bool) {
        if !self.follow_pc {
            return;
        }
        let Some(cpu) = self.machine.cpu.as_ref() else { return };
        let pc = cpu.pc;
        let row = if exact {
            Some(self.listing.ensure(pc, |a| cpu.decode_at(a).len))
        } else {
            self.listing.nearest_row(pc)
        };
        if let Some(row) = row {
            self.disasm_scroll.scroll_to_item(row, ScrollStrategy::Center);
        }
    }

    fn goto_flag(&mut self, which: Goto) -> &mut bool {
        match which {
            Goto::Disasm => &mut self.goto_invalid,
            Goto::Memory => &mut self.mem_invalid,
        }
    }

    /// Enter in a go-to field. A valid address scrolls there and gives focus back to the root;
    /// an invalid one marks the field (ERROR border, tooltip) and keeps its text selected in it,
    /// until the next edit. No banner either way.
    pub(crate) fn submit_goto(&mut self, which: Goto, window: &mut Window, cx: &mut Context<Self>) {
        let input = match which {
            Goto::Disasm => self.goto_input.clone(),
            Goto::Memory => self.mem_input.clone(),
        };
        match parse_addr(&input.read(cx).value()) {
            Ok(a) => {
                match which {
                    Goto::Disasm => self.goto_disasm(a),
                    Goto::Memory => self.mem_scroll.scroll_to_item_strict(a as usize / 16, ScrollStrategy::Top),
                }
                *self.goto_flag(which) = false;
                window.focus(&self.focus, cx);
            }
            Err(_) => {
                *self.goto_flag(which) = true;
                input.update(cx, |s, cx| {
                    s.focus(window, cx);
                    s.select_all(window, cx);
                });
            }
        }
        cx.notify();
    }

    /// F9: a breakpoint on or off at the selected row, or at the PC with no row selected.
    pub(crate) fn toggle_breakpoint(&mut self) {
        let Some(pc) = self.machine.cpu.as_ref().map(|c| c.pc) else { return };
        self.machine.debugger.toggle_breakpoint(self.disasm_sel.unwrap_or(pc));
    }

    pub(crate) fn goto_disasm(&mut self, addr: u16) {
        let Some(cpu) = self.machine.cpu.as_ref() else { return };
        let row = self.listing.ensure(addr, |a| cpu.decode_at(a).len);
        self.follow_pc = false;
        self.disasm_scroll.scroll_to_item_strict(row, ScrollStrategy::Top);
    }

    pub(crate) fn open_rom_dialog(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open ROM".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let read = path.clone();
            let rom = cx.background_executor().spawn(async move { Rom::from_path(read) }).await;
            let _ = this.update(cx, |this, cx| {
                this.opened(&path, rom);
                cx.notify();
            });
        })
        .detach();
    }

    // ------------------------------------------------------------------ run loop

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Under the harness a timer wake (a hover's test clock) runs a frame at the simulated time.
        #[cfg(all(test, feature = "shots"))]
        if let Some(t) = self.sim_now {
            return self.frame(t, &move || t, window, cx);
        }
        self.frame(Instant::now(), &Instant::now, window, cx);
    }

    /// One run-loop frame at `now`: the time since the last frame gives the state budget, and
    /// `clock` ends the frame's work after [`FRAME_BUDGET`] (the screenshot harness passes a
    /// simulated `now` and a clock that stands still, so its frames are reproducible).
    fn frame(&mut self, now: Instant, clock: &dyn Fn() -> Instant, window: &mut Window, cx: &mut Context<Self>) {
        let dt = now.duration_since(self.last_tick);
        self.last_tick = now;
        self.track_held(window, cx);
        if self.ad_sliders_stale {
            self.sync_ad_sliders(window, cx);
            cx.notify();
        }
        if self.engine_from_sliders_pending {
            self.engine_from_sliders_pending = false;
            let s = &self.engine_sliders;
            let val = |e: &Entity<SliderState>| e.read(cx).value().start() as f64;
            let sliders = [val(&s.rpm), val(&s.throttle), val(&s.mph), val(&s.brake), val(&s.ambient)];
            if let Some(s) = self.machine.engine().map(|e| controls::slider_settings(sliders, e)) {
                self.engine_ui(s);
            }
        }
        if !self.running || !self.has_rom() {
            // A control used while paused (a refused engine command) still shows its toast now.
            self.show_toasts(window, cx);
            return;
        }
        let budget = self.pacer.budget(self.speed, dt);
        let deadline = now + FRAME_BUDGET;
        let out = if self.routine_running() {
            // Polled after the slider copy above, so a plant switch made by Run keeps the
            // routine's settings.
            self.poll_routine();
            let mut total = RunOutcome::default();
            while total.states < budget && total.stop.is_none() && clock() < deadline {
                let out = self.machine.run((budget - total.states).min(ROUTINE_SLICE), u64::MAX, || clock() >= deadline);
                total.states += out.states;
                total.instructions += out.instructions;
                total.stop = out.stop;
                self.poll_routine();
                if !self.routine_running() || out.states == 0 {
                    break;
                }
            }
            // A routine that ended in this frame hands the controls back before the draw.
            self.track_held(window, cx);
            if self.routine_drives_engine() {
                self.sync_engine_sliders(window, cx);
            }
            if self.tab == BottomTab::Routines && self.routine_log_scroll.is_scrolled_to_end() != Some(false) {
                self.routine_log_scroll.scroll_to_bottom();
            }
            total
        } else {
            self.machine.run(budget, u64::MAX, || clock() >= deadline)
        };
        self.pacer.consume(self.speed, out.states);
        let end = clock();
        if let Some(cpu) = self.machine.cpu.as_ref() {
            self.meter.record(end, cpu.states);
        }
        if self.has_rom() {
            self.reg_changes.track(now, &self.machine.regs());
        }
        match out.stop {
            Some(r) => self.stopped(r),
            // At most FOLLOW_EVERY apart, so the listing does not jump every frame.
            None if self.last_follow.is_none_or(|t| now.duration_since(t) >= FOLLOW_EVERY) => {
                self.last_follow = Some(now);
                self.pc_mark = self.machine.cpu.as_ref().map(|c| c.pc);
                self.show_pc(false);
            }
            None => {}
        }
        self.toast_new_resets(window, cx);
        self.show_toasts(window, cx);
        // Follow the tail only while the list is at its end (None: nothing to scroll yet), so the
        // user can scroll back through the log while the emulator runs.
        if self.tab == BottomTab::HsoLog && self.hso_scroll.is_scrolled_to_end() != Some(false) {
            self.hso_scroll.scroll_to_bottom();
        }
        if self.tab == BottomTab::Trace && self.machine.trace_on && self.trace_scroll.is_scrolled_to_end() != Some(false) {
            self.trace_scroll.scroll_to_bottom();
        }
        cx.notify();
    }

    /// Effective speed (emulated / wall time), while running.
    pub(crate) fn effective_speed(&self) -> Option<f64> {
        if self.running { self.meter.ratio() } else { None }
    }

    /// Toasts watchdog resets that did not stop the run, at most once per [`WD_TOAST_EVERY`].
    /// Resets in between are counted into the next toast (the status line shows the running total).
    fn toast_new_resets(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let resets = self.machine.cpu.as_ref().map_or(0, |c| c.stats.watchdog_resets);
        if self.machine.debugger.break_on.watchdog {
            self.seen_wd_resets = resets; // the run chip already says so
        } else if resets > self.seen_wd_resets && self.last_wd_toast.is_none_or(|t| self.now().duration_since(t) >= WD_TOAST_EVERY) {
            let n = resets - self.seen_wd_resets;
            self.seen_wd_resets = resets;
            self.last_wd_toast = Some(self.now());
            struct WdToast;
            window.push_notification(
                Notification::warning(watchdog_toast(n, resets)).id::<WdToast>(),
                cx,
            );
        }
    }
}

/// Hooks for the headless screenshot harness (`shots.rs`).
#[cfg(all(test, feature = "shots"))]
impl EecApp {
    /// Runs the loop for `wall` of simulated wall time, one [`TICK`] frame at a time, as the
    /// timer task would with every frame on time: the same budgets, routine polling and slider
    /// syncs, but reproducible. Inside, [`EecApp::now`] is the frame's own time, so a rebase (a
    /// routine's key cycle, a speed change) never reads the wall clock into the run.
    pub(crate) fn run_for(&mut self, wall: Duration, window: &mut Window, cx: &mut Context<Self>) {
        let mut t = self.sim_now.unwrap_or(self.last_tick);
        for _ in 0..wall.as_millis() / TICK.as_millis() {
            t = t.max(self.last_tick) + TICK;
            let now = t;
            self.sim_now = Some(now);
            // A draw before every frame, as the harness's shots take one frame per draw.
            self.lamp_since = self.lamp.draw(self.machine.lamp_clock(), self.running);
            self.frame(now, &move || now, window, cx);
        }
    }

    /// The Instruments window, while open.
    pub(crate) fn instruments_window(&self) -> Option<AnyWindowHandle> {
        self.instruments
    }
}

/// "1 watchdog reset (5 total)", "3 watchdog resets (8 total)".
pub fn watchdog_toast(n: u64, total: u64) -> String {
    format!("{n} watchdog reset{} ({} total)", if n == 1 { "" } else { "s" }, crate::panels::toolbar::group(total))
}

/// Least height of the bottom panel, px.
pub const BOTTOM_MIN: f32 = 180.0;
/// Least height left to the columns above the bottom panel, px.
const COLUMNS_MIN: f32 = 200.0;

/// The bottom panel's height range in a window `window_h` high: at least [`BOTTOM_MIN`], at
/// most 60 % of the window.
pub fn bottom_range(window_h: f32) -> std::ops::Range<f32> {
    BOTTOM_MIN..(window_h * 0.6).floor().max(BOTTOM_MIN)
}

/// Usual ROM image sizes: 8K, 16K, 32K, 56K (2000-FFFF) and 64K.
const USUAL_ROM_SIZES: [usize; 5] = [0x2000, 0x4000, 0x8000, 0xE000, 0x10000];

/// A banner for an image whose size is unusual, or `None` for a normal one. `size` is non-zero
/// (empty images are rejected before loading).
pub fn rom_size_notice(name: &str, size: usize) -> Option<(BannerKind, String)> {
    if size < 0x20 {
        Some((
            BannerKind::Warning,
            format!("{name}: {size} bytes, no interrupt vectors"),
        ))
    } else if size > 0xE000 && size != 0x10000 {
        Some((BannerKind::Info, format!("{name}: {size} bytes, first E000 mapped")))
    } else if !USUAL_ROM_SIZES.contains(&size) {
        Some((BannerKind::Info, format!("{name}: {size} bytes, unmapped reads FF")))
    } else {
        None
    }
}

/// A path for display: canonical when it exists, otherwise with `.` and `..` collapsed lexically.
pub fn display_path(p: &Path) -> String {
    if let Ok(c) = std::fs::canonicalize(p) {
        return c.display().to_string();
    }
    let mut out = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => match out.components().next_back() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {} // "/.." is "/"
                _ => out.push(".."),
            },
            c => out.push(c),
        }
    }
    out.display().to_string()
}

/// Parses a hex address such as "2000", "0x1e00" or "$1E00".
pub fn parse_addr(text: &str) -> Result<u16, String> {
    let t = text.trim();
    let h = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).or_else(|| t.strip_prefix('$')).unwrap_or(t);
    u16::from_str_radix(h, 16).map_err(|e| format!("Bad address {t:?}: {e}"))
}

impl Render for EecApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A routine stopped by a click (Stop, Reset, Open) hands the controls back before this draw.
        self.track_held(window, cx);
        self.lamp_since = self.lamp.draw(self.machine.lamp_clock(), self.running);
        let title = window_title(self.machine.rom.as_ref().map(|r| r.name.as_str()));
        if self.title != title {
            window.set_window_title(&title);
            self.title = title;
        }
        let c = theme::tok().c;
        let (bg, fg) = (c.bg, c.text);

        let main = div()
            .flex()
            .flex_row()
            .size_full()
            .child(self.render_cpu(cx))
            .child(self.render_disasm(cx))
            .child(self.render_periph(cx));

        // One bottom-panel height for every tab, dragged by the user (kept in the settings).
        let range = bottom_range(f32::from(window.viewport_size().height));
        let app = cx.entity().downgrade();
        let split = v_resizable("split")
            .with_state(&self.split)
            .on_resize(move |state, _, cx| {
                let Some(&h) = state.read(cx).sizes().get(1) else { return };
                let _ = app.update(cx, |this, _| {
                    this.settings.bottom = f32::from(h).round();
                    settings::save(&this.settings);
                });
            })
            .child(resizable_panel().size_range(px(COLUMNS_MIN)..Pixels::MAX).child(main))
            .child(
                resizable_panel()
                    .size(px(self.settings.bottom.clamp(range.start, range.end)))
                    .size_range(px(range.start)..px(range.end))
                    .fixed()
                    .child(theme::probe(self.render_bottom(window, cx), "bottom")),
            );

        // The menu bar, set again when one of its marks or enabled states changes.
        let menu_state = self.menu_state();
        if self.menu_state != Some(menu_state) {
            cx.set_menus(crate::menus::menus(&menu_state));
            self.menu_state = Some(menu_state);
        }
        let tab = |t: BottomTab| move |this: &mut EecApp, window: &mut Window, cx: &mut Context<EecApp>| {
            this.select_tab(t);
            this.refocus(window, cx);
            cx.notify();
        };
        let pane = |p: RightPane| move |this: &mut EecApp, _: &mut Window, cx: &mut Context<EecApp>| {
            this.right = p;
            cx.notify();
        };
        let root = div().id("root").key_context("EecUi").track_focus(&self.focus);
        forward_app_actions(root, &cx.entity().downgrade())
            .on_action(cx.listener(|this, _: &OpenInstruments, _, cx| this.open_instruments(cx)))
            .on_action(cx.listener(|this, _: &OpenHex, _, cx| this.open_hex(cx)))
            .on_action(cx.listener(|this, _: &OpenAuthoring, _, cx| this.open_authoring(cx)))
            .on_action(cx.listener(|this, _: &OpenProgram, _, cx| this.open_program(cx)))
            .on_action(cx.listener(|this, _: &CompareWith, _, cx| this.compare_dialog(cx)))
            .on_action(cx.listener(|this, _: &ToggleBreakpoint, _, cx| {
                this.toggle_breakpoint();
                cx.notify();
            }))
            .on_action(cx.listener(move |this, _: &ShowMemory, w, cx| tab(BottomTab::Memory)(this, w, cx)))
            .on_action(cx.listener(move |this, _: &ShowHsoLog, w, cx| tab(BottomTab::HsoLog)(this, w, cx)))
            .on_action(cx.listener(move |this, _: &ShowTrace, w, cx| tab(BottomTab::Trace)(this, w, cx)))
            .on_action(cx.listener(move |this, _: &ShowVehicle, w, cx| tab(BottomTab::Vehicle)(this, w, cx)))
            .on_action(cx.listener(move |this, _: &ShowRoutines, w, cx| tab(BottomTab::Routines)(this, w, cx)))
            .on_action(cx.listener(move |this, _: &ShowState, w, cx| pane(RightPane::State)(this, w, cx)))
            .on_action(cx.listener(move |this, _: &ShowInputs, w, cx| pane(RightPane::Inputs)(this, w, cx)))
            .on_action(cx.listener(move |this, _: &ShowCodes, w, cx| pane(RightPane::Codes)(this, w, cx)))
            .on_action(cx.listener(|this, _: &GoToAddress, window, cx| this.focus_goto(window, cx)))
            .on_action(cx.listener(|this, _: &Blur, window, cx| {
                this.refocus(window, cx);
                cx.notify();
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(bg)
            .text_color(fg)
            .text_size(px(theme::tok().t_ui))
            .child(self.render_toolbar(cx))
            .child(div().flex_1().min_h_0().child(split))
            .child(self.render_status(f32::from(window.viewport_size().width), cx))
    }
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that glob brings in gpui's `test` attribute, which shadows the built-in one.
    use super::{Args, BannerKind, Toast, bottom_range, display_path, parse_addr, rom_size_notice, routine_toast, run_chip, watchdog_toast};
    use crate::machine::StopReason;
    use crate::theme::Role;
    use eec_emu::routine::{RoutineRun, RunStatus};
    use crate::run_loop::Speed;
    use std::path::{Path, PathBuf};

    /// L13: the list keys move the selection one row, or to either end, and stop there.
    #[test]
    fn list_keys_move_the_selection() {
        use super::{Nav, move_sel};
        let rows = ['a', 'b', 'c'];
        assert_eq!(move_sel(&rows, Some('b'), Nav::Next), Some('c'));
        assert_eq!(move_sel(&rows, Some('c'), Nav::Next), Some('c'), "stops at the end");
        assert_eq!(move_sel(&rows, Some('b'), Nav::Prev), Some('a'));
        assert_eq!(move_sel(&rows, Some('a'), Nav::Prev), Some('a'), "stops at the top");
        assert_eq!(move_sel(&rows, Some('b'), Nav::First), Some('a'));
        assert_eq!(move_sel(&rows, Some('b'), Nav::Last), Some('c'));
        assert_eq!(move_sel(&rows, None, Nav::Next), Some('a'));
        assert_eq!(move_sel(&rows, None, Nav::Prev), Some('c'));
        assert_eq!(move_sel(&rows, Some('z'), Nav::Next), Some('a'), "a selection no longer listed");
        assert_eq!(move_sel::<char>(&[], None, Nav::Next), None);
    }

    fn args(v: &[&str]) -> Result<Args, String> {
        Args::parse(v.iter().map(|s| s.to_string()))
    }

    #[test]
    fn parse_addresses() {
        assert_eq!(parse_addr("2000"), Ok(0x2000));
        assert_eq!(parse_addr(" 0x1e00 "), Ok(0x1E00));
        assert_eq!(parse_addr("$ffff"), Ok(0xFFFF));
        assert!(parse_addr("10000").is_err());
        assert!(parse_addr("zz").is_err());
        assert!(parse_addr("").is_err());
    }

    #[test]
    fn rom_size_notices() {
        for size in [0x2000, 0x4000, 0x8000, 0xE000, 0x10000] {
            assert!(rom_size_notice("r.bin", size).is_none(), "size {size:#X}");
        }
        assert!(matches!(rom_size_notice("r.bin", 1), Some((BannerKind::Warning, _))));
        let (kind, text) = rom_size_notice("r.bin", 0x1F).unwrap();
        assert!(kind == BannerKind::Warning && text == "r.bin: 31 bytes, no interrupt vectors");
        let (kind, text) = rom_size_notice("r.bin", 0x20).unwrap();
        assert!(kind == BannerKind::Info && text == "r.bin: 32 bytes, unmapped reads FF");
        let (kind, text) = rom_size_notice("r.bin", 0xE001).unwrap();
        assert!(kind == BannerKind::Info && text == "r.bin: 57345 bytes, first E000 mapped");
    }

    /// §3.1: the run state and the stop reason live in the run chip, coloured by severity.
    #[test]
    fn run_chip_states_and_stop_reasons() {
        let bp = StopReason::Breakpoint { addr: 0x2A1C };
        let ill = StopReason::Illegal { addr: 0x2001, op: 0xC1 };
        let wd = StopReason::WatchdogReset { at: 0x2002 };
        assert_eq!(run_chip(false, false, Some(&bp)), ("No ROM".into(), None));
        assert_eq!(run_chip(true, true, Some(&bp)), ("Running".into(), None), "a run in progress shows no old stop");
        assert_eq!(run_chip(true, false, None), ("Paused".into(), None));
        assert_eq!(run_chip(true, false, Some(&bp)), ("Stopped  Breakpoint at 2A1C".into(), Some(Role::Error)));
        assert_eq!(run_chip(true, false, Some(&ill)), ("Stopped  Illegal opcode C1 at 2001".into(), Some(Role::Error)));
        assert_eq!(run_chip(true, false, Some(&wd)), ("Stopped  Watchdog reset at 2002".into(), Some(Role::Warn)));
        assert_eq!(run_chip(true, false, Some(&StopReason::Unpowered)), ("Stopped  No power".into(), Some(Role::Warn)));
    }

    /// A routine's result is a toast, unless its log is in view; a running routine raises none.
    #[test]
    fn routine_results_toast_when_the_log_is_hidden() {
        let r = eec_emu::routine::parse("name Check\nwait 1\n").expect("routine");
        let mut run = RoutineRun::new(r);
        assert_eq!(routine_toast(&run, false), None, "still running");
        run.status = RunStatus::Finished;
        run.passed = 3;
        assert_eq!(routine_toast(&run, false), Some(Toast { kind: BannerKind::Info, text: "Check: 3 passed".into() }));
        assert_eq!(routine_toast(&run, true), None, "the Routines tab shows it");
        run.failed = 1;
        assert_eq!(routine_toast(&run, false), Some(Toast { kind: BannerKind::Warning, text: "Check: 3 passed, 1 failed".into() }));
        run.status = RunStatus::Aborted("Reset".into());
        assert_eq!(routine_toast(&run, false), Some(Toast { kind: BannerKind::Warning, text: "Check aborted: Reset".into() }));
    }

    /// L1: the bottom panel is at least 180 px and at most 60 % of the window.
    #[test]
    fn bottom_panel_range() {
        assert_eq!(bottom_range(820.0), 180.0..492.0);
        assert_eq!(bottom_range(1000.0), 180.0..600.0);
        assert_eq!(bottom_range(250.0), 180.0..180.0, "a short window keeps the minimum");
    }

    #[test]
    fn watchdog_toasts_count_properly() {
        assert_eq!(watchdog_toast(1, 1), "1 watchdog reset (1 total)");
        assert_eq!(watchdog_toast(3, 1200), "3 watchdog resets (1,200 total)");
    }

    #[test]
    fn display_paths_collapse_dot_dot() {
        let p = Path::new("/nonexistent-eec-ui/a/b/../../research/./x.bin");
        assert_eq!(display_path(p), "/nonexistent-eec-ui/research/x.bin");
        assert_eq!(display_path(Path::new("../x/../y")), "../y");
    }

    #[test]
    fn parse_args() {
        let a = args(&["rom.bin", "--run", "--speed", "max"]).unwrap();
        assert_eq!(a.rom, Some(PathBuf::from("rom.bin")));
        assert!(a.run);
        assert_eq!(a.speed, Speed::Max);
        assert!(args(&["--speed"]).is_err());
        assert!(args(&["--speed", "warp"]).is_err());
        assert!(args(&["a", "b"]).is_err());
        assert!(args(&["--frobnicate"]).is_err());
        assert_eq!(args(&[]).unwrap().rom, None);
    }
}
