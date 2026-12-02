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
//! Steps: `start`, `stop`, `throttle P [over S]`, `brake P [over S]`, `gear N|0|n|top` (n up to the vehicle's gears;
//! `top` its highest; on an automatic `gear N` is its neutral position and any forward gear or
//! `top` its drive position, where the box picks its own gear, so a drive written for a manual
//! runs on either), `hold RPM|idle|rated` / `hold off` (dyno), `rpm R|idle|rated [over S]` (`idle`: the
//! strategy's desired idle at the step, `[readings] idle_rpm`; `rated`: the engine file's rated power
//! speed, `ratings.peak_power`'s rpm), `rollers MPH`, `lever NAME` (an automatic's
//! lever position by its transmission file's name: P, R, N, OD, ...), `hold-speed MPH` /
//! `hold-speed off` (an automatic on rollers, the engine free), `ambient C`,
//! `engine-temp C`, `warmup RATE`, `sti ground|open`, `answer prompts` (from this step to the
//! routine's end the operator watches the self-test output for the prompt the self-test profile
//! declares, `[self_test] prompt`, and answers each one by working its driver's control for its
//! hold time, whatever step runs then; it stops watching once a fast block carrying a code has
//! come; nothing on a strategy that declares no prompt), `key cycle`, `key off|acc|on` (also `run`,
//! `i`, `ii`), `key start for S` (START, springing back after S seconds), `key start` (START
//! until the engine runs, as `start` waits),
//! `ignition auto|tfi|edis-4|edis-6|edis-8`, `spark-out open|connected` (the module's SPOUT or
//! SAW wire), `coil A-D open|ok`, `fault wastegate-shut on|off`, `fault map-open on|off`, `fault cam-open on|off`, `fault hlos-writes on|off`,
//! `fault gearbox-unplugged on|off` (the gearbox's connector; all eight put back when the
//! routine ends), `fault TARGET KIND [at S] [for S] [as LABEL] [keep]` (a
//! wire fault, as the session's `fault_add` takes it: `fault ect open`, `fault ext:1 counts 0`;
//! cleared when the routine ends unless `keep`), `clear fault NAME` (its label, else its target)
//! and `clear faults`, `ac on|off` (the driver's air-conditioning request) and
//! `steer on|off` (the driver steers against a load) and `od-cancel on|off` (the driver holds an
//! automatic's overdrive cancel button), all three put back when the routine ends,
//! `work switches` (the operator works each switch the engine-running self-test wants,
//! `[self_test] koer_switches`, on and off twice, a second at each, while the test runs),
//! `launch RPM|N%|off` (a manual car's launch: the driver slips the clutch to hold the engine at
//! that speed, or N% of the engine file's rated speed, on a take-off; put back when it ends; an
//! automatic has no clutch to slip and pulls away through its converter, so there the step only
//! notes it), `wait S`,
//! `wait until SIGNAL OP VALUE [timeout S]`, `expect SIGNAL OP VALUE` (or `A..B`),
//! `expect SIGNAL` / `expect not SIGNAL` for flags, `expect codes C C ...`, `expect codes pass`
//! (the latest fast block, its separator aside, is only the pass code: all 11, or all 111 on a
//! strategy with three-digit codes), `expect phase NAME`
//! and `wait until phase NAME [timeout S]`, `expect phases A B C ...` (the phases seen since the
//! routine started include these, in this order), `log TEXT`,
//! `tester ADDR [listen FN ...]` (a tester's node address on the module's SCP bus and the
//! function addresses it acknowledges; without the step, [`crate::scp::TESTER_ADDRESS`] and
//! none), `scan functional|physical ADDR BYTE ...` (the tester sends a diagnostic request: a
//! mode and its arguments to a function or a node address; follow it with a `wait` for the
//! answer), `expect scan BYTE ...` (a frame the module has sent the tester since the last `scan`
//! starts, after its header, with these bytes) and `expect scan none` (it sent none); the
//! bytes of these four are hexadecimal; the scan tool (scan-tool plan SC7): `scan connect
//! [dcl|scp|self-test]` (with no link, the strategy's first link that offers codes), `scan
//! disconnect`, `scan read codes|pending|freeze`, `scan clear`, `scan live [PID ...]` (hex PIDs;
//! all the module offers with none), `scan self-test koeo|koer`, each a job the routine waits for
//! (at most [`SCAN_STEP_TIMEOUT_S`]) and logs, then `expect scan codes CODE ...|none` (the last
//! job's codes, as the strategy writes them, in any order), `expect scan has CODE ...` and
//! `expect scan lacks CODE ...` (the last job's codes include, or include none of, these),
//! `expect fault-codes` (every active wire fault's code, as the strategy's ledger gives it under
//! the signal's `expect`, is among the last scan job's codes, else the latest fast block's) and
//! `expect scan value PID LO..HI`
//! (the last live list's or freeze frame's PID, its first value),
//! `timer start [until SIGNAL OP VALUE]` (a stopwatch from this step: with `until` it stops, and
//! logs its time, the first time the condition holds, whatever step runs then; the signal
//! `timer` reads it), `repeat N` ... `end`, `name TEXT`, `about TEXT`. `#` starts a comment.
//!
//! Values are checked as the text is read: engine controls against the ranges of the session's
//! `engine` command (`engine::Control`), times must not be negative, and NaN and infinities are
//! refused. A routine has at most [`MAX_STEPS`] steps once `repeat` blocks are copied out.
//!
//! Signals: `rpm` (engine), `ecu-rpm`, `mph`, `ect` and `act` (°C), `ect-f` (°F),
//! `ecu-ect-f`, `throttle` (%), `airflow` (kg/h), `ve` (volumetric efficiency: the air flow over
//! the engine file's swept volume at the ambient air's density, 1.0 a full cylinder; so a
//! full-load check reads the same on any engine), `lambda` (mean of the banks), `lambse`,
//! `spark` (measured advance), `isc` (idle-air duty %), `idle-target` (the strategy's desired idle,
//! rpm), `idle-error` (the engine's speed less it), `ecu-rpm-error` (the module's speed less the
//! engine's), `rated-pct` (the engine's speed as a percentage of its rated power speed), flag
//! `codes-sent` (the self-test output has sent a whole fast block of codes), `torque` (N·m), `vbat`,
//! `spark-fired` (the advance the coils fired at), `spark-cmd` (the module's commanded advance,
//! the dashboard profile's `spark_adv`), `saw` (EDIS: SAW high time in the latest read window, µs);
//! `atmr1` (the strategy's after-start timer, s); `timer` (the routine's stopwatch, s: its time
//! when it stopped, else so far); flags `running`, `stalled`, `cranking`, `synced`,
//! `closed-loop`, `ign-los` (the ignition is on its limp-home timing), `msd` (EDIS multi-spark),
//! `edis-synced` (an EDIS has crank sync), `powered` (the module has VPWR), `fuel-pump` (the
//! strategy runs the pump), `starter` (the key is at START); and `phase`, the start phase
//! (`crate::phase::StartPhase` names, e.g. `prime`, `crank`, `closed-loop`).
//!
//! The runner is driven by a [`RoutineHost`]: the UI's machine, or [`BenchHost`] here for tests
//! and the command line.

use crate::cpu::{Cpu, Event};
use crate::engine::{DashboardReadings, Control, EngineMode, EngineSim, IgnitionChoice};
use crate::ignition::{Faults, IgnitionKind};
use crate::ledger::{DriverControl, PromptForm, SelfTestPrompt};
use crate::harness::{self, InputModel, RunSummary};
use crate::phase::{self, PhaseProfile, PhaseReadout, PhaseSource, PhaseTracker, Sampler, StartPhase};
use crate::power::{self, KeyCommand, KeyPosition, ModulePower, PowerEdge, Release};
use crate::periph::DEFAULT_STATES_PER_SECOND;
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
    ("key-start.routine", include_str!("../routines/key-start.routine")),
    ("cold-start-key.routine", include_str!("../routines/cold-start-key.routine")),
    ("flood-clear.routine", include_str!("../routines/flood-clear.routine")),
    ("scan-codes.routine", include_str!("../routines/scan-codes.routine")),
    ("wire-fault-koeo.routine", include_str!("../routines/wire-fault-koeo.routine")),
    ("wire-fault-scan.routine", include_str!("../routines/wire-fault-scan.routine")),
    ("zero-to-sixty.routine", include_str!("../routines/zero-to-sixty.routine")),
    ("scan-koer.routine", include_str!("../routines/scan-koer.routine")),
    ("koer-switches.routine", include_str!("../routines/koer-switches.routine")),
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
    /// Manifold pressure, kPa absolute; above ambient (negative is vacuum), kPa; the boost
    /// solenoid's duty, %; a Roots blower's bypass opening, %; a turbo's shaft speed, rpm, and
    /// wastegate opening, % (boost plan D13).
    Map,
    Boost,
    BoostDuty,
    Bypass,
    TurboRpm,
    Wastegate,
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
    Phase,
    Powered,
    FuelPump,
    Starter,
    Atmr1,
    Ve,
    /// The A/C compressor's clutch engaged and turning, the refrigerant's high-pressure switch
    /// closed, a cooling fan the module switches running (flags), and the intake runners'
    /// position, 0 at rest to 1 moved.
    AcClutch,
    AcHighPressure,
    Fan,
    Runner,
    /// The strategy's desired idle speed (rpm, `[readings] idle_rpm`); the engine's speed less it;
    /// the module's speed less the engine's; the engine's speed as a percentage of its rated
    /// power speed (the engine file's `ratings.peak_power` rpm). RUTH R13: a routine's speeds
    /// read the same on any engine.
    IdleTarget,
    IdleError,
    EcuRpmError,
    RatedPct,
    /// The self-test output has sent a whole fast block of codes: a slow block has begun after
    /// it (a tester reads the fast codes then; R13, in place of a fixed wait).
    CodesSent,
    /// The routine's stopwatch (`timer start`), seconds: read by the runner, not the host.
    Timer,
}

impl Signal {
    const NAMES: [(&'static str, Signal); 48] = [
        ("rpm", Signal::Rpm),
        ("ecu-rpm", Signal::EcuRpm),
        ("mph", Signal::Mph),
        ("ect", Signal::Ect),
        ("ect-f", Signal::EctF),
        ("ecu-ect-f", Signal::EcuEctF),
        ("act", Signal::Act),
        ("throttle", Signal::Throttle),
        ("airflow", Signal::Airflow),
        ("map", Signal::Map),
        ("boost", Signal::Boost),
        ("boost-duty", Signal::BoostDuty),
        ("bypass", Signal::Bypass),
        ("turbo-rpm", Signal::TurboRpm),
        ("wastegate", Signal::Wastegate),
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
        ("phase", Signal::Phase),
        ("powered", Signal::Powered),
        ("fuel-pump", Signal::FuelPump),
        ("starter", Signal::Starter),
        ("atmr1", Signal::Atmr1),
        ("ve", Signal::Ve),
        ("ac-clutch", Signal::AcClutch),
        ("ac-high-pressure", Signal::AcHighPressure),
        ("fan", Signal::Fan),
        ("runner", Signal::Runner),
        ("idle-target", Signal::IdleTarget),
        ("idle-error", Signal::IdleError),
        ("ecu-rpm-error", Signal::EcuRpmError),
        ("rated-pct", Signal::RatedPct),
        ("codes-sent", Signal::CodesSent),
        ("timer", Signal::Timer),
    ];

    fn parse(s: &str) -> Option<Signal> {
        Signal::NAMES.iter().find(|(n, _)| *n == s).map(|&(_, sig)| sig)
    }

    pub fn name(self) -> &'static str {
        Signal::NAMES.iter().find(|(_, s)| *s == self).map_or("?", |(n, _)| n)
    }

    /// Read from the module's RAM, so available without the engine simulator.
    fn module_only(self) -> bool {
        matches!(self, Signal::EcuRpm | Signal::EcuEctF | Signal::Lambse | Signal::Synced | Signal::ClosedLoop | Signal::SparkCmd | Signal::Phase | Signal::FuelPump | Signal::Atmr1 | Signal::IdleTarget | Signal::CodesSent | Signal::Timer)
    }

    fn is_flag(self) -> bool {
        matches!(
            self,
            Signal::Running | Signal::Stalled | Signal::Cranking | Signal::Synced | Signal::ClosedLoop | Signal::IgnLos | Signal::Msd | Signal::EdisSynced | Signal::Powered | Signal::FuelPump | Signal::Starter | Signal::CodesSent | Signal::AcClutch | Signal::AcHighPressure | Signal::Fan
        )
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
    /// The start phase is this one (the `phase` signal's value is [`phase_code`]).
    Phase(StartPhase),
}

/// The `phase` signal's value for `p`: its index in [`StartPhase::ALL`].
pub fn phase_code(p: StartPhase) -> f64 {
    StartPhase::ALL.iter().position(|&q| q == p).expect("every phase is in ALL") as f64
}

/// The phase a `phase` signal value stands for.
pub fn phase_of(v: f64) -> Option<StartPhase> {
    (v >= 0.0 && v.fract() == 0.0).then(|| StartPhase::ALL.get(v as usize).copied()).flatten()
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
            Cmp::Phase(p) => phase_of(v) == Some(p),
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
            Cmp::Phase(p) => f.write_str(p.name()),
        }
    }
}

/// An engine speed a routine names by what it is, read when the step runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RpmLevel {
    /// The engine file's rated power speed (`ratings.peak_power`'s rpm).
    Rated,
    /// The strategy's desired idle (`[readings] idle_rpm`).
    Idle,
}

