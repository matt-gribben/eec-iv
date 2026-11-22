//! Routines: scripted engine and vehicle use (a cold start, a city drive, the self-tests) that
//! run against the emulated module on emulated time, with checks along the way.
//!
//! A routine is plain text, one step per line:
//!
//! ```text
//! name City drive
//! about Three stop-start cycles through the gears.
//! engine-temp 85          # °C (coolant and intake air)
//! start                   # crank; waits until the engine runs
//! wait 5                  # seconds of emulated time
//! repeat 3
//!   gear 1
//!   throttle 25 over 1    # percent, ramped over 1 s
//!   wait until mph >= 15 timeout 10
//!   gear 2
//!   ...
//! end
//! expect rpm 650..900
//! expect codes 11 10 11
//! ```
//!
//! Steps: `start`, `stop`, `throttle P [over S]`, `brake P [over S]`, `gear N|0-5`,
//! `hold RPM` / `hold off` (dyno), `rpm R [over S]`, `rollers MPH`, `ambient C`,
//! `engine-temp C`, `warmup RATE`, `sti ground|open`, `key cycle`,
//! `ignition auto|tfi|edis-4|edis-6|edis-8`, `spark-out open|connected` (the module's SPOUT or
//! SAW wire), `coil A-D open|ok` (all three put back when the routine ends), `wait S`,
//! `wait until SIGNAL OP VALUE [timeout S]`, `expect SIGNAL OP VALUE` (or `A..B`),
//! `expect SIGNAL` / `expect not SIGNAL` for flags, `expect codes C C ...`, `log TEXT`,
//! `repeat N` ... `end`, `name TEXT`, `about TEXT`. `#` starts a comment.
//!
//! Values are checked as the text is read: engine controls against the ranges of the session's
//! `engine` command (`engine::Control`), times must not be negative, and NaN and infinities are
//! refused. A routine has at most [`MAX_STEPS`] steps once `repeat` blocks are copied out.
//!
//! Signals: `rpm` (engine), `ecu-rpm`, `mph`, `ect` and `act` (°C), `ect-f` (°F),
//! `ecu-ect-f`, `throttle` (%), `airflow` (kg/h), `lambda` (mean of the banks), `lambse`,
//! `spark` (measured advance), `isc` (idle-air duty %), `torque` (N·m), `vbat`,
//! `spark-fired` (the advance the coils fired at), `spark-cmd` (the module's commanded advance,
//! the dashboard profile's `spark_adv`), `saw` (EDIS: SAW high time in the latest read window, µs);
//! flags `running`, `stalled`, `cranking`, `synced`, `closed-loop`, `ign-los` (the ignition is
//! on its limp-home timing), `msd` (EDIS multi-spark), `edis-synced` (an EDIS has crank sync).
//!
//! The runner is driven by a [`RoutineHost`]: the UI's machine, or [`BenchHost`] here for tests
//! and the command line.

use crate::cpu::{Cpu, Event};
use crate::engine::{A9lReadings, Control, EngineMode, EngineSim, IgnitionChoice};
use crate::ignition::{Faults, IgnitionKind};
use crate::harness::{self, InputModel, RunSummary};
use crate::periph::STATES_PER_SECOND;
use crate::phase::{self, PhaseProfile, PhaseReadout, PhaseTracker, Sampler, StartPhase};
use crate::power::{self, KeyCommand, KeyPosition, ModulePower, PowerEdge, Release};
use crate::sto::{PulseClass, StoBlock};
use std::fmt;

/// The routines that ship with the emulator: (file name, text).
pub const BUILTIN: &[(&str, &str)] = &[
    ("cold-start.routine", include_str!("../routines/cold-start.routine")),
    ("city-drive.routine", include_str!("../routines/city-drive.routine")),
    ("highway.routine", include_str!("../routines/highway.routine")),
    ("wot-pull.routine", include_str!("../routines/wot-pull.routine")),
    ("koeo.routine", include_str!("../routines/koeo.routine")),
    ("koer.routine", include_str!("../routines/koer.routine")),
    ("dyno-sweep.routine", include_str!("../routines/dyno-sweep.routine")),
    ("hot-restart.routine", include_str!("../routines/hot-restart.routine")),
    ("stall.routine", include_str!("../routines/stall.routine")),
    ("edis-los.routine", include_str!("../routines/edis-los.routine")),
];

/// The longest `start` waits for the engine to run.
const START_TIMEOUT_S: f64 = 10.0;
/// The longest `stop` waits for the engine to stop turning.
const STOP_TIMEOUT_S: f64 = 10.0;
/// `wait until` gives up after this long unless a timeout is given.
const DEFAULT_UNTIL_TIMEOUT_S: f64 = 60.0;
/// Most steps a routine may have once its `repeat` blocks are expanded. Steps that do not wait
/// all run in one poll, with no emulated time passing, so without a limit one routine could
/// keep the host busy (and allocate) for as long as it liked.
pub const MAX_STEPS: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Rpm,
    EcuRpm,
    Mph,
    Ect,
    EctF,
    EcuEctF,
    Act,
    Throttle,
    Airflow,
    Lambda,
    Lambse,
    Spark,
    Isc,
    Torque,
    Vbat,
    Running,
    Stalled,
    Cranking,
    Synced,
    ClosedLoop,
    Saw,
    SparkFired,
    SparkCmd,
    IgnLos,
    Msd,
    EdisSynced,
}

impl Signal {
    const NAMES: [(&'static str, Signal); 26] = [
        ("rpm", Signal::Rpm),
        ("ecu-rpm", Signal::EcuRpm),
        ("mph", Signal::Mph),
        ("ect", Signal::Ect),
        ("ect-f", Signal::EctF),
        ("ecu-ect-f", Signal::EcuEctF),
        ("act", Signal::Act),
        ("throttle", Signal::Throttle),
        ("airflow", Signal::Airflow),
        ("lambda", Signal::Lambda),
        ("lambse", Signal::Lambse),
        ("spark", Signal::Spark),
        ("isc", Signal::Isc),
        ("torque", Signal::Torque),
        ("vbat", Signal::Vbat),
        ("running", Signal::Running),
        ("stalled", Signal::Stalled),
        ("cranking", Signal::Cranking),
        ("synced", Signal::Synced),
        ("closed-loop", Signal::ClosedLoop),
        ("saw", Signal::Saw),
        ("spark-fired", Signal::SparkFired),
        ("spark-cmd", Signal::SparkCmd),
        ("ign-los", Signal::IgnLos),
        ("msd", Signal::Msd),
        ("edis-synced", Signal::EdisSynced),
    ];

    fn parse(s: &str) -> Option<Signal> {
        Signal::NAMES.iter().find(|(n, _)| *n == s).map(|&(_, sig)| sig)
    }

    pub fn name(self) -> &'static str {
        Signal::NAMES.iter().find(|(_, s)| *s == self).map_or("?", |(n, _)| n)
    }

