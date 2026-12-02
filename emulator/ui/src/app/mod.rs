//! The window's view: owns the [`Machine`] on the main thread, drives it from a 16 ms timer task
//! and lays the panels out. Panels live in `panels/`, the HSI controls in `hsi_inputs.rs`.

use crate::controls::{self, HeldControls, UserEngine};
use crate::hsi_inputs;
use crate::key_switch::{self, Let, Press, Starter};
use crate::machine::{Inputs, RunOutcome};
use eec_emu::routine::RoutineClock;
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
use eec_emu::power::{KeyCommand, KeyPosition, Release};
use eec_emu::session::{DEFAULT_START_MAX_S, EngineSettings};

mod commands;
mod key;
mod routine_runs;
mod run_loop;
mod save;
pub(crate) use save::{quit, Leave};

actions!(eec_ui, [RunPause, StepOnce, StepOver, StepOut, ResetMachine, KeyCycle, ClearKam, OpenRom, OpenInstruments, OpenHex, OpenAuthoring, OpenProgram, ToggleBreakpoint, Quit]);
// The ignition key: its positions, a step either way, the starter held while C is down, and a
// crank until the engine runs (the Run menu's, which cannot be held).
actions!(eec_ui, [KeyOff, KeyAcc, KeyOn, KeyNext, KeyPrev, StarterPress, CrankHold]);
// The selection keys of the lists (Tables, Curves, Routines).
actions!(eec_ui, [ListPrev, ListNext, ListFirst, ListLast]);
// The menu bar's commands (`menus.rs`).
actions!(eec_ui, [
    CloseWindow, Minimize, Zoom, SpeedX1, SpeedX10, SpeedMax, BreakOnBreakpoints, BreakOnWatchpoints, BreakOnIllegal, BreakOnWatchdog, ToggleTrace,
    ShowMemory, ShowHsoLog, ShowTrace, ShowVehicle, ShowRoutines, ShowState, ShowInputs, ShowCodes, GoToAddress, ThemeModern,
    ThemeRetro, ClusterStandard, ClusterSport, ClusterDigital, ClusterClassic, UnitsImperial, UnitsMetric, UnitsUk, Blur, ToggleCoverage,
]);

// File > Add Library Folder… and File > Library Folders.
actions!(eec_ui, [AddLibraryFolder]);

// File > Save and Save As… (constants-editor.md CE2).
actions!(eec_ui, [Save, SaveAs]);

/// Window > Dock *name*: puts torn-off tab `ViewTab::ALL[n]` back in the main window's strip.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = eec_ui, no_json)]
pub struct DockTab(pub usize);

