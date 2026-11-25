//! The emulator session: the CPU, the ROM it was built from, breakpoints, stop conditions and
//! the trace ring. Nothing here touches GPUI, so the stepping and breakpoint logic is unit-tested
//! with plain `cargo test -p eec-ui`.
//!
//! Every read of `eec_emu` peripheral state for display goes through [`Machine::periph_view`], so
//! a rename in the core only needs fixing here.
//!
//! Harness inputs ([`Inputs`]: HSI levels, STI, the PIP generator, the plant) live here too.
//! They are pushed into the CPU when they change and after every load, reset and key cycle, never
//! once per frame: re-applying them each tick would restart the square-wave generators and fight
//! the pins those generators drive. Models that must follow the outputs (the bench) run before
//! every instruction inside [`Machine::run`], as `harness::run_seconds` does.
//!
//! What the strategy allows (the plants, key cycles, STI, codes, readings) comes from the profile
//! of the ledger its image matched ([`Machine::gate`]).

use crate::controls::Driver;
use crate::gates::{self, Control};
use crate::labels::{self, Labels};
use eec_emu::details::{self, LookupKind};
use eec_emu::engine::{DashboardReadings, EngineSim};
use eec_emu::identity::{CodeMap, Identity};
use eec_emu::ledger::{LedgerMatch, Pin, Profile, Registry, StrategyLedger, StrategyRef};
use eec_emu::library::{self, Index, IndexLibrary, Library, Located, RegistryLibrary};
use eec_emu::routine::RoutineHost;
use eec_emu::harness::{BenchPlant, HSO_STO_LOG_LIMIT, InputModel, Static};
use eec_emu::periph::{DEFAULT_STATES_PER_SECOND, HSO_CAM_DEPTH, HsoEntry, PortChange};
use eec_emu::phase::{self, PhaseProfile, PhaseReadout, PhaseTracker, Sampler, StartPhase};
use eec_emu::power::{self, KeyCommand, KeyPosition, ModulePower, PowerEdge, Release, Supply};
use eec_emu::session::{self, Command as SessionCommand, EngineSettings, DEFAULT_START_MAX_S, MAX_LOG};
use eec_emu::sto::{self, StoBlock};
use eec_emu::tables::{Definition, DefinitionMatch, TableCursor};
use eec_emu::{Cpu, Event, Instr, machine_with_rom};
use std::collections::VecDeque;
use std::fmt;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

/// Instructions kept in the trace ring.
pub const TRACE_LEN: usize = 1000;
/// How many instructions run between wall-clock checks.
pub const CHECK_EVERY: u32 = 2048;

/// The tooltip of Run for a routine that drives the engine while the vehicle is not Engine.
pub const REQUIRES_ENGINE: &str = "Requires Engine vehicle";

/// A ROM image held in memory (never written anywhere; Ford images are copyright).
pub struct Rom {
    pub path: Option<PathBuf>,
    pub name: String,
    pub image: Vec<u8>,
}

impl Rom {
    pub fn from_path(path: PathBuf) -> Result<Rom, String> {
        let name = path.file_name().map_or_else(|| path.display().to_string(), |f| f.to_string_lossy().into_owned());
        let image = std::fs::read(&path).map_err(|e| format!("Can't open {name}: {}", io_cause(&e)))?;
        Ok(Rom::from_bytes(Some(path), image))
    }

    pub fn from_bytes(path: Option<PathBuf>, image: Vec<u8>) -> Rom {
        let name = path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".into());
        Rom { path, name, image }
    }
}

/// A file error in plain words ("file not found", not "No such file or directory (os error 2)").
pub fn io_cause(e: &std::io::Error) -> String {
    use std::io::ErrorKind as K;
    match e.kind() {
        K::NotFound => "file not found".into(),
        K::PermissionDenied => "permission denied".into(),
        K::IsADirectory => "it is a folder".into(),
        K::InvalidData => "unreadable data".into(),
        k => k.to_string(),
    }
}

/// How the loaded image's strategy file was found: the identity card's Ledger row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedgerState {
    /// No strategy file.
    None,
    /// A file beside the ROM that matches it.
    Beside,
    /// A library folder's (or the index's) file of the image's strategy.
    Library,
    /// Written beside the ROM by this open.
    Written,
    /// Made for this open, its folder not writable: it lasts this session.
    Memory,
    /// A file beside the ROM that does not match it (it is not used).
    Mismatch,
    /// A file beside the ROM that extends a strategy the app does not hold.
    Orphan,
}

/// What the lookup for the loaded image found ([`library::locate`], then what this open wrote).
#[derive(Clone, Debug)]
pub struct Found {
    pub located: Located,
    pub state: LedgerState,
    /// The file that decided the state (beside the ROM, in a library folder, the one that does
    /// not match, the one written); for [`LedgerState::Memory`], the folder that could not be
    /// written.
    pub path: Option<PathBuf>,
    /// The image's sha256 (64 lower-case hex digits): which member it is.
    pub sha256: String,
}

impl Default for Found {
    fn default() -> Found {
        Found { located: Located::Unknown, state: LedgerState::None, path: None, sha256: String::new() }
    }
}

impl Found {
    fn of(located: Located) -> Found {
        let state = match located.state() {
            "beside" => LedgerState::Beside,
            "library" => LedgerState::Library,
            "mismatch" => LedgerState::Mismatch,
            "orphan" => LedgerState::Orphan,
            _ => LedgerState::None,
        };
        let path = located.source().map(PathBuf::from);
        Found { located, state, path, sha256: String::new() }
    }

    /// The ledger file beside the ROM that gave the strategy, if one did.
    fn beside_file(&self) -> Option<&Path> {
        match &self.located {
            Located::Beside { path, .. } | Located::BesideGroup { path, .. } => Some(path),
            _ => None,
        }
    }
}

/// Why a run stopped by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    /// PC reached a breakpoint (checked before the instruction executes).
    Breakpoint(u16),
    /// An opcode the 8061 does not define. The CPU has already moved past it.
    Illegal { addr: u16, op: u8 },
    /// The watchdog expired after the instruction at `at`; the CPU is already reset.
    WatchdogReset { at: u16 },
    /// The module has no power (the key is Off or Acc, or VPWR browned out), so a step or an
    /// instruction-bounded run has nothing to execute.
    Unpowered,
}

impl fmt::Display for StopReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            StopReason::Breakpoint(pc) => write!(f, "Breakpoint at {pc:04X}"),
            StopReason::Illegal { addr, op } => write!(f, "Illegal opcode {op:02X} at {addr:04X}"),
            StopReason::WatchdogReset { at } => write!(f, "Watchdog reset at {at:04X}"),
            StopReason::Unpowered => f.write_str("No power"),
        }
    }
}

/// Which events stop a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreakOn {
    pub breakpoints: bool,
    pub illegal: bool,
    pub watchdog: bool,
}

impl Default for BreakOn {
    fn default() -> Self {
        BreakOn { breakpoints: true, illegal: true, watchdog: true }
    }
}

/// PIP edges per crankshaft revolution for the PIP RPM control when the strategy has no engine
/// profile: a V8's 4.
pub const DEFAULT_PIPS_PER_REV: f64 = 4.0;

/// The pin a grounded STI input pulls low when the strategy has no self-test profile: HSI3, the
/// STI pin of every EEC-IV strategy seen so far. (The STI switch itself needs the profile.)
const DEFAULT_STI_PIN: u8 = 3;

/// How often the decoded STO codes are refreshed while the LSO log is not changing (machine
/// states, 0.1 s). A code is only complete once enough quiet has followed it, so the decode
/// depends on the current time as well as on the log.
const STO_REFRESH_STATES: u64 = 500_000;


/// Harness inputs set from the UI. They outlive the CPU and are re-applied after Reset, Open and
/// key cycles.
#[derive(Clone, Debug, PartialEq)]
pub struct Inputs {
    /// HSI pin levels, true = high. A pin a generator is driving ignores its entry.
    pub pins: [bool; 8],
    /// Holds HSI3 low: STI grounded, which requests the self-test.
    pub sti_grounded: bool,
    /// PIP (HSI0) square wave, as engine RPM ([`Machine::pips_per_rev`]); 0 = off.
    pub pip_rpm: f32,
    /// What the module is plugged into, where the strategy's profile allows it.
    pub plant: Plant,
}

/// A toolbar command that also has a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    RunPause,
    Step,
    Reset,
    KeyCycle,
    Instruments,
}

#[cfg(test)]
impl Command {
    pub const ALL: [Command; 5] = [Command::RunPause, Command::Step, Command::Reset, Command::KeyCycle, Command::Instruments];
}

/// What the module is plugged into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plant {
    /// Nothing reacts: every input is what the controls say.
    None,
    /// The strategy's bench: in-range sensors, BP pulses, OCC and the fuel-pump monitor following
    /// the outputs. Enough for KOEO.
    Bench,
    /// The engine simulator: crank signal, ignition feedback and every sensor from a running
    /// (or stopped) engine, plus the bench's OCC/FPM models.
    Engine,
}

/// The input model the machine runs before every instruction (concrete, so the UI can reach the
/// engine's controls and readouts).
enum Model {
    Bench(BenchPlant),
    Engine(Box<EngineSim>),
}

/// Every method forwards to the plant, so the key, brown-out, spring return and the phase see
/// the bench or the engine as the session's plant does.
impl InputModel for Model {
    #[inline]
    fn update(&mut self, cpu: &mut Cpu) {
        match self {
            Model::Bench(b) => b.update(cpu),
            Model::Engine(e) => e.update(cpu),
        }
    }

    fn owned_ad(&self) -> u16 {
        match self {
            Model::Bench(b) => b.owned_ad(),
            Model::Engine(e) => e.owned_ad(),
        }
    }

    fn owned_hsi(&self) -> u8 {
        match self {
            Model::Bench(b) => b.owned_hsi(),
            Model::Engine(e) => e.owned_hsi(),
        }
    }

    fn set_supply(&mut self, supply: Supply) {
        match self {
            Model::Bench(b) => b.set_supply(supply),
            Model::Engine(e) => e.set_supply(supply),
        }
    }

    #[inline]
    fn vpwr(&self) -> Option<f64> {
        match self {
            Model::Bench(b) => b.vpwr(),
            Model::Engine(e) => e.vpwr(),
        }
    }

    #[inline]
    fn running(&self) -> bool {
        match self {
            Model::Bench(b) => b.running(),
            Model::Engine(e) => e.running(),
        }
    }

    fn can_crank(&self) -> bool {
        match self {
            Model::Bench(b) => b.can_crank(),
            Model::Engine(e) => e.can_crank(),
        }
    }

    fn power_on(&mut self, cpu: &mut Cpu) {
        match self {
            Model::Bench(b) => b.power_on(cpu),
            Model::Engine(e) => e.power_on(cpu),
        }
    }

    #[inline]
    fn engine(&self) -> Option<&EngineSim> {
        match self {
            Model::Bench(b) => b.engine(),
            Model::Engine(e) => Some(e),
        }
    }
}

impl Model {
    fn plant(&self) -> Plant {
        match self {
            Model::Bench(_) => Plant::Bench,
            Model::Engine(_) => Plant::Engine,
        }
    }
}

impl Default for Inputs {
    fn default() -> Self {
        // All pins high: the core's idle state (SFR 0B reads FF), so applying the defaults does
        // not ground STI or make HSI edges.
        Inputs { pins: [true; 8], sti_grounded: false, pip_rpm: 0.0, plant: Plant::Bench }
    }
}

impl Inputs {
    /// Pin levels as a byte (bit n = HSIn), with the STI pin `sti` forced low when grounded
    /// (none when STI is an A/D line).
    pub fn levels(&self, sti: Option<u8>) -> u8 {
        let mut b = self.pins.iter().enumerate().fold(0u8, |acc, (i, &on)| acc | (on as u8) << i);
        if let (true, Some(sti)) = (self.sti_grounded, sti) {
            b &= !(1 << sti);
        }
        b
    }
}

/// Half period in machine states of the PIP square wave for `rpm` (0 = off), at
/// [`DEFAULT_PIPS_PER_REV`], at the default machine rate.
#[cfg(test)]
pub fn pip_half_period(rpm: f32) -> u64 {
    pip_half_period_at(rpm, DEFAULT_PIPS_PER_REV, DEFAULT_STATES_PER_SECOND)
}

/// Half period in machine states of the PIP square wave for `rpm` (0 = off) at `pips_per_rev`,
/// on a machine of `sps` states per second.
pub fn pip_half_period_at(rpm: f32, pips_per_rev: f64, sps: u64) -> u64 {
    if rpm < 1.0 {
        return 0;
    }
    let pips_per_sec = rpm as f64 / 60.0 * pips_per_rev;
    (sps as f64 / pips_per_sec / 2.0).round().max(1.0) as u64
}

struct StoCache {
    key: (usize, Option<u64>, u64),
    blocks: Vec<StoBlock>,
}

/// One executed instruction, recorded before it ran.
#[derive(Clone, Copy, Debug)]
pub struct TraceEntry {
    /// Instruction count before this one executed.
    pub n: u64,
    pub states: u64,
    pub sp: u16,
    pub psw: u16,
    pub instr: Instr,
}

/// Machine states between two polls of a running routine (20 ms emulated) on a machine of `sps`
/// states per second.
pub fn routine_poll_states(sps: u64) -> u64 {
    sps / 50
}

/// A grid-polled routine's slack on its deadlines ([`RoutineHost::poll_slack_s`]), seconds: far
/// more than the rounding of a time near an hour (1e-12 s), far less than a machine state.
const ROUTINE_POLL_SLACK_S: f64 = 1e-9;

/// When a running routine is polled: on a fixed grid of [`routine_poll_states`] from its first
/// poll, whatever runs the machine in between. A routine's steps (STI, the throttle, the key)
/// act at a poll, so polling wherever a run happened to stop (a frame's budget, a wall-clock
/// deadline, a test's slice) moved them by up to a slice and changed what the engine and the
/// module did after. On the grid the slice size changes nothing: a run is cut at the next grid
/// point ([`RoutineClock::slice`]) and the routine is polled only once it is reached
/// ([`RoutineClock::due`]), at the first instruction boundary at or after it, and told the grid
/// point's time ([`Machine::routine_now`]), so a wait of whole grid steps ends on its own point.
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunOutcome {
    pub instructions: u64,
    pub states: u64,
    pub stop: Option<StopReason>,
}

/// Breakpoints as a 64K bitmap: the per-instruction check is a shift and a mask.
pub struct Breakpoints {
    bits: Box<[u64; 1024]>,
    count: usize,
}

impl Default for Breakpoints {
    fn default() -> Self {
        Breakpoints { bits: Box::new([0; 1024]), count: 0 }
    }
}

impl Breakpoints {
    #[inline]
    pub fn contains(&self, addr: u16) -> bool {
        self.bits[(addr >> 6) as usize] & (1 << (addr & 63)) != 0
    }

    /// Toggles the breakpoint at `addr`; returns whether it is now set.
    pub fn toggle(&mut self, addr: u16) -> bool {
        let w = &mut self.bits[(addr >> 6) as usize];
        *w ^= 1 << (addr & 63);
        let on = *w & (1 << (addr & 63)) != 0;
        if on {
            self.count += 1;
        } else {
            self.count -= 1;
        }
        on
    }

    pub fn clear(&mut self) {
        self.bits.fill(0);
        self.count = 0;
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// Peripheral state copied out for one render (peek-only; no side effects).
#[derive(Clone, Debug, Default)]
pub struct PeriphView {
    pub lso: u8,
    /// SFR 03 as the CPU reads it (driven levels AND output latch).
    pub bidi: u8,
    pub bidi_out: u8,
    pub timer: u16,
    pub int_mask: u8,
    pub int_pending: u8,
    pub in_service: usize,
    pub io_status: u8,
    pub hsi_mask: u8,
    /// HSI pin levels (SFR 0B sample register).
    pub hsi_pins: u8,
    pub hso_cam: Vec<HsoEntry>,
    pub hso_cam_depth: usize,
    /// HSO commands fired: the log's length, or for an HSO STO line (whose log the machine
    /// trims, so it never fills) every command since power-on.
    pub hso_fired: usize,
    pub hso_log_limit: usize,
    /// The core's HSO log is full: commands after it are not logged.
    pub hso_log_full: bool,
    pub hso_overflows: u64,
    /// Channel of the last A/D conversion (decoded from SFR 04).
    pub ad_channel: u8,
    /// 10-bit result of the last conversion (decoded from SFR 04/05).
    pub ad_result: u16,
    pub watchdog_enabled: bool,
    pub interrupts: [u64; 8],
    /// Each DUCE channel's duty, 0-1 (high-time word over period word + 1).
    pub duce: [f64; 8],
}

/// The CHECK ENGINE lamp's source ([`Machine::mil_lamp`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MilLamp {
    /// The LSO bit the self-test profile names.
    Bit(u8),
    /// No self-test profile: the lamp is off, with this reason.
    Gated(&'static str),
    /// A self-test profile that names no lamp ([`gates::NO_LAMP`]): off and disabled.
    NoLamp,
}

/// Who sent a command to the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// A control in the window (the Vehicle tab, the menus).
    Ui,
    /// The game controller.
    #[allow(dead_code)] // sent by the controller backend (controller.md C3)
    Pad,
}

/// One command in the machine's log: when it took effect, who sent it, and the command as the
/// bench protocol writes it (`Command::to_value`), so the log can be replayed through eec-bench.
#[derive(Clone, Debug, PartialEq)]
pub struct LoggedCommand {
    /// Emulated seconds since the ROM was loaded (resets and key cycles do not restart it), so
    /// an exporter can write `run {seconds}` between commands.
    pub t_s: f64,
    pub origin: Origin,
    pub cmd: session::Value,
}

/// Consecutive pad commands for the same controls within this many emulated seconds of the
/// first are kept as one entry, the last.
pub const PAD_COALESCE_S: f64 = 0.1;

/// What a load makes: the image, the machine built from it, and the image's reached code and
/// identity (one walk at load, for lookup details). They exist together or not at all; a reset
/// rebuilds the machine from the same image.
struct Loaded {
    rom: Rom,
    cpu: Cpu,
    code: CodeMap,
    identity: Identity,
}

pub struct Machine {
    /// The ROM, the machine built from it and the image's walk, from the first load that
    /// succeeds ([`Machine::cpu`], [`Machine::rom`]).
    loaded: Option<Loaded>,
    pub breakpoints: Breakpoints,
    pub break_on: BreakOn,
    /// The grid point a routine is being polled at ([`RoutineClock::due`]), machine states: the
    /// routine's clock ([`RoutineHost::now_s`]) while one runs.
    pub routine_now: Option<u64>,
    pub trace_on: bool,
    pub trace: VecDeque<TraceEntry>,
    /// Harness A/D inputs (0..1023). They outlive the CPU and are re-applied after Reset / Open.
    /// Channels an input model owns ([`Machine::owned_ad`]) are driven by the model instead.
    pub ad_values: [u16; 16],
    /// Pin names for the loaded ROM.
    pub labels: &'static Labels,
    /// The ledger verified for the loaded image's strategy: its profile gates the plants, key
    /// cycles, STI, codes and readings.
    pub ledger: Option<&'static StrategyLedger>,
    /// The loaded image's strategy: [`Machine::ledger`], or an EEC-V group (identity only).
    pub strategy: Option<StrategyRef<'static>>,
    /// How the strategy was found at the last load (the identity card).
    pub found: Found,
    /// The image's identity verdict is ok (otherwise every gated control is "Unknown strategy").
    pub verdict_ok: bool,
    inputs: Inputs,
    /// Runs before every instruction: the bench or the engine simulator.
    model: Option<Model>,
    /// STO-line transitions, moved out of the core's LSO log after every run. The core log is
    /// then emptied: it also records every software-PWM change of the other LSO bits (about 1,300
    /// a second on A9L) and would fill its 100,000 entries in under 80 s of emulated time. For an
    /// HSO STO line, the level changes of its channel's commands (level in bit 0): the HSO log is
    /// not emptied, since the HSO log tab reads it, so `hso_seen` marks how far it was read.
    sto_edges: Vec<PortChange>,
    sto_level: bool,
    /// For an HSO STO line: the HSO log entries already read into `sto_edges`, and the core's
    /// fired count then (a count that grew by more than the entries added means lost commands).
    hso_seen: usize,
    hso_fired_seen: u64,
    /// The LSO latch at the last harvest, and the last machine state each LSO bit was high: a
    /// lamp lights for a bit that was high at any time since the frame before (a code pulse that
    /// starts and ends between two draws).
    lso_seen: u8,
    lso_high_at: [u64; 8],
    /// Where the core's log overflowed inside a single run, if it did; decoding stops there.
    sto_gap: Option<u64>,
    sto_cache: Option<StoCache>,
    /// The latest lookup of each calibration table (A9L's lookup routine), for the tuning view.
    pub cursor: TableCursor,
    /// Named tables for the loaded image: the verified ledger's definition, unless the ledger
    /// withholds it from this image.
    pub definition: Option<Definition>,
    /// The verified ledger withholds its definition from the loaded image (F14,
    /// `StrategyLedger::withholds_definition`): the tables read raw and the identity card's
    /// Definition row is off.
    pub definition_withheld: bool,
    /// Register file 00-FF when the last run or step started; the CPU panel highlights changes.
    pub baseline: [u8; 256],
    /// Bumped on every load / reset, so time and speed anchors can be re-based.
    pub generation: u64,
    /// PC the machine came to rest at after a breakpoint stop or a step. A run started there
    /// executes that instruction instead of reporting its breakpoint again. `None` after load and
    /// reset: a fresh CPU never stopped at its reset vector, so a breakpoint there must fire.
    resume_pc: Option<u16>,
    /// Armed by [`Machine::begin_run`] / [`Machine::step`]: the first instruction of the next
    /// [`Machine::run`] skips the breakpoint check when PC equals this address.
    skip_bp_at: Option<u16>,
    /// The ledgers images are matched against: none until the app's library folders are loaded
    /// ([`Machine::set_library`]).
    registry: &'static Registry,
    /// The library folders `registry` was read from (the identity card's Library row).
    library_roots: Vec<PathBuf>,
    /// The user index ([`Machine::set_index`]). With it, an open also looks there for the
    /// image's strategy, writes a ledger beside a ROM that has none, and records what it read or
    /// wrote; without it (tests) an open only reads.
    index: Option<Index>,
    /// Commands that changed the engine, oldest first, since the ROM was loaded; at most
    /// [`MAX_LOG`], as the session's log.
    pub log: Vec<LoggedCommand>,
    /// The log reached [`MAX_LOG`] and later commands were not recorded.
    pub log_truncated: bool,
    /// Machine states run since the ROM was loaded: the log's clock.
    run_states: u64,
    /// When the pad entry at the end of the log was first written ([`PAD_COALESCE_S`]).
    coalesce_from: f64,
    /// The ignition key and the module's power. A load starts it with the key On, powered; a
    /// reset keeps the key where it is.
    power: ModulePower,
    /// The start-phase history, sampled on the absolute grid of machine states as every host
    /// samples it, so the same commands at the same times give the same history.
    phase: PhaseTracker,
    /// The ledger's phase profile, when it declares one that resolves (the phase is estimated
    /// from the plant or the module's power otherwise).
    phase_profile: Option<PhaseProfile>,
}

impl Default for Machine {
    fn default() -> Self {
        Machine {
            loaded: None,
            breakpoints: Breakpoints::default(),
            break_on: BreakOn::default(),
            routine_now: None,
            trace_on: false,
            trace: VecDeque::with_capacity(TRACE_LEN),
            ad_values: [0x200; 16],
            labels: &labels::GENERIC,
            ledger: None,
            strategy: None,
            found: Found::default(),
            verdict_ok: false,
            inputs: Inputs::default(),
            model: None,
            sto_edges: Vec::new(),
            sto_level: false,
            hso_seen: 0,
            hso_fired_seen: 0,
            lso_seen: 0,
            lso_high_at: [0; 8],
            sto_gap: None,
            sto_cache: None,
            cursor: TableCursor::default(),
            definition: None,
            definition_withheld: false,
            baseline: [0; 256],
            generation: 0,
            resume_pc: None,
            skip_bp_at: None,
            registry: Registry::empty(),
            library_roots: Vec::new(),
            index: None,
            log: Vec::new(),
            log_truncated: false,
            run_states: 0,
            coalesce_from: 0.0,
            power: ModulePower::new(None),
            phase: PhaseTracker::default(),
            phase_profile: None,
        }
    }
}

impl Machine {
    /// A machine that matches images against `registry`.
    #[cfg(test)]
    pub fn with_registry(registry: &'static Registry) -> Machine {
        Machine { registry, ..Machine::default() }
    }

    /// Matches the next loaded image against `registry`, read from the library folders `roots`;
    /// the index (if any) records its ledgers in place of the last scan's.
    pub fn set_library(&mut self, registry: &'static Registry, roots: Vec<PathBuf>) {
        self.registry = registry;
        self.library_roots = roots;
        if let Some(i) = self.index.as_mut() {
            i.record_library(registry);
            if let Err(e) = i.save() {
                eprintln!("{e}");
            }
        }
    }

    /// The library folders the ledgers were read from.
    pub fn library_roots(&self) -> &[PathBuf] {
        &self.library_roots
    }

    /// Uses the user index at `path` (`None`: none): every later open also looks there, writes a
    /// ledger beside a ROM that has none, and records it.
    pub fn set_index(&mut self, path: Option<&Path>) {
        self.index = path.map(Index::load);
    }

    /// The image's strategy (`docs/plans/ledger-format.md` §6.6): the ledger beside the ROM, else
    /// the library's (and the index's) by key or EEC-V group. With an index, a ROM with no
    /// ledger beside it gets one written there (extending the library's, else a base ledger), or
    /// held in memory when its folder cannot be written; what was read or written is recorded.
    /// Nothing here fails the load.
    fn find_strategy(&mut self, rom: &Rom, id: &Identity) -> (Option<StrategyRef<'static>>, Found) {
        let probe = library::Probe::with_identity(&rom.image, id);
        let path = rom.path.as_deref();
        let indexed = self.index.as_ref().map(|i| IndexLibrary { registry: self.registry, index: i.clone() });
        let plain = RegistryLibrary(self.registry);
        let lib: &dyn Library = match &indexed {
            Some(l) => l,
            None => &plain,
        };
        let located = library::locate_probe(path, &probe, lib);
        let mut strategy = located.strategy();
        let mut found = Found { sha256: probe.sha256.clone(), ..Found::of(located) };
        let (Some(index), Some(path)) = (self.index.as_mut(), path) else { return (strategy, found) };
        match library::ledger_to_write(&found.located, &rom.image, &rom.name) {
            None => {}
            Some(Err(e)) => eprintln!("{}: no ledger written: {e}", path.display()),
            Some(Ok(lt)) => match library::write_beside(path, &lt) {
                Ok(written) => {
                    let again = library::locate_probe(Some(path), &probe, lib);
                    match again.strategy() {
                        // A shared file of another strategy stays marked on this open (D4).
                        Some(s) if found.state == LedgerState::Mismatch => {
                            strategy = Some(s);
                            found.located = again;
                        }
                        Some(s) => {
                            strategy = Some(s);
                            found = Found { sha256: probe.sha256.clone(), ..Found::of(again) };
                            if found.state == LedgerState::Beside {
                                found.state = LedgerState::Written;
                            }
                        }
                        None => eprintln!("{}: the ledger written does not match the image", written.display()),
                    }
                }
                Err(library::WriteError::ReadOnly(dir)) => match library::in_memory(path, &lt, lib) {
                    Ok(s) => {
                        strategy = Some(s);
                        found.state = LedgerState::Memory;
                        found.path = Some(dir);
                    }
                    Err(e) => eprintln!("{}: {e}", path.display()),
                },
                Err(e) => eprintln!("{e}"),
            },
        }
        if let (Some(s), Some(file)) = (strategy, found.beside_file()) {
            index.record_beside(library::Kind::of(s), &s.key(), file);
            if let Err(e) = index.save() {
                eprintln!("{e}");
            }
        }
        (strategy, found)
    }