impl RpmLevel {
    fn parse(s: Option<&str>) -> Option<RpmLevel> {
        match s {
            Some("rated") => Some(RpmLevel::Rated),
            Some("idle") => Some(RpmLevel::Idle),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            RpmLevel::Rated => "rated",
            RpmLevel::Idle => "idle",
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
    /// `gear top`: the vehicle's highest forward gear.
    GearTop,
    /// `rpm rated|idle [over S]` and `hold rated|idle`: the dyno's speed set to the engine
    /// file's rated power speed or the strategy's desired idle at the step (RUTH R13).
    RpmTo { level: RpmLevel, over: f64 },
    HoldAt(RpmLevel),
    /// An automatic's lever position, by name (refused on the run without an automatic or with a
    /// name its file does not have).
    Lever(String),
    /// An automatic's road speed held (rollers, the engine free), or released.
    HoldSpeed(Option<f64>),
    Hold(Option<f64>),
    Rollers(f64),
    Ambient(f64),
    EngineTemp(f64),
    Warmup(f64),
    Sti(bool),
    /// `answer prompts`: from this step to the routine's end, the operator watches the
    /// self-test output for the prompt the self-test profile declares and answers it by working
    /// its control; nothing on a strategy that declares none.
    AnswerPrompts,
    KeyCycle,
    /// The key to Off, Acc or On.
    Key(KeyPosition),
    /// The key to START: springing back after this many seconds, or (`None`) when the engine runs.
    KeyStart(Option<f64>),
    /// The ignition module (`auto`: from the calibration).
    Ignition(IgnitionChoice),
    /// The module's spark output wire: true = disconnected.
    SparkOut(bool),
    /// `fault wastegate-shut on|off`: the turbo's wastegate held shut (D10).
    WastegateShut(bool),
    /// `fault map-open on|off`: the MAP sensor unplugged, its wave stopped (D10).
    MapOpen(bool),
    /// `fault cam-open on|off`: the cam (CID) sensor open, its signal stopped (EEC-V V4c).
    CamOpen(bool),
    /// `fault gearbox-unplugged on|off`: the gearbox's connector unplugged, every signal it
    /// carries open (automatics plan §6).
    GearboxUnplugged(bool),
    /// `ac on|off`, `steer on|off`, `od-cancel on|off`: the driver's A/C request, steering and
    /// overdrive cancel button.
    Ac(bool),
    Steer(bool),
    OdCancel(bool),
    /// `work switches`: the operator works each switch the engine-running self-test wants
    /// (`[self_test] koer_switches`), on and off twice ([`SWITCH_HOLD_S`] at each), in order.
    WorkSwitches,
    /// `launch RPM|N%|off`: the driver's launch speed (rpm, or a percentage of the engine
    /// file's rated power speed), or the gentle take-off.
    Launch(LaunchAt),
    /// `fault hlos-writes on|off`: the DUCE drops the strategy's HLOS count writes, so it enters
    /// HLOS (EEC-V V4e, D15).
    HlosWrites(bool),
    /// Coil `coil` (A = 0) open (true) or good.
    Coil { coil: u8, open: bool },
    Wait(f64),
    WaitUntil { signal: Signal, cmp: Cmp, timeout: f64 },
    /// `timer start [until SIGNAL OP VALUE]`: the stopwatch from this step, stopping the first
    /// time the condition holds.
    TimerStart { until: Option<(Signal, Cmp)> },
    Expect { signal: Signal, cmp: Cmp },
    ExpectCodes(Vec<u16>),
    /// The latest fast block, without its separator, holds only the pass code: all 11 or all 111.
    ExpectPass,
    /// The phases seen since the routine started include these, in this order.
    ExpectPhases(Vec<StartPhase>),
    /// `tester ADDR [listen FN ...]`: the tester's node address and the functions it acknowledges.
    Tester { source: u8, listen: Vec<u8> },
    /// `scan functional|physical ADDR BYTE ...`: the tester sends a diagnostic request.
    Scan { target: crate::scp::Target, data: Vec<u8> },
    /// `expect scan BYTE ...` (a frame to the tester since the last `scan` starts with these
    /// data bytes) or `expect scan none` (`None`: there is no such frame).
    ExpectScan(Option<Vec<u8>>),
    /// `scan connect|disconnect|read|clear|live|self-test ...`: a scan-tool job (scan-tool plan
    /// SC7), waited for until it ends.
    ScanTool(crate::session::ScanRequest),
    /// `scan connect`: the strategy's first link that offers codes.
    ScanConnect,
    /// `scan start JOB`: the same job as `scan JOB`, started and left running while the next
    /// steps act (a technician pressing the brake during an engine-running self-test). Its result
    /// is logged on its own line when it ends, and `scan wait` waits for it.
    ScanStart(crate::session::ScanRequest),
    /// `scan wait`: wait until the job `scan start` began has ended.
    ScanWait,
    /// `expect scan codes CODE ...|none`: the last scan job's codes are these (any order).
    ExpectScanCodes(Vec<String>),
    /// `expect scan value PID LO..HI`: the last live list's (or freeze frame's) PID, its first
    /// value, in the range.
    ExpectScanValue { pid: u8, lo: f64, hi: f64 },
    /// `expect scan has CODE ...` (`present`) or `expect scan lacks CODE ...`: the last scan
    /// job's codes include every one, or none, of these.
    ExpectScanHas { codes: Vec<String>, present: bool },
    /// `fault TARGET KIND ...`: a wire fault (faults plan F2), cleared when the routine ends
    /// unless `keep`.
    Fault { spec: crate::faults::FaultSpec, keep: bool },
    /// `clear fault NAME` / `clear faults`.
    ClearFaults(crate::faults::Clear),
    /// `expect fault-codes`: each active fault's code from the ledger is among the codes read.
    ExpectFaultCodes,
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
    if signal == Signal::Phase {
        return Ok((Cmp::Phase(parse_phase(line, words.first().copied())?), 1));
    }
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

/// A start phase by name.
fn parse_phase(line: usize, s: Option<&str>) -> Result<StartPhase, ParseError> {
    let s = s.ok_or_else(|| ParseError { line, message: "phase needs a name, e.g. 'closed-loop'".into() })?;
    StartPhase::parse(s).ok_or_else(|| ParseError {
        line,
        message: format!("unknown phase '{s}' (known: {})", StartPhase::ALL.iter().map(|p| p.name()).collect::<Vec<_>>().join(", ")),
    })
}

fn parse_signal(line: usize, s: Option<&str>) -> Result<Signal, ParseError> {
    let s = s.ok_or_else(|| ParseError { line, message: "missing signal".into() })?;
    Signal::parse(s).ok_or_else(|| ParseError {
        line,
        message: format!("unknown signal '{s}' (known: {})", Signal::NAMES.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")),
    })
}

/// One or more hexadecimal bytes (`6A`, `0x6a`); `usage` is the refusal's text.
fn hex_bytes(line: usize, words: &[&str], usage: &str) -> Result<Vec<u8>, ParseError> {
    let byte = |w: &&str| {
        let digits = w.strip_prefix("0x").or_else(|| w.strip_prefix("0X")).unwrap_or(w);
        u8::from_str_radix(digits, 16).ok().filter(|_| digits.len() <= 2 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
    };
    let bytes: Option<Vec<u8>> = words.iter().map(byte).collect();
    bytes.filter(|b| !b.is_empty()).ok_or_else(|| ParseError { line, message: usage.to_string() })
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
            "rpm" => match RpmLevel::parse(words.get(1).copied()) {
                Some(level) => Action::RpmTo { level, over: parse_over(line, &words[2..])? },
                None => Action::Set { what: Ramp::Rpm, to: control_value(line, words.get(1).copied(), Control::Rpm)?, over: parse_over(line, &words[2..])? },
            },
            "gear" => match words.get(1).copied() {
                Some("N" | "n" | "neutral" | "0") => Action::Gear(0),
                Some("top") => Action::GearTop,
                // Any forward gear parses; the run refuses one past the vehicle's last.
                Some(g) => match g.parse::<u8>() {
                    Ok(g @ 1..) => Action::Gear(g),
                    _ => return Err(err(format!("gear '{g}': use N, top or a gear number"))),
                },
                None => return Err(err("missing gear (N, top or a gear number)".into())),
            },
            "hold" => match words.get(1).copied() {
                Some("off") => Action::Hold(None),
                w if RpmLevel::parse(w).is_some() => Action::HoldAt(RpmLevel::parse(w).expect("checked")),
                _ => Action::Hold(Some(control_value(line, words.get(1).copied(), Control::Rpm)?)),
            },
            "lever" => match words.get(1).copied() {
                Some(n) if words.len() == 2 && n.len() <= 16 => Action::Lever(n.to_string()),
                _ => return Err(err("lever NAME: one lever position (P, R, N, OD, ...)".into())),
            },
            "hold-speed" => match words.get(1).copied() {
                Some("off") => Action::HoldSpeed(None),
                _ => Action::HoldSpeed(Some(control_value(line, words.get(1).copied(), Control::Mph)?)),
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
            "answer" => match &words[1..] {
                ["prompts"] => Action::AnswerPrompts,
                _ => return Err(err("answer: use 'answer prompts'".into())),
            },
            "key" if words.get(1) == Some(&"cycle") => Action::KeyCycle,
            "key" => match (words.get(1).copied().and_then(KeyPosition::parse), &words[2.min(words.len())..]) {
                (Some(KeyPosition::Start), []) => Action::KeyStart(None),
                (Some(KeyPosition::Start), ["for", s]) => Action::KeyStart(Some(seconds(line, Some(s), "START hold")?)),
                (Some(p), []) if p != KeyPosition::Start => Action::Key(p),
                _ => return Err(err("key: use 'key off', 'key acc', 'key on', 'key start', 'key start for SECONDS' or 'key cycle'".into())),
            },
            "ignition" => match words.get(1).copied().and_then(IgnitionChoice::parse) {
                Some(i) => Action::Ignition(i),
                None => return Err(err("ignition: use auto, tfi, edis-4, edis-6 or edis-8".into())),
            },
            "spark-out" => match words.get(1).copied() {
                Some("open" | "disconnected" | "off") => Action::SparkOut(true),
                Some("connected" | "on") => Action::SparkOut(false),
                _ => return Err(err("spark-out: use 'spark-out open' or 'spark-out connected'".into())),
            },
            "launch" => match words.get(1..).unwrap_or(&[]) {
                ["off"] => Action::Launch(LaunchAt::Off),
                [w] if w.ends_with('%') => match w.trim_end_matches('%').parse::<f64>() {
                    Ok(p) if (10.0..=100.0).contains(&p) => Action::Launch(LaunchAt::RatedPct(p)),
                    _ => return Err(err(format!("launch: a percentage of the rated speed is 10% to 100%, not '{w}'"))),
                },
                [w] => match w.parse::<f64>() {
                    Ok(r) if (1000.0..=20000.0).contains(&r) => Action::Launch(LaunchAt::Rpm(r)),
                    _ => return Err(err(format!("launch: an engine speed of 1000 to 20000 rpm, a percentage (65%) or 'off', not '{w}'"))),
                },
                _ => return Err(err("launch: use 'launch RPM', 'launch N%' (of the rated speed) or 'launch off'".into())),
            },
            "od-cancel" => match words.get(1).copied() {
                Some(w @ ("on" | "off")) if words.len() == 2 => Action::OdCancel(w == "on"),
                _ => return Err(err("od-cancel: use 'od-cancel on' or 'od-cancel off'".into())),
            },
            "work" => match &words[1..] {
                ["switches"] => Action::WorkSwitches,
                _ => return Err(err("work: use 'work switches'".into())),
            },
            "ac" | "steer" => match words.get(1).copied() {
                Some(w @ ("on" | "off")) if words.len() == 2 => {
                    if words[0] == "ac" {
                        Action::Ac(w == "on")
                    } else {
                        Action::Steer(w == "on")
                    }
                }
                _ => return Err(err(format!("{0}: use '{0} on' or '{0} off'", words[0]))),
            },
            "fault" => match (words.get(1).copied(), words.get(2).copied()) {
                (Some("wastegate-shut"), Some("on")) => Action::WastegateShut(true),
                (Some("wastegate-shut"), Some("off")) => Action::WastegateShut(false),
                (Some("map-open"), Some("on")) => Action::MapOpen(true),
                (Some("map-open"), Some("off")) => Action::MapOpen(false),
                (Some("cam-open"), Some("on")) => Action::CamOpen(true),
                (Some("cam-open"), Some("off")) => Action::CamOpen(false),
                (Some("gearbox-unplugged"), Some("on")) => Action::GearboxUnplugged(true),
                (Some("gearbox-unplugged"), Some("off")) => Action::GearboxUnplugged(false),
                (Some("hlos-writes"), Some("on")) => Action::HlosWrites(true),
                (Some("hlos-writes"), Some("off")) => Action::HlosWrites(false),
                (Some("wastegate-shut" | "map-open" | "cam-open" | "hlos-writes" | "gearbox-unplugged"), _) => return Err(err(format!("fault {0}: use 'fault {0} on|off'", words[1]))),
                _ => {
                    let keep = words.last() == Some(&"keep");
                    let spec_words = &words[1..words.len() - keep as usize];
                    let spec = crate::faults::parse_spec(&spec_words.join(" ")).map_err(|e| err(format!("fault: {e}")))?;
                    Action::Fault { spec, keep }
                }
            },
            "clear" => match &words[1..] {
                ["faults"] => Action::ClearFaults(crate::faults::Clear::All),
                ["fault", name] => Action::ClearFaults(crate::faults::Clear::Name(name.to_string())),
                _ => return Err(err("clear: use 'clear fault NAME' (a label or a target) or 'clear faults'".into())),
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
            "tester" => {
                let source = hex_bytes(line, &words[1..words.len().min(2)], "tester: an address, e.g. 'tester F1 listen 6B'")?[0];
                let listen = match &words[2.min(words.len())..] {
                    [] => Vec::new(),
                    ["listen", rest @ ..] if rest.len() <= crate::scp::MAX_RESPONSE => hex_bytes(line, rest, "tester: 'listen' needs function addresses")?,
                    _ => return Err(err("tester: use 'tester ADDR' or 'tester ADDR listen FN ...'".into())),
                };
                Action::Tester { source, listen }
            }
            "scan" if words.get(1) == Some(&"wait") && words.len() == 2 => Action::ScanWait,
            "scan" if matches!(words.get(1), Some(&("connect" | "disconnect" | "read" | "clear" | "live" | "self-test" | "start"))) => {
                use crate::session::{CodeClass, LinkKind, ScanRequest as R, SelfTestKind};
                let usage = "scan: 'scan connect dcl|scp|self-test', 'scan disconnect', 'scan read codes|pending|freeze', 'scan clear', 'scan live [PID ...]' or 'scan self-test koeo|koer', each also as 'scan start JOB' (left running; 'scan wait' waits for it)";
                let start = words.get(1) == Some(&"start");
                let job = &words[if start { 2 } else { 1 }..];
                let req = match job {
                    ["connect"] => None,
                    ["connect", "dcl"] => Some(R::Connect(LinkKind::Dcl)),
                    ["connect", "scp"] => Some(R::Connect(LinkKind::Scp)),
                    ["connect", "self-test"] => Some(R::Connect(LinkKind::SelfTest)),
                    ["disconnect"] => Some(R::Disconnect),
                    ["read", "codes"] => Some(R::Codes(CodeClass::Stored)),
                    ["read", "pending"] => Some(R::Codes(CodeClass::Pending)),
                    ["read", "freeze"] => Some(R::FreezeFrame),
                    ["clear"] => Some(R::Clear),
                    ["self-test", "koeo"] => Some(R::SelfTest(SelfTestKind::Koeo)),
                    ["self-test", "koer"] => Some(R::SelfTest(SelfTestKind::Koer)),
                    ["live", rest @ ..] if rest.len() <= 64 => Some(R::Live { pids: if rest.is_empty() { Vec::new() } else { hex_bytes(line, rest, usage)? }, repeat: false }),
                    _ => return Err(err(usage.into())),
                };
                match (start, req) {
                    (true, Some(r)) => Action::ScanStart(r),
                    (true, None) => return Err(err("scan start: name the link, e.g. 'scan start connect scp'".into())),
                    (false, r) => r.map_or(Action::ScanConnect, Action::ScanTool),
                }
            }
            "expect" if words.get(1) == Some(&"scan") && words.get(2) == Some(&"codes") => {
                let usage = "expect scan codes: the codes (as the strategy writes them: 112, P0340), or 'none'";
                match &words[3..] {
                    ["none"] => Action::ExpectScanCodes(Vec::new()),
                    [] => return Err(err(usage.into())),
                    codes if codes.len() <= 64 && codes.iter().all(|c| !c.is_empty() && c.len() <= 5 && c.bytes().all(|b| b.is_ascii_alphanumeric())) => Action::ExpectScanCodes(codes.iter().map(|c| c.to_string()).collect()),
                    _ => return Err(err(usage.into())),
                }
            }
            "expect" if words.get(1) == Some(&"fault-codes") => {
                if words.len() > 2 {
                    return Err(err(format!("unexpected '{}'", words[2..].join(" "))));
                }
                Action::ExpectFaultCodes
            }
            "expect" if words.get(1) == Some(&"scan") && matches!(words.get(2), Some(&("has" | "lacks"))) => {
                let present = words[2] == "has";
                let usage = "expect scan has|lacks: the codes (as the strategy writes them: 112, P0340)";
                match &words[3..] {
                    codes if !codes.is_empty() && codes.len() <= 64 && codes.iter().all(|c| c.len() <= 5 && c.bytes().all(|b| b.is_ascii_alphanumeric())) => Action::ExpectScanHas { codes: codes.iter().map(|c| c.to_string()).collect(), present },
                    _ => return Err(err(usage.into())),
                }
            }
            "expect" if words.get(1) == Some(&"scan") && words.get(2) == Some(&"value") => {
                let usage = "expect scan value: a PID in hexadecimal and a range, e.g. 'expect scan value 0C 600..950'";
                let pid = hex_bytes(line, &words[3.min(words.len())..4.min(words.len())], usage)?.first().copied().ok_or_else(|| err(usage.into()))?;
                let (lo, hi) = words.get(4).and_then(|w| w.split_once("..")).and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?))).filter(|(a, b)| a.is_finite() && b.is_finite() && a <= b).ok_or_else(|| err(usage.into()))?;
                if words.len() != 5 {
                    return Err(err(usage.into()));
                }
                Action::ExpectScanValue { pid, lo, hi }
            }
            "scan" => {
                let usage = "scan: use 'scan functional ADDR MODE ...' or 'scan physical ADDR MODE ...' (hexadecimal bytes)";
                let bytes = hex_bytes(line, &words[2.min(words.len())..], usage)?;
                let target = match (words.get(1).copied(), bytes.first()) {
                    (Some("functional"), Some(&a)) => crate::scp::Target::Functional(a),
                    (Some("physical"), Some(&a)) => crate::scp::Target::Physical(a),
                    _ => return Err(err(usage.into())),
                };
                let request = crate::scp::Request::new(target, &bytes[1..]);
                request.wire().map_err(|e| err(format!("scan: {e}")))?;
                Action::Scan { target, data: request.data }
            }
            "expect" if words.get(1) == Some(&"scan") && words.get(2) == Some(&"none") && words.len() == 3 => Action::ExpectScan(None),
            "expect" if words.get(1) == Some(&"scan") => {
                let bytes = hex_bytes(line, &words[2..], "expect scan: the bytes a frame's data starts with, or 'none'")?;
                if bytes.len() > crate::scp::MAX_RESPONSE {
                    return Err(err("expect scan: too many bytes".into()));
                }
                Action::ExpectScan(Some(bytes))
            }
            "expect" if words.get(1) == Some(&"phases") => {
                let phases = words[2..].iter().map(|w| parse_phase(line, Some(w))).collect::<Result<Vec<_>, _>>()?;
                if phases.is_empty() {
                    return Err(err("expect phases needs at least one phase".into()));
                }
                Action::ExpectPhases(phases)
            }
            "expect" if words.get(1) == Some(&"codes") && words.get(2) == Some(&"pass") => {
                if words.len() > 3 {
                    return Err(err(format!("unexpected '{}'", words[3..].join(" "))));
                }
                Action::ExpectPass
            }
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
            "timer" => match words.get(1..).unwrap_or(&[]) {
                ["start"] => Action::TimerStart { until: None },
                ["start", "until", sig, tail @ ..] => {
                    let signal = parse_signal(line, Some(sig))?;
                    if signal == Signal::Timer {
                        return Err(err("timer: 'until' takes another signal".into()));
                    }
                    let (cmp, used) = parse_cmp(line, signal, tail, false)?;
                    if used != tail.len() {
                        return Err(err(format!("unexpected '{}'", tail[used..].join(" "))));
                    }
                    Action::TimerStart { until: Some((signal, cmp)) }
                }
                _ => return Err(err("timer: use 'timer start' or 'timer start until SIGNAL OP VALUE'".into())),
            },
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
    fn readings(&self) -> Option<DashboardReadings>;
    /// The strategy's desired idle speed now, rpm (`[readings] idle_rpm`); `None` without the
    /// role or with the module unpowered.
    fn idle_rpm(&self) -> Option<f64> {
        None
    }
    /// Ground or open STI (the self-test profile's pin; nothing without one).
    fn set_sti(&mut self, grounded: bool);
    fn key_cycle(&mut self) -> Result<(), String>;
    /// STO blocks decoded since the last load, reset or key cycle.
    fn codes(&mut self) -> Vec<StoBlock>;
    /// The prompt the strategy's self-test profile declares (`[self_test] prompt`), if any.
    fn self_test_prompt(&self) -> Option<SelfTestPrompt> {
        None
    }
    /// The switches the engine-running self-test wants worked (`[self_test] koer_switches`).
    fn koer_switches(&self) -> Vec<DriverControl> {
        Vec::new()
    }
    /// The operator works (`on`) or lets go of a driver's control: on the engine plant through
    /// its controls ([`EngineSim::work_control`]), on the bench by the switch input that
    /// `[plant.inputs] switches` maps to it. Refused on a host with no way to work it.
    fn work_control(&mut self, control: DriverControl, _on: bool) -> Result<(), String> {
        Err(format!("{}: no way to work it on this host", control.name()))
    }
    /// Turn the ignition key ([`crate::power::apply_key`] on a host with module power). Off and
    /// Acc power the module off, so they need a key-cycle profile.
    fn set_key(&mut self, _position: KeyPosition, _release: Release) -> Result<(), String> {
        Err("No key switch".into())
    }
    /// The start phase now (`None` on a host without module power).
    fn phase(&self) -> Option<PhaseReadout> {
        None
    }
    /// The phase changes the host keeps, across power cycles, as (emulated seconds, phase).
    fn phase_history(&self) -> Vec<(f64, StartPhase)> {
        Vec::new()
    }
    /// How far before a deadline a poll still counts it reached, seconds: 0 for a host whose
    /// polls land where its runs happen to end. A host that polls on a fixed grid and reports the
    /// grid's times gives a little more than the rounding of `now + wait`, so a wait that is a
    /// whole number of grid steps ends on its own grid point rather than the next one.
    fn poll_slack_s(&self) -> f64 {
        0.0
    }
    /// The "HLOS writes stopped" fault set to `on`; the setting before it. Refused on a host
    /// without an 8065 or a strategy without the `hlos` capability.
    fn stop_hlos_writes(&mut self, _on: bool) -> Result<bool, String> {
        Err("no limp-home profile on this host".into())
    }
    /// A tester on the module's SCP bus sends `request`. Refused on a host whose machine has no
    /// bus controller.
    fn scp_send(&mut self, _request: &crate::scp::Request) -> Result<(), String> {
        Err("no SCP bus on this host".into())
    }
    /// The tester's last request and the frames the module has sent it since.
    fn scp_exchange(&self) -> Option<crate::scp::Exchange> {
        None
    }
    /// Starts a scan-tool job (scan-tool plan SC7). Refused on a host with no scan tool.
    fn scan_start(&mut self, _request: crate::session::ScanRequest) -> Result<(), String> {
        Err("no scan tool on this host".into())
    }
    /// Where the scan tool's job is.
    fn scan_state(&self) -> Option<crate::session::ScanState> {
        None
    }
    /// The strategy's first link that offers codes (`scan connect` with no link).
    fn scan_codes_link(&self) -> Option<crate::session::LinkKind> {
        None
    }
    /// Adds a wire fault through the session's validator ([`crate::faults::FaultSet::add`]): its
    /// id, and a line saying what the input now reads. Refused on a host without the session.
    fn add_fault(&mut self, _spec: &crate::faults::FaultSpec) -> Result<(crate::faults::FaultId, String), String> {
        Err("faults need the session (eec-bench or the UI)".into())
    }
    /// Clears faults; their ids.
    fn clear_faults(&mut self, _which: &crate::faults::Clear) -> Vec<crate::faults::FaultId> {
        Vec::new()
    }
    /// The active faults, each as (what it is, the code the ledger says the strategy sets for
    /// it, if it gives one).
    fn fault_codes(&self) -> Vec<(String, Option<String>)> {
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
    /// A scan-tool job, until it ends or the deadline.
    Scan { deadline: f64 },
    /// `scan wait`: until the job `scan start` began has ended.
    ScanStarted,
    /// `work switches`: the operator's moves still to make (a control, on or off), the next at
    /// `next_at`.
    Switches { left: Vec<(DriverControl, bool)>, next_at: f64 },
}

/// How long the operator holds each switch on, and off, in `work switches`, seconds: long
/// enough for a module's debounce, as a hand on a pedal or a button is.
pub const SWITCH_HOLD_S: f64 = 1.0;

/// Longest a routine waits for a scan-tool job, seconds.
pub const SCAN_STEP_TIMEOUT_S: f64 = 150.0;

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
    /// A `key start` step of this routine holds the key at START (released if it ends early).
    starter_held: bool,
    /// The warm-up rate the routine found, if it changed it (put back when it ends).
    warmup_was: Option<f64>,
    /// The ignition fault switches and ignition choice the routine found, if it changed them
    /// (put back when it ends, so a stopped routine does not leave a wire pulled).
    faults_was: Option<Faults>,
    /// The driver's A/C request, steering and overdrive cancel button as the routine found
    /// them, once it changes one.
    aux_was: Option<(bool, bool, bool)>,
    /// The driver's launch speed as the routine found it, once it changes it.
    launch_was: Option<Option<f64>>,
    ignition_was: Option<IgnitionChoice>,
    /// The HLOS write fault before the routine set it (put back when it ends).
    hlos_was: Option<bool>,
    /// The stopwatch (`timer start`).
    timer: Option<Stopwatch>,
    /// The tester's node address and the functions it acknowledges (`tester`).
    tester: (u8, Vec<u8>),
    /// What the last scan-tool job gave (`expect scan codes`, `expect scan value`).
    scan_last: Option<crate::session::ScanResult>,
    /// A job `scan start` left running: its line and the time the tool gives up on it.
    scan_started: Option<(usize, f64)>,
    /// The faults this routine added without `keep` (cleared when it ends).
    faults_added: Vec<crate::faults::FaultId>,
    /// The operator answering the self-test's prompt (`answer prompts`).
    answerer: Option<Answerer>,
}

/// The operator watching for the self-test's prompt from `since` (host seconds), armed on line
/// `line`: the prompts answered (their blocks' starts), the control held until `held_until`, and
/// whether the watch is over (the test's codes are out, or the control could not be worked).
#[derive(Clone, Debug)]
struct Answerer {
    prompt: SelfTestPrompt,
    since: f64,
    line: usize,
    answered: Vec<f64>,
    held_until: Option<f64>,
    over: bool,
}

/// What the self-test output shows of a declared prompt ([`find_prompt`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PromptSeen {
    /// Not shown so far.
    NotYet,
    /// A prompt, by its block's start (seconds).
    Prompt(f64),
    /// A fast block carrying a code came first: the test's codes are out, so it asks nothing more.
    CodesOut,
}

/// Where `form` shows in `blocks`, among the blocks that start at or after `since` (seconds) and
/// that are not `answered`. A slow pulse is a slow block that is one whole code of one pulse (the
/// decoder reads it as 10 once a code gap of quiet has followed it, so it is not the first pulse
/// of a longer code), before any fast block carrying a code other than the separator.
pub fn find_prompt(form: PromptForm, blocks: &[StoBlock], since: f64, answered: &[f64]) -> PromptSeen {
    match form {
        PromptForm::SlowPulse => {
            for b in blocks.iter().filter(|b| b.start >= since - 1e-9) {
                if b.class == PulseClass::Fast && b.codes.iter().any(|&c| c != 10) {
                    return PromptSeen::CodesOut;
                }
                if b.class == PulseClass::Slow && b.pulses == 1 && b.codes == [10] && !answered.iter().any(|&a| (a - b.start).abs() < 1e-9) {
                    return PromptSeen::Prompt(b.start);
                }
            }
            PromptSeen::NotYet
        }
    }
}

/// The routine's stopwatch: started at `t0` (host seconds) on line `line`, stopped at `stopped`
/// once `until` holds.
/// The launch speed a `launch` step names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LaunchAt {
    Off,
    Rpm(f64),
    /// A percentage of the engine file's rated power speed.
    RatedPct(f64),
}

#[derive(Clone, Copy, Debug)]
struct Stopwatch {
    t0: f64,
    line: usize,
    until: Option<(Signal, Cmp)>,
    stopped: Option<f64>,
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
            starter_held: false,
            warmup_was: None,
            faults_was: None,
            aux_was: None,
            launch_was: None,
            ignition_was: None,
            hlos_was: None,
            tester: (crate::scp::TESTER_ADDRESS, Vec::new()),
            scan_last: None,
            scan_started: None,
            faults_added: Vec::new(),
            timer: None,
            answerer: None,
        }
    }