/// Set once the app is quitting: torn-off windows closing with it stay torn off in the settings,
/// so they come back at the next launch.
static QUITTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn set_quitting() {
    QUITTING.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn quitting() -> bool {
    QUITTING.load(std::sync::atomic::Ordering::Relaxed)
}

/// Harness: the next session starts with the app not quitting.
#[cfg(all(test, feature = "shots"))]
pub(crate) fn clear_quitting() {
    QUITTING.store(false, std::sync::atomic::Ordering::Relaxed);
}

/// File > Library Folders > a folder: stops reading the `n`th library folder (after a confirm).
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = eec_ui, no_json)]
pub struct RemoveLibraryFolder(pub usize);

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
        KeyBinding::new("shift-f10", StepOver, Some("EecUi && !Input")),
        KeyBinding::new("o", StepOver, Some("EecUi && !Input")),
        KeyBinding::new("shift-f10", StepOver, Some("EecUi && !Input")),
        KeyBinding::new("shift-f11", StepOut, Some("EecUi && !Input")),
        KeyBinding::new("u", StepOut, Some("EecUi && !Input")),
        KeyBinding::new("shift-f11", StepOut, Some("EecUi && !Input")),
        KeyBinding::new("cmd-r", ResetMachine, Some("EecUi")),
        KeyBinding::new("cmd-k", KeyCycle, Some("EecUi")),
        KeyBinding::new("cmd-o", OpenRom, Some("EecUi")),
        KeyBinding::new("cmd-s", Save, Some("EecUi")),
        KeyBinding::new("cmd-shift-s", SaveAs, Some("EecUi")),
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
    fn on_w<A: Action>(app: &WeakEntity<EecApp>, f: fn(&mut EecApp, &mut Window, &mut Context<EecApp>)) -> impl Fn(&A, &mut Window, &mut App) + 'static {
        let app = app.clone();
        move |_, window, cx| {
            let _ = app.update(cx, |a, cx| {
                f(a, window, cx);
                cx.notify();
            });
        }
    }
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
        .on_action(on::<StepOver>(app, |a, _| a.step_goal(false)))
        .on_action(on::<StepOut>(app, |a, _| a.step_goal(true)))
        .on_action(on::<ResetMachine>(app, |a, _| a.reset()))
        .on_action(on::<KeyCycle>(app, |a, _| a.key_cycle()))
        .on_action(on::<ClearKam>(app, |a, _| a.clear_kam()))
        .on_action(on::<KeyOff>(app, |a, _| a.set_key(KeyPosition::Off)))
        .on_action(on::<KeyAcc>(app, |a, _| a.set_key(KeyPosition::Acc)))
        .on_action(on::<KeyOn>(app, |a, _| a.set_key(KeyPosition::On)))
        .on_action(on::<KeyNext>(app, |a, _| a.key_step(1)))
        .on_action(on::<KeyPrev>(app, |a, _| a.key_step(-1)))
        .on_action(on::<StarterPress>(app, |a, _| a.starter_press(Press::Key)))
        .on_action(on::<CrankHold>(app, |a, _| a.crank()))
        .on_action(on_w::<OpenRom>(app, |a, window, cx| a.open_rom_dialog(window, cx)))
        .on_action(on_w::<Save>(app, |a, window, cx| a.save(false, None, window, cx)))
        .on_action(on_w::<SaveAs>(app, |a, window, cx| a.save(true, None, window, cx)))
        .on_action(on::<AddLibraryFolder>(app, |a, cx| a.add_library_dialog(cx)))
        .on_action({
            let app = app.clone();
            move |r: &RemoveLibraryFolder, window: &mut Window, cx: &mut App| {
                let _ = app.update(cx, |a, cx| a.remove_library_folder(r.0, window, cx));
            }
        })
        .on_action(on::<SpeedX1>(app, |a, _| a.set_speed(Speed::X1)))
        .on_action(on::<SpeedX10>(app, |a, _| a.set_speed(Speed::X10)))
        .on_action(on::<SpeedMax>(app, |a, _| a.set_speed(Speed::Max)))
        .on_action(on::<BreakOnBreakpoints>(app, |a, _| a.machine.break_on_mut().breakpoints ^= true))
        .on_action(on::<BreakOnWatchpoints>(app, |a, _| a.machine.break_on_mut().watchpoints ^= true))
        .on_action(on::<BreakOnIllegal>(app, |a, _| a.machine.break_on_mut().illegal ^= true))
        .on_action(on::<BreakOnWatchdog>(app, |a, _| a.machine.break_on_mut().watchdog ^= true))
        .on_action(on::<ToggleTrace>(app, |a, _| a.machine.trace_on ^= true))
        .on_action(on::<ToggleCoverage>(app, |a, _| a.coverage_on ^= true))
        .on_action(on::<ThemeModern>(app, |a, cx| a.set_theme(theme::ThemeKind::Modern, cx)))
        .on_action(on::<ThemeRetro>(app, |a, cx| a.set_theme(theme::ThemeKind::Retro, cx)))
        .on_action(on::<ClusterStandard>(app, |a, cx| a.set_cluster(crate::cluster::ClusterKind::Standard, cx)))
        .on_action(on::<ClusterSport>(app, |a, cx| a.set_cluster(crate::cluster::ClusterKind::Sport, cx)))
        .on_action(on::<ClusterDigital>(app, |a, cx| a.set_cluster(crate::cluster::ClusterKind::Digital, cx)))
        .on_action(on::<ClusterClassic>(app, |a, cx| a.set_cluster(crate::cluster::ClusterKind::Classic, cx)))
        .on_action(on::<UnitsImperial>(app, |a, cx| a.set_units(crate::units::UnitSystem::Imperial, cx)))
        .on_action(on::<UnitsMetric>(app, |a, cx| a.set_units(crate::units::UnitSystem::Metric, cx)))
        .on_action(on::<UnitsUk>(app, |a, cx| a.set_units(crate::units::UnitSystem::Uk, cx)))
        .on_action({
            // The main window asks first with unsaved edits; any other window closes.
            let app = app.clone();
            move |_: &CloseWindow, window: &mut Window, cx: &mut App| {
                let main = app.upgrade().is_some_and(|a| a.read(cx).main_window == window.window_handle());
                if !main || app.update(cx, |a, cx| a.leave(Leave::Close, window, cx)).is_err() {
                    window.remove_window();
                }
            }
        })
        .on_action(|_: &Minimize, window: &mut Window, _: &mut App| window.minimize_window())
        .on_action(|_: &Zoom, window: &mut Window, _: &mut App| window.zoom_window())
}

/// Shortest wait between run-loop ticks, so input and rendering always get some of the main
/// thread even when a tick overruns [`TICK`].
const MIN_IDLE: Duration = Duration::from_millis(4);
/// The engine sound's volume, 0-1.
const SOUND_VOLUME: f32 = 0.8;

/// What the run loop does after a tick.
#[derive(Debug, PartialEq, Eq)]
enum TickFlow {
    /// The tick ran: carry on.
    Again,
    /// The tick could not run this time: carry on, and try again next tick.
    Skip,
    /// The view is gone: the loop ends with it.
    Stop,
}