    /// Builds a fresh CPU from `rom` and keeps the ROM for Reset. On error nothing changes.
    pub fn load(&mut self, rom: Rom) -> Result<(), String> {
        let cpu = machine_with_rom(&rom.image).map_err(|e| format!("Can't load {}: {e}", rom.name))?;
        let bench_was = self.plant() == Plant::Bench;
        // Gate: CONSUMERS[bench] "ui bench plant" (the KOEO A/D presets, when the bench profile
        // changes with the image).
        let bench_profile_was = self.profile().and_then(|p| p.bench.as_ref());
        // The lookup routines, the definition, the labels and the profile come from the image's
        // code (one walk of it, `identity::identify`), not its file name, so any EEC-IV ROM gets a
        // live table view and only a verified strategy gets its ledger's names and profile.
        let map = eec_emu::identity::code_map(&cpu.bus);
        let id = eec_emu::identity::identify_with(&cpu.bus, &map);
        let (strategy, found) = self.find_strategy(&rom, &id);
        self.strategy = strategy;
        self.found = found;
        self.ledger = match strategy {
            Some(StrategyRef::Ledger(l)) => Some(l),
            _ => None,
        };
        self.verdict_ok = id.verdict.is_ok();
        // Gate: CONSUMERS[labels] "ui Labels".
        self.labels = labels::for_ledger(self.ledger);
        self.cursor = TableCursor::for_image(&cpu.bus);
        // Gate: CONSUMERS[definition] "ui instruments tables and curves". Not for an image the
        // ledger withholds its definition from (F14), as the session decides it.
        self.definition_withheld = self.ledger.is_some_and(|l| l.withholds_definition(&rom.image, &id.calibration.to_string()));
        self.definition = match self.ledger {
            Some(l) if l.definition.is_some() && !self.definition_withheld => DefinitionMatch::from_ledger_match(&LedgerMatch::Verified(l)).verified(),
            _ => None,
        };
        // Units as the UI writes them ("°BTDC").
        if let Some(d) = self.definition.as_mut() {
            use crate::instruments::display_unit;
            for t in &mut d.tables {
                t.unit = display_unit(&t.unit);
                t.rows.unit = display_unit(&t.rows.unit);
                t.cols.unit = display_unit(&t.cols.unit);
            }
            for f in &mut d.functions {
                f.x_unit = display_unit(&f.x_unit);
                f.y_unit = display_unit(&f.y_unit);
            }
        }
        // The plant goes with the old image: a bench or engine is built from its ledger, so the
        // next `apply_inputs` builds the selected one from the new ledger. The old CPU goes too,
        // so nothing of the old plant (its IDM heartbeat, its crank signal) is left to stop.
        self.model = None;
        self.loaded = Some(Loaded { rom, cpu, code: map, identity: id });
        // The key On, powered, as a session's `load` starts it. With a Keep-Alive Memory range
        // the key can power the module off; without one it never powers off.
        self.power = ModulePower::new(self.kam());
        self.phase = PhaseTracker::default();
        self.phase_profile = self.ledger.and_then(|l| PhaseProfile::from_ledger(l).ok());
        // A new image starts a new log, as a session's `load` does.
        self.log.clear();
        self.log_truncated = false;
        self.run_states = 0;
        // A grounded STI does not carry over to a strategy whose STI switch is disabled (it
        // could not be opened again).
        // Gate: CONSUMERS[self_test] "ui STI switch".
        if self.gate(Control::StiSwitch).is_err() {
            self.inputs.sti_grounded = false;
        }
        // The bench's KOEO presets apply when the bench starts, and when it becomes another
        // strategy's bench; reopening the same strategy keeps the values the user set.
        let bench_now = self.profile().and_then(|p| p.bench.as_ref());
        let same_bench = matches!((bench_profile_was, bench_now), (Some(a), Some(b)) if std::ptr::eq(a, b));
        if self.plant() == Plant::Bench && (!bench_was || !same_bench) {
            self.bench_presets();
        }
        self.after_swap();
        Ok(())
    }

    /// Reloads the current ROM image (a power-on reset). A running engine stops. The key stays
    /// where it is (a RESET-pin reset does not turn it): with it Off or Acc the new machine stays
    /// unpowered. The machine's states restart, so a START hold and the run anchor go, and the
    /// power and phase histories start again (build plan D21).
    pub fn reset(&mut self) -> Result<(), String> {
        let Some(l) = self.loaded.as_mut() else { return Err("no ROM loaded".into()) };
        // A reset rebuilds the machine, not its crystal.
        let sps = l.cpu.states_per_second();
        l.cpu = machine_with_rom(&l.rom.image)?;
        l.cpu.bus.periph.states_per_second = sps;
        self.power.rebuilt();
        self.phase = PhaseTracker::default();
        self.after_swap();
        Ok(())
    }

    /// Power off and on again keeping Keep-Alive Memory (RAM outside KAM is lost), like turning
    /// the key. A running engine stops with the power. The STO log restarts, so the codes panel
    /// shows only this key cycle. Refused while the key is Off or Acc, before anything changes.
    pub fn key_cycle(&mut self) -> Result<(), String> {
        // Gate: CONSUMERS[key_cycle] "ui toolbar Key cycle".
        self.gate(Control::KeyCycle)?;
        let kam = self.profile().and_then(|p| p.key_cycle.as_ref()).expect("gated").kam.clone();
        let cpu = self.loaded.as_mut().map(|l| &mut l.cpu).ok_or("no ROM loaded")?;
        power::key_cycle(cpu, &mut self.power, kam)?;
        self.after_swap();
        Ok(())
    }

    /// The Keep-Alive Memory range the key-cycle profile gives, which the key needs to power the
    /// module off. Without it the module never powers off: nothing says which RAM would survive.
    // Gate: CONSUMERS[key_cycle] "ui key switch" (the KAM range Off and Acc need).
    fn kam(&self) -> Option<RangeInclusive<u16>> {
        self.gate(Control::KeySwitch).ok()?;
        self.profile()?.key_cycle.as_ref().map(|k| k.kam.clone())
    }

    fn after_swap(&mut self) {
        self.trace.clear();
        self.resume_pc = None;
        self.skip_bp_at = None;
        // Load, reset and key cycle all leave LSO at 0, which is where decoding starts.
        let hso_line = matches!(self.sto_line(), Some(Pin::Hso(_)));
        if let Some(cpu) = self.loaded.as_mut().map(|l| &mut l.cpu) {
            cpu.bus.periph.clear_lso_log();
            // An HSO STO line is decoded from the HSO log, which must hold a whole run slice.
            if hso_line {
                cpu.bus.periph.hso_log_limit = cpu.bus.periph.hso_log_limit.max(HSO_STO_LOG_LIMIT);
            }
            // The module lost power: the engine stops with it (temperatures are kept).
            if let Some(Model::Engine(e)) = self.model.as_mut() {
                e.key_off(cpu);
            }
        }
        // The plant learns where the key is (build plan D19).
        if let Some(m) = self.model.as_mut() {
            m.set_supply(self.power.supply());
        }
        self.restart_sto();
        self.lso_seen = 0;
        self.lso_high_at = [0; 8];
        self.cursor.clear();
        self.generation += 1;
        self.apply_inputs();
        self.mark_baseline();
    }

    /// The module powered up by itself in a run (VPWR back above the brown-out threshold) or by
    /// the key: the trace, the resume point, the STO record and the lookups restart and the
    /// inputs re-apply, as after a load, then the plant lines its output bookkeeping up with the
    /// reset CPU, as the session does. The engine keeps turning, and `generation` stays (build
    /// plan D23): states keep counting through unpowered time, so nothing needs re-basing, and a
    /// routine running across the edge goes on.
    fn powered_up(&mut self) {
        self.trace.clear();
        self.resume_pc = None;
        self.skip_bp_at = None;
        if let Some(cpu) = self.cpu_mut() {
            cpu.bus.periph.clear_lso_log();
        }
        self.restart_sto();
        self.lso_seen = 0;
        self.lso_high_at = [0; 8];
        self.cursor.clear();
        self.apply_inputs();
        if let (Some(m), Some(cpu)) = (self.model.as_mut(), self.loaded.as_mut().map(|l| &mut l.cpu)) {
            m.power_on(cpu);
        }
        self.mark_baseline();
    }

    /// The STO record starts again (a load, reset, key cycle or power-on: the line is low). An
    /// HSO line is read from the HSO log's end, since a reset does not empty that log.
    fn restart_sto(&mut self) {
        self.sto_edges.clear();
        self.sto_level = false;
        self.sto_gap = None;
        self.sto_cache = None;
        let p = self.loaded.as_ref().map(|l| &l.cpu.bus.periph);
        self.hso_seen = p.map_or(0, |p| p.hso_log.len());
        self.hso_fired_seen = p.map_or(0, |p| p.hso_fired);
    }

    pub fn inputs(&self) -> &Inputs {
        &self.inputs
    }

    /// The machine, once a ROM is loaded.
    pub fn cpu(&self) -> Option<&Cpu> {
        self.loaded.as_ref().map(|l| &l.cpu)
    }

    pub fn cpu_mut(&mut self) -> Option<&mut Cpu> {
        self.loaded.as_mut().map(|l| &mut l.cpu)
    }

    /// The loaded ROM.
    pub fn rom(&self) -> Option<&Rom> {
        self.loaded.as_ref().map(|l| &l.rom)
    }

    /// Machine states per emulated second: the loaded machine's rate, else the default. Every
    /// conversion between states and seconds, rpm or Hz in the UI uses it.
    pub fn states_per_second(&self) -> u64 {
        self.cpu().map_or(DEFAULT_STATES_PER_SECOND, |c| c.states_per_second())
    }

    pub fn has_rom(&self) -> bool {
        self.loaded.is_some()
    }

    /// The loaded ROM, given up with the machine (a test that loads it into another).
    #[cfg(test)]
    pub(crate) fn into_rom(self) -> Option<Rom> {
        self.loaded.map(|l| l.rom)
    }

    /// The verified ledger's profile.
    pub fn profile(&self) -> Option<&'static Profile> {
        self.ledger.map(|l| &l.profile)
    }

    /// The engine speed where the strategy's rev limiter starts, rpm, for the tachometer's red
    /// zone: the PIP period of its first fuel cut (`scalar.rev_half_period`, else
    /// `scalar.rev_cut_period`; a word in ms per count), read from the loaded image, at the
    /// engine profile's PIPs per revolution. `None` without an engine profile or either scalar.
    // Gate: CONSUMERS[engine] "ui tachometer red zone" (pips_per_rev).
    pub fn rev_limit_rpm(&self) -> Option<f64> {
        let cpu = self.cpu()?;
        let ppr = self.profile()?.engine.as_ref()?.pips_per_rev as f64;
        let l = self.ledger?;
        let s = l.scalar("rev_half_period").or_else(|| l.scalar("rev_cut_period"))?;
        if s.width != Some(eec_emu::tables::Width::Word) || s.unit.as_deref() != Some("ms") {
            return None;
        }
        let period_ms = cpu.bus.peek16(s.addr?) as f64 * s.scale?;
        (period_ms > 0.0 && ppr > 0.0).then(|| 60_000.0 / (period_ms * ppr))
    }

    /// Everything known about the `kind` lookup at `addr`, as Markdown to define it from: the
    /// session's `lookup_details` bundle ([`eec_emu::details`]), built from the verified ledger
    /// (not the display units of [`Machine::definition`]), without its table and curve entries
    /// when it withholds its definition from this ROM.
    pub fn lookup_details(&self, kind: LookupKind, addr: u16) -> Result<String, String> {
        let Some(Loaded { rom, cpu, code, identity }) = self.loaded.as_ref() else { return Err("No ROM".into()) };
        let scope = details::Scope { cpu, cursor: &self.cursor, code, identity, ledger: self.ledger, definition_withheld: self.definition_withheld, image: &rom.name };
        details::details(&scope, addr, Some(kind)).map(|d| d.text())
    }