    /// The operator at the prompt: lets go of a control held long enough, then looks for a new
    /// prompt on the self-test output and works its control.
    fn answer_prompts(&mut self, host: &mut dyn RoutineHost, now: f64, slack: f64, t: f64) {
        if self.answerer.as_ref().is_none_or(|a| a.over && a.held_until.is_none()) {
            return;
        }
        let Some(mut a) = self.answerer.clone() else { return };
        let name = a.prompt.control.name();
        if let Some(until) = a.held_until {
            if now + slack < until {
                return;
            }
            a.held_until = None;
            match host.work_control(a.prompt.control, false) {
                Ok(()) => self.push(t, a.line, LogKind::Info, format!("{name} released")),
                Err(e) => self.push(t, a.line, LogKind::Fail, e),
            }
        }
        if !a.over {
            match find_prompt(a.prompt.form, &host.codes(), a.since, &a.answered) {
                PromptSeen::NotYet => {}
                PromptSeen::CodesOut => a.over = true,
                PromptSeen::Prompt(start) => {
                    a.answered.push(start);
                    match host.work_control(a.prompt.control, true) {
                        Ok(()) => {
                            self.push(t, a.line, LogKind::Info, format!("the self-test's prompt: {name} worked for {} s", a.prompt.hold_s));
                            a.held_until = Some(now + a.prompt.hold_s);
                        }
                        Err(e) => {
                            self.push(t, a.line, LogKind::Fail, format!("the self-test's prompt: {e}"));
                            a.over = true;
                        }
                    }
                }
            }
        }
        self.answerer = Some(a);
    }