/// The run loop's step after a tick. A failed tick ends the loop only when the view itself is
/// gone. gpui also refuses a window update while the app is busy: a nested macOS event loop
/// (a window drag or resize, a native dialog) or a window mid-update. Ending the loop on that
/// left the machine frozen, with the run chip still saying Running.
fn tick_flow<E>(ticked: &Result<(), E>, alive: bool) -> TickFlow {
    match (ticked, alive) {
        (Ok(()), _) => TickFlow::Again,
        (Err(_), true) => TickFlow::Skip,
        (Err(_), false) => TickFlow::Stop,
    }
}
/// While running with Follow PC, the disassembly re-centres on the PC at most this often.
const FOLLOW_EVERY: Duration = Duration::from_millis(250);
/// Least time between two "watchdog reset" toasts while resets keep coming.
const WD_TOAST_EVERY: Duration = Duration::from_secs(5);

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

/// The toast when a library folder holds a file that does not load (each named on stderr).
pub const LEDGERS_REFUSED: &str = "Some ledgers did not load";

/// The ledgers of the library folders `folders`, then of the folder `EEC_LEDGERS_DIR` names when
/// it is set (for a session only; never saved), read with [`Registry::scan_dirs`]: a file that
/// does not load is skipped and reported on stderr. The folders read, and whether any file was
/// skipped.
pub fn library_registry(folders: &[PathBuf]) -> (std::sync::Arc<eec_emu::ledger::Registry>, Vec<PathBuf>, bool) {
    let mut roots = folders.to_vec();
    if let Some(d) = std::env::var_os(eec_emu::library::LEDGERS_ENV).filter(|d| !d.is_empty()).map(PathBuf::from)
        && !roots.contains(&d)
    {
        roots.push(d);
    }
    let (reg, bad) = eec_emu::ledger::Registry::scan_dirs(&roots);
    for r in &bad {
        eprintln!("{r}");
    }
    (reg, roots, !bad.is_empty())
}

/// The toast when a ledger made for a ROM could not be written beside it (once per folder).
pub const LEDGER_IN_MEMORY: &str = "Ledger kept for this session";

/// A transient message (§3.1): a routine's result, a saved or failed save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    pub kind: BannerKind,
    pub text: String,
}

/// Whether the emulator runs, and if not, whether it stopped by itself (the run chip's states).
///
/// Transitions, all in [`EecApp`]: Run → `Running`; Pause → `Paused` (a stop stays shown); a
/// stop by itself, or a step that stops → `Stopped`; Open, or a step that does not stop →
/// `Paused`; Reset and Key cycle drop a stop (`Stopped` → `Paused`) and leave a run going.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunState {
    /// Not running, and nothing stopped it (open, pause, a step that stopped nowhere).
    #[default]
    Paused,
    Running,
    /// Not running: it stopped by itself (breakpoint, illegal opcode, watchdog reset, no power).
    Stopped(StopReason),
}

impl RunState {
    pub fn running(self) -> bool {
        self == RunState::Running
    }
}

/// The status bar's run chip: its text and the role that colours it (`None`: plain text).
pub fn run_chip(has_rom: bool, run: RunState) -> (String, Option<theme::Role>) {
    if !has_rom {
        return ("No ROM".into(), None);
    }
    match run {
        RunState::Running => ("Running".into(), None),
        RunState::Paused => ("Paused".into(), None),
        RunState::Stopped(r) => {
            let role = match r {
                StopReason::Breakpoint(_) | StopReason::Illegal { .. } => theme::Role::Error,
                StopReason::WatchdogReset { .. } | StopReason::Unpowered | StopReason::Debugger(_) => theme::Role::Warn,
            };
            (format!("Stopped  {r}"), Some(role))
        }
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
    Pinout = 5,
    Faults = 6,
}

/// The main window's top-level tabs (workspace-tabs.md W1), in strip order.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ViewTab {
    /// CPU, disassembly, the right column and the bottom panel.
    #[default]
    Emulator,
    Instruments,
    /// The calibration's tables, and its curves: tabs of their own (W3).
    Tables,
    Curves,
    /// The calibration editor's constants, and its net changes (constants-editor.md CE1).
    Constants,
    Edits,
    Hex,
    Authoring,
}

impl ViewTab {
    pub const ALL: [ViewTab; 8] = [ViewTab::Emulator, ViewTab::Instruments, ViewTab::Tables, ViewTab::Curves, ViewTab::Constants, ViewTab::Edits, ViewTab::Hex, ViewTab::Authoring];

    /// The tab named `name` (its label), any case.
    pub fn from_name(name: &str) -> Option<ViewTab> {
        ViewTab::ALL.iter().copied().find(|t| t.name().eq_ignore_ascii_case(name))
    }