    /// Whether the loaded strategy allows control `c`; otherwise the tooltip of the disabled
    /// control. Every gated control in the UI asks here.
    pub fn gate(&self, c: Control) -> Result<(), &'static str> {
        gates::gate(c, self.verdict_ok, self.strategy.is_some(), self.profile())
    }

    /// PIP edges per crankshaft revolution for the PIP RPM control: the engine profile's; else
    /// half the ledger's `[features] cylinders` when it is a single count of 4, 6 or 8 (one PIP
    /// per cylinder per engine cycle, what the ROM's PIP count per cycle holds); else
    /// [`DEFAULT_PIPS_PER_REV`] (no ledger, or no single count).
    // Gate: CONSUMERS[engine] "ui PIP pulses per revolution" (the ledger's cylinders / 2, else 4, without an engine profile).
    pub fn pips_per_rev(&self) -> f64 {
        if let Some(e) = self.profile().and_then(|p| p.engine.as_ref()) {
            return e.pips_per_rev as f64;
        }
        let cylinders = self.ledger.and_then(|l| l.description.feature("cylinders")).and_then(|f| f.v.as_deref()).and_then(|v| v.trim().parse::<u32>().ok());
        match cylinders {
            Some(c @ (4 | 6 | 8)) => c as f64 / 2.0,
            _ => DEFAULT_PIPS_PER_REV,
        }
    }

    /// Whether the strategy allows routine `r` to run: the engine for a routine that drives it,
    /// a self-test profile for STI and codes steps (KOEO, or KOER with the engine), a key-cycle
    /// profile for key cycles. Otherwise the tooltip of the disabled Run.
    pub fn routine_gate(&self, r: &eec_emu::routine::Routine) -> Result<(), &'static str> {
        // Gate: CONSUMERS[engine] "ui routine Run".
        if r.needs_engine() {
            self.gate(Control::RoutineRunEngine)?;
        }
        // Gate: CONSUMERS[self_test] "ui Run KOEO", CONSUMERS[self_test] "ui Run KOER".
        if r.uses_self_test() {
            self.gate(if r.needs_engine() { Control::RunKoer } else { Control::RunKoeo })?;
        }
        // Gate: CONSUMERS[key_cycle] "ui routine key cycle".
        if r.uses_key_cycle() {
            self.gate(Control::KeyCycle)?;
        }
        Ok(())
    }

    /// Whether Run may start routine `r`: the strategy must allow its steps
    /// ([`Machine::routine_gate`]), and a routine that drives the engine needs Engine as the
    /// vehicle. Otherwise the tooltip of the disabled Run.
    pub fn routine_run_gate(&self, r: &eec_emu::routine::Routine) -> Result<(), &'static str> {
        self.routine_gate(r)?;
        if r.needs_engine() && self.plant() != Plant::Engine {
            return Err(REQUIRES_ENGINE);
        }
        Ok(())
    }

    /// What drives HSI pin `i` when it is not the user's switch: the plant (the engine or the
    /// bench). `None` for a pin the user owns, or one the user's PIP control drives
    /// ([`Machine::pip_generated`]).
    pub fn hsi_driver(&self, i: usize) -> Option<Driver> {
        if self.owned_hsi() >> i & 1 == 1 {
            return Some(if self.engine().is_some() { Driver::Engine } else { Driver::Bench });
        }
        if self.generator_pins() >> i & 1 == 1 && !(i == 0 && self.pip_generated()) {
            return Some(Driver::Bench);
        }
        None
    }

    /// The PIP generator's rate: the PIP control's in Manual, the one vehicle that shows it;
    /// 0 (off) with any other vehicle, so a rate left set never drives HSI0 out of sight. The
    /// control keeps the value for the user's return to Manual.
    pub fn pip_generator_rpm(&self) -> f32 {
        if self.plant() == Plant::None { self.inputs.pip_rpm } else { 0.0 }
    }

    /// Whether the PIP control's generator drives HSI0 now.
    pub fn pip_generated(&self) -> bool {
        self.owned_hsi() & 1 == 0 && self.pip_half_period(self.pip_generator_rpm()) != 0
    }

    /// The STI pin, where the self-test profile gives one.
    pub fn sti_pin(&self) -> Option<u8> {
        // Gate: CONSUMERS[self_test] "ui STI switch".
        self.gate(Control::StiSwitch).ok()?;
        self.profile()?.self_test.as_ref().and_then(|t| t.sti_hsi())
    }

    /// The STI line's A/D channel and grounded counts, where the self-test profile puts STI on
    /// an A/D channel.
    pub fn sti_ad(&self) -> Option<(u8, u16)> {
        // Gate: CONSUMERS[self_test] "ui STI switch".
        self.gate(Control::StiSwitch).ok()?;
        self.profile()?.self_test.as_ref().and_then(|t| t.sti_ad())
    }

    /// Whether the self-test profile gives an STI line (an HSI pin or an A/D channel).
    pub fn has_sti(&self) -> bool {
        self.sti_pin().is_some() || self.sti_ad().is_some()
    }

    /// The pin a grounded STI pulls low: the self-test profile's, else HSI3; none when the
    /// profile's STI is an A/D line.
    pub fn sti_level_pin(&self) -> Option<u8> {
        match self.sti_ad() {
            Some(_) => None,
            None => Some(self.sti_pin().unwrap_or(DEFAULT_STI_PIN)),
        }
    }

    /// The plant in use: the one asked for, where this strategy allows it.
    pub fn plant(&self) -> Plant {
        // Gate: CONSUMERS[bench] "ui Vehicle: Bench", CONSUMERS[engine] "ui Vehicle: Engine".
        let allowed = match self.inputs.plant {
            Plant::None => true,
            Plant::Bench => self.gate(Control::VehicleBench).is_ok(),
            Plant::Engine => self.gate(Control::VehicleEngine).is_ok(),
        };
        if allowed { self.inputs.plant } else { Plant::None }
    }

    /// Whether the bench is running.
    pub fn bench_active(&self) -> bool {
        self.plant() == Plant::Bench
    }

    /// The ignition key, the module's power and the START hold, which the key controls draw.
    pub fn power(&self) -> &ModulePower {
        &self.power
    }

    /// The engine simulator, while it is the plant.
    pub fn engine(&self) -> Option<&EngineSim> {
        match self.model.as_ref()? {
            Model::Engine(e) => Some(e),
            Model::Bench(_) => None,
        }
    }

    pub fn engine_mut(&mut self) -> Option<&mut EngineSim> {
        match self.model.as_mut()? {
            Model::Engine(e) => Some(e),
            Model::Bench(_) => None,
        }
    }

    /// Changes the engine's controls: the one apply point for every engine control the UI and
    /// the controller have. The settings are checked and applied as the session's `engine`
    /// command does ([`session::apply_engine_settings`]), then logged. Settings that name no
    /// control change nothing and are not logged; a refused command changes nothing.
    pub fn engine_command(&mut self, s: EngineSettings, origin: Origin) -> Result<(), String> {
        if s == EngineSettings::default() {
            return Ok(());
        }
        let (Some(Model::Engine(e)), Some(cpu)) = (self.model.as_mut(), self.loaded.as_ref().map(|l| &l.cpu)) else {
            return Err("the vehicle is not the engine".into());
        };
        // Nothing cranks or runs the engine with the ignition off (build plan D19).
        if let Some(m) = s.mode {
            power::engine_mode_allowed(self.power.key(), m)?;
        }
        session::apply_engine_settings(e, cpu, &s)?;
        let t_s = self.run_states as f64 / self.states_per_second() as f64;
        self.record(LoggedCommand { t_s, origin, cmd: SessionCommand::Engine(s).to_value() });
        Ok(())
    }

    /// Turns the key: the one logged apply point for the key, wherever the UI or the controller
    /// sends it. Applied through [`power::apply_key`] (Off and Acc need the key-cycle profile),
    /// then logged in the non-blocking form the session's `key` command takes, with its time.
    /// Key entries are never coalesced: a pad press and release, however close, are two entries
    /// (build plan D4). A refused command changes and logs nothing.
    pub fn key_command(&mut self, k: KeyCommand, origin: Origin) -> Result<(), String> {
        self.turn_key(k)?;
        let t_s = self.run_states as f64 / self.states_per_second() as f64;
        self.push_log(LoggedCommand { t_s, origin, cmd: key_log_command(&k).to_value() });
        Ok(())
    }

    /// Turns the key through [`power::apply_key`] and does the housekeeping of the power-on edge
    /// it made ([`Machine::powered_up`]). Off and Acc power the module off, so they need the
    /// key-cycle profile; On and Start need none. Routines come here too, unlogged (build plan
    /// D22).
    // Gate: CONSUMERS[key_cycle] "ui key switch" (Off and Acc only; On and Start need no KAM).
    fn turn_key(&mut self, k: KeyCommand) -> Result<(), String> {
        if !k.position.vpwr() {
            self.gate(Control::KeySwitch)?;
        }
        let cpu = self.loaded.as_mut().map(|l| &mut l.cpu).ok_or("no ROM loaded")?;
        let model = self.model.as_mut().map(|m| m as &mut dyn InputModel);
        let applied = power::apply_key(&mut self.power, model, cpu, &k)?;
        if applied.edge == Some(PowerEdge::On) {
            self.powered_up();
        }
        Ok(())
    }

    /// The start phase now: from the strategy's RAM through the ledger's phase profile, else the
    /// engine plant's mode, else the module's power alone. `None` with no ROM.
    pub fn phase(&self) -> Option<PhaseReadout> {
        let cpu = self.cpu()?;
        Some(phase::read(self.phase_profile.as_ref(), cpu, &self.power, self.engine()))
    }

    /// The start-phase changes since the ECU last powered up, as (emulated seconds, phase), oldest
    /// first: what the phase strip times its passed chips from.
    pub fn phase_since_power_on(&self) -> Vec<(f64, StartPhase)> {
        self.phase.since_power_on(&self.power, self.states_per_second())
    }

    /// Adds `c` to the log, coalescing pad commands ([`PAD_COALESCE_S`]).
    fn record(&mut self, c: LoggedCommand) {
        if let Some(last) = self.log.last_mut() {
            let same_fields = |a: &session::Value, b: &session::Value| match (a, b) {
                (session::Value::Map(a), session::Value::Map(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.0 == y.0),
                _ => false,
            };
            if c.origin == Origin::Pad && last.origin == Origin::Pad && c.t_s - self.coalesce_from <= PAD_COALESCE_S && same_fields(&last.cmd, &c.cmd) {
                *last = c;
                return;
            }
        }
        self.push_log(c);
    }

    /// Adds `c` to the log as its own entry, up to [`MAX_LOG`].
    fn push_log(&mut self, c: LoggedCommand) {
        if self.log.len() >= MAX_LOG {
            self.log_truncated = true;
            return;
        }
        self.coalesce_from = c.t_s;
        self.log.push(c);
    }

    /// Changes the harness inputs and pushes them into the CPU. Turning the bench on also sets its
    /// in-range sensor values (on A9L TP, NDS, EVP), which the user can then move.
    pub fn set_inputs(&mut self, f: impl FnOnce(&mut Inputs)) {
        let bench_was = self.bench_active();
        f(&mut self.inputs);
        if !bench_was && self.bench_active() {
            self.bench_presets();
        }
        self.apply_inputs();
    }

    // Gate: CONSUMERS[bench] "ui bench plant" (the KOEO A/D presets).
    fn bench_presets(&mut self) {
        let Some(b) = self.profile().and_then(|p| p.bench.as_ref()) else { return };
        for &(ch, v) in &b.koeo_ad {
            self.ad_values[ch] = v;
        }
    }

    /// HSI pins driven by a generator or by the plant (their switches have no effect): the
    /// plant's own pins (on the bench its rest-low lines and IDM heartbeat, `BenchPlant::owned_hsi`),
    /// the PIP control's generator and the bench's BP wave.
    // Gate: CONSUMERS[bench] "ui bench plant" (the BP wave's pin).
    pub fn generator_pins(&self) -> u8 {
        let owned = self.owned_hsi();
        let mut m = owned;
        if self.pip_generated() {
            m |= 1;
        }
        if let (true, Some(b)) = (self.bench_active(), self.profile().and_then(|p| p.bench.as_ref())) {
            m |= 1 << b.bp_hsi;
        }
        m
    }

    /// A/D channels the plant drives (their sliders have no effect).
    pub fn owned_ad(&self) -> u16 {
        self.model.as_ref().map_or(0, |m| m.owned_ad())
    }

    /// Half period of the PIP square wave for `rpm` at [`Machine::pips_per_rev`].
    pub fn pip_half_period(&self, rpm: f32) -> u64 {
        pip_half_period_at(rpm, self.pips_per_rev(), self.states_per_second())
    }

    /// HSI pins the plant drives itself (scheduled edges or its own generators).
    pub fn owned_hsi(&self) -> u8 {
        self.model.as_ref().map_or(0, |m| m.owned_hsi())
    }

    /// Pushes [`Inputs`] and the A/D values into the CPU. Generators are only (re)started when
    /// their rate changes, and pins a generator or the plant drives keep their current level, so
    /// calling this again with unchanged inputs changes nothing.
    // Gate: CONSUMERS[bench] "ui bench plant" (the bench model and its BP wave).
    fn apply_inputs(&mut self) {
        let plant = self.plant();
        if self.model.as_ref().map(Model::plant) != Some(plant).filter(|&p| p != Plant::None) {
            match (self.model.as_mut(), self.loaded.as_mut().map(|l| &mut l.cpu)) {
                (Some(Model::Engine(e)), Some(cpu)) => {
                    // The engine leaves: stop its crank signal and road-speed pulses.
                    e.key_off(cpu);
                    cpu.bus.periph.set_hsi_square_wave(e.cfg.ledger.engine().vss_hsi, 0);
                }
                // The bench leaves: its IDM heartbeat stops.
                (Some(Model::Bench(b)), Some(cpu)) => b.leave(cpu),
                _ => {}
            }
            let profile = self.profile();
            self.model = match plant {
                Plant::None => None,
                Plant::Bench => profile.and_then(|p| p.bench.as_ref()).map(|b| Model::Bench(BenchPlant::from_profile(b))),
                Plant::Engine => self.ledger.and_then(EngineSim::for_ledger).map(|e| Model::Engine(Box::new(e))),
            };
            // The new plant learns where the key is (build plan D19).
            let supply = self.power.supply();
            if let Some(m) = self.model.as_mut() {
                m.set_supply(supply);
            }
        }
        let owned = self.owned_ad();
        let owned_hsi = self.owned_hsi();
        let gen_pins = self.generator_pins();
        let want_levels = self.inputs.levels(self.sti_level_pin());
        let ad_hold = self.sti_ad().filter(|_| self.inputs.sti_grounded);
        let mut want_half = [0u64; 8];
        want_half[0] = self.pip_half_period(self.pip_generator_rpm());
        if let (Plant::Bench, Some(b)) = (plant, self.profile().and_then(|p| p.bench.as_ref())) {
            want_half[b.bp_hsi as usize] = b.bp_half_period_states;
        }
        let Some(cpu) = self.loaded.as_mut().map(|l| &mut l.cpu) else { return };
        let p = &mut cpu.bus.periph;
        p.ad_hold = ad_hold;
        for (ch, (input, &v)) in p.ad_inputs.iter_mut().zip(&self.ad_values).enumerate() {
            if owned & (1 << ch) == 0 {
                *input = v;
            }
        }
        for pin in 0..8u8 {
            if owned_hsi >> pin & 1 == 1 {
                continue; // the plant runs this pin
            }
            let half = want_half[pin as usize];
            if p.hsi_square_wave(pin) != half {
                p.retune_hsi_square_wave(pin, half);
            }
        }
        let cur = p.hsi_pins();
        p.set_hsi_pins((cur & gen_pins) | (want_levels & !gen_pins));
    }

    /// The STO line (an LSO bit or an HSO channel), where the self-test profile gives it.
    fn sto_line(&self) -> Option<Pin> {
        // Gate: CONSUMERS[self_test] "ui Codes".
        self.gate(Control::Codes).ok()?;
        self.profile()?.self_test.as_ref().map(|t| t.sto_line)
    }

    /// The fast-block digit order the self-test profile gives ([1, 2, 3] without one).
    fn sto_order(&self) -> [u8; 3] {
        // Gate: CONSUMERS[self_test] "ui Codes".
        self.profile().and_then(|p| p.self_test.as_ref()).map_or([1, 2, 3], |t| t.fast_digit_order)
    }

    /// The LSO bit drawn as the CHECK ENGINE lamp, where the self-test profile names one.
    pub fn mil_bit(&self) -> Option<u8> {
        // Gate: CONSUMERS[self_test] "ui CHECK ENGINE lamp".
        self.gate(Control::Codes).ok()?;
        self.profile()?.self_test.as_ref()?.mil_bit
    }

    /// What the CHECK ENGINE lamp shows: the self-test profile's lamp bit; off with the gate's
    /// reason without a self-test profile; off and disabled for a profile that names no lamp.
    pub fn mil_lamp(&self) -> MilLamp {
        // Gate: CONSUMERS[self_test] "ui CHECK ENGINE lamp".
        match (self.mil_bit(), self.gate(Control::Codes)) {
            (Some(b), _) => MilLamp::Bit(b),
            (None, Err(tip)) => MilLamp::Gated(tip),
            (None, Ok(())) => MilLamp::NoLamp,
        }
    }

    /// Whether the dashboard profile maps reading `role` (§4.13): false without the dashboard
    /// gate, and for an optional role the profile leaves out (`fuel_in_sync` on ANY1). A lamp
    /// whose role is missing is drawn disabled with [`crate::gates::NO_FLAG`].
    pub fn reading_role(&self, role: &str) -> bool {
        // Gate: CONSUMERS[dashboard] "ui Dashboard".
        self.gate(Control::Dashboard).is_ok() && self.profile().and_then(|p| p.dashboard.as_ref()).is_some_and(|d| d.entry(role).is_some())
    }

    /// The module's own readings, where the dashboard profile gives them.
    pub fn readings(&self) -> Option<DashboardReadings> {
        // Gate: CONSUMERS[dashboard] "ui Dashboard".
        self.gate(Control::Dashboard).ok()?;
        let d = self.profile()?.dashboard.as_ref()?;
        // An unpowered module has no readings (its RAM is lost), not zeros.
        self.cpu().filter(|_| self.power.module_on()).map(|c| DashboardReadings::read_with(d, self.phase_profile.as_ref(), c))
    }

    /// The ledger's blend relation over the table at `addr`, where the dashboard profile allows
    /// reading the module's RAM: the weight's name and value, and each table's share, e.g.
    /// "Blend  9574 75 %  95C4 25 %  Lugtmr 8/32".
    pub fn blend_line(&self, addr: u16) -> Option<String> {
        // Gate: CONSUMERS[dashboard] "ui relation lines".
        self.gate(Control::Dashboard).ok()?;
        let (l, cpu) = (self.ledger?, self.cpu()?);
        let in_rel = |id: &String| l.table(id).is_some_and(|t| t.def.addr == addr);
        let r = l.relations.iter().find(|r| r.kind == "blend" && r.tables.iter().any(in_rel))?;
        let (a, b) = (l.table(&r.a)?, l.table(&r.b)?);
        let w = l.ram(r.weight.strip_prefix("ram.")?)?;
        let full = r.full.max(1);
        let v = (w.read_raw(cpu) as i64).clamp(0, full);
        let pct = v as f64 / full as f64 * 100.0;
        Some(format!("Blend  {:04X} {:.0} %  {:04X} {:.0} %  {} {v}/{full}", a.def.addr, 100.0 - pct, b.def.addr, pct, w.name))
    }

    /// Whether `cmd`'s toolbar button is enabled. Its shortcut and its menu item do nothing while
    /// it is not: the button and the action handler both ask here.
    pub fn enabled(&self, cmd: Command) -> bool {
        match cmd {
            Command::KeyCycle => self.can_key_cycle(),
            Command::RunPause | Command::Step | Command::Reset | Command::Instruments => self.has_rom(),
        }
    }

    /// Whether Key cycle does anything now: a ROM is loaded, the strategy has a key-cycle
    /// profile and the key gives VPWR. Cmd-K is a no-op otherwise.
    pub fn can_key_cycle(&self) -> bool {
        self.has_rom() && self.key_cycle_gate().is_ok()
    }

    /// Whether Key cycle may run, else the tooltip of the disabled control: the strategy's
    /// key-cycle profile first, then the key, which must be On or Start (a key cycle from Off or
    /// Acc has no meaning, and [`power::key_cycle`] refuses it).
    pub fn key_cycle_gate(&self) -> Result<(), &'static str> {
        // Gate: CONSUMERS[key_cycle] "ui toolbar Key cycle".
        self.gate(Control::KeyCycle)?;
        if self.power.key().vpwr() { Ok(()) } else { Err(power::IGNITION_OFF) }
    }

    /// Moves STO-line transitions out of the core's LSO log (see `sto_edges`), stamps when each
    /// LSO bit was last high (see [`Machine::lso_lit`]), and empties the log, also for a strategy
    /// with no STO bit. For an HSO STO line, reads its channel's new commands from the HSO log
    /// into `sto_edges` instead, and keeps the log from filling (see [`Machine::trim_hso_log`]).
    fn harvest_sto(&mut self) {
        let line = self.sto_line();
        if let Some(Pin::Hso(ch)) = line {
            self.harvest_hso(ch);
        }
        let bit = match line {
            Some(Pin::Lso(b)) => Some(b),
            _ => None,
        };
        let Some(cpu) = self.loaded.as_mut().map(|l| &mut l.cpu) else { return };
        let p = &mut cpu.bus.periph;
        // A bit high before a change was high until it.
        let stamp = |high_at: &mut [u64; 8], value: u8, state: u64| (0..8).filter(|b| value >> b & 1 == 1).for_each(|b| high_at[b] = high_at[b].max(state));
        let mut prev = self.lso_seen;
        for ch in &p.lso_log {
            stamp(&mut self.lso_high_at, prev, ch.state);
            prev = ch.value;
        }
        stamp(&mut self.lso_high_at, p.lso, p.states);
        self.lso_seen = p.lso;
        if let Some(bit) = bit {
            let m = 1u8 << bit;
            for ch in &p.lso_log {
                let on = ch.value & m != 0;
                if on != self.sto_level {
                    self.sto_edges.push(PortChange { state: ch.state, value: ch.value & m });
                    self.sto_level = on;
                }
            }
            if self.sto_gap.is_none() {
                self.sto_gap = p.lso_log_truncated_at;
            }
        }
        p.clear_lso_log();
    }

    /// An HSO STO line: the channel's level changes in the HSO log since the last harvest
    /// become STO edges (the core's decode, [`sto::hso_changes`]). Commands the core could not
    /// log (its fired count grew by more than the entries added) stop the decode there, as a
    /// full LSO log does. Then the log is trimmed.
    fn harvest_hso(&mut self, ch: u8) {
        let Some(cpu) = self.loaded.as_mut().map(|l| &mut l.cpu) else { return };
        let p = &cpu.bus.periph;
        let from = self.hso_seen.min(p.hso_log.len());
        let added = (p.hso_log.len() - from) as u64;
        let lost = p.hso_fired.saturating_sub(self.hso_fired_seen) > added;
        if self.sto_gap.is_none() {
            sto::hso_changes(&p.hso_log[from..], ch, &mut self.sto_level, &mut self.sto_edges);
            if lost {
                self.sto_gap = Some(p.hso_log.last().map_or(p.states, |e| e.state));
            }
        }
        self.hso_seen = p.hso_log.len();
        self.hso_fired_seen = p.hso_fired;
        self.trim_hso_log();
    }

    /// Keeps an HSO STO line's log from filling: once it holds half its limit, its oldest half
    /// goes (it has been read into `sto_edges`), so the decode never stops and a long warm-up
    /// followed by a KOER still gets its codes. The HSO log tab then shows the latest commands.
    fn trim_hso_log(&mut self) {
        let Some(cpu) = self.loaded.as_mut().map(|l| &mut l.cpu) else { return };
        let p = &mut cpu.bus.periph;
        if p.hso_log.len() >= p.hso_log_limit / 2 {
            let n = p.hso_log.len() / 2;
            p.hso_log.drain(..n);
            self.hso_seen = self.hso_seen.saturating_sub(n);
        }
    }

    /// The LSO bits to light: those high now, and those high at any time after machine state
    /// `since` (a window's [`LampAnchor`]), so a pulse shorter than a frame still shows on the
    /// MIL. The LSO register readout stays the latch.
    pub fn lso_lit(&self, since: u64) -> u8 {
        let Some(cpu) = self.cpu() else { return 0 };
        (0..8).filter(|&b| self.lso_high_at[b] > since).fold(cpu.bus.periph.lso, |v, b| v | 1 << b)
    }

    /// The machine state lamps count from (see [`Machine::lso_lit`]): now.
    pub fn lamp_clock(&self) -> u64 {
        self.cpu().map_or(0, |c| c.bus.periph.states)
    }

    /// Trouble-code blocks decoded from the STO line (the self-test profile's) since the last load,
    /// reset or key cycle. Re-decoded when a new STO edge arrives, and every 0.1 s of emulated
    /// time so a code completes once enough quiet has followed it.
    pub fn sto_blocks(&mut self) -> &[StoBlock] {
        let (Some(cpu), Some(line)) = (self.cpu(), self.sto_line()) else { return &[] };
        // The bit of `sto_edges` that carries the line: the LSO bit as logged, bit 0 for HSO.
        let bit = match line {
            Pin::Lso(b) => b,
            _ => 0,
        };
        let order = self.sto_order();
        let now = cpu.bus.periph.states;
        let key = (self.sto_edges.len(), self.sto_gap, now / STO_REFRESH_STATES);
        if self.sto_cache.as_ref().is_none_or(|c| c.key != key) {
            // As harness::sto_blocks: stop at an overflow and drop the block it cut short.
            let mut blocks = sto::decode_ordered(&sto::pulses(&self.sto_edges, bit, 0, self.sto_gap.unwrap_or(now), self.states_per_second()), order);
            if self.sto_gap.is_some() {
                blocks.pop();
            }
            self.sto_cache = Some(StoCache { key, blocks });
        }
        self.sto_cache.as_ref().map_or(&[], |c| &c.blocks)
    }

    /// The core's LSO log overflowed inside one run (only possible with a run longer than about
    /// 80 s), or an HSO line lost commands, so codes after this many emulated seconds are not
    /// decoded.
    pub fn sto_log_full_at(&self) -> Option<f64> {
        Some(self.sto_gap? as f64 / self.states_per_second() as f64)
    }

    pub fn set_ad(&mut self, ch: usize, value: u16) {
        let v = value.min(1023);
        if let Some(slot) = self.ad_values.get_mut(ch) {
            *slot = v;
        }
        if ch < 16 && self.owned_ad() & (1 << ch) != 0 {
            return; // the model drives this channel; the value is used once it stops
        }
        if let Some(input) = self.cpu_mut().and_then(|c| c.bus.periph.ad_inputs.get_mut(ch)) {
            *input = v;
        }
    }

    pub fn regs(&self) -> [u8; 256] {
        let mut r = [0u8; 256];
        if let Some(cpu) = self.cpu() {
            for (i, b) in r.iter_mut().enumerate() {
                *b = cpu.bus.peek8(i as u16);
            }
        }
        r
    }

    pub fn mark_baseline(&mut self) {
        self.baseline = self.regs();
    }

    /// Call when the user starts a run. If the machine is resting where it last stopped on a
    /// breakpoint (or where a step left it), that instruction runs without stopping again; a
    /// breakpoint anywhere else, including at the reset vector of a fresh CPU, still fires.
    pub fn begin_run(&mut self) {
        self.skip_bp_at = self.resume_pc;
        self.mark_baseline();
    }

    /// Executes exactly one instruction (ignoring a breakpoint at PC). While the module is
    /// unpowered there is none to execute: it returns at once with [`StopReason::Unpowered`].
    pub fn step(&mut self) -> RunOutcome {
        if self.has_rom() && !self.power.module_on() {
            return RunOutcome { stop: Some(StopReason::Unpowered), ..RunOutcome::default() };
        }
        self.mark_baseline();
        self.skip_bp_at = self.cpu().map(|c| c.pc);
        let out = self.run(u64::MAX, 1, || false);
        if out.stop.is_none() {
            self.resume_pc = self.cpu().map(|c| c.pc);
        }
        out
    }

    /// Runs until `max_states` machine states or `max_instructions` have executed, a stop
    /// condition fires, or `out_of_time()` returns true (polled every [`CHECK_EVERY`] slots).
    ///
    /// Slot by slot through [`power::slot`], as every host runs: the plant, the key and the
    /// module's power, then an instruction or unpowered time, then the phase sample. Breakpoints
    /// and the trace apply only to executed instructions. Unpowered slots count against
    /// `max_states` only, so an instruction-bounded run (a step) ends with
    /// [`StopReason::Unpowered`] when the module is unpowered, and a run bounded by states (the
    /// run loop's frames) lets unpowered time pass. A power-on edge inside the run gets its
    /// housekeeping at once ([`Machine::powered_up`]).
    pub fn run(&mut self, max_states: u64, max_instructions: u64, mut out_of_time: impl FnMut() -> bool) -> RunOutcome {
        let Some(start_states) = self.cpu().map(|c| c.states) else { return RunOutcome::default() };
        let by_instructions = max_instructions != u64::MAX;
        let mut n = 0u64;
        let mut stop = None;
        let mut since_check = 0u32;
        let mut out_of_time_now = false;
        let mut skip_bp_at = self.skip_bp_at.take();
        loop {
            // The machine's fields are borrowed apart for the slot loop, which leaves it at a
            // power-on edge (its housekeeping needs the whole machine) or at the end.
            let mut powered_up = false;
            {
                let cpu = self.loaded.as_mut().map(|l| &mut l.cpu).expect("checked above");
                let mut sampler = Sampler { tracker: &mut self.phase, profile: self.phase_profile.as_ref() };
                while n < max_instructions && cpu.states.saturating_sub(start_states) < max_states {
                    let on = self.power.module_on();
                    if by_instructions && !on {
                        stop = Some(StopReason::Unpowered);
                        break;
                    }
                    let pc = cpu.pc;
                    if !on || (n == 0 && skip_bp_at == Some(pc)) {
                        // Unpowered, or resuming from this address: run it rather than report it again.
                    } else if self.break_on.breakpoints && self.breakpoints.contains(pc) {
                        stop = Some(StopReason::Breakpoint(pc));
                        break;
                    }
                    let (trace_on, trace, cursor) = (self.trace_on, &mut self.trace, &mut self.cursor);
                    let exec = |cpu: &mut Cpu| {
                        if trace_on {
                            if trace.len() >= TRACE_LEN {
                                trace.pop_front();
                            }
                            trace.push_back(TraceEntry { n: cpu.stats.instructions, states: cpu.states, sp: cpu.sp(), psw: cpu.f.psw(), instr: cpu.decode_at(pc) });
                        }
                        cursor.observe(cpu);
                        cpu.step()
                    };
                    let slot = match self.model.as_mut() {
                        Some(m) => power::slot(cpu, m, &mut self.power, Some(&mut sampler), exec),
                        None => power::slot(cpu, &mut Static, &mut self.power, Some(&mut sampler), exec),
                    };
                    powered_up = slot.edge == Some(PowerEdge::On);
                    if let Some(ev) = slot.event {
                        n += 1;
                        match ev {
                            Event::Illegal { addr, op } if self.break_on.illegal => {
                                stop = Some(StopReason::Illegal { addr, op });
                                break;
                            }
                            Event::WatchdogReset if self.break_on.watchdog => {
                                stop = Some(StopReason::WatchdogReset { at: pc });
                                break;
                            }
                            _ => {}
                        }
                    }
                    since_check += 1;
                    if since_check >= CHECK_EVERY {
                        since_check = 0;
                        if out_of_time() {
                            out_of_time_now = true;
                            break;
                        }
                    }
                    if powered_up {
                        break;
                    }
                }
            }
            if !powered_up {
                break;
            }
            // The reset CPU starts at its reset vector, where a breakpoint must fire.
            self.powered_up();
            skip_bp_at = None;
            if stop.is_some() || out_of_time_now {
                break;
            }
        }
        if n > 0 {
            self.resume_pc = None;
        }
        if let Some(StopReason::Breakpoint(pc)) = stop {
            self.resume_pc = Some(pc);
        }
        let states = self.cpu().map_or(0, |c| c.states.saturating_sub(start_states));
        self.run_states += states;
        self.harvest_sto();
        RunOutcome { instructions: n, states, stop }
    }

    pub fn periph_view(&self) -> Option<PeriphView> {
        let cpu = self.cpu()?;
        let bus = &cpu.bus;
        let p = &bus.periph;
        let (ad_lo, ad_hi) = (bus.peek8(0x04), bus.peek8(0x05));
        Some(PeriphView {
            lso: p.lso,
            bidi: bus.peek8(0x03),
            bidi_out: p.bidir_out,
            timer: p.timer,
            int_mask: p.int_mask,
            int_pending: p.int_pending,
            in_service: p.in_service_depth(),
            io_status: bus.peek8(0x0A),
            hsi_mask: p.hsi_mask,
            hsi_pins: bus.peek8(0x0B),
            hso_cam: p.hso_cam.clone(),
            hso_cam_depth: HSO_CAM_DEPTH,
            // Gate: CONSUMERS[self_test] "ui Codes" (an HSO line's log is trimmed, so its count
            // is the core's).
            hso_fired: if matches!(self.sto_line(), Some(Pin::Hso(_))) { p.hso_fired as usize } else { p.hso_log.len() },
            hso_log_limit: p.hso_log_limit,
            hso_log_full: p.hso_log.len() >= p.hso_log_limit,
            hso_overflows: p.hso_overflows,
            ad_channel: ad_lo & 0x0F,
            ad_result: ((ad_hi as u16) << 2) | (ad_lo >> 6) as u16,
            watchdog_enabled: p.watchdog_enabled,
            interrupts: cpu.stats.interrupts,
            duce: std::array::from_fn(|n| Pin::duce_duty(bus, n as u8)),
        })
    }

    /// One HSO log entry: (HSO time, command, machine state when it fired).
    pub fn hso_event(&self, i: usize) -> Option<(u16, u8, u64)> {
        let e = self.cpu()?.bus.periph.hso_log.get(i)?;
        Some((e.time, e.cmd, e.state))
    }

    pub fn hso_len(&self) -> usize {
        self.cpu().map_or(0, |c| c.bus.periph.hso_log.len())
    }
}

/// A key command as the session's `key` command takes it, in its non-blocking form: START's
/// release as `hold_s`, `hold` or `release: running` (with `max_s` when it is not the session's
/// default). The other positions take no release fields.
fn key_log_command(k: &KeyCommand) -> SessionCommand {
    let (mut hold_s, mut hold, mut release, mut max_s) = (None, false, false, None);
    if k.position == KeyPosition::Start {
        match k.release {
            Release::None => {}
            Release::For(s) => hold_s = Some(s),
            Release::Held => hold = true,
            Release::Running { max_s: m } => {
                release = true;
                max_s = (m != DEFAULT_START_MAX_S).then_some(m);
            }
        }
    }
    SessionCommand::Key { position: k.position, hold_s, hold, release, until: false, max_s }
}

/// Routines drive the machine through the same paths as the controls: STI through
/// [`Machine::set_inputs`] (so the switch shows it), key cycles through [`Machine::key_cycle`],
/// the key through the key command's apply point (unlogged, as routine engine writes are).
impl RoutineHost for Machine {
    fn now_s(&self) -> f64 {
        let states = self.routine_now.or(self.cpu().map(|c| c.bus.periph.states));
        states.map_or(0.0, |s| s as f64 / self.states_per_second() as f64)
    }
    fn poll_slack_s(&self) -> f64 {
        ROUTINE_POLL_SLACK_S
    }
    fn engine(&mut self) -> Option<&mut EngineSim> {
        self.engine_mut()
    }
    // Gate: CONSUMERS[dashboard] "RoutineHost::readings".
    fn readings(&self) -> Option<DashboardReadings> {
        Machine::readings(self)
    }
    // Gate: CONSUMERS[self_test] "RoutineHost::set_sti": nothing without a self-test profile.
    fn set_sti(&mut self, grounded: bool) {
        if self.has_sti() {
            self.set_inputs(|i| i.sti_grounded = grounded);
        }
    }
    fn key_cycle(&mut self) -> Result<(), String> {
        Machine::key_cycle(self)
    }
    fn codes(&mut self) -> Vec<StoBlock> {
        self.sto_blocks().to_vec()
    }
    // Gate: CONSUMERS[key_cycle] "RoutineHost::set_key" (Off and Acc only, through Machine::turn_key).
    fn set_key(&mut self, position: KeyPosition, release: Release) -> Result<(), String> {
        self.turn_key(KeyCommand { position, release })
    }
    // Gate: CONSUMERS[phase] "RoutineHost::phase" (Estimated without it).
    fn phase(&self) -> Option<PhaseReadout> {
        Machine::phase(self)
    }
    fn phase_history(&self) -> Vec<(f64, StartPhase)> {
        self.phase.all(self.states_per_second())
    }
}


/// Where a window's lamps count from ([`Machine::lso_lit`]), moved on by its draws: a draw lights
/// what was high since the last draw at which the machine had moved on, so a pulse inside any of
/// the frames between two draws shows on the next one, however many frames ran, and a redraw
/// with no machine time between (a hover, a resize) shows the same lamps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LampAnchor {
    since: u64,
    last: u64,
}

impl LampAnchor {
    /// Counting from machine state `now`: the lamps show the latch until the machine moves on.
    pub fn at(now: u64) -> LampAnchor {
        LampAnchor { since: now, last: now }
    }