    pub fn is_running(&self) -> bool {
        self.status == RunStatus::Running
    }

    /// `signal` now: the stopwatch from the run, every other signal from the host.
    fn signal_value(&self, host: &mut dyn RoutineHost, signal: Signal, now: f64) -> Option<f64> {
        match signal {
            Signal::Timer => self.timer.map(|w| w.stopped.unwrap_or(now) - w.t0),
            _ => value(host, signal),
        }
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

    /// The host time the routine started at (its first poll), seconds; `None` before it starts.
    pub fn started_s(&self) -> Option<f64> {
        self.t0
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
    /// would stay in self-test), the key held at START, a sped-up warm-up, ignition faults and a
    /// forced ignition. Throttle, gear and the rest stay as they are, like a driver taking their
    /// hands off.
    pub fn end(&mut self, host: &mut dyn RoutineHost, status: RunStatus) {
        if self.sti_held {
            host.set_sti(false);
            self.sti_held = false;
        }
        // A control still held for a prompt is let go.
        if let Some(a) = self.answerer.take().filter(|a| a.held_until.is_some()) {
            let _ = host.work_control(a.prompt.control, false);
        }
        if self.starter_held {
            // Only while the key is still at START: once it has sprung back, or a later step moved
            // it, turning it to On would undo that.
            if host.phase().is_some_and(|r| r.key == KeyPosition::Start) {
                let _ = host.set_key(KeyPosition::On, Release::None);
            }
            self.starter_held = false;
        }
        if let (Some(rate), Some(e)) = (self.warmup_was.take(), host.engine()) {
            e.ctl.warmup_rate = rate;
        }
        if let (Some(l), Some(e)) = (self.launch_was.take(), host.engine()) {
            e.ctl.launch_rpm = l;
        }
        if let (Some((ac, steer, od)), Some(e)) = (self.aux_was.take(), host.engine()) {
            (e.ctl.ac, e.ctl.steer, e.ctl.od_cancel) = (ac, steer, od);
        }
        if let (Some(f), Some(e)) = (self.faults_was.take(), host.engine()) {
            e.ctl.faults = f;
        }
        if let (Some(i), Some(e)) = (self.ignition_was.take(), host.engine()) {
            e.ctl.ignition = i;
        }
        if let Some(on) = self.hlos_was.take() {
            let _ = host.stop_hlos_writes(on);
        }
        for id in std::mem::take(&mut self.faults_added) {
            host.clear_faults(&crate::faults::Clear::Id(id));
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
        let slack = host.poll_slack_s();
        let t0 = *self.t0.get_or_insert(now);
        let t = now - t0;
        if host.engine().is_none() && self.routine.needs_engine() {
            self.push(t, 0, LogKind::Fail, REQUIRES_ENGINE.into());
            self.end(host, RunStatus::Aborted(REQUIRES_ENGINE.into()));
            return;
        }
        // The stopwatch stops, and logs its time, the first time its condition holds.
        if let Some(w) = self.timer.filter(|w| w.stopped.is_none()) {
            if let Some((sig, cmp)) = w.until {
                if self.signal_value(host, sig, now).is_some_and(|v| cmp.test(v)) {
                    self.timer = Some(Stopwatch { stopped: Some(now), ..w });
                    self.push(t, w.line, LogKind::Info, format!("timer: {:.2} s to {} {cmp}", now - w.t0, sig.name()));
                }
            }
        }
        // The operator answers the self-test's prompt, whatever step runs then.
        self.answer_prompts(host, now, slack, t);
        // A job `scan start` left running: its result on its own line when it ends.
        if let Some((line, deadline)) = self.scan_started {
            use crate::session::ScanState;
            match host.scan_state() {
                Some(ScanState::Busy { .. }) if now + slack < deadline => {}
                Some(ScanState::Busy { .. }) => {
                    let _ = host.scan_start(crate::session::ScanRequest::Stop);
                    self.push(t, line, LogKind::Fail, "Timeout: the scan tool's job did not end".into());
                    self.scan_started = None;
                }
                Some(ScanState::Done(r)) => {
                    self.push(t, line, LogKind::Info, scan_summary(&r));
                    self.scan_last = Some(r);
                    self.scan_started = None;
                }
                Some(ScanState::Failed(e)) => {
                    self.push(t, line, LogKind::Fail, format!("scan: {e}"));
                    self.scan_started = None;
                }
                Some(ScanState::Idle) | None => self.scan_started = None,
            }
        }
        // The step in progress.
        match self.pending.clone() {
            Pending::None => {}
            Pending::Until(end) => {
                if now + slack < end {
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
            Pending::ScanStarted => {
                if self.scan_started.is_some() {
                    return;
                }
            }
            Pending::Switches { mut left, next_at } => {
                if now + slack < next_at {
                    return;
                }
                if !left.is_empty() {
                    let (c, on) = left.remove(0);
                    let line = self.current_line;
                    if let Err(e) = host.work_control(c, on) {
                        self.push(t, line, LogKind::Fail, format!("work switches: {e}"));
                    } else {
                        self.push(t, line, LogKind::Step, format!("{} {}", c.name(), if on { "on" } else { "off" }));
                        self.pending = Pending::Switches { left, next_at: now + SWITCH_HOLD_S };
                        return;
                    }
                }
            }
            Pending::Scan { deadline } => {
                use crate::session::ScanState;
                match host.scan_state() {
                    Some(ScanState::Busy { .. }) if now + slack < deadline => return,
                    Some(ScanState::Busy { .. }) => {
                        // The tool gives up on it, as a tool's own timeout does.
                        let _ = host.scan_start(crate::session::ScanRequest::Stop);
                        self.push(t, self.current_line, LogKind::Fail, "Timeout: the scan tool's job did not end".into());
                    }
                    Some(ScanState::Done(r)) => {
                        let line = self.current_line;
                        self.push(t, line, LogKind::Info, scan_summary(&r));
                        self.scan_last = Some(r);
                    }
                    Some(ScanState::Failed(e)) => {
                        let line = self.current_line;
                        self.push(t, line, LogKind::Fail, format!("scan: {e}"));
                    }
                    Some(ScanState::Idle) | None => {}
                }
            }
            Pending::Condition { signal, cmp, deadline, abort_on_timeout } => {
                if let Some(v) = self.signal_value(host, signal, now) {
                    if cmp.test(v) {
                        self.pending = Pending::None;
                    }
                }
                if !matches!(self.pending, Pending::None) {
                    if now + slack < deadline {
                        return;
                    }
                    let shown = self.signal_value(host, signal, now).map_or(NO_VALUE.into(), |v| if signal == Signal::Phase { shown(signal, v) } else { format!("{v:.1}") });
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
        // A `key start` step is over: the key has sprung back (or springs back at the next slot).
        self.starter_held = false;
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
        // The last step is done; a job `scan start` began still gives its result first.
        if self.scan_started.is_some() {
            return;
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
                // With the key Off or Acc the engine cannot crank (build plan D19): stop at once
                // rather than wait out the timeout.
                if host.phase().is_some_and(|r| !r.key.ignition()) {
                    self.push(t, line, LogKind::Fail, "start: Ignition off".into());
                    self.end(host, RunStatus::Aborted("Ignition off".into()));
                    return false;
                }
                if let Some(e) = host.engine() {
                    e.crank();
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
                e.stop();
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
            &Action::GearTop => {
                let Some((n, auto)) = host.engine().map(|e| (e.cfg.gear_count(), e.gearbox.is_some())) else {
                    note(self, "gear top: no engine".into());
                    return false;
                };
                if auto {
                    // On an automatic every forward gear is its drive position.
                    return self.start_step(host, &Step { line, action: Action::Gear(1) }, now, t);
                }
                if n == 0 {
                    self.push(t, line, LogKind::Fail, format!("gear top: {}", gear_limit(0)));
                    return false;
                }
                return self.start_step(host, &Step { line, action: Action::Gear(n) }, now, t);
            }
            &Action::RpmTo { level, over } => {
                let Some(to) = level_rpm(host, level) else {
                    self.push(t, line, LogKind::Fail, format!("rpm {}: {}", level.name(), level_missing(level)));
                    return false;
                };
                return self.start_step(host, &Step { line, action: Action::Set { what: Ramp::Rpm, to, over } }, now, t);
            }
            &Action::HoldAt(level) => {
                let Some(r) = level_rpm(host, level) else {
                    self.push(t, line, LogKind::Fail, format!("hold {}: {}", level.name(), level_missing(level)));
                    return false;
                };
                return self.start_step(host, &Step { line, action: Action::Hold(Some(r)) }, now, t);
            }
            &Action::Gear(g) => {
                if let Some(e) = host.engine() {
                    // An automatic: neutral, or drive with the box choosing its own gear
                    // (emissions-cycles plan E1a), so a drive written for a manual runs on it.
                    if let Some(gb) = &e.gearbox {
                        let pos = if g == 0 { gb.def.neutral_position() } else { gb.def.drive_position() };
                        let Some(i) = pos else {
                            let want = if g == 0 { "neutral" } else { "drive" };
                            self.push(t, line, LogKind::Fail, format!("gear {}: the {} has no {want} position", if g == 0 { "N".to_string() } else { g.to_string() }, gb.def.id));
                            return false;
                        };
                        let name = gb.def.lever[i].name.clone();
                        e.set_lever(i);
                        note(self, if g == 0 { format!("gear N: lever {name}") } else { format!("gear {g}: lever {name}, the box picks its gear") });
                        return false;
                    }
                    // The linked vehicle's gears; with none, neutral only.
                    let n = e.cfg.gear_count();
                    if g > n {
                        self.push(t, line, LogKind::Fail, format!("gear {g}: {}", gear_limit(n)));
                        return false;
                    }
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
            Action::Lever(name) => {
                if let Some(e) = host.engine() {
                    match crate::session::lever_index(e, name) {
                        Ok(i) => e.set_lever(i),
                        Err(why) => {
                            self.push(t, line, LogKind::Fail, why);
                            return false;
                        }
                    }
                }
                note(self, format!("lever {name}"));
            }
            &Action::HoldSpeed(h) => {
                if let Some(e) = host.engine() {
                    if e.gearbox.is_none() && h.is_some() {
                        self.push(t, line, LogKind::Fail, "hold-speed: the car has no automatic (hold the rpm instead)".into());
                        return false;
                    }
                    e.ctl.hold_speed = h.is_some();
                    if let Some(m) = h {
                        e.ctl.mph = m;
                    }
                }
                note(self, h.map_or_else(|| "hold-speed off".to_string(), |m| format!("hold-speed {m} mph")));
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
            &Action::WastegateShut(shut) => {
                if let Some(e) = host.engine() {
                    // An engine with no turbo has no wastegate: the switch would do nothing, and
                    // a later check on boost would mislead. Fail the step instead.
                    if !matches!(e.charged(), Some(crate::engine::ChargedParts::Turbo { .. })) {
                        self.push(t, line, LogKind::Fail, "fault wastegate-shut: this engine has no wastegate".into());
                        return false;
                    }
                    self.faults_was.get_or_insert(e.ctl.faults);
                    e.ctl.faults.wastegate_shut = shut;
                }
                note(self, if shut { "wastegate held shut".into() } else { "wastegate free".into() });
            }
            &Action::Ac(on) => {
                if let Some(e) = host.engine() {
                    // No switch input for the request (a port, expander or HSI line in
                    // `[plant.inputs] switches`): the module would never see it, so the step
                    // fails rather than run a compressor the module knows nothing of.
                    if !e.has_ac_switch() {
                        self.push(t, line, LogKind::Fail, "ac: [plant.inputs] switches maps no input to the A/C request".into());
                        return false;
                    }
                    self.aux_was.get_or_insert((e.ctl.ac, e.ctl.steer, e.ctl.od_cancel));
                    e.ctl.ac = on;
                }
                note(self, if on { "A/C asked for".into() } else { "A/C off".into() });
            }
            &Action::Launch(at) => {
                let rpm = match at {
                    LaunchAt::Off => None,
                    LaunchAt::Rpm(r) => Some(r),
                    LaunchAt::RatedPct(p) => match level_rpm(host, RpmLevel::Rated) {
                        Some(rated) => Some(rated * p / 100.0),
                        None => {
                            self.push(t, line, LogKind::Fail, format!("launch {p}%: {}", level_missing(RpmLevel::Rated)));
                            return false;
                        }
                    },
                };
                if let Some(e) = host.engine() {
                    if rpm.is_some() && e.gearbox.is_some() {
                        // No clutch to slip: the car pulls away through its converter.
                        note(self, "launch: an automatic pulls away through its converter".into());
                        return false;
                    }
                    self.launch_was.get_or_insert(e.ctl.launch_rpm);
                    e.ctl.launch_rpm = rpm;
                }
                note(self, rpm.map_or("launch off".to_string(), |r| format!("launch at {r:.0} rpm")));
            }
            &Action::Steer(on) => {
                if let Some(e) = host.engine() {
                    if !e.has_steering() {
                        self.push(t, line, LogKind::Fail, "steer: this strategy and car have no power-steering input or load".into());
                        return false;
                    }
                    self.aux_was.get_or_insert((e.ctl.ac, e.ctl.steer, e.ctl.od_cancel));
                    e.ctl.steer = on;
                }
                note(self, if on { "steering against a load".into() } else { "steering released".into() });
            }
            &Action::OdCancel(on) => {
                if let Some(e) = host.engine() {
                    if !e.has_od_cancel() {
                        self.push(t, line, LogKind::Fail, "od-cancel: [plant.inputs] switches maps no input to an overdrive cancel button".into());
                        return false;
                    }
                    self.aux_was.get_or_insert((e.ctl.ac, e.ctl.steer, e.ctl.od_cancel));
                    e.ctl.od_cancel = on;
                }
                note(self, if on { "O/D cancel pressed".into() } else { "O/D cancel released".into() });
            }
            Action::WorkSwitches => {
                let want = host.koer_switches();
                if want.is_empty() {
                    note(self, "work switches: the self-test asks for none".into());
                    return false;
                }
                let names = want.iter().map(|c| c.name()).collect::<Vec<_>>().join(", ");
                note(self, format!("work switches: {names}, each on and off twice"));
                let left = want.iter().flat_map(|&c| [(c, true), (c, false), (c, true), (c, false)]).collect();
                self.pending = Pending::Switches { left, next_at: now };
                return true;
            }
            &Action::CamOpen(open) => {
                if let Some(e) = host.engine() {
                    // An engine with no cam signal: the switch would do nothing.
                    if !e.has_cam() {
                        self.push(t, line, LogKind::Fail, "fault cam-open: this strategy's engine has no cam signal".into());
                        return false;
                    }
                    self.faults_was.get_or_insert(e.ctl.faults);
                    e.ctl.faults.cam_open = open;
                }
                note(self, if open { "cam sensor open".into() } else { "cam sensor connected".into() });
            }
            &Action::GearboxUnplugged(unplugged) => {
                if let Some(e) = host.engine() {
                    // A strategy that names no gearbox signals: the switch would do nothing.
                    if e.gearbox_connector().is_empty() {
                        self.push(t, line, LogKind::Fail, "fault gearbox-unplugged: this strategy's ledger names no gearbox signals".into());
                        return false;
                    }
                    self.faults_was.get_or_insert(e.ctl.faults);
                    e.ctl.faults.gearbox_unplugged = unplugged;
                }
                note(self, if unplugged { "gearbox connector unplugged".into() } else { "gearbox connector plugged in".into() });
            }
            Action::Fault { spec, keep } => match host.add_fault(spec) {
                Ok((id, what)) => {
                    if !keep {
                        self.faults_added.push(id);
                    }
                    note(self, format!("fault {what}"));
                }
                Err(e) => {
                    self.push(t, line, LogKind::Fail, format!("fault: {e}"));
                    return false;
                }
            },
            Action::ClearFaults(which) => {
                let gone = host.clear_faults(which);
                self.faults_added.retain(|id| !gone.contains(id));
                note(self, match gone.len() {
                    0 => "no fault to clear".into(),
                    1 => "1 fault cleared".into(),
                    n => format!("{n} faults cleared"),
                });
            }
            Action::ExpectFaultCodes => {
                use crate::session::ScanResult as R;
                let faults = host.fault_codes();
                let got: Option<Vec<String>> = match &self.scan_last {
                    Some(R::Codes(c)) | Some(R::SelfTest { codes: c }) => Some(c.iter().map(|c| c.code.clone()).collect()),
                    _ => host.codes().iter().rev().find(|b| b.class == PulseClass::Fast && !b.codes.is_empty()).map(|b| b.codes.iter().map(u16::to_string).collect()),
                };
                let unknown: Vec<&str> = faults.iter().filter(|(_, c)| c.is_none()).map(|(f, _)| f.as_str()).collect();
                let want: Vec<(&str, &str)> = faults.iter().filter_map(|(f, c)| Some((f.as_str(), c.as_deref()?))).collect();
                match got {
                    _ if faults.is_empty() => self.push(t, line, LogKind::Fail, "fault codes: no fault is active".into()),
                    _ if !unknown.is_empty() => self.push(t, line, LogKind::Fail, format!("fault codes: the ledger gives no code for {}", unknown.join(", "))),
                    None => self.push(t, line, LogKind::Fail, "fault codes: no codes read".into()),
                    Some(g) => {
                        let missing: Vec<String> = want.iter().filter(|(_, c)| !g.iter().any(|x| x == c)).map(|(f, c)| format!("{c} ({f})")).collect();
                        if missing.is_empty() {
                            self.push(t, line, LogKind::Pass, format!("fault codes {}", want.iter().map(|(_, c)| *c).collect::<Vec<_>>().join(" ")));
                        } else {
                            let got = if g.is_empty() { "none".to_string() } else { g.join(" ") };
                            self.push(t, line, LogKind::Fail, format!("fault codes: wanted {}, got {got}", missing.join(", ")));
                        }
                    }
                }
            }
            Action::ExpectScanHas { codes, present } => {
                use crate::session::ScanResult as R;
                let got: Option<Vec<String>> = match &self.scan_last {
                    Some(R::Codes(c)) | Some(R::SelfTest { codes: c }) => Some(c.iter().map(|c| c.code.clone()).collect()),
                    _ => None,
                };
                match got {
                    None => self.push(t, line, LogKind::Fail, "scan codes: no codes read".into()),
                    Some(g) => {
                        let wrong: Vec<&String> = codes.iter().filter(|c| g.contains(c) != *present).collect();
                        let verb = if *present { "has" } else { "lacks" };
                        if wrong.is_empty() {
                            self.push(t, line, LogKind::Pass, format!("scan {verb} {}", codes.join(" ")));
                        } else {
                            let got = if g.is_empty() { "none".to_string() } else { g.join(" ") };
                            self.push(t, line, LogKind::Fail, format!("scan {verb} {}: got {got}", codes.join(" ")));
                        }
                    }
                }
            }
            &Action::HlosWrites(on) => match host.stop_hlos_writes(on) {
                Ok(was) => {
                    self.hlos_was.get_or_insert(was);
                    note(self, if on { "HLOS writes stopped".into() } else { "HLOS writes running".into() });
                }
                Err(e) => {
                    self.push(t, line, LogKind::Fail, format!("fault hlos-writes: {e}"));
                    return false;
                }
            },
            &Action::MapOpen(open) => {
                if let Some(e) = host.engine() {
                    // A module that reads no MAP from the plant: the switch would do nothing.
                    if !e.reads_map() {
                        self.push(t, line, LogKind::Fail, "fault map-open: this strategy has no MAP sensor input".into());
                        return false;
                    }
                    self.faults_was.get_or_insert(e.ctl.faults);
                    e.ctl.faults.map_open = open;
                }
                note(self, if open { "MAP sensor unplugged".into() } else { "MAP sensor connected".into() });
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
            Action::AnswerPrompts => match host.self_test_prompt() {
                Some(prompt) => {
                    note(self, format!("answer prompts: {} for {} s at the self-test's prompt", prompt.control.name(), prompt.hold_s));
                    self.answerer = Some(Answerer { prompt, since: now, line, answered: Vec::new(), held_until: None, over: false });
                }
                None => note(self, "answer prompts: the self-test asks for nothing".into()),
            },
            Action::KeyCycle => match host.key_cycle() {
                Ok(()) => note(self, "key cycle".into()),
                Err(e) => {
                    self.push(t, line, LogKind::Fail, format!("key cycle: {e}"));
                    self.end(host, RunStatus::Aborted(e));
                }
            },
            &Action::Key(position) => match host.set_key(position, Release::None) {
                Ok(()) => note(self, format!("key {}", position.name())),
                Err(e) => {
                    self.push(t, line, LogKind::Fail, format!("key {}: {e}", position.name()));
                    self.end(host, RunStatus::Aborted(e));
                }
            },
            &Action::KeyStart(hold) => {
                let release = hold.map_or(Release::Running { max_s: START_TIMEOUT_S }, Release::For);
                if let Err(e) = host.set_key(KeyPosition::Start, release) {
                    self.push(t, line, LogKind::Fail, format!("key start: {e}"));
                    self.end(host, RunStatus::Aborted(e));
                    return false;
                }
                self.starter_held = true;
                match hold {
                    Some(s) => {
                        note(self, format!("key start for {s} s"));
                        self.pending = Pending::Until(now + s);
                    }
                    None => {
                        note(self, "key start: cranking".into());
                        self.pending = Pending::Condition { signal: Signal::Running, cmp: Cmp::Is(true), deadline: now + START_TIMEOUT_S, abort_on_timeout: true };
                    }
                }
                return true;
            }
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
            &Action::Expect { signal, cmp } => match self.signal_value(host, signal, now) {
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
            Action::ExpectPass => {
                let blocks = host.codes();
                let got = blocks.iter().rev().find(|b| b.class == PulseClass::Fast && !b.codes.is_empty());
                match got {
                    Some(b) if codes_pass(b) => self.push(t, line, LogKind::Pass, "codes pass".to_string()),
                    Some(b) => {
                        let got_s = b.codes.iter().map(u16::to_string).collect::<Vec<_>>().join(" ");
                        self.push(t, line, LogKind::Fail, format!("codes: wanted pass, got {got_s}"))
                    }
                    None => self.push(t, line, LogKind::Fail, "codes: wanted pass, none sent".to_string()),
                }
            }
            Action::ExpectPhases(want) => {
                let names = |ps: &[StartPhase]| ps.iter().map(|p| p.name()).collect::<Vec<_>>().join(" ");
                let want_s = names(want);
                if host.phase().is_none() {
                    self.push(t, line, LogKind::Fail, format!("phases {want_s}: not available"));
                } else {
                    let t0 = self.t0.unwrap_or(now);
                    let seen: Vec<StartPhase> = host.phase_history().into_iter().filter(|&(at, _)| at >= t0).map(|(_, p)| p).collect();
                    let mut rest = seen.iter();
                    if want.iter().all(|w| rest.any(|p| p == w)) {
                        self.push(t, line, LogKind::Pass, format!("phases {want_s}"));
                    } else {
                        let seen_s = if seen.is_empty() { "none".to_string() } else { names(&seen) };
                        self.push(t, line, LogKind::Fail, format!("phases: wanted {want_s}, saw {seen_s}"));
                    }
                }
            }
            Action::Tester { source, listen } => {
                self.tester = (*source, listen.clone());
                note(self, format!("tester at {source:02X}{}", if listen.is_empty() { String::new() } else { format!(", listening to {}", hex_list(listen)) }));
            }
            Action::Scan { target, data } => {
                let request = crate::scp::Request { source: self.tester.0, listen: self.tester.1.clone(), ..crate::scp::Request::new(*target, data) };
                match host.scp_send(&request) {
                    Ok(()) => note(self, format!("scan {}", hex_list(&request.wire().unwrap_or_default()))),
                    Err(e) => {
                        self.push(t, line, LogKind::Fail, format!("scan: {e}"));
                        return false;
                    }
                }
            }
            Action::ExpectScan(want) => {
                let exchange = host.scp_exchange();
                let frames: Vec<Vec<u8>> = exchange.iter().flat_map(|e| e.responses.iter().map(|s| s.data().to_vec())).collect();
                let got = if frames.is_empty() { "none".to_string() } else { frames.iter().map(|f| hex_list(f)).collect::<Vec<_>>().join(" | ") };
                let (ok, want_s) = match want {
                    // No answer is a result only of a request the module has had.
                    None => (frames.is_empty() && exchange.is_some_and(|e| e.request.is_some_and(|r| r.index.is_some())), "none".to_string()),
                    Some(w) => (frames.iter().any(|f| f.starts_with(w)), hex_list(w)),
                };
                if ok {
                    self.push(t, line, LogKind::Pass, format!("scan {want_s}: {got}"));
                } else {
                    self.push(t, line, LogKind::Fail, format!("scan: wanted {want_s}, got {got}"));
                }
            }
            Action::ScanConnect => match host.scan_codes_link() {
                Some(k) => match host.scan_start(crate::session::ScanRequest::Connect(k)) {
                    Ok(()) => {
                        note(self, format!("scan connect {}", if k == crate::session::LinkKind::SelfTest { "self-test" } else { k.name() }));
                        self.scan_last = None;
                        self.pending = Pending::Scan { deadline: now + SCAN_STEP_TIMEOUT_S };
                        return true;
                    }
                    Err(e) => self.push(t, line, LogKind::Fail, format!("scan: {e}")),
                },
                None => self.push(t, line, LogKind::Fail, "scan: no link offers codes".into()),
            },
            Action::ScanTool(req) => match host.scan_start(req.clone()) {
                Ok(()) => {
                    note(self, format!("scan {}", scan_step_name(req)));
                    self.scan_last = None;
                    self.pending = Pending::Scan { deadline: now + SCAN_STEP_TIMEOUT_S };
                    return true;
                }
                Err(e) => self.push(t, line, LogKind::Fail, format!("scan: {e}")),
            },
            Action::ScanStart(req) => {
                if self.scan_started.is_some() {
                    self.push(t, line, LogKind::Fail, "scan start: a started job is still running ('scan wait' first)".into());
                } else {
                    match host.scan_start(req.clone()) {
                        Ok(()) => {
                            note(self, format!("scan start {}", scan_step_name(req)));
                            self.scan_last = None;
                            self.scan_started = Some((line, now + SCAN_STEP_TIMEOUT_S));
                        }
                        Err(e) => self.push(t, line, LogKind::Fail, format!("scan: {e}")),
                    }
                }
            }
            Action::ScanWait => {
                note(self, "scan wait".into());
                if self.scan_started.is_some() {
                    self.pending = Pending::ScanStarted;
                    return true;
                }
            }
            Action::ExpectScanCodes(want) => {
                use crate::session::ScanResult as R;
                let got: Option<Vec<String>> = match &self.scan_last {
                    Some(R::Codes(c)) | Some(R::SelfTest { codes: c }) => Some(c.iter().map(|c| c.code.clone()).collect()),
                    _ => None,
                };
                let show = |v: &[String]| if v.is_empty() { "none".to_string() } else { v.join(" ") };
                match got {
                    None => self.push(t, line, LogKind::Fail, "scan codes: no codes read".into()),
                    Some(mut g) => {
                        let mut w = want.clone();
                        g.sort();
                        w.sort();
                        if g == w {
                            self.push(t, line, LogKind::Pass, format!("scan codes {}", show(want)));
                        } else {
                            self.push(t, line, LogKind::Fail, format!("scan codes: wanted {}, got {}", show(want), show(&g)));
                        }
                    }
                }
            }
            &Action::ExpectScanValue { pid, lo, hi } => {
                use crate::session::ScanResult as R;
                let v = match &self.scan_last {
                    Some(R::Live { values, .. }) | Some(R::FreezeFrame { values, .. }) => values.iter().find(|v| v.pid == pid).and_then(|v| match v.readings.first() {
                        Some(crate::obd::Reading::Value { value, .. }) => *value,
                        _ => None,
                    }),
                    _ => None,
                };
                match v {
                    Some(x) if (lo..=hi).contains(&x) => self.push(t, line, LogKind::Pass, format!("scan {pid:02X} {lo}..{hi}: {x}")),
                    Some(x) => self.push(t, line, LogKind::Fail, format!("scan {pid:02X} {lo}..{hi}: {x}")),
                    None => self.push(t, line, LogKind::Fail, format!("scan {pid:02X}: no value")),
                }
            }
            Action::Log(s) => self.push(t, line, LogKind::Info, s.clone()),
            &Action::TimerStart { until } => {
                note(self, match until {
                    Some((sig, cmp)) => format!("timer start until {} {cmp}", sig.name()),
                    None => "timer start".to_string(),
                });
                self.timer = Some(Stopwatch { t0: now, line, until, stopped: None });
            }
        }
        false
    }
}

/// A scan step's words as the routine wrote them.
fn scan_step_name(r: &crate::session::ScanRequest) -> String {
    use crate::session::{CodeClass, LinkKind, ScanRequest as R, SelfTestKind};
    match r {
        R::Connect(k) => format!("connect {}", if *k == LinkKind::SelfTest { "self-test" } else { k.name() }),
        R::Disconnect => "disconnect".into(),
        R::Codes(CodeClass::Pending) => "read pending".into(),
        R::Codes(_) => "read codes".into(),
        R::FreezeFrame => "read freeze".into(),
        R::Clear => "clear".into(),
        R::Live { pids, .. } if pids.is_empty() => "live".into(),
        R::Live { pids, .. } => format!("live {}", hex_list(pids)),
        R::SelfTest(SelfTestKind::Koeo) => "self-test koeo".into(),
        R::SelfTest(SelfTestKind::Koer) => "self-test koer".into(),
        R::Raw(_) => "raw".into(),
        R::Stop => "stop".into(),
    }
}

/// What a scan job gave, as a log line.
fn scan_summary(r: &crate::session::ScanResult) -> String {
    use crate::session::ScanResult as R;
    let codes = |c: &[crate::session::ScanCode]| {
        if c.is_empty() {
            "none".to_string()
        } else {
            c.iter().map(|c| match &c.text {
                Some(t) => format!("{} ({})", c.code, t.text),
                None => c.code.clone(),
            }).collect::<Vec<_>>().join(", ")
        }
    };
    match r {
        R::Connected(l) => format!("connected, {}", l.kind.name()),
        R::Disconnected => "disconnected".into(),
        R::Live { values, .. } => format!("{} values", values.len()),
        R::FreezeFrame { values, .. } => format!("freeze frame, {} values", values.len()),
        R::Codes(c) => format!("codes: {}", codes(c)),
        R::SelfTest { codes: c } => format!("self-test codes: {}", codes(c)),
        R::Cleared => "cleared".into(),
        R::Raw(_) => "answered".into(),
    }
}

/// Bytes as a bus monitor prints them: `41 6B 10`.
fn hex_list(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
}

impl Routine {
    /// Whether any step needs the engine simulator as the vehicle.
    pub fn needs_engine(&self) -> bool {
        self.steps.iter().any(|s| needs_engine(&s.action))
    }

    /// Whether any step grounds or opens STI or expects trouble codes (a self-test profile).
    pub fn uses_self_test(&self) -> bool {
        self.steps.iter().any(|s| matches!(s.action, Action::Sti(_) | Action::ExpectCodes(_) | Action::ExpectPass))
    }

    /// Whether any step is a key cycle or turns the key to Off or Acc, which power the module off
    /// (a key-cycle profile).
    pub fn uses_key_cycle(&self) -> bool {
        self.steps.iter().any(|s| matches!(s.action, Action::KeyCycle | Action::Key(KeyPosition::Off | KeyPosition::Acc)))
    }
}

/// Whether a fast block is a pass: its codes without the separator (on-demand and memory) are
/// not empty and are all the pass code, 11 (A9L's two-digit codes) or 111 (ANY1's three-digit
/// ones; FACT, run `koeo_pass`). A block of the separator alone is not a pass.
pub fn codes_pass(b: &StoBlock) -> bool {
    let (on_demand, memory) = b.split_at_separator();
    let codes: Vec<u16> = on_demand.into_iter().chain(memory).collect();
    !codes.is_empty() && (codes.iter().all(|&c| c == 11) || codes.iter().all(|&c| c == 111))
}

/// Steps that mean nothing without the engine simulator. (`stop` does nothing without one, so a
/// self-test routine that starts with it also runs on the bench.) The key needs it only for
/// START (a starter to crank); the start phase is the strategy's.
fn needs_engine(a: &Action) -> bool {
    match a {
        Action::Stop | Action::Sti(_) | Action::AnswerPrompts | Action::WorkSwitches | Action::KeyCycle | Action::Key(_) | Action::Wait(_) | Action::ExpectCodes(_) | Action::ExpectPass | Action::ExpectPhases(_) | Action::Log(_) => false,
        Action::Tester { .. } | Action::Scan { .. } | Action::ExpectScan(_) | Action::ScanTool(_) | Action::ScanConnect | Action::ScanStart(_) | Action::ScanWait | Action::ExpectScanCodes(_) | Action::ExpectScanValue { .. } | Action::ExpectScanHas { .. } => false,
        // A wire fault is the harness's, not the engine's: it acts with any plant.
        Action::Fault { .. } | Action::ClearFaults(_) | Action::ExpectFaultCodes => false,
        Action::WaitUntil { signal, .. } | Action::Expect { signal, .. } => !signal.module_only(),
        Action::TimerStart { until } => until.is_some_and(|(s, _)| !s.module_only()),
        _ => true,
    }
}

fn shown(signal: Signal, v: f64) -> String {
    if signal == Signal::Phase {
        phase_of(v).map_or(NO_VALUE.into(), |p| p.name().into())
    } else if signal.is_flag() {
        if v != 0.0 { "set".into() } else { "clear".into() }
    } else if signal == Signal::Timer {
        format!("{v:.2} s")
    } else {
        format!("{v:.1}")
    }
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
/// The speed `level` names now: the engine file's rated power speed, or the strategy's desired
/// idle; `None` where the engine file or the profile gives none.
fn level_rpm(host: &mut dyn RoutineHost, level: RpmLevel) -> Option<f64> {
    match level {
        RpmLevel::Rated => host.engine().and_then(|e| e.cfg.rated_rpm),
        RpmLevel::Idle => host.idle_rpm(),
    }
}

fn level_missing(level: RpmLevel) -> &'static str {
    match level {
        RpmLevel::Rated => "the engine file gives no rated power speed",
        RpmLevel::Idle => "the strategy's profile maps no desired idle",
    }
}

pub fn value(host: &mut dyn RoutineHost, signal: Signal) -> Option<f64> {
    let flag = |b: bool| if b { 1.0 } else { 0.0 };
    // The start phase and the key, from the host's phase reading.
    match signal {
        Signal::Phase => return host.phase().map(|r| phase_code(r.phase)),
        Signal::Powered => return host.phase().map(|r| flag(r.module_on)),
        // The pump's output bit is only read through the phase profile; an estimated phase
        // has none.
        Signal::FuelPump => return host.phase().filter(|r| r.source == PhaseSource::Strategy).map(|r| flag(r.pump_on)),
        Signal::Starter => return host.phase().map(|r| flag(r.key.starter())),
        Signal::Atmr1 => return host.phase().and_then(|r| r.atmr1),
        // The routine's stopwatch: the runner reads it ([`RoutineRun`]), not the host.
        Signal::Timer => return None,
        Signal::CodesSent => {
            // A fast block of codes, then a slow block. A fast block that is only the separator
            // (one pulse, read as 10) carries no code: a module that blips its output at a key
            // cycle and then prompts the operator with a slow pulse has not sent its codes yet.
            let blocks = host.codes();
            let fast = blocks.iter().position(|b| b.class == PulseClass::Fast && b.codes.iter().any(|&c| c != 10));
            return Some(flag(fast.is_some_and(|i| blocks[i + 1..].iter().any(|b| b.class == PulseClass::Slow))));
        }
        _ => {}
    }
    let r = host.readings();
    match signal {
        Signal::IdleTarget => return host.idle_rpm(),
        Signal::IdleError => {
            let idle = host.idle_rpm()?;
            return host.engine().map(|e| e.state.rpm - idle);
        }
        Signal::EcuRpmError => {
            let ecu = r.map(|r| r.rpm)?;
            return host.engine().map(|e| ecu - e.state.rpm);
        }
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
        Signal::RatedPct => s.rpm / e.cfg.rated_rpm? * 100.0,
        Signal::Ve => {
            // Heywood's volumetric efficiency: the air the engine takes over the swept volume's
            // worth of air at the inlet (ambient) density, per 720 degrees.
            let rho = e.cfg.baro_kpa * 1000.0 / (287.05 * (e.ctl.ambient_c + 273.15));
            let swept_kgh = rho * e.cfg.geometry.displacement_l * 1e-3 * s.rpm / 120.0 * 3600.0;
            if swept_kgh <= 0.0 {
                return None;
            }
            s.airflow_kgh / swept_kgh
        }
        Signal::Map => s.map_ratio * e.cfg.baro_kpa,
        Signal::Boost => (s.map_ratio - 1.0) * e.cfg.baro_kpa,
        Signal::BoostDuty => e.out.boost_duty? * 100.0,
        Signal::Bypass => e.out.boost.filter(|b| b.kind == crate::defs::BoostKind::Roots)?.bypass * 100.0,
        Signal::TurboRpm => e.out.boost.filter(|b| b.kind == crate::defs::BoostKind::Turbo)?.turbo_rpm,
        Signal::Wastegate => e.out.boost.filter(|b| b.kind == crate::defs::BoostKind::Turbo)?.wastegate * 100.0,
        Signal::Lambda => s.lambda.mean(),
        Signal::Spark => e.out.spark_adv?,
        Signal::Isc => e.out.isc_duty * 100.0,
        Signal::Torque => s.torque_nm,
        Signal::Vbat => s.vbat,
        Signal::AcClutch => flag(s.ac_clutch),
        Signal::AcHighPressure => flag(s.ac_high_pressure),
        Signal::Fan => flag(s.fan_on),
        Signal::Runner => s.runner_position,
        Signal::Running => flag(e.mode() == EngineMode::Run),
        Signal::Stalled => flag(s.stalled),
        Signal::Cranking => flag(e.mode() == EngineMode::Crank),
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

/// Machine states between two polls of a running routine (20 ms emulated) on a machine of `sps`
/// states per second.
pub fn routine_poll_states(sps: u64) -> u64 {
    sps / 50
}

/// A grid-polled routine's slack on its deadlines ([`RoutineHost::poll_slack_s`]), seconds: far
/// more than the rounding of a time near an hour (1e-12 s), far less than a machine state.
pub const ROUTINE_POLL_SLACK_S: f64 = 1e-9;

/// When a running routine is polled: on a fixed grid of [`routine_poll_states`] from its first
/// poll, whatever runs the machine in between. A routine's steps (STI, the throttle, the key)
/// act at a poll, so polling wherever a run happened to stop (a frame's budget, a wall-clock
/// deadline, a test's slice) moved them by up to a slice and changed what the engine and the
/// module did after. On the grid the slice size changes nothing: a run is cut at the next grid
/// point ([`RoutineClock::slice`]) and the routine is polled only once it is reached
/// ([`RoutineClock::due`]), at the first instruction boundary at or after it, and told the grid
/// point's time ([`RoutineHost::now_s`]), so a wait of whole grid steps ends on its own point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoutineClock {
    next: Option<u64>,
    /// The grid's step, machine states.
    step: u64,
}

impl Default for RoutineClock {
    /// The grid at the default machine rate.
    fn default() -> RoutineClock {
        RoutineClock::new(DEFAULT_STATES_PER_SECOND)
    }
}

impl RoutineClock {
    /// A clock for a machine of `sps` states per second, not started.
    pub fn new(sps: u64) -> RoutineClock {
        RoutineClock { next: None, step: routine_poll_states(sps) }
    }

    /// States to run from `now` without passing the next grid point, at most `max`.
    pub fn slice(&self, now: u64, max: u64) -> u64 {
        match self.next {
            Some(n) if n > now => max.min(n - now),
            _ => max.min(self.step),
        }
    }

    /// The grid point the routine is polled at, if it is due at `now`: the first call (the
    /// routine's start, `now` itself), or the latest grid point reached. A clock that went back
    /// (a reset) starts the grid again.
    pub fn due(&mut self, now: u64) -> Option<u64> {
        match self.next {
            Some(n) if now < n && n - now <= self.step => None,
            Some(n) if now >= n => {
                let point = n + (now - n) / self.step * self.step;
                self.next = Some(point + self.step);
                Some(point)
            }
            _ => {
                self.next = Some(now + self.step);
                Some(now)
            }
        }
    }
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
    /// The machine state of the last key-on (the start, a key cycle or a power-on edge): an HSO
    /// STO line decodes from here, since a reset does not empty the HSO log.
    key_on: u64,
}

impl BenchHost {
    /// The STO log must cover a whole routine (the UI drains it after every run instead): the
    /// LSO change log, and for an HSO STO line the HSO command log. With a key-cycle profile the
    /// key can power the module off (its Keep-Alive Memory range); without one the module never
    /// powers off.
    // Gate: CONSUMERS[key_cycle] "RoutineHost::set_key" (the KAM range Off and Acc need).
    pub fn new(mut cpu: Cpu, engine: EngineSim) -> BenchHost {
        cpu.bus.periph.lso_log_limit = 5_000_000;
        let l = engine.cfg.ledger.ledger().clone();
        // Gate: CONSUMERS[self_test] "RoutineHost::codes" (the log its HSO line decodes from).
        if l.profile.self_test.as_ref().is_some_and(|t| t.sto_hso().is_some()) {
            cpu.bus.periph.hso_log_limit = cpu.bus.periph.hso_log_limit.max(harness::HSO_STO_LOG_LIMIT);
        }
        let power = ModulePower::new(l.profile.key_cycle.as_ref().map(|k| k.kam.clone()));
        let phase_profile = PhaseProfile::from_ledger(&l).ok();
        let key_on = cpu.states;
        BenchHost { cpu, engine, power, phase: PhaseTracker::default(), phase_profile, key_on }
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
        let end = self.power.run_end(self.cpu.states, seconds, self.cpu.states_per_second());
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
        self.key_on = self.cpu.states;
    }
}

/// The engine's ledger gates the hooks as the session's does: readings need a dashboard profile
/// (always there, since `engine` requires it), STI and codes a self-test profile, key cycles and
/// key Off/Acc a key-cycle profile, and the strategy's phase a phase profile (estimated from the
/// engine without one).
impl RoutineHost for BenchHost {
    fn now_s(&self) -> f64 {
        self.cpu.bus.periph.states as f64 / self.cpu.states_per_second() as f64
    }
    fn engine(&mut self) -> Option<&mut EngineSim> {
        Some(&mut self.engine)
    }
    // Gate: CONSUMERS[dashboard] "RoutineHost::readings".
    fn readings(&self) -> Option<DashboardReadings> {
        // An unpowered module has no readings (its RAM is lost), not zeros.
        self.engine.cfg.ledger.dashboard().filter(|_| self.power.module_on()).map(|d| DashboardReadings::read_with(d, self.phase_profile.as_ref(), &self.cpu))
    }
    fn idle_rpm(&self) -> Option<f64> {
        let e = self.engine.cfg.ledger.ledger().profile.idle_rpm.as_ref()?;
        self.power.module_on().then(|| crate::ledger::read_ram(e, &self.cpu))
    }
    // Gate: CONSUMERS[self_test] "RoutineHost::set_sti".
    fn set_sti(&mut self, grounded: bool) {
        let Some(t) = self.engine.cfg.ledger.ledger().profile.self_test.as_ref() else { return };
        let p = &mut self.cpu.bus.periph;
        let pins = t.apply_sti(p, p.hsi_pins(), grounded);
        p.set_hsi_pins(pins);
    }
    /// The legacy zero-time key cycle; refused while the key is Off or Acc, before anything
    /// changes.
    // Gate: CONSUMERS[key_cycle] "RoutineHost::key_cycle".
    fn key_cycle(&mut self) -> Result<(), String> {
        let l = self.engine.cfg.ledger.ledger().clone();
        let Some(k) = l.profile.key_cycle.as_ref() else {
            return Err(format!("key cycle needs a key-cycle profile, and {} has none", l.title()));
        };
        if !self.power.key().vpwr() {
            return Err("Ignition off".into());
        }
        self.engine.key_off(&mut self.cpu);
        power::key_cycle(&mut self.cpu, &mut self.power, &k.kam)?;
        self.cpu.bus.periph.clear_lso_log();
        self.key_on = self.cpu.states;
        Ok(())
    }
    // Gate: CONSUMERS[self_test] "RoutineHost::codes".
    fn codes(&mut self) -> Vec<StoBlock> {
        match self.engine.cfg.ledger.ledger().profile.self_test.as_ref() {
            Some(t) => harness::sto_blocks_on(&self.cpu, t, self.key_on),
            None => Vec::new(),
        }
    }
    // Gate: CONSUMERS[self_test] "RoutineHost::self_test_prompt".
    fn self_test_prompt(&self) -> Option<SelfTestPrompt> {
        self.engine.cfg.ledger.ledger().profile.self_test.as_ref().and_then(|t| t.prompt)
    }
    fn koer_switches(&self) -> Vec<DriverControl> {
        self.engine.cfg.ledger.ledger().profile.koer_switches.clone()
    }
    /// The engine plant's controls; the switch input follows them.
    fn work_control(&mut self, control: DriverControl, on: bool) -> Result<(), String> {
        self.engine.work_control(control, on);
        Ok(())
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
        self.phase.all(self.cpu.states_per_second())
    }
}

/// Why a gear past the vehicle's last is refused: its gear count, or no vehicle at all.
pub fn gear_limit(gears: u8) -> String {
    if gears == 0 { "the strategy names no vehicle, so the engine runs in neutral only".into() } else { format!("the vehicle has {gears} gears") }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Automatics T8: an automatic's lever and its rollers.
    #[test]
    fn parses_the_tester_steps() {
        use crate::scp::Target;
        let r = parse("tester F5 listen 6B 0x93\nscan functional 6A 01 0c\nscan physical 10 31 81\nexpect scan 7F 31\nexpect scan none\n").unwrap();
        let actions: Vec<Action> = r.steps.into_iter().map(|s| s.action).collect();
        assert_eq!(
            actions,
            [
                Action::Tester { source: 0xF5, listen: vec![0x6B, 0x93] },
                Action::Scan { target: Target::Functional(0x6A), data: vec![0x01, 0x0C] },
                Action::Scan { target: Target::Physical(0x10), data: vec![0x31, 0x81] },
                Action::ExpectScan(Some(vec![0x7F, 0x31])),
                Action::ExpectScan(None),
            ]
        );
        assert!(!parse("scan physical 10 13\nexpect scan 53\n").unwrap().needs_engine());
        for bad in ["scan functional 6A", "scan node 10 13", "scan physical 10 1 2 3 4 5 6 7 8 9", "scan physical 100 13", "tester", "tester F1 hear 6B", "expect scan", "expect scan zz"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_host_without_a_bus_fails_a_scan() {
        let mut host = KeyHost::new();
        let mut run = RoutineRun::new(parse("scan physical 10 13\nexpect scan none\n").unwrap());
        run.poll(&mut host);
        assert_eq!((run.passed, run.failed), (0, 2), "{:?}", run.log);
    }

    #[test]
    fn parses_the_volumetric_efficiency_signal() {
        let r = parse("expect ve > 0.4\nwait until ve >= 0.6 timeout 5\n").unwrap();
        assert!(matches!(r.steps[0].action, Action::Expect { signal: Signal::Ve, cmp: Cmp::Gt(x) } if x == 0.4), "{:?}", r.steps[0].action);
        assert!(!Signal::Ve.module_only(), "ve is the plant's, from the engine file's displacement");
        assert_eq!(Signal::Ve.name(), "ve");
    }

    #[test]
    fn parses_lever_and_hold_speed() {
        let r = parse("lever OD\nhold-speed 40\nhold-speed off\nlever 2\n").unwrap();
        let actions: Vec<_> = r.steps.iter().map(|s| s.action.clone()).collect();
        assert_eq!(actions, [Action::Lever("OD".into()), Action::HoldSpeed(Some(40.0)), Action::HoldSpeed(None), Action::Lever("2".into())]);
        for bad in ["lever\n", "lever OD 2\n", "hold-speed fast\n", "hold-speed 500\n"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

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

    /// `timer start [until ...]`: the stopwatch step and its refusals.
    #[test]
    fn timer_start_parses_with_and_without_a_condition() {
        let r = parse("timer start\ntimer start until mph >= 60\nexpect timer < 30\n").unwrap();
        let a: Vec<&Action> = r.steps.iter().map(|s| &s.action).collect();
        assert_eq!(a[0], &Action::TimerStart { until: None });
        assert_eq!(a[1], &Action::TimerStart { until: Some((Signal::Mph, Cmp::Ge(60.0))) });
        assert_eq!(a[2], &Action::Expect { signal: Signal::Timer, cmp: Cmp::Lt(30.0) });
        assert!(r.needs_engine(), "until mph needs the engine");
        assert!(!parse("timer start\n").unwrap().needs_engine(), "a bare stopwatch does not");
        for bad in ["timer", "timer stop", "timer start until timer > 1", "timer start until mph >= 60 soon"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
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
            ("gear X\n", 1, "N, top or a gear number"),
            ("rpm fast\n", 1, "rpm"),
            ("fly\n", 1, "unknown step"),
        ] {
            let e = parse(text).unwrap_err();
            assert_eq!(e.line, line, "{text:?}");
            assert!(e.message.contains(part), "{text:?}: {}", e.message);
        }
    }

    /// RUTH R13: the forms that name a speed or gear by what it is.
    #[test]
    fn named_speeds_and_top_gear_parse() {
        let r = parse("gear top\nrpm rated over 30\nrpm idle\nhold idle\nhold rated\nexpect idle-error -150..200\nwait until rated-pct >= 100\nwait until codes-sent\nexpect ecu-rpm-error -50..50\n").unwrap();
        let a: Vec<Action> = r.steps.iter().map(|s| s.action.clone()).collect();
        assert_eq!(a[..5], [Action::GearTop, Action::RpmTo { level: RpmLevel::Rated, over: 30.0 }, Action::RpmTo { level: RpmLevel::Idle, over: 0.0 }, Action::HoldAt(RpmLevel::Idle), Action::HoldAt(RpmLevel::Rated)]);
        assert_eq!(a[5], Action::Expect { signal: Signal::IdleError, cmp: Cmp::Range(-150.0, 200.0) });
        assert_eq!(a[7], Action::WaitUntil { signal: Signal::CodesSent, cmp: Cmp::Is(true), timeout: DEFAULT_UNTIL_TIMEOUT_S });
        assert!(r.needs_engine(), "the named speeds need the engine");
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

    /// T21: the key and phase lines parse to their actions.
    #[test]
    fn key_and_phase_lines_parse() {
        let text = "key off\nkey acc\nkey run\nkey ii\nkey start for 2\nkey start\nkey iii\nexpect phase closed-loop\nwait until phase prime timeout 3\nexpect phases power-up prime key-on\nexpect powered\nexpect not fuel-pump\nexpect starter\nexpect atmr1 >= 45\nkey cycle\n";
        let actions: Vec<_> = parse(text).unwrap().steps.into_iter().map(|s| s.action).collect();
        use StartPhase::*;
        assert_eq!(actions, [
            Action::Key(KeyPosition::Off),
            Action::Key(KeyPosition::Acc),
            Action::Key(KeyPosition::On),
            Action::Key(KeyPosition::On),
            Action::KeyStart(Some(2.0)),
            Action::KeyStart(None),
            Action::KeyStart(None),
            Action::Expect { signal: Signal::Phase, cmp: Cmp::Phase(ClosedLoop) },
            Action::WaitUntil { signal: Signal::Phase, cmp: Cmp::Phase(Prime), timeout: 3.0 },
            Action::ExpectPhases(vec![PowerUp, Prime, KeyOn]),
            Action::Expect { signal: Signal::Powered, cmp: Cmp::Is(true) },
            Action::Expect { signal: Signal::FuelPump, cmp: Cmp::Is(false) },
            Action::Expect { signal: Signal::Starter, cmp: Cmp::Is(true) },
            Action::Expect { signal: Signal::Atmr1, cmp: Cmp::Ge(45.0) },
            Action::KeyCycle,
        ]);
    }

    /// T21: a negative or non-finite START hold, an unknown position or phase, and stray words
    /// are refused with the line.
    #[test]
    fn key_and_phase_lines_are_checked() {
        for (text, part) in [
            ("key start for -1\n", "must not be negative"),
            ("key start for nan\n", "not a finite number"),
            ("key sideways\n", "key: use"),
            ("key\n", "key: use"),
            ("key on now\n", "key: use"),
            ("key start in 2\n", "key: use"),
            ("expect phase idling\n", "unknown phase 'idling'"),
            ("wait until phase crank-ish timeout 2\n", "unknown phase 'crank-ish'"),
            ("expect phases crank flying\n", "unknown phase 'flying'"),
            ("expect phases\n", "at least one phase"),
            ("wait until phase\n", "phase needs a name"),
            ("expect phase crank now\n", "unexpected 'now'"),
            ("expect not phase crank\n", "only applies to flags"),
        ] {
            let e = parse(text).unwrap_err();
            assert!(e.message.contains(part) && e.line == 1, "{text:?}: {e}");
        }
    }

    /// T39: `key off` and `key acc` power the module off, so a routine with them needs the
    /// key-cycle profile, as `key cycle` does; `key on` and START do not. Only START needs the
    /// engine (a starter to crank), and the phase lines read the strategy.
    #[test]
    fn key_off_lines_need_key_cycle() {
        for (text, uses) in [("key off\n", true), ("key acc\n", true), ("key i\n", true), ("key cycle\n", true), ("key on\n", false), ("key start for 1\n", false), ("key start\n", false)] {
            assert_eq!(parse(text).unwrap().uses_key_cycle(), uses, "{text:?}");
        }
        for (text, engine) in [
            ("key start\n", true),
            ("key start for 1\n", true),
            ("key off\nkey acc\nkey on\nexpect phases prime\nexpect phase crank\nwait until fuel-pump timeout 2\nexpect atmr1 > 1\n", false),
        ] {
            assert_eq!(parse(text).unwrap().needs_engine(), engine, "{text:?}");
        }
    }

    #[test]
    fn phase_values_round_trip() {
        for p in StartPhase::ALL {
            assert_eq!(phase_of(phase_code(p)), Some(p));
            assert!(Cmp::Phase(p).test(phase_code(p)));
            assert_eq!(shown(Signal::Phase, phase_code(p)), p.name());
            assert_eq!(Cmp::Phase(p).to_string(), p.name());
        }
        assert!(!Cmp::Phase(StartPhase::Prime).test(phase_code(StartPhase::Crank)));
        for v in [-1.0, 0.5, StartPhase::ALL.len() as f64] {
            assert_eq!(phase_of(v), None, "{v}");
        }
    }

    /// A host with a key and a phase history but no machine: the clock moves only when the test
    /// says so.
    struct KeyHost {
        t: f64,
        engine: EngineSim,
        key: KeyPosition,
        history: Vec<(f64, StartPhase)>,
        keys: Vec<(KeyPosition, Release)>,
        source: PhaseSource,
    }

    impl KeyHost {
        fn new() -> KeyHost {
            KeyHost { t: 10.0, engine: EngineSim::for_ledger(crate::library::tests::gufb()).unwrap(), key: KeyPosition::On, history: Vec::new(), keys: Vec::new(), source: PhaseSource::Strategy }
        }
    }

    impl RoutineHost for KeyHost {
        fn now_s(&self) -> f64 {
            self.t
        }
        fn engine(&mut self) -> Option<&mut EngineSim> {
            Some(&mut self.engine)
        }
        fn readings(&self) -> Option<DashboardReadings> {
            None
        }
        fn set_sti(&mut self, _: bool) {}
        fn key_cycle(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn codes(&mut self) -> Vec<StoBlock> {
            Vec::new()
        }
        fn set_key(&mut self, position: KeyPosition, release: Release) -> Result<(), String> {
            self.keys.push((position, release));
            self.key = position;
            Ok(())
        }
        fn phase(&self) -> Option<PhaseReadout> {
            let phase = self.history.last().map_or(StartPhase::KeyOn, |h| h.1);
            Some(PhaseReadout::bare(phase, self.source, self.key, self.key.vpwr()))
        }
        fn phase_history(&self) -> Vec<(f64, StartPhase)> {
            self.history.clone()
        }
    }

    /// T44 (unit): `start` with the key off ends the routine at once with "Ignition off".
    #[test]
    fn start_with_the_ignition_off_aborts_at_once() {
        let mut host = KeyHost::new();
        let mut run = RoutineRun::new(parse("key off\nstart\nwait 5\n").unwrap());
        run.poll(&mut host);
        assert_eq!(run.status, RunStatus::Aborted("Ignition off".into()));
        assert_eq!(run.log.last().map(|l| (l.line, l.kind, l.text.as_str())), Some((2, LogKind::Fail, "start: Ignition off")));
        assert_eq!(host.engine.mode(), EngineMode::Off, "nothing cranked");
    }

    /// `key start` holds START until the engine runs (with START_TIMEOUT_S as the key's own
    /// deadline); a routine stopped while the key is still at START turns it back to On, and one
    /// stopped after the key left START leaves the key alone.
    #[test]
    fn a_stopped_routine_releases_the_starter() {
        let mut host = KeyHost::new();
        let mut run = RoutineRun::new(parse("key start\nwait 1\n").unwrap());
        run.poll(&mut host);
        assert_eq!(host.keys, [(KeyPosition::Start, Release::Running { max_s: START_TIMEOUT_S })]);
        host.t += 1.0;
        run.poll(&mut host);
        run.cancel(&mut host);
        assert_eq!(host.keys.last(), Some(&(KeyPosition::On, Release::None)));
        assert_eq!(host.key, KeyPosition::On);

        let mut host = KeyHost::new();
        let mut run = RoutineRun::new(parse("key start for 3\nwait 1\n").unwrap());
        run.poll(&mut host);
        assert_eq!(host.keys, [(KeyPosition::Start, Release::For(3.0))]);
        host.key = KeyPosition::On; // sprang back
        run.cancel(&mut host);
        assert_eq!(host.keys.len(), 1, "the key had left START");

        // Once the step is over the routine no longer holds the key.
        let mut host = KeyHost::new();
        let mut run = RoutineRun::new(parse("key start for 0.5\nwait 5\n").unwrap());
        run.poll(&mut host);
        host.t += 0.5;
        run.poll(&mut host);
        run.cancel(&mut host);
        assert_eq!(host.keys.len(), 1);
    }

    /// `expect phases` looks at the phases since the routine started, in order, and allows
    /// others between them.
    #[test]
    fn expect_phases_is_an_ordered_subsequence_since_the_start() {
        let mut host = KeyHost::new();
        host.history = vec![(9.0, StartPhase::Crank), (10.5, StartPhase::PowerUp), (11.0, StartPhase::Prime), (12.0, StartPhase::KeyOn), (13.0, StartPhase::Crank)];
        let text = "wait 5\nexpect phases power-up prime crank\nexpect phases prime power-up\nexpect phases crank crank\nexpect phase crank\n";
        let mut run = RoutineRun::new(parse(text).unwrap());
        run.poll(&mut host);
        host.t += 5.0;
        run.poll(&mut host);
        let checks: Vec<(LogKind, &str)> = run.log.iter().filter(|l| l.kind != LogKind::Step && l.line > 0).map(|l| (l.kind, l.text.as_str())).collect();
        assert_eq!(checks, [
            (LogKind::Pass, "phases power-up prime crank"),
            (LogKind::Fail, "phases: wanted prime power-up, saw power-up prime key-on crank"),
            (LogKind::Fail, "phases: wanted crank crank, saw power-up prime key-on crank"),
            (LogKind::Pass, "phase crank: crank"),
        ]);
    }

    /// The fuel pump is a strategy RAM read: on a host whose phase is estimated (from the engine
    /// plant or the module's power) it is not available, rather than a confident "clear".
    #[test]
    fn fuel_pump_needs_the_strategy_phase() {
        let text = "expect not fuel-pump\nexpect fuel-pump\n";
        let checks = |source: PhaseSource| {
            let mut host = KeyHost::new();
            host.source = source;
            let mut run = RoutineRun::new(parse(text).unwrap());
            run.poll(&mut host);
            run.log.iter().filter(|l| l.kind != LogKind::Step && l.line > 0).map(|l| (l.kind, l.text.clone())).collect::<Vec<_>>()
        };
        assert_eq!(checks(PhaseSource::Strategy), [(LogKind::Pass, "fuel-pump clear: clear".to_string()), (LogKind::Fail, "fuel-pump set: clear".to_string())]);
        for source in [PhaseSource::Plant, PhaseSource::PowerOnly] {
            assert_eq!(
                checks(source),
                [(LogKind::Fail, "fuel-pump clear: not available".to_string()), (LogKind::Fail, "fuel-pump set: not available".to_string())],
                "{source:?}"
            );
        }
    }

    /// `expect codes pass`: the latest fast block, without its separator, is all 11 or all 111;
    /// the log reads "codes pass" or names what was sent.
    #[test]
    fn expect_codes_pass_takes_eleven_or_one_eleven() {
        assert_eq!(parse("expect codes pass\n").unwrap().steps[0].action, Action::ExpectPass);
        assert!(parse("expect codes pass 11\n").unwrap_err().message.contains("unexpected '11'"));
        let block = |codes: &[u16]| StoBlock { class: PulseClass::Fast, start: 0.0, end: 0.0, pulses: 0, codes: codes.to_vec() };
        for (codes, pass) in [
            (&[11, 10, 11][..], true),
            (&[11][..], true),
            (&[111, 10, 111][..], true),
            (&[111][..], true),
            (&[11, 10, 111][..], false),
            (&[226, 10, 111][..], false),
            (&[11, 10, 12][..], false),
            (&[10][..], false),
        ] {
            assert_eq!(codes_pass(&block(codes)), pass, "{codes:?}");
        }
        // Through a run: the latest fast block decides, and the log says what it saw.
        struct Codes(Vec<StoBlock>);
        impl RoutineHost for Codes {
            fn now_s(&self) -> f64 {
                0.0
            }
            fn engine(&mut self) -> Option<&mut EngineSim> {
                None
            }
            fn readings(&self) -> Option<DashboardReadings> {
                None
            }
            fn set_sti(&mut self, _: bool) {}
            fn key_cycle(&mut self) -> Result<(), String> {
                Ok(())
            }
            fn codes(&mut self) -> Vec<StoBlock> {
                self.0.clone()
            }
        }
        let mut slow = block(&[226, 226]);
        slow.class = PulseClass::Slow;
        for (blocks, text) in [
            (vec![block(&[10]), block(&[111, 10, 111]), slow], "codes pass"),
            (vec![block(&[111, 10, 111]), block(&[226, 10, 111])], "codes: wanted pass, got 226 10 111"),
            (vec![block(&[10])], "codes: wanted pass, got 10"),
            (vec![], "codes: wanted pass, none sent"),
        ] {
            let mut run = RoutineRun::new(parse("expect codes pass\n").unwrap());
            run.poll(&mut Codes(blocks));
            let check = run.log.iter().find(|l| matches!(l.kind, LogKind::Pass | LogKind::Fail)).map(|l| (l.kind == LogKind::Pass, l.text.as_str()));
            assert_eq!(check, Some((text == "codes pass", text)));
        }
    }

    /// `codes-sent` waits for a fast block that holds a code: a lone separator from a key-cycle
    /// blip, then a slow one-pulse prompt, is not the codes.
    #[test]
    fn codes_sent_needs_a_fast_block_with_a_code() {
        struct Codes(Vec<StoBlock>);
        impl RoutineHost for Codes {
            fn now_s(&self) -> f64 {
                0.0
            }
            fn engine(&mut self) -> Option<&mut EngineSim> {
                None
            }
            fn readings(&self) -> Option<DashboardReadings> {
                None
            }
            fn set_sti(&mut self, _: bool) {}
            fn key_cycle(&mut self) -> Result<(), String> {
                Ok(())
            }
            fn codes(&mut self) -> Vec<StoBlock> {
                self.0.clone()
            }
        }
        let fast = |c: &[u16]| StoBlock { class: PulseClass::Fast, start: 0.0, end: 0.0, pulses: c.len(), codes: c.to_vec() };
        let slow = |c: &[u16]| StoBlock { class: PulseClass::Slow, ..fast(c) };
        for (blocks, sent) in [
            (vec![fast(&[10]), slow(&[10])], false),
            (vec![fast(&[10]), slow(&[10]), fast(&[576, 10, 111])], false),
            (vec![fast(&[10]), slow(&[10]), fast(&[576, 10, 111]), slow(&[])], true),
            (vec![fast(&[111, 10, 111]), slow(&[111])], true),
        ] {
            let mut run = RoutineRun::new(parse("expect codes-sent\n").unwrap());
            run.poll(&mut Codes(blocks.clone()));
            let pass = run.log.iter().any(|l| l.kind == LogKind::Pass);
            assert_eq!(pass, sent, "{blocks:?}");
        }
    }

    /// A declared slow-pulse prompt: one whole slow code of one pulse, after the watch starts and
    /// before a fast block carrying a code; not the first pulse of a longer code, not a block
    /// from before the watch, not one already answered.
    #[test]
    fn a_slow_pulse_prompt_is_a_whole_one_pulse_code() {
        let block = |class, start: f64, pulses: usize, codes: &[u16]| StoBlock { class, start, end: start, pulses, codes: codes.to_vec() };
        let blip = block(PulseClass::Fast, 1.0, 1, &[10]);
        let prompt = block(PulseClass::Slow, 6.0, 1, &[10]);
        let f = |blocks: &[StoBlock], since: f64, answered: &[f64]| find_prompt(PromptForm::SlowPulse, blocks, since, answered);
        assert_eq!(f(&[blip.clone(), prompt.clone()], 0.5, &[]), PromptSeen::Prompt(6.0));
        assert_eq!(f(&[blip.clone(), prompt.clone()], 0.5, &[6.0]), PromptSeen::NotYet, "answered");
        assert_eq!(f(&[blip.clone(), prompt.clone()], 7.0, &[]), PromptSeen::NotYet, "before the watch");
        // The pulse still lit, or quiet less than a code gap after it: no code read so far.
        assert_eq!(f(&[blip.clone(), block(PulseClass::Slow, 6.0, 1, &[])], 0.5, &[]), PromptSeen::NotYet);
        // A slow code of more pulses (an engine ID, a code repeated slowly) is not a prompt.
        assert_eq!(f(&[block(PulseClass::Slow, 6.0, 3, &[30])], 0.5, &[]), PromptSeen::NotYet);
        assert_eq!(f(&[block(PulseClass::Fast, 3.0, 9, &[111, 10, 111]), prompt.clone()], 0.5, &[]), PromptSeen::CodesOut);
    }

    /// `answer prompts` works the declared control at the prompt for its hold time and lets it
    /// go; with no prompt declared it does nothing; a host that cannot work it fails the step.
    #[test]
    fn answer_prompts_works_the_control_for_its_hold() {
        struct Prompted {
            t: f64,
            prompt: Option<SelfTestPrompt>,
            can_work: bool,
            worked: Vec<(f64, DriverControl, bool)>,
        }
        impl RoutineHost for Prompted {
            fn now_s(&self) -> f64 {
                self.t
            }
            fn engine(&mut self) -> Option<&mut EngineSim> {
                None
            }
            fn readings(&self) -> Option<DashboardReadings> {
                None
            }
            fn set_sti(&mut self, _: bool) {}
            fn key_cycle(&mut self) -> Result<(), String> {
                Ok(())
            }
            /// The key cycle's blip, then a one-pulse prompt from 5 s read whole from 8.5 s,
            /// then the codes from 14 s.
            fn codes(&mut self) -> Vec<StoBlock> {
                let b = |class, start: f64, pulses: usize, codes: &[u16]| StoBlock { class, start, end: start, pulses, codes: codes.to_vec() };
                let mut out = vec![b(PulseClass::Fast, 0.1, 1, &[10])];
                if self.t >= 5.4 {
                    out.push(b(PulseClass::Slow, 5.0, 1, if self.t >= 8.5 { &[10] } else { &[] }));
                }
                if self.t >= 14.0 {
                    out.push(b(PulseClass::Fast, 14.0, 9, &[111, 10, 111]));
                }
                out
            }
            fn self_test_prompt(&self) -> Option<SelfTestPrompt> {
                self.prompt
            }
            fn work_control(&mut self, control: DriverControl, on: bool) -> Result<(), String> {
                if !self.can_work {
                    return Err(format!("{}: no way to work it on this host", control.name()));
                }
                self.worked.push((self.t, control, on));
                Ok(())
            }
        }
        let prompt = SelfTestPrompt { form: PromptForm::SlowPulse, control: DriverControl::Kickdown, hold_s: 1.5 };
        let run = |prompt: Option<SelfTestPrompt>, can_work: bool| {
            let mut host = Prompted { t: 0.0, prompt, can_work, worked: Vec::new() };
            let mut run = RoutineRun::new(parse("answer prompts\nwait 20\n").unwrap());
            while run.is_running() {
                run.poll(&mut host);
                host.t += 0.25;
            }
            (run, host.worked)
        };
        let (r, worked) = run(Some(prompt), true);
        assert_eq!(worked, [(8.5, DriverControl::Kickdown, true), (10.0, DriverControl::Kickdown, false)], "{:?}", r.log);
        assert_eq!(r.failed, 0, "{:?}", r.log);
        let (r, worked) = run(None, true);
        assert!(worked.is_empty() && r.failed == 0, "{:?}", r.log);
        let (r, worked) = run(Some(prompt), false);
        assert!(worked.is_empty() && r.failed == 1, "{:?}", r.log);
        assert!(parse("answer\n").is_err() && parse("answer prompt\n").is_err());
        assert!(!parse("answer prompts\n").unwrap().needs_engine(), "a bench answers it too");
    }

    #[test]
    fn builtin_routines_parse() {
        for (file, text) in BUILTIN {
            let r = parse(text).unwrap_or_else(|e| panic!("{file}: {e}"));
            assert!(r.name != "Untitled" && !r.about.is_empty() && !r.steps.is_empty(), "{file}");
        }
    }
}

#[cfg(test)]
mod aux_step_tests {
    use super::*;

    /// `od-cancel on|off` and `work switches` parse to their actions; other forms are refused.
    #[test]
    fn od_cancel_and_work_switches_steps_parse() {
        let r = parse("od-cancel on\nod-cancel off\nwork switches\n").unwrap();
        assert_eq!([&r.steps[0].action, &r.steps[1].action, &r.steps[2].action], [&Action::OdCancel(true), &Action::OdCancel(false), &Action::WorkSwitches]);
        for bad in ["od-cancel", "od-cancel twice", "work", "work pedals"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    /// `ac on|off` and `steer on|off` parse to their actions; anything else names the two forms;
    /// the flags and the runner signal are named.
    #[test]
    fn ac_and_steer_steps_parse() {
        let r = parse("ac on\nac off\nsteer on\nsteer off\nexpect ac-clutch\nexpect not ac-high-pressure\nexpect fan\nexpect runner 0..1\n").unwrap();
        assert!(matches!(r.steps[0].action, Action::Ac(true)) && matches!(r.steps[1].action, Action::Ac(false)));
        assert!(matches!(r.steps[2].action, Action::Steer(true)) && matches!(r.steps[3].action, Action::Steer(false)));
        assert!(Signal::AcClutch.is_flag() && Signal::AcHighPressure.is_flag() && Signal::Fan.is_flag() && !Signal::Runner.is_flag());
        assert_eq!((Signal::AcClutch.name(), Signal::Runner.name()), ("ac-clutch", "runner"));
        for bad in ["ac", "ac maybe", "steer left", "steer on now"] {
            let e = parse(bad).unwrap_err();
            assert!(e.to_string().contains("on' or '"), "{bad}: {e}");
        }
    }
}