    /// Whether the tab can be torn off: every tab but the Emulator, whose panels are the main
    /// window's.
    pub fn can_tear(self) -> bool {
        self != ViewTab::Emulator
    }

    /// The tab's probe name in the strip (the shots harness finds it by this).
    pub fn probe(self) -> &'static str {
        match self {
            ViewTab::Emulator => "@tab-Emulator",
            ViewTab::Instruments => "@tab-Instruments",
            ViewTab::Tables => "@tab-Tables",
            ViewTab::Curves => "@tab-Curves",
            ViewTab::Constants => "@tab-Constants",
            ViewTab::Edits => "@tab-Edits",
            ViewTab::Hex => "@tab-Hex",
            ViewTab::Authoring => "@tab-Authoring",
        }
    }

    /// The tab's glossary key (its tooltip).
    pub fn key(self) -> &'static str {
        match self {
            ViewTab::Emulator => "view.Emulator",
            ViewTab::Instruments => "view.Instruments",
            ViewTab::Tables => "view.Tables",
            ViewTab::Curves => "view.Curves",
            ViewTab::Constants => "view.Constants",
            ViewTab::Edits => "view.Edits",
            ViewTab::Hex => "view.Hex",
            ViewTab::Authoring => "view.Authoring",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ViewTab::Emulator => "Emulator",
            ViewTab::Instruments => "Instruments",
            ViewTab::Tables => "Tables",
            ViewTab::Curves => "Curves",
            ViewTab::Constants => "Constants",
            ViewTab::Edits => "Edits",
            ViewTab::Hex => "Hex",
            ViewTab::Authoring => "Authoring",
        }
    }
}

/// What a tab's user chose, carried when the tab moves between the strip and a window of its own.
#[derive(Clone)]
pub(crate) enum ViewState {
    Instruments(crate::instruments::InstrumentsState),
    Constants(crate::constants_view::ConstantsState),
    /// Edits keeps nothing of its own.
    Edits,
    Hex(crate::hex_window::HexState),
    Authoring(crate::authoring_window::AuthoringState),
}

/// A tab torn off into a window of its own.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Torn {
    pub(crate) tab: ViewTab,
    pub(crate) window: AnyWindowHandle,
    /// The window's bounds, as last laid out.
    pub(crate) bounds: Bounds<Pixels>,
}

/// The views of the tabs, built in the main window the first time their tab is shown.
#[derive(Default)]
pub(crate) struct Views {
    pub(crate) instruments: Option<Entity<crate::instruments::Instruments>>,
    pub(crate) tables: Option<Entity<crate::instruments::Instruments>>,
    pub(crate) curves: Option<Entity<crate::instruments::Instruments>>,
    pub(crate) constants: Option<Entity<crate::constants_view::ConstantsView>>,
    pub(crate) edits: Option<Entity<crate::edits_view::EditsView>>,
    pub(crate) hex: Option<Entity<crate::hex_window::HexWindow>>,
    pub(crate) authoring: Option<Entity<crate::authoring_window::AuthoringWindow>>,
}

impl Views {
    /// The Instruments view of tab `t` (Instruments, Tables or Curves), as a slot.
    pub(crate) fn instruments_of(&mut self, t: ViewTab) -> Option<&mut Option<Entity<crate::instruments::Instruments>>> {
        match t {
            ViewTab::Instruments => Some(&mut self.instruments),
            ViewTab::Tables => Some(&mut self.tables),
            ViewTab::Curves => Some(&mut self.curves),
            _ => None,
        }
    }
}