    /// Read from the module's RAM, so available without the engine simulator.
    fn module_only(self) -> bool {
        matches!(self, Signal::EcuRpm | Signal::EcuEctF | Signal::Lambse | Signal::Synced | Signal::ClosedLoop | Signal::SparkCmd)
    }

    fn is_flag(self) -> bool {
        matches!(self, Signal::Running | Signal::Stalled | Signal::Cranking | Signal::Synced | Signal::ClosedLoop | Signal::IgnLos | Signal::Msd | Signal::EdisSynced)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmp {
    Lt(f64),
    Le(f64),
    Gt(f64),
    Ge(f64),
    Eq(f64),
    Range(f64, f64),
    /// A flag is set (or, with `false`, clear).
    Is(bool),
}

impl Cmp {
    fn test(self, v: f64) -> bool {
        match self {
            Cmp::Lt(x) => v < x,
            Cmp::Le(x) => v <= x,
            Cmp::Gt(x) => v > x,
            Cmp::Ge(x) => v >= x,
            Cmp::Eq(x) => (v - x).abs() < 1e-9,
            Cmp::Range(a, b) => v >= a && v <= b,
            Cmp::Is(b) => (v != 0.0) == b,
        }
    }
}

impl fmt::Display for Cmp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Cmp::Lt(x) => write!(f, "< {x}"),
            Cmp::Le(x) => write!(f, "<= {x}"),
            Cmp::Gt(x) => write!(f, "> {x}"),
            Cmp::Ge(x) => write!(f, ">= {x}"),
            Cmp::Eq(x) => write!(f, "== {x}"),
            Cmp::Range(a, b) => write!(f, "in {a}..{b}"),
            Cmp::Is(true) => write!(f, "set"),
            Cmp::Is(false) => write!(f, "clear"),
        }
    }
}

/// A control the routine can ramp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ramp {
    Throttle,
    Brake,
    Rpm,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Start,
    Stop,
    Set { what: Ramp, to: f64, over: f64 },
    Gear(u8),
    Hold(Option<f64>),
    Rollers(f64),
    Ambient(f64),
    EngineTemp(f64),
    Warmup(f64),
    Sti(bool),
    KeyCycle,
    /// The ignition module (`auto`: from the calibration).
    Ignition(IgnitionChoice),
    /// The module's spark output wire: true = disconnected.
    SparkOut(bool),
    /// Coil `coil` (A = 0) open (true) or good.
    Coil { coil: u8, open: bool },
    Wait(f64),
    WaitUntil { signal: Signal, cmp: Cmp, timeout: f64 },
    Expect { signal: Signal, cmp: Cmp },
    ExpectCodes(Vec<u16>),
    Log(String),
}

/// One step, with the source line it came from (1-based).
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub line: usize,
    pub action: Action,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Routine {
    pub name: String,
    pub about: String,
    /// Steps in run order (`repeat` blocks are expanded).
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

/// A finite number (`nan`, `inf` and `infinity` are refused).
fn num(line: usize, s: Option<&str>, what: &str) -> Result<f64, ParseError> {
    let s = s.ok_or_else(|| ParseError { line, message: format!("missing {what}") })?;
    match s.parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(v),
        _ => Err(ParseError { line, message: format!("{what}: '{s}' is not a finite number") }),
    }
}

/// A duration in seconds: finite and not negative.
fn seconds(line: usize, s: Option<&str>, what: &str) -> Result<f64, ParseError> {
    let v = num(line, s, what)?;
    if v < 0.0 {
        return Err(ParseError { line, message: format!("{what} must not be negative, not {v}") });
    }
    Ok(v)
}

/// A value for an engine control, in the range the session's `engine` command accepts.
fn control_value(line: usize, s: Option<&str>, c: Control) -> Result<f64, ParseError> {
    let v = num(line, s, keyword(c))?;
    // `Control::name` is also a session key (`warmup_rate`); a routine names the control by its
    // keyword.
    c.check(v).map_err(|message| ParseError { line, message: message.replacen(c.name(), keyword(c), 1) })
}

/// The routine keyword for a control, where it differs from [`Control::name`].
fn keyword(c: Control) -> &'static str {
    match c {
        Control::WarmupRate => "warmup",
        c => c.name(),
    }
}

/// `OP VALUE`, `A..B`, or nothing (a flag must be set).
fn parse_cmp(line: usize, signal: Signal, words: &[&str], negate: bool) -> Result<(Cmp, usize), ParseError> {
    if signal.is_flag() {
        return Ok((Cmp::Is(!negate), 0));
    }
    let err = |m: String| ParseError { line, message: m };
    let first = words.first().ok_or_else(|| err(format!("{} needs a comparison, e.g. '>= 30' or '650..900'", signal.name())))?;
    if let Some((a, b)) = first.split_once("..") {
        let (a, b) = (num(line, Some(a), "range start")?, num(line, Some(b), "range end")?);
        return Ok((Cmp::Range(a.min(b), a.max(b)), 1));
    }
    let v = num(line, words.get(1).copied(), "value")?;
    let cmp = match *first {
        "<" => Cmp::Lt(v),
        "<=" => Cmp::Le(v),
        ">" => Cmp::Gt(v),
        ">=" => Cmp::Ge(v),
        "==" | "=" => Cmp::Eq(v),
        op => return Err(err(format!("unknown comparison '{op}' (use <, <=, >, >=, == or A..B)"))),
    };
    Ok((cmp, 2))
}