    /// A draw at machine state `now`: the state the lamps it draws count from. After a load,
    /// reset or key cycle (the clock starts again, and so do the lamps' records) it counts from
    /// the restart. With the machine stopped (`running` false: paused, at a stop) this draw still
    /// shows what was high since the last one, and the draws after it the latch.
    pub fn draw(&mut self, now: u64, running: bool) -> u64 {
        if now < self.last {
            self.since = 0;
            self.last = now;
        } else if now != self.last {
            self.since = self.last;
            self.last = now;
        }
        let since = self.since;
        if !running {
            self.since = now;
        }
        since
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A synthetic 56K image (no Ford code): `bytes` at 0x2000, then FF (nop) to the end.
    pub(crate) fn rom(bytes: &[u8]) -> Rom {
        let mut image = vec![0xFF; 0xE000];
        image[..bytes.len()].copy_from_slice(bytes);
        Rom::from_bytes(None, image)
    }

    /// 2000: nop; 2001: nop; 2002: sjmp 2002 (never kicks the watchdog).
    pub(crate) fn spin_rom() -> Rom {
        rom(&[0xFF, 0xFF, 0x27, 0xFE])
    }

    fn machine(r: Rom) -> Machine {
        let mut m = Machine::default();
        m.load(r).expect("synthetic ROM loads");
        m
    }

    /// A ROM that can't be opened is named by its file name with the cause in plain words; the
    /// path is left for the banner's tooltip. A load of no CPU leaves Reset with nothing to do.
    #[test]
    fn open_errors_name_the_file_not_the_path() {
        let e = Rom::from_path(PathBuf::from("/nonexistent-eec-ui/dir/rom.bin")).err().unwrap();
        assert_eq!(e, "Can't open rom.bin: file not found");
        let dir = std::env::temp_dir();
        let e = Rom::from_path(dir.clone()).err().unwrap();
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(e, format!("Can't open {name}: it is a folder"));
        assert!(Machine::default().reset().is_err());
    }

    #[test]
    fn test_rom_encodings_are_what_the_tests_assume() {
        let m = machine(rom(&[0xFF, 0x27, 0xFE, 0xC1]));
        let cpu = m.cpu().unwrap();
        assert_eq!(cpu.decode_at(0x2000).len, 1);
        assert_eq!(cpu.decode_at(0x2001).to_string().split_whitespace().next(), Some("sjmp"));
        assert_eq!(cpu.decode_at(0x2001).len, 2);
        assert!(matches!(cpu.decode_at(0x2003).kind, eec_emu::decode::Kind::Illegal(0xC1)));
    }

    /// An LSO bit high only between two draws (a fast STO code pulse, or a slow one at 10x)
    /// still lights its lamp for the draw after it, and not for the one after that; the core's
    /// LSO log is drained after every run even with no STO bit (it would fill otherwise).
    #[test]
    fn lamps_light_for_a_pulse_inside_one_frame() {
        let mut m = machine(spin_rom());
        assert!(m.sto_line().is_none(), "the synthetic ROM has no self-test profile");
        m.begin_run();
        m.run(10_000, u64::MAX, || false);
        let since = m.lamp_clock();
        {
            let p = &mut m.cpu_mut().unwrap().bus.periph;
            let s = p.states;
            // MIL (bit 5) on for 1 ms and off again, inside the next run.
            p.lso_log.push(PortChange { state: s + 10, value: 0x20 });
            p.lso_log.push(PortChange { state: s + 5_010, value: 0x00 });
        }
        m.run(100_000, u64::MAX, || false);
        let p = &m.cpu().unwrap().bus.periph;
        assert_eq!(p.lso & 0x20, 0, "the latch is off again");
        assert!(p.lso_log.is_empty(), "the log is drained with no STO bit");
        assert_eq!(m.lso_lit(since) & 0x20, 0x20, "lit for the frame the pulse was in");
        assert_eq!(m.lso_lit(m.lamp_clock()) & 0x20, 0, "and out in the next");
        // A load (states start again) forgets it.
        m.load(spin_rom()).unwrap();
        assert_eq!(m.lso_lit(0), 0);
    }

    /// Two frames between draws: a pulse in the first still shows on the next draw. A redraw
    /// with no machine time between lights the same; the draw after next moves on.
    #[test]
    fn lamps_count_from_the_last_draw_not_the_last_frame() {
        let mut m = machine(spin_rom());
        m.begin_run();
        m.run(10_000, u64::MAX, || false);
        let mut anchor = LampAnchor::at(m.lamp_clock());
        assert_eq!(m.lso_lit(anchor.draw(m.lamp_clock(), true)), 0, "nothing high yet");
        // Frame 1: MIL (bit 5) on for 1 ms and off again. Frame 2: nothing. No draw between.
        {
            let p = &mut m.cpu_mut().unwrap().bus.periph;
            let s = p.states;
            p.lso_log.push(PortChange { state: s + 10, value: 0x20 });
            p.lso_log.push(PortChange { state: s + 5_010, value: 0x00 });
        }
        m.run(100_000, u64::MAX, || false);
        m.run(100_000, u64::MAX, || false);
        let since = anchor.draw(m.lamp_clock(), true);
        assert_eq!(m.lso_lit(since) & 0x20, 0x20, "the pulse two frames back shows on the next draw");
        assert_eq!(anchor.draw(m.lamp_clock(), true), since, "a redraw counts from the same state");
        // Stopped there: the first draw still shows it, the redraws after it the latch.
        let mut stopped = anchor;
        assert_eq!(m.lso_lit(stopped.draw(m.lamp_clock(), false)) & 0x20, 0x20, "the draw at the stop");
        assert_eq!(m.lso_lit(stopped.draw(m.lamp_clock(), false)) & 0x20, 0, "a redraw while stopped shows the latch");
        m.run(100_000, u64::MAX, || false);
        assert_eq!(m.lso_lit(anchor.draw(m.lamp_clock(), true)) & 0x20, 0, "the draw after next moves on");
        // A window opened now shows the latch only, not what was high before it opened.
        let fresh = LampAnchor::at(m.lamp_clock()).draw(m.lamp_clock(), true);
        assert_eq!(m.lso_lit(fresh), 0);
        assert_eq!(m.lso_lit(0) & 0x20, 0x20, "counting from 0 would light it");
    }

    #[test]
    fn breakpoint_stops_before_executing() {
        let mut m = machine(spin_rom());
        m.breakpoints.toggle(0x2001);
        m.begin_run();
        let out = m.run(u64::MAX, 100, || false);
        assert_eq!(out.stop, Some(StopReason::Breakpoint(0x2001)));
        assert_eq!(out.instructions, 1);
        assert_eq!(m.cpu().unwrap().pc, 0x2001);
    }

    #[test]
    fn resuming_from_a_breakpoint_executes_it_once() {
        let mut m = machine(spin_rom());
        m.breakpoints.toggle(0x2002);
        m.begin_run();
        assert_eq!(m.run(u64::MAX, 100, || false).stop, Some(StopReason::Breakpoint(0x2002)));
        // Run again: leaves the breakpoint, loops, and stops on it the next time round.
        m.begin_run();
        let out = m.run(u64::MAX, 100, || false);
        assert_eq!(out.stop, Some(StopReason::Breakpoint(0x2002)));
        assert_eq!(out.instructions, 1);
        // Without begin_run the check fires at once (a frame boundary is not a resume).
        let out = m.run(u64::MAX, 100, || false);
        assert_eq!(out.instructions, 0);
    }

    #[test]
    fn breakpoint_at_the_reset_vector_fires_after_load_and_reset() {
        let mut m = machine(spin_rom());
        m.breakpoints.toggle(0x2000);
        m.begin_run();
        let out = m.run(u64::MAX, 100, || false);
        assert_eq!(out.stop, Some(StopReason::Breakpoint(0x2000)));
        assert_eq!(out.instructions, 0);
        // Run again from the reported stop: it gets past the breakpoint.
        m.begin_run();
        let out = m.run(u64::MAX, 3, || false);
        assert_eq!(out.stop, None);
        assert_eq!(out.instructions, 3);

        // Reset while running (no begin_run) and reset while paused (then begin_run).
        m.reset().unwrap();
        assert_eq!(m.run(u64::MAX, 100, || false).stop, Some(StopReason::Breakpoint(0x2000)));
        m.step();
        m.reset().unwrap();
        m.begin_run();
        let out = m.run(u64::MAX, 100, || false);
        assert_eq!(out.stop, Some(StopReason::Breakpoint(0x2000)));
        assert_eq!(out.instructions, 0);
    }

    #[test]
    fn run_after_a_step_resumes_where_the_step_left_off() {
        let mut m = machine(spin_rom());
        m.breakpoints.toggle(0x2001);
        assert_eq!(m.step().stop, None);
        assert_eq!(m.cpu().unwrap().pc, 0x2001);
        m.begin_run();
        let out = m.run(u64::MAX, 3, || false);
        assert_eq!(out.stop, None);
        assert_eq!(out.instructions, 3);
    }

    #[test]
    fn breakpoint_after_an_illegal_stop_is_not_skipped() {
        let mut m = machine(rom(&[0xFF, 0xC1, 0xFF]));
        m.breakpoints.toggle(0x2002);
        m.begin_run();
        assert_eq!(m.run(u64::MAX, 10, || false).stop, Some(StopReason::Illegal { addr: 0x2001, op: 0xC1 }));
        m.begin_run();
        let out = m.run(u64::MAX, 10, || false);
        assert_eq!(out.stop, Some(StopReason::Breakpoint(0x2002)));
        assert_eq!(out.instructions, 0);
    }

    #[test]
    fn breakpoints_can_be_switched_off() {
        let mut m = machine(spin_rom());
        m.breakpoints.toggle(0x2002);
        m.break_on.breakpoints = false;
        m.break_on.watchdog = false;
        let out = m.run(u64::MAX, 100, || false);
        assert_eq!(out.stop, None);
        assert_eq!(out.instructions, 100);
    }

    #[test]
    fn step_runs_exactly_one_instruction_even_on_a_breakpoint() {
        let mut m = machine(spin_rom());
        m.breakpoints.toggle(0x2000);
        let out = m.step();
        assert_eq!(out.instructions, 1);
        assert_eq!(out.stop, None);
        assert_eq!(m.cpu().unwrap().pc, 0x2001);
    }

    #[test]
    fn breakpoint_toggle_and_count() {
        let mut b = Breakpoints::default();
        assert!(b.toggle(0xFFFF));
        assert!(b.toggle(0x0000));
        assert!(b.contains(0xFFFF) && b.contains(0) && !b.contains(1));
        assert_eq!(b.len(), 2);
        assert!(!b.toggle(0xFFFF));
        assert_eq!(b.len(), 1);
        b.clear();
        assert!(b.is_empty() && !b.contains(0));
    }

    #[test]
    fn illegal_opcode_stops_when_enabled() {
        let mut m = machine(rom(&[0xFF, 0xC1, 0xFF]));
        m.begin_run();
        let out = m.run(u64::MAX, 10, || false);
        assert_eq!(out.stop, Some(StopReason::Illegal { addr: 0x2001, op: 0xC1 }));
        assert_eq!(out.instructions, 2);

        let mut m = machine(rom(&[0xFF, 0xC1, 0xFF]));
        m.break_on.illegal = false;
        let out = m.run(u64::MAX, 10, || false);
        assert_eq!(out.stop, None);
        assert_eq!(out.instructions, 10);
        assert_eq!(m.cpu().unwrap().stats.illegal, 1);
    }

    #[test]
    fn watchdog_reset_stops_when_enabled() {
        let mut m = machine(spin_rom());
        let out = m.run(u64::MAX, 100_000, || false);
        match out.stop {
            Some(StopReason::WatchdogReset { at }) => assert_eq!(at, 0x2002),
            other => panic!("expected a watchdog stop, got {other:?}"),
        }
        assert!(out.states > eec_emu::periph::WATCHDOG_STATES);
        assert_eq!(m.cpu().unwrap().pc, 0x2000);

        let mut m = machine(spin_rom());
        m.break_on.watchdog = false;
        let out = m.run(u64::MAX, 20_000, || false);
        assert_eq!(out.stop, None);
        assert!(m.cpu().unwrap().stats.watchdog_resets >= 1);
    }

    #[test]
    fn state_budget_and_time_check_end_a_slice() {
        let mut m = machine(spin_rom());
        m.break_on.watchdog = false;
        let out = m.run(1000, u64::MAX, || false);
        assert!(out.states >= 1000 && out.states < 1000 + 64, "states {}", out.states);

        let mut polls = 0;
        let out = m.run(u64::MAX, u64::MAX, || {
            polls += 1;
            polls == 3
        });
        assert_eq!(out.instructions, 3 * CHECK_EVERY as u64);
    }

    #[test]
    fn trace_records_only_when_on_and_is_bounded() {
        let mut m = machine(spin_rom());
        m.break_on.watchdog = false;
        m.run(u64::MAX, 50, || false);
        assert!(m.trace.is_empty());
        m.trace_on = true;
        m.run(u64::MAX, (TRACE_LEN + 10) as u64, || false);
        assert_eq!(m.trace.len(), TRACE_LEN);
        let last = m.trace.back().unwrap();
        assert_eq!(last.instr.addr, 0x2002);
    }

    #[test]
    fn reset_reapplies_harness_inputs_and_bumps_generation() {
        let mut m = machine(spin_rom());
        m.set_ad(6, 777);
        m.set_ad(99, 1); // out of range: ignored
        let g = m.generation;
        m.break_on.watchdog = false;
        m.run(u64::MAX, 100, || false);
        m.reset().unwrap();
        let cpu = m.cpu().unwrap();
        assert_eq!(cpu.bus.periph.ad_inputs[6], 777);
        assert_eq!(cpu.states, 0);
        assert_eq!(m.generation, g + 1);
    }

    #[test]
    fn bad_image_leaves_the_machine_alone() {
        let mut m = machine(spin_rom());
        let err = m.load(Rom::from_bytes(None, vec![0; 0x20000]));
        assert!(err.is_err());
        assert!(m.has_rom());
    }

    /// The openEEC A9L image from the research corpus (tests skip only if the corpus is absent).
    /// V2-0: the UI converts at the machine's rate. At 6,000,000 states per second the PIP
    /// generator set to 1500 rpm reads 1500 rpm on its pin (the generator's half period and the
    /// pin's measured rate both use the rate), the run clock counts that machine's seconds, and a
    /// reset keeps the rate.
    #[test]
    fn the_ui_converts_at_the_machines_rate() {
        let Some(mut m) = a9l() else { return };
        m.cpu_mut().unwrap().bus.periph.states_per_second = 6_000_000;
        assert_eq!(m.states_per_second(), 6_000_000);
        m.set_inputs(|i| {
            i.plant = Plant::None;
            i.pip_rpm = 1500.0;
        });
        assert!(m.pip_generated(), "the PIP generator drives HSI0");
        m.run(6_000_000, u64::MAX, || false);
        let crate::controls::Kind::Pulse(act) = crate::controls::hsi_pin(&m, 0, false).kind else { panic!("HSI0 is a pulse pin") };
        let (hz, _) = act.rate.expect("the PIP generator's rate");
        let rpm = hz * 60.0 / m.pips_per_rev();
        assert!((rpm - 1500.0).abs() < 1.0, "the generator at 1500 rpm reads {rpm} rpm");
        assert_eq!(crate::run_loop::emulated_time(6_000_000, m.states_per_second() as f64), "1.000 s");
        m.reset().unwrap();
        assert_eq!(m.states_per_second(), 6_000_000, "a reset keeps the crystal");
    }

    fn a9l() -> Option<Machine> {
        let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/GUFB/roms/A9L.bin"));
        // Skip only without the research tree; with it, a missing image fails the test.
        if !path.parent().and_then(|p| p.parent()).and_then(|p| p.parent()).is_some_and(|c| c.is_dir()) {
            return None;
        }
        let rom = Rom::from_path(path).expect("the A9L ROM is in the repository");
        let mut m = crate::test_library::machine();
        m.load(rom).expect("A9L loads");
        Some(m)
    }

    /// With no ROM every toolbar command (and so its shortcut) is off; with a ROM all are on but
    /// Key cycle, which needs the strategy's KAM range.
    #[test]
    fn commands_need_a_rom_and_key_cycle_a_kam_range() {
        let none = Machine::default();
        for c in Command::ALL {
            assert!(!none.enabled(c), "{c:?} with no ROM");
        }
        let m = machine(spin_rom());
        for c in Command::ALL {
            assert_eq!(m.enabled(c), c != Command::KeyCycle, "{c:?} on a synthetic ROM");
        }
        let Some(a9l) = a9l() else { return };
        for c in Command::ALL {
            assert!(a9l.enabled(c), "{c:?} on A9L");
        }
    }

    /// The A9L labels (and bench) follow the code, not the file name: the A9L bytes under another
    /// name get them, a GUF1 image whose file name says nothing gets generic labels, and so does
    /// a ROM named A9L that is not A9L.
    #[test]
    fn labels_follow_the_strategy_not_the_file_name() {
        let corpus = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations"));
        let a9l = std::fs::read(corpus.join("GUFB/roms/A9L.bin")).expect("the public corpus is in the repository");
        let mut m = crate::test_library::machine();
        m.load(Rom::from_bytes(Some(PathBuf::from("renamed.bin")), a9l)).unwrap();
        assert_eq!(m.labels.name, "A9L");
        assert!(m.definition.is_some());
        // Angle units as the UI writes them (§3.1): "°BTDC", never "° BTDC".
        let d = m.definition.as_ref().unwrap();
        let units: Vec<&str> = d.tables.iter().flat_map(|t| [t.unit.as_str(), &t.rows.unit, &t.cols.unit]).chain(d.functions.iter().flat_map(|f| [f.x_unit.as_str(), &f.y_unit])).collect();
        assert!(units.contains(&"°BTDC") && !units.iter().any(|u| u.contains("° ")), "{units:?}");
        let a9p = std::fs::read(corpus.join("d444a58c/roms/A9P.BIN")).unwrap();
        m.load(Rom::from_bytes(Some(PathBuf::from("A9L-copy.bin")), a9p)).unwrap();
        // A9P's own stub ledger (no labels capability): its short name, generic pin names.
        assert_eq!(m.labels.name, "A9P");
        assert_eq!(m.labels.hsi, crate::labels::GENERIC.hsi);
        assert!(m.definition.is_none());
        m.load(Rom::from_bytes(Some(PathBuf::from("A9L.bin")), spin_rom().image)).unwrap();
        assert_eq!(m.labels.name, "generic");
    }

    /// The blend line names both tables by address with their shares and the weight, and the
    /// shares add up to 100 %.
    #[test]
    fn blend_line_reads_as_addresses_and_shares() {
        let Some(m) = a9l() else { return };
        let l = m.ledger.unwrap();
        let base = l.table("spark_base").unwrap().def.addr;
        let line = m.blend_line(base).unwrap();
        let w: Vec<&str> = line.split_whitespace().collect();
        assert_eq!((w[0], w[1], w[4]), ("Blend", "9574", "95C4"), "{line}");
        let (a, b): (f64, f64) = (w[2].parse().unwrap(), w[5].parse().unwrap());
        assert_eq!(a + b, 100.0, "{line}");
        assert_eq!(w[7], "Lugtmr", "{line}");
        assert!(w[8].ends_with("/32"), "{line}");
    }

    /// Run is refused for a routine that drives the engine until Engine is the vehicle (no plant
    /// switch behind the user's back); a self-test routine without engine steps runs on any
    /// vehicle; and a strategy without the engine profile names that first.
    #[test]
    fn routine_run_needs_the_engine_vehicle() {
        let Some(mut m) = a9l() else { return };
        let drive = eec_emu::routine::parse("start\nwait 1\n").unwrap();
        let koeo = eec_emu::routine::parse("sti ground\nwait 1\nexpect codes 11\nsti open\n").unwrap();
        for p in [Plant::None, Plant::Bench] {
            m.set_inputs(|i| i.plant = p);
            assert_eq!(m.routine_run_gate(&drive), Err(REQUIRES_ENGINE), "{p:?}");
            assert_eq!(m.routine_run_gate(&koeo), Ok(()), "{p:?}");
        }
        m.set_inputs(|i| i.plant = Plant::Engine);
        assert_eq!(m.routine_run_gate(&drive), Ok(()));
        assert_eq!(m.routine_run_gate(&koeo), Ok(()));
        m.load(spin_rom()).unwrap();
        assert_eq!(m.routine_run_gate(&drive), Err("Unknown strategy"));
    }

    /// Runs `secs` of emulated time in `slice`-state runs, as the UI's ticks do.
    fn run_sliced(m: &mut Machine, secs: f64, slice: u64) {
        let end = m.cpu().unwrap().states + (secs * 5e6) as u64;
        loop {
            let now = m.cpu().unwrap().states;
            if now >= end {
                break;
            }
            let out = m.run(slice.min(end - now), u64::MAX, || false);
            assert_eq!(out.stop, None, "no breakpoints, illegal opcodes or watchdog resets");
        }
    }

    fn codes(blocks: &[StoBlock], class: eec_emu::sto::PulseClass) -> Vec<Vec<u16>> {
        blocks.iter().filter(|b| b.class == class).map(|b| b.codes.clone()).collect()
    }

    /// The self-test as a user drives it: run with STI open (writes KAM), key cycle, ground STI
    /// through the same `Inputs` the switches set, run on. Same codes as the core's harness test
    /// (tests/a9l_koeo.rs), here through `Machine::run` in 10x-speed tick slices.
    #[test]
    fn a9l_koeo_self_test_from_the_ui_inputs() {
        use eec_emu::sto::PulseClass;
        let Some(mut m) = a9l() else { return };
        assert!(m.bench_active(), "A9L bench is on by default");
        assert_eq!(m.owned_ad(), 1 << 3, "the bench drives OCC");
        let slice = 800_000; // one 16 ms tick at 10x
        run_sliced(&mut m, 3.0, slice);
        m.key_cycle().unwrap();
        m.set_inputs(|i| i.sti_grounded = true);
        run_sliced(&mut m, 57.0, slice);
        let blocks = m.sto_blocks().to_vec();
        for b in &blocks {
            eprintln!("{:?} {:8.3}-{:8.3}s pulses {:3} codes {:?}", b.class, b.start, b.end, b.pulses, b.codes);
        }
        assert_eq!(m.sto_log_full_at(), None);
        assert_eq!(codes(&blocks, PulseClass::Fast), vec![vec![11, 10, 11]]);
        assert_eq!(codes(&blocks, PulseClass::Slow), vec![vec![11, 11, 10, 11, 11]]);
    }

    /// ANY1 (EDIS E4 S3) by its real path, STI grounded and nothing else driven, 70 s at 10x
    /// ticks: STO is HSO 9, read from the HSO log without draining it (the HSO log tab reads it),
    /// and the fast block, sent second, third, first, decodes as the seven codes, the separator
    /// and 512 (FACT, run koeo_default_hso9). Then with the log's limit at 20,000, 30 s: the log
    /// is trimmed instead of filling, and the codes still decode.
    #[test]
    fn any1_codes_from_hso9_in_the_ui() {
        use eec_emu::sto::PulseClass;
        let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/58665f2f/roms/ANY1.bin"));
        if !path.parent().and_then(|p| p.parent()).and_then(|p| p.parent()).is_some_and(|c| c.is_dir()) {
            return;
        }
        let fast = |m: &mut Machine| {
            let blocks = m.sto_blocks().to_vec();
            blocks.iter().find(|b| b.class == PulseClass::Fast && b.codes.len() > 1).map(|b| b.split_at_separator()).unwrap_or_else(|| panic!("no fast block: {blocks:?}"))
        };
        let seven = (vec![159, 121, 522, 539, 226, 565, 556], vec![512]);
        let slice = 800_000; // one 16 ms tick at 10x
        let mut m = crate::test_library::machine();
        // Manual before the load: ANY1 has a bench (S4) and would open on it, with its presets.
        m.set_inputs(|i| i.plant = Plant::None);
        m.load(Rom::from_path(path.clone()).expect("ANY1 is in the repository")).expect("ANY1 loads");
        assert_eq!(m.found.state, LedgerState::Beside);
        assert_eq!((m.sto_line(), m.mil_lamp()), (Some(Pin::Hso(9)), MilLamp::NoLamp));
        assert_eq!(m.cpu().unwrap().bus.periph.hso_log_limit, HSO_STO_LOG_LIMIT);
        m.set_inputs(|i| i.sti_grounded = true);
        run_sliced(&mut m, 70.0, slice);
        assert_eq!(fast(&mut m), seven);
        assert_eq!(m.sto_log_full_at(), None);
        let v = m.periph_view().unwrap();
        assert!(m.hso_len() > 10_000 && !v.hso_log_full, "the log was raised, not drained: {}", m.hso_len());
        assert_eq!(v.hso_fired, m.hso_len(), "nothing trimmed yet: the fired count is the log's");
        // A small limit: trimmed, never full, and the decode goes on.
        m.load(Rom::from_path(path).unwrap()).unwrap();
        m.cpu_mut().unwrap().bus.periph.hso_log_limit = 20_000;
        m.set_inputs(|i| i.sti_grounded = true);
        run_sliced(&mut m, 30.0, slice);
        let v = m.periph_view().unwrap();
        assert!(m.hso_len() < 20_000 && !v.hso_log_full, "{}", m.hso_len());
        assert!(v.hso_fired > 20_000, "the State's count is every command: {}", v.hso_fired);
        assert_eq!(m.sto_log_full_at(), None);
        assert_eq!(fast(&mut m), seven);
    }

    /// A long session before grounding STI: the core's LSO log alone would fill after about
    /// 80 s and lose the codes; the UI keeps only STO edges, so they still decode.
    #[test]
    fn a9l_koeo_after_a_long_key_on() {
        use eec_emu::sto::PulseClass;
        let Some(mut m) = a9l() else { return };
        let slice = 800_000;
        run_sliced(&mut m, 3.0, slice);
        m.key_cycle().unwrap();
        run_sliced(&mut m, 120.0, slice);
        m.set_inputs(|i| i.sti_grounded = true);
        run_sliced(&mut m, 57.0, slice);
        assert_eq!(m.sto_log_full_at(), None);
        assert!(m.cpu().unwrap().bus.periph.lso_log.is_empty(), "core log drained after each run");
        let blocks = m.sto_blocks().to_vec();
        assert_eq!(codes(&blocks, PulseClass::Fast), vec![vec![11, 10, 11]]);
        assert_eq!(codes(&blocks, PulseClass::Slow), vec![vec![11, 11, 10, 11, 11]]);
    }

    /// controller.md test 19: an engine command applies through the shared apply point and logs
    /// one entry with its time and origin; a refused one changes and logs nothing; one that
    /// names no control is not logged; and without the engine it is refused.
    #[test]
    fn engine_commands_apply_and_log() {
        use eec_emu::session::{EngineSettings, Value};
        let Some(mut m) = a9l() else { return };
        let throttle = |p: f64| EngineSettings { throttle: Some(p), ..EngineSettings::default() };
        assert!(m.engine_command(throttle(10.0), Origin::Ui).unwrap_err().contains("not the engine"));
        m.set_inputs(|i| i.plant = Plant::Engine);
        m.engine_command(EngineSettings::default(), Origin::Ui).unwrap();
        assert!(m.log.is_empty(), "nothing to change, nothing logged");
        m.run(DEFAULT_STATES_PER_SECOND / 4, u64::MAX, || false);
        m.engine_command(throttle(25.0), Origin::Ui).unwrap();
        assert_eq!(m.engine().unwrap().ctl.throttle, 0.25);
        assert_eq!(m.log.len(), 1);
        let c = &m.log[0];
        // A run stops on an instruction boundary, a few states past the quarter second.
        assert!(c.origin == Origin::Ui && (c.t_s - 0.25).abs() < 1e-4, "{c:?}");
        assert_eq!(c.cmd.get("cmd"), Some(&Value::Str("engine".into())));
        assert_eq!(c.cmd.get("throttle"), Some(&Value::Num(25.0)));
        // Refused: out of range, the engine and the log unchanged.
        let e = m.engine_command(EngineSettings { throttle: Some(30.0), gear: Some(7), ..EngineSettings::default() }, Origin::Ui).unwrap_err();
        assert!(e.contains("gear must be"), "{e}");
        assert_eq!((m.engine().unwrap().ctl.throttle, m.log.len()), (0.25, 1));
        // A reset keeps the log's clock running; loading a ROM starts a new log.
        m.reset().unwrap();
        m.run(DEFAULT_STATES_PER_SECOND / 4, u64::MAX, || false);
        m.engine_command(throttle(5.0), Origin::Ui).unwrap();
        assert!((m.log[1].t_s - 0.5).abs() < 1e-4, "{:?}", m.log);
        m.load(spin_rom()).unwrap();
        assert!(m.log.is_empty() && !m.log_truncated);
    }

    /// controller.md test 19: 50 pad throttle commands within 100 ms keep one entry, the last;
    /// a different control, a UI command or a gap past the window starts a new one; the log is
    /// capped.
    #[test]
    fn pad_commands_coalesce_and_the_log_is_capped() {
        use eec_emu::session::{EngineSettings, Value};
        let Some(mut m) = a9l() else { return };
        m.set_inputs(|i| i.plant = Plant::Engine);
        let throttle = |p: f64| EngineSettings { throttle: Some(p), ..EngineSettings::default() };
        // One pad command per 2 ms of emulated time: 50 of them span 98 ms.
        let step = DEFAULT_STATES_PER_SECOND / 500;
        for i in 0..50 {
            m.engine_command(throttle(i as f64), Origin::Pad).unwrap();
            m.run(step, u64::MAX, || false);
        }
        assert_eq!(m.log.len(), 1, "{:?}", m.log);
        assert_eq!(m.log[0].cmd.get("throttle"), Some(&Value::Num(49.0)), "the last value is kept");
        assert_eq!(m.engine().unwrap().ctl.throttle, 0.49);
        // Past the window from the first: a new entry.
        m.run(step * 10, u64::MAX, || false);
        m.engine_command(throttle(60.0), Origin::Pad).unwrap();
        assert_eq!(m.log.len(), 2);
        // Another control, or the same one from the window, is its own entry.
        m.engine_command(EngineSettings { brake: Some(10.0), ..EngineSettings::default() }, Origin::Pad).unwrap();
        m.engine_command(throttle(61.0), Origin::Ui).unwrap();
        m.engine_command(throttle(62.0), Origin::Pad).unwrap();
        assert_eq!(m.log.len(), 5, "{:?}", m.log);
        // The cap: further commands still apply but are not recorded.
        let filler = m.log[0].clone();
        m.log.resize(MAX_LOG, filler);
        m.engine_command(throttle(70.0), Origin::Ui).unwrap();
        assert_eq!((m.log.len(), m.log_truncated), (MAX_LOG, true));
        assert_eq!(m.engine().unwrap().ctl.throttle, 0.7);
    }

    /// The engine through the UI path: start it, run in tick slices, and check the module sees
    /// it; then switch clicks and the PIP slider must not disturb the pins the engine drives.
    #[test]
    fn engine_plant_runs_and_owns_its_pins() {
        use eec_emu::engine::{DashboardReadings, EngineMode};
        let Some(mut m) = a9l() else { return };
        m.set_inputs(|i| i.plant = Plant::Engine);
        assert_eq!(m.plant(), Plant::Engine);
        let profile = crate::test_library::gufb().profile.engine.as_ref().unwrap();
        assert_eq!(m.owned_hsi(), profile.driven_hsi);
        let e = m.engine_mut().unwrap();
        e.set_temperature(85.0);
        e.ctl.hold_rpm = true;
        e.set_mode(EngineMode::Crank);
        run_sliced(&mut m, 4.0, 800_000);
        assert_eq!(m.engine().unwrap().mode(), EngineMode::Run);
        // Clicks on PIP / IDM switches and the PIP slider change nothing the engine drives.
        m.set_inputs(|i| {
            i.pins[0] = false;
            i.pins[7] = false;
            i.pip_rpm = 3000.0;
        });
        assert_eq!(m.cpu().unwrap().bus.periph.hsi_square_wave(0), 0);
        run_sliced(&mut m, 3.0, 800_000);
        let r = DashboardReadings::read_with(crate::test_library::gufb().profile.dashboard.as_ref().unwrap(), None, m.cpu().unwrap());
        assert!((r.rpm - 700.0).abs() < 5.0 && r.synced, "{r:?}");
        // A key cycle stops the engine with the power; temperatures are kept.
        m.key_cycle().unwrap();
        let e = m.engine().unwrap();
        assert_eq!((e.mode(), e.state.rpm), (EngineMode::Off, 0.0));
        assert!(e.state.ect_c > 80.0);
        // Back to the bench: the engine's PIP stops.
        m.set_inputs(|i| i.plant = Plant::Bench);
        let p = &m.cpu().unwrap().bus.periph;
        assert_eq!(p.hsi_scheduled(), 0);
        assert_eq!(p.hsi_square_wave(profile.vss_hsi), 0);
        assert!(m.engine().is_none());
    }

    /// One run of at most `slice` states towards the routine's next grid point, then its poll
    /// if the point is reached, as the Routines tab does ([`RoutineClock`]).
    fn routine_step(m: &mut Machine, run: &mut eec_emu::routine::RoutineRun, clock: &mut RoutineClock, slice: u64) {
        let now = m.cpu().unwrap().bus.periph.states;
        let out = m.run(clock.slice(now, slice), u64::MAX, || false);
        assert_eq!(out.stop, None);
        if let Some(point) = clock.due(m.cpu().unwrap().bus.periph.states) {
            m.routine_now = Some(point);
            run.poll(m);
        }
    }

    /// Runs a built-in routine with the machine as its host, polled on its 20 ms grid as the
    /// Routines tab does.
    fn run_routine(m: &mut Machine, file: &str) -> eec_emu::routine::RoutineRun {
        use eec_emu::routine::{self, BUILTIN, RoutineRun};
        let text = BUILTIN.iter().find(|(f, _)| *f == file).unwrap().1;
        let mut run = RoutineRun::new(routine::parse(text).unwrap());
        let mut clock = RoutineClock::default();
        m.routine_now = clock.due(m.cpu().unwrap().bus.periph.states);
        run.poll(m);
        for _ in 0..(600 * 50) {
            if !run.is_running() {
                break;
            }
            routine_step(m, &mut run, &mut clock, routine_poll_states(DEFAULT_STATES_PER_SECOND));
        }
        for l in &run.log {
            eprintln!("{file} {:7.2}s L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
        }
        run
    }

    /// Routines through the UI's machine: KOEO on the bench (STI through the switch's input, a
    /// key cycle, codes from the harvested STO edges), then the stall routine on the engine,
    /// which the Routines tab switches to.
    #[test]
    fn a9l_routines_run_with_the_machine_as_host() {
        use eec_emu::routine::RunStatus;
        let Some(mut m) = a9l() else { return };
        let run = run_routine(&mut m, "koeo.routine");
        assert_eq!((run.status.clone(), run.failed), (RunStatus::Finished, 0));
        assert!(!m.inputs().sti_grounded, "the routine opened STI again");
        // Without the engine a driving routine stops at once and says why.
        let run = run_routine(&mut m, "stall.routine");
        assert!(matches!(run.status, RunStatus::Aborted(_)), "{:?}", run.status);
        m.set_inputs(|i| i.plant = Plant::Engine);
        let run = run_routine(&mut m, "stall.routine");
        assert_eq!((run.status, run.failed), (RunStatus::Finished, 0));
    }

    /// KOEO with the engine plant at its defaults (stopped, 20 °C): it must pass as on the bench.
    #[test]
    fn a9l_koeo_with_the_engine_plant_stopped() {
        use eec_emu::sto::PulseClass;
        let Some(mut m) = a9l() else { return };
        m.set_inputs(|i| i.plant = Plant::Engine);
        run_sliced(&mut m, 3.0, 800_000);
        m.key_cycle().unwrap();
        m.set_inputs(|i| i.sti_grounded = true);
        run_sliced(&mut m, 57.0, 800_000);
        let blocks = m.sto_blocks().to_vec();
        assert_eq!(codes(&blocks, PulseClass::Fast), vec![vec![11, 10, 11]], "{blocks:?}");
        assert_eq!(codes(&blocks, PulseClass::Slow), vec![vec![11, 11, 10, 11, 11]]);
    }

    #[test]
    fn a9l_koeo_without_the_bench_reports_output_faults() {
        // Bench off: OCC and the fuel-pump monitor no longer follow the outputs.
        let Some(mut m) = a9l() else { return };
        run_sliced(&mut m, 3.0, 800_000);
        m.key_cycle().unwrap();
        m.set_inputs(|i| {
            i.plant = Plant::None;
            i.sti_grounded = true;
        });
        assert_eq!(m.owned_ad(), 0);
        run_sliced(&mut m, 20.0, 800_000);
        let blocks = m.sto_blocks().to_vec();
        let fast = codes(&blocks, eec_emu::sto::PulseClass::Fast);
        assert_eq!(fast.len(), 1);
        assert_ne!(fast[0], vec![11, 10, 11], "missing bench loads must show up as codes");
    }

    #[test]
    fn reapplying_inputs_leaves_generators_and_their_pins_alone() {
        let Some(mut m) = a9l() else { return };
        let bench = crate::test_library::gufb().profile.bench.as_ref().unwrap();
        let bp = bench.bp_hsi;
        assert_eq!(m.generator_pins(), 1 << bp);
        m.run(100_000, u64::MAX, || false);
        let p = &m.cpu().unwrap().bus.periph;
        let (level, captures) = (p.hsi_pins() >> bp & 1, p.hsi_captures);
        // A switch for the BP pin, and repeated applies, must not touch the generator's pin.
        m.set_inputs(|i| i.pins[bp as usize] = level == 0);
        m.set_inputs(|_| {});
        let p = &m.cpu().unwrap().bus.periph;
        assert_eq!(p.hsi_pins() >> bp & 1, level);
        assert_eq!(p.hsi_captures, captures, "no extra edges");
        assert_eq!(p.hsi_square_wave(bp), bench.bp_half_period_states);
        // Grounding STI reaches the pin.
        m.set_inputs(|i| i.sti_grounded = true);
        assert_eq!(m.cpu().unwrap().bus.periph.hsi_pins() & 0x08, 0);
    }

    /// The PIP control's generator runs in Manual only: a rate left set stops driving HSI0 on
    /// the bench (where no PIP control is shown) and comes back with Manual.
    #[test]
    fn the_pip_generator_runs_in_manual_only() {
        let mut m = a9l().expect("the A9L ROM is in the repository");
        m.set_inputs(|i| {
            i.plant = Plant::None;
            i.pip_rpm = 1500.0;
        });
        let wave = |m: &Machine| m.cpu().unwrap().bus.periph.hsi_square_wave(0);
        assert!(wave(&m) > 0 && m.pip_generated() && m.generator_pins() & 1 == 1);
        assert_eq!(m.hsi_driver(0), None, "the user's own PIP control drives it");
        m.set_inputs(|i| i.plant = Plant::Bench);
        assert!(m.bench_active());
        assert_eq!(wave(&m), 0, "no PIP on the bench");
        assert!(!m.pip_generated() && m.generator_pins() & 1 == 0);
        assert_eq!(m.inputs().pip_rpm, 1500.0, "the control keeps the user's value");
        m.set_inputs(|i| i.plant = Plant::None);
        assert!(wave(&m) > 0, "back in Manual the generator runs again");
    }

    #[test]
    fn inputs_survive_reset_and_pip_follows_rpm() {
        let mut m = machine(spin_rom());
        m.break_on.watchdog = false;
        m.set_inputs(|i| {
            i.sti_grounded = true;
            i.pip_rpm = 1500.0;
        });
        // GENERIC labels: no bench, no KAM.
        assert!(!m.bench_active());
        assert!(m.key_cycle().is_err());
        m.reset().unwrap();
        let p = &m.cpu().unwrap().bus.periph;
        assert_eq!(p.hsi_pins() & 0x08, 0, "STI still grounded after reset");
        // 1500 RPM, 4 PIPs per rev: 100 PIP/s, half period 5 ms = 25,000 states.
        assert_eq!(p.hsi_square_wave(0), 25_000);
        m.set_inputs(|i| i.pip_rpm = 0.0);
        assert_eq!(m.cpu().unwrap().bus.periph.hsi_square_wave(0), 0);
        assert_eq!(pip_half_period(0.5), 0);
    }

    #[test]
    fn ad_result_decodes_from_sfrs() {
        // Drive the A/D directly through the bus rather than with a program.
        let mut m = machine(spin_rom());
        m.set_ad(5, 0x2AB);
        let cpu = m.cpu_mut().unwrap();
        cpu.bus.write8(0x04, 0x05); // start a conversion on channel 5
        cpu.bus.periph.tick(eec_emu::periph::AD_STATES);
        let v = m.periph_view().unwrap();
        assert_eq!(v.ad_channel, 5);
        assert_eq!(v.ad_result, 0x2AB);
    }

    /// P6 (UI half, on loaded images): an image with no verified ledger has every profile-gated
    /// control disabled with its capability's tooltip (GUF1's A9P, related A9L2, and the spin
    /// ROM), and an EEC-V image, whose identity verdict is not ok, with "Unknown strategy". The
    /// plants, key cycle, STI, codes, readings and routine Run all follow the gate.
    #[test]
    fn no_ledger_disables_every_gated_control() {
        use crate::gates::{tooltip, Control, UNKNOWN_STRATEGY};
        let corpus = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations"));
        if !corpus.is_dir() {
            return;
        }
        let read = |rel: &str| std::fs::read(corpus.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        let images = [
            ("A9P", Rom::from_bytes(None, read("d444a58c/roms/A9P.BIN")), true),
            ("A9L2", Rom::from_bytes(None, read("e449c592/roms/A9L2_220405.bin")), true),
            ("spin", spin_rom(), false),
            ("XDT2", Rom::from_bytes(None, read("CQAB1/roms/XDT2.BIN")), false),
        ];
        let koeo = eec_emu::routine::parse("sti ground\nwait 1\nexpect codes 11\nsti open\n").unwrap();
        let drive = eec_emu::routine::parse("start\nwait 1\n").unwrap();
        let cycle = eec_emu::routine::parse("key cycle\n").unwrap();
        for (name, rom, verdict_ok) in images {
            let mut m = Machine::default();
            m.load(rom).unwrap_or_else(|e| panic!("{name}: {e}"));
            m.break_on.watchdog = false;
            m.break_on.illegal = false;
            assert!(m.ledger.is_none(), "{name}");
            assert_eq!(m.verdict_ok, verdict_ok, "{name}");
            for c in Control::ALL {
                let want = if verdict_ok { tooltip(c.capability()) } else { UNKNOWN_STRATEGY };
                assert_eq!(m.gate(c), Err(want), "{name} {c:?}");
            }
            for p in [Plant::Bench, Plant::Engine] {
                m.set_inputs(|i| i.plant = p);
                assert_eq!(m.plant(), Plant::None, "{name} {p:?}");
                assert!(m.engine().is_none() && !m.bench_active(), "{name} {p:?}");
            }
            assert!(m.key_cycle().is_err(), "{name}");
            assert!(m.key_command(KeyCommand { position: KeyPosition::Off, release: Release::None }, Origin::Ui).is_err(), "{name}");
            assert_eq!(m.sti_pin(), None, "{name}");
            RoutineHost::set_sti(&mut m, true);
            assert!(!m.inputs().sti_grounded, "{name}: a routine's sti step does nothing");
            m.run(u64::MAX, 20_000, || false);
            assert!(m.readings().is_none() && m.mil_bit().is_none() && m.sto_blocks().is_empty(), "{name}");
            for r in [&koeo, &drive, &cycle] {
                assert!(m.routine_gate(r).is_err(), "{name}: {r:?}");
            }
            assert_eq!(m.labels.name, "generic", "{name}");
        }
        // And on the verified A9L every gate is open.
        let Some(m) = a9l() else { return };
        for c in Control::ALL {
            assert_eq!(m.gate(c), Ok(()), "A9L {c:?}");
        }
        assert_eq!(m.sti_pin(), Some(3));
        assert_eq!(m.mil_bit(), Some(5));
        assert!(m.routine_gate(&koeo).is_ok() && m.routine_gate(&drive).is_ok() && m.routine_gate(&cycle).is_ok());
    }

    /// P5 (UI half): the A9L image under a registry whose GUFB lacks one capability (and
    /// `engine` with `bench` or `dashboard`, which it needs). Exactly the controls of the removed
    /// capabilities are refused with their tooltip, and the plants, key cycle, STI, codes lamp,
    /// readings, blend line and routine Run follow.
    #[test]
    fn each_capability_gates_exactly_its_controls() {
        use crate::gates::{tooltip, Control};
        use eec_emu::ledger::Capability;
        let (gufb_text, gufb_sig) = crate::test_library::gufb_files();
        let Some(full) = a9l() else { return };
        let image = full.rom().unwrap().image.clone();
        let spark_base = full.ledger.unwrap().table("spark_base").unwrap().def.addr;
        let list = "\"definition\", \"cal\", \"labels\", \"key_cycle\", \"self_test\", \"dashboard\", \"bench\", \"engine\", \"phase\"";
        let koeo = eec_emu::routine::parse("sti ground\nwait 1\nexpect codes 11\nsti open\n").unwrap();
        let drive = eec_emu::routine::parse("start\nwait 1\n").unwrap();
        let cycle = eec_emu::routine::parse("key cycle\n").unwrap();
        for cap in [Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine] {
            let mut gone = vec![cap];
            if matches!(cap, Capability::Bench | Capability::Dashboard) {
                gone.push(Capability::Engine);
            }
            let mut caps = list.to_string();
            for c in &gone {
                caps = caps.replace(&format!(", \"{}\"", c.name()), "");
            }
            let text = gufb_text.replacen(list, &caps, 1);
            assert_ne!(text, gufb_text, "{cap}");
            let l = StrategyLedger::parse(&text, "research/09-calibrations/GUFB/ledger.toml", &gufb_sig).unwrap_or_else(|r| panic!("{cap}: {r}"));
            let mut m = Machine::with_registry(Registry::from_ledgers(vec![l]));
            m.set_inputs(|i| i.plant = Plant::Engine);
            m.load(Rom::from_bytes(None, image.clone())).unwrap();
            assert!(m.ledger.is_some(), "{cap}");
            let on = |c: Capability| !gone.contains(&c);
            for c in Control::ALL {
                let want = if on(c.capability()) { Ok(()) } else { Err(tooltip(c.capability())) };
                assert_eq!(m.gate(c), want, "{cap} {c:?}");
            }
            let tag = |ok: bool| if ok { "on" } else { "off" };
            let got = [
                tag(m.plant() == Plant::Engine),
                tag({
                    let mut b = Machine::with_registry(m.registry);
                    b.set_inputs(|i| i.plant = Plant::Bench);
                    b.load(Rom::from_bytes(None, image.clone())).unwrap();
                    b.bench_active()
                }),
                tag(m.can_key_cycle()),
                tag(m.sti_pin().is_some()),
                tag(m.mil_bit().is_some()),
                tag(m.readings().is_some()),
                tag(m.blend_line(spark_base).is_some()),
                tag(m.routine_gate(&koeo).is_ok()),
                tag(m.routine_gate(&drive).is_ok()),
                tag(m.routine_gate(&cycle).is_ok()),
            ];
            let want = [
                tag(on(Capability::Engine)),
                tag(on(Capability::Bench)),
                tag(on(Capability::KeyCycle)),
                tag(on(Capability::SelfTest)),
                tag(on(Capability::SelfTest)),
                tag(on(Capability::Dashboard)),
                tag(on(Capability::Dashboard)),
                tag(on(Capability::SelfTest)),
                tag(on(Capability::Engine)),
                tag(on(Capability::KeyCycle)),
            ];
            assert_eq!(got, want, "{cap}: engine plant, bench plant, key cycle, STI, lamp, readings, blend line, Run KOEO, Run drive, Run key cycle");
            assert_eq!(m.key_cycle().is_ok(), on(Capability::KeyCycle), "{cap}");
            // The key switch: Off powers the module off only with the key-cycle profile.
            let off = m.key_command(KeyCommand { position: KeyPosition::Off, release: Release::None }, Origin::Ui);
            assert_eq!(off.is_ok(), on(Capability::KeyCycle), "{cap}: {off:?}");
            assert_eq!(m.power.module_on(), !on(Capability::KeyCycle), "{cap}");
        }
    }

    /// STI grounded on A9L does not stay grounded after loading an image with no self-test
    /// profile, whose STI switch is disabled and could not open it again.
    #[test]
    fn a_grounded_sti_does_not_carry_over_to_a_strategy_without_one() {
        let Some(mut m) = a9l() else { return };
        m.set_inputs(|i| i.sti_grounded = true);
        assert_eq!(m.cpu().unwrap().bus.periph.hsi_pins() & 0x08, 0);
        m.load(spin_rom()).unwrap();
        assert!(!m.inputs().sti_grounded);
        assert_eq!(m.cpu().unwrap().bus.periph.hsi_pins() & 0x08, 0x08, "HSI3 is high again");
    }

    fn key(position: KeyPosition, release: Release) -> KeyCommand {
        KeyCommand { position, release }
    }

    /// The A9L image with Engine as the vehicle from the start (no bench presets in the A/D
    /// values), as a session that loads it and sends `plant engine` has it.
    pub(crate) fn a9l_engine() -> Option<Machine> {
        let rom = a9l()?.into_rom()?;
        let mut m = crate::test_library::machine();
        m.set_inputs(|i| i.plant = Plant::Engine);
        m.load(rom).expect("A9L loads");
        assert_eq!(m.plant(), Plant::Engine);
        Some(m)
    }

    fn states(m: &Machine) -> u64 {
        m.cpu().unwrap().states
    }

    /// Key cycle is enabled only while the key gives VPWR: with the key Off or Acc its button,
    /// menu item and Cmd-K are disabled with the reason, as `power::key_cycle` refuses it.
    #[test]
    fn key_cycle_needs_the_key_on() {
        let Some(mut m) = a9l_engine() else { return };
        assert!(m.enabled(Command::KeyCycle), "the key On");
        for pos in [KeyPosition::Off, KeyPosition::Acc] {
            m.key_command(key(pos, Release::None), Origin::Ui).unwrap();
            assert!(!m.enabled(Command::KeyCycle), "{pos:?}");
            assert_eq!(m.key_cycle_gate(), Err(power::IGNITION_OFF), "{pos:?}");
            assert_eq!(m.key_cycle().unwrap_err(), power::IGNITION_OFF, "{pos:?}");
        }
        m.key_command(key(KeyPosition::On, Release::None), Origin::Ui).unwrap();
        assert!(m.enabled(Command::KeyCycle) && m.key_cycle_gate().is_ok(), "the key On again");
    }

    /// T22: the key's power edges leave `generation` alone (build plan D23), whether the key
    /// command or a routine turns it: Off, then START held (one power-on edge), then On (none).
    /// The legacy key cycle still bumps it, and is refused while the key is Off.
    #[test]
    fn key_power_edges_keep_the_generation() {
        let Some(mut m) = a9l_engine() else { return };
        m.run(DEFAULT_STATES_PER_SECOND / 2, u64::MAX, || false);
        let (g, cycles) = (m.generation, m.power.power_cycles());
        m.key_command(key(KeyPosition::Off, Release::None), Origin::Ui).unwrap();
        assert!(!m.power.module_on());
        assert!(m.readings().is_none(), "no readings while unpowered");
        assert_eq!(m.key_cycle().unwrap_err(), "Ignition off", "a key cycle from Off has no meaning");
        assert!(!m.power.module_on(), "the refused key cycle changed nothing");
        m.run(DEFAULT_STATES_PER_SECOND / 4, u64::MAX, || false);
        m.key_command(key(KeyPosition::Start, Release::Held), Origin::Ui).unwrap();
        assert!(m.power.module_on() && m.power.key() == KeyPosition::Start);
        assert_eq!(m.engine().unwrap().mode(), eec_emu::engine::EngineMode::Crank, "the starter turns");
        assert_eq!(m.power.power_cycles(), cycles + 1, "one power-on edge");
        m.run(DEFAULT_STATES_PER_SECOND / 10, u64::MAX, || false);
        m.key_command(key(KeyPosition::On, Release::None), Origin::Ui).unwrap();
        assert_eq!(m.power.power_cycles(), cycles + 1, "On from Start is no edge");
        assert_eq!(m.generation, g, "power edges do not bump the generation");
        // Through the routine host: the same edges, unlogged (build plan D22).
        let logged = m.log.len();
        RoutineHost::set_key(&mut m, KeyPosition::Acc, Release::None).unwrap();
        m.run(DEFAULT_STATES_PER_SECOND / 10, u64::MAX, || false);
        RoutineHost::set_key(&mut m, KeyPosition::On, Release::None).unwrap();
        assert_eq!((m.power.power_cycles(), m.generation, m.log.len()), (cycles + 2, g, logged));
        // The legacy key cycle keeps its bump.
        m.key_cycle().unwrap();
        assert_eq!((m.power.power_cycles(), m.generation), (cycles + 3, g + 1));
    }

    /// T22: while unpowered nothing executes, but time passes: a frame's state budget is spent in
    /// unpowered slots (a breakpoint at PC does not fire), the clock poll still ends a frame with
    /// no state budget, and a routine's clock advances. A step, and any instruction-bounded run,
    /// returns at once with `StopReason::Unpowered`.
    #[test]
    fn unpowered_time_passes_and_steps_return_at_once() {
        use eec_emu::routine::{self, RunStatus, RoutineRun};
        let Some(mut m) = a9l_engine() else { return };
        m.run(DEFAULT_STATES_PER_SECOND / 10, u64::MAX, || false);
        m.key_command(key(KeyPosition::Off, Release::None), Origin::Ui).unwrap();
        let ran = m.cpu().unwrap().stats.instructions;
        let (s0, t0) = (states(&m), m.run_states);
        let out = m.step();
        assert_eq!(out, RunOutcome { instructions: 0, states: 0, stop: Some(StopReason::Unpowered) });
        let out = m.run(u64::MAX, 100, || false);
        assert_eq!(out, RunOutcome { instructions: 0, states: 0, stop: Some(StopReason::Unpowered) });
        m.breakpoints.toggle(m.cpu().unwrap().pc);
        m.begin_run();
        let out = m.run(1000, u64::MAX, || false);
        assert_eq!((out.instructions, out.stop), (0, None));
        assert!(out.states >= 1000 && out.states < 1000 + power::UNPOWERED_QUANTUM as u64, "{out:?}");
        let mut polls = 0;
        let out = m.run(u64::MAX, u64::MAX, || {
            polls += 1;
            polls == 3
        });
        assert_eq!((out.instructions, out.states), (0, 3 * CHECK_EVERY as u64 * power::UNPOWERED_QUANTUM as u64));
        assert_eq!(states(&m) - s0, m.run_states - t0, "the log's clock counts unpowered time");
        // A routine's wait ends on the unpowered clock.
        let mut run = RoutineRun::new(routine::parse("wait 0.5\nlog done\n").unwrap());
        run.poll(&mut m);
        for _ in 0..100 {
            if !run.is_running() {
                break;
            }
            m.run(100_000, u64::MAX, || false);
            run.poll(&mut m);
        }
        assert_eq!(run.status, RunStatus::Finished, "{:?}", run.log);
        assert_eq!(m.cpu().unwrap().stats.instructions, ran, "nothing executed");
        assert!(!m.power.module_on());
    }

    /// T27: key commands apply through the one apply point and log the session's non-blocking
    /// `key` command with their time; they are never coalesced (a pad press and release 50 ms
    /// apart, and a pad Off and On with no time between, are two entries each); a refused one
    /// changes and logs nothing.
    #[test]
    fn key_commands_apply_and_log() {
        use eec_emu::session::Value;
        let Some(mut m) = a9l_engine() else { return };
        m.run(DEFAULT_STATES_PER_SECOND / 4, u64::MAX, || false);
        let e = m.key_command(key(KeyPosition::Start, Release::None), Origin::Ui).unwrap_err();
        assert_eq!(e, power::START_NEEDS_RELEASE);
        assert!(m.log.is_empty() && m.power.key() == KeyPosition::On);
        m.key_command(key(KeyPosition::Off, Release::None), Origin::Ui).unwrap();
        assert_eq!(m.log.len(), 1);
        let c = &m.log[0];
        assert!(c.origin == Origin::Ui && (c.t_s - 0.25).abs() < 1e-4, "{c:?}");
        assert_eq!(c.cmd, SessionCommand::Key { position: KeyPosition::Off, hold_s: None, hold: false, release: false, until: false, max_s: None }.to_value());
        assert_eq!(c.cmd.get("cmd"), Some(&Value::Str("key".into())));
        // A pad Off and On with no time between: two entries, not one.
        m.key_command(key(KeyPosition::On, Release::None), Origin::Pad).unwrap();
        m.key_command(key(KeyPosition::Off, Release::None), Origin::Pad).unwrap();
        m.key_command(key(KeyPosition::On, Release::None), Origin::Pad).unwrap();
        assert_eq!(m.log.len(), 4, "{:?}", m.log);
        // A pad press and release 50 ms apart.
        m.key_command(key(KeyPosition::Start, Release::Held), Origin::Pad).unwrap();
        m.run(DEFAULT_STATES_PER_SECOND / 20, u64::MAX, || false);
        m.key_command(key(KeyPosition::On, Release::None), Origin::Pad).unwrap();
        assert_eq!(m.log.len(), 6, "{:?}", m.log);
        assert_eq!(m.log[4].cmd.get("hold"), Some(&Value::Bool(true)));
        assert!((m.log[5].t_s - m.log[4].t_s - 0.05).abs() < 1e-4, "{:?}", m.log);
        // The other releases, as the session's fields: max_s only when it is not the default.
        m.key_command(key(KeyPosition::Start, Release::For(0.3)), Origin::Ui).unwrap();
        m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
        m.key_command(key(KeyPosition::Start, Release::Running { max_s: 4.0 }), Origin::Ui).unwrap();
        let tail: Vec<&session::Value> = m.log[6..].iter().map(|c| &c.cmd).collect();
        let start = |hold_s, release, max_s| SessionCommand::Key { position: KeyPosition::Start, hold_s, hold: false, release, until: false, max_s }.to_value();
        assert_eq!(tail, [&start(Some(0.3), false, None), &start(None, true, None), &start(None, true, Some(4.0))]);
        // The engine command refuses to crank with the ignition off.
        m.key_command(key(KeyPosition::Acc, Release::None), Origin::Ui).unwrap();
        let crank = EngineSettings { mode: Some(eec_emu::engine::EngineMode::Crank), ..EngineSettings::default() };
        assert_eq!(m.engine_command(crank, Origin::Ui).unwrap_err(), "Ignition off");
        assert_eq!(m.log.len(), 10);
    }

    /// The emulated seconds of `d` states, as an exporter writes a log's time differences: plain
    /// `d / 5e6`. The session rounds a run's length to the nearest state, so the run is exactly
    /// `d` states however the division rounds in binary.
    fn seconds_for(d: u64) -> f64 {
        d as f64 / DEFAULT_STATES_PER_SECOND as f64
    }

    /// The session command a logged key entry is (the inverse of the log's form, checked).
    fn replayed_key(v: &session::Value) -> SessionCommand {
        use eec_emu::session::Value;
        assert_eq!(v.get("cmd"), Some(&Value::Str("key".into())), "{v:?}");
        let c = SessionCommand::Key {
            position: KeyPosition::parse(v.get("position").and_then(Value::as_str).unwrap()).unwrap(),
            hold_s: v.get("hold_s").and_then(Value::as_f64),
            hold: v.get("hold").and_then(Value::as_bool).unwrap_or(false),
            release: v.get("release").is_some(),
            until: v.get("until").is_some(),
            max_s: v.get("max_s").and_then(Value::as_f64),
        };
        assert_eq!(&c.to_value(), v);
        c
    }

    /// T34: a UI key log, the machine run in uneven frame slices between its entries, exported
    /// with `run {seconds}` between entries and replayed through the session, gives the same
    /// machine: the same states, phase history, PC and RAM. Exact: the log stamps the states the
    /// UI applied each command at, and the session's runs end on their anchored nominal ends
    /// (build plan D28), which are those states.
    #[test]
    fn ui_key_log_replays_through_the_session() {
        use eec_emu::session::{PlantKind, RunLength, Session};
        let Some(mut m) = a9l_engine() else { return };
        let image = m.rom().unwrap().image.clone();
        let mut slice = 0u64;
        let mut run_for = |m: &mut Machine, secs: f64| {
            let end = states(m) + (secs * DEFAULT_STATES_PER_SECOND as f64) as u64;
            while states(m) < end {
                // Frame-like slices of uneven lengths.
                slice = (slice * 7 + 123_457) % 900_001 + 1;
                let out = m.run(slice.min(end - states(m)), u64::MAX, || false);
                assert_eq!(out.stop, None);
            }
        };
        run_for(&mut m, 0.5);
        m.key_command(key(KeyPosition::Off, Release::None), Origin::Ui).unwrap();
        run_for(&mut m, 0.7);
        m.key_command(key(KeyPosition::On, Release::None), Origin::Ui).unwrap();
        run_for(&mut m, 1.3);
        m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
        run_for(&mut m, 2.5);
        m.key_command(key(KeyPosition::Start, Release::Held), Origin::Pad).unwrap();
        run_for(&mut m, 0.05);
        m.key_command(key(KeyPosition::On, Release::None), Origin::Pad).unwrap();
        run_for(&mut m, 1.0);
        m.key_command(key(KeyPosition::Acc, Release::None), Origin::Ui).unwrap();
        run_for(&mut m, 0.3);
        m.key_command(key(KeyPosition::On, Release::None), Origin::Ui).unwrap();
        m.key_command(key(KeyPosition::Start, Release::For(0.4)), Origin::Ui).unwrap();
        run_for(&mut m, 2.0);
        assert_eq!(m.log.len(), 8);

        // The export: `run {seconds}` up to each entry's state, then the entry.
        let mut s = Session::with_registry(crate::test_library::library());
        s.execute(SessionCommand::Load { path: "A9L.bin".into(), image }).unwrap();
        s.execute(SessionCommand::Plant(PlantKind::Engine)).unwrap();
        let mut at = 0u64;
        let mut to = |s: &mut Session, state: u64| {
            if state > at {
                s.execute(SessionCommand::Run(RunLength::Seconds(seconds_for(state - at)))).unwrap();
                assert_eq!(s.cpu().unwrap().states, state, "the session reached the state the UI was at");
                at = state;
            }
        };
        for c in &m.log {
            to(&mut s, (c.t_s * DEFAULT_STATES_PER_SECOND as f64).round() as u64);
            s.execute(replayed_key(&c.cmd)).unwrap();
        }
        to(&mut s, states(&m));

        let (sc, mc) = (s.cpu().unwrap(), m.cpu().unwrap());
        assert_eq!((sc.states, sc.pc, sc.stats.instructions), (mc.states, mc.pc, mc.stats.instructions));
        let ram = |c: &Cpu| c.bus.mem[..c.bus.rom_start as usize].to_vec();
        assert!(ram(sc) == ram(mc), "RAM identical");
        let history = RoutineHost::phase_history(&m);
        assert_eq!(RoutineHost::phase_history(&s), history);
        assert!(history.iter().any(|h| h.1 == StartPhase::Unpowered) && history.iter().any(|h| h.1 == StartPhase::Crank), "{history:?}");
        assert_eq!(s.power().unwrap().events(), m.power.events());
    }

    /// T35: a brown-out during a routine's crank (a test-only threshold of 11 V on a cold engine,
    /// as power's T19) powers the module off and on again inside the machine's runs without
    /// bumping `generation`, so the Routines tab, which cancels a routine on a bump it did not
    /// make, lets the routine run to its end.
    #[test]
    fn brownout_during_a_routine_crank_does_not_cancel_it() {
        use eec_emu::power::{OffCause, PowerEvent};
        use eec_emu::routine::{self, RunStatus, RoutineRun};
        let Some(mut m) = a9l_engine() else { return };
        m.power.set_brownout_v(11.0);
        let e = m.engine_mut().unwrap();
        e.set_temperature(-7.0);
        e.ctl.ambient_c = -7.0;
        let g = m.generation;
        let mut run = RoutineRun::new(routine::parse("key off\nwait 0.5\nkey on\nwait 2\nkey start for 1\nwait 2\n").unwrap());
        run.poll(&mut m);
        for _ in 0..1000 {
            if !run.is_running() {
                break;
            }
            m.run(100_000, u64::MAX, || false);
            assert_eq!(m.generation, g, "the Routines tab would cancel the routine here");
            run.poll(&mut m);
        }
        assert_eq!((run.status.clone(), run.failed), (RunStatus::Finished, 0), "{:?}", run.log);
        let events: Vec<PowerEvent> = m.power.events().iter().copied().collect();
        let brownout = events.iter().position(|e| matches!(e, PowerEvent::Off { cause: OffCause::Brownout { .. }, .. })).expect("browned out");
        assert!(events[brownout..].iter().any(|e| matches!(e, PowerEvent::On { .. })), "powered up again: {events:?}");
        assert!(m.power.module_on() && m.log.is_empty(), "routine key changes are not logged");
    }

    // ------------------------------------------------------------ the ledger beside the ROM

    /// The repository's ledger folder (`research/09-calibrations`).
    fn corpus() -> PathBuf {
        eec_emu::library::repo_folder_from(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("the repository's ledger folder")
    }

    /// An empty folder of its own under the temporary folder.
    pub(crate) fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("eec-ui-{name}-{}", std::process::id()));
        if d.exists() {
            use std::os::unix::fs::PermissionsExt as _;
            let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755));
            std::fs::remove_dir_all(&d).unwrap();
        }
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A copy of the A9L image as `dir/A9L.bin`.
    pub(crate) fn a9l_copy(dir: &Path) -> PathBuf {
        let to = dir.join("A9L.bin");
        std::fs::copy(corpus().join("GUFB/roms/A9L.bin"), &to).unwrap();
        to
    }

    /// The images of every repository ledger and group file, by their real paths: (strategy key
    /// or group id, path).
    pub(crate) fn repo_images() -> Vec<(String, PathBuf)> {
        let lib = crate::test_library::library();
        let mut out = Vec::new();
        for s in lib.strategies() {
            let dir = Path::new(s.source()).parent().unwrap().to_path_buf();
            let images: Vec<&str> = match s {
                StrategyRef::Ledger(l) => l.members.iter().map(|m| m.image.as_str()).collect(),
                StrategyRef::Group(g) => g.members.iter().map(|m| m.image.as_str()).collect(),
            };
            out.extend(images.into_iter().map(|i| (s.key(), dir.join(i))));
        }
        out
    }

    /// Every member image of every repository ledger and group file, opened by its real path
    /// with no library: its own ledger is found beside it, it runs 20k states, every gate follows
    /// the profile, and the identity card builds. Nothing is written (no index).
    #[test]
    fn every_repo_strategy_loads() {
        let images = repo_images();
        assert!(images.len() >= 160, "{} images", images.len());
        for (key, path) in images {
            let name = path.display().to_string();
            let mut m = Machine::default();
            m.load(Rom::from_path(path.clone()).unwrap_or_else(|e| panic!("{e}"))).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(matches!(m.found.located, Located::Beside { .. } | Located::BesideGroup { .. }), "{name}: {:?}", m.found.state);
            assert_eq!(m.found.state, LedgerState::Beside, "{name}");
            assert_eq!(m.strategy.map(|s| s.key()), Some(key.clone()), "{name}");
            m.break_on.watchdog = false;
            m.break_on.illegal = false;
            m.run(u64::MAX, 20_000, || false);
            for c in Control::ALL {
                let on = m.profile().is_some_and(|p| p.has(c.capability()));
                assert_eq!(m.gate(c).is_ok(), on, "{name} {c:?}");
            }
            let rows = crate::gates::identity_rows(&m);
            assert_eq!(rows.len(), 10, "{name}");
            assert_ne!(rows[0].value, crate::theme::NO_VALUE, "{name}: the strategy");
            assert!(m.found.path.as_ref().is_some_and(|p| p.is_file()), "{name}");
            // An image its ledger withholds the definition from (F14) has none, and its card says so.
            let rom = m.rom().unwrap();
            let id = &m.loaded.as_ref().unwrap().identity;
            let withheld = m.ledger.is_some_and(|l| l.withholds_definition(&rom.image, &id.calibration.to_string()));
            assert_eq!(m.definition_withheld, withheld, "{name}");
            if withheld {
                assert!(m.definition.is_none(), "{name}");
                assert_eq!((rows[4].value.as_str(), rows[4].note.as_str()), (crate::theme::NO_VALUE, crate::gates::NO_DEFINITION_FOR_ROM), "{name}");
            } else {
                assert_eq!(m.definition.is_some(), m.ledger.is_some_and(|l| l.definition.is_some()), "{name}");
            }
        }
    }

    /// A member image of the library ledger in folder `folder` whose catch code is `catch`, by
    /// its real path (so the ledger beside it is found); `None` without the research tree.
    fn member_rom(folder: &str, catch: &str) -> Option<Rom> {
        let l = crate::test_library::library().ledgers.iter().find(|l| Path::new(&l.source).parent().is_some_and(|d| d.ends_with(folder))).unwrap_or_else(|| panic!("no ledger in {folder}"));
        let m = l.members.iter().find(|m| m.catch.as_deref() == Some(catch)).unwrap_or_else(|| panic!("no member {catch} in {folder}"));
        let path = Path::new(&l.source).parent().unwrap().join(&m.image);
        path.parent()?.is_dir().then(|| Rom::from_path(path).expect("the member image is in the repository"))
    }

    /// U1: ANY1 opens through the ledger beside it with its definition, its pin names (A/D, HSI,
    /// LSO, BIDI and HSO) and its key cycle: the key Off then On keeps the KAM 0x0700-0x07FF and
    /// clears the RAM below it. Key cycle, Codes and the STI switch are enabled (S3: ANY1
    /// declares self_test), so is the Vehicle selector's Bench (S4: ANY1 declares bench), so is
    /// the Dashboard (S5: ANY1 declares dashboard), and so is its Engine (S8: ANY1 declares
    /// engine).
    #[test]
    fn any1_opens_with_its_definition_labels_and_key_cycle() {
        let Some(rom) = member_rom("58665f2f", "ANY1") else { return };
        let mut m = crate::test_library::machine();
        m.load(rom).unwrap();
        assert_eq!(m.found.state, LedgerState::Beside);
        assert_eq!(m.strategy.map(|s| s.short_name().to_string()).as_deref(), Some("ANY1"));
        assert!(m.definition.is_some() && !m.definition_withheld);
        let l = m.labels;
        assert_eq!(l.name, "ANY1");
        assert_eq!(l.ad, ["AD0", "VCAL", "VPWR", "OCC", "EGO2", "AD5", "MAF", "TP", "ECT", "ACT", "NDS", "EGO1", "EVP", "ADD", "ADE", "ADF"]);
        assert_eq!(l.hsi, ["PIP", "KI", "BP", "STI", "A/C", "VSS", "CID", "IDM"]);
        assert_eq!(l.lso, ["AM1", "LSO1", "EVR", "LSO3", "SS 3-4", "LSO5", "WAC", "FP"]);
        assert_eq!(l.bidi, ["BIDI0", "CANP", "BIDI2", "BIDI3", "BIDI4", "BIDI5", "BIDI6", "BIDI7"]);
        assert_eq!(&l.hso[..10], ["HSO0", "TCC", "DOL", "HSO3", "KTS", "SAW", "INJ1", "INJ2", "ISC", "STO"]);
        // Key cycle and the key's Off and Acc are on; the rest name their missing profile.
        assert!(m.enabled(Command::KeyCycle));
        assert_eq!((m.gate(Control::KeyCycle), m.gate(Control::KeySwitch)), (Ok(()), Ok(())));
        assert_eq!((m.gate(Control::Codes), m.gate(Control::StiSwitch), m.gate(Control::VehicleBench), m.gate(Control::Dashboard)), (Ok(()), Ok(()), Ok(()), Ok(())));
        assert_eq!(m.gate(Control::VehicleEngine), Ok(()));
        m.break_on.watchdog = false;
        m.run(u64::MAX, 2 * DEFAULT_STATES_PER_SECOND, || false);
        let ram = |m: &Machine, r: std::ops::RangeInclusive<u16>| r.map(|a| m.cpu().unwrap().bus.peek8(a)).collect::<Vec<u8>>();
        let kam = ram(&m, 0x0700..=0x07FF);
        assert!(kam.iter().any(|&b| b != 0), "the module has written its KAM");
        assert!(ram(&m, 0x0100..=0x01FF).iter().any(|&b| b != 0), "and its RAM");
        m.key_command(key(KeyPosition::Off, Release::None), Origin::Ui).unwrap();
        assert!(!m.power.module_on());
        m.key_command(key(KeyPosition::On, Release::None), Origin::Ui).unwrap();
        assert!(m.power.module_on());
        assert_eq!(ram(&m, 0x0700..=0x07FF), kam, "KAM kept");
        assert!(ram(&m, 0x0100..=0x01FF).iter().all(|&b| b == 0), "RAM below the KAM cleared");
    }

    /// ANY1 by its real path, so the ledger beside it (with `engine`, EDIS E4 S8) is found, with
    /// Engine as the vehicle. `None` without the image.
    pub(crate) fn any1_edis6_machine() -> Option<Machine> {
        let rom = member_rom("58665f2f", "ANY1")?;
        let mut m = crate::test_library::machine();
        m.set_inputs(|i| i.plant = Plant::Engine);
        m.load(rom).unwrap();
        assert_eq!(m.found.state, LedgerState::Beside);
        Some(m)
    }

    /// U7 (EDIS E4 S6): the format reaches the UI with an EDIS-6 profile, ANY1's own since S8
    /// ([`any1_edis6_machine`]): the profile has ISC on HSO 8, AM2 on a port-out bit, [3, 3]
    /// cylinders per injector, no TAR or SCCS and the MAF's zero-flow output at 16 counts; the
    /// Engine segment is enabled; the PIP control runs at 3 PIPs per revolution; and under the
    /// engine the switches are the SAW and three coils, with no Signature PIP.
    #[test]
    fn an_edis6_profile_loads_in_the_ui() {
        use eec_emu::ledger::Pin;
        let Some(mut m) = any1_edis6_machine() else { return };
        let e = m.profile().and_then(|p| p.engine.as_ref()).expect("ANY1's engine profile");
        assert_eq!((e.spark_hso, e.isc, e.am1, e.am2), (5, Pin::Hso(8), Some(Pin::Lso(0)), Some(Pin::PortOut { addr: 0x092F, bit: 4 })));
        assert_eq!((e.inj_hso.as_slice(), e.inj_cylinders.as_deref()), (&[6, 7][..], Some(&[3, 3][..])));
        assert_eq!((e.ad.tar, e.ad.sccs, e.inputs.maf_zero_flow_counts), (None, None, 16));
        assert_eq!(m.gate(Control::VehicleEngine), Ok(()));
        assert_eq!(m.plant(), Plant::Engine);
        assert_eq!(m.pips_per_rev(), 3.0);
        m.break_on.watchdog = false;
        m.run(DEFAULT_STATES_PER_SECOND / 5, u64::MAX, || false);
        let e = m.engine().expect("the engine");
        let got: Vec<String> = crate::controls::engine_switches(e).into_iter().map(|(_, label, _)| label).collect();
        assert_eq!(got, ["Dyno", "SAW disconnected", "Coil A open", "Coil B open", "Coil C open"]);
        let (_, own) = crate::panels::engine::readouts(Some(e), None);
        assert_eq!(own.iter().find(|r| r.label == "Ignition").map(|r| r.engine.as_str()), Some("EDIS-6"));
    }

    /// U7 (EDIS E4 S7): the plant follows ANY1's EDIS-6 profile in the Vehicle tab
    /// ([`any1_edis6_machine`]). Hot, Start (the key to Start until the engine runs), 10 s: the
    /// engine runs; the ISC duty readout follows HSO 8's duty, strictly between 0 and 100 %;
    /// Fuel is above 0 with both banks fuelling three cylinders each (each bank's λ is near 1,
    /// where one cylinder per pulse would read about three times leaner); Coil firings show A, B
    /// and C; EGO shows two values.
    #[test]
    fn an_edis6_profile_runs_in_the_vehicle_tab() {
        use eec_emu::engine::EngineMode;
        let Some(mut m) = any1_edis6_machine() else { return };
        let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
        m.engine_command(hot, Origin::Ui).unwrap();
        m.break_on.watchdog = false;
        m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
        run_sliced(&mut m, 10.0, 100_000);
        let e = m.engine().expect("the engine");
        assert_eq!(m.power.key(), KeyPosition::On, "the key came back from Start");
        assert!(e.mode() == EngineMode::Run && !e.state.stalled && e.state.rpm > 500.0, "running: {:?} at {:.0} rpm", e.mode(), e.state.rpm);
        let (_, own) = crate::panels::engine::readouts(Some(e), m.readings().as_ref());
        let shown = |label: &str| own.iter().find(|r| r.label == label).map(|r| r.engine.clone()).unwrap_or_else(|| panic!("no {label} readout"));
        // ISC: the readout is the plant's duty, and that follows HSO 8 over its whole cycles.
        let p = &m.cpu().unwrap().bus.periph;
        let (hz, hso8) = p.hso_edges[8].rate(p.states, DEFAULT_STATES_PER_SECOND / 20).expect("HSO 8 is pulsing");
        assert!((hz * DEFAULT_STATES_PER_SECOND as f64 - 160.0).abs() < 1.0, "ISC at 160 Hz: {}", hz * DEFAULT_STATES_PER_SECOND as f64);
        let isc: f64 = shown("ISC duty").trim_end_matches(" %").parse().unwrap();
        assert!(isc > 0.0 && isc < 100.0 && (e.out.isc_duty - hso8).abs() < 0.03, "ISC {isc} %, plant {}, HSO 8 {hso8}", e.out.isc_duty);
        // Fuel: both banks, three cylinders per pulse.
        assert_eq!(e.fuelled_cylinders(), 6);
        assert!(e.state.fuel_gps > 0.0 && !shown("Fuel").starts_with("0.00"), "{}", shown("Fuel"));
        assert_eq!(e.state.lambda.len(), 2);
        assert!(e.state.lambda.iter().all(|&l| (0.7..1.1).contains(&l)), "λ {:?}", e.state.lambda);
        let coils = shown("Coil firings");
        let names: Vec<&str> = coils.split(' ').map(|c| &c[..2]).collect();
        assert_eq!(names, ["A:", "B:", "C:"], "{coils}");
        assert!(e.ignition_status().coil_fires.iter().all(|&n| n > 0), "{coils}");
        assert_eq!(shown("EGO").split(" / ").count(), 2, "{}", shown("EGO"));
    }

    /// U8 (EDIS E4 S8): ANY1 declares `engine`, so its own engine runs in the Vehicle tab. ANY1 by
    /// its real path, Engine, Start (the key to Start until the engine runs), 10 s: the engine
    /// runs on an EDIS-6 (from the type byte, 3 PIPs per revolution), its fault switches are the
    /// SAW and three coils, the module's RPM (Ra6 / 4) follows the engine's within 2 %, and the
    /// SAW channel (HSO 5) is lit.
    #[test]
    fn any1_runs_on_its_engine_in_the_ui() {
        use eec_emu::engine::EngineMode;
        use eec_emu::ignition::{EdisVariant, IgnitionKind};
        let Some(rom) = member_rom("58665f2f", "ANY1") else { return };
        let mut m = crate::test_library::machine();
        m.load(rom).unwrap();
        assert_eq!(m.gate(Control::VehicleEngine), Ok(()));
        m.set_inputs(|i| i.plant = Plant::Engine);
        assert_eq!(m.plant(), Plant::Engine);
        m.break_on.watchdog = false;
        m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
        run_sliced(&mut m, 10.0, 100_000);
        let e = m.engine().expect("the engine");
        assert!(e.mode() == EngineMode::Run && !e.state.stalled && e.state.rpm > 500.0, "running: {:?} at {:.0} rpm", e.mode(), e.state.rpm);
        assert_eq!(e.ignition.kind(), IgnitionKind::Edis(EdisVariant::Edis6));
        assert_eq!(m.pips_per_rev(), 3.0);
        let got: Vec<String> = crate::controls::engine_switches(e).into_iter().map(|(_, label, _)| label).collect();
        assert_eq!(&got[1..], ["SAW disconnected", "Coil A open", "Coil B open", "Coil C open"]);
        let r = m.readings().expect("the dashboard");
        assert!((r.rpm - e.state.rpm).abs() <= e.state.rpm * 0.02, "module {} rpm, engine {:.0}", r.rpm, e.state.rpm);
        let saw = crate::controls::hso_channel(&m, 5).expect("a ROM");
        assert!(matches!(saw.kind, crate::controls::Kind::Pulse(a) if a.lit && a.rate.is_some()), "HSO 5: {:?}", saw.kind);
    }

    /// U9 (EDIS E4 S9): ANY1 on its own engine, the 4.0 OHV, starts from the key in the UI.
    /// Engine, hot (the Hot button's settings), the key to Start for 2 s and back to On: the engine
    /// cranks, starts and runs by itself on the 4.0's geometry for 70 s, never below the ROM's
    /// underspeed entry (300 rpm, ANY1.md §11.5, FACT); over the last 20 s it idles between the
    /// underspeed exit (650 rpm) and 1500 rpm; the module's closed loop (`readings().closed_loop`)
    /// comes on and holds on consecutive samples, and on every sample past the crank the
    /// dashboard's closed loop is the phase's (the open-loop flag clear with every chain item
    /// passing, so the strategy's mid-pass clear of R98.2 reads open in both). (On the first run the module brought its after-start idle down at 33-35 s with
    /// the idle-air duty falling from 0.33 to 0.14, and the speed dipped to 619 rpm before it
    /// settled at about 753.)
    #[test]
    fn any1_starts_from_the_key_in_the_ui() {
        use eec_emu::engine::EngineMode;
        let Some(mut m) = any1_edis6_machine() else { return };
        let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
        m.engine_command(hot, Origin::Ui).unwrap();
        m.break_on.watchdog = false;
        m.key_command(key(KeyPosition::Start, Release::For(2.0)), Origin::Ui).unwrap();
        run_sliced(&mut m, 2.5, 100_000);
        assert_eq!(m.power.key(), KeyPosition::On, "the key came back from Start");
        let e = m.engine().expect("the engine");
        assert_eq!(e.mode(), EngineMode::Run, "started in 2 s of cranking");
        assert_eq!((e.cfg.geometry.firing_order.as_slice(), e.cfg.geometry.displacement_l), (&[1u8, 4, 2, 5, 3, 6][..], 4.0), "the 4.0 OHV");
        let (mut closed_at, mut run) = (None, 0);
        for t in 0..70 {
            run_sliced(&mut m, 1.0, 100_000);
            let e = m.engine().expect("the engine");
            assert!(e.mode() == EngineMode::Run && !e.state.stalled, "running at {t} s");
            let rpm = e.state.rpm;
            assert!(rpm > 300.0, "above the underspeed entry: {rpm:.0} at {t} s");
            if t >= 50 {
                assert!(rpm > 650.0 && rpm < 1500.0, "idling between 650 and 1500 rpm: {rpm:.0} at {t} s");
            }
            let closed = m.readings().expect("the dashboard").closed_loop;
            let phase = m.phase().expect("a ROM").phase;
            if matches!(phase, StartPhase::ClosedLoop | StartPhase::OpenLoop | StartPhase::WarmUp | StartPhase::AfterStart) {
                assert_eq!(closed, phase == StartPhase::ClosedLoop, "the dashboard's closed loop is the phase's at {t} s ({phase:?})");
            }
            run = if closed { run + 1 } else { 0 };
            if closed_at.is_none() && run >= 2 {
                closed_at = Some(t - 1);
            }
        }
        assert!(closed_at.is_some(), "the loop closed and stayed closed");
    }

    /// U9 (EDIS E4 S9): the built-in KOER routine on ANY1's own engine in the UI, the machine as its
    /// host. Its result is the one `routines_any1_koer` pins on the core: both checks pass (the
    /// codes a pass after the routine's goose, and the engine running).
    #[test]
    fn the_koer_routine_runs_on_any1_in_the_ui() {
        use eec_emu::routine::{LogKind, RunStatus};
        let Some(mut m) = any1_edis6_machine() else { return };
        m.break_on.watchdog = false;
        let run = run_routine(&mut m, "koer.routine");
        let fails: Vec<usize> = run.log.iter().filter(|l| l.kind == LogKind::Fail && l.line > 0).map(|l| l.line).collect();
        assert_eq!((run.status.clone(), run.passed, fails), (RunStatus::Finished, 2, vec![]));
        assert!(run.log.iter().any(|l| l.line == 17 && l.text == "codes pass"), "{:#?}", run.log);
        assert!(!m.inputs().sti_grounded, "the routine opened STI again");
    }

    /// EDIS E4 branch review: ANY1's ledger gives its own stoichiometric ratio (14.64, the
    /// immediate 0x117C at 0x7ABF), so the Dashboard's Target AFR has a value in open loop (the
    /// module's Lambse1 times 14.64) and a λ table offers the AFR view. Without the ratio both are
    /// drawn disabled with the reason.
    #[test]
    fn any1_dashboard_shows_target_afr() {
        use crate::instruments::{afr_toggle, target_afr};
        let Some(mut m) = any1_edis6_machine() else { return };
        let stoich = m.ledger.and_then(|l| l.scalar("stoich")).and_then(|s| s.value);
        assert_eq!(stoich, Some(14.64));
        m.break_on.watchdog = false;
        m.key_command(key(KeyPosition::Start, Release::Running { max_s: eec_emu::session::DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
        run_sliced(&mut m, 4.0, 100_000);
        let r = m.readings().expect("the dashboard");
        assert!(!r.closed_loop, "open loop 4 s after the start");
        let afr = target_afr(Some(r.lambse1), stoich).expect("a ratio").expect("a reading");
        assert!((afr - r.lambse1 * 14.64).abs() < 1e-9 && (9.0..16.0).contains(&afr), "Target AFR {afr:.2} (λ {:.3})", r.lambse1);
        assert_eq!(afr_toggle(true, stoich), Some(Ok(14.64)));
        assert_eq!(afr_toggle(false, stoich), None);
        assert_eq!(target_afr(Some(r.lambse1), None), Err(crate::gates::NO_STOICH));
        assert_eq!(afr_toggle(true, None), Some(Err(crate::gates::NO_STOICH)));
    }

    /// The user's path to KOER on ANY1: Engine, Start (the key held until the engine runs), 6 s of
    /// running, then the built-in KOER routine, polled on its grid. It ends as from a stopped
    /// engine: the codes a pass (L17) and the engine still running (L18). Then the strategy
    /// starts over by itself about 4.1 s after STI opens (ANY1.md section 11.14).
    #[test]
    fn the_koer_routine_runs_on_a_running_any1_in_the_ui() {
        use eec_emu::engine::EngineMode;
        use eec_emu::routine::{self, BUILTIN, LogKind, RoutineRun, RunStatus};
        let Some(mut m) = any1_edis6_machine() else { return };
        m.break_on.watchdog = false;
        m.key_command(key(KeyPosition::Start, Release::Running { max_s: eec_emu::session::DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
        run_sliced(&mut m, 6.0, 100_000);
        assert_eq!(m.engine().map(|e| e.mode()), Some(EngineMode::Run), "running before Run KOER");
        let text = BUILTIN.iter().find(|(f, _)| *f == "koer.routine").unwrap().1;
        let mut run = RoutineRun::new(routine::parse(text).unwrap());
        let mut clock = RoutineClock::default();
        m.routine_now = clock.due(m.cpu().unwrap().bus.periph.states);
        run.poll(&mut m);
        // The richest fuelled mixture before the goose, for the log (ANY1.md section 11.14: a
        // rich pass there is a timing coincidence, not pinned).
        let mut richest = f64::MAX;
        while run.is_running() {
            routine_step(&mut m, &mut run, &mut clock, routine_poll_states(DEFAULT_STATES_PER_SECOND));
            let e = m.engine().expect("the engine");
            if run.log.iter().all(|l| l.line < 12) && e.mode() == EngineMode::Run && e.state.mode_s > 1.0 && e.state.lambda.mean() > 0.0 {
                richest = richest.min(e.state.lambda.mean());
            }
        }
        for l in &run.log {
            eprintln!("koer.routine {:7.2}s L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
        }
        eprintln!("richest λ before the goose {richest:.3}");
        let fails: Vec<usize> = run.log.iter().filter(|l| l.kind == LogKind::Fail && l.line > 0).map(|l| l.line).collect();
        assert_eq!((run.status.clone(), run.passed, fails), (RunStatus::Finished, 2, vec![]));
        assert!(m.engine().is_some_and(|e| e.mode() == EngineMode::Run && !e.state.stalled), "still running");
        // The strategy starts over by itself once STI is open after the test (self-test state
        // 27, 0x422B: its 8 Hz count at 0x01E2 past 0x20, then 0x44A3 resets the stack, clears
        // RAM 0x24-0x6FF at 0x2032 and enters the key-on path at 0x21E2): Putmr goes back to 0
        // about 4.1 s after STI opens, with no watchdog reset and no power cycle.
        let putmr = |m: &Machine| m.cpu().unwrap().bus.peek16(0x0140);
        let (opened, cycles) = (m.cpu().unwrap().states, m.power.power_cycles());
        let mut last = putmr(&m);
        let mut restart = None;
        while restart.is_none() && m.cpu().unwrap().states < opened + 6 * DEFAULT_STATES_PER_SECOND {
            assert_eq!(m.run(10_000, u64::MAX, || false).stop, None);
            let now = putmr(&m);
            if now < last {
                restart = Some((m.cpu().unwrap().states - opened) as f64 / DEFAULT_STATES_PER_SECOND as f64);
            }
            last = now;
        }
        let after = restart.expect("the strategy starts over after STI opens");
        assert!((4.0..4.3).contains(&after), "{after:.3} s after STI opened");
        assert_eq!((m.cpu().unwrap().stats.watchdog_resets, m.power.power_cycles()), (0, cycles));
        assert!(m.power.module_on());
        // The restarted strategy fuels as at a start while the engine still turns at idle: its
        // phase goes through Crank with the engine above 600 rpm. Whether the engine then dies
        // or catches is the plant's rich limit (INFERENCE): on this timing it dies.
        let mut crank_rpm = 0.0f64;
        for _ in 0..20 {
            assert_eq!(m.run(100_000, u64::MAX, || false).stop, None);
            let e = m.engine().unwrap();
            if m.phase().unwrap().phase == StartPhase::Crank {
                crank_rpm = crank_rpm.max(e.state.rpm);
            }
        }
        assert!(crank_rpm > 600.0, "Crank at {crank_rpm:.0} rpm");
        eprintln!("restart {after:.3} s after STI opened; Crank at up to {crank_rpm:.0} rpm");
    }

    /// A routine polled on its grid ([`RoutineClock`]) runs the same whatever the runs between
    /// polls: ANY1 started from the key, then STI grounded, a wait on the module's idle-up, a
    /// throttle blip and STI open, in runs of 20,000, 33,333 and 100,000 states. Polled where a
    /// run happened to stop, a step moved by up to a run and the engine and module went on
    /// differently (the KOER routine's engine stopped in the UI's frames and ran on in 20 ms
    /// runs).
    #[test]
    fn a_routine_runs_the_same_in_any_slice() {
        use eec_emu::routine::{self, RoutineRun};
        let text = "start\nwait 2\nsti ground\nwait until rpm >= 1350 timeout 30\nwait 0.37\nthrottle 20\nwait 0.31\nthrottle 0\nwait 1\nsti open\nwait 0.5\n";
        let end = |slice: u64| {
            let mut m = any1_edis6_machine()?;
            m.break_on.watchdog = false;
            let mut run = RoutineRun::new(routine::parse(text).unwrap());
            let mut clock = RoutineClock::default();
            m.routine_now = clock.due(m.cpu().unwrap().bus.periph.states);
            run.poll(&mut m);
            while run.is_running() {
                routine_step(&mut m, &mut run, &mut clock, slice);
            }
            assert_eq!((run.status.clone(), run.failed), (eec_emu::routine::RunStatus::Finished, 0), "{:#?}", run.log);
            let c = m.cpu().unwrap();
            let e = m.engine().unwrap();
            Some((c.states, c.pc, c.bus.mem[..0x1000].to_vec(), e.state.rpm.to_bits(), run.log.iter().map(|l| l.t.to_bits()).collect::<Vec<_>>()))
        };
        let Some(a) = end(100_000) else { return };
        assert_eq!(end(20_000).unwrap(), a, "20,000-state runs");
        assert_eq!(end(33_333).unwrap(), a, "33,333-state runs");
    }

    /// The tachometer's red zone is the strategy's rev limit where its ledger gives one: ANY1's
    /// half-fuel PIP period (0xC316 = 1602 counts of 2.4 µs, 3.845 ms) at its 3 PIPs per
    /// revolution, 5202 rpm (FACT, ANY1.md section 11.3). A9L's ledger gives none: 6000.
    #[test]
    fn the_tachometer_red_zone_is_the_strategys_rev_limit() {
        use crate::instruments::{DashValues, TACH_RED, dash_gauges};
        let Some(m) = any1_edis6_machine() else { return };
        let r = m.rev_limit_rpm().expect("ANY1's rev limit");
        assert!((r - 5202.0).abs() < 1.0, "{r:.1}");
        let v = |red_rpm| DashValues { rpm: None, mph: None, ect: None, vbat: None, afr: None, spark: None, spark_readout: String::new(), load: None, isc: None, red_rpm };
        assert_eq!(dash_gauges(&v(Some(r)), 300.0, 150.0).0.red_from, Some(r));
        assert_eq!(dash_gauges(&v(None), 300.0, 150.0).0.red_from, Some(TACH_RED));
        let Some(a) = a9l() else { return };
        assert_eq!(a.rev_limit_rpm(), None);
    }

    /// The grid: the first poll is due at once, then one every 20 ms of states; a run is cut at
    /// the next point; a late poll moves to the next point after it; a clock that went back
    /// starts again.
    #[test]
    fn the_routine_clock_keeps_its_grid() {
        let mut c = RoutineClock::default();
        assert_eq!(c.slice(1000, 1_000_000), routine_poll_states(DEFAULT_STATES_PER_SECOND));
        assert_eq!(c.due(1000), Some(1000));
        assert_eq!(c.slice(1000, 1_000_000), routine_poll_states(DEFAULT_STATES_PER_SECOND));
        assert_eq!(c.slice(61_000, 1_000_000), 40_000);
        assert_eq!(c.slice(61_000, 7), 7);
        assert_eq!(c.due(100_999), None);
        assert_eq!(c.due(101_003), Some(101_000), "the grid point, not the instant");
        assert_eq!(c.slice(101_003, 1_000_000), 99_997, "the grid, not the late poll");
        assert_eq!(c.due(450_000), Some(401_000), "late: the last point reached, and the next is after it");
        assert_eq!(c.slice(450_000, 1_000_000), 51_000);
        assert_eq!(c.due(5), Some(5), "a reset");
        assert_eq!(c.slice(5, 1_000_000), routine_poll_states(DEFAULT_STATES_PER_SECOND));
    }

    /// F14 in the UI: KIP0, LAG0, M3Y and RAT1, whose axes differ from ANY1.bin's, open with no
    /// definition (their tables read raw), and the card's Definition row is off with "No
    /// definition for this ROM"; GUM0, whose axes are ANY1.bin's, has the definition and a tick.
    /// The Copy bundle follows: GUM0's names the ledger's entry at 0xD0EE, the four's do not.
    #[test]
    fn a_differing_member_shows_no_definition() {
        for catch in ["KIP0", "LAG0", "M3Y", "RAT1", "GUM0"] {
            let Some(rom) = member_rom("58665f2f", catch) else { return };
            let mut m = crate::test_library::machine();
            m.load(rom).unwrap();
            assert_eq!(m.found.state, LedgerState::Beside, "{catch}");
            let rows = crate::gates::identity_rows(&m);
            assert_eq!(rows[4].label, "Definition");
            // The Copy bundle at a spark table the ledger defines (0xD0EE), before any run.
            let copy = m.lookup_details(LookupKind::Table, 0xD0EE);
            if catch == "GUM0" {
                assert!(m.definition.is_some() && !m.definition_withheld);
                assert_eq!((rows[4].value.as_str(), rows[4].note.as_str()), (crate::gates::HAS, ""));
                assert!(copy.unwrap().contains("- Ledger entry: table.spark_lom_sea,"));
            } else {
                assert!(m.definition.is_none() && m.definition_withheld, "{catch}");
                assert_eq!((rows[4].value.as_str(), rows[4].note.as_str()), (crate::theme::NO_VALUE, crate::gates::NO_DEFINITION_FOR_ROM), "{catch}");
                let e = copy.expect_err(catch);
                assert!(e.ends_with("the ledger's definition is withheld from this image"), "{catch}: {e}");
            }
            // The other capabilities are the ledger's: Key cycle ticked.
            assert_eq!((rows[7].label, rows[7].value.as_str()), ("Key cycle", crate::gates::HAS), "{catch}");
        }
    }

    /// The scene of shots 64-67: ANY1 in Manual with the PIP control at 1500 rpm and the A/D
    /// inputs of run `lookups_1500` (MAF 0x180, ECT 0x100, ACT 0x180), 10 s. The PIP generator
    /// runs at 3 PIPs per revolution (75 Hz); the load-management spark table at sea level is
    /// looked up with its 10 columns and confirmed; a defined curve has a live input; SAW, INJ1
    /// and INJ2 switch on their HSO channels.
    #[test]
    fn any1_manual_pip_drives_its_tables_and_hso_channels() {
        let Some(rom) = member_rom("58665f2f", "ANY1") else { return };
        let mut m = crate::test_library::machine();
        // Manual before the load, so the bench's KOEO presets (S4) never apply.
        m.set_inputs(|i| i.plant = Plant::None);
        m.load(rom).unwrap();
        m.break_on.watchdog = false;
        m.set_inputs(|i| {
            i.plant = Plant::None;
            i.pip_rpm = 1500.0;
        });
        for (ch, v) in [(6, 0x180), (8, 0x100), (9, 0x180)] {
            m.set_ad(ch, v);
        }
        run_sliced(&mut m, 10.0, 100_000);
        let p = &m.cpu().unwrap().bus.periph;
        let pip = crate::controls::Activity::of(&p.hsi_edges[0], p.states, p.states_per_second).rate.expect("the PIP generator").0;
        assert!((pip - 75.0).abs() < 1.0, "{pip} Hz");
        let d = m.definition.as_ref().unwrap();
        let t = d.table_at(0xD0EE).expect("table 0xD0EE");
        assert_eq!(t.name, "Load-management spark, sea level");
        let hit = m.cursor.get(0xD0EE).expect("0xD0EE looked up");
        assert_eq!(hit.ncols, 10);
        assert_eq!(eec_emu::tables::confirmed(t, &m.cursor), Some(true), "{hit:?}");
        assert!(d.functions.iter().any(|f| m.cursor.get_fn(f.addr).is_some()), "a defined curve is read");
        for ch in [5, 6, 7] {
            let a = crate::controls::Activity::of(&p.hso_edges[ch], p.states, p.states_per_second);
            assert!(a.rate.is_some(), "{} switches: {a:?}", m.labels.hso[ch]);
        }
    }

    /// The scene of shots 81-82: ANY1 in Manual with the PIP control at 2000 rpm (it converts at
    /// `pips_per_rev()`, 3) and the A/D inputs of run `closed_loop` (ECT 0x8C counts, a hot start;
    /// A/C low as in the run). Manual drives no IDM wave; ANY1 closes the loop without one (FACT,
    /// a session run with and without IDM at 300 Hz: open at 20 s, closed at 20.5 s in both).
    /// Every A/D channel is set, since the bench's KOEO presets stay on the sliders.
    fn any1_closed_loop_scene(m: &mut Machine) {
        m.set_inputs(|i| {
            i.plant = Plant::None;
            i.pip_rpm = 2000.0;
            i.pins[4] = false;
        });
        for ch in 0..16 {
            m.set_ad(ch, 0x200);
        }
        for (ch, v) in [(3, 0x100), (4, 0x20), (6, 0xA0), (7, 0xC0), (8, 0x8C), (9, 0x268), (10, 0x100), (11, 0x20), (12, 0x60)] {
            m.set_ad(ch, v);
        }
    }

    /// U6 (EDIS E4 S5): ANY1's dashboard in the UI. After 20 s in the closed-loop scene the
    /// module is still in open loop (its open-loop flag R98.2 set), and by 25 s it is closed: the
    /// readings follow the inverted flag. RPM is the module's Ra6 / 4 (1998 ± 4). The profile maps
    /// no `fuel_in_sync`, so `reading_role` is false for it (the Sequential lamps draw disabled)
    /// and true for every other lamp's role.
    #[test]
    fn any1_readings_in_the_ui() {
        let Some(rom) = member_rom("58665f2f", "ANY1") else { return };
        let mut m = crate::test_library::machine();
        m.set_inputs(|i| i.plant = Plant::None);
        m.load(rom).unwrap();
        m.break_on.watchdog = false;
        any1_closed_loop_scene(&mut m);
        assert_eq!(m.pips_per_rev(), 3.0);
        run_sliced(&mut m, 20.0, 100_000);
        let r98 = |m: &Machine| m.cpu().unwrap().bus.peek8(0x0098);
        let open = m.readings().expect("the dashboard");
        assert_eq!((r98(&m) & 4, open.closed_loop), (4, false), "20 s");
        run_sliced(&mut m, 5.0, 100_000);
        let r = m.readings().expect("the dashboard");
        assert_eq!((r98(&m) & 4, r.closed_loop), (0, true), "25 s");
        assert!((r.rpm - 1998.0).abs() <= 4.0, "{} rpm", r.rpm);
        assert!(!r.fuel_in_sync);
        assert!(!m.reading_role("fuel_in_sync"));
        for (label, role, ..) in crate::panels::engine::ECU_LAMPS {
            assert_eq!(m.reading_role(role), role != "fuel_in_sync", "{label}");
        }
    }

    /// U5 (EDIS E4 S4): ANY1 declares `bench`, so it opens on the Bench like A9L. The bench holds
    /// A/C (HSI 4) low and drives the IDM heartbeat on HSI 7 at 2 kHz; both are the bench's lines,
    /// shown as driven by it (indicators, not switches), and a switch the user sets on either
    /// changes nothing. Manual gives both back, the heartbeat stopped.
    #[test]
    fn any1_bench_drives_idm_and_holds_ac_low() {
        let Some(rom) = member_rom("58665f2f", "ANY1") else { return };
        let mut m = crate::test_library::machine();
        m.load(rom).unwrap();
        assert_eq!((m.gate(Control::VehicleBench), m.plant()), (Ok(()), Plant::Bench));
        assert_eq!((m.ad_values[6], m.ad_values[7], m.ad_values[10]), (16, 176, 256), "the bench's KOEO presets");
        m.break_on.watchdog = false;
        m.set_inputs(|i| {
            i.pins[4] = true;
            i.pins[7] = true;
        });
        run_sliced(&mut m, 1.0, 100_000);
        assert_eq!((m.hsi_driver(4), m.hsi_driver(7)), (Some(Driver::Bench), Some(Driver::Bench)));
        let p = &m.cpu().unwrap().bus.periph;
        assert_eq!(p.hsi_pins() >> 4 & 1, 0, "A/C held low");
        let (hz, _) = crate::controls::Activity::of(&p.hsi_edges[7], p.states, p.states_per_second).rate.expect("IDM toggles");
        assert!((hz - 2000.0).abs() < 20.0, "IDM at {hz} Hz");
        for i in [4, 7] {
            let c = crate::controls::hsi_pin(&m, i, false);
            assert!(matches!(c.kind, crate::controls::Kind::Pulse(_)), "HSI {i}: an indicator, {:?}", c.kind);
        }
        // Manual: the user's switches again, and no heartbeat.
        m.set_inputs(|i| i.plant = Plant::None);
        let p = &m.cpu().unwrap().bus.periph;
        assert_eq!((m.hsi_driver(4), m.hsi_driver(7), p.hsi_square_wave(7)), (None, None, 0));
        assert_eq!(p.hsi_pins() >> 4 & 1, 1, "the user's A/C switch");
    }

    /// VET1 opens through the ledger beside it with every capability ANY1 has: every gate is
    /// open, the identity card ticks each one, and its pins carry its names: six injectors on
    /// HSO 0-5, the SAW on HSO 8, the STO on LSO 5, and the DUCE channels ISC, EVR, CANP and TCC.
    /// Its STI is an A/D line (ad11, EGO1's channel): the switch holds the channel at its grounded
    /// counts, and no HSI pin is pulled.
    #[test]
    fn vet1_opens_with_every_capability() {
        use eec_emu::ledger::Capability;
        let Some(rom) = member_rom("50a1cbf8", "VET1") else { return };
        let mut m = crate::test_library::machine();
        m.load(rom).unwrap();
        assert_eq!(m.found.state, LedgerState::Beside);
        let p = m.profile().unwrap();
        assert_eq!(p.capabilities, [Capability::Definition, Capability::Cal, Capability::Labels, Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine, Capability::Phase]);
        for c in Control::ALL {
            assert_eq!(m.gate(c), Ok(()), "{c:?}");
        }
        let rows = crate::gates::identity_rows(&m);
        for r in &rows[4..] {
            let want = if r.label == "DCL" { crate::theme::NO_VALUE } else { crate::gates::HAS };
            assert_eq!(r.value, want, "{}", r.label);
        }
        let l = m.labels;
        assert_eq!(l.name, "VET1");
        assert_eq!(l.ad, ["AD0", "VCAL", "VPWR", "OCC", "EGO2", "AD5", "MAF", "TP", "ECT", "ACT", "NDS", "EGO1", "EVP", "ADD", "ADE", "ADF"]);
        assert_eq!(l.hsi, ["PIP", "HSI1", "BP", "HSI3", "A/C", "VSS", "CID", "IDM"]);
        assert_eq!(l.lso, ["TAD", "SS 3-4", "LSO2", "LSO3", "TAB", "STO", "WAC", "FP"]);
        assert_eq!(&l.hso[..9], ["INJ1", "INJ2", "INJ3", "INJ4", "INJ5", "INJ6", "HSO6", "HSO7", "SAW"]);
        assert_eq!(l.dco, ["ISC", "EVR", "CANP", "DCO3", "TCC", "DCO5", "DCO6", "DCO7"]);
        assert_eq!((m.sti_pin(), m.sti_ad(), m.sti_level_pin()), (None, Some((11, 480)), None));
        m.break_on.watchdog = false;
        m.set_inputs(|i| i.sti_grounded = true);
        run_sliced(&mut m, 0.5, 100_000);
        let p = &m.cpu().unwrap().bus.periph;
        assert_eq!(p.ad_hold, Some((11, 480)), "the switch holds ad11 at its grounded counts");
        assert_eq!(p.hsi_pins() & 0x08, 0x08, "HSI 3 is not pulled");
        m.set_inputs(|i| i.sti_grounded = false);
        run_sliced(&mut m, 0.1, 100_000);
        assert_eq!(m.cpu().unwrap().bus.periph.ad_hold, None);
    }

    /// VET1 on its own engine in the Vehicle tab: Engine, hot, the key to Start until it runs,
    /// then on until the module closes the loop (about 20 s) and 40 s past it, never below
    /// 650 rpm: it runs on an EDIS-6 at 3 PIPs per revolution with all six injectors pulsing on
    /// HSO 0-5 and the SAW on HSO 8, synced on the camshaft signal, the module's RPM within 2 % of
    /// the engine's, the ISC readout the DUCE channel 0 duty and the State pane's DUCE row
    /// showing it (`engine_vet1::vet1_hot_key_start_idles` runs the same start for 60 s).
    #[test]
    fn vet1_runs_on_its_engine_in_the_ui() {
        use eec_emu::engine::EngineMode;
        use eec_emu::ignition::{EdisVariant, IgnitionKind};
        use eec_emu::ledger::Pin;
        let Some(rom) = member_rom("50a1cbf8", "VET1") else { return };
        let mut m = crate::test_library::machine();
        m.set_inputs(|i| i.plant = Plant::Engine);
        m.load(rom).unwrap();
        assert_eq!(m.plant(), Plant::Engine);
        let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
        m.engine_command(hot, Origin::Ui).unwrap();
        m.break_on.watchdog = false;
        m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
        let mut t = 0.0;
        while !m.readings().is_some_and(|r| r.closed_loop) {
            run_sliced(&mut m, 0.25, 100_000);
            t += 0.25;
            assert!(t <= 30.0, "the loop closes within 30 s");
        }
        for i in 0..160 {
            run_sliced(&mut m, 0.25, 100_000);
            let e = m.engine().expect("the engine");
            assert!(e.mode() == EngineMode::Run && !e.state.stalled && e.state.rpm > 650.0, "running {:.2} s past the loop closing: {:?} at {:.0} rpm", i as f64 * 0.25, e.mode(), e.state.rpm);
        }
        let e = m.engine().expect("the engine");
        assert!(m.readings().is_some_and(|r| r.closed_loop && r.synced), "closed loop, synced");
        assert_eq!(e.ignition.kind(), IgnitionKind::Edis(EdisVariant::Edis6));
        assert_eq!((m.pips_per_rev(), e.fuelled_cylinders()), (3.0, 6));
        for ch in [0, 1, 2, 3, 4, 5, 8] {
            let c = crate::controls::hso_channel(&m, ch).expect("a ROM");
            assert!(matches!(c.kind, crate::controls::Kind::Pulse(a) if a.lit && a.rate.is_some()), "HSO {ch}: {:?}", c.kind);
        }
        let r = m.readings().expect("the dashboard");
        assert!((r.rpm - e.state.rpm).abs() <= e.state.rpm * 0.02, "module {} rpm, engine {:.0}", r.rpm, e.state.rpm);
        let v = m.periph_view().expect("a ROM");
        let duce = Pin::duce_duty(&m.cpu().unwrap().bus, 0);
        assert!(duce > 0.05 && duce < 0.95 && v.duce[0] == duce && (e.out.isc_duty - duce).abs() < 0.03, "ISC {duce}, plant {}", e.out.isc_duty);
        let (_, own) = crate::panels::engine::readouts(Some(e), Some(&r));
        let isc: f64 = own.iter().find(|r| r.label == "ISC duty").map(|r| r.engine.trim_end_matches(" %").parse().unwrap()).expect("ISC duty");
        assert!((isc / 100.0 - e.out.isc_duty).abs() < 0.01, "ISC readout {isc} %");
    }

    /// The built-in KOEO routine passes on VET1 with the Bench: STI through the switch (ad11 held
    /// at 480 counts), A/C low, the IDM heartbeat, the pump monitor on ad4 following the pump:
    /// 111, separator, 111 from LSO 5.
    #[test]
    fn the_koeo_routine_passes_on_vet1_in_the_ui() {
        use eec_emu::routine::RunStatus;
        use eec_emu::sto::PulseClass;
        let Some(rom) = member_rom("50a1cbf8", "VET1") else { return };
        let mut m = crate::test_library::machine();
        m.load(rom).unwrap();
        assert_eq!(m.plant(), Plant::Bench);
        run_sliced(&mut m, 3.0, 800_000);
        let run = run_routine(&mut m, "koeo.routine");
        assert_eq!((run.status.clone(), run.passed, run.failed), (RunStatus::Finished, 1, 0));
        let blocks = m.sto_blocks().to_vec();
        assert_eq!(codes(&blocks, PulseClass::Fast).last(), Some(&vec![111, 10, 111]), "{blocks:?}");
    }

    /// U5: the built-in KOEO routine (`expect codes pass`) on ANY1 with the Bench, the machine as
    /// its host at test speed: it passes, 111 then 111 after the separator, from HSO 9.
    #[test]
    fn the_koeo_routine_passes_on_any1_in_the_ui() {
        use eec_emu::routine::RunStatus;
        use eec_emu::sto::PulseClass;
        let Some(rom) = member_rom("58665f2f", "ANY1") else { return };
        let mut m = crate::test_library::machine();
        m.load(rom).unwrap();
        assert_eq!(m.plant(), Plant::Bench);
        run_sliced(&mut m, 3.0, 800_000);
        let run = run_routine(&mut m, "koeo.routine");
        assert_eq!((run.status.clone(), run.passed, run.failed), (RunStatus::Finished, 1, 0));
        assert!(run.log.iter().any(|l| l.text == "codes pass"));
        let blocks = m.sto_blocks().to_vec();
        assert_eq!(codes(&blocks, PulseClass::Fast).last(), Some(&vec![111, 10, 111]), "{blocks:?}");
    }

    /// Opening ANY1 over A9L with the Bench still selected (File > Open reuses one machine): the
    /// bench is ANY1's, not A9L's. It holds A/C low and drives the IDM heartbeat at 2 kHz, its
    /// KOEO presets are set, and the KOEO routine passes.
    #[test]
    fn any1_opened_over_a9l_on_the_bench_gets_its_own_bench() {
        use eec_emu::routine::RunStatus;
        use eec_emu::sto::PulseClass;
        let Some(mut m) = a9l() else { return };
        assert_eq!(m.plant(), Plant::Bench);
        let Some(rom) = member_rom("58665f2f", "ANY1") else { return };
        m.load(rom).unwrap();
        assert_eq!(m.plant(), Plant::Bench);
        assert_eq!(m.owned_hsi(), 0x90, "ANY1's rest-low A/C and IDM heartbeat");
        assert_eq!((m.ad_values[6], m.ad_values[7], m.ad_values[10]), (16, 176, 256), "ANY1's KOEO presets");
        m.break_on.watchdog = false;
        run_sliced(&mut m, 1.0, 100_000);
        let p = &m.cpu().unwrap().bus.periph;
        assert_eq!(p.hsi_pins() >> 4 & 1, 0, "A/C held low");
        let (hz, _) = crate::controls::Activity::of(&p.hsi_edges[7], p.states, p.states_per_second).rate.expect("IDM toggles");
        assert!((hz - 2000.0).abs() < 20.0, "IDM at {hz} Hz");
        run_sliced(&mut m, 2.0, 800_000);
        let run = run_routine(&mut m, "koeo.routine");
        assert_eq!((run.status.clone(), run.passed, run.failed), (RunStatus::Finished, 1, 0));
        let blocks = m.sto_blocks().to_vec();
        assert_eq!(codes(&blocks, PulseClass::Fast).last(), Some(&vec![111, 10, 111]), "{blocks:?}");
    }

    /// The reverse: A9L opened over ANY1 on the Bench gets A9L's bench. HSI 4 and 7 are the
    /// user's again, no IDM heartbeat runs, A9L's KOEO presets are set and its KOEO passes.
    #[test]
    fn a9l_opened_over_any1_on_the_bench_gets_its_own_bench() {
        use eec_emu::routine::RunStatus;
        let Some(any1) = member_rom("58665f2f", "ANY1") else { return };
        let Some(a9l_rom) = a9l().and_then(Machine::into_rom) else { return };
        let mut m = crate::test_library::machine();
        m.load(any1).unwrap();
        assert_eq!((m.plant(), m.owned_hsi()), (Plant::Bench, 0x90));
        m.load(a9l_rom).unwrap();
        assert_eq!(m.plant(), Plant::Bench);
        assert_eq!(m.owned_hsi(), 0, "A9L's bench owns no HSI line");
        assert_eq!((m.hsi_driver(4), m.hsi_driver(7)), (None, None));
        let want: Vec<_> = m.profile().unwrap().bench.as_ref().unwrap().koeo_ad.clone();
        for (ch, v) in want {
            assert_eq!(m.ad_values[ch], v, "A9L's KOEO preset on A/D {ch}");
        }
        assert_eq!(m.cpu().unwrap().bus.periph.hsi_square_wave(7), 0, "no IDM heartbeat");
        let run = run_routine(&mut m, "koeo.routine");
        assert_eq!((run.status.clone(), run.failed), (RunStatus::Finished, 0));
        assert_eq!(m.cpu().unwrap().bus.periph.hsi_square_wave(7), 0, "no IDM heartbeat");
    }

    /// T4J1 opens through the ledger beside it with every capability ANY1 has: every gate is
    /// open, the identity card ticks each one but DCL, and its pins carry its names: six
    /// injectors on HSO 0-5, fans on HSO 6 and 7, the SAW on HSO 8, KI on HSI 1, the STO on LSO 5
    /// and the DUCE channels ISC, EVR, CANP and HEDF. Its STI is an A/D line (ad11, EGO1's
    /// channel): the switch holds the channel at its grounded counts, and no HSI pin is pulled.
    #[test]
    fn t4j1_opens_with_every_capability() {
        use eec_emu::ledger::Capability;
        let Some(rom) = member_rom("CZAW0-e708e5b1", "T4J1") else { return };
        let mut m = crate::test_library::machine();
        m.load(rom).unwrap();
        assert_eq!(m.found.state, LedgerState::Beside);
        let p = m.profile().unwrap();
        assert_eq!(p.capabilities, [Capability::Definition, Capability::Cal, Capability::Labels, Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine, Capability::Phase]);
        for c in Control::ALL {
            assert_eq!(m.gate(c), Ok(()), "{c:?}");
        }
        let rows = crate::gates::identity_rows(&m);
        for r in &rows[4..] {
            let want = if r.label == "DCL" { crate::theme::NO_VALUE } else { crate::gates::HAS };
            assert_eq!(r.value, want, "{}", r.label);
        }
        let l = m.labels;
        assert_eq!(l.name, "T4J1");
        assert_eq!(l.ad, ["AD0", "VCAL", "VPWR", "OCC", "EGO2", "AD5", "MAF", "TP", "ECT", "ACT", "NDS", "EGO1", "EVP", "ADD", "ADE", "ADF"]);
        assert_eq!(l.hsi, ["PIP", "KI", "BP", "HSI3", "A/C", "VSS", "CID", "IDM"]);
        assert_eq!(l.lso, ["LSO0", "LSO1", "LSO2", "LSO3", "LSO4", "STO", "LSO6", "FP"]);
        assert_eq!(&l.hso[..9], ["INJ1", "INJ2", "INJ3", "INJ4", "INJ5", "INJ6", "EDF", "FAN2", "SAW"]);
        assert_eq!(l.dco, ["ISC", "EVR", "CANP", "HEDF", "DCO4", "DCO5", "DCO6", "DCO7"]);
        assert_eq!((m.sti_pin(), m.sti_ad(), m.sti_level_pin()), (None, Some((11, 480)), None));
        m.break_on.watchdog = false;
        m.set_inputs(|i| i.sti_grounded = true);
        run_sliced(&mut m, 0.5, 100_000);
        let p = &m.cpu().unwrap().bus.periph;
        assert_eq!(p.ad_hold, Some((11, 480)), "the switch holds ad11 at its grounded counts");
        m.set_inputs(|i| i.sti_grounded = false);
        run_sliced(&mut m, 0.1, 100_000);
        assert_eq!(m.cpu().unwrap().bus.periph.ad_hold, None);
    }

    /// T4J1 on its own engine in the Vehicle tab: Engine, hot, the key to Start until it runs,
    /// then on until the module closes the loop and 40 s past it, never below 650 rpm: it runs on
    /// an EDIS-6 at 3 PIPs per revolution (no selector: the SAW output alone gives EDIS) with all
    /// six injectors pulsing on HSO 0-5 and the SAW on HSO 8, synced on the camshaft signal, with
    /// no stored code, the module's RPM within 2 % of the engine's and the ISC readout the DUCE
    /// channel 0 duty (`engine_t4j1::t4j1_hot_key_start_idles` runs the same start for 60 s).
    #[test]
    fn t4j1_runs_on_its_engine_in_the_ui() {
        use eec_emu::engine::EngineMode;
        use eec_emu::ignition::{EdisVariant, IgnitionKind};
        use eec_emu::ledger::Pin;
        let Some(rom) = member_rom("CZAW0-e708e5b1", "T4J1") else { return };
        let mut m = crate::test_library::machine();
        m.set_inputs(|i| i.plant = Plant::Engine);
        m.load(rom).unwrap();
        assert_eq!(m.plant(), Plant::Engine);
        let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
        m.engine_command(hot, Origin::Ui).unwrap();
        m.break_on.watchdog = false;
        m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
        let mut t = 0.0;
        while !m.readings().is_some_and(|r| r.closed_loop) {
            run_sliced(&mut m, 0.25, 100_000);
            t += 0.25;
            assert!(t <= 30.0, "the loop closes within 30 s");
        }
        for i in 0..160 {
            run_sliced(&mut m, 0.25, 100_000);
            let e = m.engine().expect("the engine");
            assert!(e.mode() == EngineMode::Run && !e.state.stalled && e.state.rpm > 650.0, "running {:.2} s past the loop closing: {:?} at {:.0} rpm", i as f64 * 0.25, e.mode(), e.state.rpm);
        }
        let e = m.engine().expect("the engine");
        assert!(m.readings().is_some_and(|r| r.synced), "synced");
        assert_eq!(e.ignition.kind(), IgnitionKind::Edis(EdisVariant::Edis6));
        assert_eq!((m.pips_per_rev(), e.fuelled_cylinders()), (3.0, 6));
        for ch in [0, 1, 2, 3, 4, 5, 8] {
            let c = crate::controls::hso_channel(&m, ch).expect("a ROM");
            assert!(matches!(c.kind, crate::controls::Kind::Pulse(a) if a.lit && a.rate.is_some()), "HSO {ch}: {:?}", c.kind);
        }
        let b = &m.cpu().unwrap().bus;
        assert!((0..11u16).all(|i| b.peek8(0x07E7 + i) == 0), "no stored code");
        let r = m.readings().expect("the dashboard");
        assert!((r.rpm - e.state.rpm).abs() <= e.state.rpm * 0.02, "module {} rpm, engine {:.0}", r.rpm, e.state.rpm);
        let v = m.periph_view().expect("a ROM");
        let duce = Pin::duce_duty(&m.cpu().unwrap().bus, 0);
        assert!(duce > 0.05 && duce < 0.95 && v.duce[0] == duce && (e.out.isc_duty - duce).abs() < 0.03, "ISC {duce}, plant {}", e.out.isc_duty);
    }

    /// The built-in KOEO routine passes on T4J1 with the Bench: STI through the switch (ad11 held
    /// at 480 counts), A/C low, the EDIS key-on IDM pulse, BP, OCC following the six outputs (two
    /// on HSO pins) and the pump monitor on ad4: 111, separator, 111 from LSO 5.
    #[test]
    fn the_koeo_routine_passes_on_t4j1_in_the_ui() {
        use eec_emu::routine::RunStatus;
        use eec_emu::sto::PulseClass;
        let Some(rom) = member_rom("CZAW0-e708e5b1", "T4J1") else { return };
        let mut m = crate::test_library::machine();
        m.load(rom).unwrap();
        assert_eq!(m.plant(), Plant::Bench);
        run_sliced(&mut m, 3.0, 800_000);
        let run = run_routine(&mut m, "koeo.routine");
        assert_eq!((run.status.clone(), run.passed, run.failed), (RunStatus::Finished, 1, 0));
        let blocks = m.sto_blocks().to_vec();
        assert_eq!(codes(&blocks, PulseClass::Fast).last(), Some(&vec![111, 10, 111]), "{blocks:?}");
    }

    /// ANTI opens through the ledger beside it with every capability ANY1 has: every gate is
    /// open, the identity card ticks each one but DCL, and its pins carry its names: four
    /// injectors on HSO 0-3, the wastegate valve on HSO 6, the SAW on HSO 8, MAP on HSI 2, the STO
    /// on LSO 5 and the DUCE channels ISC, EVR and CANP. Its STI is an A/D line (ad11, the EGO
    /// channel): the switch holds the channel at its grounded counts, and no HSI pin is pulled.
    #[test]
    fn anti_opens_with_every_capability() {
        use eec_emu::ledger::Capability;
        let Some(rom) = member_rom("GHAJ0", "ANTI") else { return };
        let mut m = crate::test_library::machine();
        m.load(rom).unwrap();
        assert_eq!(m.found.state, LedgerState::Beside);
        let p = m.profile().unwrap();
        assert_eq!(p.capabilities, [Capability::Definition, Capability::Cal, Capability::Labels, Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine, Capability::Phase]);
        for c in Control::ALL {
            assert_eq!(m.gate(c), Ok(()), "{c:?}");
        }
        let rows = crate::gates::identity_rows(&m);
        for r in &rows[4..] {
            let want = if r.label == "DCL" { crate::theme::NO_VALUE } else { crate::gates::HAS };
            assert_eq!(r.value, want, "{}", r.label);
        }
        assert_eq!(m.pips_per_rev(), 2.0);
        let l = m.labels;
        assert_eq!(l.name, "ANTI");
        assert_eq!(l.ad, ["AD0", "VCAL", "VPWR", "OCC", "FPM", "AD5", "MAF", "TP", "ECT", "ACT", "ADA", "EGO1", "EVP", "ADD", "ADE", "ADF"]);
        assert_eq!(l.hsi, ["PIP", "KI", "MAP", "HSI3", "A/C", "VSS", "CID", "IDM"]);
        assert_eq!(l.lso, ["LSO0", "LSO1", "LSO2", "LSO3", "LSO4", "STO", "LSO6", "FP"]);
        assert_eq!(&l.hso[..9], ["INJ1", "INJ2", "INJ3", "INJ4", "HSO4", "HSO5", "WGCV", "HSO7", "SAW"]);
        assert_eq!(l.dco, ["ISC", "EVR", "CANP", "DCO3", "DCO4", "DCO5", "DCO6", "DCO7"]);
        assert_eq!((m.sti_pin(), m.sti_ad(), m.sti_level_pin()), (None, Some((11, 480)), None));
        m.break_on.watchdog = false;
        m.set_inputs(|i| i.sti_grounded = true);
        run_sliced(&mut m, 0.5, 100_000);
        let p = &m.cpu().unwrap().bus.periph;
        assert_eq!(p.ad_hold, Some((11, 480)), "the switch holds ad11 at its grounded counts");
        m.set_inputs(|i| i.sti_grounded = false);
        run_sliced(&mut m, 0.1, 100_000);
        assert_eq!(m.cpu().unwrap().bus.periph.ad_hold, None);
    }

    /// ANTI on its own engine in the Vehicle tab: Engine, hot, the key to Start until it runs,
    /// then on until the module closes the loop and 40 s past it, never below 780 rpm: it runs on
    /// an EDIS-4 at 2 PIPs per revolution (the type byte 0xCF36 from 4) with all four injectors
    /// pulsing on HSO 0-3 and the SAW on HSO 8, synced on the camshaft signal, with no stored
    /// code, the module's RPM within 2 % of the engine's and the ISC readout the DUCE channel 0
    /// duty (`engine_anti::anti_hot_key_start_idles` runs the same start for 60 s).
    #[test]
    fn anti_runs_on_its_engine_in_the_ui() {
        use eec_emu::engine::EngineMode;
        use eec_emu::ignition::{EdisVariant, IgnitionKind};
        use eec_emu::ledger::Pin;
        let Some(rom) = member_rom("GHAJ0", "ANTI") else { return };
        let mut m = crate::test_library::machine();
        m.set_inputs(|i| i.plant = Plant::Engine);
        m.load(rom).unwrap();
        assert_eq!(m.plant(), Plant::Engine);
        let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
        m.engine_command(hot, Origin::Ui).unwrap();
        m.break_on.watchdog = false;
        m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
        let mut t = 0.0;
        while !m.readings().is_some_and(|r| r.closed_loop) {
            run_sliced(&mut m, 0.25, 100_000);
            t += 0.25;
            assert!(t <= 40.0, "the loop closes within 40 s");
        }
        for i in 0..160 {
            run_sliced(&mut m, 0.25, 100_000);
            let e = m.engine().expect("the engine");
            assert!(e.mode() == EngineMode::Run && !e.state.stalled && e.state.rpm > 780.0, "running {:.2} s past the loop closing: {:?} at {:.0} rpm", i as f64 * 0.25, e.mode(), e.state.rpm);
        }
        let e = m.engine().expect("the engine");
        assert!(m.readings().is_some_and(|r| r.synced), "synced");
        assert_eq!(e.ignition.kind(), IgnitionKind::Edis(EdisVariant::Edis4));
        assert_eq!((m.pips_per_rev(), e.fuelled_cylinders()), (2.0, 4));
        for ch in [0, 1, 2, 3, 8] {
            let c = crate::controls::hso_channel(&m, ch).expect("a ROM");
            assert!(matches!(c.kind, crate::controls::Kind::Pulse(a) if a.lit && a.rate.is_some()), "HSO {ch}: {:?}", c.kind);
        }
        let b = &m.cpu().unwrap().bus;
        assert!((0..11u16).all(|i| b.peek8(0x0758 + i) == 0), "no stored code");
        let r = m.readings().expect("the dashboard");
        assert!((r.rpm - e.state.rpm).abs() <= e.state.rpm * 0.02, "module {} rpm, engine {:.0}", r.rpm, e.state.rpm);
        let v = m.periph_view().expect("a ROM");
        let duce = Pin::duce_duty(&m.cpu().unwrap().bus, 0);
        assert!(duce > 0.05 && duce < 0.95 && v.duce[0] == duce && (e.out.isc_duty - duce).abs() < 0.03, "ISC {duce}, plant {}", e.out.isc_duty);
    }

    /// The built-in KOEO routine passes on ANTI with the Bench: STI through the switch (ad11 held
    /// at 480 counts), A/C low, the EDIS key-on IDM pulse, MAP and OCC following the three
    /// outputs (one an HSO pin, one a DUCE channel): 111, separator, 111 from LSO 5.
    #[test]
    fn the_koeo_routine_passes_on_anti_in_the_ui() {
        use eec_emu::routine::RunStatus;
        use eec_emu::sto::PulseClass;
        let Some(rom) = member_rom("GHAJ0", "ANTI") else { return };
        let mut m = crate::test_library::machine();
        m.load(rom).unwrap();
        assert_eq!(m.plant(), Plant::Bench);
        run_sliced(&mut m, 3.0, 800_000);
        let run = run_routine(&mut m, "koeo.routine");
        assert_eq!((run.status.clone(), run.passed, run.failed), (RunStatus::Finished, 1, 0));
        let blocks = m.sto_blocks().to_vec();
        assert_eq!(codes(&blocks, PulseClass::Fast).last(), Some(&vec![111, 10, 111]), "{blocks:?}");
    }

    /// The PIP control's rate: the engine profile's (A9L 4); else half the ledger's cylinders
    /// (ANY1, T4J1 and VET1 3, ANTI 2); else 4 (no ledger). For ANY1 the image's own PIP count
    /// per engine cycle equals its cylinders.
    #[test]
    fn pips_per_rev_follows_the_ledger() {
        for (folder, catch, want) in [("58665f2f", "ANY1", 3.0), ("CZAW0-e708e5b1", "T4J1", 3.0), ("50a1cbf8", "VET1", 3.0), ("GHAJ0", "ANTI", 2.0), ("GUFB", "A9L", 4.0)] {
            let Some(rom) = member_rom(folder, catch) else { return };
            let mut m = crate::test_library::machine();
            m.load(rom).unwrap();
            assert_eq!(m.pips_per_rev(), want, "{catch}");
            if catch == "ANY1" {
                let l = m.ledger.unwrap();
                let pipsc = l.scalar("pipsc").and_then(|s| s.addr).expect("scalar.pipsc");
                let cylinders: u8 = l.description.feature("cylinders").and_then(|f| f.v.as_deref()).unwrap().parse().unwrap();
                assert_eq!(m.cpu().unwrap().bus.peek8(pipsc), cylinders);
                assert_eq!(cylinders as f64 / 2.0, want);
            }
        }
        assert_eq!(machine(spin_rom()).pips_per_rev(), DEFAULT_PIPS_PER_REV);
    }

    /// With the library and an index, a copy of A9L in a folder of its own gets an extends
    /// ledger written beside it: the library's profile, the state Written, an index line; the next
    /// open reads it beside the ROM.
    #[test]
    fn open_writes_extends_beside_a_temp_copy() {
        let dir = temp_dir("extends");
        let rom = a9l_copy(&dir);
        let index = dir.join("index");
        let mut m = crate::test_library::machine();
        m.set_index(Some(&index));
        m.load(Rom::from_path(rom.clone()).unwrap()).unwrap();
        assert_eq!(m.found.state, LedgerState::Written);
        let file = dir.join("A9L.ledger.toml");
        assert_eq!(m.found.path.as_deref(), Some(file.as_path()));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("extends = \"v3-2c550ab8f545f046\""), "{text}");
        assert!(!dir.join("A9L.code.sig").exists(), "an extends ledger has no signature of its own");
        assert_eq!(m.gate(Control::VehicleEngine), Ok(()), "the library's profile");
        assert_eq!(m.labels.name, "A9L");
        let lines = std::fs::read_to_string(&index).unwrap();
        assert!(lines.lines().any(|l| l.starts_with("beside\textends\tv3-2c550ab8f545f046\t") && l.ends_with("A9L.ledger.toml")), "{lines}");
        m.load(Rom::from_path(rom).unwrap()).unwrap();
        assert_eq!(m.found.state, LedgerState::Beside, "read beside it the next time");
        assert_eq!(m.gate(Control::VehicleEngine), Ok(()));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// With no library and an empty index, a copy of A9L gets a base ledger and its code
    /// signature beside it: its strategy is named by its key, it declares no capability, and the
    /// index records it as a ledger (a parent for later copies).
    #[test]
    fn open_writes_base_with_no_library() {
        let dir = temp_dir("base");
        let rom = a9l_copy(&dir);
        let index = dir.join("index");
        let mut m = Machine::default();
        m.set_index(Some(&index));
        m.load(Rom::from_path(rom.clone()).unwrap()).unwrap();
        assert_eq!(m.found.state, LedgerState::Written);
        assert!(dir.join("A9L.ledger.toml").is_file() && dir.join("A9L.code.sig").is_file());
        assert_eq!(m.strategy.map(|s| s.short_name().to_string()).as_deref(), Some("2c550ab8"));
        for c in Control::ALL {
            assert_eq!(m.gate(c), Err(crate::gates::tooltip(c.capability())), "{c:?}");
        }
        let lines = std::fs::read_to_string(&index).unwrap();
        assert!(lines.lines().any(|l| l.starts_with("beside\tledger\tv3-2c550ab8f545f046\t")), "{lines}");
        // A second copy elsewhere extends it through the index.
        let other = temp_dir("base-2");
        let rom2 = a9l_copy(&other);
        m.set_index(Some(&index));
        m.load(Rom::from_path(rom2).unwrap()).unwrap();
        assert_eq!(m.found.state, LedgerState::Written);
        assert!(std::fs::read_to_string(other.join("A9L.ledger.toml")).unwrap().contains("extends = \"v3-2c550ab8f545f046\""));
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(other);
    }

    /// An EEC-V image copied to a folder of its own: with the library, a group-style extends
    /// file of its group (by its sha256) is written; with none, a group-style base file. Either
    /// is read back beside the ROM, and the index records it.
    #[test]
    fn open_writes_group_files_for_an_eecv_copy() {
        let from = corpus().join("NGIC9/roms/12AF_NGIC9A5.256k.bin");
        for (tag, with_library) in [("eecv-lib", true), ("eecv-base", false)] {
            let dir = temp_dir(tag);
            let rom = dir.join("NGIC9A5.bin");
            std::fs::copy(&from, &rom).unwrap();
            let index = dir.join("index");
            let mut m = if with_library { crate::test_library::machine() } else { Machine::default() };
            m.set_index(Some(&index));
            m.load(Rom::from_path(rom.clone()).unwrap()).unwrap();
            assert_eq!(m.found.state, LedgerState::Written, "{tag}");
            assert!(matches!(m.found.located, Located::BesideGroup { .. }), "{tag}");
            let text = std::fs::read_to_string(dir.join("NGIC9A5.group.toml")).unwrap();
            assert_eq!(text.contains("extends = \"eecv-NGIC9\""), with_library, "{tag}: {text}");
            let want = if with_library { "beside\textends\teecv-NGIC9\t" } else { "beside\tgroup\t" };
            assert!(std::fs::read_to_string(&index).unwrap().lines().any(|l| l.starts_with(want)), "{tag}");
            assert!(crate::gates::identity_rows(&m)[0].value != crate::theme::NO_VALUE, "{tag}");
            m.load(Rom::from_path(rom).unwrap()).unwrap();
            assert_eq!(m.found.state, LedgerState::Beside, "{tag}: read back");
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// A folder that cannot be written: the ledger is made in memory for the session (the
    /// library's profile through an extends ledger), nothing is written, and the state names the
    /// folder (the app toasts it once).
    #[test]
    fn read_only_folder_keeps_the_ledger_in_memory() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = temp_dir("read-only");
        let rom = a9l_copy(&dir);
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let index = temp_dir("read-only-index").join("index");
        let mut m = crate::test_library::machine();
        m.set_index(Some(&index));
        let loaded = m.load(Rom::from_path(rom).unwrap());
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        loaded.unwrap();
        assert_eq!(m.found.state, LedgerState::Memory);
        assert_eq!(m.found.path.as_deref(), Some(dir.as_path()));
        assert_eq!(m.strategy.map(|s| s.origin()), Some(eec_emu::ledger::Origin::Memory));
        assert_eq!(m.gate(Control::VehicleEngine), Ok(()), "the library's profile");
        assert!(std::fs::read_dir(&dir).unwrap().count() == 1, "nothing written");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A shared `ledger.toml` of another strategy beside the ROM is marked and not used: the
    /// library's strategy is, and with an index an extends ledger is written beside the ROM (the
    /// mark stays for that open). The image's own file of another strategy stops the lookup:
    /// nothing is used or written. An extends file whose parent the app does not hold is an
    /// orphan (identity, no profile).
    #[test]
    fn mismatch_and_orphan_states() {
        let stub = corpus().join("d444a58c/ledger.toml");
        // Shared file, no index: the library's strategy, nothing written.
        let dir = temp_dir("mismatch");
        let rom = a9l_copy(&dir);
        std::fs::copy(&stub, dir.join("ledger.toml")).unwrap();
        let mut m = crate::test_library::machine();
        m.load(Rom::from_path(rom.clone()).unwrap()).unwrap();
        assert_eq!(m.found.state, LedgerState::Mismatch);
        assert_eq!(m.found.path.as_deref(), Some(dir.join("ledger.toml").as_path()));
        assert_eq!(crate::gates::chip_mark(m.found.state), Some("Ledger does not match this ROM"));
        assert_eq!(m.labels.name, "A9L", "the library's GUFB");
        assert!(!dir.join("A9L.ledger.toml").exists());
        // With an index: an extends ledger written, the mark kept for this open, gone the next.
        m.set_index(Some(&dir.join("index")));
        m.load(Rom::from_path(rom.clone()).unwrap()).unwrap();
        assert_eq!(m.found.state, LedgerState::Mismatch);
        assert!(dir.join("A9L.ledger.toml").is_file());
        assert_eq!(m.gate(Control::VehicleEngine), Ok(()));
        m.load(Rom::from_path(rom.clone()).unwrap()).unwrap();
        assert_eq!(m.found.state, LedgerState::Beside);
        assert_eq!(crate::gates::chip_mark(m.found.state), None);
        // The image's own file, of another strategy: no strategy, nothing written.
        let own = temp_dir("mismatch-own");
        let rom = a9l_copy(&own);
        std::fs::copy(&stub, own.join("A9L.ledger.toml")).unwrap();
        let mut m = crate::test_library::machine();
        m.set_index(Some(&own.join("index")));
        m.load(Rom::from_path(rom).unwrap()).unwrap();
        assert_eq!(m.found.state, LedgerState::Mismatch);
        assert!(m.strategy.is_none() && m.ledger.is_none());
        assert!(!own.join("A9L.code.sig").exists() && !own.join("index").exists(), "nothing written or recorded");
        // An extends file with no parent in the library: an orphan.
        let orphan = temp_dir("orphan");
        let rom = a9l_copy(&orphan);
        let image = std::fs::read(&rom).unwrap();
        let lt = eec_emu::library::extends_ledger(&image, "A9L.bin", StrategyRef::Ledger(crate::test_library::gufb())).unwrap();
        std::fs::write(orphan.join(lt.file_name()), &lt.text).unwrap();
        let mut m = Machine::default();
        m.load(Rom::from_path(rom).unwrap()).unwrap();
        assert_eq!(m.found.state, LedgerState::Orphan);
        assert_eq!(crate::gates::chip_mark(m.found.state), Some("Parent ledger not found"));
        assert!(m.strategy.is_some() && m.profile().is_some_and(|p| p.capabilities.is_empty()));
        for d in [dir, own, orphan] {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}