impl ViewTab {
    /// The Instruments mode of an Instruments-family tab.
    pub(crate) fn ins_mode(self) -> Option<crate::instruments::InsMode> {
        use crate::instruments::InsMode;
        match self {
            ViewTab::Instruments => Some(InsMode::Instruments),
            ViewTab::Tables => Some(InsMode::Tables),
            ViewTab::Curves => Some(InsMode::Curves),
            _ => None,
        }
    }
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
    /// Running, paused, or stopped by itself (and why): see [`RunState`] for who changes it.
    pub(crate) run: RunState,
    pub(crate) speed: Speed,
    /// The engine sound, while it is on (the Vehicle header's Sound switch).
    sound: Option<crate::sound_out::EngineSound>,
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
    /// Toasts raised where there is no window to show them, shown at the end of the frame.
    toasts: Vec<Toast>,
    /// Toasts shown so far (the screenshot harness checks the count).
    pub(crate) toasts_shown: u64,
    pub(crate) labels: std::sync::Arc<Labels>,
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
    /// View > Coverage: the disassembly's strip of how often each instruction ran since the load
    /// (the session counts them whether or not it is shown).
    pub(crate) coverage_on: bool,
    /// When the disassembly last re-centred on the PC while running, and the PC then: the row
    /// marked as the PC while running (it moves with the list, at most every FOLLOW_EVERY).
    last_follow: Option<Instant>,
    pub(crate) pc_mark: Option<u16>,
    /// The disassembly row the user selected, by address (F9's target).
    pub(crate) disasm_sel: Option<(u8, u16)>,
    /// The bank the Memory tab reads above 0x2000 on a multi-bank image.
    pub(crate) mem_bank: u8,
    /// The register bank the CPU column's grid shows on an 8065 (0-3).
    pub(crate) reg_bank: u8,
    /// The register bytes changed in the last window of the run.
    pub(crate) reg_changes: crate::panels::cpu::ChangeWindow,
    pub(crate) goto_input: Entity<InputState>,
    pub(crate) mem_input: Entity<InputState>,
    /// The Faults tab's sliders, one per input it shows, made the first time a row draws (the
    /// inputs depend on the loaded machine and its ledger), keyed by input name.
    pub(crate) fault_sliders: std::collections::HashMap<String, Entity<SliderState>>,
    /// The Faults tab shows the raw A/D and converter channels as well as the named sensors.
    pub(crate) fault_show_raw: bool,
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
    /// When the running routine is next polled (a fixed grid from its start, so frame budgets
    /// and wall-clock deadlines never move its steps).
    routine_clock: RoutineClock,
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
    /// The top-level tab shown, and the views of the tabs shown so far.
    pub(crate) view: ViewTab,
    pub(crate) views: Views,
    /// The strip's order (every tab, torn off or not), the tabs torn off into windows of their
    /// own, and the state a tab carried back from its window, waiting for its view to be built.
    pub(crate) order: Vec<ViewTab>,
    pub(crate) torn: Vec<Torn>,
    pub(crate) pending: Vec<(ViewTab, ViewState)>,
    /// Each tab's window size when it last docked, for its next tear.
    pub(crate) torn_sizes: Vec<(ViewTab, Size<Pixels>)>,
    /// The windows torn off at the last quit, re-opened on the first draw with a ROM (at launch,
    /// or when one is opened later).
    pub(crate) restore_torn: Vec<(ViewTab, [f32; 4])>,
    /// The main window, to give it the focus back when a tab leaves or rejoins its strip (its
    /// keys and menu actions route from the focused element).
    pub(crate) main_window: AnyWindowHandle,
    /// What the Hex tab selects and scrolls to when it next draws (another tab's "Show in Hex").
    pub(crate) hex_reveal: Option<(eec_emu::program::Loc, eec_emu::program::Loc)>,
    /// The Program window, while open.
    pub(crate) program: Option<AnyWindowHandle>,
    /// Watchdog resets already reported, to toast new ones while "break on watchdog" is off.
    seen_wd_resets: u64,
    /// When the last watchdog toast went up (toasts are rate-limited to [`WD_TOAST_EVERY`]).
    last_wd_toast: Option<Instant>,
    /// The identity card (the ROM chip's popover) is open.
    pub(crate) identity_open: bool,
    /// The folders a ledger was kept in memory for (one toast each per session).
    memory_toasted: Vec<PathBuf>,
    /// The window title last set.
    title: String,
    /// The edit version last read, whether the image then differed from its file, and its net
    /// change count (`save.rs`).
    pub(crate) edit_marks: std::cell::Cell<Option<((u64, eec_emu::session::EditVersion), bool, usize)>>,
    /// The user chose Discard for a close or a quit: the window goes without asking again.
    pub(crate) discarded: bool,
    /// What the menu bar was last set with.
    menu_state: Option<crate::menus::MenuState>,
    pub(crate) _subs: Vec<Subscription>,
    _run: Task<()>,
}

/// The main window's title: the ROM's file name (", edited" while it differs from its file), or
/// "EEC-IV" with no ROM.
pub fn window_title(rom: Option<&str>, edited: bool) -> String {
    match rom {
        Some(r) if edited => format!("{r}, edited"),
        Some(r) => r.to_string(),
        None => "EEC-IV".to_string(),
    }
}