fn parse_signal(line: usize, s: Option<&str>) -> Result<Signal, ParseError> {
    let s = s.ok_or_else(|| ParseError { line, message: "missing signal".into() })?;
    Signal::parse(s).ok_or_else(|| ParseError {
        line,
        message: format!("unknown signal '{s}' (known: {})", Signal::NAMES.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")),
    })
}

/// `[over S]` at `words[i..]`.
fn parse_over(line: usize, words: &[&str]) -> Result<f64, ParseError> {
    match words {
        [] => Ok(0.0),
        ["over", s] => seconds(line, Some(s), "ramp time"),
        _ => Err(ParseError { line, message: format!("unexpected '{}' (expected 'over SECONDS')", words.join(" ")) }),
    }
}

pub fn parse(text: &str) -> Result<Routine, ParseError> {
    let mut routine = Routine::default();
    // Stack of (repeat count, steps collected inside the block, line of `repeat`).
    let mut blocks: Vec<(usize, Vec<Step>, usize)> = vec![(1, Vec::new(), 0)];
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let content = raw.split('#').next().unwrap_or("").trim();
        if content.is_empty() {
            continue;
        }
        let words: Vec<&str> = content.split_whitespace().collect();
        let rest = || content[words[0].len()..].trim().to_string();
        let err = |m: String| ParseError { line, message: m };
        let action = match words[0] {
            "name" => {
                routine.name = rest();
                continue;
            }
            "about" => {
                if !routine.about.is_empty() {
                    routine.about.push(' ');
                }
                routine.about.push_str(&rest());
                continue;
            }
            "repeat" => {
                let n = num(line, words.get(1).copied(), "repeat count")?;
                if n < 1.0 || n.fract() != 0.0 {
                    return Err(err("repeat count must be a whole number of at least 1".into()));
                }
                blocks.push((n as usize, Vec::new(), line));
                continue;
            }
            "end" => {
                if blocks.len() < 2 {
                    return Err(err("'end' without 'repeat'".into()));
                }
                let (n, steps, _) = blocks.pop().unwrap();
                let outer = &mut blocks.last_mut().unwrap().1;
                // Checked before anything is copied: `repeat 1000000000` must fail at once.
                let total = steps.len().checked_mul(n).and_then(|t| t.checked_add(outer.len()));
                if total.is_none_or(|t| t > MAX_STEPS) {
                    return Err(err(format!("More than {MAX_STEPS} steps")));
                }
                if !steps.is_empty() {
                    for _ in 0..n {
                        outer.extend(steps.iter().cloned());
                    }
                }
                continue;
            }
            "start" => Action::Start,
            "stop" => Action::Stop,
            "throttle" | "brake" => {
                let c = if words[0] == "throttle" { Control::Throttle } else { Control::Brake };
                let to = control_value(line, words.get(1).copied(), c)?;
                let what = if words[0] == "throttle" { Ramp::Throttle } else { Ramp::Brake };
                Action::Set { what, to: to / 100.0, over: parse_over(line, &words[2..])? }
            }
            "rpm" => Action::Set { what: Ramp::Rpm, to: control_value(line, words.get(1).copied(), Control::Rpm)?, over: parse_over(line, &words[2..])? },
            "gear" => match words.get(1).copied() {
                Some("N" | "n" | "neutral" | "0") => Action::Gear(0),
                Some(g) => match g.parse::<u8>() {
                    Ok(g @ 1..=5) => Action::Gear(g),
                    _ => return Err(err(format!("gear '{g}': use N or 1-5"))),
                },
                None => return Err(err("missing gear (N or 1-5)".into())),
            },
            "hold" => match words.get(1).copied() {
                Some("off") => Action::Hold(None),
                _ => Action::Hold(Some(control_value(line, words.get(1).copied(), Control::Rpm)?)),
            },
            "rollers" => Action::Rollers(control_value(line, words.get(1).copied(), Control::Mph)?),
            "ambient" => Action::Ambient(control_value(line, words.get(1).copied(), Control::Ambient)?),
            "engine-temp" => Action::EngineTemp(control_value(line, words.get(1).copied(), Control::Temperature)?),
            "warmup" => Action::Warmup(control_value(line, words.get(1).copied(), Control::WarmupRate)?),
            "sti" => match words.get(1).copied() {
                Some("ground" | "grounded" | "on") => Action::Sti(true),
                Some("open" | "off") => Action::Sti(false),
                _ => return Err(err("sti: use 'sti ground' or 'sti open'".into())),
            },
            "key" if words.get(1) == Some(&"cycle") => Action::KeyCycle,
            "ignition" => match words.get(1).copied().and_then(IgnitionChoice::parse) {
                Some(i) => Action::Ignition(i),
                None => return Err(err("ignition: use auto, tfi, edis-4, edis-6 or edis-8".into())),
            },
            "spark-out" => match words.get(1).copied() {
                Some("open" | "disconnected" | "off") => Action::SparkOut(true),
                Some("connected" | "on") => Action::SparkOut(false),
                _ => return Err(err("spark-out: use 'spark-out open' or 'spark-out connected'".into())),
            },
            "coil" => {
                let coil = match words.get(1).copied() {
                    Some(c @ ("A" | "B" | "C" | "D" | "a" | "b" | "c" | "d")) => c.to_ascii_uppercase().as_bytes()[0] - b'A',
                    _ => return Err(err("coil: name it A, B, C or D, e.g. 'coil B open'".into())),
                };
                match words.get(2).copied() {
                    Some("open") => Action::Coil { coil, open: true },
                    Some("ok" | "closed") => Action::Coil { coil, open: false },
                    _ => return Err(err("coil: use 'coil B open' or 'coil B ok'".into())),
                }
            }
            "wait" if words.get(1) == Some(&"until") => {
                let signal = parse_signal(line, words.get(2).copied())?;
                let negate = false;
                let (cmp, used) = parse_cmp(line, signal, &words[3..], negate)?;
                let tail = &words[3 + used..];
                let timeout = match tail {
                    [] => DEFAULT_UNTIL_TIMEOUT_S,
                    ["timeout", s] => seconds(line, Some(s), "timeout")?,
                    _ => return Err(err(format!("unexpected '{}' (expected 'timeout SECONDS')", tail.join(" ")))),
                };
                Action::WaitUntil { signal, cmp, timeout }
            }
            "wait" => Action::Wait(seconds(line, words.get(1).copied(), "seconds")?),
            "expect" if words.get(1) == Some(&"codes") => {
                let codes = words[2..]
                    .iter()
                    .map(|w| w.parse::<u16>().map_err(|_| err(format!("code '{w}' is not a number"))))
                    .collect::<Result<Vec<_>, _>>()?;
                if codes.is_empty() {
                    return Err(err("expect codes needs at least one code".into()));
                }
                Action::ExpectCodes(codes)
            }
            "expect" => {
                let negate = words.get(1) == Some(&"not");
                let at = if negate { 2 } else { 1 };
                let signal = parse_signal(line, words.get(at).copied())?;
                if negate && !signal.is_flag() {
                    return Err(err(format!("'not' only applies to flags; {} is a number", signal.name())));
                }
                let (cmp, used) = parse_cmp(line, signal, &words[at + 1..], negate)?;
                if words.len() > at + 1 + used {
                    return Err(err(format!("unexpected '{}'", words[at + 1 + used..].join(" "))));
                }
                Action::Expect { signal, cmp }
            }
            "log" => Action::Log(rest()),
            w => return Err(err(format!("unknown step '{w}'"))),
        };
        let current = &mut blocks.last_mut().unwrap().1;
        if current.len() >= MAX_STEPS {
            return Err(err(format!("More than {MAX_STEPS} steps")));
        }
        current.push(Step { line, action });
    }
    if blocks.len() > 1 {
        let (_, _, line) = blocks.last().unwrap();
        return Err(ParseError { line: *line, message: "'repeat' without 'end'".into() });
    }
    routine.steps = blocks.pop().unwrap().1;
    if routine.name.is_empty() {
        routine.name = "Untitled".into();
    }
    Ok(routine)
}