impl EecApp {
    pub fn new(args: Args, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut subs = Vec::new();
        // Quit and the close button ask first with unsaved edits (save.rs).
        let me = cx.entity().downgrade();
        cx.set_global(save::MainApp { window: window.window_handle(), app: me.clone() });
        window.on_window_should_close(cx, move |window, cx| me.update(cx, |a, cx| a.should_close(window, cx)).unwrap_or(true));

        // The ledgers of the library folders: none is compiled in.
        let settings = Settings { theme: theme::kind(), units: crate::units::system(), ..settings::load() };
        let (registry, roots, refused) = library_registry(&settings.library);
        let mut machine = Machine::default();
        // The user index: ledgers are written beside ROMs that have none, and recorded there.
        machine.set_index(eec_emu::library::index_path(|k| std::env::var_os(k)).as_deref());
        machine.set_library(registry, roots);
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
        // The module's kept memory outlives the app as a car's outlives a drive (kam_store.rs).
        subs.push(cx.on_app_quit(|this: &mut EecApp, _| {
            this.save_kam();
            async {}
        }));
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
            let mut missed = false;
            loop {
                cx.background_executor().timer(wait).await;
                let start = Instant::now();
                let ticked = this.update_in(cx, |app, window, cx| app.tick(window, cx));
                match tick_flow(&ticked, this.upgrade().is_some()) {
                    TickFlow::Stop => break,
                    TickFlow::Again => missed = false,
                    TickFlow::Skip => {
                        // Said once per run of misses, not on every tick of a long window drag.
                        if !missed && let Err(e) = &ticked {
                            eprintln!("run loop: a tick was skipped ({e}); trying again");
                        }
                        missed = true;
                    }
                }
                wait = TICK.saturating_sub(start.elapsed()).max(MIN_IDLE);
            }
        });

        let mut app = EecApp {
            focus,
            machine,
            run: RunState::Paused,
            speed: args.speed,
            sound: None,
            pacer: Pacer::default(),
            meter: SpeedMeter::default(),
            last_tick: Instant::now(),
            lamp_since: 0,
            lamp: LampAnchor::default(),
            #[cfg(all(test, feature = "shots"))]
            sim_now: None,
            banner: None,
            toasts: if refused { vec![Toast { kind: BannerKind::Warning, text: LEDGERS_REFUSED.into() }] } else { Vec::new() },
            toasts_shown: 0,
            labels: labels::generic(),
            // The theme is the one installed (the harness applies its own).
            settings,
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
            mem_bank: crate::machine::BOOT_BANK,
            reg_bank: 0,
            reg_changes: Default::default(),
            goto_input,
            mem_input,
            fault_sliders: Default::default(),
            fault_show_raw: false,
            goto_invalid: false,
            mem_invalid: false,
            mem_scroll: UniformListScrollHandle::new(),
            hso_scroll: UniformListScrollHandle::new(),
            trace_scroll: UniformListScrollHandle::new(),
            tab: BottomTab::Memory,
            right: RightPane::State,
            routine: None,
            routine_clock: RoutineClock::default(),
            routine_gen: 0,
            library,
            routine_sel: Some(0),
            routine_editor,
            routine_log_scroll: UniformListScrollHandle::new(),
            routine_list_focus: cx.focus_handle(),
            routine_list_scroll: ScrollHandle::new(),
            routine_reveal: false,
            view: ViewTab::Emulator,
            views: Views::default(),
            order: ViewTab::ALL.to_vec(),
            torn: Vec::new(),
            pending: Vec::new(),
            torn_sizes: Vec::new(),
            restore_torn: Vec::new(),
            main_window: window.window_handle(),
            hex_reveal: None,
            program: None,
            seen_wd_resets: 0,
            last_wd_toast: None,
            identity_open: false,
            memory_toasted: Vec::new(),
            title: window_title(None, false),
            edit_marks: std::cell::Cell::new(None),
            discarded: false,
            menu_state: None,
            _subs: subs,
            _run: run,
        };

        // Only the ROM the command line names: no image is built in.
        if let Some(path) = args.rom.clone() {
            let rom = Rom::from_path(path.clone());
            app.opened(&path, rom);
        }
        if args.run && app.machine.has_rom() {
            app.start_run();
        }
        // Windows to open at start (`EEC_UI_OPEN=instruments,program`): for the Linux screenshot harness
        // (`ui/shoot-linux.sh`) and scripted checks, where GPUI draws no menu bar to click.
        // The strip's order and the windows torn off at the last quit (with a ROM to show).
        app.order = EecApp::order_from(&app.settings.tabs);
        app.restore_torn = app.settings.torn.iter().filter_map(|(n, b)| ViewTab::from_name(n).map(|t| (t, *b))).collect();
        // Tabs to show at start (`EEC_UI_OPEN=instruments`; the last named wins).
        if let Ok(list) = std::env::var("EEC_UI_OPEN") {
            for w in list.split(',').map(str::trim) {
                if let Some(&t) = ViewTab::ALL.iter().find(|t| t.name().eq_ignore_ascii_case(w)) {
                    app.select_view(t, cx);
                }
                if w == "program" {
                    app.open_program(cx);
                }
                if w == "coverage" {
                    app.coverage_on = true;
                }
            }
        }
        app
    }

    pub(crate) fn has_rom(&self) -> bool {
        self.machine.has_rom()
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

    /// Gives the main window's focus back to the app after this update, from where no window is
    /// at hand (a tab torn off or docked: the focus was in its view).
    pub(crate) fn refocus_later(&self, cx: &mut Context<Self>) {
        let (w, app) = (self.main_window, cx.entity().downgrade());
        cx.defer(move |cx: &mut App| {
            let _ = w.update(cx, |_, window, cx| {
                let _ = app.update(cx, |a, cx| a.refocus(window, cx));
            });
        });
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
            self.lamp_since = self.lamp.draw(self.machine.lamp_clock(), self.running());
            self.frame(now, &move || now, window, cx);
        }
    }

    /// The Instruments tab's view, once it has been shown.
    #[cfg(all(test, feature = "shots"))]
    pub(crate) fn instruments_view(&self) -> Option<Entity<crate::instruments::Instruments>> {
        self.views.instruments.clone()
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
pub fn rom_size_notice(name: &str, size: usize, image: Option<&eec_emu::image::ImageInfo>) -> Option<(BannerKind, String)> {
    // An 8065 image the loader mapped (its banks found from the image, not the size) needs no
    // notice: every slot is mapped.
    if image.is_some_and(|i| i.kind == eec_emu::CpuKind::I8065) {
        return None;
    }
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

/// Parses an address with an optional bank, "8:2155" (bank 8) or "2155" (no bank: the caller's
/// current bank).
pub fn parse_loc(text: &str) -> Result<(Option<u8>, u16), String> {
    let t = text.trim();
    match t.split_once(':') {
        Some((b, a)) => {
            let bank = u8::from_str_radix(b.trim(), 16).ok().filter(|b| *b < 16).ok_or_else(|| format!("Bad bank {b:?}: 0-F"))?;
            Ok((Some(bank), parse_addr(a)?))
        }
        None => Ok((None, parse_addr(t)?)),
    }
}

impl Render for EecApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A routine stopped by a click (Stop, Reset, Open) hands the controls back before this draw.
        self.track_held(window, cx);
        self.lamp_since = self.lamp.draw(self.machine.lamp_clock(), self.running());
        self.refresh_edit_marks();
        let edited = self.unsaved_now();
        let title = window_title(self.machine.rom().map(|r| r.name.as_str()), edited);
        if self.title != title {
            window.set_window_title(&title);
            window.set_window_edited(edited);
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

        // The windows torn off at the last quit come back once there is a ROM to show in them.
        if !self.restore_torn.is_empty() && self.has_rom() {
            for (t, b) in std::mem::take(&mut self.restore_torn) {
                self.reopen_torn(t, b, cx);
            }
        }
        // The body: the Emulator's panels, or the view of the tab shown (built on first show).
        let body = match self.view_element(window, cx) {
            Some(view) => view,
            None => split.into_any_element(),
        };
        let body = self.tear_target(body, cx);

        // The menu bar, set again when one of its marks or enabled states changes.
        let menu_state = self.menu_state();
        if self.menu_state.as_ref() != Some(&menu_state) {
            cx.set_menus(crate::menus::menus(&menu_state));
            self.menu_state = Some(menu_state);
        }
        // A bottom-panel or right-column item of the View menu shows the Emulator tab with it.
        let tab = |t: BottomTab| move |this: &mut EecApp, window: &mut Window, cx: &mut Context<EecApp>| {
            this.view = ViewTab::Emulator;
            this.select_tab(t);
            this.refocus(window, cx);
            cx.notify();
        };
        let pane = |p: RightPane| move |this: &mut EecApp, _: &mut Window, cx: &mut Context<EecApp>| {
            this.view = ViewTab::Emulator;
            this.right = p;
            cx.notify();
        };
        let root = div().id("root").key_context("EecUi").track_focus(&self.focus);
        forward_app_actions(root, &cx.entity().downgrade())
            .on_action(cx.listener(|this, _: &OpenInstruments, _, cx| this.open_instruments(cx)))
            .on_action(cx.listener(|this, _: &OpenHex, _, cx| this.open_hex(cx)))
            .on_action(cx.listener(|this, _: &OpenAuthoring, _, cx| this.open_authoring(cx)))
            .on_action(cx.listener(|this, _: &OpenProgram, _, cx| this.open_program(cx)))
            .on_action(cx.listener(|this, d: &DockTab, _, cx| {
                if let Some(&t) = ViewTab::ALL.get(d.0) {
                    this.dock(t, cx);
                }
            }))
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
            .child(self.render_view_tabs(cx))
            .child(self.render_toolbar(cx))
            .child(theme::probe(div().flex_1().min_h_0().child(body), "view-body"))
            .child(self.render_status(f32::from(window.viewport_size().width), cx))
    }
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that glob brings in gpui's `test` attribute, which shadows the built-in one.
    use crate::machine::Loc;
    use super::{Args, BannerKind, Toast, bottom_range, display_path, parse_addr, parse_loc, rom_size_notice, routine_toast, run_chip, RunState, TickFlow, tick_flow, watchdog_toast};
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

    /// V2c: go-to takes `bank:addr` (hex bank 0-F); no bank means the current one.
    #[test]
    fn go_to_parses_bank_and_address() {
        assert_eq!(parse_loc("8:2155"), Ok((Some(8), 0x2155)));
        assert_eq!(parse_loc(" 1:0xb393 "), Ok((Some(1), 0xB393)));
        assert_eq!(parse_loc("F:FFFF"), Ok((Some(15), 0xFFFF)));
        assert_eq!(parse_loc("2155"), Ok((None, 0x2155)));
        assert!(parse_loc("10:2000").is_err() && parse_loc("8:").is_err() && parse_loc(":2000").is_err());
    }

    #[test]
    fn rom_size_notices() {
        for size in [0x2000, 0x4000, 0x8000, 0xE000, 0x10000] {
            assert!(rom_size_notice("r.bin", size, None).is_none(), "size {size:#X}");
        }
        assert!(matches!(rom_size_notice("r.bin", 1, None), Some((BannerKind::Warning, _))));
        let (kind, text) = rom_size_notice("r.bin", 0x1F, None).unwrap();
        assert!(kind == BannerKind::Warning && text == "r.bin: 31 bytes, no interrupt vectors");
        let (kind, text) = rom_size_notice("r.bin", 0x20, None).unwrap();
        assert!(kind == BannerKind::Info && text == "r.bin: 32 bytes, unmapped reads FF");
        let (kind, text) = rom_size_notice("r.bin", 0xE001, None).unwrap();
        assert!(kind == BannerKind::Info && text == "r.bin: 57345 bytes, first E000 mapped");
        // A banked 8065 image (112 or 256 KB) is decided from its mapping, not its size.
        for (size, map) in [(0x1C000, vec![1, 8]), (0x40000, vec![0, 1, 8, 9])] {
            let info = eec_emu::image::ImageInfo { kind: eec_emu::CpuKind::I8065, size, bank_map: map, slot_size: 0x10000, detected_by: String::new(), checksum: None, slots: Vec::new() };
            assert!(rom_size_notice("r.bin", size, Some(&info)).is_none(), "size {size:#X}");
            assert!(rom_size_notice("r.bin", size, None).is_some(), "an unmapped {size:#X} still says so");
        }
    }

    /// V2a: a banked 8065 image opens with no size notice (its banks are mapped from the image).
    #[test]
    fn banked_image_opens_without_a_banner() {
        let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations");
        if !corpus.is_dir() {
            return;
        }
        for rel in ["CQAB1/roms/XDT2.BIN", "NGIC9/roms/12AF_NGIC9A5.256k.bin"] {
            let rom = crate::machine::Rom::from_path(corpus.join(rel)).expect("in the corpus");
            let (name, size) = (rom.name.clone(), rom.image.len());
            let mut m = crate::test_library::machine();
            m.load(rom).unwrap();
            assert!(rom_size_notice(&name, size, m.cpu().and_then(|c| c.bus.image.as_ref())).is_none(), "{rel}");
            assert!(m.periph_view().unwrap().expander.is_some(), "{rel}: the State pane shows the expander");
        }
    }

    /// A tick gpui refuses while the view lives (a window drag, a native dialog) is skipped, not
    /// the end of the run loop; only a dropped view ends it.
    #[test]
    fn run_loop_outlives_a_refused_tick() {
        let busy: Result<(), &str> = Err("window not found");
        assert_eq!(tick_flow(&Ok::<(), &str>(()), true), TickFlow::Again);
        assert_eq!(tick_flow(&busy, true), TickFlow::Skip);
        assert_eq!(tick_flow(&busy, false), TickFlow::Stop);
    }

    /// §3.1: the run state and the stop reason live in the run chip, coloured by severity.
    #[test]
    fn run_chip_states_and_stop_reasons() {
        let bp = StopReason::Breakpoint(Loc::at(0x2A1C));
        let ill = StopReason::Illegal { addr: Loc::at(0x2001), op: 0xC1 };
        let wd = StopReason::WatchdogReset { at: Loc::at(0x2002) };
        // A multi-bank image names the bank.
        assert_eq!(StopReason::Breakpoint(Loc::in_bank(1, 0x2155)).to_string(), "Breakpoint at 1:2155");
        assert_eq!(run_chip(false, RunState::Stopped(bp)), ("No ROM".into(), None));
        assert_eq!(run_chip(true, RunState::Running), ("Running".into(), None));
        assert_eq!(run_chip(true, RunState::Paused), ("Paused".into(), None));
        assert_eq!(run_chip(true, RunState::Stopped(bp)), ("Stopped  Breakpoint at 2A1C".into(), Some(Role::Error)));
        assert_eq!(run_chip(true, RunState::Stopped(ill)), ("Stopped  Illegal opcode C1 at 2001".into(), Some(Role::Error)));
        assert_eq!(run_chip(true, RunState::Stopped(wd)), ("Stopped  Watchdog reset at 2002".into(), Some(Role::Warn)));
        assert_eq!(run_chip(true, RunState::Stopped(StopReason::Unpowered)), ("Stopped  No power".into(), Some(Role::Warn)));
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