/// What a routine runs against.
pub trait RoutineHost {
    /// Emulated time, seconds.
    fn now_s(&self) -> f64;
    /// The engine simulator, if it is the vehicle.
    fn engine(&mut self) -> Option<&mut EngineSim>;
    /// The module's own view, from its RAM through the dashboard profile (`None` without one).
    fn readings(&self) -> Option<A9lReadings>;
    /// Ground or open STI (the self-test profile's pin; nothing without one).
    fn set_sti(&mut self, grounded: bool);
    fn key_cycle(&mut self) -> Result<(), String>;
    /// STO blocks decoded since the last load, reset or key cycle.
    fn codes(&mut self) -> Vec<StoBlock>;
    /// Turn the ignition key ([`crate::power::apply_key`] on a host with module power). Off and
    /// Acc power the module off, so they need a key-cycle profile.
    fn set_key(&mut self, _position: KeyPosition, _release: Release) -> Result<(), String> {
        Err("No key switch".into())
    }
    /// The start phase now (`None` on a host without module power).
    fn phase(&self) -> Option<PhaseReadout> {
        None
    }
    /// The phase changes since the module last powered up, as (emulated seconds, phase).
    fn phase_history(&self) -> Vec<(f64, StartPhase)> {
        Vec::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogKind {
    Step,
    Info,
    Pass,
    Fail,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogEntry {
    /// Emulated time, seconds since the routine started.
    pub t: f64,
    pub line: usize,
    pub kind: LogKind,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RunStatus {
    Running,
    Finished,
    /// Stopped early: a step could not run (e.g. the engine did not start).
    Aborted(String),
}

/// What the current step is waiting for.
#[derive(Clone, Debug)]
enum Pending {
    None,
    Until(f64),
    Condition { signal: Signal, cmp: Cmp, deadline: f64, abort_on_timeout: bool },
    Ramp { what: Ramp, from: f64, to: f64, t0: f64, t1: f64 },
}

/// What a routine logs, and ends with, when it needs the engine and the vehicle is not Engine.
pub const REQUIRES_ENGINE: &str = "Requires Engine vehicle";
/// A value that is not available, as a log line shows it.
pub const NO_VALUE: &str = "--";

/// A routine being run.
pub struct RoutineRun {
    pub routine: Routine,
    /// Index of the next step to start.
    pub next: usize,
    pub status: RunStatus,
    pub log: Vec<LogEntry>,
    pub passed: usize,
    pub failed: usize,
    t0: Option<f64>,
    pending: Pending,
    /// Line of the step in progress (for display).
    pub current_line: usize,
    /// STI is grounded by this routine (released if it ends early).
    sti_held: bool,
    /// The warm-up rate the routine found, if it changed it (put back when it ends).
    warmup_was: Option<f64>,
    /// The ignition fault switches and ignition choice the routine found, if it changed them
    /// (put back when it ends, so a stopped routine does not leave a wire pulled).
    faults_was: Option<Faults>,
    ignition_was: Option<IgnitionChoice>,
}

impl RoutineRun {
    pub fn new(routine: Routine) -> RoutineRun {
        RoutineRun {
            routine,
            next: 0,
            status: RunStatus::Running,
            log: Vec::new(),
            passed: 0,
            failed: 0,
            t0: None,
            pending: Pending::None,
            current_line: 0,
            sti_held: false,
            warmup_was: None,
            faults_was: None,
            ignition_was: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.status == RunStatus::Running
    }

    /// Fraction of steps started, 0-1.
    pub fn progress(&self) -> f64 {
        if self.routine.steps.is_empty() { 1.0 } else { self.next as f64 / self.routine.steps.len() as f64 }
    }

    fn push(&mut self, t: f64, line: usize, kind: LogKind, text: String) {
        match kind {
            LogKind::Pass => self.passed += 1,
            LogKind::Fail => self.failed += 1,
            _ => {}
        }
        self.log.push(LogEntry { t, line, kind, text });
    }

    /// Stop the routine (the vehicle is left as it is).
    pub fn cancel(&mut self, host: &mut dyn RoutineHost) {
        if self.is_running() {
            let t = host.now_s() - self.t0.unwrap_or(host.now_s());
            self.push(t, self.current_line, LogKind::Info, "stopped by the user".into());
            self.end(host, RunStatus::Aborted("stopped by the user".into()));
        }
    }

    /// Ends the run, putting back what it should not leave behind: a grounded STI (the module
    /// would stay in self-test), a sped-up warm-up, ignition faults and a forced ignition.
    /// Throttle, gear and the rest stay as they are, like a driver taking their hands off.
    pub fn end(&mut self, host: &mut dyn RoutineHost, status: RunStatus) {
        if self.sti_held {
            host.set_sti(false);
            self.sti_held = false;
        }
        if let (Some(rate), Some(e)) = (self.warmup_was.take(), host.engine()) {
            e.ctl.warmup_rate = rate;
        }
        if let (Some(f), Some(e)) = (self.faults_was.take(), host.engine()) {
            e.ctl.faults = f;
        }
        if let (Some(i), Some(e)) = (self.ignition_was.take(), host.engine()) {
            e.ctl.ignition = i;
        }
        self.status = status;
    }

    /// Advance the routine: finish or update the step in progress, then start steps until one
    /// has to wait. Call between short runs of the emulator (a few tens of ms of emulated time).
    pub fn poll(&mut self, host: &mut dyn RoutineHost) {
        if !self.is_running() {
            return;
        }
        let now = host.now_s();
        let t0 = *self.t0.get_or_insert(now);
        let t = now - t0;
        if host.engine().is_none() && self.routine.needs_engine() {
            self.push(t, 0, LogKind::Fail, REQUIRES_ENGINE.into());
            self.end(host, RunStatus::Aborted(REQUIRES_ENGINE.into()));
            return;
        }
        // The step in progress.
        match self.pending.clone() {
            Pending::None => {}
            Pending::Until(end) => {
                if now < end {
                    return;
                }
            }
            Pending::Ramp { what, from, to, t0: r0, t1 } => {
                let k = if t1 > r0 { ((now - r0) / (t1 - r0)).clamp(0.0, 1.0) } else { 1.0 };
                set_control(host, what, from + (to - from) * k);
                if k < 1.0 {
                    return;
                }
            }
            Pending::Condition { signal, cmp, deadline, abort_on_timeout } => {
                if let Some(v) = value(host, signal) {
                    if cmp.test(v) {
                        self.pending = Pending::None;
                    }
                }
                if !matches!(self.pending, Pending::None) {
                    if now < deadline {
                        return;
                    }
                    let shown = value(host, signal).map_or(NO_VALUE.into(), |v| format!("{v:.1}"));
                    let msg = format!("Timeout: {} {cmp} ({shown})", signal.name());
                    self.push(t, self.current_line, LogKind::Fail, msg.clone());
                    if abort_on_timeout {
                        self.end(host, RunStatus::Aborted(msg));
                        return;
                    }
                }
            }
        }
        self.pending = Pending::None;
        // Start steps until one waits.
        while let Some(step) = self.routine.steps.get(self.next).cloned() {
            self.next += 1;
            self.current_line = step.line;
            if self.start_step(host, &step, now, t) {
                return;
            }
            if !self.is_running() {
                return;
            }
        }
        self.end(host, RunStatus::Finished);
        let summary = if self.failed == 0 {
            format!("Finished: {} passed", self.passed)
        } else {
            format!("Finished: {} passed, {} failed", self.passed, self.failed)
        };
        let kind = if self.failed == 0 { LogKind::Pass } else { LogKind::Fail };
        self.log.push(LogEntry { t, line: 0, kind, text: summary });
    }

    /// Starts `step`; returns true if it has to wait.
    fn start_step(&mut self, host: &mut dyn RoutineHost, step: &Step, now: f64, t: f64) -> bool {
        let line = step.line;
        let note = |r: &mut RoutineRun, s: String| r.push(t, line, LogKind::Step, s);
        match &step.action {
            Action::Start => {
                if let Some(e) = host.engine() {
                    if e.ctl.mode != EngineMode::Run {
                        e.ctl.mode = EngineMode::Crank;
                    }
                }
                note(self, "start: cranking".into());
                self.pending = Pending::Condition { signal: Signal::Running, cmp: Cmp::Is(true), deadline: now + START_TIMEOUT_S, abort_on_timeout: true };
                return true;
            }
            Action::Stop => {
                let Some(e) = host.engine() else {
                    note(self, "stop: no engine".into());
                    return false;
                };
                e.ctl.mode = EngineMode::Off;
                note(self, "stop: engine off".into());
                self.pending = Pending::Condition { signal: Signal::Rpm, cmp: Cmp::Lt(1.0), deadline: now + STOP_TIMEOUT_S, abort_on_timeout: false };
                return true;
            }
            &Action::Set { what, to, over } => {
                let from = control(host, what);
                let shown = if what == Ramp::Rpm { format!("{to:.0}") } else { format!("{:.0} %", to * 100.0) };
                let name = match what {
                    Ramp::Throttle => "throttle",
                    Ramp::Brake => "brake",
                    Ramp::Rpm => "rpm",
                };
                note(self, if over > 0.0 { format!("{name} {shown} over {over} s") } else { format!("{name} {shown}") });
                if over > 0.0 {
                    self.pending = Pending::Ramp { what, from, to, t0: now, t1: now + over };
                    return true;
                }
                set_control(host, what, to);
            }
            &Action::Gear(g) => {
                if let Some(e) = host.engine() {
                    e.ctl.gear = g;
                }
                note(self, if g == 0 { "gear N".into() } else { format!("gear {g}") });
            }
            &Action::Hold(h) => {
                if let Some(e) = host.engine() {
                    match h {
                        Some(r) => {
                            e.ctl.hold_rpm = true;
                            e.ctl.rpm = r;
                        }
                        None => e.ctl.hold_rpm = false,
                    }
                }
                note(self, h.map_or("Dyno off".into(), |r| format!("Dyno {r:.0} rpm")));
            }
            &Action::Rollers(m) => {
                if let Some(e) = host.engine() {
                    e.ctl.mph = m;
                }
                note(self, format!("rollers {m} mph"));
            }
            &Action::Ambient(c) => {
                if let Some(e) = host.engine() {
                    e.ctl.ambient_c = c;
                }
                note(self, format!("ambient {c} °C"));
            }
            &Action::EngineTemp(c) => {
                if let Some(e) = host.engine() {
                    e.set_temperature(c);
                }
                note(self, format!("engine at {c} °C"));
            }
            &Action::Warmup(r) => {
                if let Some(e) = host.engine() {
                    self.warmup_was.get_or_insert(e.ctl.warmup_rate);
                    e.ctl.warmup_rate = r.max(0.0);
                }
                note(self, format!("warm-up rate {r}x"));
            }
            &Action::Sti(g) => {
                host.set_sti(g);
                self.sti_held = g;
                note(self, if g { "STI grounded".into() } else { "STI open".into() });
            }
            &Action::Ignition(i) => {
                if let Some(e) = host.engine() {
                    self.ignition_was.get_or_insert(e.ctl.ignition);
                    e.ctl.ignition = i;
                }
                note(self, format!("ignition {}", i.name()));
            }
            &Action::SparkOut(open) => {
                if let Some(e) = host.engine() {
                    self.faults_was.get_or_insert(e.ctl.faults);
                    e.ctl.faults.spark_out_open = open;
                }
                note(self, if open { "spark output disconnected".into() } else { "spark output connected".into() });
            }
            &Action::Coil { coil, open } => {
                let name = (b'A' + coil) as char;
                if let Some(e) = host.engine() {
                    // A coil the ignition does not have: the switch would do nothing, and a later
                    // check on misfires or torque would mislead. Fail the step instead.
                    let kind = e.ignition_kind_for(e.ctl.ignition);
                    if coil >= kind.coils() {
                        let has = match kind.coils() {
                            1 => "coil A only".to_string(),
                            n => format!("coils A-{} only", (b'A' + n - 1) as char),
                        };
                        self.push(t, line, LogKind::Fail, format!("coil {name}: the {} has {has}", kind.name()));
                        return false;
                    }
                    self.faults_was.get_or_insert(e.ctl.faults);
                    if open {
                        e.ctl.faults.coil_open |= 1 << coil;
                    } else {
                        e.ctl.faults.coil_open &= !(1 << coil);
                    }
                }
                note(self, if open { format!("coil {name} open") } else { format!("coil {name} ok") });
            }
            Action::KeyCycle => match host.key_cycle() {
                Ok(()) => note(self, "key cycle".into()),
                Err(e) => {
                    self.push(t, line, LogKind::Fail, format!("key cycle: {e}"));
                    self.end(host, RunStatus::Aborted(e));
                }
            },
            &Action::Wait(s) => {
                note(self, format!("wait {s} s"));
                self.pending = Pending::Until(now + s);
                return true;
            }
            &Action::WaitUntil { signal, cmp, timeout } => {
                note(self, format!("wait until {} {cmp}", signal.name()));
                self.pending = Pending::Condition { signal, cmp, deadline: now + timeout, abort_on_timeout: false };
                return true;
            }
            &Action::Expect { signal, cmp } => match value(host, signal) {
                Some(v) if cmp.test(v) => self.push(t, line, LogKind::Pass, format!("{} {cmp}: {}", signal.name(), shown(signal, v))),
                Some(v) => self.push(t, line, LogKind::Fail, format!("{} {cmp}: {}", signal.name(), shown(signal, v))),
                None => self.push(t, line, LogKind::Fail, format!("{} {cmp}: not available", signal.name())),
            },
            Action::ExpectCodes(want) => {
                let blocks = host.codes();
                let got = blocks.iter().rev().find(|b| b.class == PulseClass::Fast && !b.codes.is_empty()).map(|b| b.codes.clone());
                let want_s = want.iter().map(u16::to_string).collect::<Vec<_>>().join(" ");
                match got {
                    Some(c) if &c == want => self.push(t, line, LogKind::Pass, format!("codes {want_s}")),
                    Some(c) => {
                        let got_s = c.iter().map(u16::to_string).collect::<Vec<_>>().join(" ");
                        self.push(t, line, LogKind::Fail, format!("codes: wanted {want_s}, got {got_s}"))
                    }
                    None => self.push(t, line, LogKind::Fail, format!("codes: wanted {want_s}, none sent")),
                }
            }
            Action::Log(s) => self.push(t, line, LogKind::Info, s.clone()),
        }
        false
    }
}

impl Routine {
    /// Whether any step needs the engine simulator as the vehicle.
    pub fn needs_engine(&self) -> bool {
        self.steps.iter().any(|s| needs_engine(&s.action))
    }

    /// Whether any step grounds or opens STI or expects trouble codes (a self-test profile).
    pub fn uses_self_test(&self) -> bool {
        self.steps.iter().any(|s| matches!(s.action, Action::Sti(_) | Action::ExpectCodes(_)))
    }

    /// Whether any step is a key cycle (a key-cycle profile).
    pub fn uses_key_cycle(&self) -> bool {
        self.steps.iter().any(|s| matches!(s.action, Action::KeyCycle))
    }
}

/// Steps that mean nothing without the engine simulator. (`stop` does nothing without one, so a
/// self-test routine that starts with it also runs on the bench.)
fn needs_engine(a: &Action) -> bool {
    match a {
        Action::Stop | Action::Sti(_) | Action::KeyCycle | Action::Wait(_) | Action::ExpectCodes(_) | Action::Log(_) => false,
        Action::WaitUntil { signal, .. } | Action::Expect { signal, .. } => !signal.module_only(),
        _ => true,
    }
}

fn shown(signal: Signal, v: f64) -> String {
    if signal.is_flag() { if v != 0.0 { "set".into() } else { "clear".into() } } else { format!("{v:.1}") }
}

fn control(host: &mut dyn RoutineHost, what: Ramp) -> f64 {
    host.engine().map_or(0.0, |e| match what {
        Ramp::Throttle => e.ctl.throttle,
        Ramp::Brake => e.ctl.brake,
        Ramp::Rpm => e.ctl.rpm,
    })
}

fn set_control(host: &mut dyn RoutineHost, what: Ramp, v: f64) {
    if let Some(e) = host.engine() {
        match what {
            Ramp::Throttle => e.ctl.throttle = v,
            Ramp::Brake => e.ctl.brake = v,
            Ramp::Rpm => e.ctl.rpm = v,
        }
    }
}

/// Current value of `signal` (flags are 1 or 0).
pub fn value(host: &mut dyn RoutineHost, signal: Signal) -> Option<f64> {
    let r = host.readings();
    let flag = |b: bool| if b { 1.0 } else { 0.0 };
    match signal {
        Signal::EcuRpm => return r.map(|r| r.rpm),
        Signal::EcuEctF => return r.map(|r| r.ect_f),
        Signal::Lambse => return r.map(|r| r.lambse1),
        Signal::Synced => return r.map(|r| flag(r.synced)),
        Signal::ClosedLoop => return r.map(|r| flag(r.closed_loop)),
        Signal::SparkCmd => return r.map(|r| r.spark_adv),
        _ => {}
    }
    let e = host.engine()?;
    let s = &e.state;
    Some(match signal {
        Signal::Rpm => s.rpm,
        Signal::Mph => s.mph,
        Signal::Ect => s.ect_c,
        Signal::EctF => s.ect_c * 1.8 + 32.0,
        Signal::Act => s.act_c,
        Signal::Throttle => e.ctl.throttle * 100.0,
        Signal::Airflow => s.airflow_kgh,
        Signal::Lambda => s.lambda.mean(),
        Signal::Spark => e.out.spark_adv?,
        Signal::Isc => e.out.isc_duty * 100.0,
        Signal::Torque => s.torque_nm,
        Signal::Vbat => s.vbat,
        Signal::Running => flag(e.ctl.mode == EngineMode::Run),
        Signal::Stalled => flag(s.stalled),
        Signal::Cranking => flag(e.ctl.mode == EngineMode::Crank),
        Signal::SparkFired => e.out.spark_adv?,
        Signal::Saw => e.ignition_status().saw_us?,
        Signal::IgnLos => flag(e.ignition_status().los),
        Signal::Msd => flag(e.ignition_status().msd),
        Signal::EdisSynced => {
            let st = e.ignition_status();
            flag(matches!(st.kind, IgnitionKind::Edis(_)) && st.synced)
        }
        _ => unreachable!("module signals handled above"),
    })
}

/// A module with the engine simulator, without the UI: for tests and `eec-run --routine`. It has
/// module power (the key starts On, powered) and the phase history, as the session does.
pub struct BenchHost {
    pub cpu: Cpu,
    pub engine: EngineSim,
    pub power: ModulePower,
    pub phase: PhaseTracker,
    /// The ledger's phase profile, when it declares one that resolves.
    phase_profile: Option<PhaseProfile>,
}

impl BenchHost {
    /// The STO log must cover a whole routine (the UI drains it after every run instead). With a
    /// key-cycle profile the key can power the module off (its Keep-Alive Memory range); without
    /// one the module never powers off.
    // Gate: CONSUMERS[key_cycle] "RoutineHost::set_key" (the KAM range Off and Acc need).
    pub fn new(mut cpu: Cpu, engine: EngineSim) -> BenchHost {
        cpu.bus.periph.lso_log_limit = 5_000_000;
        let l = engine.cfg.ledger.ledger();
        let power = ModulePower::new(l.profile.key_cycle.as_ref().map(|k| k.kam.clone()));
        let phase_profile = PhaseProfile::from_ledger(l).ok();
        BenchHost { cpu, engine, power, phase: PhaseTracker::default(), phase_profile }
    }

    /// Run `routine` to the end (or until `max_s` of emulated time), polling every 20 ms.
    pub fn run(&mut self, routine: Routine, max_s: f64) -> RoutineRun {
        let mut run = RoutineRun::new(routine);
        let end = self.now_s() + max_s;
        run.poll(self);
        while run.is_running() && self.now_s() < end {
            self.run_seconds(0.02);
            run.poll(self);
        }
        if run.is_running() {
            run.end(self, RunStatus::Aborted(format!("did not finish within {max_s} s")));
        }
        run
    }

    /// Run `seconds` of emulated time slot by slot ([`power::slot`]: the engine, the key and the
    /// module's power, then an instruction or unpowered time, then the phase sample). The run ends
    /// where [`ModulePower::run_end`] says, so runs sliced finer end where one run would.
    pub fn run_seconds(&mut self, seconds: f64) -> RunSummary {
        let end = self.power.run_end(self.cpu.states, seconds);
        let mut s = RunSummary::default();
        while self.cpu.states < end {
            let mut sampler = Sampler { tracker: &mut self.phase, profile: self.phase_profile.as_ref() };
            let slot = power::slot(&mut self.cpu, &mut self.engine, &mut self.power, Some(&mut sampler), Cpu::step);
            match slot.event {
                Some(Event::Illegal { .. }) => s.illegal += 1,
                Some(Event::WatchdogReset) => s.watchdog_resets += 1,
                _ => {}
            }
            s.instructions += slot.event.is_some() as u64;
            if slot.edge == Some(PowerEdge::On) {
                self.powered_up();
            }
        }
        self.power.ran(self.cpu.states, end);
        s
    }

    /// After a power-on edge: the engine lines up its output bookkeeping again, and the STO record
    /// restarts, as after a key cycle.
    fn powered_up(&mut self) {
        self.engine.power_on(&mut self.cpu);
        self.cpu.bus.periph.clear_lso_log();
    }
}

/// The engine's ledger gates the hooks as the session's does: readings need a dashboard profile
/// (always there, since `engine` requires it), STI and codes a self-test profile, key cycles and
/// key Off/Acc a key-cycle profile, and the strategy's phase a phase profile (estimated from the
/// engine without one).
impl RoutineHost for BenchHost {
    fn now_s(&self) -> f64 {
        self.cpu.bus.periph.states as f64 / STATES_PER_SECOND as f64
    }
    fn engine(&mut self) -> Option<&mut EngineSim> {
        Some(&mut self.engine)
    }
    // Gate: CONSUMERS[dashboard] "RoutineHost::readings".
    fn readings(&self) -> Option<A9lReadings> {
        // An unpowered module has no readings (its RAM is lost), not zeros.
        self.power.module_on().then(|| A9lReadings::read_with(self.engine.cfg.ledger.dashboard(), &self.cpu))
    }
    // Gate: CONSUMERS[self_test] "RoutineHost::set_sti".
    fn set_sti(&mut self, grounded: bool) {
        let Some(t) = self.engine.cfg.ledger.ledger().profile.self_test.as_ref() else { return };
        let p = &mut self.cpu.bus.periph;
        let m = 1u8 << t.sti_hsi;
        let pins = if grounded { p.hsi_pins() & !m } else { p.hsi_pins() | m };
        p.set_hsi_pins(pins);
    }
    /// The legacy zero-time key cycle; refused while the key is Off or Acc, before anything
    /// changes.
    // Gate: CONSUMERS[key_cycle] "RoutineHost::key_cycle".
    fn key_cycle(&mut self) -> Result<(), String> {
        let l = self.engine.cfg.ledger.ledger();
        let Some(k) = l.profile.key_cycle.as_ref() else {
            return Err(format!("key cycle needs a key-cycle profile, and {} has none", l.title()));
        };
        if !self.power.key().vpwr() {
            return Err("Ignition off".into());
        }
        self.engine.key_off(&mut self.cpu);
        power::key_cycle(&mut self.cpu, &mut self.power, k.kam.clone())?;
        self.cpu.bus.periph.clear_lso_log();
        Ok(())
    }
    // Gate: CONSUMERS[self_test] "RoutineHost::codes".
    fn codes(&mut self) -> Vec<StoBlock> {
        match self.engine.cfg.ledger.ledger().profile.self_test.as_ref() {
            Some(t) => harness::sto_blocks(&self.cpu, t.sto_bit),
            None => Vec::new(),
        }
    }
    // Gate: CONSUMERS[key_cycle] "RoutineHost::set_key" (Off and Acc only; On and Start need no KAM).
    fn set_key(&mut self, position: KeyPosition, release: Release) -> Result<(), String> {
        let l = self.engine.cfg.ledger.ledger();
        if !position.vpwr() && l.profile.key_cycle.as_ref().is_none() {
            return Err(format!("key {} needs a key-cycle profile, and {} has none", position.name(), l.title()));
        }
        let applied = power::apply_key(&mut self.power, Some(&mut self.engine), &mut self.cpu, &KeyCommand { position, release })?;
        if applied.edge == Some(PowerEdge::On) {
            self.powered_up();
        }
        Ok(())
    }
    // Gate: CONSUMERS[phase] "RoutineHost::phase" (Estimated without it).
    fn phase(&self) -> Option<PhaseReadout> {
        Some(phase::read(self.phase_profile.as_ref(), &self.cpu, &self.power, Some(&self.engine)))
    }
    fn phase_history(&self) -> Vec<(f64, StartPhase)> {
        self.phase.since_power_on(&self.power)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_steps_repeats_and_comments() {
        let r = parse(
            "name Test\nabout One\nabout two\n# comment\nstart\nrepeat 2\n  throttle 25 over 1.5  # ramp\n  repeat 2\n    gear 2\n  end\nend\nwait until mph >= 30 timeout 5\nexpect rpm 650..900\nexpect not stalled\nexpect codes 11 10 11\nhold 1500\nhold off\ngear N\nsti ground\nkey cycle\nlog hello there\n",
        )
        .unwrap();
        assert_eq!((r.name.as_str(), r.about.as_str()), ("Test", "One two"));
        let actions: Vec<_> = r.steps.iter().map(|s| s.action.clone()).collect();
        assert_eq!(actions.len(), 1 + 2 * (1 + 2) + 10);
        assert_eq!(actions[1], Action::Set { what: Ramp::Throttle, to: 0.25, over: 1.5 });
        assert_eq!(actions[2], Action::Gear(2));
        assert_eq!(r.steps[2].line, 9, "steps keep their source line");
        assert!(actions.contains(&Action::WaitUntil { signal: Signal::Mph, cmp: Cmp::Ge(30.0), timeout: 5.0 }));
        assert!(actions.contains(&Action::Expect { signal: Signal::Rpm, cmp: Cmp::Range(650.0, 900.0) }));
        assert!(actions.contains(&Action::Expect { signal: Signal::Stalled, cmp: Cmp::Is(false) }));
        assert!(actions.contains(&Action::ExpectCodes(vec![11, 10, 11])));
        assert!(actions.contains(&Action::Log("hello there".into())));
    }

    #[test]
    fn parse_errors_name_the_line() {
        for (text, line, part) in [
            ("start\nthrottle 120\n", 2, "0-100"),
            ("wait until speed > 3\n", 1, "unknown signal"),
            ("repeat 2\nstart\n", 1, "without 'end'"),
            ("end\n", 1, "without 'repeat'"),
            ("expect rpm ~ 3\n", 1, "unknown comparison"),
            ("expect not rpm\n", 1, "only applies to flags"),
            ("gear 7\n", 1, "N or 1-5"),
            ("fly\n", 1, "unknown step"),
        ] {
            let e = parse(text).unwrap_err();
            assert_eq!(e.line, line, "{text:?}");
            assert!(e.message.contains(part), "{text:?}: {}", e.message);
        }
    }

    /// Routine steps get the same ranges as the session's engine command (`engine::Control`), and
    /// no step takes NaN or an infinity.
    #[test]
    fn values_are_checked_like_the_engine_command() {
        for (text, part) in [
            ("hold nan\n", "not a finite number"),
            ("rpm inf\n", "not a finite number"),
            ("wait infinity\n", "not a finite number"),
            ("throttle NaN\n", "not a finite number"),
            ("expect rpm > nan\n", "not a finite number"),
            ("hold 1e9\n", "rpm must be 0-10000"),
            ("rpm 20000 over 2\n", "rpm must be 0-10000"),
            ("rollers -5\n", "mph must be 0-200"),
            ("ambient 500\n", "ambient must be -40 to 60"),
            ("engine-temp -100\n", "temperature must be -40 to 130"),
            ("warmup 1e6\n", "warmup must be 0-1000"),
            ("warmup -1\n", "warmup must be 0-1000"),
            ("brake 101\n", "brake must be 0-100"),
            ("wait -1\n", "must not be negative"),
            ("throttle 10 over -2\n", "must not be negative"),
            ("wait until rpm > 3 timeout -1\n", "must not be negative"),
        ] {
            let e = parse(text).unwrap_err();
            assert!(e.message.contains(part), "{text:?}: {}", e.message);
        }
        // The limits themselves are accepted.
        parse("hold 10000\nrollers 200\nambient -40\nengine-temp 130\nwarmup 1000\nwait 0\n").unwrap();
    }

    /// `repeat` cannot expand a routine past MAX_STEPS, however it is nested, and a huge count
    /// over an empty block returns at once instead of looping.
    #[test]
    fn repeats_are_limited() {
        for text in ["repeat 100001\nlog x\nend\n", "repeat 1000\nrepeat 1000\nwait 1\nend\nend\n", "repeat 1e300\nlog x\nend\n", "repeat 50000\nlog a\nlog b\nend\nlog c\n"] {
            let e = parse(text).unwrap_err();
            assert!(e.message.contains(&format!("More than {MAX_STEPS} steps")), "{text:?}: {}", e.message);
        }
        let t = std::time::Instant::now();
        assert!(parse("repeat 1e18\nend\n").unwrap().steps.is_empty());
        assert!(t.elapsed().as_secs_f64() < 1.0, "an empty block is not iterated");
        assert_eq!(parse("repeat 100000\nlog x\nend\n").unwrap().steps.len(), MAX_STEPS);
    }

    #[test]
    fn ignition_steps_parse() {
        let r = parse("ignition edis-6\nignition auto\nspark-out open\nspark-out connected\ncoil b open\ncoil B ok\nexpect ign-los\nexpect saw 64..1792\nexpect spark-cmd 0..45\nexpect not edis-synced\n").unwrap();
        let actions: Vec<_> = r.steps.iter().map(|s| s.action.clone()).collect();
        assert_eq!(actions[..6], [
            Action::Ignition(IgnitionChoice::Edis6),
            Action::Ignition(IgnitionChoice::Auto),
            Action::SparkOut(true),
            Action::SparkOut(false),
            Action::Coil { coil: 1, open: true },
            Action::Coil { coil: 1, open: false },
        ]);
        assert_eq!(actions[6], Action::Expect { signal: Signal::IgnLos, cmp: Cmp::Is(true) });
        assert_eq!(actions[9], Action::Expect { signal: Signal::EdisSynced, cmp: Cmp::Is(false) });
        assert!(Signal::SparkCmd.module_only() && !Signal::Saw.module_only());
        for (text, part) in [("ignition dis\n", "edis-4"), ("coil E open\n", "A, B, C or D"), ("coil A\n", "coil B open"), ("spark-out\n", "spark-out open")] {
            assert!(parse(text).unwrap_err().message.contains(part), "{text:?}");
        }
    }

    #[test]
    fn builtin_routines_parse() {
        for (file, text) in BUILTIN {
            let r = parse(text).unwrap_or_else(|e| panic!("{file}: {e}"));
            assert!(r.name != "Untitled" && !r.about.is_empty() && !r.steps.is_empty(), "{file}");
        }
    }
}
